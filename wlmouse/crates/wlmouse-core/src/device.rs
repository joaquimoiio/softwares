//! Troca de pedidos e respostas com o receptor/mouse, com espera e nova tentativa.
//!
//! O canal não tem número de sequência: depois de mandar um pedido, lemos o feature
//! report até ele trazer o mesmo alvo/grupo/comando com estado `A1`. Enquanto o rádio
//! espera o mouse, o estado é `A0`. Se continuar em `A0`, o mouse está dormindo.

use crate::protocol::{estado, hex, pedido, Cmd, Frame, Resposta};
use crate::transport::{Hidraw, Ligacao, Transport};
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Debug, thiserror::Error)]
pub enum Erro {
    #[error("receptor desconectado")]
    Desconectado,
    #[error("o mouse não respondeu — está dormindo ou desligado")]
    MouseAusente,
    #[error("o mouse recusou o comando (estado {0:#04x})")]
    Recusado(u8),
    #[error("a conferência falhou: {0}")]
    Conferencia(String),
    #[error("{0}")]
    Io(#[from] io::Error),
}

impl Erro {
    pub fn desconectou(&self) -> bool {
        matches!(self, Erro::Desconectado) || matches!(self, Erro::Io(e) if e.kind() == io::ErrorKind::BrokenPipe)
    }
}

pub type Res<T> = Result<T, Erro>;

/// Quanto esperar o mouse antes de mandar o pedido de novo / desistir.
#[derive(Debug, Clone, Copy)]
pub struct Tempos {
    pub espera: Duration,
    pub tentativas: u32,
    pub intervalo: Duration,
}

impl Default for Tempos {
    fn default() -> Self {
        Self { espera: Duration::from_millis(260), tentativas: 2, intervalo: Duration::from_micros(1500) }
    }
}

pub struct Device {
    t: Box<dyn Transport>,
    pub ligacao: Ligacao,
    pub tempos: Tempos,
    /// registro opcional de cada troca (para a pesquisa e a linha de comando `--verbose`)
    pub log: Option<Box<dyn FnMut(&str) + Send>>,
    /// trocas feitas e tempo gasto (diagnóstico)
    pub trocas: u64,
}

impl Device {
    pub fn new(t: Box<dyn Transport>, ligacao: Ligacao) -> Self {
        Self { t, ligacao, tempos: Tempos::default(), log: None, trocas: 0 }
    }

    pub fn open(path: &Path, ligacao: Ligacao) -> io::Result<Self> {
        Ok(Self::new(Box::new(Hidraw::open(path)?), ligacao))
    }

    pub fn describe(&self) -> String {
        self.t.describe()
    }

    fn io(e: io::Error) -> Erro {
        if e.kind() == io::ErrorKind::BrokenPipe {
            Erro::Desconectado
        } else {
            Erro::Io(e)
        }
    }

    /// Só envia (comandos que o mouse não responde, como o reset de fábrica).
    pub fn enviar(&mut self, p: &Frame) -> Res<()> {
        self.trocas += 1;
        if let Some(log) = self.log.as_mut() {
            log(&format!("→ {}  (sem resposta)", hex(&p[..16])));
        }
        self.t.set_feature(p).map_err(Self::io)
    }

    /// Manda um pedido e espera a resposta certa.
    pub fn troca(&mut self, cmd: Cmd, len: u8, dados: &[u8]) -> Res<Resposta> {
        let p = pedido(cmd, len, dados);
        self.troca_frame(&p)
    }

    pub fn troca_frame(&mut self, p: &Frame) -> Res<Resposta> {
        self.trocas += 1;
        let mut ultimo = None;
        for _ in 0..self.tempos.tentativas.max(1) {
            self.t.set_feature(p).map_err(Self::io)?;
            let t0 = Instant::now();
            loop {
                std::thread::sleep(self.tempos.intervalo);
                let raw = self.t.get_feature().map_err(Self::io)?;
                let Some(r) = Resposta::parse(&raw) else { break };
                if r.casa(p) {
                    if r.estado == estado::OK {
                        if let Some(log) = self.log.as_mut() {
                            log(&format!("→ {}\n← {}", hex(&p[..16]), hex(&raw[..24.min(raw.len())])));
                        }
                        return Ok(r);
                    }
                    if r.estado > estado::OK {
                        // recusado/ocupado: tenta de novo já
                        ultimo = Some(r.estado);
                        break;
                    }
                }
                ultimo = Some(r.estado);
                if t0.elapsed() >= self.tempos.espera {
                    break;
                }
            }
        }
        if let Some(log) = self.log.as_mut() {
            log(&format!("→ {}  (sem resposta; último estado {:?})", hex(&p[..16]), ultimo));
        }
        match ultimo {
            Some(e) if e > estado::OK => Err(Erro::Recusado(e)),
            // só o mouse dorme; se o receptor não responde, é outro problema
            _ if p[2] != crate::protocol::alvo::MOUSE => Err(Erro::Conferencia("o receptor não respondeu".into())),
            _ => Err(Erro::MouseAusente),
        }
    }
}
