#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use m30he_core::model::{func, keycode, layout, macros, trigger};
use m30he_core::ops::Edit;
use m30he_core::session::{Request, Session};
use m30he_core::snapshot::{self, Snapshot};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use tauri::{Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

type R = Result<Value, String>;

struct App {
    s: Session,
}

#[tauri::command]
async fn estado(app: State<'_, App>) -> R {
    app.s.call(Request::State)
}

#[tauri::command]
async fn perfil(app: State<'_, App>, perfil: usize) -> R {
    app.s.call(Request::Profile(perfil))
}

#[tauri::command]
async fn editar(app: State<'_, App>, perfil: usize, edicao: Value) -> R {
    let edit: Edit = serde_json::from_value(edicao).map_err(|e| format!("edição inválida: {e}"))?;
    app.s.call(Request::Edit { profile: perfil, edit })
}

#[tauri::command]
async fn desfazer(app: State<'_, App>) -> R {
    app.s.call(Request::Undo)
}

#[tauri::command]
async fn refazer(app: State<'_, App>) -> R {
    app.s.call(Request::Redo)
}

#[tauri::command]
async fn historico(app: State<'_, App>) -> R {
    app.s.call(Request::History)
}

#[tauri::command]
async fn recarregar(app: State<'_, App>) -> R {
    app.s.call(Request::Reload)
}

#[tauri::command]
async fn ao_vivo(app: State<'_, App>, tipo: String, ligado: bool) -> R {
    match tipo.as_str() {
        "leds" => app.s.call(Request::LiveLeds(ligado)),
        "profundidade" => app.s.call(Request::LiveDepth(ligado)),
        "calibracao" => app.s.call(Request::Calibration(ligado)),
        _ => Err("tipo inválido".into()),
    }
}

#[tauri::command]
async fn backup(app: State<'_, App>, tag: String) -> R {
    app.s.call(Request::Backup { tag })
}

fn in_config(path: &str) -> Result<PathBuf, String> {
    let p = Path::new(path).canonicalize().map_err(|e| e.to_string())?;
    let base = snapshot::config_dir().canonicalize().map_err(|e| e.to_string())?;
    if !p.starts_with(&base) {
        return Err("arquivo fora da pasta do m30he".into());
    }
    Ok(p)
}

#[tauri::command]
async fn restaurar(app: State<'_, App>, caminho: String, perfis: Option<Vec<usize>>) -> R {
    app.s.call(Request::Restore { path: caminho, profiles: perfis })
}

#[tauri::command]
async fn copiar_perfil(app: State<'_, App>, de: usize, para: usize) -> R {
    app.s.call(Request::CopyProfile { from: de, to: para })
}

#[tauri::command]
async fn reset_fabrica(app: State<'_, App>) -> R {
    app.s.call(Request::FactoryReset)
}

#[tauri::command]
fn catalogo() -> R {
    Ok(json!({
        "keycodes": keycode::catalog(),
        "efeitos": func::EFFECTS,
        "layout": layout::KEYS,
        "switches": trigger::SWITCHES.iter().map(|(n, t)| json!({"nome": n, "curso": *t as f64 / 100.0})).collect::<Vec<_>>(),
        "macros_capacidade": macros::capacity_actions(),
    }))
}

#[tauri::command]
fn nome_keycode(code: [u8; 3]) -> R {
    Ok(json!({ "nome": keycode::name(code), "rotulo": keycode::label(code), "cat": keycode::category(code) }))
}

#[tauri::command]
fn interpretar_keycode(texto: String) -> R {
    keycode::parse(&texto).map(|c| json!(c))
}

fn file_entry(name: String, p: PathBuf) -> Value {
    let meta = std::fs::metadata(&p).ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let v: Value = std::fs::read_to_string(&p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
    json!({
        "nome": name,
        "caminho": p.display().to_string(),
        "tamanho": size,
        "criado": v.get("criado").or(v.get("exportado")).cloned().unwrap_or(Value::Null),
        "titulo": v.get("nome").cloned().unwrap_or(Value::Null),
        "de_perfil": v.get("de_perfil").cloned().unwrap_or(Value::Null),
        "luz": v.get("luz").cloned().unwrap_or(Value::Null),
    })
}

#[tauri::command]
fn arquivos() -> R {
    let mut b: Vec<Value> = snapshot::list_backups().into_iter().map(|(n, p)| file_entry(n, p)).collect();
    b.reverse();
    let p: Vec<Value> = snapshot::list_profiles().into_iter().map(|(n, p)| file_entry(n, p)).collect();
    Ok(json!({ "backups": b, "perfis": p, "pasta": snapshot::config_dir().display().to_string() }))
}

#[tauri::command]
async fn salvar_na_biblioteca(app: State<'_, App>, perfil: usize, nome: String) -> R {
    let v = app.s.call(Request::ExportProfile { profile: perfil, name: nome.clone() })?;
    let safe: String = nome.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    let path = snapshot::profile_dir().join(format!("{}.json", if safe.is_empty() { "perfil".into() } else { safe }));
    snapshot::save_json(&v, &path).map_err(|e| e.to_string())?;
    Ok(json!({ "caminho": path.display().to_string() }))
}

#[tauri::command]
fn excluir_arquivo(caminho: String) -> R {
    let p = in_config(&caminho)?;
    if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("original")) {
        return Err("o backup original não pode ser apagado por aqui".into());
    }
    std::fs::remove_file(p).map_err(|e| e.to_string())?;
    Ok(Value::Null)
}

#[tauri::command]
fn ler_arquivo(caminho: String) -> R {
    let s = std::fs::read_to_string(&caminho).map_err(|e| e.to_string())?;
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

#[tauri::command]
async fn comparar_arquivo(app: State<'_, App>, perfil: usize, caminho: String) -> R {
    let v = ler_arquivo(caminho.clone())?;
    if v.get("formato").and_then(|f| f.as_str()) == Some("m30he-backup/1") || v.get("profiles").is_some() {
        // backup: compara o mesmo perfil do backup com o teclado
        let snap = Snapshot::from_json(&v)?;
        let pb = snap.profiles.get(&perfil).ok_or("o backup não tem este perfil")?;
        let exp = snapshot::export_profile(pb, perfil, "");
        let tmp = std::env::temp_dir().join(format!("m30he-cmp-{}.json", std::process::id()));
        snapshot::save_json(&exp, &tmp).map_err(|e| e.to_string())?;
        let r = app.s.call(Request::DiffFile { profile: perfil, path: tmp.display().to_string() });
        let _ = std::fs::remove_file(tmp);
        return r;
    }
    app.s.call(Request::DiffFile { profile: perfil, path: caminho })
}

#[tauri::command]
async fn exportar_arquivo(handle: tauri::AppHandle, app: State<'_, App>, perfil: usize, nome: String) -> R {
    let v = app.s.call(Request::ExportProfile { profile: perfil, name: nome.clone() })?;
    let file = handle
        .dialog()
        .file()
        .set_title("Exportar perfil")
        .set_file_name(format!("{}.json", if nome.is_empty() { format!("m30he-perfil{}", perfil + 1) } else { nome }))
        .add_filter("Perfil M30 HE", &["json"])
        .blocking_save_file();
    let Some(f) = file else { return Ok(Value::Null) };
    let p = f.into_path().map_err(|e| e.to_string())?;
    snapshot::save_json(&v, &p).map_err(|e| e.to_string())?;
    Ok(json!({ "caminho": p.display().to_string() }))
}

#[tauri::command]
async fn escolher_arquivo(handle: tauri::AppHandle) -> R {
    let file = handle.dialog().file().set_title("Abrir perfil ou backup").add_filter("JSON", &["json"]).blocking_pick_file();
    let Some(f) = file else { return Ok(Value::Null) };
    let p = f.into_path().map_err(|e| e.to_string())?;
    Ok(json!(p.display().to_string()))
}

// ------------------------------------------------------------------ guardião (serviço systemd do usuário)
const UNIT: &str = "m30he-guardiao.service";

fn systemctl(args: &[&str]) -> (bool, String) {
    match Command::new("systemctl").arg("--user").args(args).output() {
        Ok(o) => (o.status.success(), String::from_utf8_lossy(&o.stdout).trim().to_string()),
        Err(e) => (false, e.to_string()),
    }
}

#[tauri::command]
fn guardiao_estado() -> R {
    let path = m30he_core::guardian::state_path();
    let criado = Snapshot::load(&path).ok().map(|s| s.created);
    let (_, ativo) = systemctl(&["is-active", UNIT]);
    let (_, hab) = systemctl(&["is-enabled", UNIT]);
    let log = Command::new("journalctl")
        .args(["--user", "-u", UNIT, "-n", "12", "--no-pager", "-o", "cat"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    Ok(json!({
        "definido": criado.is_some(),
        "criado": criado,
        "ativo": ativo == "active",
        "habilitado": hab == "enabled",
        "log": log.lines().map(String::from).collect::<Vec<_>>(),
    }))
}

#[tauri::command]
async fn guardiao_definir(app: State<'_, App>) -> R {
    // usa a sessão (que já está com o teclado aberto) para ler os perfis 1–3
    let tmp = app.s.call(Request::Backup { tag: "referencia-guardiao".into() })?;
    let src = tmp["caminho"].as_str().ok_or("falha ao ler")?;
    let snap = Snapshot::load(Path::new(src))?;
    let mut s3 = snap.clone();
    s3.profiles.retain(|p, _| *p < 3);
    snapshot::save_json(&s3.to_json(), &m30he_core::guardian::state_path()).map_err(|e| e.to_string())?;
    guardiao_estado()
}

#[tauri::command]
fn guardiao_ligar(ligado: bool) -> R {
    let (ok, out) = if ligado { systemctl(&["enable", "--now", UNIT]) } else { systemctl(&["disable", "--now", UNIT]) };
    if !ok {
        return Err(format!("systemctl falhou: {out}"));
    }
    guardiao_estado()
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let emit = Arc::new(move |ev: m30he_core::session::Event| {
                let _ = handle.emit("m30he", ev);
            });
            app.manage(App { s: Session::start(emit, None) });
            Ok(())
        })
        .on_window_event(|win, ev| {
            if let tauri::WindowEvent::CloseRequested { .. } = ev {
                // desliga modos ao vivo (bit de depuração) antes de sair
                let _ = win.state::<App>().s.call(Request::Shutdown);
            }
        })
        .invoke_handler(tauri::generate_handler![
            estado,
            perfil,
            editar,
            desfazer,
            refazer,
            historico,
            recarregar,
            ao_vivo,
            backup,
            restaurar,
            copiar_perfil,
            reset_fabrica,
            catalogo,
            nome_keycode,
            interpretar_keycode,
            arquivos,
            salvar_na_biblioteca,
            excluir_arquivo,
            ler_arquivo,
            comparar_arquivo,
            exportar_arquivo,
            escolher_arquivo,
            guardiao_estado,
            guardiao_definir,
            guardiao_ligar,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o app");
}
