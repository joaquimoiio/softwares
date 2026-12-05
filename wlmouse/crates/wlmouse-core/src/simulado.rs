//! Mouse simulado: responde como o firmware do Beast Max (para testes e para a
//! linha de comando com `--simulado`). Guarda tudo o que recebe.

use crate::protocol::{estado, grupo, Frame, DATA, REPORT};
use crate::transport::Transport;
use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex};

type Chave = (u8, u8, u8, u8, u8); // alvo, grupo, cmd de escrita, perfil, extra

#[derive(Default)]
pub struct Estado {
    pub mem: HashMap<Chave, Vec<u8>>,
    pub ativo: u8,
    pub bateria: (u8, bool),
    pub dormindo: bool,
    pub macros: HashMap<u8, (Vec<u8>, Vec<u8>)>, // id -> (nome, dados)
    pub recebidos: Vec<Frame>,
    resposta: Vec<u8>,
}

#[derive(Clone)]
pub struct MouseSimulado {
    pub st: Arc<Mutex<Estado>>,
}

impl Default for MouseSimulado {
    fn default() -> Self {
        Self::new()
    }
}

fn chave(alvo: u8, g: u8, c: u8, d: &[u8]) -> Chave {
    let p = d.first().copied().unwrap_or(0);
    let extra = if g == grupo::BOTOES && c & 0x7F == 0 { d.get(1).copied().unwrap_or(0) } else { 0 };
    (alvo, g, c & 0x7F, p, extra)
}

impl MouseSimulado {
    pub fn new() -> Self {
        let mut st = Estado { ativo: 1, bateria: (82, false), ..Default::default() };
        for p in 1..=3u8 {
            let mut put = |g: u8, c: u8, d: Vec<u8>| {
                let mut full = vec![p];
                full.extend(d);
                st.mem.insert(chave(2, g, c, &full), full[1..].to_vec());
            };
            put(1, 0x00, vec![0x01]); // 1000 Hz
            put(1, 0x08, vec![0x01, 0]); // LOD 1 mm
            put(0, 0x07, vec![0, 60]); // 1 min
            put(0, 0x08, vec![0]);
            put(1, 0x14, vec![0]);
            for c in [0x09, 0x0A, 0x04, 0x0B, 0x13, 0x0D] {
                put(1, c, vec![0]);
            }
            put(3, 0x01, vec![1]);
            put(1, 0x02, vec![3]);
            let mut t = vec![5];
            for v in [400u16, 800, 1600, 3200, 6400] {
                t.extend([(v >> 8) as u8, v as u8, (v >> 8) as u8, v as u8]);
            }
            put(1, 0x01, t);
            put(2, 0x01, vec![255, 0, 0, 0, 0, 255, 0, 255, 0, 255, 0, 255, 255, 255, 0, 255, 255, 255]);
            put(0, 0x0E, vec![0]);
            for k in 1..=5u8 {
                let full = vec![p, k, 0, 1, 1, k];
                st.mem.insert(chave(2, 3, 0, &full), full[1..].to_vec());
            }
        }
        // LED do receptor
        st.mem.insert((1, 2, 0, 1, 0), vec![0, 4, 0, 3, 0xF5, 0xC4, 0x00]);
        st.mem.insert((1, 2, 2, 1, 0), vec![0, 0xFF]);
        Self { st: Arc::new(Mutex::new(st)) }
    }

    fn responder(st: &mut Estado, f: &Frame) -> Option<(u8, Vec<u8>)> {
        let (alvo, len, g, c) = (f[2], f[3], f[4], f[5]);
        let d = &f[DATA..];
        let leitura = c & 0x80 != 0;
        if alvo == 2 && st.dormindo {
            return Some((estado::ESPERANDO, d[..8].to_vec()));
        }
        let ok = |v: Vec<u8>| Some((estado::OK, v));
        match (alvo, g, c) {
            (_, 0, 0x81) => ok(if alvo == 1 { vec![1, 0, 2, 7, 0xA8, 0x80] } else if alvo == 0 { vec![1, 0, 2, 7] } else { vec![1, 0, 2, 13] }),
            (2, 0, 0x82) => ok(vec![0x01, 0xFF]),
            (2, 0, 0x83) => ok(vec![st.bateria.1 as u8, st.bateria.0]),
            (2, 0, 0x05) => {
                st.ativo = d[0].clamp(1, 3);
                ok(vec![st.ativo])
            }
            (2, 0, 0x85) => ok(vec![st.ativo]),
            (2, 0, 0x86) => ok(vec![3]),
            (2, 0, 0x0D) => {
                // reset de perfil: volta aos padrões
                let novo = MouseSimulado::new();
                let padrao = novo.st.lock().unwrap();
                for (k, v) in padrao.mem.iter().filter(|(k, _)| k.0 == 2 && k.3 == d[0]) {
                    st.mem.insert(*k, v.clone());
                }
                ok(vec![d[0]])
            }
            (_, 0, 0x00) => None, // reset de fábrica: sem resposta
            (2, grupo::MACRO, _) => {
                let id = d[1];
                match c {
                    0x85 => {
                        let mut v = vec![0, 4, 0, 0];
                        for k in 1..=4u8 {
                            v.extend([0, if st.macros.contains_key(&k) { k } else { 0 }]);
                        }
                        ok(v)
                    }
                    0x86 => {
                        let nome = st.macros.get(&d[0]).map(|m| m.0.clone()).unwrap_or_default();
                        let mut v = vec![d[0], nome.len() as u8];
                        v.extend(nome);
                        ok(v)
                    }
                    0x06 => {
                        let n = d[1] as usize;
                        let nome = d[2..2 + n].to_vec();
                        st.macros.entry(d[0]).or_default().0 = nome;
                        ok(d[..2].to_vec())
                    }
                    0x81 => {
                        let t = st.macros.get(&id).map(|m| m.1.len()).unwrap_or(0) as u32;
                        let mut v = vec![0, id];
                        v.extend(t.to_be_bytes());
                        ok(v)
                    }
                    0x01 => {
                        let t = u32::from_be_bytes([d[2], d[3], d[4], d[5]]) as usize;
                        st.macros.entry(id).or_default().1 = vec![0; t];
                        ok(d[..6].to_vec())
                    }
                    0x03 => {
                        let off = u32::from_be_bytes([d[2], d[3], d[4], d[5]]) as usize;
                        let n = d[6] as usize;
                        let m = &mut st.macros.entry(id).or_default().1;
                        if m.len() < off + n {
                            m.resize(off + n, 0);
                        }
                        m[off..off + n].copy_from_slice(&d[7..7 + n]);
                        ok(d[..7].to_vec())
                    }
                    0x83 => {
                        let off = u32::from_be_bytes([d[2], d[3], d[4], d[5]]) as usize;
                        let n = d[6] as usize;
                        let m = st.macros.get(&id).map(|m| m.1.clone()).unwrap_or_default();
                        let mut v = d[..7].to_vec();
                        v.extend((0..n).map(|i| m.get(off + i).copied().unwrap_or(0)));
                        ok(v)
                    }
                    0x02 => {
                        st.macros.remove(&id);
                        ok(d[..2].to_vec())
                    }
                    _ => Some((0xA3, vec![])),
                }
            }
            _ => {
                let k = chave(alvo, g, c, d);
                if leitura {
                    let v = st.mem.get(&k)?;
                    let mut out = vec![d[0]];
                    out.extend(v);
                    ok(out)
                } else {
                    let _ = len;
                    let n = (len as usize).min(d.len());
                    st.mem.insert(k, d[1..n.max(1)].to_vec());
                    ok(d[..n].to_vec())
                }
            }
        }
    }
}

impl Transport for MouseSimulado {
    fn set_feature(&mut self, f: &Frame) -> io::Result<()> {
        let mut st = self.st.lock().unwrap();
        st.recebidos.push(*f);
        let mut r = vec![0u8; REPORT + 1];
        match Self::responder(&mut st, f) {
            Some((status, dados)) => {
                r[1] = status;
                r[3..7].copy_from_slice(&f[2..6]);
                for (i, b) in dados.iter().take(REPORT - DATA).enumerate() {
                    r[1 + DATA + i] = *b;
                }
            }
            None => r[1] = 0,
        }
        // como o receptor real: gravar o efeito da luz responde A1 com o cabeçalho zerado
        if f[2] == 1 && f[4] == grupo::LUZ && f[5] == 0x00 && r[1] == estado::OK {
            r[3..8].fill(0);
        }
        st.resposta = r;
        Ok(())
    }

    fn get_feature(&mut self) -> io::Result<Vec<u8>> {
        Ok(self.st.lock().unwrap().resposta.clone())
    }

    fn describe(&self) -> String {
        "mouse simulado".into()
    }
}
