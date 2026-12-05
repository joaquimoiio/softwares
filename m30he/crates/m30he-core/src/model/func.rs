//! Bloco de configuração de 64 B por perfil (luz + desempenho + modos).
//!
//! `[2..3]=AA BB` válido · `[4]` polling (nibble baixo) e tick (alto) · `[6]` travas ·
//! `[7]` bit0 ultrarrápido, bit1 estabilidade, bit3 depuração (fluxo de profundidade),
//! bits5-7 anti-bounce · `[8]` efeito · `[9]` brilho · `[10]` 4-velocidade · `[11]` direção ·
//! `[12]` 0 = cor única · `[14..16]` RGB.

use super::color::{hex, parse_color};
use serde::{Deserialize, Serialize};

pub const EFFECTS: [&str; 23] = [
    "Personalizado", "Espectro", "Escada", "Estático", "Respiração", "Flores", "Onda",
    "Onda vertical", "Fonte", "Via Láctea", "Rotação", "Maré", "Balanço", "Onda circular",
    "Onda fixa", "Ponto único", "Grade", "Piano", "Fluxo luminoso", "Chuva", "Estrelas",
    "Fogos de artifício", "Faixa de onda",
];

pub const DEBUG_BYTE: usize = 7;
pub const DEBUG_BIT: u8 = 1 << 3;

pub fn polling_hz(code: u8) -> u32 {
    match code {
        1 => 8000,
        2 => 4000,
        3 => 2000,
        4 => 1000,
        _ => 0,
    }
}

fn polling_code(hz: u32) -> Result<u8, String> {
    Ok(match hz {
        8000 => 1,
        4000 => 2,
        2000 => 3,
        1000 => 4,
        _ => return Err(format!("polling {hz} Hz inválido (8000/4000/2000/1000)")),
    })
}

pub const DEBOUNCE: [&str; 3] = ["baixo", "medio", "alto"];

fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'â' | 'ã' | 'à' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' => 'u',
            'ç' => 'c',
            c => c,
        })
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

pub fn effect_id(v: &serde_json::Value) -> Result<u8, String> {
    if let Some(n) = v.as_u64() {
        return if (n as usize) < EFFECTS.len() { Ok(n as u8) } else { Err(format!("efeito {n} não existe")) };
    }
    let s = v.as_str().ok_or("efeito inválido")?;
    if let Ok(n) = s.trim().parse::<u64>() {
        return effect_id(&serde_json::json!(n));
    }
    let k = norm(s);
    let alias = match k.as_str() {
        "custom" | "off" => Some(0),
        "static" => Some(3),
        "spectrum" => Some(1),
        "breathing" => Some(4),
        _ => None,
    };
    alias
        .or_else(|| EFFECTS.iter().position(|e| norm(e) == k))
        .map(|i| i as u8)
        .ok_or_else(|| format!("efeito desconhecido: {s}"))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Light {
    pub efeito: u8,
    pub efeito_nome: String,
    pub brilho: u8,
    pub velocidade: u8,
    pub direcao: u8,
    pub cor_unica: bool,
    pub cor: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Performance {
    pub polling_hz: u32,
    pub tick_hz: u32,
    pub anti_bounce: String,
    pub ultrarrapido: bool,
    pub estabilidade: bool,
    pub trava_win: bool,
    pub trava_alt_tab: bool,
    pub trava_alt_f4: bool,
}

/// Campos opcionais para mudar só parte da luz.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LightPatch {
    pub efeito: Option<serde_json::Value>,
    pub brilho: Option<u8>,
    pub velocidade: Option<u8>,
    pub direcao: Option<u8>,
    pub cor_unica: Option<bool>,
    pub cor: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PerformancePatch {
    pub polling_hz: Option<u32>,
    pub tick_hz: Option<u32>,
    pub anti_bounce: Option<String>,
    pub ultrarrapido: Option<bool>,
    pub estabilidade: Option<bool>,
    pub trava_win: Option<bool>,
    pub trava_alt_tab: Option<bool>,
    pub trava_alt_f4: Option<bool>,
}

pub fn is_valid(f: &[u8]) -> bool {
    f.len() >= 4 && f[2] == 0xAA && f[3] == 0xBB
}

pub fn decode_light(f: &[u8]) -> Light {
    Light {
        efeito: f[8],
        efeito_nome: EFFECTS.get(f[8] as usize).map(|s| s.to_string()).unwrap_or(format!("?{}", f[8])),
        brilho: f[9],
        velocidade: 4u8.saturating_sub(f[10]),
        direcao: f[11],
        cor_unica: f[12] == 0,
        cor: hex(&f[14..17]),
    }
}

pub fn decode_performance(f: &[u8]) -> Performance {
    Performance {
        polling_hz: polling_hz(f[4] & 0x0F),
        tick_hz: match f[4] >> 4 {
            1 => 30,
            2 => 60,
            _ => 0,
        },
        anti_bounce: DEBOUNCE.get((f[7] >> 5) as usize).unwrap_or(&"?").to_string(),
        ultrarrapido: f[7] & 1 != 0,
        estabilidade: f[7] & 2 != 0,
        trava_win: f[6] & 1 != 0,
        trava_alt_tab: f[6] & 2 != 0,
        trava_alt_f4: f[6] & 4 != 0,
    }
}

pub fn debug_on(f: &[u8]) -> bool {
    f[DEBUG_BYTE] & DEBUG_BIT != 0
}

fn set_bit(b: &mut u8, bit: u8, on: bool) {
    if on {
        *b |= 1 << bit
    } else {
        *b &= !(1 << bit)
    }
}

pub fn apply_light(f: &mut [u8], p: &LightPatch) -> Result<(), String> {
    if let Some(e) = &p.efeito {
        f[8] = effect_id(e)?;
    }
    if let Some(b) = p.brilho {
        if b > 100 {
            return Err("brilho vai de 0 a 100".into());
        }
        f[9] = b;
    }
    if let Some(v) = p.velocidade {
        if v > 4 {
            return Err("velocidade vai de 0 a 4".into());
        }
        f[10] = 4 - v;
    }
    if let Some(d) = p.direcao {
        f[11] = d;
    }
    if let Some(c) = p.cor_unica {
        f[12] = if c { 0 } else { 1 };
    }
    if let Some(c) = &p.cor {
        f[14..17].copy_from_slice(&parse_color(c)?);
    }
    Ok(())
}

pub fn apply_performance(f: &mut [u8], p: &PerformancePatch) -> Result<(), String> {
    if let Some(hz) = p.polling_hz {
        f[4] = (f[4] & 0xF0) | polling_code(hz)?;
    }
    if let Some(t) = p.tick_hz {
        let code = match t {
            0 => 0,
            30 => 1,
            60 => 2,
            _ => return Err(format!("tick {t} inválido (0/30/60)")),
        };
        f[4] = (f[4] & 0x0F) | code << 4;
    }
    if let Some(d) = &p.anti_bounce {
        let i = DEBOUNCE
            .iter()
            .position(|x| norm(x) == norm(d))
            .ok_or_else(|| format!("anti-bounce '{d}' inválido (baixo/medio/alto)"))?;
        f[7] = (f[7] & 0x1F) | (i as u8) << 5;
    }
    for (v, byte, bit) in [
        (p.ultrarrapido, 7, 0),
        (p.estabilidade, 7, 1),
        (p.trava_win, 6, 0),
        (p.trava_alt_tab, 6, 1),
        (p.trava_alt_f4, 6, 2),
    ] {
        if let Some(on) = v {
            set_bit(&mut f[byte], bit, on);
        }
    }
    Ok(())
}
