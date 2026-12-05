//! Macros (região de 2048 B por perfil).
//!
//! Cabeçalho: 32 offsets u16 LE (absolutos dentro da região; vazio = 0x0040 ou 0).
//! Registros de 4 B: `[atraso_lo, atraso_hi, flags, código]`
//!  * atraso = espera DEPOIS desta ação (ms) — o site oficial lê isso deslocado de 1
//!  * flags: bits 0-5 tipo (1 modificador, 2 tecla, 3 mouse) · bit6 = aperta · bit7 = último
//!  * código: HID (tecla), máscara 1<<(hid&15) (modificador) ou botão (mouse)
//! A ligação fica no mapa: `{112, id, modo}` (modo 1-254 = repete N vezes, 0 = enquanto
//! segura, 255 = liga/desliga).

use serde::{Deserialize, Serialize};

pub const REGION: usize = 2048;
pub const HEADER: usize = 64;
pub const MAX_MACROS: usize = 32;
pub const APP_MACROS: usize = 16;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ActionKind {
    Tecla,
    Mouse,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Action {
    pub tipo: ActionKind,
    /// HID usage (224..231 = modificadores) ou botão do mouse (1 esq, 2 dir, 4 meio, 8, 16)
    pub codigo: u8,
    pub aperta: bool,
    /// espera depois desta ação, em ms
    pub espera: u16,
}

pub type Macro = Vec<Action>;

fn rec(a: &Action, last: bool) -> [u8; 4] {
    let (k, code) = match a.tipo {
        ActionKind::Mouse => (3u8, a.codigo),
        ActionKind::Tecla if (224..=231).contains(&a.codigo) => (1, 1u8 << (a.codigo & 15)),
        ActionKind::Tecla => (2, a.codigo),
    };
    let flags = k | (a.aperta as u8) << 6 | (last as u8) << 7;
    [a.espera as u8, (a.espera >> 8) as u8, flags, code]
}

pub fn decode(region: &[u8]) -> Vec<Macro> {
    let mut out = Vec::with_capacity(MAX_MACROS);
    for i in 0..MAX_MACROS {
        let off = region[2 * i] as usize | (region[2 * i + 1] as usize) << 8;
        let mut m = Vec::new();
        if off >= HEADER && off < REGION && !(off == HEADER && region[2 * i + 1] == 0 && is_empty_at(region, off, i)) {
            let mut o = off;
            while o + 4 <= REGION {
                let (delay, flags, code) = (region[o] as u16 | (region[o + 1] as u16) << 8, region[o + 2], region[o + 3]);
                if code == 0 && flags & 0x3F != 3 {
                    break;
                }
                let (tipo, codigo) = match flags & 0x3F {
                    1 => (ActionKind::Tecla, 224 + code.trailing_zeros().min(7) as u8),
                    3 => (ActionKind::Mouse, code),
                    _ => (ActionKind::Tecla, code),
                };
                m.push(Action { tipo, codigo, aperta: flags >> 6 & 1 == 1, espera: delay });
                o += 4;
                if flags >> 7 & 1 == 1 {
                    break;
                }
            }
        }
        out.push(m);
    }
    out
}

/// Offset 0x40 também é o "vazio" do firmware: só é macro se outra macro não usar o mesmo
/// início e houver registro válido lá.
fn is_empty_at(region: &[u8], off: usize, idx: usize) -> bool {
    // se alguma macro anterior com offset diferente começa em 0x40, este é vazio
    let first_user = (0..MAX_MACROS).find(|&j| {
        let o = region[2 * j] as usize | (region[2 * j + 1] as usize) << 8;
        o == off
    });
    first_user != Some(idx) || region[off + 3] == 0
}

pub fn encode(macros: &[Macro]) -> Result<Vec<u8>, String> {
    if macros.len() > MAX_MACROS {
        return Err("no máximo 32 macros".into());
    }
    let mut r = vec![0u8; REGION];
    // 0x40 fica com um registro nulo: é o "vazio" para onde apontam as macros sem ações.
    // (o site oficial põe a 1ª macro em 0x40 e depois não consegue distinguir dela.)
    let mut pos = HEADER + 4;
    for i in 0..MAX_MACROS {
        let m = macros.get(i).map(|m| m.as_slice()).unwrap_or(&[]);
        if m.is_empty() {
            r[2 * i] = HEADER as u8;
            continue;
        }
        if pos + 4 * m.len() > REGION {
            return Err(format!("macros não cabem na memória ({} ações a mais)", (pos + 4 * m.len() - REGION) / 4));
        }
        r[2 * i] = pos as u8;
        r[2 * i + 1] = (pos >> 8) as u8;
        for (j, a) in m.iter().enumerate() {
            r[pos..pos + 4].copy_from_slice(&rec(a, j == m.len() - 1));
            pos += 4;
        }
    }
    Ok(r)
}

pub fn used_bytes(macros: &[Macro]) -> usize {
    HEADER + 4 + macros.iter().map(|m| m.len() * 4).sum::<usize>()
}

pub fn capacity_actions() -> usize {
    (REGION - HEADER - 4) / 4
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(c: u8, down: bool, wait: u16) -> Action {
        Action { tipo: ActionKind::Tecla, codigo: c, aperta: down, espera: wait }
    }

    #[test]
    fn round_trip_with_modifiers_mouse_and_delays() {
        let m1 = vec![k(225, true, 5), k(4, true, 30), k(4, false, 10), k(225, false, 0)];
        let m3 = vec![
            Action { tipo: ActionKind::Mouse, codigo: 1, aperta: true, espera: 15 },
            Action { tipo: ActionKind::Mouse, codigo: 1, aperta: false, espera: 0 },
        ];
        let list = vec![m1.clone(), vec![], m3.clone()];
        let enc = encode(&list).unwrap();
        let dec = decode(&enc);
        assert_eq!(dec[0], m1);
        assert!(dec[1].is_empty());
        assert_eq!(dec[2], m3);
        assert!(dec[3..].iter().all(|m| m.is_empty()));
        assert_eq!(enc[2], 0x40); // vazio
        assert_eq!(enc[0], 0x44);
    }

    #[test]
    fn empty_region_decodes_to_nothing() {
        assert!(decode(&vec![0u8; REGION]).iter().all(|m| m.is_empty()));
        let mut r = vec![0u8; REGION];
        for i in 0..32 {
            r[2 * i] = 0x40;
        }
        assert!(decode(&r).iter().all(|m| m.is_empty()));
    }
}
