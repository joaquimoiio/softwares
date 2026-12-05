#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde_json::{json, Value};
use std::sync::Arc;
use tauri::{Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use wlmouse_core::backup;
use wlmouse_core::edicao::Edicao;
use wlmouse_core::macros::Macro;
use wlmouse_core::model::{self, Receptor};
use wlmouse_core::session::{Evento, Pedido, Session};
use wlmouse_core::teclas;

type R = Result<Value, String>;

struct App {
    s: Session,
}

#[tauri::command]
async fn estado(app: State<'_, App>) -> R {
    app.s.call(Pedido::Estado)
}

#[tauri::command]
async fn perfil(app: State<'_, App>, perfil: usize) -> R {
    app.s.call(Pedido::Perfil(perfil))
}

#[tauri::command]
async fn editar(app: State<'_, App>, perfil: usize, edicao: Value) -> R {
    let edicao: Edicao = serde_json::from_value(edicao).map_err(|e| format!("edição inválida: {e}"))?;
    app.s.call(Pedido::Editar { perfil, edicao })
}

#[tauri::command]
async fn desfazer(app: State<'_, App>) -> R {
    app.s.call(Pedido::Desfazer)
}

#[tauri::command]
async fn refazer(app: State<'_, App>) -> R {
    app.s.call(Pedido::Refazer)
}

#[tauri::command]
async fn recarregar(app: State<'_, App>) -> R {
    app.s.call(Pedido::Recarregar)
}

#[tauri::command]
async fn ativar_perfil(app: State<'_, App>, perfil: usize) -> R {
    app.s.call(Pedido::AtivarPerfil(perfil))
}

#[tauri::command]
async fn nomes(app: State<'_, App>) -> R {
    app.s.call(Pedido::Nomes)
}

#[tauri::command]
async fn nome_perfil(app: State<'_, App>, perfil: usize, nome: String) -> R {
    app.s.call(Pedido::NomePerfil { perfil, nome })
}

#[tauri::command]
async fn receptor(app: State<'_, App>) -> R {
    app.s.call(Pedido::Receptor)
}

#[tauri::command]
async fn gravar_receptor(app: State<'_, App>, receptor: Receptor) -> R {
    app.s.call(Pedido::GravarReceptor(receptor))
}

#[tauri::command]
async fn macros(app: State<'_, App>) -> R {
    app.s.call(Pedido::Macros)
}

#[tauri::command]
async fn gravar_macro(app: State<'_, App>, dados: Macro) -> R {
    app.s.call(Pedido::GravarMacro(dados))
}

#[tauri::command]
async fn apagar_macro(app: State<'_, App>, id: u8) -> R {
    app.s.call(Pedido::ApagarMacro(id))
}

#[tauri::command]
async fn bateria(app: State<'_, App>) -> R {
    app.s.call(Pedido::Bateria)
}

#[tauri::command]
async fn backup_agora(app: State<'_, App>, etiqueta: String) -> R {
    app.s.call(Pedido::Backup { etiqueta })
}

#[tauri::command]
fn backups() -> R {
    let mut lista: Vec<Value> = backup::listar()
        .into_iter()
        .map(|p| {
            let b = backup::abrir(&p).ok();
            json!({
                "caminho": p.display().to_string(),
                "nome": p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
                "criado": b.as_ref().map(|b| b.criado.clone()),
                "firmware": b.as_ref().and_then(|b| b.firmware.clone()),
                "valido": b.is_some(),
            })
        })
        .collect();
    // mais novo primeiro (o nome começa pela etiqueta, então ordena pela data salva)
    lista.sort_by(|a, b| b["criado"].as_str().unwrap_or("").cmp(a["criado"].as_str().unwrap_or("")));
    Ok(json!({ "pasta": backup::pasta_backups().display().to_string(), "lista": lista }))
}

#[tauri::command]
async fn ler_backup(app: State<'_, App>, caminho: String) -> R {
    app.s.call(Pedido::LerBackup { caminho })
}

#[tauri::command]
async fn restaurar(app: State<'_, App>, caminho: String, perfis: Option<Vec<usize>>) -> R {
    app.s.call(Pedido::Restaurar { caminho, perfis })
}

#[tauri::command]
async fn copiar_perfil(app: State<'_, App>, de: usize, para: usize) -> R {
    app.s.call(Pedido::CopiarPerfil { de, para })
}

#[tauri::command]
async fn reset_perfil(app: State<'_, App>, perfil: usize) -> R {
    app.s.call(Pedido::ResetPerfil(perfil))
}

#[tauri::command]
async fn reset_fabrica(app: State<'_, App>) -> R {
    app.s.call(Pedido::ResetFabrica)
}

#[tauri::command]
async fn teste(app: State<'_, App>, ligado: bool) -> R {
    app.s.call(Pedido::Teste(ligado))
}

#[tauri::command]
fn catalogo() -> R {
    let funcoes: Vec<Value> = model::catalogo().into_iter().map(|(g, f)| json!({ "grupo": g, "funcao": f })).collect();
    Ok(json!({ "funcoes": funcoes }))
}

#[tauri::command]
fn nome_tecla(uso: u8) -> R {
    Ok(json!(teclas::nome(uso)))
}

#[tauri::command]
fn descrever(funcao: model::Funcao) -> R {
    Ok(json!(funcao.descrever()))
}

#[tauri::command]
async fn exportar(handle: tauri::AppHandle, app: State<'_, App>) -> R {
    let v = app.s.call(Pedido::Backup { etiqueta: "exportado".into() })?;
    let origem = v["caminho"].as_str().ok_or("falha ao gerar o backup")?.to_string();
    let destino = handle
        .dialog()
        .file()
        .set_title("Exportar configuração do Beast Max")
        .set_file_name("beast-max.json")
        .add_filter("Configuração do Beast Max", &["json"])
        .blocking_save_file();
    let Some(f) = destino else { return Ok(Value::Null) };
    let p = f.into_path().map_err(|e| e.to_string())?;
    std::fs::copy(&origem, &p).map_err(|e| e.to_string())?;
    Ok(json!({ "caminho": p.display().to_string() }))
}

#[tauri::command]
async fn escolher_arquivo(handle: tauri::AppHandle) -> R {
    let f = handle.dialog().file().set_title("Abrir configuração do Beast Max").add_filter("JSON", &["json"]).blocking_pick_file();
    let Some(f) = f else { return Ok(Value::Null) };
    Ok(json!(f.into_path().map_err(|e| e.to_string())?.display().to_string()))
}

#[tauri::command]
fn abrir_pasta() -> R {
    let p = backup::pasta_backups();
    std::fs::create_dir_all(&p).map_err(|e| e.to_string())?;
    std::process::Command::new("xdg-open").arg(&p).spawn().map_err(|e| e.to_string())?;
    Ok(Value::Null)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let emit = Arc::new(move |ev: Evento| {
                let _ = handle.emit("wlmouse", ev);
            });
            app.manage(App { s: Session::start(emit) });
            Ok(())
        })
        .on_window_event(|win, ev| {
            if let tauri::WindowEvent::CloseRequested { .. } = ev {
                let _ = win.state::<App>().s.call(Pedido::Sair);
            }
        })
        .invoke_handler(tauri::generate_handler![
            estado,
            perfil,
            editar,
            desfazer,
            refazer,
            recarregar,
            ativar_perfil,
            nomes,
            nome_perfil,
            receptor,
            gravar_receptor,
            macros,
            gravar_macro,
            apagar_macro,
            bateria,
            backup_agora,
            backups,
            ler_backup,
            restaurar,
            copiar_perfil,
            reset_perfil,
            reset_fabrica,
            teste,
            catalogo,
            nome_tecla,
            descrever,
            exportar,
            escolher_arquivo,
            abrir_pasta,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o app");
}
