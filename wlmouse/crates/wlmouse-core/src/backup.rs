//! Backups em JSON: os 3 perfis, nomes, macros e o LED do receptor.

use crate::macros::Macro;
use crate::model::{Perfil, Receptor};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FORMATO: &str = "wlmouse-backup/1";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Backup {
    pub formato: String,
    pub criado: String,
    #[serde(default)]
    pub firmware: Option<String>,
    pub ativo: usize,
    pub perfis: Vec<Perfil>,
    #[serde(default)]
    pub nomes: Vec<String>,
    #[serde(default)]
    pub macros: Vec<Macro>,
    #[serde(default)]
    pub receptor: Option<Receptor>,
}

pub fn pasta() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("wlmouse")
}

pub fn pasta_backups() -> PathBuf {
    pasta().join("backups")
}

pub fn agora() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn salvar(b: &Backup, caminho: &Path) -> std::io::Result<()> {
    if let Some(d) = caminho.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = caminho.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(b)?)?;
    std::fs::rename(tmp, caminho)
}

pub fn abrir(caminho: &Path) -> Result<Backup, String> {
    let s = std::fs::read_to_string(caminho).map_err(|e| format!("{}: {e}", caminho.display()))?;
    let b: Backup = serde_json::from_str(&s).map_err(|e| format!("arquivo inválido: {e}"))?;
    if b.formato != FORMATO {
        return Err(format!("formato desconhecido: {}", b.formato));
    }
    Ok(b)
}

/// Novo arquivo em ~/.config/wlmouse/backups com data e uma etiqueta.
pub fn novo_caminho(etiqueta: &str) -> PathBuf {
    let tag: String = etiqueta.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '-' }).collect();
    let data = chrono::Local::now().format("%Y%m%d-%H%M%S");
    pasta_backups().join(if tag.is_empty() { format!("{data}.json") } else { format!("{tag}-{data}.json") })
}

pub fn listar() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(pasta_backups())
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect())
        .unwrap_or_default();
    v.sort();
    v.reverse();
    v
}

pub fn tem_original() -> bool {
    listar().iter().any(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("original-")))
}
