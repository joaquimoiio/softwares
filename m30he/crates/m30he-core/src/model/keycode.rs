//! Keycodes de 3 bytes `(tipo, c1, c2)` usados no mapa de teclas.
//!
//! * `16, mods, hid` — tecla de teclado (mods = máscara LCtrl..RWin)
//! * `240, x, y`     — funções do teclado (Fn, perfis, luz…) — tabela do firmware "keycode antigo"
//! * `48, lo, hi`    — tecla de mídia (consumer usage)
//! * `32, botões, 0` / `33, 0, ±1` — mouse
//! * `112, id, modo` — macro · `144` DKS · `145` TGL · `146` MT · `147` RS · `148` SOCD · `149` OKS
//! * `255,255,255`   — "padrão" (usa o mapa de fábrica)
//!
//! Os nomes são os mesmos da versão Python (compatíveis com os perfis salvos).

use serde::Serialize;

pub type Code = [u8; 3];

pub const DEFAULT: Code = [255, 255, 255];
pub const NONE: Code = [16, 0, 0];

pub mod kind {
    pub const KEY: u8 = 16;
    pub const MOUSE_BTN: u8 = 32;
    pub const MOUSE_WHEEL: u8 = 33;
    pub const MEDIA: u8 = 48;
    pub const MACRO: u8 = 112;
    pub const DKS: u8 = 144;
    pub const TGL: u8 = 145;
    pub const MT: u8 = 146;
    pub const RS: u8 = 147;
    pub const SOCD: u8 = 148;
    pub const OKS: u8 = 149;
    pub const FUNC: u8 = 240;
}

pub const MODS: [&str; 8] = ["LCtrl", "LShift", "LAlt", "LWin", "RCtrl", "RShift", "RAlt", "RWin"];

pub fn hid_name(u: u8) -> Option<String> {
    Some(match u {
        4..=29 => ((b'A' + u - 4) as char).to_string(),
        30..=39 => ((u - 29) % 10).to_string(),
        40 => "Enter".into(),
        41 => "Esc".into(),
        42 => "Backspace".into(),
        43 => "Tab".into(),
        44 => "Space".into(),
        45 => "Minus".into(),
        46 => "Equal".into(),
        47 => "LBracket".into(),
        48 => "RBracket".into(),
        49 => "Backslash".into(),
        50 => "NonUSHash".into(),
        51 => "Semicolon".into(),
        52 => "Quote".into(),
        53 => "Grave".into(),
        54 => "Comma".into(),
        55 => "Period".into(),
        56 => "Slash".into(),
        57 => "CapsLock".into(),
        58..=69 => format!("F{}", u - 57),
        70 => "PrintScreen".into(),
        71 => "ScrollLock".into(),
        72 => "Pause".into(),
        73 => "Insert".into(),
        74 => "Home".into(),
        75 => "PageUp".into(),
        76 => "Delete".into(),
        77 => "End".into(),
        78 => "PageDown".into(),
        79 => "Right".into(),
        80 => "Left".into(),
        81 => "Down".into(),
        82 => "Up".into(),
        83 => "NumLock".into(),
        84 => "KP_Divide".into(),
        85 => "KP_Multiply".into(),
        86 => "KP_Minus".into(),
        87 => "KP_Plus".into(),
        88 => "KP_Enter".into(),
        89..=98 => format!("KP_{}", (u - 88) % 10),
        99 => "KP_Period".into(),
        100 => "IntlBackslash".into(),
        101 => "Menu".into(),
        103 => "KP_Equal".into(),
        104..=115 => format!("F{}", u - 91),
        135 => "Ro".into(),
        137 => "Yen".into(),
        _ => return None,
    })
}

/// Rótulo curto para desenhar na tecla.
pub fn hid_label(u: u8) -> String {
    match u {
        40 => "Enter".into(),
        42 => "⌫".into(),
        44 => "Espaço".into(),
        45 => "-".into(),
        46 => "=".into(),
        47 => "[".into(),
        48 => "]".into(),
        49 => "\\".into(),
        51 => ";".into(),
        52 => "'".into(),
        53 => "`".into(),
        54 => ",".into(),
        55 => ".".into(),
        56 => "/".into(),
        57 => "Caps".into(),
        70 => "PrtSc".into(),
        71 => "ScrLk".into(),
        73 => "Ins".into(),
        74 => "Home".into(),
        75 => "PgUp".into(),
        76 => "Del".into(),
        77 => "End".into(),
        78 => "PgDn".into(),
        79 => "→".into(),
        80 => "←".into(),
        81 => "↓".into(),
        82 => "↑".into(),
        _ => hid_name(u).map(|s| s.replace("KP_", "Num ")).unwrap_or(format!("hid{u}")),
    }
}

pub struct Named {
    pub code: Code,
    pub name: &'static str,
    pub label: &'static str,
    pub cat: &'static str,
}

const fn n(t: u8, a: u8, b: u8, name: &'static str, label: &'static str, cat: &'static str) -> Named {
    Named { code: [t, a, b], name, label, cat }
}

/// Funções nomeadas (tipo 240, mídia e mouse).
pub const NAMED: &[Named] = &[
    n(240, 255, 0, "Fn", "Fn0", "teclado"),
    n(240, 255, 1, "Fn1", "Fn", "teclado"),
    n(240, 255, 2, "Fn2", "Fn2", "teclado"),
    n(240, 255, 3, "Fn3", "Fn3", "teclado"),
    n(240, 254, 0, "Fn_M", "Fn M", "teclado"),
    n(240, 253, 0, "Perfil1", "Perfil 1", "teclado"),
    n(240, 252, 0, "Perfil2", "Perfil 2", "teclado"),
    n(240, 251, 0, "Perfil3", "Perfil 3", "teclado"),
    n(240, 1, 0, "TravaTeclado", "Trava teclado", "teclado"),
    n(240, 2, 0, "TravaWin", "Trava Win", "teclado"),
    n(240, 3, 0, "TrocaWASD", "WASD ↔ setas", "teclado"),
    n(240, 4, 0, "ModoWin", "Modo Win", "teclado"),
    n(240, 5, 0, "ModoMac", "Modo Mac", "teclado"),
    n(240, 6, 0, "WinMac", "Win/Mac", "teclado"),
    n(240, 8, 0, "Reset", "⚠ Reset fábrica", "perigo"),
    n(240, 7, 0, "Boot", "⚠ Modo boot", "perigo"),
    n(240, 80, 0, "ShiftGrave", "Shift+`", "teclado"),
    n(240, 81, 0, "Busca", "Busca", "teclado"),
    n(240, 82, 0, "Dormir", "Dormir", "teclado"),
    n(240, 46, 0, "Efeito+", "Efeito +", "luz"),
    n(240, 47, 0, "Efeito-", "Efeito −", "luz"),
    n(240, 48, 0, "Efeito", "Efeito", "luz"),
    n(240, 50, 0, "Brilho+", "Brilho +", "luz"),
    n(240, 51, 0, "Brilho-", "Brilho −", "luz"),
    n(240, 52, 0, "Brilho", "Brilho", "luz"),
    n(240, 53, 0, "LuzDesliga", "Luz liga/desl.", "luz"),
    n(240, 54, 0, "Velocidade+", "Velocidade +", "luz"),
    n(240, 55, 0, "Velocidade-", "Velocidade −", "luz"),
    n(240, 56, 0, "Velocidade", "Velocidade", "luz"),
    n(240, 57, 0, "LuzEsquerda", "Luz ←", "luz"),
    n(240, 58, 0, "LuzDireita", "Luz →", "luz"),
    n(240, 59, 0, "LuzTendencia", "Direção luz", "luz"),
    n(240, 60, 0, "Cor-", "Cor −", "luz"),
    n(240, 61, 0, "Cor+", "Cor +", "luz"),
    n(240, 62, 0, "Cor", "Cor", "luz"),
    n(240, 49, 0, "TesteRGB", "Teste RGB", "luz"),
    n(240, 27, 0, "LateralLigaDesliga", "Lateral liga/desl.", "luz"),
    n(240, 160, 0, "LateralModo", "Lateral modo", "luz"),
    n(240, 28, 0, "LateralLoop", "Lateral loop", "luz"),
    n(240, 26, 0, "LateralCor", "Lateral cor", "luz"),
    n(240, 21, 0, "LateralBrilho+", "Lateral brilho +", "luz"),
    n(240, 22, 0, "LateralBrilho-", "Lateral brilho −", "luz"),
    n(240, 24, 0, "LateralVelocidade", "Lateral velocidade", "luz"),
    n(240, 18, 0, "LateralVelocidade+", "Lateral vel. +", "luz"),
    n(240, 23, 0, "LateralDevagar", "Lateral devagar", "luz"),
    n(240, 25, 0, "LateralSW", "Lateral SW", "luz"),
    n(240, 9, 0, "Wheel", "Wheel", "teclado"),
    n(240, 11, 0, "ShowBT", "Show BT", "teclado"),
    n(48, 233, 0, "Vol+", "Volume +", "midia"),
    n(48, 234, 0, "Vol-", "Volume −", "midia"),
    n(48, 226, 0, "Mudo", "Mudo", "midia"),
    n(48, 205, 0, "PlayPause", "Play/Pausa", "midia"),
    n(48, 183, 0, "Stop", "Parar", "midia"),
    n(48, 182, 0, "Anterior", "Anterior", "midia"),
    n(48, 181, 0, "Proxima", "Próxima", "midia"),
    n(48, 131, 1, "Player", "Player", "midia"),
    n(48, 111, 0, "TelaBrilho+", "Tela brilho +", "midia"),
    n(48, 112, 0, "TelaBrilho-", "Tela brilho −", "midia"),
    n(48, 146, 1, "Calculadora", "Calculadora", "midia"),
    n(48, 148, 1, "MeuPC", "Meu PC", "midia"),
    n(48, 138, 1, "Email", "E-mail", "midia"),
    n(48, 35, 2, "WebHome", "Web início", "midia"),
    n(48, 39, 2, "WebRefresh", "Web recarregar", "midia"),
    n(48, 36, 2, "WebVoltar", "Web voltar", "midia"),
    n(48, 37, 2, "WebAvancar", "Web avançar", "midia"),
    n(48, 33, 2, "WebBusca", "Web busca", "midia"),
    n(32, 1, 0, "MouseEsq", "Clique esq.", "mouse"),
    n(32, 2, 0, "MouseDir", "Clique dir.", "mouse"),
    n(32, 4, 0, "MouseMeio", "Clique meio", "mouse"),
    n(32, 8, 0, "MouseAvancar", "Mouse avançar", "mouse"),
    n(32, 16, 0, "MouseVoltar", "Mouse voltar", "mouse"),
    n(33, 0, 1, "RodaCima", "Roda ↑", "mouse"),
    n(33, 0, 255, "RodaBaixo", "Roda ↓", "mouse"),
];

fn find_named(c: Code) -> Option<&'static Named> {
    NAMED.iter().find(|x| x.code == c)
}

fn mods_list(m: u8) -> Vec<&'static str> {
    (0..8).filter(|b| m >> b & 1 != 0).map(|b| MODS[b]).collect()
}

/// Nome canônico (o mesmo da versão Python).
pub fn name(c: Code) -> String {
    let [t, a, b] = c;
    if c == DEFAULT {
        return "padrao".into();
    }
    if t == kind::KEY {
        if a == 0 && b == 0 {
            return "nada".into();
        }
        let mut parts: Vec<String> = mods_list(a).into_iter().map(String::from).collect();
        if b != 0 {
            parts.push(hid_name(b).unwrap_or(format!("hid{b}")));
        }
        return parts.join("+");
    }
    if let Some(x) = find_named(c) {
        return x.name.into();
    }
    format!("raw:{t},{a},{b}")
}

/// Rótulo amigável para mostrar na tecla / lista.
pub fn label(c: Code) -> String {
    let [t, a, b] = c;
    match t {
        _ if c == DEFAULT => "padrão".into(),
        kind::KEY => {
            if a == 0 && b == 0 {
                return "∅".into();
            }
            let short = ["Ctrl", "Shift", "Alt", "Win", "RCtrl", "RShift", "AltGr", "RWin"];
            let mut parts: Vec<String> = (0..8).filter(|i| a >> i & 1 != 0).map(|i| short[i].to_string()).collect();
            if b != 0 {
                parts.push(hid_label(b));
            }
            parts.join("+")
        }
        kind::MACRO => format!("Macro {}", a as u16 + 1),
        kind::DKS => format!("DKS {}", a as u16 + 1),
        kind::TGL => "TGL".into(),
        kind::MT => format!("MT {}ms", b as u16 * 10),
        kind::RS => "RS".into(),
        kind::SOCD => "SOCD".into(),
        kind::OKS => "OKS".into(),
        _ => find_named(c).map(|x| x.label.to_string()).unwrap_or(format!("{t},{a},{b}")),
    }
}

pub fn category(c: Code) -> &'static str {
    match c[0] {
        _ if c == DEFAULT => "padrao",
        kind::KEY if c[1] != 0 && c[2] != 0 => "combinacao",
        kind::KEY if c[1] != 0 => "modificador",
        kind::KEY => "teclado",
        kind::MACRO => "macro",
        kind::DKS | kind::TGL | kind::MT | kind::RS | kind::SOCD | kind::OKS => "avancada",
        _ => find_named(c).map(|x| x.cat).unwrap_or("outro"),
    }
}

pub fn is_dangerous(c: Code) -> bool {
    c == [240, 8, 0] || c == [240, 7, 0]
}

fn norm(s: &str) -> String {
    s.to_lowercase()
        .replace(['ç'], "c")
        .replace(['ã', 'á', 'â'], "a")
        .replace(['é', 'ê'], "e")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '+' || *c == '-')
        .collect()
}

fn hid_from_name(p: &str) -> Option<u8> {
    let alias = match p {
        "esc" | "escape" => Some(41),
        "enter" => Some(40),
        "espaco" | "space" => Some(44),
        "del" => Some(76),
        "ins" => Some(73),
        "pgup" => Some(75),
        "pgdn" => Some(78),
        "caps" => Some(57),
        "grave" | "til" => Some(53),
        _ => None,
    };
    alias.or_else(|| (0..=255u8).find(|&u| hid_name(u).map(|n| norm(&n) == p).unwrap_or(false)))
}

fn mod_from_name(p: &str) -> Option<u8> {
    match p {
        "ctrl" => Some(1),
        "shift" => Some(2),
        "alt" => Some(4),
        "win" | "super" => Some(8),
        "altgr" => Some(64),
        _ => MODS.iter().position(|m| norm(m) == p).map(|i| 1 << i),
    }
}

/// Aceita nomes canônicos, "Ctrl+Shift+A", "padrao", "nada", "raw:t,a,b".
pub fn parse(s: &str) -> Result<Code, String> {
    let s = s.trim();
    let n = norm(s);
    match n.as_str() {
        "padrao" | "default" => return Ok(DEFAULT),
        "nada" | "none" | "desativada" | "off" => return Ok(NONE),
        _ => {}
    }
    if s.to_lowercase().starts_with("raw:") {
        let v: Vec<u8> = s[4..]
            .split(',')
            .map(|x| x.trim().parse::<u8>())
            .collect::<Result<_, _>>()
            .map_err(|_| format!("raw inválido: {s}"))?;
        return <[u8; 3]>::try_from(v).map_err(|_| format!("raw inválido: {s}"));
    }
    if let Some(x) = NAMED.iter().find(|x| norm(x.name) == n) {
        return Ok(x.code);
    }
    let parts: Vec<&str> = if s.contains('+') && s.len() > 1 {
        s.split('+').filter(|p| !p.trim().is_empty()).collect()
    } else {
        vec![s]
    };
    let (mut mods, mut key) = (0u8, 0u8);
    for part in parts {
        let p = norm(part);
        if let Some(m) = mod_from_name(&p) {
            mods |= m;
        } else if let (Some(k), 0) = (hid_from_name(&p), key) {
            key = k;
        } else if let Some(num) = p.strip_prefix("hid").and_then(|x| x.parse::<u8>().ok()) {
            key = num;
        } else {
            return Err(format!("tecla/função desconhecida: {part:?}"));
        }
    }
    Ok([kind::KEY, mods, key])
}

/// Item do catálogo para a interface (seletor de teclas).
#[derive(Debug, Clone, Serialize)]
pub struct CatalogItem {
    pub code: Code,
    pub name: String,
    pub label: String,
    pub cat: &'static str,
    pub danger: bool,
}

pub fn catalog() -> Vec<CatalogItem> {
    let mut v = Vec::new();
    let mut push = |c: Code, cat: &'static str| {
        v.push(CatalogItem { code: c, name: name(c), label: label(c), cat, danger: is_dangerous(c) })
    };
    for u in (4..=29).chain(30..=39) {
        push([16, 0, u], "letras");
    }
    for u in [41, 43, 57, 40, 42, 44, 76, 73, 74, 77, 75, 78, 79, 80, 81, 82, 70, 71, 72, 101] {
        push([16, 0, u], "navegacao");
    }
    for u in [45, 46, 47, 48, 49, 51, 52, 53, 54, 55, 56, 100] {
        push([16, 0, u], "simbolos");
    }
    for u in (58..=69).chain(104..=115) {
        push([16, 0, u], "funcao");
    }
    for u in (89..=99).chain([83, 84, 85, 86, 87, 88]) {
        push([16, 0, u], "numerico");
    }
    for i in 0..8 {
        push([16, 1 << i, 0], "modificador");
    }
    for x in NAMED {
        push(x.code, x.cat);
    }
    push(NONE, "teclado");
    push(DEFAULT, "teclado");
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for c in [[16, 0, 4], [16, 8, 0], [16, 3, 4], [240, 253, 0], [48, 233, 0], [33, 0, 255], DEFAULT, NONE, [240, 67, 0]] {
            assert_eq!(parse(&name(c)).unwrap(), c, "{}", name(c));
        }
        assert_eq!(parse("Ctrl+Shift+A").unwrap(), [16, 3, 4]);
        assert_eq!(parse("LWin").unwrap(), [16, 8, 0]);
        assert_eq!(name([16, 0, 73]), "Insert");
        assert_eq!(parse("F1").unwrap(), [16, 0, 58]);
        assert_eq!(parse("1").unwrap(), [16, 0, 30]);
    }
}
