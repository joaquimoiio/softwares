//! Leitura e gravação de cada configuração. `p` é o perfil 0..2 (no fio vai 1..3).
//! Nas respostas, `dados[0]` é o eco do perfil e o valor começa em `dados[1]`.

use crate::device::{Device, Erro, Res};
use crate::macros::{self, Evento, Macro};
use crate::model::*;
use crate::protocol::{alvo, grupo, pedido, Cmd, Resposta, MAX_DATA};
use serde::Serialize;
use std::time::Duration;

const fn m(g: u8, c: u8) -> Cmd {
    Cmd::mouse(g, c)
}

/// Comandos por perfil com um byte de valor: (grupo, escrita).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chave {
    Polling,
    Debounce,
    Angulo,
    MotionSync,
    Ripple,
    Snap,
    AltaVelocidade,
    Turbo,
    Combinacao,
    DpiXy,
    DpiAtivo,
}

impl Chave {
    fn cmd(self) -> (u8, u8) {
        match self {
            Chave::Polling => (grupo::SENSOR, 0x00),
            Chave::Debounce => (grupo::SISTEMA, 0x08),
            Chave::Angulo => (grupo::SENSOR, 0x14),
            Chave::MotionSync => (grupo::SENSOR, 0x09),
            Chave::Ripple => (grupo::SENSOR, 0x0A),
            Chave::Snap => (grupo::SENSOR, 0x04),
            Chave::AltaVelocidade => (grupo::SENSOR, 0x0B),
            Chave::Turbo => (grupo::SENSOR, 0x13),
            Chave::Combinacao => (grupo::BOTOES, 0x01),
            Chave::DpiXy => (grupo::SENSOR, 0x0D),
            Chave::DpiAtivo => (grupo::SENSOR, 0x02),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Versoes {
    pub mouse: Option<String>,
    pub receptor: Option<String>,
    pub radio: Option<String>,
    pub pid_pareado: Option<u16>,
    pub eid: Option<u16>,
}

fn versao(d: &[u8]) -> String {
    format!("{}.{}.{}.{}", d[0], d[1], d[2], d[3])
}

impl Device {
    fn le(&mut self, g: u8, c: u8, len: u8, dados: &[u8]) -> Res<Resposta> {
        self.troca(m(g, c), len, dados)
    }

    // -------------------------------------------------------------- identificação
    pub fn versao_mouse(&mut self) -> Res<String> {
        Ok(versao(&self.troca(m(grupo::SISTEMA, 0x81), 0x10, &[])?.dados))
    }

    pub fn versoes(&mut self) -> Versoes {
        let mouse = self.versao_mouse().ok();
        let sem_fio = self.ligacao.sem_fio();
        let mut v = Versoes { mouse, receptor: None, radio: None, pid_pareado: None, eid: None };
        if sem_fio {
            v.receptor = self.troca(Cmd::new(alvo::RECEPTOR, grupo::SISTEMA, 0x81), 0x10, &[]).ok().map(|r| versao(&r.dados));
            if let Ok(r) = self.troca(Cmd::new(alvo::RADIO, grupo::SISTEMA, 0x81), 0x10, &[]) {
                v.radio = Some(versao(&r.dados));
                if r.len >= 6 {
                    v.pid_pareado = Some(r.be16(4));
                }
            }
        }
        if v.mouse.is_some() {
            v.eid = self.eid().ok();
        }
        v
    }

    /// Variante de cor/acabamento do mouse (escolhe a foto).
    pub fn eid(&mut self) -> Res<u16> {
        let r = self.troca(m(grupo::SISTEMA, 0x82), 2, &[])?;
        let (lo, hi) = (r.u8(0), r.u8(1));
        Ok(match (lo, hi) {
            (0xFF, 0xFF) | (0, 0) => 0, // sem variante gravada
            (_, 0 | 0xFF) => lo as u16,
            _ => (hi as u16) << 8 | lo as u16,
        })
    }

    /// (nível %, carregando)
    pub fn bateria(&mut self) -> Res<(u8, bool)> {
        let r = self.troca(m(grupo::SISTEMA, 0x83), 2, &[])?;
        Ok((r.u8(1).min(100), r.u8(0) == 1))
    }

    // -------------------------------------------------------------- perfis
    pub fn perfil_ativo(&mut self) -> Res<usize> {
        let r = self.troca(m(grupo::SISTEMA, 0x85), 1, &[])?;
        Ok((r.u8(0).clamp(1, PERFIS as u8) - 1) as usize)
    }

    pub fn ativar_perfil(&mut self, p: usize) -> Res<()> {
        self.troca(m(grupo::SISTEMA, 0x05), 1, &[p as u8 + 1])?;
        Ok(())
    }

    pub fn nome_perfil(&mut self, p: usize) -> Res<String> {
        let r = self.troca(m(grupo::SISTEMA, 0x8E), 0x3A, &[p as u8 + 1])?;
        let n = (r.u8(1) as usize).min(r.dados.len().saturating_sub(2));
        let b = &r.dados[2..2 + n];
        // o nome de fábrica vem em UTF-16 ("P\0r\0o…"); o site oficial trata nome com \0 como vazio
        if b.contains(&0) {
            return Ok(String::new());
        }
        Ok(macros::nome_texto(b))
    }

    pub fn gravar_nome_perfil(&mut self, p: usize, nome: &str) -> Res<()> {
        // como o site oficial: nome vazio vira "Profile N"
        let nome = if nome.trim().is_empty() { format!("Profile {}", p + 1) } else { nome.trim().to_string() };
        let b = macros::nome_bytes(&nome, 25);
        let mut d = vec![p as u8 + 1, b.len() as u8];
        d.extend(&b);
        self.troca(m(grupo::SISTEMA, 0x0E), b.len() as u8 + 2, &d)?;
        Ok(())
    }

    pub fn resetar_perfil(&mut self, p: usize) -> Res<()> {
        self.troca(m(grupo::SISTEMA, 0x0D), 1, &[p as u8 + 1])?;
        Ok(())
    }

    /// Sequência do site oficial (os pacotes não têm resposta).
    pub fn reset_de_fabrica(&mut self) -> Res<()> {
        let enviar = |d: &mut Device, f: crate::protocol::Frame| d.enviar(&f);
        enviar(self, pedido(m(grupo::SISTEMA, 0x00), 2, &[0xC0, 0x01]))?;
        if self.ligacao.sem_fio() {
            std::thread::sleep(Duration::from_millis(1000));
            enviar(self, pedido(Cmd::new(alvo::RADIO, grupo::SISTEMA, 0x00), 2, &[0xC0, 0x02]))?;
            std::thread::sleep(Duration::from_millis(200));
            enviar(self, pedido(Cmd::new(alvo::RADIO, grupo::SISTEMA, 0x00), 0, &[0xC0]))?;
        }
        Ok(())
    }

    // -------------------------------------------------------------- valores de 1 byte
    pub fn ler_chave(&mut self, p: usize, k: Chave) -> Res<u8> {
        let (g, c) = k.cmd();
        Ok(self.le(g, c | 0x80, 2, &[p as u8 + 1])?.u8(1))
    }

    pub fn gravar_chave(&mut self, p: usize, k: Chave, v: u8) -> Res<()> {
        let (g, c) = k.cmd();
        self.le(g, c, 2, &[p as u8 + 1, v])?;
        Ok(())
    }

    pub fn ler_lod(&mut self, p: usize) -> Res<u8> {
        Ok(lod_decimos(self.le(grupo::SENSOR, 0x88, 3, &[p as u8 + 1])?.u8(1)))
    }

    pub fn gravar_lod(&mut self, p: usize, decimos: u8) -> Res<()> {
        self.le(grupo::SENSOR, 0x08, 3, &[p as u8 + 1, lod_cod(decimos), 0])?;
        Ok(())
    }

    /// Minutos até dormir; 0 = nunca.
    pub fn ler_sono(&mut self, p: usize) -> Res<u16> {
        let s = self.le(grupo::SISTEMA, 0x87, 3, &[p as u8 + 1])?.be16(1);
        Ok(if s == 0xFFFF || s == 0xFF00 || s == 0 { 0 } else { s.div_ceil(60) })
    }

    pub fn gravar_sono(&mut self, p: usize, min: u16) -> Res<()> {
        let s: u16 = if min == 0 { 0xFFFF } else { min.min(30) * 60 };
        self.le(grupo::SISTEMA, 0x07, 3, &[p as u8 + 1, (s >> 8) as u8, s as u8])?;
        Ok(())
    }

    // -------------------------------------------------------------- DPI
    /// (estágios X/Y, ativo 0..n-1)
    pub fn ler_dpi(&mut self, p: usize) -> Res<(Vec<(u16, u16)>, usize)> {
        let r = self.le(grupo::SENSOR, 0x81, 0x0A, &[p as u8 + 1, ESTAGIOS_MAX as u8])?;
        let n = (r.u8(1) as usize).clamp(1, ESTAGIOS_MAX);
        let v = (0..n).map(|i| (r.be16(2 + 4 * i), r.be16(4 + 4 * i))).collect();
        let ativo = self.ler_chave(p, Chave::DpiAtivo)? as usize;
        Ok((v, ativo.clamp(1, n) - 1))
    }

    pub fn gravar_dpi(&mut self, p: usize, est: &[(u16, u16)]) -> Res<()> {
        let mut d = vec![p as u8 + 1, est.len() as u8];
        for &(x, y) in est {
            d.extend([(x >> 8) as u8, x as u8, (y >> 8) as u8, y as u8]);
        }
        self.le(grupo::SENSOR, 0x01, 0x1A, &d)?;
        Ok(())
    }

    pub fn ler_cores(&mut self, p: usize) -> Res<Vec<[u8; 3]>> {
        let r = self.le(grupo::LUZ, 0x81, 0x13, &[p as u8 + 1])?;
        Ok((0..ESTAGIOS_MAX).map(|i| [r.u8(1 + 3 * i), r.u8(2 + 3 * i), r.u8(3 + 3 * i)]).collect())
    }

    pub fn gravar_cores(&mut self, p: usize, cores: &[[u8; 3]]) -> Res<()> {
        let mut d = vec![p as u8 + 1];
        for i in 0..ESTAGIOS_MAX {
            d.extend(cores.get(i).or(cores.last()).copied().unwrap_or([255, 255, 255]));
        }
        self.le(grupo::LUZ, 0x01, 0x13, &d)?;
        Ok(())
    }

    // -------------------------------------------------------------- botões
    pub fn ler_botao(&mut self, p: usize, b: usize) -> Res<Funcao> {
        let r = self.le(grupo::BOTOES, 0x80, 0x0F, &[p as u8 + 1, CODIGO_BOTAO[b], 0, 0xFF, 0x0A])?;
        let t = r.u8(3);
        let n = (r.u8(4) as usize).min(r.dados.len().saturating_sub(5));
        Ok(Funcao::decodificar(t, &r.dados[5..5 + n]))
    }

    pub fn gravar_botao(&mut self, p: usize, b: usize, f: &Funcao) -> Res<()> {
        let (t, dados) = f.codificar().map_err(Erro::Conferencia)?;
        let mut d = vec![p as u8 + 1, CODIGO_BOTAO[b], 0, t, dados.len() as u8];
        d.extend(&dados);
        self.le(grupo::BOTOES, 0x00, 5 + dados.len() as u8, &d)?;
        Ok(())
    }

    // -------------------------------------------------------------- perfil inteiro
    pub fn ler_perfil(&mut self, p: usize) -> Res<Perfil> {
        let polling = polling_hz(self.ler_chave(p, Chave::Polling)?);
        let lod = self.ler_lod(p)? as f32 / 10.0;
        let sono = self.ler_sono(p)?;
        let debounce = self.ler_chave(p, Chave::Debounce)?;
        let angulo = self.ler_chave(p, Chave::Angulo)? as i8;
        let um = |d: &mut Device, k| d.ler_chave(p, k).map(|v| v == 1);
        let motion_sync = um(self, Chave::MotionSync)?;
        let ripple = um(self, Chave::Ripple)?;
        let snap = um(self, Chave::Snap)?;
        let alta_velocidade = um(self, Chave::AltaVelocidade)?;
        let turbo = um(self, Chave::Turbo)?;
        let combinacao = um(self, Chave::Combinacao)?;
        let dpi_xy = um(self, Chave::DpiXy)?;
        let (est, dpi_ativo) = self.ler_dpi(p)?;
        let cores = self.ler_cores(p)?;
        let estagios = est.iter().enumerate().map(|(i, &(x, y))| Estagio { x, y, cor: cor_hex(cores[i]) }).collect();
        let mut botoes = Vec::with_capacity(BOTOES);
        for b in 0..BOTOES {
            botoes.push(self.ler_botao(p, b)?);
        }
        Ok(Perfil {
            polling,
            lod,
            sono,
            debounce,
            angulo: angulo.clamp(-30, 30),
            motion_sync,
            ripple,
            snap,
            alta_velocidade,
            turbo,
            combinacao,
            dpi_xy,
            dpi_ativo,
            estagios,
            botoes,
        })
    }

    // -------------------------------------------------------------- receptor (LED)
    pub fn ler_receptor(&mut self) -> Res<Receptor> {
        let r = self.troca(Cmd::new(alvo::RADIO, grupo::LUZ, 0x80), 0x1A, &[1])?;
        let b = self.troca(Cmd::new(alvo::RADIO, grupo::LUZ, 0x82), 3, &[1, 0])?;
        Ok(Receptor {
            efeito: r.u8(2),
            velocidade: 7u8.saturating_sub(r.u8(4)).clamp(1, 6),
            cor: cor_hex([r.u8(5), r.u8(6), r.u8(7)]),
            brilho: brilho_pct(b.u8(2)),
        })
    }

    pub fn gravar_receptor(&mut self, rx: &Receptor) -> Res<()> {
        let rgb = cor_rgb(&rx.cor).map_err(Erro::Conferencia)?;
        self.troca(Cmd::new(alvo::RADIO, grupo::LUZ, 0x02), 3, &[1, 0, brilho_byte(rx.brilho)])?;
        let vel = rx.velocidade.clamp(1, 6);
        let d = [1, 0, rx.efeito, (rx.efeito == 2) as u8, 7 - vel, rgb[0], rgb[1], rgb[2]];
        self.troca(Cmd::new(alvo::RADIO, grupo::LUZ, 0x00), 8, &d)?;
        Ok(())
    }

    // -------------------------------------------------------------- macros
    pub fn ids_macros(&mut self) -> Res<Vec<u8>> {
        let r = self.troca(m(grupo::MACRO, 0x85), 8, &[0, MACROS as u8])?;
        Ok((0..MACROS).map(|k| r.be16(4 + 2 * k)).filter(|&id| id != 0 && id <= MACROS as u16).map(|id| id as u8).collect())
    }

    pub fn ler_macro(&mut self, id: u8) -> Res<Macro> {
        let r = self.troca(m(grupo::MACRO, 0x86), 0x3A, &[id, 0x38])?;
        let n = (r.u8(1) as usize).min(r.dados.len().saturating_sub(2));
        let nome = macros::nome_texto(&r.dados[2..2 + n]);
        let t = self.troca(m(grupo::MACRO, 0x81), 6, &[0, id])?;
        let total = u32::from_be_bytes([t.u8(2), t.u8(3), t.u8(4), t.u8(5)]) as usize;
        let mut bytes = Vec::with_capacity(total);
        while bytes.len() < total.min(64 * 1024) {
            let off = bytes.len() as u32;
            let n = (total - bytes.len()).min(50) as u8;
            let mut d = vec![0, id];
            d.extend(off.to_be_bytes());
            d.push(n);
            let r = self.troca(m(grupo::MACRO, 0x83), 7 + n, &d)?;
            bytes.extend(&r.dados[7..7 + n as usize]);
        }
        let eventos = macros::decodificar(&bytes).map_err(Erro::Conferencia)?;
        Ok(Macro { id, nome, eventos })
    }

    pub fn gravar_macro(&mut self, mc: &Macro) -> Res<()> {
        let bytes = macros::codificar(&mc.eventos);
        let mut d = vec![0, mc.id];
        d.extend((bytes.len() as u32).to_be_bytes());
        self.troca(m(grupo::MACRO, 0x01), 6, &d)?;
        for (i, pedaco) in bytes.chunks(51).enumerate() {
            let mut d = vec![0, mc.id];
            d.extend(((i * 51) as u32).to_be_bytes());
            d.push(pedaco.len() as u8);
            d.extend(pedaco);
            debug_assert!(d.len() <= MAX_DATA);
            self.troca(m(grupo::MACRO, 0x03), 7 + pedaco.len() as u8, &d)?;
        }
        let nome = macros::nome_bytes(&mc.nome, 40);
        let mut d = vec![mc.id, nome.len() as u8];
        d.extend(&nome);
        self.troca(m(grupo::MACRO, 0x06), nome.len() as u8 + 2, &d)?;
        Ok(())
    }

    pub fn apagar_macro(&mut self, id: u8) -> Res<()> {
        self.troca(m(grupo::MACRO, 0x02), 2, &[0, id])?;
        Ok(())
    }

    pub fn ler_macros(&mut self) -> Res<Vec<Macro>> {
        let ids = self.ids_macros()?;
        let mut v = Vec::new();
        for id in ids {
            v.push(self.ler_macro(id)?);
        }
        Ok(v)
    }
}

pub fn eventos_vazios(ev: &[Evento]) -> bool {
    ev.iter().all(|e| matches!(e, Evento::Espera { .. }))
}
