//! Backups completos (`m30he-backup/1`) e perfis legíveis (`m30he-perfil/1`) em
//! `~/.config/m30he` (ou `$M30HE_HOME`). Mesmo formato da versão Python.

use crate::device::{Device, Info, Result as DResult};
use crate::model::profile::{decode_readable, encode_readable, ProfileBytes};
use crate::protocol::{Region, NUM_PROFILES_MEM};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub fn config_dir() -> PathBuf {
    if let Ok(h) = std::env::var("M30HE_HOME") {
        return PathBuf::from(h);
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".config/m30he")
}
pub fn backup_dir() -> PathBuf {
    config_dir().join("backups")
}
pub fn profile_dir() -> PathBuf {
    config_dir().join("perfis")
}

pub fn now_str() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}
pub fn stamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub created: String,
    pub info: Option<Info>,
    pub active: Option<u8>,
    pub profiles: BTreeMap<usize, ProfileBytes>,
}

fn hexs(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn unhex(s: &str) -> Result<Vec<u8>, String> {
    if s.len() % 2 != 0 {
        return Err("hex com tamanho ímpar".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|_| "hex inválido".to_string()))
        .collect()
}

fn regs_from_json(regs: &Value) -> Result<ProfileBytes, String> {
    let mut p = ProfileBytes::default();
    for (k, v) in regs.as_object().ok_or("perfil inválido")? {
        let Some(r) = Region::from_key(k) else { continue };
        let data = match v {
            Value::String(s) => unhex(s)?,
            Value::Array(a) => a.iter().map(|x| x.as_u64().unwrap_or(0) as u8).collect(),
            _ => return Err(format!("{k}: formato inválido")),
        };
        if data.len() != r.size() {
            return Err(format!("{k}: esperado {} bytes, veio {}", r.size(), data.len()));
        }
        p.regs.insert(r, data);
    }
    Ok(p)
}

impl Snapshot {
    pub fn read(dev: &mut Device, profiles: &[usize]) -> DResult<Self> {
        let info = dev.info()?;
        let active = dev.active_profile()?;
        let mut out = BTreeMap::new();
        for &p in profiles {
            let mut pb = ProfileBytes::default();
            for r in Region::ALL {
                pb.regs.insert(r, dev.read_region(r, p)?);
            }
            out.insert(p, pb);
        }
        Ok(Self { created: now_str(), info: Some(info), active: Some(active), profiles: out })
    }

    pub fn read_all(dev: &mut Device) -> DResult<Self> {
        Self::read(dev, &(0..NUM_PROFILES_MEM).collect::<Vec<_>>())
    }

    pub fn to_json(&self) -> Value {
        let mut perfis = serde_json::Map::new();
        for (p, pb) in &self.profiles {
            let regs: serde_json::Map<String, Value> =
                pb.regs.iter().map(|(r, d)| (r.key().to_string(), json!(hexs(d)))).collect();
            perfis.insert(p.to_string(), Value::Object(regs));
        }
        json!({
            "formato": "m30he-backup/1",
            "criado": self.created,
            "info": self.info,
            "perfil_ativo": self.active,
            "perfis": perfis,
        })
    }

    pub fn from_json(v: &Value) -> Result<Self, String> {
        let mut profiles = BTreeMap::new();
        if v.get("formato").and_then(|f| f.as_str()) == Some("m30he-backup/1") {
            for (k, regs) in v["perfis"].as_object().ok_or("backup sem perfis")? {
                profiles.insert(k.parse::<usize>().map_err(|_| "perfil inválido")?, regs_from_json(regs)?);
            }
            return Ok(Self {
                created: v["criado"].as_str().unwrap_or("?").into(),
                info: serde_json::from_value(v["info"].clone()).ok(),
                active: v["perfil_ativo"].as_u64().map(|x| x as u8),
                profiles,
            });
        }
        if let Some(list) = v.get("profiles").and_then(|p| p.as_array()) {
            // formato do primeiro dump (listas de inteiros)
            for (i, regs) in list.iter().enumerate() {
                profiles.insert(i, regs_from_json(regs)?);
            }
            return Ok(Self {
                created: "?".into(),
                info: serde_json::from_value(v["info"].clone()).ok(),
                active: v["active_profile"].as_u64().map(|x| x as u8),
                profiles,
            });
        }
        Err("não é um backup do m30he".into())
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let s = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let v: Value = serde_json::from_str(&s).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::from_json(&v).map_err(|e| format!("{}: {e}", path.display()))
    }
}

pub fn save_json(v: &Value, path: &Path) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(v)?)?;
    std::fs::rename(tmp, path)
}

/// Grava um backup completo em `backups/AAAAMMDD-HHMMSS-<tag>.json` e poda os automáticos antigos.
pub fn auto_backup(dev: &mut Device, tag: &str) -> Result<PathBuf, String> {
    let snap = Snapshot::read_all(dev).map_err(|e| e.to_string())?;
    let path = backup_dir().join(format!("{}-{tag}.json", stamp()));
    save_json(&snap.to_json(), &path).map_err(|e| e.to_string())?;
    prune_backups(40);
    Ok(path)
}

pub fn save_snapshot(snap: &Snapshot, tag: &str) -> Result<PathBuf, String> {
    let path = backup_dir().join(format!("{}-{tag}.json", stamp()));
    save_json(&snap.to_json(), &path).map_err(|e| e.to_string())?;
    prune_backups(40);
    Ok(path)
}

/// Mantém os `keep` backups mais novos; nunca apaga os que começam com "original".
pub fn prune_backups(keep: usize) {
    let mut files = list_backups();
    files.retain(|f| !f.0.starts_with("original"));
    files.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, p) in files.into_iter().skip(keep) {
        let _ = std::fs::remove_file(p);
    }
}

pub fn list_backups() -> Vec<(String, PathBuf)> {
    list_json(&backup_dir())
}

pub fn list_profiles() -> Vec<(String, PathBuf)> {
    list_json(&profile_dir())
}

fn list_json(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension()? != "json" {
                return None;
            }
            Some((p.file_stem()?.to_string_lossy().to_string(), p))
        })
        .collect();
    v.sort();
    v
}

pub const WRITABLE: [Region; 8] = Region::WRITABLE;

/// Exporta um perfil em JSON legível + bytes crus (`_bruto`).
pub fn export_profile(pb: &ProfileBytes, from_profile: usize, name: &str) -> Value {
    let mut v = json!({
        "formato": "m30he-perfil/1",
        "nome": if name.is_empty() { format!("perfil{}", from_profile + 1) } else { name.into() },
        "exportado": now_str(),
        "de_perfil": from_profile + 1,
    });
    for (k, x) in decode_readable(pb).as_object().unwrap() {
        v[k] = x.clone();
    }
    let bruto: serde_json::Map<String, Value> = pb
        .regs
        .iter()
        .filter(|(r, _)| WRITABLE.contains(r))
        .map(|(r, d)| (r.key().to_string(), json!(hexs(d))))
        .collect();
    v["_bruto"] = Value::Object(bruto);
    v
}

/// Calcula os bytes-alvo de aplicar `prof` sobre o perfil atual.
pub fn profile_target(prof: &Value, current: &ProfileBytes, use_raw: bool) -> Result<ProfileBytes, String> {
    if !current.is_initialized() && prof.get("_bruto").is_none() {
        return Err("este perfil do teclado não está inicializado; use um arquivo com _bruto".into());
    }
    let mut base = ProfileBytes::default();
    for r in WRITABLE {
        base.regs.insert(r, current.get(r).to_vec());
    }
    if use_raw {
        if let Some(b) = prof.get("_bruto").and_then(|b| b.as_object()) {
            for (k, h) in b {
                if let Some(r) = Region::from_key(k).filter(|r| WRITABLE.contains(r)) {
                    let d = unhex(h.as_str().unwrap_or(""))?;
                    if d.len() != r.size() {
                        return Err(format!("_bruto.{k}: tamanho errado"));
                    }
                    base.regs.insert(r, d);
                }
            }
        }
    }
    let mut t = encode_readable(prof, &base)?;
    if let Some(dk) = current.regs.get(&Region::DefaultKeys) {
        t.regs.insert(Region::DefaultKeys, dk.clone());
    }
    Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Snapshot {
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/original.json");
        Snapshot::load(Path::new(p)).unwrap()
    }

    #[test]
    fn loads_old_list_format_and_round_trips_json() {
        let s = fixture();
        assert_eq!(s.profiles.len(), 4);
        assert!(s.profiles[&0].is_initialized());
        let again = Snapshot::from_json(&s.to_json()).unwrap();
        assert_eq!(again.profiles, s.profiles);
    }

    #[test]
    fn readable_profile_round_trips_to_identical_bytes() {
        let s = fixture();
        for p in 0..3 {
            let pb = &s.profiles[&p];
            let exp = export_profile(pb, p, "");
            let mut without_raw = exp.clone();
            without_raw.as_object_mut().unwrap().remove("_bruto");
            let t = profile_target(&without_raw, pb, true).unwrap();
            for r in WRITABLE {
                assert_eq!(t.get(r), pb.get(r), "perfil {p} região {}", r.key());
            }
        }
    }

    #[test]
    fn known_values_from_device() {
        let s = fixture();
        let pb = &s.profiles[&0];
        let v = decode_readable(pb);
        assert_eq!(v["luz"]["cor"], "#e8f3ff");
        assert_eq!(v["desempenho"]["polling_hz"], 8000);
        assert_eq!(v["teclas"]["W"]["modo"], "rt");
        assert_eq!(v["teclas"]["W"]["acionamento"], 0.35);
        assert_eq!(v["mapa"]["camada0"]["6"], "LWin");
        assert_eq!(v["mapa"]["camada0"]["G"], "Insert");
        assert_eq!(v["mapa"]["camada1"]["Q"], "Perfil1");
        assert_eq!(v["mapa"]["camada1"]["Tab"], "Reset");
    }

    #[test]
    fn diff_detects_changes() {
        let s = fixture();
        let a = &s.profiles[&0];
        let prof = json!({"luz": {"brilho": 50}, "teclas": {"W": {"acionamento": 1.0}}, "mapa": {"camada0": {"G": "G"}}});
        let b = profile_target(&prof, a, false).unwrap();
        let d = crate::model::profile::diff_readable(a, &b);
        assert_eq!(d.len(), 3, "{d:?}");
    }
}
