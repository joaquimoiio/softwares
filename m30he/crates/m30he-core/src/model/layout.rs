//! Posição física das 29 teclas (do layout oficial K10) e dos LEDs extras.

use serde::Serialize;

pub const NUM_KEYS: usize = 29;
/// Perfis acessíveis pelo teclado (Fn+Q/W/E). O 4º slot de memória vem vazio.
pub const NUM_PROFILES: usize = 3;
/// LEDs fora do motor de efeitos (ficam vermelhos fixos; provável faixa lateral).
pub const EXTRA_LEDS: [usize; 2] = [29, 30];
pub const FN_INDEX: usize = 26;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct KeyPos {
    pub name: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

const fn k(name: &'static str, x: f32, y: f32, w: f32) -> KeyPos {
    KeyPos { name, x, y, w }
}

pub const KEYS: [KeyPos; NUM_KEYS] = [
    k("Esc", 0.0, 0.0, 1.0),
    k("1", 1.0, 0.0, 1.0),
    k("2", 2.0, 0.0, 1.0),
    k("3", 3.0, 0.0, 1.0),
    k("4", 4.0, 0.0, 1.0),
    k("5", 5.0, 0.0, 1.0),
    k("6", 6.0, 0.0, 1.0),
    k("Tab", 0.0, 1.0, 1.5),
    k("Q", 1.5, 1.0, 1.0),
    k("W", 2.5, 1.0, 1.0),
    k("E", 3.5, 1.0, 1.0),
    k("R", 4.5, 1.0, 1.0),
    k("T", 5.5, 1.0, 1.0),
    k("Caps", 0.0, 2.0, 1.75),
    k("A", 1.75, 2.0, 1.0),
    k("S", 2.75, 2.0, 1.0),
    k("D", 3.75, 2.0, 1.0),
    k("F", 4.75, 2.0, 1.0),
    k("G", 5.75, 2.0, 1.0),
    k("Shift", 0.0, 3.0, 2.25),
    k("Z", 2.25, 3.0, 1.0),
    k("X", 3.25, 3.0, 1.0),
    k("C", 4.25, 3.0, 1.0),
    k("V", 5.25, 3.0, 1.0),
    k("B", 6.25, 3.0, 1.0),
    k("Ctrl", 0.0, 4.0, 1.25),
    k("Fn", 1.25, 4.0, 1.25),
    k("Alt", 2.5, 4.0, 1.25),
    k("Space", 3.75, 4.0, 2.75),
];

pub fn key_name(i: usize) -> &'static str {
    KEYS.get(i).map(|k| k.name).unwrap_or("?")
}

pub fn key_index(name: &str) -> Option<usize> {
    let n = name.trim().to_lowercase();
    if let Some(i) = KEYS.iter().position(|k| k.name.to_lowercase() == n) {
        return Some(i);
    }
    match n.as_str() {
        "espaco" | "espaço" => Some(28),
        "lshift" => Some(19),
        "lctrl" => Some(25),
        "lalt" => Some(27),
        "capslock" => Some(13),
        "escape" => Some(0),
        _ => None,
    }
}

/// "W,A,S,D" | "todas" | "Q-T" -> índices ordenados.
pub fn parse_keys(spec: &str) -> Result<Vec<usize>, String> {
    let s = spec.trim();
    if matches!(s.to_lowercase().as_str(), "todas" | "all" | "*") {
        return Ok((0..NUM_KEYS).collect());
    }
    let mut out = Vec::new();
    for part in s.split(|c: char| c == ',' || c.is_whitespace()).filter(|p| !p.is_empty()) {
        if let Some((a, b)) = part.split_once('-').filter(|(a, _)| !a.is_empty()) {
            let ia = key_index(a).ok_or(format!("tecla desconhecida: {a}"))?;
            let ib = key_index(b).ok_or(format!("tecla desconhecida: {b}"))?;
            out.extend(ia.min(ib)..=ia.max(ib));
        } else {
            out.push(key_index(part).ok_or(format!("tecla desconhecida: {part}"))?);
        }
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}
