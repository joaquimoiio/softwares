//! Testes de ponta a ponta contra o mouse simulado.

use std::sync::{Arc, Mutex};
use std::time::Duration;
use wlmouse_core::device::{Device, Erro};
use wlmouse_core::edicao::Edicao;
use wlmouse_core::macros::{Evento, Macro};
use wlmouse_core::model::*;
use wlmouse_core::session::{Evento as Ev, Pedido, Session};
use wlmouse_core::simulado::MouseSimulado;
use wlmouse_core::transport::Ligacao;

fn config_temporaria() {
    let d = std::env::temp_dir().join(format!("wlmouse-teste-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::env::set_var("XDG_CONFIG_HOME", &d);
}

fn aparelho() -> (Device, MouseSimulado) {
    let sim = MouseSimulado::new();
    let mut d = Device::new(Box::new(sim.clone()), Ligacao::Receptor8k);
    d.tempos.espera = Duration::from_millis(20);
    d.tempos.intervalo = Duration::from_micros(50);
    (d, sim)
}

#[test]
fn le_o_perfil_padrao() {
    let (mut d, _) = aparelho();
    let p = d.ler_perfil(0).unwrap();
    assert_eq!(p.polling, 1000);
    assert_eq!(p.lod, 1.0);
    assert_eq!(p.sono, 1);
    assert_eq!(p.estagios.len(), 5);
    assert_eq!(p.estagios[2].x, 1600);
    assert_eq!(p.dpi_ativo, 2);
    assert_eq!(p.estagios[1].cor, "#0000ff");
    assert_eq!(p.botoes[0].nome, "Clique esquerdo");
    assert_eq!(p.botoes[3].nome, "Avançar");
    assert_eq!(p.botoes[4].nome, "Voltar");
    assert_eq!(d.bateria().unwrap(), (82, false));
    assert_eq!(d.perfil_ativo().unwrap(), 0);
}

#[test]
fn grava_confere_e_desfaz_cada_campo() {
    let (mut d, sim) = aparelho();
    let mut p = d.ler_perfil(1).unwrap();
    let edicoes = vec![
        Edicao::Polling { valor: 8000 },
        Edicao::Lod { valor: 0.7 },
        Edicao::Sono { valor: 5 },
        Edicao::Sono { valor: 0 },
        Edicao::Debounce { valor: 4 },
        Edicao::Angulo { valor: -5 },
        Edicao::MotionSync { valor: true },
        Edicao::AltaVelocidade { valor: true },
        Edicao::Turbo { valor: true },
        Edicao::Ripple { valor: true },
        Edicao::Snap { valor: true },
        Edicao::Combinacao { valor: false },
        Edicao::DpiAtivo { valor: 0 },
        Edicao::Botao { botao: 3, valor: Funcao { tipo: TipoFuncao::Tecla, valor: 0x06, mods: 1, modo: 0, vezes: 0, dpi: 0, bruto: vec![], nome: String::new() } },
    ];
    for mut e in edicoes {
        let antes = p.clone();
        e.validar(&p, &[125, 250, 500, 1000, 2000, 4000, 8000]).unwrap();
        e.aplicar(&mut d, 1, &mut p).unwrap();
        // o espelho bate com uma leitura completa
        assert_eq!(d.ler_perfil(1).unwrap(), p, "depois de {e:?}");
        // e as inversas voltam ao estado anterior
        let mut volta = p.clone();
        for inv in e.inversas(&antes) {
            inv.aplicar(&mut d, 1, &mut volta).unwrap();
        }
        assert_eq!(d.ler_perfil(1).unwrap(), antes, "desfazendo {e:?}");
        e.aplicar(&mut d, 1, &mut p).unwrap();
    }
    assert_eq!(p.botoes[3].nome, "Ctrl+C");
    // pacote exato do site oficial para Avançar = Ctrl+C no perfil 2
    let st = sim.st.lock().unwrap();
    assert!(st.recebidos.iter().any(|f| f[..13] == [0, 0, 2, 7, 3, 0, 2, 5, 0, 4, 2, 1, 6]));
    // 8000 Hz: 00 00 02 02 01 00 02 80
    assert!(st.recebidos.iter().any(|f| f[..8] == [0, 0, 2, 2, 1, 0, 2, 0x80]));
    // perfil 1 intacto
    drop(st);
    assert_eq!(d.ler_perfil(0).unwrap().polling, 1000);
}

#[test]
fn turbo_exige_alta_velocidade_e_desligar_leva_o_turbo() {
    let (mut d, _) = aparelho();
    let mut p = d.ler_perfil(0).unwrap();
    let mut t = Edicao::Turbo { valor: true };
    assert!(t.validar(&p, &[1000]).is_err());
    Edicao::AltaVelocidade { valor: true }.aplicar(&mut d, 0, &mut p).unwrap();
    Edicao::Turbo { valor: true }.aplicar(&mut d, 0, &mut p).unwrap();
    let antes = p.clone();
    let off = Edicao::AltaVelocidade { valor: false };
    off.aplicar(&mut d, 0, &mut p).unwrap();
    assert!(!p.turbo && !p.alta_velocidade);
    for inv in off.inversas(&antes) {
        inv.aplicar(&mut d, 0, &mut p).unwrap();
    }
    assert!(p.turbo && p.alta_velocidade);
}

#[test]
fn estagios_de_dpi() {
    let (mut d, sim) = aparelho();
    let mut p = d.ler_perfil(0).unwrap();
    // 4 estágios 400/800/1600/3200 com cores do exemplo do site
    let est: Vec<Estagio> = [(400, "#ff0000"), (800, "#0000ff"), (1600, "#00ff00"), (3200, "#ff00ff")]
        .iter()
        .map(|&(v, c)| Estagio { x: v, y: v, cor: c.into() })
        .collect();
    let mut e = Edicao::Estagios { valor: est.clone() };
    e.validar(&p, &[]).unwrap();
    e.aplicar(&mut d, 0, &mut p).unwrap();
    {
        let st = sim.st.lock().unwrap();
        let f = st.recebidos.iter().rev().find(|f| f[4] == 1 && f[5] == 1).unwrap();
        assert_eq!(&f[..24], &[0, 0, 2, 0x1A, 1, 1, 1, 4, 1, 0x90, 1, 0x90, 3, 0x20, 3, 0x20, 6, 0x40, 6, 0x40, 0x0C, 0x80, 0x0C, 0x80]);
    }
    // reduzir para 2 com o estágio 3 ativo: o ativo vai para o último
    let mut e = Edicao::Estagios { valor: est[..2].to_vec() };
    e.validar(&p, &[]).unwrap();
    e.aplicar(&mut d, 0, &mut p).unwrap();
    assert_eq!(p.dpi_ativo, 1);
    assert_eq!(d.ler_perfil(0).unwrap(), p);
    // valores fora da faixa são ajustados ao passo de 50
    let mut e = Edicao::Estagios { valor: vec![Estagio { x: 1234, y: 99, cor: "#ABCDEF".into() }] };
    e.validar(&p, &[]).unwrap();
    assert_eq!(e, Edicao::Estagios { valor: vec![Estagio { x: 1200, y: 1200, cor: "#abcdef".into() }] });
}

#[test]
fn nao_deixa_sem_clique_esquerdo() {
    let (mut d, _) = aparelho();
    let p = d.ler_perfil(0).unwrap();
    let mut e = Edicao::Botao { botao: 0, valor: Funcao::mouse(2) };
    assert!(e.validar(&p, &[]).is_err());
}

#[test]
fn macros_em_varios_pedacos() {
    let (mut d, _) = aparelho();
    let mut ev = Vec::new();
    for u in 4..40u8 {
        ev.push(Evento::Tecla { uso: u, desce: true });
        ev.push(Evento::Espera { ms: 30 });
        ev.push(Evento::Tecla { uso: u, desce: false });
    }
    ev.push(Evento::Espera { ms: 1500 });
    let m = Macro { id: 2, nome: "Digitar alfabeto".into(), eventos: ev };
    d.gravar_macro(&m).unwrap();
    let lida = d.ler_macro(2).unwrap();
    assert_eq!(lida, m);
    assert_eq!(d.ids_macros().unwrap(), vec![2]);
    d.apagar_macro(2).unwrap();
    assert!(d.ids_macros().unwrap().is_empty());
}

#[test]
fn mouse_dormindo() {
    let (mut d, sim) = aparelho();
    sim.st.lock().unwrap().dormindo = true;
    assert!(matches!(d.ler_perfil(0), Err(Erro::MouseAusente)));
    // o receptor responde mesmo assim
    assert!(d.versoes().receptor.is_some());
}

#[test]
fn sessao_desfaz_refaz_backup_e_restaura() {
    config_temporaria();
    let (d, sim) = aparelho();
    let eventos = Arc::new(Mutex::new(Vec::<String>::new()));
    let ev2 = eventos.clone();
    let s = Session::start_com(Arc::new(move |e: Ev| ev2.lock().unwrap().push(serde_json::to_string(&e).unwrap())), d);
    let st = s.call(Pedido::Estado).unwrap();
    assert_eq!(st["mouse"], "pronto");
    // edita
    let p = s.call(Pedido::Editar { perfil: 0, edicao: Edicao::Polling { valor: 4000 } }).unwrap();
    assert_eq!(p["polling"], 4000);
    // 8000 não existe no cabo, mas existe no 8K
    assert!(s.call(Pedido::Editar { perfil: 0, edicao: Edicao::Polling { valor: 8000 } }).is_ok());
    // backup, muda, restaura
    let b = s.call(Pedido::Backup { etiqueta: "teste".into() }).unwrap();
    let caminho = b["caminho"].as_str().unwrap().to_string();
    s.call(Pedido::Editar { perfil: 0, edicao: Edicao::Lod { valor: 2.0 } }).unwrap();
    s.call(Pedido::Desfazer).unwrap();
    assert_eq!(s.call(Pedido::Perfil(0)).unwrap()["lod"], 1.0);
    s.call(Pedido::Refazer).unwrap();
    assert_eq!(s.call(Pedido::Perfil(0)).unwrap()["lod"], 2.0);
    s.call(Pedido::Restaurar { caminho, perfis: None }).unwrap();
    let p = s.call(Pedido::Perfil(0)).unwrap();
    assert_eq!((p["polling"].as_u64(), p["lod"].as_f64()), (Some(8000), Some(1.0)));
    // copiar o perfil 1 para o 3
    s.call(Pedido::CopiarPerfil { de: 0, para: 2 }).unwrap();
    assert_eq!(s.call(Pedido::Perfil(2)).unwrap()["polling"], 8000);
    // trocar de perfil
    s.call(Pedido::AtivarPerfil(1)).unwrap();
    assert_eq!(sim.st.lock().unwrap().ativo, 2);
    // a primeira conexão salvou a cópia original
    assert!(wlmouse_core::backup::tem_original());
    let evs = eventos.lock().unwrap();
    assert!(evs.iter().any(|e| e.contains("\"gravado\"") && e.contains("Polling em 4000 Hz")));
    assert!(evs.iter().any(|e| e.contains("\"historico\"")));
    s.call(Pedido::Sair).unwrap();
}

#[test]
fn luz_do_receptor_com_resposta_zerada() {
    // o receptor real responde a gravação do efeito com A1 e cabeçalho zerado
    let (mut d, sim) = aparelho();
    let rx = Receptor { efeito: 5, brilho: 60, velocidade: 6, cor: "#ffffff".into() };
    d.gravar_receptor(&rx).unwrap();
    let lido = d.ler_receptor().unwrap();
    assert_eq!((lido.efeito, lido.velocidade, lido.cor.as_str(), lido.brilho), (5, 6, "#ffffff", 60));
    // mesmo com o mouse dormindo, a luz do receptor grava (e um erro dele não vira "mouse dormindo")
    sim.st.lock().unwrap().dormindo = true;
    d.gravar_receptor(&Receptor { efeito: 4, ..rx }).unwrap();
    assert_eq!(d.ler_receptor().unwrap().efeito, 4);
}
