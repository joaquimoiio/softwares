//! Sessão: uma thread dona do mouse. A interface manda pedidos por canal e recebe
//! eventos por callback. Mantém um espelho das configurações (a tela abre na hora),
//! o histórico de desfazer/refazer, acompanha os avisos do próprio mouse (botão de
//! DPI, troca de perfil, bateria, dormir/acordar) e reconecta sozinha.

use crate::backup::{self, Backup};
use crate::device::{Device, Erro};
use crate::edicao::{gravar_perfil, Edicao};
use crate::entrada::{self, Leitor, Movimento};
use crate::macros::Macro;
use crate::model::*;
use crate::transport::{self, Achado, Ligacao};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub type Resp = Result<Value, String>;
pub type Emitir = Arc<dyn Fn(Evento) + Send + Sync>;

#[derive(Debug)]
pub enum Pedido {
    Estado,
    Perfil(usize),
    Editar { perfil: usize, edicao: Edicao },
    Desfazer,
    Refazer,
    Recarregar,
    AtivarPerfil(usize),
    Nomes,
    NomePerfil { perfil: usize, nome: String },
    Receptor,
    GravarReceptor(Receptor),
    Macros,
    GravarMacro(Macro),
    ApagarMacro(u8),
    Bateria,
    Backup { etiqueta: String },
    LerBackup { caminho: String },
    Restaurar { caminho: String, perfis: Option<Vec<usize>> },
    CopiarPerfil { de: usize, para: usize },
    ResetPerfil(usize),
    ResetFabrica,
    Teste(bool),
    Sair,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoMouse {
    Procurando,
    Lendo,
    Pronto,
    Dormindo,
}

#[derive(Debug, Clone, Serialize)]
pub struct Info {
    pub modelo: String,
    pub ligacao: Ligacao,
    pub caminho: String,
    pub fw_mouse: Option<String>,
    pub fw_receptor: Option<String>,
    pub eid: Option<u16>,
    pub perfis: usize,
    pub dpi_max: u16,
    pub dpi_passo: u16,
    pub estagios_max: usize,
    pub polling_opcoes: Vec<u16>,
    pub lod_opcoes: Vec<f32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemHist {
    pub id: u64,
    pub perfil: usize,
    pub rotulo: String,
    pub quando: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Evento {
    Status { conectado: bool, mouse: EstadoMouse, info: Option<Info>, ativo: Option<usize>, erro: Option<String> },
    Bateria { nivel: u8, carregando: bool },
    Perfil { perfil: usize },
    Ativo { perfil: usize },
    Historico { desfazer: Vec<ItemHist>, refazer: Vec<ItemHist> },
    Gravado { perfil: usize, rotulo: String, desfeito: bool },
    Movimento { relatorios: u32, hz: u32, botoes: u8, dx: i32, dy: i32 },
    Clique { botao: u8, desceu: bool, ms: f64 },
    Aviso { msg: String },
}

enum Msg {
    Pedido(Pedido, Sender<Resp>),
    Notificacao(Vec<u8>),
}

#[derive(Clone)]
struct Hist {
    item: ItemHist,
    /// edições que desfazem / refazem
    voltar: Vec<Edicao>,
    ir: Vec<Edicao>,
}

pub struct Session {
    tx: Sender<Msg>,
}

impl Session {
    pub fn start(emit: Emitir) -> Self {
        let (tx, rx) = mpsc::channel();
        let tx2 = tx.clone();
        std::thread::Builder::new()
            .name("wlmouse-sessao".into())
            .spawn(move || Worker::new(emit, tx2).run(rx))
            .expect("thread da sessão");
        Self { tx }
    }

    /// Começa já com um aparelho aberto (testes e `--simulado`).
    pub fn start_com(emit: Emitir, dev: Device) -> Self {
        let (tx, rx) = mpsc::channel();
        let tx2 = tx.clone();
        std::thread::Builder::new()
            .name("wlmouse-sessao".into())
            .spawn(move || {
                let mut w = Worker::new(emit, tx2);
                w.info = Some(info_para(dev.ligacao, dev.describe()));
                w.dev = Some(dev);
                w.estado = EstadoMouse::Lendo;
                w.ler_tudo();
                w.run(rx)
            })
            .expect("thread da sessão");
        Self { tx }
    }

    pub fn call(&self, p: Pedido) -> Resp {
        let (tx, rx) = mpsc::channel();
        self.tx.send(Msg::Pedido(p, tx)).map_err(|_| "sessão encerrada".to_string())?;
        rx.recv_timeout(Duration::from_secs(60)).map_err(|_| "o mouse demorou demais para responder".to_string())?
    }
}

struct Worker {
    emit: Emitir,
    tx: Sender<Msg>,
    dev: Option<Device>,
    achado: Option<Achado>,
    info: Option<Info>,
    estado: EstadoMouse,
    erro: Option<String>,
    ativo: usize,
    perfis: Vec<Option<Perfil>>,
    nomes: Vec<String>,
    receptor: Option<Receptor>,
    macros: Option<Vec<Macro>>,
    bateria: Option<(u8, bool)>,
    bateria_lida: Instant,
    desfazer: Vec<Hist>,
    refazer: Vec<Hist>,
    hist_id: u64,
    ultima_gravacao: Instant,
    reler_perfil: Option<(Instant, usize)>,
    reler_tudo: Option<Instant>,
    parar_eventos: Option<Arc<AtomicBool>>,
    parar_teste: Option<Arc<AtomicBool>>,
}

fn txt(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Worker {
    fn new(emit: Emitir, tx: Sender<Msg>) -> Self {
        Self {
            emit,
            tx,
            dev: None,
            achado: None,
            info: None,
            estado: EstadoMouse::Procurando,
            erro: None,
            ativo: 0,
            perfis: vec![None; PERFIS],
            nomes: vec![String::new(); PERFIS],
            receptor: None,
            macros: None,
            bateria: None,
            bateria_lida: Instant::now(),
            desfazer: vec![],
            refazer: vec![],
            hist_id: 1,
            ultima_gravacao: Instant::now() - Duration::from_secs(10),
            reler_perfil: None,
            reler_tudo: None,
            parar_eventos: None,
            parar_teste: None,
        }
    }

    fn run(mut self, rx: Receiver<Msg>) {
        if self.dev.is_none() {
            self.procurar();
        }
        loop {
            let espera = match self.estado {
                EstadoMouse::Procurando => Duration::from_millis(1000),
                EstadoMouse::Dormindo => Duration::from_millis(1500),
                _ => Duration::from_millis(250),
            };
            match rx.recv_timeout(espera) {
                Ok(Msg::Pedido(Pedido::Sair, resp)) => {
                    self.parar_threads();
                    let _ = resp.send(Ok(Value::Null));
                    return;
                }
                Ok(Msg::Pedido(p, resp)) => {
                    let r = self.tratar(p);
                    let _ = resp.send(r);
                }
                Ok(Msg::Notificacao(b)) => self.notificacao(&b),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    self.parar_threads();
                    return;
                }
            }
            self.tick();
        }
    }

    fn parar_threads(&mut self) {
        for f in [self.parar_eventos.take(), self.parar_teste.take()].into_iter().flatten() {
            f.store(true, Ordering::Relaxed);
        }
    }

    // ------------------------------------------------------------------ estado
    fn status(&self) -> Evento {
        Evento::Status {
            conectado: self.dev.is_some(),
            mouse: self.estado,
            info: self.info.clone(),
            ativo: if self.estado == EstadoMouse::Pronto { Some(self.ativo) } else { None },
            erro: self.erro.clone(),
        }
    }

    fn avisar_status(&self) {
        (self.emit)(self.status());
    }

    fn historico(&self) {
        (self.emit)(Evento::Historico {
            desfazer: self.desfazer.iter().rev().map(|h| h.item.clone()).collect(),
            refazer: self.refazer.iter().rev().map(|h| h.item.clone()).collect(),
        });
    }

    fn mudar(&mut self, e: EstadoMouse) {
        if self.estado != e {
            self.estado = e;
            self.avisar_status();
        }
    }

    /// Trata um erro do aparelho: receptor saiu → procura de novo; mouse sumiu → dormindo.
    fn falha(&mut self, e: &Erro) {
        if e.desconectou() {
            self.desconectar();
        } else if matches!(e, Erro::MouseAusente) {
            self.mudar(EstadoMouse::Dormindo);
        }
    }

    fn desconectar(&mut self) {
        self.parar_threads();
        self.dev = None;
        self.achado = None;
        self.info = None;
        self.macros = None;
        self.receptor = None;
        self.estado = EstadoMouse::Procurando;
        self.avisar_status();
    }

    fn procurar(&mut self) {
        let achados = transport::procurar();
        let Some(a) = achados.into_iter().next() else { return };
        match Device::open(&a.caminho, a.ligacao) {
            Ok(mut d) => {
                if std::env::var_os("WLMOUSE_LOG").is_some() {
                    d.log = Some(Box::new(|s: &str| eprintln!("{s}")));
                }
                self.dev = Some(d);
                self.erro = None;
                self.iniciar_eventos(&a.caminho);
                self.info = Some(info_para(a.ligacao, a.caminho.display().to_string()));
                self.achado = Some(a);
                self.estado = EstadoMouse::Lendo;
                self.avisar_status();
                self.ler_tudo();
            }
            Err(e) => {
                let msg = if e.kind() == std::io::ErrorKind::PermissionDenied {
                    format!("Sem permissão para abrir {} — falta a regra do udev (veja o README).", a.caminho.display())
                } else {
                    format!("{}: {e}", a.caminho.display())
                };
                if self.erro.as_deref() != Some(&msg) {
                    self.erro = Some(msg);
                    self.avisar_status();
                }
            }
        }
    }

    fn iniciar_eventos(&mut self, cmd: &Path) {
        let Some(p) = entrada::procurar(cmd).eventos else { return };
        let Ok(mut l) = Leitor::open(&p) else { return };
        let parar = Arc::new(AtomicBool::new(false));
        self.parar_eventos = Some(parar.clone());
        let tx = self.tx.clone();
        std::thread::Builder::new()
            .name("wlmouse-eventos".into())
            .spawn(move || {
                let mut buf = [0u8; 64];
                while !parar.load(Ordering::Relaxed) {
                    match l.ler(Duration::from_millis(400), &mut buf) {
                        Ok(Some(n)) if n >= 2 && buf[0] == 4 => {
                            if tx.send(Msg::Notificacao(buf[..n].to_vec())).is_err() {
                                return;
                            }
                        }
                        Ok(_) => {}
                        Err(_) => return,
                    }
                }
            })
            .ok();
    }

    /// Lê tudo do mouse. Se ele não responde, fica em "dormindo".
    fn ler_tudo(&mut self) {
        let Some(d) = self.dev.as_mut() else { return };
        self.reler_tudo = None;
        let v = d.versoes();
        if let Some(i) = self.info.as_mut() {
            i.fw_receptor = v.receptor.clone().or(v.radio.clone());
            i.fw_mouse = v.mouse.clone();
            i.eid = v.eid;
        }
        if v.mouse.is_none() {
            self.mudar(EstadoMouse::Dormindo);
            return;
        }
        if self.estado != EstadoMouse::Lendo {
            self.estado = EstadoMouse::Lendo;
            self.avisar_status();
        }
        let r = (|| -> Result<(), Erro> {
            let d = self.dev.as_mut().unwrap();
            self.ativo = d.perfil_ativo()?;
            if let Ok(b) = d.bateria() {
                self.bateria = Some(b);
                self.bateria_lida = Instant::now();
            }
            // o perfil ativo primeiro, para a tela abrir mais rápido
            let ordem: Vec<usize> = std::iter::once(self.ativo).chain((0..PERFIS).filter(|&p| p != self.ativo)).collect();
            for p in ordem {
                let perfil = d.ler_perfil(p)?;
                self.perfis[p] = Some(perfil);
                self.nomes[p] = d.nome_perfil(p).unwrap_or_default();
            }
            self.receptor = if d.ligacao == Ligacao::Receptor8k { d.ler_receptor().ok() } else { None };
            Ok(())
        })();
        match r {
            Ok(()) => {
                self.erro = None;
                self.mudar(EstadoMouse::Pronto);
                self.avisar_status();
                if let Some((n, c)) = self.bateria {
                    (self.emit)(Evento::Bateria { nivel: n, carregando: c });
                }
                for p in 0..PERFIS {
                    (self.emit)(Evento::Perfil { perfil: p });
                }
                self.historico();
                if !backup::tem_original() {
                    match self.fazer_backup("original") {
                        Ok(c) => (self.emit)(Evento::Aviso { msg: format!("Cópia de segurança do estado original salva em {c}") }),
                        Err(e) => (self.emit)(Evento::Aviso { msg: format!("Não consegui salvar a cópia original: {e}") }),
                    }
                }
            }
            Err(e) => {
                self.falha(&e);
                if !e.desconectou() && !matches!(e, Erro::MouseAusente) {
                    self.erro = Some(e.to_string());
                    self.avisar_status();
                }
            }
        }
    }

    fn tick(&mut self) {
        if self.dev.is_none() {
            self.procurar();
            return;
        }
        if self.achado.as_ref().is_some_and(|a| !a.caminho.exists()) {
            self.desconectar();
            return;
        }
        let agora = Instant::now();
        if self.reler_tudo.is_some_and(|t| agora >= t) {
            self.ler_tudo();
            return;
        }
        match self.estado {
            EstadoMouse::Dormindo => {
                // acordou? (mexer no mouse também manda o aviso 04 06 01)
                let ok = self.dev.as_mut().map(|d| d.versao_mouse().is_ok()).unwrap_or(false);
                if ok {
                    self.ler_tudo();
                }
            }
            EstadoMouse::Pronto => {
                if let Some((t, p)) = self.reler_perfil {
                    if agora >= t {
                        self.reler_perfil = None;
                        self.reler(p);
                    }
                }
                if agora.duration_since(self.bateria_lida) > Duration::from_secs(60) {
                    self.bateria_lida = agora;
                    if let Some(d) = self.dev.as_mut() {
                        match d.bateria() {
                            Ok((n, c)) => {
                                self.bateria = Some((n, c));
                                (self.emit)(Evento::Bateria { nivel: n, carregando: c });
                            }
                            Err(e) => self.falha(&e),
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn reler(&mut self, p: usize) {
        let Some(d) = self.dev.as_mut() else { return };
        match d.ler_perfil(p) {
            Ok(perfil) => {
                if self.perfis[p].as_ref() != Some(&perfil) {
                    self.perfis[p] = Some(perfil);
                    (self.emit)(Evento::Perfil { perfil: p });
                }
            }
            Err(e) => self.falha(&e),
        }
    }

    // ------------------------------------------------------------------ avisos do mouse (report ID 4)
    fn notificacao(&mut self, b: &[u8]) {
        let at = |i: usize| b.get(i).copied().unwrap_or(0);
        let agora = Instant::now();
        let nosso = agora.duration_since(self.ultima_gravacao) < Duration::from_millis(700);
        match at(1) {
            0x01 | 0x04 => {
                let est = if at(1) == 0x01 { at(2) } else { at(3) } as usize;
                if let Some(p) = self.perfis[self.ativo].as_mut() {
                    if est >= 1 && est <= p.estagios.len() && p.dpi_ativo != est - 1 {
                        p.dpi_ativo = est - 1;
                        (self.emit)(Evento::Perfil { perfil: self.ativo });
                    }
                }
            }
            0x02 => {
                let p = (at(2) as usize).clamp(1, PERFIS) - 1;
                if p != self.ativo {
                    self.ativo = p;
                    (self.emit)(Evento::Ativo { perfil: p });
                }
                self.reler_perfil = Some((agora + Duration::from_millis(250), p));
            }
            0x03 => {
                if at(3) > 0 {
                    self.bateria = Some((at(3).min(100), at(4) == 1));
                    self.bateria_lida = agora;
                    (self.emit)(Evento::Bateria { nivel: at(3).min(100), carregando: at(4) == 1 });
                }
            }
            0x06 => {
                if at(2) == 0 {
                    self.mudar(EstadoMouse::Dormindo);
                } else if self.estado != EstadoMouse::Pronto {
                    self.reler_tudo = Some(agora + Duration::from_millis(300));
                }
            }
            0x07 | 0x08 | 0x0D | 0x0F | 0x10 | 0x11 | 0x14 | 0x15 | 0x22 | 0x23 | 0x28 if !nosso => {
                // mudou pelo próprio mouse (atalho de botões) ou por outro programa
                self.reler_perfil = Some((agora + Duration::from_millis(300), self.ativo));
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------------ pedidos
    fn pronto(&mut self) -> Result<(), String> {
        match self.estado {
            EstadoMouse::Pronto => Ok(()),
            EstadoMouse::Dormindo => Err("O mouse está dormindo. Mexa nele e tente de novo.".into()),
            EstadoMouse::Lendo => Err("Ainda lendo o mouse, espere um instante.".into()),
            EstadoMouse::Procurando => Err("Mouse não conectado.".into()),
        }
    }

    fn perfil_ok(p: usize) -> Result<(), String> {
        if p < PERFIS {
            Ok(())
        } else {
            Err("perfil inexistente".into())
        }
    }

    /// Executa uma operação no aparelho tratando dormir/desconectar.
    fn com_dev<T>(&mut self, f: impl FnOnce(&mut Device) -> Result<T, Erro>) -> Result<T, String> {
        let d = self.dev.as_mut().ok_or("Mouse não conectado.")?;
        let r = f(d);
        if let Err(e) = &r {
            self.falha(e);
        }
        r.map_err(txt)
    }

    fn tratar(&mut self, p: Pedido) -> Resp {
        match p {
            Pedido::Estado => serde_json::to_value(self.status()).map_err(txt),
            Pedido::Perfil(p) => {
                Self::perfil_ok(p)?;
                match &self.perfis[p] {
                    Some(x) => serde_json::to_value(x).map_err(txt),
                    None => Err("perfil ainda não lido".into()),
                }
            }
            Pedido::Editar { perfil, edicao } => {
                self.pronto()?;
                Self::perfil_ok(perfil)?;
                let item = self.editar(perfil, vec![edicao], None, false)?;
                self.desfazer.push(item);
                if self.desfazer.len() > 200 {
                    self.desfazer.remove(0);
                }
                self.refazer.clear();
                self.historico();
                serde_json::to_value(self.perfis[perfil].as_ref()).map_err(txt)
            }
            Pedido::Desfazer | Pedido::Refazer => {
                self.pronto()?;
                let desfaz = matches!(p, Pedido::Desfazer);
                let h = if desfaz { self.desfazer.pop() } else { self.refazer.pop() }.ok_or("nada para desfazer")?;
                let lista = if desfaz { h.voltar.clone() } else { h.ir.clone() };
                match self.editar(h.item.perfil, lista, Some(h.item.rotulo.clone()), desfaz) {
                    Ok(_) => {
                        if desfaz {
                            self.refazer.push(h.clone());
                        } else {
                            self.desfazer.push(h.clone());
                        }
                        self.historico();
                        Ok(json!({ "perfil": h.item.perfil }))
                    }
                    Err(e) => {
                        // devolve à pilha de onde saiu
                        if desfaz {
                            self.desfazer.push(h);
                        } else {
                            self.refazer.push(h);
                        }
                        Err(e)
                    }
                }
            }
            Pedido::Recarregar => {
                self.ler_tudo();
                serde_json::to_value(self.status()).map_err(txt)
            }
            Pedido::AtivarPerfil(p) => {
                self.pronto()?;
                Self::perfil_ok(p)?;
                self.ultima_gravacao = Instant::now();
                self.com_dev(|d| d.ativar_perfil(p))?;
                let lido = self.com_dev(|d| d.perfil_ativo())?;
                if lido != p {
                    return Err(format!("pedi o perfil {}, o mouse ficou no {}", p + 1, lido + 1));
                }
                self.ativo = p;
                (self.emit)(Evento::Ativo { perfil: p });
                Ok(json!(p))
            }
            Pedido::Nomes => Ok(json!(self.nomes)),
            Pedido::NomePerfil { perfil, nome } => {
                self.pronto()?;
                Self::perfil_ok(perfil)?;
                self.com_dev(|d| d.gravar_nome_perfil(perfil, &nome))?;
                let lido = self.com_dev(|d| d.nome_perfil(perfil))?;
                self.nomes[perfil] = lido.clone();
                Ok(json!(lido))
            }
            Pedido::Receptor => Ok(serde_json::to_value(&self.receptor).map_err(txt)?),
            Pedido::GravarReceptor(rx) => {
                self.pronto()?;
                if self.info.as_ref().map(|i| i.ligacao) != Some(Ligacao::Receptor8k) {
                    return Err("A luz só existe no receptor 4K/8K.".into());
                }
                if ![0u8, 4, 5].contains(&rx.efeito) {
                    return Err("efeito inválido".into());
                }
                self.com_dev(|d| d.gravar_receptor(&rx))?;
                let lido = self.com_dev(|d| d.ler_receptor())?;
                if lido.efeito != rx.efeito || (rx.efeito != 0 && lido.cor != rx.cor.to_lowercase()) {
                    return Err("o receptor não confirmou a luz".into());
                }
                self.receptor = Some(lido.clone());
                Ok(serde_json::to_value(lido).map_err(txt)?)
            }
            Pedido::Macros => {
                self.pronto()?;
                if self.macros.is_none() {
                    let m = self.com_dev(|d| d.ler_macros())?;
                    self.macros = Some(m);
                }
                Ok(serde_json::to_value(&self.macros).map_err(txt)?)
            }
            Pedido::GravarMacro(m) => {
                self.pronto()?;
                if !(1..=MACROS as u8).contains(&m.id) {
                    return Err("macro inválida".into());
                }
                if crate::ops::eventos_vazios(&m.eventos) {
                    return Err("A macro está vazia.".into());
                }
                self.ultima_gravacao = Instant::now();
                self.com_dev(|d| d.gravar_macro(&m))?;
                let lida = self.com_dev(|d| d.ler_macro(m.id))?;
                let esperado: Vec<_> = m.eventos.iter().filter(|e| !matches!(e, crate::macros::Evento::Espera { ms: 0 })).cloned().collect();
                if lida.eventos != esperado {
                    return Err("a macro gravada não confere com a lida".into());
                }
                let lista = self.macros.get_or_insert_with(Vec::new);
                lista.retain(|x| x.id != m.id);
                lista.push(lida);
                lista.sort_by_key(|x| x.id);
                Ok(serde_json::to_value(&self.macros).map_err(txt)?)
            }
            Pedido::ApagarMacro(id) => {
                self.pronto()?;
                self.com_dev(|d| d.apagar_macro(id))?;
                // botões que usavam a macro voltam ao padrão (em todos os perfis)
                for p in 0..PERFIS {
                    let Some(perfil) = self.perfis[p].clone() else { continue };
                    for (b, f) in perfil.botoes.iter().enumerate() {
                        if f.tipo == TipoFuncao::Macro && f.valor == id as u16 {
                            let e = Edicao::Botao { botao: b, valor: Funcao::padrao(b) };
                            let mut atual = self.perfis[p].clone().unwrap();
                            self.com_dev(|d| e.aplicar(d, p, &mut atual))?;
                            self.perfis[p] = Some(atual);
                            (self.emit)(Evento::Perfil { perfil: p });
                        }
                    }
                }
                if let Some(l) = self.macros.as_mut() {
                    l.retain(|x| x.id != id);
                }
                Ok(serde_json::to_value(&self.macros).map_err(txt)?)
            }
            Pedido::Bateria => {
                if self.estado == EstadoMouse::Pronto {
                    if let Ok(b) = self.com_dev(|d| d.bateria()) {
                        self.bateria = Some(b);
                        self.bateria_lida = Instant::now();
                    }
                }
                Ok(match self.bateria {
                    Some((n, c)) => json!({ "nivel": n, "carregando": c }),
                    None => Value::Null,
                })
            }
            Pedido::Backup { etiqueta } => {
                self.pronto()?;
                let c = self.fazer_backup(&etiqueta)?;
                Ok(json!({ "caminho": c }))
            }
            Pedido::LerBackup { caminho } => serde_json::to_value(backup::abrir(Path::new(&caminho))?).map_err(txt),
            Pedido::Restaurar { caminho, perfis } => {
                self.pronto()?;
                let b = backup::abrir(Path::new(&caminho))?;
                // cópia do estado atual antes de sobrescrever
                self.fazer_backup("antes-de-restaurar")?;
                let todos = perfis.is_none();
                let lista = perfis.unwrap_or_else(|| (0..b.perfis.len().min(PERFIS)).collect());
                self.ultima_gravacao = Instant::now();
                for p in lista {
                    let alvo = b.perfis.get(p).ok_or("o backup não tem esse perfil")?.clone();
                    self.gravar_perfil_inteiro(p, &alvo)?;
                    if let Some(n) = b.nomes.get(p) {
                        let n = n.clone();
                        let _ = self.com_dev(|d| d.gravar_nome_perfil(p, &n));
                        self.nomes[p] = n;
                    }
                }
                if todos {
                    for m in &b.macros {
                        self.com_dev(|d| d.gravar_macro(m))?;
                    }
                    if !b.macros.is_empty() {
                        self.macros = None;
                    }
                    if let (Some(rx), Some(Ligacao::Receptor8k)) = (&b.receptor, self.info.as_ref().map(|i| i.ligacao)) {
                        let rx = rx.clone();
                        self.com_dev(|d| d.gravar_receptor(&rx))?;
                        self.receptor = Some(rx);
                    }
                }
                self.desfazer.clear();
                self.refazer.clear();
                self.historico();
                Ok(json!({ "ok": true }))
            }
            Pedido::CopiarPerfil { de, para } => {
                self.pronto()?;
                Self::perfil_ok(de)?;
                Self::perfil_ok(para)?;
                let alvo = self.perfis[de].clone().ok_or("perfil de origem não lido")?;
                self.gravar_perfil_inteiro(para, &alvo)?;
                self.desfazer.retain(|h| h.item.perfil != para);
                self.refazer.retain(|h| h.item.perfil != para);
                self.historico();
                Ok(json!({ "ok": true }))
            }
            Pedido::ResetPerfil(p) => {
                self.pronto()?;
                Self::perfil_ok(p)?;
                self.fazer_backup("antes-de-resetar-perfil")?;
                self.ultima_gravacao = Instant::now();
                self.com_dev(|d| d.resetar_perfil(p))?;
                std::thread::sleep(Duration::from_millis(300));
                self.reler(p);
                (self.emit)(Evento::Perfil { perfil: p });
                self.desfazer.retain(|h| h.item.perfil != p);
                self.refazer.retain(|h| h.item.perfil != p);
                self.historico();
                Ok(json!({ "ok": true }))
            }
            Pedido::ResetFabrica => {
                self.pronto()?;
                let c = self.fazer_backup("antes-do-reset-de-fabrica")?;
                self.com_dev(|d| d.reset_de_fabrica())?;
                self.desfazer.clear();
                self.refazer.clear();
                self.historico();
                // o receptor reinicia: reconecta do zero
                self.desconectar();
                std::thread::sleep(Duration::from_millis(1500));
                Ok(json!({ "backup": c }))
            }
            Pedido::Teste(ligar) => {
                if let Some(f) = self.parar_teste.take() {
                    f.store(true, Ordering::Relaxed);
                }
                if ligar {
                    let a = self.achado.as_ref().ok_or("Mouse não conectado.")?;
                    let p = entrada::procurar(&a.caminho).mouse.ok_or("não achei a interface de movimento do mouse")?;
                    self.parar_teste = Some(iniciar_teste(&p, self.emit.clone())?);
                }
                Ok(json!(ligar))
            }
            Pedido::Sair => Ok(Value::Null),
        }
    }

    /// Aplica uma lista de edições (uma ação do usuário, ou o desfazer dela).
    fn editar(&mut self, perfil: usize, lista: Vec<Edicao>, rotulo: Option<String>, desfeito: bool) -> Result<Hist, String> {
        let mut atual = self.perfis[perfil].clone().ok_or("perfil ainda não lido")?;
        let antes = atual.clone();
        let opcoes = self.info.as_ref().map(|i| i.polling_opcoes.clone()).unwrap_or_default();
        let mut feitas = Vec::new();
        let mut voltar = Vec::new();
        self.ultima_gravacao = Instant::now();
        for mut e in lista {
            e.validar(&atual, &opcoes)?;
            let inv = e.inversas(&atual);
            let r = self.com_dev(|d| e.aplicar(d, perfil, &mut atual));
            if let Err(err) = r {
                // o espelho fica com o que foi confirmado até aqui
                self.perfis[perfil] = Some(atual);
                (self.emit)(Evento::Perfil { perfil });
                return Err(err);
            }
            voltar.splice(0..0, inv);
            feitas.push(e);
        }
        self.ultima_gravacao = Instant::now();
        let rot = rotulo.unwrap_or_else(|| feitas.first().map(|e| e.rotulo()).unwrap_or_default());
        self.perfis[perfil] = Some(atual);
        let _ = antes;
        (self.emit)(Evento::Gravado { perfil, rotulo: rot.clone(), desfeito });
        let id = self.hist_id;
        self.hist_id += 1;
        Ok(Hist { item: ItemHist { id, perfil, rotulo: rot, quando: backup::agora() }, voltar, ir: feitas })
    }

    fn gravar_perfil_inteiro(&mut self, p: usize, alvo: &Perfil) -> Result<(), String> {
        let mut atual = self.perfis[p].clone().ok_or("perfil ainda não lido")?;
        self.ultima_gravacao = Instant::now();
        let r = self.com_dev(|d| gravar_perfil(d, p, alvo, &mut atual));
        self.perfis[p] = Some(atual);
        (self.emit)(Evento::Perfil { perfil: p });
        r
    }

    fn fazer_backup(&mut self, etiqueta: &str) -> Result<String, String> {
        if self.macros.is_none() {
            if let Some(d) = self.dev.as_mut() {
                self.macros = d.ler_macros().ok();
            }
        }
        let perfis: Vec<Perfil> = self.perfis.iter().map(|p| p.clone().ok_or("perfil não lido")).collect::<Result<_, _>>()?;
        let b = Backup {
            formato: backup::FORMATO.into(),
            criado: backup::agora(),
            firmware: self.info.as_ref().and_then(|i| i.fw_mouse.clone()),
            ativo: self.ativo,
            perfis,
            nomes: self.nomes.clone(),
            macros: self.macros.clone().unwrap_or_default(),
            receptor: self.receptor.clone(),
        };
        let c: PathBuf = backup::novo_caminho(etiqueta);
        backup::salvar(&b, &c).map_err(txt)?;
        Ok(c.display().to_string())
    }
}

fn info_para(ligacao: Ligacao, caminho: String) -> Info {
    Info {
        modelo: "BEAST MAX".into(),
        ligacao,
        caminho,
        fw_mouse: None,
        fw_receptor: None,
        eid: None,
        perfis: PERFIS,
        dpi_max: DPI_MAX,
        dpi_passo: DPI_PASSO,
        estagios_max: ESTAGIOS_MAX,
        polling_opcoes: POLLING.iter().map(|(h, _)| *h).filter(|&h| ligacao == Ligacao::Receptor8k || h <= 1000).collect(),
        lod_opcoes: LOD_OPCOES.iter().map(|&d| d as f32 / 10.0).collect(),
    }
}

/// Lê a interface de mouse e manda a taxa medida (4×/s) e as mudanças de botão.
fn iniciar_teste(p: &Path, emit: Emitir) -> Result<Arc<AtomicBool>, String> {
    let mut l = Leitor::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let parar = Arc::new(AtomicBool::new(false));
    let f = parar.clone();
    std::thread::Builder::new()
        .name("wlmouse-teste".into())
        .spawn(move || {
            let t0 = Instant::now();
            let mut janela = Instant::now();
            let mut n = 0u32;
            let (mut sx, mut sy) = (0i32, 0i32);
            let mut botoes = 0u8;
            let mut buf = [0u8; 64];
            while !f.load(Ordering::Relaxed) {
                match l.ler(Duration::from_millis(50), &mut buf) {
                    Ok(Some(k)) => {
                        if let Some(m) = Movimento::parse(&buf[..k]) {
                            if m.dx != 0 || m.dy != 0 {
                                n += 1;
                                sx += m.dx as i32;
                                sy += m.dy as i32;
                            }
                            if m.botoes != botoes {
                                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                                for b in 0..5u8 {
                                    let antes = botoes & (1 << b) != 0;
                                    let agora = m.botoes & (1 << b) != 0;
                                    if antes != agora {
                                        emit(Evento::Clique { botao: b, desceu: agora, ms });
                                    }
                                }
                                botoes = m.botoes;
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(_) => return,
                }
                let dt = janela.elapsed();
                if dt >= Duration::from_millis(250) {
                    let hz = (n as f64 / dt.as_secs_f64()).round() as u32;
                    emit(Evento::Movimento { relatorios: n, hz, botoes, dx: sx, dy: sy });
                    n = 0;
                    sx = 0;
                    sy = 0;
                    janela = Instant::now();
                }
            }
        })
        .map_err(txt)?;
    Ok(parar)
}
