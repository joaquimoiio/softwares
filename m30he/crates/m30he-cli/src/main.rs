//! `m30he` — linha de comando do driver do M30 HE.

use clap::{Parser, Subcommand};
use m30he_core::guardian::{self, changed_bytes, write_targets};
use m30he_core::model::func::{self, LightPatch, PerformancePatch, EFFECTS};
use m30he_core::model::keycode;
use m30he_core::model::layout::{parse_keys, KEYS, NUM_KEYS, NUM_PROFILES};
use m30he_core::model::profile::{decode_readable, diff_readable, ProfileBytes};
use m30he_core::model::trigger::TriggerPatch;
use m30he_core::ops::{self, Edit};
use m30he_core::protocol::Region;
use m30he_core::snapshot::{self, Snapshot};
use m30he_core::Device;
use serde_json::Value;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

#[derive(Parser)]
#[command(name = "m30he", version, about = "Driver e ferramenta de configuração do teclado M30 HE")]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(clap::Args, Clone)]
struct Perfil {
    /// 1, 2 ou 3 (padrão: o ativo no teclado)
    #[arg(short, long)]
    perfil: Option<usize>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Estado atual: LEDs, luz, curso, remapeamentos
    Status,
    /// Salva TODA a memória de configuração (4 perfis)
    Backup { arquivo: Option<PathBuf> },
    /// Grava um backup de volta (só o que mudou, conferido)
    Restaurar {
        arquivo: PathBuf,
        /// só estes perfis (ex.: 1,3)
        #[arg(long)]
        perfis: Option<String>,
    },
    /// Salva um perfil em JSON legível/editável
    Exportar {
        arquivo: PathBuf,
        #[arg(long)]
        nome: Option<String>,
        #[command(flatten)]
        p: Perfil,
    },
    /// Grava um perfil JSON no teclado (mostra as mudanças antes)
    Aplicar {
        arquivo: PathBuf,
        /// só mostra o que mudaria
        #[arg(long)]
        sim: bool,
        #[command(flatten)]
        p: Perfil,
    },
    /// Compara o teclado com um perfil JSON (sai com 1 se diferente)
    Conferir {
        arquivo: PathBuf,
        #[command(flatten)]
        p: Perfil,
    },
    /// Efeito, brilho, velocidade, cor (sem argumentos lista os efeitos)
    Luz {
        #[arg(short, long)]
        efeito: Option<String>,
        #[arg(short, long)]
        brilho: Option<u8>,
        #[arg(short, long)]
        velocidade: Option<u8>,
        #[arg(long)]
        direcao: Option<u8>,
        #[arg(short, long)]
        cor: Option<String>,
        #[arg(long, conflicts_with = "multicor")]
        cor_unica: bool,
        #[arg(long)]
        multicor: bool,
        #[command(flatten)]
        p: Perfil,
    },
    /// Cor por tecla (efeito Personalizado): W,A,S,D=#ff0000 todas=branco
    Cor {
        atribuicoes: Vec<String>,
        #[command(flatten)]
        p: Perfil,
    },
    /// Acionamento / rapid trigger / zona morta por tecla (mm)
    Curso {
        /// ex.: W,A,S,D | todas | Q-T
        #[arg(short, long)]
        teclas: String,
        #[arg(short, long, value_parser = ["normal", "rt", "rt_continuo"])]
        modo: Option<String>,
        #[arg(short, long)]
        acionamento: Option<f64>,
        /// sensibilidade RT (desce e sobe)
        #[arg(long)]
        rt: Option<f64>,
        #[arg(long)]
        rt_desce: Option<f64>,
        #[arg(long)]
        rt_sobe: Option<f64>,
        #[arg(long)]
        zm_press: Option<f64>,
        #[arg(long)]
        zm_solta: Option<f64>,
        /// 0 Mag Pro, 1 Gateron Gaming, 2 Mag Max
        #[arg(long)]
        switch: Option<u8>,
        #[command(flatten)]
        p: Perfil,
    },
    /// Polling, tick, anti-bounce, modos e travas
    Desempenho {
        #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(["8000", "4000", "2000", "1000"]))]
        polling: Option<String>,
        #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(["0", "30", "60"]))]
        tick: Option<String>,
        #[arg(long, value_parser = ["baixo", "medio", "alto"])]
        anti_bounce: Option<String>,
        #[arg(long, value_parser = ["sim", "nao"])]
        ultrarrapido: Option<String>,
        #[arg(long, value_parser = ["sim", "nao"])]
        estabilidade: Option<String>,
        #[arg(long, value_parser = ["sim", "nao"])]
        trava_win: Option<String>,
        #[arg(long, value_parser = ["sim", "nao"])]
        trava_alt_tab: Option<String>,
        #[arg(long, value_parser = ["sim", "nao"])]
        trava_alt_f4: Option<String>,
        #[command(flatten)]
        p: Perfil,
    },
    /// Mostra/remapeia teclas: --camada 1 Tab=nada G=Insert
    Mapa {
        #[arg(short = 'l', long, default_value_t = 0)]
        camada: usize,
        atribuicoes: Vec<String>,
        #[command(flatten)]
        p: Perfil,
    },
    /// Mostra eventos e LEDs em tempo real
    Monitor {
        #[arg(long, default_value_t = 0.25)]
        intervalo: f64,
    },
    /// Profundidade ao vivo de cada tecla (liga o modo de depuração enquanto roda)
    Teste,
    /// Reaplica sua configuração salva sempre que o teclado conecta
    Guardiao {
        /// salva o estado ATUAL do teclado como o correto
        #[arg(long)]
        definir: bool,
        /// além de ao conectar, confere a cada N segundos (0 = só ao conectar)
        #[arg(long, default_value_t = 0.0)]
        intervalo: f64,
    },
    /// Abre o aplicativo gráfico
    App,
    /// Mede a velocidade de leitura
    Bench,
    /// (desenvolvimento) gera os dados do modo simulado da interface a partir de um backup
    #[command(hide = true)]
    UiDados { backup: PathBuf, saida: PathBuf },
}

type R<T> = Result<T, String>;

fn open() -> R<Device> {
    Device::open().map_err(|e| e.to_string())
}

fn profile_idx(d: &mut Device, p: &Perfil) -> R<usize> {
    match p.perfil {
        Some(n) if (1..=NUM_PROFILES).contains(&n) => Ok(n - 1),
        Some(n) => Err(format!("perfil {n} inválido (1–{NUM_PROFILES})")),
        None => Ok(d.active_profile().map_err(|e| e.to_string())? as usize),
    }
}

fn read_profile(d: &mut Device, p: usize) -> R<ProfileBytes> {
    let mut pb = ProfileBytes::default();
    for r in Region::ALL {
        pb.regs.insert(r, d.read_region(r, p).map_err(|e| e.to_string())?);
    }
    Ok(pb)
}

fn rgb(c: &str) -> (u8, u8, u8) {
    let v = u32::from_str_radix(c.trim_start_matches('#'), 16).unwrap_or(0);
    ((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

fn swatch(hex: &str, text: &str) -> String {
    let (r, g, b) = rgb(hex);
    let fg = if (r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000 > 128 { "30" } else { "97" };
    format!("\x1b[48;2;{r};{g};{b}m\x1b[{fg}m{text}\x1b[0m")
}

/// Desenha o teclado no terminal com uma cor e um texto por tecla.
fn render(cells: &[(String, String)], extra: &[String]) -> String {
    let unit = 7.0;
    let mut rows: Vec<(String, usize)> = vec![(String::new(), 0); 5];
    for (i, k) in KEYS.iter().enumerate() {
        let (row, vis) = &mut rows[k.y as usize];
        let col = (k.x * unit) as usize;
        if *vis < col {
            row.push_str(&" ".repeat(col - *vis));
            *vis = col;
        }
        let w = (k.w * unit) as usize - 1;
        let (hex, txt) = &cells[i];
        let t: String = txt.chars().take(w).collect();
        let pad = w - t.chars().count();
        let cell = format!("{}{}{}", " ".repeat(pad / 2), t, " ".repeat(pad - pad / 2));
        row.push_str(&swatch(hex, &cell));
        row.push(' ');
        *vis += w + 1;
    }
    let mut out = String::new();
    if !extra.is_empty() {
        let ex: Vec<String> = extra.iter().map(|c| swatch(c, &format!(" {c} "))).collect();
        out.push_str(&format!("  LEDs extras 29/30: {}\n", ex.join(" ")));
    }
    for (r, _) in rows {
        out.push_str("  ");
        out.push_str(&r);
        out.push('\n');
    }
    out
}

fn cmd_status() -> R<()> {
    let mut d = open()?;
    let info = d.info().map_err(|e| e.to_string())?;
    let act = d.active_profile().map_err(|e| e.to_string())? as usize;
    println!(
        "M30 HE em {} — firmware {} ({}) — perfil ativo: {}",
        d.path().map(|p| p.display().to_string()).unwrap_or_default(),
        info.fw,
        info.build,
        act + 1
    );
    let live = d.live_leds().map_err(|e| e.to_string())?;
    let hexs: Vec<String> = live.chunks(3).map(m30he_core::model::color::hex).collect();
    let cells: Vec<(String, String)> = (0..NUM_KEYS).map(|i| (hexs[i].clone(), KEYS[i].name.to_string())).collect();
    println!("\nLEDs agora:");
    print!("{}", render(&cells, &[hexs[29].clone(), hexs[30].clone()]));
    for p in 0..NUM_PROFILES {
        let pb = read_profile(&mut d, p)?;
        let v = decode_readable(&pb);
        let (l, ds) = (&v["luz"], &v["desempenho"]);
        println!("\n== Perfil {}{}  [Fn+{}]", p + 1, if p == act { " (ATIVO)" } else { "" }, &"QWE"[p..p + 1]);
        if !pb.is_initialized() {
            println!("   (não inicializado)");
            continue;
        }
        println!(
            "   luz: {}  brilho {}  velocidade {}  {}",
            l["efeito_nome"].as_str().unwrap_or("?"),
            l["brilho"],
            l["velocidade"],
            if l["cor_unica"] == true { format!("cor única {}", l["cor"].as_str().unwrap()) } else { "multicor".into() }
        );
        let yn = |b: &Value| if b == true { "sim" } else { "não" };
        println!(
            "   polling {} Hz · tick {} · anti-bounce {} · ultrarrápido {} · estabilidade {}",
            ds["polling_hz"], ds["tick_hz"], ds["anti_bounce"].as_str().unwrap_or("?"), yn(&ds["ultrarrapido"]), yn(&ds["estabilidade"])
        );
        let mut groups: Vec<(String, Vec<&str>)> = Vec::new();
        for (i, k) in KEYS.iter().enumerate() {
            let t = pb.trigger(i);
            let mut desc = format!("{} {:.2}mm", t.modo, t.acionamento);
            if t.modo != "normal" {
                desc += &format!(" RT {:.2}/{:.2}", t.rt_desce, t.rt_sobe);
            }
            if t.zm_press > 0.0 || t.zm_solta > 0.0 {
                desc += &format!(" ZM {:.2}/{:.2}", t.zm_press, t.zm_solta);
            }
            match groups.iter_mut().find(|g| g.0 == desc) {
                Some(g) => g.1.push(k.name),
                None => groups.push((desc, vec![k.name])),
            }
        }
        for (desc, ks) in groups {
            println!("   curso {desc:32} {}", ks.join(" "));
        }
        let diffs: Vec<String> = (0..NUM_KEYS)
            .filter(|&i| Some(pb.key_code(0, i)) != pb.default_code(0, i))
            .map(|i| format!("{}→{}", KEYS[i].name, keycode::name(pb.key_code(0, i))))
            .collect();
        if !diffs.is_empty() {
            println!("   remapeadas (camada 0): {}", diffs.join(", "));
        }
        for l in [1, 3] {
            for i in 0..NUM_KEYS {
                if keycode::is_dangerous(pb.key_code(l, i)) {
                    println!("   ⚠  Fn+{} = {} (camada {l}) — fácil de apertar sem querer", KEYS[i].name, keycode::label(pb.key_code(l, i)));
                }
            }
        }
    }
    Ok(())
}

fn edit(p: &Perfil, e: Edit) -> R<()> {
    let mut d = open()?;
    let pi = profile_idx(&mut d, p)?;
    let mut pb = read_profile(&mut d, pi)?;
    if !pb.is_initialized() {
        return Err(format!("perfil {} não está inicializado", pi + 1));
    }
    let plan = ops::plan(&e, &pb)?;
    let ch = write_targets(&mut d, pi, &mut pb, &plan.targets).map_err(|e| e.to_string())?;
    let n = changed_bytes(&ch);
    if n == 0 {
        println!("perfil {}: {} — já estava assim", pi + 1, plan.label);
    } else {
        println!("✓ perfil {}: {} ({n} byte(s) gravados e conferidos)", pi + 1, plan.label);
    }
    Ok(())
}

fn yn(v: &Option<String>) -> Option<bool> {
    v.as_ref().map(|s| s == "sim")
}

fn load_json(p: &PathBuf) -> R<Value> {
    let s = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
    serde_json::from_str(&s).map_err(|e| format!("{}: {e}", p.display()))
}

fn run(cmd: Cmd) -> R<ExitCode> {
    match cmd {
        Cmd::Status => cmd_status()?,
        Cmd::Backup { arquivo } => {
            let mut d = open()?;
            let t = Instant::now();
            let snap = Snapshot::read_all(&mut d).map_err(|e| e.to_string())?;
            let path = arquivo.unwrap_or_else(|| snapshot::backup_dir().join(format!("{}-manual.json", snapshot::stamp())));
            snapshot::save_json(&snap.to_json(), &path).map_err(|e| e.to_string())?;
            println!("backup salvo em {} ({:.1}s)", path.display(), t.elapsed().as_secs_f64());
        }
        Cmd::Restaurar { arquivo, perfis } => {
            let snap = Snapshot::load(&arquivo)?;
            let only: Option<Vec<usize>> = perfis.map(|s| s.split(',').filter_map(|x| x.trim().parse::<usize>().ok()).map(|x| x - 1).collect());
            let mut d = open()?;
            let pre = snapshot::auto_backup(&mut d, "antes-de-restaurar")?;
            println!("(backup do estado atual em {})", pre.display());
            let ch = guardian::restore(&mut d, &snap, only.as_deref(), |m| println!("  {m}")).map_err(|e| e.to_string())?;
            println!("✓ {} byte(s) regravados e conferidos", changed_bytes(&ch));
        }
        Cmd::Exportar { arquivo, nome, p } => {
            let mut d = open()?;
            let pi = profile_idx(&mut d, &p)?;
            let pb = read_profile(&mut d, pi)?;
            snapshot::save_json(&snapshot::export_profile(&pb, pi, nome.as_deref().unwrap_or("")), &arquivo).map_err(|e| e.to_string())?;
            println!("perfil {} exportado para {}", pi + 1, arquivo.display());
        }
        Cmd::Aplicar { arquivo, sim, p } => {
            let v = load_json(&arquivo)?;
            let mut d = open()?;
            let pi = profile_idx(&mut d, &p)?;
            let mut pb = read_profile(&mut d, pi)?;
            let t = snapshot::profile_target(&v, &pb, true)?;
            let diffs = diff_readable(&pb, &t);
            if diffs.is_empty() {
                println!("perfil {}: nada a mudar", pi + 1);
                return Ok(ExitCode::SUCCESS);
            }
            for l in &diffs {
                println!("  {l}");
            }
            if sim {
                println!("(simulação: nada foi gravado)");
                return Ok(ExitCode::SUCCESS);
            }
            let pre = snapshot::auto_backup(&mut d, "antes-de-aplicar")?;
            println!("(backup em {})", pre.display());
            let targets: Vec<_> = Region::WRITABLE.iter().map(|&r| (r, t.get(r).to_vec())).collect();
            let ch = write_targets(&mut d, pi, &mut pb, &targets).map_err(|e| e.to_string())?;
            println!("✓ perfil {}: {} byte(s) gravados e conferidos", pi + 1, changed_bytes(&ch));
        }
        Cmd::Conferir { arquivo, p } => {
            let v = load_json(&arquivo)?;
            let mut d = open()?;
            let pi = profile_idx(&mut d, &p)?;
            let pb = read_profile(&mut d, pi)?;
            let t = snapshot::profile_target(&v, &pb, true)?;
            let diffs = diff_readable(&pb, &t);
            if diffs.is_empty() {
                println!("✓ perfil {} igual ao arquivo", pi + 1);
            } else {
                for l in &diffs {
                    println!("  {l}");
                }
                return Ok(ExitCode::from(1));
            }
        }
        Cmd::Luz { efeito, brilho, velocidade, direcao, cor, cor_unica, multicor, p } => {
            if efeito.is_none() && brilho.is_none() && velocidade.is_none() && direcao.is_none() && cor.is_none() && !cor_unica && !multicor {
                for (i, e) in EFFECTS.iter().enumerate() {
                    println!("{i:3}  {e}");
                }
                return Ok(ExitCode::SUCCESS);
            }
            let patch = LightPatch {
                efeito: efeito.map(Value::String),
                brilho,
                velocidade,
                direcao,
                cor: cor.clone(),
                cor_unica: if cor_unica || (cor.is_some() && !multicor) { Some(true) } else if multicor { Some(false) } else { None },
            };
            edit(&p, Edit::Luz { patch })?;
        }
        Cmd::Cor { atribuicoes, p } => {
            if atribuicoes.is_empty() {
                return Err("use: m30he cor W,A,S,D=#ff0000 todas=branco".into());
            }
            for a in atribuicoes {
                let (k, c) = a.split_once('=').ok_or(format!("formato: TECLAS=COR ({a})"))?;
                edit(&p, Edit::Cores { teclas: parse_keys(k)?, cor: c.into() })?;
            }
        }
        Cmd::Curso { teclas, modo, acionamento, rt, rt_desce, rt_sobe, zm_press, zm_solta, switch, p } => {
            let patch = TriggerPatch { modo, prioridade: None, acionamento, rt_desce: rt_desce.or(rt), rt_sobe: rt_sobe.or(rt), zm_press, zm_solta, switch };
            edit(&p, Edit::Curso { teclas: parse_keys(&teclas)?, patch })?;
        }
        Cmd::Desempenho { polling, tick, anti_bounce, ultrarrapido, estabilidade, trava_win, trava_alt_tab, trava_alt_f4, p } => {
            let patch = PerformancePatch {
                polling_hz: polling.map(|s| s.parse().unwrap()),
                tick_hz: tick.map(|s| s.parse().unwrap()),
                anti_bounce,
                ultrarrapido: yn(&ultrarrapido),
                estabilidade: yn(&estabilidade),
                trava_win: yn(&trava_win),
                trava_alt_tab: yn(&trava_alt_tab),
                trava_alt_f4: yn(&trava_alt_f4),
            };
            edit(&p, Edit::Desempenho { patch })?;
        }
        Cmd::Mapa { camada, atribuicoes, p } => {
            if camada > 3 {
                return Err("camada vai de 0 a 3".into());
            }
            if atribuicoes.is_empty() {
                let mut d = open()?;
                let pi = profile_idx(&mut d, &p)?;
                let pb = read_profile(&mut d, pi)?;
                println!("Perfil {} — camada {camada} (* = diferente da fábrica)", pi + 1);
                let cells: Vec<(String, String)> = (0..NUM_KEYS)
                    .map(|i| {
                        let c = pb.key_code(camada, i);
                        let changed = Some(c) != pb.default_code(camada, i);
                        (if changed { "#5b3fd6".into() } else { "#2a2d36".into() }, format!("{}{}", keycode::label(c), if changed { "*" } else { "" }))
                    })
                    .collect();
                print!("{}", render(&cells, &[]));
                return Ok(ExitCode::SUCCESS);
            }
            for a in atribuicoes {
                let (k, c) = a.split_once('=').ok_or(format!("formato: TECLAS=FUNÇÃO ({a})"))?;
                let teclas = parse_keys(k)?;
                if c.trim().eq_ignore_ascii_case("fabrica") {
                    edit(&p, Edit::MapaFabrica { camada: Some(camada), teclas })?;
                } else {
                    edit(&p, Edit::Mapa { camada, teclas, code: keycode::parse(c)? })?;
                }
            }
        }
        Cmd::Monitor { intervalo } => {
            let mut d = open()?;
            println!("monitorando (Ctrl+C para sair)…");
            let mut last_leds = Vec::new();
            loop {
                for e in d.poll_events(Duration::from_secs_f64(intervalo)).map_err(|e| e.to_string())? {
                    let hex: String = e[..16].iter().map(|b| format!("{b:02x} ")).collect();
                    let what = match e[0] {
                        0xA0 => format!("profundidade {:.2} mm (tecla {},{},{})", ((e[6] as u16) << 8 | e[7] as u16) as f64 / 100.0, e[1], e[2], e[3]),
                        0xA1 => format!("perfil ativo → {}", e[2] + 1),
                        0xA2 => "reset".into(),
                        _ => String::new(),
                    };
                    println!("{} evento {hex} {what}", snapshot::now_str());
                }
                let l = d.read_raw(m30he_core::protocol::sub::LIVE_LEDS, 0, 93).map_err(|e| e.to_string())?;
                if l != last_leds {
                    let hexs: Vec<String> = l.chunks(3).map(m30he_core::model::color::hex).collect();
                    let cells: Vec<(String, String)> = (0..NUM_KEYS).map(|i| (hexs[i].clone(), KEYS[i].name.into())).collect();
                    print!("\x1b[2J\x1b[H{}", render(&cells, &hexs[29..31]));
                    last_leds = l;
                }
            }
        }
        Cmd::Teste => cmd_teste()?,
        Cmd::Guardiao { definir, intervalo } => {
            if definir {
                let p = guardian::define()?;
                println!("estado atual dos perfis 1–3 salvo em {}", p.display());
            } else {
                guardian::run((intervalo > 0.0).then(|| Duration::from_secs_f64(intervalo)))?;
            }
        }
        Cmd::App => {
            let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("m30he-app")));
            let exe = exe.filter(|p| p.exists()).unwrap_or_else(|| PathBuf::from("m30he-app"));
            let err = std::process::Command::new(&exe).spawn();
            if let Err(e) = err {
                return Err(format!("não consegui abrir {}: {e}", exe.display()));
            }
        }
        Cmd::UiDados { backup, saida } => {
            let snap = Snapshot::load(&backup)?;
            let views: Vec<Value> = (0..NUM_PROFILES).map(|p| m30he_core::session::profile_view(&snap.profiles[&p], p)).collect();
            let v = serde_json::json!({
                "info": snap.info,
                "ativo": snap.active,
                "perfis": views,
                "catalogo": {
                    "keycodes": keycode::catalog(),
                    "efeitos": EFFECTS,
                    "layout": KEYS,
                    "switches": m30he_core::model::trigger::SWITCHES.iter().map(|(n, t)| serde_json::json!({"nome": n, "curso": *t as f64 / 100.0})).collect::<Vec<_>>(),
                    "macros_capacidade": m30he_core::model::macros::capacity_actions(),
                },
            });
            std::fs::write(&saida, serde_json::to_string(&v).unwrap()).map_err(|e| e.to_string())?;
        }
        Cmd::Bench => {
            let mut d = open()?;
            let t = Instant::now();
            let n = 20;
            for _ in 0..n {
                d.read_raw(Region::Func.read_sub(), 0, 56).map_err(|e| e.to_string())?;
            }
            let per = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
            let t = Instant::now();
            let _ = Snapshot::read_all(&mut d).map_err(|e| e.to_string())?;
            println!("{per:.2} ms por pedido · backup completo (4 perfis) em {:.2}s", t.elapsed().as_secs_f64());
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_teste() -> R<()> {
    let mut d = open()?;
    let p = d.active_profile().map_err(|e| e.to_string())? as usize;
    let pb = read_profile(&mut d, p)?;
    let mut lookup = std::collections::HashMap::new();
    for k in 0..NUM_KEYS {
        if let Some(c) = pb.default_code(0, k) {
            lookup.entry(c).or_insert(k);
        }
    }
    let mut f = pb.get(Region::Func).to_vec();
    f[func::DEBUG_BYTE] |= func::DEBUG_BIT;
    d.write_region(Region::Func, p, 0, &f).map_err(|e| e.to_string())?;
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    {
        let s = stop.clone();
        let _ = ctrlc_hook(move || s.store(true, std::sync::atomic::Ordering::SeqCst));
    }
    println!("aperte as teclas (Ctrl+C para sair)…");
    let mut depth = [0f64; NUM_KEYS];
    let mut peak = [0f64; NUM_KEYS];
    let res: R<()> = (|| {
        while !stop.load(std::sync::atomic::Ordering::SeqCst) {
            for e in d.poll_events(Duration::from_millis(30)).map_err(|e| e.to_string())? {
                if e[0] != 0xA0 {
                    continue;
                }
                let k = if [e[1], e[2], e[3]] == [224, 0, 0] { Some(26) } else { lookup.get(&[e[1], e[2], e[3]]).copied() };
                if let Some(k) = k {
                    depth[k] = ((e[6] as u16) << 8 | e[7] as u16) as f64 / 100.0;
                    peak[k] = peak[k].max(depth[k]);
                }
            }
            let cells: Vec<(String, String)> = (0..NUM_KEYS)
                .map(|i| {
                    let t = (depth[i] / 3.5).clamp(0.0, 1.0);
                    let c = format!("#{:02x}{:02x}{:02x}", (40.0 + 200.0 * t) as u8, (45.0 + 80.0 * t) as u8, (60.0 + 20.0 * (1.0 - t)) as u8);
                    (c, format!("{} {:.1}", KEYS[i].name, depth[i]))
                })
                .collect();
            print!("\x1b[2J\x1b[Hprofundidade (mm) — perfil {}\n{}", p + 1, render(&cells, &[]));
            let pk: Vec<String> = (0..NUM_KEYS).filter(|&i| peak[i] > 0.0).map(|i| format!("{} {:.2}", KEYS[i].name, peak[i])).collect();
            println!("pico: {}", pk.join(" · "));
        }
        Ok(())
    })();
    f[func::DEBUG_BYTE] &= !func::DEBUG_BIT;
    d.write_region(Region::Func, p, 0, &f).map_err(|e| e.to_string())?;
    println!("modo de depuração desligado");
    res
}

/// Ctrl+C sem dependências: SIGINT só marca a flag.
fn ctrlc_hook(f: impl Fn() + Send + Sync + 'static) -> Result<(), ()> {
    static HOOK: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> = std::sync::OnceLock::new();
    let _ = HOOK.set(Box::new(f));
    extern "C" fn on_sigint(_: i32) {
        if let Some(h) = HOOK.get() {
            h();
        }
    }
    unsafe extern "C" {
        fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
    }
    unsafe { signal(2, on_sigint) };
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let cmd = cli.cmd.unwrap_or(Cmd::Status);
    match run(cmd) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("erro: {e}");
            ExitCode::from(2)
        }
    }
}
