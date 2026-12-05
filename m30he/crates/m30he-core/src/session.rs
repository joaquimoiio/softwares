//! Sessão: uma thread dona do teclado. A interface manda pedidos por canal e recebe
//! eventos por callback. Mantém um espelho da memória (UI instantânea), o histórico de
//! desfazer/refazer, os modos ao vivo (LEDs e profundidade) e reconecta sozinha.

use crate::device::{Device, Info};
use crate::guardian::{changed_bytes, write_targets, Change};
use crate::model::advanced;
use crate::model::func::{self, DEBUG_BIT, DEBUG_BYTE};
use crate::model::keycode;
use crate::model::layout::{FN_INDEX, KEYS, NUM_KEYS, NUM_PROFILES};
use crate::model::macros;
use crate::model::profile::ProfileBytes;
use crate::ops::{self, Edit};
use crate::protocol::{event, sub, Region, NUM_PROFILES_MEM};
use crate::snapshot::{self, Snapshot};
use crate::transport::{find_hidraw, Transport};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub type Reply = Result<Value, String>;

#[derive(Debug)]
pub enum Request {
    State,
    Profile(usize),
    Edit { profile: usize, edit: Edit },
    Undo,
    Redo,
    History,
    Reload,
    LiveLeds(bool),
    LiveDepth(bool),
    Calibration(bool),
    Backup { tag: String },
    Restore { path: String, profiles: Option<Vec<usize>> },
    CopyProfile { from: usize, to: usize },
    ExportProfile { profile: usize, name: String },
    DiffFile { profile: usize, path: String },
    FactoryReset,
    Shutdown,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Event {
    Status { conectado: bool, carregando: bool, caminho: Option<String>, info: Option<Info>, ativo: Option<usize>, erro: Option<String> },
    Perfil { perfil: usize },
    Ativo { perfil: usize },
    Historico { desfazer: Vec<HistItem>, refazer: Vec<HistItem> },
    Gravado { perfil: usize, rotulo: String, bytes: usize, desfeito: bool },
    Leds { cores: Vec<String> },
    Profundidade { teclas: Vec<(usize, f64)> },
    Calibracao { teclas: Vec<(usize, u8)> },
    Aviso { msg: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct HistItem {
    pub id: u64,
    pub rotulo: String,
    pub perfil: Option<usize>,
    pub quando: String,
    pub bytes: usize,
}

struct Entry {
    item: HistItem,
    changes: Vec<Change>,
}

pub type Emit = Arc<dyn Fn(Event) + Send + Sync>;

#[derive(Clone)]
pub struct Session {
    tx: Sender<(Request, Sender<Reply>)>,
}

impl Session {
    /// Abre a sessão. `opener` permite usar um transporte de teste; `None` = hidraw real.
    pub fn start(emit: Emit, opener: Option<Box<dyn Fn() -> Option<Box<dyn Transport>> + Send>>) -> Self {
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("m30he-sessao".into())
            .spawn(move || Worker::new(emit, opener).run(rx))
            .expect("thread da sessão");
        Self { tx }
    }

    pub fn call(&self, req: Request) -> Reply {
        let (rtx, rrx) = mpsc::channel();
        self.tx.send((req, rtx)).map_err(|_| "sessão encerrada".to_string())?;
        rrx.recv_timeout(Duration::from_secs(120)).map_err(|_| "o teclado demorou demais para responder".to_string())?
    }
}

struct Worker {
    emit: Emit,
    opener: Option<Box<dyn Fn() -> Option<Box<dyn Transport>> + Send>>,
    dev: Option<Device>,
    info: Option<Info>,
    path: Option<String>,
    cache: Vec<Option<ProfileBytes>>,
    active: usize,
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    next_id: u64,
    live_leds: bool,
    live_depth: bool,
    /// perfil em que ligamos o bit de depuração (para desligar no mesmo)
    debug_profile: Option<usize>,
    calibrating: bool,
    depth_pending: HashMap<usize, f64>,
    calib_pending: HashMap<usize, u8>,
    last_leds: Instant,
    last_depth_emit: Instant,
    last_func_refresh: Instant,
    last_try: Instant,
    default_lookup: HashMap<[u8; 3], usize>,
    last_error: Option<String>,
}

impl Worker {
    fn new(emit: Emit, opener: Option<Box<dyn Fn() -> Option<Box<dyn Transport>> + Send>>) -> Self {
        let past = Instant::now() - Duration::from_secs(60);
        Self {
            emit,
            opener,
            dev: None,
            info: None,
            path: None,
            cache: vec![None; NUM_PROFILES_MEM],
            active: 0,
            undo: Vec::new(),
            redo: Vec::new(),
            next_id: 1,
            live_leds: false,
            live_depth: false,
            debug_profile: None,
            calibrating: false,
            depth_pending: HashMap::new(),
            calib_pending: HashMap::new(),
            last_leds: past,
            last_depth_emit: past,
            last_func_refresh: Instant::now(),
            last_try: past,
            default_lookup: HashMap::new(),
            last_error: None,
        }
    }

    fn emit(&self, e: Event) {
        (self.emit)(e)
    }

    fn status(&self, loading: bool) {
        self.emit(Event::Status {
            conectado: self.dev.is_some(),
            carregando: loading,
            caminho: self.path.clone(),
            info: self.info.clone(),
            ativo: self.dev.as_ref().map(|_| self.active),
            erro: self.last_error.clone(),
        });
    }

    fn run(mut self, rx: Receiver<(Request, Sender<Reply>)>) {
        loop {
            if self.dev.is_none() && self.last_try.elapsed() > Duration::from_millis(1000) {
                self.last_try = Instant::now();
                self.try_connect();
            }
            // espera pedidos; com o teclado conectado, olha eventos a cada ~8 ms
            let wait = if self.dev.is_some() { Duration::from_millis(if self.live_depth || self.calibrating { 4 } else { 15 }) } else { Duration::from_millis(250) };
            match rx.recv_timeout(wait) {
                Ok((Request::Shutdown, reply)) => {
                    self.stop_debug();
                    let _ = reply.send(Ok(Value::Null));
                    return;
                }
                Ok((req, reply)) => {
                    let r = self.handle(req);
                    let _ = reply.send(r);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    self.stop_debug();
                    return;
                }
            }
            if self.dev.is_some() {
                if let Err(e) = self.tick() {
                    self.lost(e);
                }
            }
        }
    }

    fn open_device(&self) -> Result<Device, String> {
        if let Some(op) = &self.opener {
            return op().map(Device::with_transport).ok_or_else(|| "teclado simulado indisponível".into());
        }
        let path = find_hidraw().ok_or("M30 HE não encontrado")?;
        Device::open_path(path).map_err(|e| e.to_string())
    }

    fn try_connect(&mut self) {
        let mut dev = match self.open_device() {
            Ok(d) => d,
            Err(e) => {
                if self.last_error.as_deref() != Some(&e) {
                    self.last_error = Some(e);
                    self.status(false);
                }
                return;
            }
        };
        self.last_error = None;
        let info = match dev.info() {
            Ok(i) => i,
            Err(e) => {
                self.last_error = Some(e.to_string());
                return;
            }
        };
        self.path = dev.path().map(|p| p.display().to_string()).or(Some(dev.describe()));
        self.info = Some(info);
        self.active = dev.active_profile().unwrap_or(0) as usize;
        self.dev = Some(dev);
        self.cache = vec![None; NUM_PROFILES_MEM];
        self.status(true);
        // carrega primeiro o perfil ativo, depois os outros
        let order: Vec<usize> = std::iter::once(self.active).chain((0..NUM_PROFILES).filter(|&p| p != self.active)).collect();
        for p in order {
            if let Err(e) = self.load_profile(p) {
                self.lost(e);
                return;
            }
            self.emit(Event::Perfil { perfil: p });
        }
        self.build_lookup();
        // se o fluxo de depuração ficou ligado (app fechado no meio), desliga
        for p in 0..NUM_PROFILES {
            let stuck = self.cache[p].as_ref().is_some_and(|c| c.is_initialized() && func::debug_on(c.get(Region::Func)));
            if stuck {
                let _ = self.set_debug(p, false);
                self.emit(Event::Aviso { msg: format!("modo de depuração estava ligado no perfil {}; desliguei", p + 1) });
            }
        }
        if self.live_depth {
            let _ = self.start_debug();
        }
        self.status(false);
        self.emit_history();
    }

    fn lost(&mut self, e: String) {
        if self.dev.take().is_some() {
            self.emit(Event::Aviso { msg: format!("conexão perdida: {e}") });
        }
        self.debug_profile = None;
        self.calibrating = false;
        self.last_error = Some(e);
        self.status(false);
    }

    fn dev(&mut self) -> Result<&mut Device, String> {
        self.dev.as_mut().ok_or_else(|| "teclado desconectado".to_string())
    }

    fn load_profile(&mut self, p: usize) -> Result<(), String> {
        let dev = self.dev()?;
        let mut pb = ProfileBytes::default();
        for r in Region::ALL {
            pb.regs.insert(r, dev.read_region(r, p).map_err(|e| e.to_string())?);
        }
        self.cache[p] = Some(pb);
        Ok(())
    }

    fn profile(&mut self, p: usize) -> Result<&mut ProfileBytes, String> {
        if p >= NUM_PROFILES {
            return Err(format!("perfil {} não existe", p + 1));
        }
        if self.cache[p].is_none() {
            self.load_profile(p)?;
        }
        Ok(self.cache[p].as_mut().unwrap())
    }

    /// keycode padrão (camada 0) → índice, para entender os relatórios de profundidade.
    fn build_lookup(&mut self) {
        self.default_lookup.clear();
        if let Some(Some(pb)) = self.cache.get(self.active) {
            for k in 0..NUM_KEYS {
                if let Some(c) = pb.default_code(0, k) {
                    self.default_lookup.entry(c).or_insert(k);
                }
            }
        }
    }

    fn key_of_report(&self, c: [u8; 3]) -> Option<usize> {
        if c == [224, 0, 0] {
            return Some(FN_INDEX);
        }
        self.default_lookup.get(&c).copied()
    }

    // ------------------------------------------------------------------ laço
    fn tick(&mut self) -> Result<(), String> {
        let evs = self.dev()?.poll_events(Duration::ZERO).map_err(|e| e.to_string())?;
        self.handle_events(evs)?;
        if self.live_leds && self.last_leds.elapsed() >= Duration::from_millis(70) {
            self.last_leds = Instant::now();
            // só os 31 LEDs que existem (93 B = 2 pedidos)
            let d = self.dev()?.read_raw(sub::LIVE_LEDS, 0, 93).map_err(|e| e.to_string())?;
            let cores = d.chunks(3).map(crate::model::color::hex).collect();
            self.emit(Event::Leds { cores });
        }
        if (!self.depth_pending.is_empty() || !self.calib_pending.is_empty()) && self.last_depth_emit.elapsed() >= Duration::from_millis(16) {
            self.last_depth_emit = Instant::now();
            if !self.depth_pending.is_empty() {
                let mut v: Vec<_> = self.depth_pending.drain().collect();
                v.sort_by_key(|x| x.0);
                self.emit(Event::Profundidade { teclas: v });
            }
            if !self.calib_pending.is_empty() {
                let mut v: Vec<_> = self.calib_pending.drain().collect();
                v.sort_by_key(|x| x.0);
                self.emit(Event::Calibracao { teclas: v });
            }
        }
        // pega mudanças feitas pelo próprio teclado (Fn+brilho, Fn+cor…)
        if self.last_func_refresh.elapsed() >= Duration::from_secs(4) && !self.live_depth && !self.calibrating {
            self.last_func_refresh = Instant::now();
            self.refresh_func(self.active)?;
        }
        Ok(())
    }

    fn refresh_func(&mut self, p: usize) -> Result<(), String> {
        if p >= NUM_PROFILES {
            return Ok(());
        }
        let f = self.dev()?.read_region(Region::Func, p).map_err(|e| e.to_string())?;
        if let Some(pb) = self.cache[p].as_mut() {
            if pb.get(Region::Func) != f.as_slice() {
                pb.regs.insert(Region::Func, f);
                self.emit(Event::Perfil { perfil: p });
            }
        }
        Ok(())
    }

    fn handle_events(&mut self, evs: Vec<[u8; 64]>) -> Result<(), String> {
        let mut refresh = false;
        for e in evs {
            match e[0] {
                event::KEY_TRAVEL => {
                    if let Some(k) = self.key_of_report([e[1], e[2], e[3]]) {
                        let depth = ((e[6] as u16) << 8 | e[7] as u16) as f64 / 100.0;
                        self.depth_pending.insert(k, depth);
                        if self.calibrating {
                            self.calib_pending.insert(k, e[10]);
                        }
                    }
                }
                event::PROFILE => {
                    let p = e[2] as usize;
                    if p < NUM_PROFILES_MEM && p != self.active {
                        // trocou de perfil (Fn+Q/W/E): o fluxo de depuração segue o perfil ativo
                        let was_debug = self.debug_profile.is_some();
                        if was_debug {
                            self.stop_debug();
                        }
                        self.active = p;
                        self.build_lookup();
                        self.emit(Event::Ativo { perfil: p });
                        if was_debug {
                            let _ = self.start_debug();
                        }
                    }
                    refresh = true;
                }
                event::RESET => {
                    let p = e[2] as usize;
                    self.emit(Event::Aviso { msg: "o teclado foi resetado pelo atalho; recarregando".into() });
                    for q in 0..NUM_PROFILES {
                        self.load_profile(q)?;
                        self.emit(Event::Perfil { perfil: q });
                    }
                    let _ = p;
                }
                _ => {}
            }
        }
        if refresh {
            self.refresh_func(self.active)?;
        }
        Ok(())
    }

    // ------------------------------------------------------------------ depuração/profundidade
    fn set_debug(&mut self, p: usize, on: bool) -> Result<(), String> {
        let mut f = self.profile(p)?.get(Region::Func).to_vec();
        if on {
            f[DEBUG_BYTE] |= DEBUG_BIT
        } else {
            f[DEBUG_BYTE] &= !DEBUG_BIT
        }
        let mut cur = self.cache[p].take().unwrap();
        let r = write_targets(self.dev.as_mut().ok_or("teclado desconectado")?, p, &mut cur, &[(Region::Func, f)]);
        self.cache[p] = Some(cur);
        r.map(|_| ()).map_err(|e| e.to_string())
    }

    fn start_debug(&mut self) -> Result<(), String> {
        if self.debug_profile.is_some() {
            return Ok(());
        }
        let p = self.active;
        self.set_debug(p, true)?;
        self.debug_profile = Some(p);
        Ok(())
    }

    fn stop_debug(&mut self) {
        if let Some(p) = self.debug_profile.take() {
            let _ = self.set_debug(p, false);
        }
    }

    /// O bit de depuração é estado da sessão, nunca do histórico: mantém o valor atual.
    fn keep_debug_bit(&self, p: usize, region: Region, offset: usize, data: &mut [u8]) {
        if region == Region::Func && offset <= DEBUG_BYTE && DEBUG_BYTE < offset + data.len() {
            let i = DEBUG_BYTE - offset;
            if self.debug_profile == Some(p) {
                data[i] |= DEBUG_BIT
            } else {
                data[i] &= !DEBUG_BIT
            }
        }
    }

    // ------------------------------------------------------------------ histórico
    fn push_history(&mut self, label: String, profile: Option<usize>, changes: Vec<Change>) -> HistItem {
        let item = HistItem {
            id: self.next_id,
            rotulo: label,
            perfil: profile,
            quando: chrono::Local::now().format("%H:%M:%S").to_string(),
            bytes: changed_bytes(&changes),
        };
        self.next_id += 1;
        if !changes.is_empty() {
            self.undo.push(Entry { item: item.clone(), changes });
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        self.emit_history();
        item
    }

    fn emit_history(&self) {
        let rev = |v: &Vec<Entry>| v.iter().rev().map(|e| e.item.clone()).collect::<Vec<_>>();
        self.emit(Event::Historico { desfazer: rev(&self.undo), refazer: rev(&self.redo) });
    }

    fn replay(&mut self, entry: &Entry, back: bool) -> Result<Vec<usize>, String> {
        let mut touched = Vec::new();
        let list: Vec<&Change> = if back { entry.changes.iter().rev().collect() } else { entry.changes.iter().collect() };
        for c in list {
            let mut data = if back { c.old.clone() } else { c.new.clone() };
            self.keep_debug_bit(c.profile, c.region, c.offset, &mut data);
            self.dev()?.write_region(c.region, c.profile, c.offset, &data).map_err(|e| e.to_string())?;
            if let Some(pb) = self.cache[c.profile].as_mut() {
                pb.get_mut(c.region)[c.offset..c.offset + data.len()].copy_from_slice(&data);
            }
            if !touched.contains(&c.profile) {
                touched.push(c.profile);
            }
        }
        Ok(touched)
    }

    fn undo_redo(&mut self, undo: bool) -> Reply {
        let entry = if undo { self.undo.pop() } else { self.redo.pop() }.ok_or(if undo { "nada para desfazer" } else { "nada para refazer" })?;
        match self.replay(&entry, undo) {
            Ok(ps) => {
                for &p in &ps {
                    self.emit(Event::Perfil { perfil: p });
                }
                self.emit(Event::Gravado { perfil: entry.item.perfil.unwrap_or(0), rotulo: entry.item.rotulo.clone(), bytes: entry.item.bytes, desfeito: undo });
                let lbl = entry.item.rotulo.clone();
                if undo { self.redo.push(entry) } else { self.undo.push(entry) }
                self.emit_history();
                Ok(json!({ "rotulo": lbl }))
            }
            Err(e) => {
                // devolve para a pilha e recarrega do teclado para não ficar com cache errado
                if undo { self.undo.push(entry) } else { self.redo.push(entry) }
                for p in 0..NUM_PROFILES {
                    let _ = self.load_profile(p);
                }
                Err(e)
            }
        }
    }

    // ------------------------------------------------------------------ pedidos
    fn handle(&mut self, req: Request) -> Reply {
        match req {
            Request::State => Ok(self.state_json()),
            Request::Profile(p) => {
                if self.dev.is_none() && self.cache.get(p).is_none_or(|c| c.is_none()) {
                    return Err("teclado desconectado".into());
                }
                let pb = self.profile(p)?.clone();
                Ok(profile_view(&pb, p))
            }
            Request::Edit { profile, edit } => self.edit(profile, edit),
            Request::Undo => self.undo_redo(true),
            Request::Redo => self.undo_redo(false),
            Request::History => {
                self.emit_history();
                Ok(Value::Null)
            }
            Request::Reload => {
                for p in 0..NUM_PROFILES {
                    self.load_profile(p)?;
                    self.emit(Event::Perfil { perfil: p });
                }
                self.active = self.dev()?.active_profile().map_err(|e| e.to_string())? as usize;
                self.status(false);
                Ok(Value::Null)
            }
            Request::LiveLeds(on) => {
                self.live_leds = on;
                Ok(json!(on))
            }
            Request::LiveDepth(on) => {
                self.live_depth = on;
                if on {
                    self.start_debug()?;
                } else {
                    self.stop_debug();
                }
                Ok(json!(on))
            }
            Request::Calibration(on) => {
                self.dev()?.calibration(on).map_err(|e| e.to_string())?;
                self.calibrating = on;
                Ok(json!(on))
            }
            Request::Backup { tag } => {
                let snap = self.snapshot()?;
                let p = snapshot::save_snapshot(&snap, &sanitize(&tag))?;
                Ok(json!({ "caminho": p.display().to_string() }))
            }
            Request::Restore { path, profiles } => {
                let snap = Snapshot::load(std::path::Path::new(&path))?;
                let before = self.snapshot()?;
                snapshot::save_snapshot(&before, "antes-de-restaurar")?;
                let mut msgs = Vec::new();
                let dev = self.dev.as_mut().ok_or("teclado desconectado")?;
                let ch = crate::guardian::restore(dev, &snap, profiles.as_deref(), |m| msgs.push(m)).map_err(|e| e.to_string())?;
                for p in 0..NUM_PROFILES {
                    self.load_profile(p)?;
                    self.emit(Event::Perfil { perfil: p });
                }
                let name = std::path::Path::new(&path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let n = changed_bytes(&ch);
                let item = self.push_history(format!("restaurar backup {name}"), None, ch);
                self.emit(Event::Gravado { perfil: self.active, rotulo: item.rotulo, bytes: n, desfeito: false });
                Ok(json!({ "bytes": n, "detalhes": msgs }))
            }
            Request::CopyProfile { from, to } => {
                if from >= NUM_PROFILES || to >= NUM_PROFILES || from == to {
                    return Err("perfis inválidos".into());
                }
                let src = self.profile(from)?.clone();
                let targets: Vec<(Region, Vec<u8>)> = Region::WRITABLE
                    .iter()
                    .map(|&r| {
                        let mut d = src.get(r).to_vec();
                        if r == Region::Func {
                            d[DEBUG_BYTE] &= !DEBUG_BIT;
                        }
                        (r, d)
                    })
                    .collect();
                self.commit(to, format!("copiar perfil {} → {}", from + 1, to + 1), targets)
            }
            Request::ExportProfile { profile, name } => {
                let pb = self.profile(profile)?.clone();
                Ok(snapshot::export_profile(&pb, profile, &name))
            }
            Request::DiffFile { profile, path } => {
                let s = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
                let v: Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
                let cur = self.profile(profile)?.clone();
                let t = snapshot::profile_target(&v, &cur, true)?;
                Ok(json!(crate::model::profile::diff_readable(&cur, &t)))
            }
            Request::FactoryReset => {
                let snap = self.snapshot()?;
                let p = snapshot::save_snapshot(&snap, "antes-do-reset")?;
                self.stop_debug();
                self.dev()?.factory_reset().map_err(|e| e.to_string())?;
                std::thread::sleep(Duration::from_millis(1500));
                for q in 0..NUM_PROFILES {
                    self.load_profile(q)?;
                    self.emit(Event::Perfil { perfil: q });
                }
                self.undo.clear();
                self.redo.clear();
                self.emit_history();
                Ok(json!({ "backup": p.display().to_string() }))
            }
            Request::Shutdown => Ok(Value::Null),
        }
    }

    fn snapshot(&mut self) -> Result<Snapshot, String> {
        let dev = self.dev()?;
        Snapshot::read_all(dev).map_err(|e| e.to_string())
    }

    fn edit(&mut self, profile: usize, edit: Edit) -> Reply {
        let pb = self.profile(profile)?;
        if !pb.is_initialized() && !matches!(edit, Edit::AplicarPerfil { .. }) {
            return Err(format!("o perfil {} não está inicializado no teclado", profile + 1));
        }
        let mut plan = ops::plan(&edit, pb)?;
        for (r, d) in plan.targets.iter_mut() {
            self.keep_debug_bit(profile, *r, 0, d);
        }
        self.commit(profile, plan.label, plan.targets)
    }

    fn commit(&mut self, profile: usize, label: String, targets: Vec<(Region, Vec<u8>)>) -> Reply {
        self.profile(profile)?;
        let mut cur = self.cache[profile].take().unwrap();
        let res = match self.dev.as_mut() {
            Some(d) => write_targets(d, profile, &mut cur, &targets).map_err(|e| e.to_string()),
            None => Err("teclado desconectado".into()),
        };
        self.cache[profile] = Some(cur);
        let ch = match res {
            Ok(c) => c,
            Err(e) => {
                // parte pode ter sido gravada: recarrega para refletir o real
                let _ = self.load_profile(profile);
                self.emit(Event::Perfil { perfil: profile });
                return Err(e);
            }
        };
        let n = changed_bytes(&ch);
        let item = self.push_history(label.clone(), Some(profile), ch);
        self.emit(Event::Perfil { perfil: profile });
        self.emit(Event::Gravado { perfil: profile, rotulo: label.clone(), bytes: n, desfeito: false });
        Ok(json!({ "rotulo": label, "bytes": n, "id": item.id }))
    }

    fn state_json(&self) -> Value {
        json!({
            "conectado": self.dev.is_some(),
            "caminho": self.path,
            "info": self.info,
            "ativo": self.active,
            "erro": self.last_error,
            "carregados": self.cache.iter().take(NUM_PROFILES).map(|c| c.is_some()).collect::<Vec<_>>(),
            "ao_vivo": { "leds": self.live_leds, "profundidade": self.live_depth, "calibrando": self.calibrating },
        })
    }
}

fn sanitize(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    if t.is_empty() { "manual".into() } else { t }
}

/// Visão completa de um perfil para a interface.
pub fn profile_view(pb: &ProfileBytes, p: usize) -> Value {
    let f = pb.get(Region::Func);
    let code_json = |c: keycode::Code| {
        json!({ "code": c, "nome": keycode::name(c), "rotulo": keycode::label(c), "cat": keycode::category(c), "perigo": keycode::is_dangerous(c) })
    };
    let keys: Vec<Value> = KEYS
        .iter()
        .enumerate()
        .map(|(i, k)| {
            json!({
                "i": i,
                "nome": k.name,
                "x": k.x, "y": k.y, "w": k.w,
                "curso": pb.trigger(i),
                "bruto_curso": &pb.get(Region::Triggers)[i * 8..i * 8 + 8],
                "cor": pb.color(i),
                "mapa": (0..4).map(|l| code_json(pb.key_code(l, i))).collect::<Vec<_>>(),
                "fabrica": (0..4).map(|l| pb.default_code(l, i).map(code_json)).collect::<Vec<_>>(),
            })
        })
        .collect();
    let macro_list = macros::decode(pb.get(Region::Macros));
    json!({
        "perfil": p,
        "inicializado": pb.is_initialized(),
        "luz": func::decode_light(f),
        "desempenho": func::decode_performance(f),
        "depuracao": func::debug_on(f),
        "teclas": keys,
        "avancadas": advanced::scan(pb.get(Region::Keys), pb.get(Region::Dks), pb.get(Region::Mt), pb.get(Region::Tgl), NUM_KEYS),
        "macros": &macro_list[..macros::APP_MACROS],
        "macros_uso": { "usado": macros::used_bytes(&macro_list), "total": macros::REGION },
        "func_bruto": f,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::mock::MockFirmware;
    use std::sync::Mutex;

    fn mock_session() -> (Session, MockFirmware, Arc<Mutex<Vec<Event>>>) {
        let fx = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/original.json");
        let snap = Snapshot::load(std::path::Path::new(fx)).unwrap();
        let fw = MockFirmware::new();
        let regs: Vec<_> = (0..4).map(|p| snap.profiles[&p].regs.clone()).collect();
        fw.load(&regs);
        let events = Arc::new(Mutex::new(Vec::new()));
        let ev2 = events.clone();
        let fw2 = fw.clone();
        let s = Session::start(
            Arc::new(move |e| ev2.lock().unwrap().push(e)),
            Some(Box::new(move || Some(Box::new(fw2.clone()) as Box<dyn Transport>))),
        );
        // espera conectar
        for _ in 0..200 {
            if s.call(Request::State).unwrap()["conectado"] == true {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        (s, fw, events)
    }

    #[test]
    fn edit_undo_redo_round_trip_on_mock() {
        let (s, fw, _ev) = mock_session();
        let mem0 = fw.state.lock().unwrap().mem.clone();
        let r = s
            .call(Request::Edit { profile: 1, edit: Edit::Cores { teclas: vec![0, 1], cor: "#123456".into() } })
            .unwrap();
        assert_eq!(r["bytes"], 6);
        let v = s.call(Request::Profile(1)).unwrap();
        assert_eq!(v["teclas"][0]["cor"], "#123456");
        s.call(Request::Undo).unwrap();
        assert_eq!(fw.state.lock().unwrap().mem, mem0);
        s.call(Request::Redo).unwrap();
        assert_eq!(s.call(Request::Profile(1)).unwrap()["teclas"][1]["cor"], "#123456");
        assert!(s.call(Request::Redo).is_err());
    }

    #[test]
    fn debug_bit_never_leaks_into_history() {
        let (s, fw, _ev) = mock_session();
        s.call(Request::LiveDepth(true)).unwrap();
        let p = s.call(Request::State).unwrap()["ativo"].as_u64().unwrap() as usize;
        s.call(Request::Edit { profile: p, edit: Edit::Luz { patch: func::LightPatch { brilho: Some(33), ..Default::default() } } }).unwrap();
        s.call(Request::LiveDepth(false)).unwrap();
        s.call(Request::Undo).unwrap();
        let m = fw.state.lock().unwrap().mem[&sub::FUNC_R].clone();
        assert_eq!(m[64 * p + DEBUG_BYTE] & DEBUG_BIT, 0);
        assert_eq!(m[64 * p + 9], 0); // brilho original do perfil 1 = 0
    }
}
