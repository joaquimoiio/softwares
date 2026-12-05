//! Teclas avançadas, lidas direto da memória do teclado (sem depender de cache local
//! como o site oficial).
//!
//! * DKS  — keymap `{144, slot, 0}`; slot de 24 B na região `dks`:
//!   `p0 p1 p2 p3` (profundidades em 0,1 mm) + 4 × `[tipo, c1, c2, status_lo, status_hi]`.
//!   status = th(início ao descer) | th(fim da descida)<<3 | th(início da subida)<<6 | (fim)<<9,
//!   com th(v) = código termômetro de 3 bits. A interface trabalha com "barras": para cada
//!   ação, `barras[c]` = quantas das 4 colunas a barra que começa na coluna `c` cobre.
//! * TGL  — keymap `{145, slot, 0}`; slot de 3 B = keycode.
//! * MT   — keymap `{146, slot, tempo/10ms}`; slot de 6 B = tocar[3] + segurar[3].
//! * RS/SOCD/OKS — keymap `{147|148|149, slot, índice_da_outra_tecla}`, usando um slot MT por
//!   tecla: slot da tecla A = `[código A, código B]`, da B = `[código B, código A]`.
//!   No OKS o byte 3 do slot é o rt_release cru da outra tecla (em vez do tipo).

use super::keycode::{kind, Code};
use serde::{Deserialize, Serialize};

pub const MAX_SLOTS: usize = 32;
pub const DKS_SLOT: usize = 24;
pub const MT_SLOT: usize = 6;
pub const TGL_SLOT: usize = 3;

fn th(v: u8) -> u16 {
    (v > 0) as u16 | ((v > 1) as u16) << 1 | ((v > 2) as u16) << 2
}

fn unth(bits: u16) -> u8 {
    (bits & 1) as u8 + (bits >> 1 & 1) as u8 + (bits >> 2 & 1) as u8
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DksAction {
    pub code: Code,
    /// comprimento da barra que começa em cada uma das 4 colunas
    /// (1 = desce até o acionamento, 2 = chega no fundo, 3 = começa a subir, 4 = solta)
    pub barras: [u8; 4],
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Dks {
    /// profundidades em mm: [aciona, fundo, sai do fundo, solta]
    pub pontos: [f64; 4],
    pub acoes: [DksAction; 4],
}

pub fn dks_status_encode(b: [u8; 4]) -> u16 {
    let (mut t, mut d, mut c, n) = (b[0], b[1], b[2], b[3]);
    // mesmas expansões do firmware/site oficial (barras longas ocupam os campos seguintes)
    if b[0] == 4 {
        t = 3;
        d = 3;
        c = 2;
    }
    if b[0] == 3 {
        t = 3;
        d = 2;
    }
    if b[1] == 3 {
        c = 2;
    }
    (th(t) & 7) | (th(d) << 3 & 56) | (th(c) << 6 & 448) | (th(n) << 9 & 512)
}

/// Inverso exato de `dks_status_encode` (o site oficial decodifica errado).
pub fn dks_status_decode(s: u16) -> [u8; 4] {
    let f = [unth(s & 7), unth(s >> 3 & 7), unth(s >> 6 & 7), (s >> 9 & 1) as u8];
    let mut b = [0u8; 4];
    let mut i = 0;
    while i < 4 {
        match i {
            0 if f[0] == 3 && f[1] == 3 && f[2] == 2 => {
                b[0] = 4;
                i = 3;
            }
            0 if f[0] == 3 && f[1] == 2 => {
                b[0] = 3;
                i = 2;
            }
            1 if f[1] == 3 && f[2] == 2 => {
                b[1] = 3;
                i = 3;
            }
            _ => {
                b[i] = f[i];
                i += 1;
            }
        }
    }
    b
}

pub fn dks_validate(d: &Dks) -> Result<(), String> {
    for (i, p) in d.pontos.iter().enumerate() {
        if !(0.1..=25.5).contains(p) {
            return Err(format!("ponto {} do DKS fora de 0,1..3,7 mm", i + 1));
        }
    }
    for a in &d.acoes {
        let mut covered = [false; 4];
        for (c, &len) in a.barras.iter().enumerate() {
            if len as usize > 4 - c {
                return Err("barra do DKS passa do fim".into());
            }
            for k in c..c + len as usize {
                if covered[k] {
                    return Err("barras do DKS sobrepostas".into());
                }
                covered[k] = true;
            }
        }
    }
    Ok(())
}

pub fn dks_decode(s: &[u8]) -> Dks {
    let acao = |i: usize| {
        let o = 4 + 5 * i;
        DksAction {
            code: [s[o], s[o + 1], s[o + 2]],
            barras: dks_status_decode(s[o + 3] as u16 | (s[o + 4] as u16) << 8),
        }
    };
    let pt = |v: u8| (if v == 0 { 10 } else { v }) as f64 / 10.0;
    Dks {
        pontos: [pt(s[0]), pt(s[1]), pt(s[2]), pt(s[3])],
        acoes: [acao(0), acao(1), acao(2), acao(3)],
    }
}

pub fn dks_encode(d: &Dks) -> Result<[u8; DKS_SLOT], String> {
    dks_validate(d)?;
    let mut s = [0u8; DKS_SLOT];
    for i in 0..4 {
        s[i] = (d.pontos[i] * 10.0).round() as u8;
    }
    for (i, a) in d.acoes.iter().enumerate() {
        let o = 4 + 5 * i;
        s[o..o + 3].copy_from_slice(&a.code);
        let st = dks_status_encode(a.barras);
        s[o + 3] = st as u8;
        s[o + 4] = (st >> 8) as u8;
    }
    Ok(s)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Mt {
    pub tocar: Code,
    pub segurar: Code,
    pub tempo_ms: u16,
}

pub fn mt_decode(s: &[u8], code2: u8) -> Mt {
    Mt { tocar: [s[0], s[1], s[2]], segurar: [s[3], s[4], s[5]], tempo_ms: code2 as u16 * 10 }
}

pub fn mt_encode(m: &Mt) -> Result<([u8; MT_SLOT], u8), String> {
    if !(10..=1000).contains(&m.tempo_ms) {
        return Err("tempo do MT vai de 10 a 1000 ms".into());
    }
    let mut s = [0u8; MT_SLOT];
    s[..3].copy_from_slice(&m.tocar);
    s[3..].copy_from_slice(&m.segurar);
    Ok((s, (m.tempo_ms / 10).min(100) as u8))
}

/// Uma ligação avançada encontrada no mapa (para listar na interface).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Binding {
    Dks { camada: usize, tecla: usize, slot: usize, dks: Dks },
    Tgl { camada: usize, tecla: usize, slot: usize, code: Code },
    Mt { camada: usize, tecla: usize, slot: usize, mt: Mt },
    Par { camada: usize, modo: String, a: usize, b: usize, slot_a: usize, slot_b: usize },
    Macro { camada: usize, tecla: usize, id: usize, modo: u8 },
}

pub fn pair_kind_name(t: u8) -> &'static str {
    match t {
        kind::RS => "rs",
        kind::SOCD => "socd",
        kind::OKS => "oks",
        _ => "?",
    }
}

pub fn pair_kind(name: &str) -> Option<u8> {
    match name {
        "rs" => Some(kind::RS),
        "socd" => Some(kind::SOCD),
        "oks" => Some(kind::OKS),
        _ => None,
    }
}

/// Varre o mapa (4 camadas × 29 teclas) e as regiões para listar tudo que está ligado.
pub fn scan(keys: &[u8], dks: &[u8], mt: &[u8], tgl: &[u8], nkeys: usize) -> Vec<Binding> {
    let mut out = Vec::new();
    for layer in 0..4 {
        for k in 0..nkeys {
            let o = layer * 512 + k * 3;
            let [t, a, b] = [keys[o], keys[o + 1], keys[o + 2]];
            let slot = a as usize;
            match t {
                kind::DKS if slot < MAX_SLOTS => out.push(Binding::Dks {
                    camada: layer,
                    tecla: k,
                    slot,
                    dks: dks_decode(&dks[slot * DKS_SLOT..(slot + 1) * DKS_SLOT]),
                }),
                kind::TGL if slot < MAX_SLOTS => out.push(Binding::Tgl {
                    camada: layer,
                    tecla: k,
                    slot,
                    code: [tgl[slot * 3], tgl[slot * 3 + 1], tgl[slot * 3 + 2]],
                }),
                kind::MT if slot < MAX_SLOTS => out.push(Binding::Mt {
                    camada: layer,
                    tecla: k,
                    slot,
                    mt: mt_decode(&mt[slot * MT_SLOT..(slot + 1) * MT_SLOT], b),
                }),
                kind::RS | kind::SOCD | kind::OKS => {
                    let other = b as usize;
                    // lista o par uma vez só (pela tecla de menor índice)
                    if other < nkeys && k < other {
                        let oo = layer * 512 + other * 3;
                        out.push(Binding::Par {
                            camada: layer,
                            modo: pair_kind_name(t).into(),
                            a: k,
                            b: other,
                            slot_a: slot,
                            slot_b: keys[oo + 1] as usize,
                        });
                    }
                }
                kind::MACRO => out.push(Binding::Macro { camada: layer, tecla: k, id: slot, modo: b }),
                _ => {}
            }
        }
    }
    out
}

/// Slots ocupados de um tipo de região, olhando as 4 camadas.
pub fn used_slots(keys: &[u8], nkeys: usize, region_kinds: &[u8]) -> [bool; MAX_SLOTS] {
    let mut used = [false; MAX_SLOTS];
    for layer in 0..4 {
        for k in 0..nkeys {
            let o = layer * 512 + k * 3;
            if region_kinds.contains(&keys[o]) && (keys[o + 1] as usize) < MAX_SLOTS {
                used[keys[o + 1] as usize] = true;
            }
        }
    }
    used
}

pub const MT_KINDS: [u8; 4] = [kind::MT, kind::RS, kind::SOCD, kind::OKS];

pub fn free_slot(used: &[bool; MAX_SLOTS]) -> Option<usize> {
    used.iter().position(|u| !u)
}

pub fn free_pair(used: &[bool; MAX_SLOTS]) -> Option<usize> {
    (0..MAX_SLOTS - 1).find(|&i| !used[i] && !used[i + 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dks_status_round_trip_all_valid_bar_layouts() {
        let mut n = 0;
        for a in 0..=4u8 {
            for b in 0..=3u8 {
                for c in 0..=2u8 {
                    for d in 0..=1u8 {
                        let bars = [a, b, c, d];
                        let act = DksAction { code: [16, 0, 4], barras: bars };
                        let dks = Dks { pontos: [1.0, 3.0, 3.0, 1.0], acoes: [act.clone(), act.clone(), act.clone(), act] };
                        if dks_validate(&dks).is_err() {
                            continue;
                        }
                        n += 1;
                        assert_eq!(dks_status_decode(dks_status_encode(bars)), bars, "{bars:?}");
                    }
                }
            }
        }
        assert!(n > 10);
    }

    #[test]
    fn dks_slot_round_trip() {
        let d = Dks {
            pontos: [1.2, 3.3, 3.0, 0.8],
            acoes: [
                DksAction { code: [16, 0, 4], barras: [4, 0, 0, 0] },
                DksAction { code: [16, 0, 5], barras: [1, 0, 1, 0] },
                DksAction { code: [16, 2, 0], barras: [0, 3, 0, 0] },
                DksAction { code: [0, 0, 0], barras: [0, 0, 0, 0] },
            ],
        };
        assert_eq!(dks_decode(&dks_encode(&d).unwrap()), d);
    }

    #[test]
    fn mt_round_trip_and_time_is_not_multiplied() {
        let m = Mt { tocar: [16, 0, 41], segurar: [16, 1, 0], tempo_ms: 200 };
        let (s, c2) = mt_encode(&m).unwrap();
        assert_eq!(c2, 20);
        assert_eq!(mt_decode(&s, c2), m);
    }
}
