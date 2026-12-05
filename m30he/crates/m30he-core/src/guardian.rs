//! Guardião: quando o teclado conecta, confere a memória dos perfis 1–3 contra uma
//! referência (`~/.config/m30he/guardiao.json`) e regrava só o que mudou.

use crate::device::Device;
use crate::model::func::{DEBUG_BIT, DEBUG_BYTE};
use crate::model::profile::ProfileBytes;
use crate::protocol::Region;
use crate::snapshot::{config_dir, save_json, Snapshot};
use crate::transport::find_hidraw;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

pub fn state_path() -> PathBuf {
    config_dir().join("guardiao.json")
}

fn log(msg: &str) {
    println!("{} {msg}", crate::snapshot::now_str());
}

/// Um trecho gravado: perfil, região, offset, bytes antigos e novos.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Change {
    pub profile: usize,
    pub region: Region,
    pub offset: usize,
    pub old: Vec<u8>,
    pub new: Vec<u8>,
}

pub fn changed_bytes(ch: &[Change]) -> usize {
    ch.iter().map(|c| c.old.iter().zip(&c.new).filter(|(a, b)| a != b).count()).sum()
}

/// Grava as regiões-alvo de um perfil (só os pedaços diferentes, conferidos) e atualiza o cache.
pub fn write_targets(
    dev: &mut Device,
    profile: usize,
    current: &mut ProfileBytes,
    targets: &[(Region, Vec<u8>)],
) -> crate::Result<Vec<Change>> {
    let mut out = Vec::new();
    for (r, t) in targets {
        let cur = current.get(*r).to_vec();
        if cur.len() != r.size() {
            return Err(crate::Error::Invalid(format!("{} não está carregada", r.key())));
        }
        let ch = dev.write_region_diff(*r, profile, &cur, t)?;
        for (off, old, new) in ch {
            current.get_mut(*r)[off..off + new.len()].copy_from_slice(&new);
            out.push(Change { profile, region: *r, offset: off, old, new });
        }
    }
    Ok(out)
}

/// Restaura perfis de um backup. O bit de depuração (fluxo de profundidade) nunca é
/// restaurado ligado.
pub fn restore(dev: &mut Device, snap: &Snapshot, profiles: Option<&[usize]>, mut log: impl FnMut(String)) -> crate::Result<Vec<Change>> {
    let mut all = Vec::new();
    for (&p, pb) in &snap.profiles {
        if profiles.is_some_and(|ps| !ps.contains(&p)) || p >= crate::protocol::NUM_PROFILES_MEM {
            continue;
        }
        let mut cur = ProfileBytes::default();
        let mut targets = Vec::new();
        for r in Region::WRITABLE {
            let Some(t) = pb.regs.get(&r) else { continue };
            let mut t = t.clone();
            if r == Region::Func {
                t[DEBUG_BYTE] &= !DEBUG_BIT;
            }
            cur.regs.insert(r, dev.read_region(r, p)?);
            targets.push((r, t));
        }
        let ch = write_targets(dev, p, &mut cur, &targets)?;
        let mut regs: Vec<&str> = ch.iter().map(|c| c.region.key()).collect();
        regs.dedup();
        if !regs.is_empty() {
            log(format!("perfil {}: {} atualizado", p + 1, regs.join(", ")));
        }
        all.extend(ch);
    }
    Ok(all)
}

pub fn define() -> Result<PathBuf, String> {
    let mut d = Device::open().map_err(|e| e.to_string())?;
    let snap = Snapshot::read(&mut d, &[0, 1, 2]).map_err(|e| e.to_string())?;
    let path = state_path();
    save_json(&snap.to_json(), &path).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn check_once(snap: &Snapshot) -> Result<usize, String> {
    let mut d = Device::open().map_err(|e| e.to_string())?;
    let ch = restore(&mut d, snap, None, |m| log(&format!("corrigido: {m}"))).map_err(|e| e.to_string())?;
    Ok(changed_bytes(&ch))
}

fn mtime(p: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

pub fn run(interval: Option<Duration>) -> Result<(), String> {
    let path = state_path();
    let mut snap = Snapshot::load(&path)
        .map_err(|_| format!("defina o estado primeiro: m30he guardiao --definir  (falta {})", path.display()))?;
    let mut mt = mtime(&path);
    log(&format!(
        "guardião ativo (estado de {}); verificando ao conectar{}",
        snap.created,
        interval.map(|i| format!(" e a cada {}s", i.as_secs())).unwrap_or_default()
    ));
    let (mut present, mut last) = (false, Instant::now());
    loop {
        if mtime(&path) != mt {
            match Snapshot::load(&path) {
                Ok(s) => {
                    snap = s;
                    mt = mtime(&path);
                    log("estado de referência recarregado");
                }
                Err(e) => log(&format!("falha ao recarregar: {e}")),
            }
        }
        let now_present = find_hidraw().is_some();
        let due = interval.is_some_and(|i| last.elapsed() > i);
        if now_present && (!present || due) {
            if !present {
                log("teclado conectado");
                std::thread::sleep(Duration::from_millis(1500));
            }
            match check_once(&snap) {
                Ok(0) => log("tudo certo, nada mudou"),
                Ok(n) => log(&format!("{n} byte(s) regravados")),
                Err(e) => {
                    log(&format!("falha: {e}"));
                    std::thread::sleep(Duration::from_secs(2));
                    continue;
                }
            }
            last = Instant::now();
        } else if present && !now_present {
            log("teclado desconectado");
        }
        present = now_present;
        std::thread::sleep(Duration::from_secs(2));
    }
}
