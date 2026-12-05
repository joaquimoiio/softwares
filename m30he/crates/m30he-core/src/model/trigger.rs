//! Curso por tecla (8 B):
//! `b0 = A0 | tipo_switch` · `b1 = prioridade<<4 | modo` · acionamento/RT desce/RT sobe =
//! valor−1 em 9 bits (b2+b3.0, b4+b5.0, b6+b7.0), passo 0,01 mm · zonas mortas em b5>>1 e b7>>1.
//! Diferente do site oficial: prioridade e modo ficam separados e a zona morta não perde 1.

use serde::{Deserialize, Serialize};

pub const STEP_MM: f64 = 0.01;
pub const MAX_RT: u16 = 220;
pub const MAX_DZ: u16 = 50;
pub const MIN_ACTUATION: u16 = 1;

pub const SWITCHES: [(&str, u16); 3] = [("Mag Pro", 370), ("Gateron Gaming", 340), ("Mag Max", 350)];

pub fn max_travel(switch: u8) -> u16 {
    SWITCHES.get(switch as usize).map(|s| s.1).unwrap_or(340)
}

pub const MODES: [&str; 3] = ["normal", "rt", "rt_continuo"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Trigger {
    pub modo: String,
    pub prioridade: u8,
    pub acionamento: f64,
    pub rt_desce: f64,
    pub rt_sobe: f64,
    pub zm_press: f64,
    pub zm_solta: f64,
    #[serde(default)]
    pub switch: u8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TriggerPatch {
    pub modo: Option<String>,
    pub prioridade: Option<u8>,
    pub acionamento: Option<f64>,
    pub rt_desce: Option<f64>,
    pub rt_sobe: Option<f64>,
    pub zm_press: Option<f64>,
    pub zm_solta: Option<f64>,
    pub switch: Option<u8>,
}

fn mm(steps: u16) -> f64 {
    (steps as f64 * STEP_MM * 100.0).round() / 100.0
}

fn steps(v: f64, lo: u16, hi: u16, what: &str) -> Result<u16, String> {
    let s = (v / STEP_MM).round();
    if s < lo as f64 || s > hi as f64 {
        return Err(format!("{what}: {v} mm fora de {:.2}..{:.2} mm", mm(lo), mm(hi)));
    }
    Ok(s as u16)
}

fn nine(lo: u8, hi: u8) -> u16 {
    lo as u16 | ((hi & 1) as u16) << 8
}

pub fn decode(d: &[u8]) -> Trigger {
    Trigger {
        modo: MODES.get((d[1] & 0x0F) as usize).unwrap_or(&"normal").to_string(),
        prioridade: d[1] >> 4,
        acionamento: mm(nine(d[2], d[3]) + 1),
        rt_desce: mm(nine(d[4], d[5]) + 1),
        rt_sobe: mm(nine(d[6], d[7]) + 1),
        zm_press: mm((d[5] >> 1) as u16),
        zm_solta: mm((d[7] >> 1) as u16),
        switch: d[0] & 0x0F,
    }
}

/// Aplica as mudanças sobre os 8 bytes atuais. Se nada mudar, devolve os mesmos bytes.
pub fn encode(base: &[u8], p: &TriggerPatch) -> Result<[u8; 8], String> {
    let mut d = [0u8; 8];
    d.copy_from_slice(&base[..8]);
    let cur = decode(&d);
    let switch = p.switch.unwrap_or(cur.switch);
    if switch as usize >= SWITCHES.len() {
        return Err(format!("tipo de switch {switch} inválido"));
    }
    let modo = p.modo.clone().unwrap_or(cur.modo);
    let mode = MODES.iter().position(|m| *m == modo).ok_or(format!("modo '{modo}' inválido (normal/rt/rt_continuo)"))? as u8;
    let prio = p.prioridade.unwrap_or(cur.prioridade);
    if prio > 3 {
        return Err("prioridade vai de 0 a 3".into());
    }
    let act = steps(p.acionamento.unwrap_or(cur.acionamento), MIN_ACTUATION, max_travel(switch), "acionamento")?;
    let rp = steps(p.rt_desce.unwrap_or(cur.rt_desce), 1, MAX_RT, "rt_desce")?;
    let rr = steps(p.rt_sobe.unwrap_or(cur.rt_sobe), 1, MAX_RT, "rt_sobe")?;
    let zp = steps(p.zm_press.unwrap_or(cur.zm_press), 0, MAX_DZ, "zm_press")? as u8;
    let zs = steps(p.zm_solta.unwrap_or(cur.zm_solta), 0, MAX_DZ, "zm_solta")? as u8;
    let mut n = d;
    n[0] = (d[0] & 0xF0) | switch;
    n[1] = prio << 4 | mode;
    n[2] = ((act - 1) & 0xFF) as u8;
    n[3] = (d[3] & 0xFE) | ((act - 1) >> 8) as u8;
    n[4] = ((rp - 1) & 0xFF) as u8;
    n[5] = ((rp - 1) >> 8) as u8 | zp << 1;
    n[6] = ((rr - 1) & 0xFF) as u8;
    n[7] = ((rr - 1) >> 8) as u8 | zs << 1;
    if n == d {
        return Ok(d);
    }
    if n[0] & 0xF0 == 0 {
        n[0] |= 0xA0; // o driver oficial sempre grava 0xA0|tipo
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_real_values() {
        let d = decode(&[0xa0, 0x01, 0x22, 0x00, 0x1d, 0x00, 0x1d, 0x00]);
        assert_eq!((d.modo.as_str(), d.acionamento, d.rt_desce, d.rt_sobe), ("rt", 0.35, 0.30, 0.30));
    }

    #[test]
    fn untouched_stays_identical_even_with_factory_zero_header() {
        let b = [0x00, 0x01, 0x95, 0x00, 0x13, 0x00, 0x13, 0x00];
        let p = TriggerPatch { acionamento: Some(1.5), ..Default::default() };
        assert_eq!(encode(&b, &p).unwrap(), b);
    }

    #[test]
    fn priority_does_not_leak_into_mode() {
        let b = [0xa0, 0x11, 0x22, 0, 0x1d, 0, 0x1d, 0];
        let n = encode(&b, &TriggerPatch { prioridade: Some(2), ..Default::default() }).unwrap();
        assert_eq!(n[1], 0x21);
        let n = encode(&n, &TriggerPatch { prioridade: Some(0), ..Default::default() }).unwrap();
        assert_eq!(n[1], 0x01);
    }

    #[test]
    fn deadzone_round_trips_without_losing_one() {
        let b = [0xa0, 0x01, 0x22, 0, 0x1d, 0, 0x1d, 0];
        let n = encode(&b, &TriggerPatch { zm_press: Some(0.1), zm_solta: Some(0.05), ..Default::default() }).unwrap();
        let d = decode(&n);
        assert_eq!((d.zm_press, d.zm_solta, d.rt_desce), (0.1, 0.05, 0.3));
    }

    #[test]
    fn limits() {
        let b = [0xa0, 0, 0x40, 0, 0x1d, 0, 0x1d, 0];
        assert!(encode(&b, &TriggerPatch { acionamento: Some(3.8), ..Default::default() }).is_err());
        assert!(encode(&b, &TriggerPatch { acionamento: Some(3.7), ..Default::default() }).is_ok());
        assert!(encode(&b, &TriggerPatch { rt_desce: Some(2.3), ..Default::default() }).is_err());
    }
}
