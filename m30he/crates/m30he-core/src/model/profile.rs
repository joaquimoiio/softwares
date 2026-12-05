//! Um perfil = os bytes de todas as regiões. Conversão para o JSON legível
//! (`m30he-perfil/1`, compatível com a versão Python) e de volta.

use super::color::{hex, parse_color};
use super::layout::{key_index, KEYS, NUM_KEYS};
use super::{func, keycode, trigger};
use crate::protocol::Region;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProfileBytes {
    pub regs: BTreeMap<Region, Vec<u8>>,
}

impl ProfileBytes {
    pub fn get(&self, r: Region) -> &[u8] {
        self.regs.get(&r).map(|v| v.as_slice()).unwrap_or(&[])
    }
    pub fn get_mut(&mut self, r: Region) -> &mut Vec<u8> {
        self.regs.entry(r).or_insert_with(|| vec![0; r.size()])
    }
    pub fn is_initialized(&self) -> bool {
        func::is_valid(self.get(Region::Func))
    }
    pub fn key_code(&self, layer: usize, key: usize) -> keycode::Code {
        let k = self.get(Region::Keys);
        let o = layer * 512 + key * 3;
        [k[o], k[o + 1], k[o + 2]]
    }
    pub fn default_code(&self, layer: usize, key: usize) -> Option<keycode::Code> {
        let k = self.regs.get(&Region::DefaultKeys)?;
        let o = layer * 512 + key * 3;
        Some([k[o], k[o + 1], k[o + 2]])
    }
    /// Keycode efetivo (resolve "padrão" pelo mapa de fábrica).
    pub fn effective_code(&self, layer: usize, key: usize) -> keycode::Code {
        let c = self.key_code(layer, key);
        if c == keycode::DEFAULT {
            self.default_code(layer, key).unwrap_or(c)
        } else {
            c
        }
    }
    pub fn trigger(&self, key: usize) -> trigger::Trigger {
        trigger::decode(&self.get(Region::Triggers)[key * 8..key * 8 + 8])
    }
    pub fn color(&self, key: usize) -> String {
        hex(&self.get(Region::Colors)[key * 3..key * 3 + 3])
    }
}

pub fn decode_readable(p: &ProfileBytes) -> Value {
    let f = p.get(Region::Func);
    let mut teclas = Map::new();
    for (i, k) in KEYS.iter().enumerate() {
        let t = p.trigger(i);
        let mut v = serde_json::to_value(&t).unwrap();
        let o = v.as_object_mut().unwrap();
        o.remove("switch");
        o.insert("cor".into(), json!(p.color(i)));
        teclas.insert(k.name.into(), v);
    }
    let layer_map = |get: &dyn Fn(usize, usize) -> keycode::Code| {
        let mut m = Map::new();
        for l in 0..4 {
            let mut row = Map::new();
            for (i, k) in KEYS.iter().enumerate() {
                row.insert(k.name.into(), json!(keycode::name(get(l, i))));
            }
            m.insert(format!("camada{l}"), Value::Object(row));
        }
        Value::Object(m)
    };
    let mut out = json!({
        "luz": func::decode_light(f),
        "desempenho": func::decode_performance(f),
        "teclas": teclas,
        "mapa": layer_map(&|l, i| p.key_code(l, i)),
    });
    if p.regs.contains_key(&Region::DefaultKeys) {
        out["mapa_fabrica"] = layer_map(&|l, i| p.default_code(l, i).unwrap());
    }
    out
}

fn as_patch<T: serde::de::DeserializeOwned + Default>(v: Option<&Value>, what: &str) -> Result<T, String> {
    match v {
        None | Some(Value::Null) => Ok(T::default()),
        Some(v) => {
            // ignora campos só de leitura (ex.: efeito_nome)
            let mut v = v.clone();
            if let Some(o) = v.as_object_mut() {
                o.remove("efeito_nome");
            }
            serde_json::from_value(v).map_err(|e| format!("{what}: {e}"))
        }
    }
}

/// Aplica os campos legíveis por cima dos bytes `base` (o que não aparece fica igual).
pub fn encode_readable(prof: &Value, base: &ProfileBytes) -> Result<ProfileBytes, String> {
    let mut out = base.clone();
    {
        let f = out.get_mut(Region::Func);
        let lp: func::LightPatch = as_patch(prof.get("luz"), "luz")?;
        func::apply_light(f, &lp)?;
        let pp: func::PerformancePatch = as_patch(prof.get("desempenho"), "desempenho")?;
        func::apply_performance(f, &pp)?;
    }
    if let Some(teclas) = prof.get("teclas").and_then(|v| v.as_object()) {
        for (name, t) in teclas {
            let i = key_index(name).ok_or(format!("tecla desconhecida: {name}"))?;
            let mut t = t.clone();
            let cor = t.as_object_mut().and_then(|o| o.remove("cor"));
            let patch: trigger::TriggerPatch = serde_json::from_value(t).map_err(|e| format!("tecla {name}: {e}"))?;
            let tr = out.get_mut(Region::Triggers);
            let new = trigger::encode(&tr[i * 8..i * 8 + 8], &patch).map_err(|e| format!("tecla {name}: {e}"))?;
            tr[i * 8..i * 8 + 8].copy_from_slice(&new);
            if let Some(c) = cor.as_ref().and_then(|c| c.as_str()) {
                out.get_mut(Region::Colors)[i * 3..i * 3 + 3].copy_from_slice(&parse_color(c)?);
            }
        }
    }
    if let Some(mapa) = prof.get("mapa").and_then(|v| v.as_object()) {
        for (layer_name, row) in mapa {
            let layer: usize = layer_name
                .trim_start_matches("camada")
                .parse()
                .ok()
                .filter(|l| *l < 4)
                .ok_or(format!("camada inválida: {layer_name}"))?;
            for (name, code) in row.as_object().ok_or("mapa inválido")? {
                let i = key_index(name).ok_or(format!("tecla desconhecida: {name}"))?;
                let c = keycode::parse(code.as_str().ok_or("keycode deve ser texto")?)?;
                let o = layer * 512 + i * 3;
                out.get_mut(Region::Keys)[o..o + 3].copy_from_slice(&c);
            }
        }
    }
    Ok(out)
}

/// Diferenças legíveis entre dois perfis (a = teclado, b = arquivo).
pub fn diff_readable(a: &ProfileBytes, b: &ProfileBytes) -> Vec<String> {
    let (da, db) = (decode_readable(a), decode_readable(b));
    let mut out = Vec::new();
    for sec in ["luz", "desempenho"] {
        for (k, va) in da[sec].as_object().unwrap() {
            let vb = &db[sec][k];
            if va != vb {
                out.push(format!("{sec}.{k}: teclado={} arquivo={}", show(va), show(vb)));
            }
        }
    }
    for k in KEYS.iter() {
        for (f, va) in da["teclas"][k.name].as_object().unwrap() {
            let vb = &db["teclas"][k.name][f];
            if va != vb {
                out.push(format!("tecla {}.{f}: teclado={} arquivo={}", k.name, show(va), show(vb)));
            }
        }
    }
    for l in 0..4 {
        for i in 0..NUM_KEYS {
            let (ca, cb) = (a.key_code(l, i), b.key_code(l, i));
            if ca != cb {
                out.push(format!(
                    "mapa camada{l}.{}: teclado={} arquivo={}",
                    KEYS[i].name,
                    keycode::name(ca),
                    keycode::name(cb)
                ));
            }
        }
    }
    for r in [Region::Macros, Region::Dks, Region::Mt, Region::Tgl] {
        if a.get(r) != b.get(r) {
            out.push(format!("{}: bytes diferentes", r.key()));
        }
    }
    out
}

fn show(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}
