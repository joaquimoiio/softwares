//! Testes no teclado de verdade (rodar com `cargo test -- --ignored`).
//! Só mexe no perfil 3 e desfaz tudo; no fim a memória tem que estar idêntica.

use m30he_core::model::func::{DEBUG_BIT, DEBUG_BYTE};
use m30he_core::ops::Edit;
use m30he_core::protocol::Region;
use m30he_core::session::{Event, Request, Session};
use m30he_core::snapshot::Snapshot;
use m30he_core::Device;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn snapshot() -> Snapshot {
    let mut d = Device::open().expect("teclado");
    Snapshot::read(&mut d, &[0, 1, 2]).unwrap()
}

#[test]
#[ignore]
fn session_edit_undo_redo_live_on_real_keyboard() {
    let before = snapshot();
    let events = Arc::new(Mutex::new(Vec::<Event>::new()));
    let ev = events.clone();
    let s = Session::start(Arc::new(move |e| ev.lock().unwrap().push(e)), None);
    for _ in 0..100 {
        let st = s.call(Request::State).unwrap();
        if st["conectado"] == true && st["carregados"].as_array().unwrap().iter().all(|x| x == true) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let p = 2; // perfil 3
    let v = s.call(Request::Profile(p)).unwrap();
    let old = v["teclas"][0]["cor"].as_str().unwrap().to_string();
    let new = if old == "#123456" { "#654321" } else { "#123456" };
    let r = s.call(Request::Edit { profile: p, edit: Edit::Cores { teclas: vec![0], cor: new.into() } }).unwrap();
    assert_eq!(r["bytes"].as_u64().unwrap() > 0, true);
    assert_eq!(s.call(Request::Profile(p)).unwrap()["teclas"][0]["cor"], new);
    // confere direto no teclado, por fora da sessão
    let mid = snapshot();
    let want: [u8; 3] = if new == "#123456" { [0x12, 0x34, 0x56] } else { [0x65, 0x43, 0x21] };
    assert_eq!(&mid.profiles[&p].get(Region::Colors)[0..3], &want);
    s.call(Request::Undo).unwrap();
    s.call(Request::Redo).unwrap();
    s.call(Request::Undo).unwrap();

    // modo de profundidade liga e desliga o bit de depuração no perfil ativo
    s.call(Request::LiveDepth(true)).unwrap();
    let act = s.call(Request::State).unwrap()["ativo"].as_u64().unwrap() as usize;
    let on = snapshot();
    assert_ne!(on.profiles[&act].get(Region::Func)[DEBUG_BYTE] & DEBUG_BIT, 0);
    std::thread::sleep(Duration::from_millis(300));
    s.call(Request::LiveDepth(false)).unwrap();
    s.call(Request::Shutdown).unwrap();

    let after = snapshot();
    for p in 0..3 {
        for r in Region::ALL {
            assert_eq!(after.profiles[&p].get(r), before.profiles[&p].get(r), "perfil {p} {}", r.key());
        }
    }
    let evs = events.lock().unwrap();
    assert!(evs.iter().any(|e| matches!(e, Event::Gravado { desfeito: true, .. })));
}
