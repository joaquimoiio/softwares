//! Macros: 4 espaços globais (ids 1..4). Cada macro é uma lista de eventos sem
//! cabeçalho; atrasos em milissegundos.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Evento {
    /// tecla comum (uso HID); `desce` = apertou
    Tecla { uso: u8, desce: bool },
    /// modificador (bit: Ctrl 1, Shift 2, Alt 4, Win 8, direitos 16..128)
    Modificador { bit: u8, desce: bool },
    /// botões do mouse: máscara do estado depois do evento (esq 1, dir 2, meio 4, voltar 8, avançar 16)
    Botoes { mascara: u8 },
    /// roda: true = para cima
    Roda { cima: bool },
    Espera { ms: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Macro {
    pub id: u8,
    pub nome: String,
    pub eventos: Vec<Evento>,
}

pub fn codificar(ev: &[Evento]) -> Vec<u8> {
    let mut out = Vec::new();
    for e in ev {
        match *e {
            Evento::Tecla { uso, desce } => out.extend([if desce { 0x02 } else { 0x03 }, uso]),
            Evento::Modificador { bit, desce } => out.extend([if desce { 0x09 } else { 0x0A }, bit]),
            Evento::Botoes { mascara } => out.extend([0x01, mascara]),
            Evento::Roda { cima } => out.extend([0x10, if cima { 0x01 } else { 0xFF }]),
            Evento::Espera { ms } => {
                if ms == 0 {
                    continue;
                }
                if ms <= 0xFF {
                    out.extend([0x20, ms as u8]);
                } else if ms <= 0xFFFF {
                    out.extend([0x21, (ms >> 8) as u8, ms as u8]);
                } else if ms <= 0xFF_FFFF {
                    out.extend([0x22, (ms >> 16) as u8, (ms >> 8) as u8, ms as u8]);
                } else {
                    out.push(0x23);
                    out.extend(ms.to_be_bytes());
                }
            }
        }
    }
    out
}

pub fn decodificar(b: &[u8]) -> Result<Vec<Evento>, String> {
    let mut out = Vec::new();
    let mut i = 0;
    let get = |i: usize| b.get(i).copied().ok_or_else(|| "macro cortada".to_string());
    while i < b.len() {
        let op = b[i];
        let (e, n) = match op {
            0x02 | 0x03 => (Evento::Tecla { uso: get(i + 1)?, desce: op == 0x02 }, 2),
            0x09 | 0x0A => (Evento::Modificador { bit: get(i + 1)?, desce: op == 0x09 }, 2),
            0x01 => (Evento::Botoes { mascara: get(i + 1)? }, 2),
            0x10 => (Evento::Roda { cima: get(i + 1)? < 0x80 }, 2),
            0x20 => (Evento::Espera { ms: get(i + 1)? as u32 }, 2),
            0x21 => (Evento::Espera { ms: (get(i + 1)? as u32) << 8 | get(i + 2)? as u32 }, 3),
            0x22 => (Evento::Espera { ms: (get(i + 1)? as u32) << 16 | (get(i + 2)? as u32) << 8 | get(i + 3)? as u32 }, 4),
            0x23 => (
                Evento::Espera { ms: u32::from_be_bytes([get(i + 1)?, get(i + 2)?, get(i + 3)?, get(i + 4)?]) },
                5,
            ),
            0x00 => break, // preenchimento
            _ => return Err(format!("evento desconhecido {op:#04x} na posição {i}")),
        };
        out.push(e);
        i += n;
    }
    Ok(out)
}

/// Nome em bytes (o mouse guarda em GBK; aqui só ASCII, acentos viram a letra sem acento).
pub fn nome_bytes(s: &str, max: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for c in s.chars() {
        let c = sem_acento(c);
        if c.is_ascii() && !c.is_ascii_control() {
            out.push(c as u8);
        }
        if out.len() >= max {
            break;
        }
    }
    out
}

pub fn nome_texto(b: &[u8]) -> String {
    if b.contains(&0) && b.iter().all(|&x| x == 0) {
        return String::new();
    }
    b.iter().take_while(|&&x| x != 0).map(|&x| if x.is_ascii() { x as char } else { '?' }).collect()
}

fn sem_acento(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'A',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'O',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        'ç' => 'c',
        'Ç' => 'C',
        'ñ' => 'n',
        'Ñ' => 'N',
        _ => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ida_e_volta() {
        let ev = vec![
            Evento::Modificador { bit: 1, desce: true },
            Evento::Tecla { uso: 4, desce: true },
            Evento::Espera { ms: 50 },
            Evento::Tecla { uso: 4, desce: false },
            Evento::Espera { ms: 1200 },
            Evento::Modificador { bit: 1, desce: false },
            Evento::Botoes { mascara: 1 },
            Evento::Espera { ms: 70000 },
            Evento::Botoes { mascara: 0 },
            Evento::Roda { cima: false },
        ];
        let b = codificar(&ev);
        assert_eq!(&b[..8], &[0x09, 1, 0x02, 4, 0x20, 50, 0x03, 4]);
        assert_eq!(decodificar(&b).unwrap(), ev);
        // exemplo do site: A↓, 50 ms, A↑
        assert_eq!(codificar(&ev[1..4]), vec![0x02, 0x04, 0x20, 0x32, 0x03, 0x04]);
    }

    #[test]
    fn nomes() {
        assert_eq!(nome_bytes("Ação rápida", 25), b"Acao rapida".to_vec());
        assert_eq!(nome_texto(b"Jogo\0\0"), "Jogo");
    }
}
