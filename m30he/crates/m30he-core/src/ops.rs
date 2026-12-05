//! Edições de alto nível: recebem os bytes atuais (cache) e devolvem os bytes-alvo
//! de cada região. Não falam com o teclado — a sessão grava as diferenças, confere e
//! registra no histórico de desfazer.

use crate::model::advanced::{self, Dks, Mt, MAX_SLOTS};
use crate::model::color::parse_color;
use crate::model::func::{self, LightPatch, PerformancePatch};
use crate::model::keycode::{self, kind, Code};
use crate::model::layout::NUM_KEYS;
use crate::model::macros::{self, Action};
use crate::model::profile::ProfileBytes;
use crate::model::trigger::{self, TriggerPatch};
use crate::protocol::Region;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Edit {
    Luz { patch: LightPatch },
    Desempenho { patch: PerformancePatch },
    Curso { teclas: Vec<usize>, patch: TriggerPatch },
    Cores { teclas: Vec<usize>, cor: String },
    /// 29 cores (pintura/preset)
    CoresTodas { cores: Vec<String> },
    Mapa { camada: usize, teclas: Vec<usize>, code: Code },
    MapaFabrica { camada: Option<usize>, teclas: Vec<usize> },
    Dks { camada: usize, tecla: usize, dks: Dks },
    Mt { camada: usize, tecla: usize, mt: Mt },
    Tgl { camada: usize, tecla: usize, code: Code },
    Par {
        modo: String,
        camada: usize,
        a: usize,
        b: usize,
        acionamento: f64,
        rt_desce: f64,
        rt_sobe: f64,
        #[serde(default)]
        prioridade: u8,
    },
    RemoverAvancada { camada: usize, tecla: usize },
    MacroSalvar { id: usize, acoes: Vec<Action> },
    MacroLigar { camada: usize, tecla: usize, id: usize, modo: u8 },
    /// aplica um perfil JSON legível (`m30he-perfil/1`)
    AplicarPerfil { perfil: serde_json::Value, #[serde(default = "yes")] usar_bruto: bool },
}

fn yes() -> bool {
    true
}

pub struct Plan {
    pub label: String,
    pub targets: Vec<(Region, Vec<u8>)>,
}

fn check_keys(keys: &[usize]) -> Result<(), String> {
    if keys.is_empty() {
        return Err("nenhuma tecla selecionada".into());
    }
    if let Some(k) = keys.iter().find(|&&k| k >= NUM_KEYS) {
        return Err(format!("tecla {k} não existe"));
    }
    Ok(())
}

fn check_layer(l: usize) -> Result<(), String> {
    if l >= 4 {
        return Err(format!("camada {l} não existe"));
    }
    Ok(())
}

fn keys_desc(keys: &[usize]) -> String {
    if keys.len() == NUM_KEYS {
        return "todas as teclas".into();
    }
    let names: Vec<&str> = keys.iter().take(6).map(|&k| crate::model::layout::key_name(k)).collect();
    let more = if keys.len() > 6 { format!(" +{}", keys.len() - 6) } else { String::new() };
    format!("{}{more}", names.join(", "))
}

fn set_code(keys: &mut [u8], layer: usize, key: usize, c: Code) {
    let o = layer * 512 + key * 3;
    keys[o..o + 3].copy_from_slice(&c);
}

fn factory(p: &ProfileBytes, layer: usize, key: usize) -> Code {
    p.default_code(layer, key).unwrap_or(keycode::DEFAULT)
}

/// Se a tecla tinha um par RS/SOCD/OKS, devolve a outra tecla.
fn pair_partner(p: &ProfileBytes, layer: usize, key: usize) -> Option<usize> {
    let c = p.key_code(layer, key);
    matches!(c[0], kind::RS | kind::SOCD | kind::OKS).then_some(c[2] as usize).filter(|&o| o < NUM_KEYS)
}

/// Desfaz o que a tecla tinha de avançado (inclusive o par) e devolve o mapa limpo.
fn clear_advanced(p: &ProfileBytes, keys: &mut [u8], layer: usize, key: usize) {
    if let Some(o) = pair_partner(p, layer, key) {
        set_code(keys, layer, o, factory(p, layer, o));
    }
    let c = p.key_code(layer, key);
    if matches!(c[0], kind::DKS | kind::TGL | kind::MT | kind::RS | kind::SOCD | kind::OKS | kind::MACRO) {
        set_code(keys, layer, key, factory(p, layer, key));
    }
}

fn slot_for(p: &ProfileBytes, keys_now: &[u8], layer: usize, key: usize, kinds: &[u8]) -> Result<usize, String> {
    let c = p.key_code(layer, key);
    if kinds.contains(&c[0]) && c[0] != kind::RS && c[0] != kind::SOCD && c[0] != kind::OKS && (c[1] as usize) < MAX_SLOTS {
        return Ok(c[1] as usize); // reaproveita o slot da própria tecla
    }
    let used = advanced::used_slots(keys_now, NUM_KEYS, kinds);
    advanced::free_slot(&used).ok_or("todos os 32 espaços deste tipo estão em uso neste perfil".into())
}

pub fn plan(edit: &Edit, p: &ProfileBytes) -> Result<Plan, String> {
    let mut func_b = p.get(Region::Func).to_vec();
    let mut trig = p.get(Region::Triggers).to_vec();
    let mut colors = p.get(Region::Colors).to_vec();
    let mut keys = p.get(Region::Keys).to_vec();
    let mut dks = p.get(Region::Dks).to_vec();
    let mut mt = p.get(Region::Mt).to_vec();
    let mut tgl = p.get(Region::Tgl).to_vec();
    let mut touched: Vec<Region> = Vec::new();
    let label: String;
    match edit {
        Edit::Luz { patch } => {
            func::apply_light(&mut func_b, patch)?;
            touched.push(Region::Func);
            label = describe_light(patch);
        }
        Edit::Desempenho { patch } => {
            func::apply_performance(&mut func_b, patch)?;
            touched.push(Region::Func);
            label = "desempenho geral".into();
        }
        Edit::Curso { teclas, patch } => {
            check_keys(teclas)?;
            for &k in teclas {
                let n = trigger::encode(&trig[k * 8..k * 8 + 8], patch)?;
                trig[k * 8..k * 8 + 8].copy_from_slice(&n);
            }
            touched.push(Region::Triggers);
            label = format!("curso: {}", keys_desc(teclas));
        }
        Edit::Cores { teclas, cor } => {
            check_keys(teclas)?;
            let c = parse_color(cor)?;
            for &k in teclas {
                colors[k * 3..k * 3 + 3].copy_from_slice(&c);
            }
            touched.push(Region::Colors);
            label = format!("cor {cor}: {}", keys_desc(teclas));
        }
        Edit::CoresTodas { cores } => {
            if cores.len() != NUM_KEYS {
                return Err(format!("esperado {NUM_KEYS} cores"));
            }
            for (k, c) in cores.iter().enumerate() {
                colors[k * 3..k * 3 + 3].copy_from_slice(&parse_color(c)?);
            }
            touched.push(Region::Colors);
            label = "cores por tecla".into();
        }
        Edit::Mapa { camada, teclas, code } => {
            check_layer(*camada)?;
            check_keys(teclas)?;
            if matches!(code[0], kind::DKS | kind::TGL | kind::MT | kind::RS | kind::SOCD | kind::OKS) {
                return Err("use o editor de teclas avançadas para isso".into());
            }
            for &k in teclas {
                clear_advanced(p, &mut keys, *camada, k);
                set_code(&mut keys, *camada, k, *code);
            }
            touched.push(Region::Keys);
            label = format!("camada {}: {} → {}", camada, keys_desc(teclas), keycode::label(*code));
        }
        Edit::MapaFabrica { camada, teclas } => {
            check_keys(teclas)?;
            let layers: Vec<usize> = match camada {
                Some(l) => {
                    check_layer(*l)?;
                    vec![*l]
                }
                None => (0..4).collect(),
            };
            for &l in &layers {
                for &k in teclas {
                    clear_advanced(p, &mut keys, l, k);
                    set_code(&mut keys, l, k, factory(p, l, k));
                }
            }
            touched.push(Region::Keys);
            label = format!("mapa de fábrica: {}", keys_desc(teclas));
        }
        Edit::Dks { camada, tecla, dks: d } => {
            check_layer(*camada)?;
            check_keys(&[*tecla])?;
            let mut base = keys.clone();
            clear_advanced(p, &mut base, *camada, *tecla);
            let slot = slot_for(p, &base, *camada, *tecla, &[kind::DKS])?;
            let enc = advanced::dks_encode(d)?;
            dks[slot * 24..slot * 24 + 24].copy_from_slice(&enc);
            keys = base;
            set_code(&mut keys, *camada, *tecla, [kind::DKS, slot as u8, 0]);
            touched.extend([Region::Dks, Region::Keys]);
            label = format!("DKS em {}", crate::model::layout::key_name(*tecla));
        }
        Edit::Mt { camada, tecla, mt: m } => {
            check_layer(*camada)?;
            check_keys(&[*tecla])?;
            let mut base = keys.clone();
            clear_advanced(p, &mut base, *camada, *tecla);
            let slot = slot_for(p, &base, *camada, *tecla, &advanced::MT_KINDS)?;
            let (enc, c2) = advanced::mt_encode(m)?;
            mt[slot * 6..slot * 6 + 6].copy_from_slice(&enc);
            keys = base;
            set_code(&mut keys, *camada, *tecla, [kind::MT, slot as u8, c2]);
            touched.extend([Region::Mt, Region::Keys]);
            label = format!("MT em {}", crate::model::layout::key_name(*tecla));
        }
        Edit::Tgl { camada, tecla, code } => {
            check_layer(*camada)?;
            check_keys(&[*tecla])?;
            let mut base = keys.clone();
            clear_advanced(p, &mut base, *camada, *tecla);
            let slot = slot_for(p, &base, *camada, *tecla, &[kind::TGL])?;
            tgl[slot * 3..slot * 3 + 3].copy_from_slice(code);
            keys = base;
            set_code(&mut keys, *camada, *tecla, [kind::TGL, slot as u8, 0]);
            touched.extend([Region::Tgl, Region::Keys]);
            label = format!("TGL em {}", crate::model::layout::key_name(*tecla));
        }
        Edit::Par { modo, camada, a, b, acionamento, rt_desce, rt_sobe, prioridade } => {
            check_layer(*camada)?;
            check_keys(&[*a, *b])?;
            if a == b {
                return Err("escolha duas teclas diferentes".into());
            }
            let t = advanced::pair_kind(modo).ok_or(format!("modo '{modo}' inválido (rs/socd/oks)"))?;
            let mut base = keys.clone();
            clear_advanced(p, &mut base, *camada, *a);
            clear_advanced(p, &mut base, *camada, *b);
            // as teclas mandam o código que têm na camada 0 (como o site oficial)
            let ca = p.effective_code(0, *a);
            let cb = p.effective_code(0, *b);
            let used = advanced::used_slots(&base, NUM_KEYS, &advanced::MT_KINDS);
            let n = advanced::free_pair(&used).ok_or("não há 2 espaços MT livres seguidos neste perfil")?;
            // curso das duas teclas; prioridade só vale no SOCD (1/2 invertem para a outra tecla)
            let (pa, pb) = match (t, prioridade) {
                (kind::SOCD, 1) => (Some(1), Some(2)),
                (kind::SOCD, 2) => (Some(2), Some(1)),
                (kind::SOCD, x) if *x <= 3 => (Some(*x), Some(*x)),
                (kind::SOCD, _) => return Err("prioridade SOCD vai de 0 a 3".into()),
                _ => (None, None),
            };
            for (k, pri) in [(*a, pa), (*b, pb)] {
                let patch = TriggerPatch {
                    acionamento: Some(*acionamento),
                    rt_desce: Some(*rt_desce),
                    rt_sobe: Some(*rt_sobe),
                    prioridade: pri,
                    ..Default::default()
                };
                let enc = trigger::encode(&trig[k * 8..k * 8 + 8], &patch)?;
                trig[k * 8..k * 8 + 8].copy_from_slice(&enc);
            }
            let rel = |k: usize| ((trigger::decode(&trig[k * 8..k * 8 + 8]).rt_sobe * 100.0).round() as u32).min(255) as u8;
            let slot_bytes = |me: Code, other: Code, other_key: usize| -> [u8; 6] {
                if t == kind::OKS {
                    [me[0], me[1], me[2], rel(other_key), other[1], other[2]]
                } else {
                    [me[0], me[1], me[2], other[0], other[1], other[2]]
                }
            };
            mt[n * 6..n * 6 + 6].copy_from_slice(&slot_bytes(ca, cb, *b));
            mt[(n + 1) * 6..(n + 1) * 6 + 6].copy_from_slice(&slot_bytes(cb, ca, *a));
            keys = base;
            set_code(&mut keys, *camada, *a, [t, n as u8, *b as u8]);
            set_code(&mut keys, *camada, *b, [t, n as u8 + 1, *a as u8]);
            touched.extend([Region::Mt, Region::Keys, Region::Triggers]);
            label = format!(
                "{} {} + {}",
                modo.to_uppercase(),
                crate::model::layout::key_name(*a),
                crate::model::layout::key_name(*b)
            );
        }
        Edit::RemoverAvancada { camada, tecla } => {
            check_layer(*camada)?;
            check_keys(&[*tecla])?;
            clear_advanced(p, &mut keys, *camada, *tecla);
            touched.push(Region::Keys);
            label = format!("remover avançada de {}", crate::model::layout::key_name(*tecla));
        }
        Edit::MacroSalvar { id, acoes } => {
            if *id >= macros::APP_MACROS {
                return Err(format!("macro {} não existe (1–{})", id + 1, macros::APP_MACROS));
            }
            let mut list = macros::decode(p.get(Region::Macros));
            list[*id] = acoes.clone();
            let enc = macros::encode(&list)?;
            return Ok(Plan { label: format!("macro M{}", id + 1), targets: vec![(Region::Macros, enc)] });
        }
        Edit::MacroLigar { camada, tecla, id, modo } => {
            check_layer(*camada)?;
            check_keys(&[*tecla])?;
            if *id >= macros::APP_MACROS {
                return Err("macro inválida".into());
            }
            clear_advanced(p, &mut keys, *camada, *tecla);
            set_code(&mut keys, *camada, *tecla, [kind::MACRO, *id as u8, *modo]);
            touched.push(Region::Keys);
            label = format!("M{} em {}", id + 1, crate::model::layout::key_name(*tecla));
        }
        Edit::AplicarPerfil { perfil, usar_bruto } => {
            let t = crate::snapshot::profile_target(perfil, p, *usar_bruto)?;
            let name = perfil.get("nome").and_then(|n| n.as_str()).unwrap_or("arquivo");
            return Ok(Plan {
                label: format!("aplicar perfil \"{name}\""),
                targets: Region::WRITABLE.iter().map(|&r| (r, t.get(r).to_vec())).collect(),
            });
        }
    }
    touched.sort();
    touched.dedup();
    let targets = touched
        .into_iter()
        .map(|r| {
            let v = match r {
                Region::Func => func_b.clone(),
                Region::Triggers => trig.clone(),
                Region::Colors => colors.clone(),
                Region::Keys => keys.clone(),
                Region::Dks => dks.clone(),
                Region::Mt => mt.clone(),
                Region::Tgl => tgl.clone(),
                _ => unreachable!(),
            };
            (r, v)
        })
        .collect();
    Ok(Plan { label, targets })
}

fn describe_light(p: &LightPatch) -> String {
    let mut parts = Vec::new();
    if let Some(e) = &p.efeito {
        if let Ok(i) = func::effect_id(e) {
            parts.push(format!("efeito {}", func::EFFECTS[i as usize]));
        }
    }
    if let Some(b) = p.brilho {
        parts.push(format!("brilho {b}%"));
    }
    if let Some(v) = p.velocidade {
        parts.push(format!("velocidade {v}"));
    }
    if let Some(c) = &p.cor {
        parts.push(format!("cor {c}"));
    }
    if p.cor_unica.is_some() {
        parts.push("modo de cor".into());
    }
    if p.direcao.is_some() {
        parts.push("direção".into());
    }
    if parts.is_empty() {
        "luz".into()
    } else {
        format!("luz: {}", parts.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::Snapshot;
    use std::path::Path;

    fn prof0() -> ProfileBytes {
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/original.json");
        Snapshot::load(Path::new(p)).unwrap().profiles[&0].clone()
    }

    fn apply(p: &mut ProfileBytes, e: &Edit) {
        let pl = plan(e, p).unwrap();
        for (r, d) in pl.targets {
            p.regs.insert(r, d);
        }
    }

    #[test]
    fn rs_pair_allocates_two_slots_and_removal_restores_factory() {
        let mut p = prof0();
        let orig = p.clone();
        let (a, d) = (14, 16); // A e D
        apply(&mut p, &Edit::Par { modo: "socd".into(), camada: 0, a, b: d, acionamento: 1.5, rt_desce: 0.1, rt_sobe: 0.1, prioridade: 1 });
        assert_eq!(p.key_code(0, a), [kind::SOCD, 0, d as u8]);
        assert_eq!(p.key_code(0, d), [kind::SOCD, 1, a as u8]);
        assert_eq!(p.trigger(a).prioridade, 1);
        assert_eq!(p.trigger(d).prioridade, 2);
        assert_eq!(p.trigger(a).acionamento, 1.5);
        let b = advanced::scan(p.get(Region::Keys), p.get(Region::Dks), p.get(Region::Mt), p.get(Region::Tgl), NUM_KEYS);
        assert!(matches!(&b[0], advanced::Binding::Par { a: 14, b: 16, .. }));
        // um MT não pode pegar os slots do par
        apply(&mut p, &Edit::Mt { camada: 0, tecla: 0, mt: Mt { tocar: [16, 0, 41], segurar: [16, 1, 0], tempo_ms: 200 } });
        assert_eq!(p.key_code(0, 0), [kind::MT, 2, 20]);
        apply(&mut p, &Edit::RemoverAvancada { camada: 0, tecla: d });
        assert_eq!(p.key_code(0, a), orig.default_code(0, a).unwrap());
        assert_eq!(p.key_code(0, d), orig.default_code(0, d).unwrap());
    }

    #[test]
    fn slots_consider_every_layer() {
        let mut p = prof0();
        let m = Mt { tocar: [16, 0, 4], segurar: [16, 2, 0], tempo_ms: 150 };
        apply(&mut p, &Edit::Mt { camada: 2, tecla: 5, mt: m.clone() });
        apply(&mut p, &Edit::Mt { camada: 0, tecla: 5, mt: m.clone() });
        assert_eq!(p.key_code(2, 5)[1], 0);
        assert_eq!(p.key_code(0, 5)[1], 1);
        // reeditar reaproveita o slot
        apply(&mut p, &Edit::Mt { camada: 0, tecla: 5, mt: m });
        assert_eq!(p.key_code(0, 5)[1], 1);
    }

    #[test]
    fn light_edit_touches_only_func() {
        let p = prof0();
        let pl = plan(&Edit::Luz { patch: LightPatch { brilho: Some(40), ..Default::default() } }, &p).unwrap();
        assert_eq!(pl.targets.len(), 1);
        assert_eq!(pl.targets[0].1[9], 40);
        assert_eq!(pl.label, "luz: brilho 40%");
    }
}
