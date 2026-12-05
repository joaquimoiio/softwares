//! `wlmouse` — linha de comando do Beast Max.

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use wlmouse_core::backup;
use wlmouse_core::device::{Device, Erro};
use wlmouse_core::edicao::{gravar_perfil, Edicao};
use wlmouse_core::entrada::{self, Leitor, Movimento};
use wlmouse_core::model::*;
use wlmouse_core::protocol::{hex, Resposta, REPORT};
use wlmouse_core::simulado::MouseSimulado;
use wlmouse_core::transport::{self, Ligacao};

#[derive(Parser)]
#[command(name = "wlmouse", version, about = "Configura o mouse WLMOUSE Beast Max (receptor 4K/8K, receptor 1K ou cabo)")]
struct Cli {
    /// usa um mouse simulado em vez do de verdade
    #[arg(long, global = true)]
    simulado: bool,
    /// mostra cada pacote trocado
    #[arg(long, global = true)]
    log: bool,
    /// perfil a ler/alterar (1..3); padrão: o ativo
    #[arg(long, short, global = true)]
    perfil: Option<usize>,
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// conexão, versões, bateria e resumo dos perfis (padrão)
    Status,
    /// todas as configurações de um perfil (JSON)
    Perfil,
    /// espera o mouse acordar (mexa nele)
    Esperar {
        #[arg(default_value_t = 600)]
        segundos: u64,
    },
    /// muda uma configuração: polling, lod, sono, debounce, angulo, motion-sync, ripple,
    /// snap, alta-velocidade, turbo, combinacao, dpi-xy, dpi-ativo
    Set { campo: String, valor: String },
    /// define os estágios de DPI, ex.: `wlmouse dpi 400 800 1600 3200`
    Dpi { valores: Vec<u16> },
    /// troca o perfil ativo (1..3)
    Ativar { perfil: usize },
    /// salva um backup em ~/.config/wlmouse/backups
    Backup {
        #[arg(default_value = "manual")]
        etiqueta: String,
    },
    /// lista os backups
    Backups,
    /// restaura um backup (todos os perfis, ou só o de --perfil)
    Restaurar { arquivo: PathBuf },
    /// lê as macros gravadas no mouse
    Macros,
    /// mostra os avisos do mouse (DPI, perfil, bateria) e a taxa de atualização medida
    Monitor,
    /// pesquisa: envia um pedido cru em hex (`alvo len grupo cmd dados…`) e mostra a resposta
    Bruto { bytes: Vec<String> },
}

fn abrir(cli: &Cli) -> Result<Device, String> {
    let mut d = if cli.simulado {
        Device::new(Box::new(MouseSimulado::new()), Ligacao::Receptor8k)
    } else {
        let a = transport::procurar().into_iter().next().ok_or("Beast Max não encontrado (receptor ou cabo conectado?)")?;
        Device::open(&a.caminho, a.ligacao).map_err(|e| format!("{}: {e}", a.caminho.display()))?
    };
    if cli.log {
        d.log = Some(Box::new(|s: &str| eprintln!("{s}")));
    }
    Ok(d)
}

fn perfil_alvo(cli: &Cli, d: &mut Device) -> Result<usize, String> {
    match cli.perfil {
        Some(p) if (1..=PERFIS).contains(&p) => Ok(p - 1),
        Some(_) => Err(format!("perfil vai de 1 a {PERFIS}")),
        None => d.perfil_ativo().map_err(|e| e.to_string()),
    }
}

fn bool_de(s: &str) -> Result<bool, String> {
    match s.to_lowercase().as_str() {
        "1" | "sim" | "on" | "ligado" | "liga" | "true" => Ok(true),
        "0" | "nao" | "não" | "off" | "desligado" | "desliga" | "false" => Ok(false),
        _ => Err(format!("use sim/não, não '{s}'")),
    }
}

fn edicao_de(campo: &str, v: &str) -> Result<Edicao, String> {
    let n = || v.parse::<i64>().map_err(|_| format!("número inválido: {v}"));
    Ok(match campo.replace('_', "-").as_str() {
        "polling" => Edicao::Polling { valor: n()? as u16 },
        "lod" => Edicao::Lod { valor: v.replace(',', ".").parse().map_err(|_| "LOD inválido")? },
        "sono" => Edicao::Sono { valor: if v == "nunca" { 0 } else { n()? as u16 } },
        "debounce" => Edicao::Debounce { valor: n()? as u8 },
        "angulo" => Edicao::Angulo { valor: n()? as i8 },
        "motion-sync" => Edicao::MotionSync { valor: bool_de(v)? },
        "ripple" => Edicao::Ripple { valor: bool_de(v)? },
        "snap" => Edicao::Snap { valor: bool_de(v)? },
        "alta-velocidade" => Edicao::AltaVelocidade { valor: bool_de(v)? },
        "turbo" => Edicao::Turbo { valor: bool_de(v)? },
        "combinacao" => Edicao::Combinacao { valor: bool_de(v)? },
        "dpi-xy" => Edicao::DpiXy { valor: bool_de(v)? },
        "dpi-ativo" => Edicao::DpiAtivo { valor: (n()? as usize).saturating_sub(1) },
        _ => return Err(format!("campo desconhecido: {campo}")),
    })
}

fn opcoes_polling(d: &Device) -> Vec<u16> {
    POLLING.iter().map(|(h, _)| *h).filter(|&h| d.ligacao == Ligacao::Receptor8k || h <= 1000).collect()
}

fn resumo(p: &Perfil) -> String {
    let est: Vec<String> = p
        .estagios
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let v = if e.x == e.y { e.x.to_string() } else { format!("{}×{}", e.x, e.y) };
            if i == p.dpi_ativo {
                format!("[{v}]")
            } else {
                v
            }
        })
        .collect();
    let liga = |b: bool, n: &str| if b { Some(n.to_string()) } else { None };
    let extras: Vec<String> = [
        liga(p.motion_sync, "motion sync"),
        liga(p.alta_velocidade, "alta velocidade"),
        liga(p.turbo, "turbo"),
        liga(p.ripple, "ripple"),
        liga(p.snap, "angle snap"),
    ]
    .into_iter()
    .flatten()
    .collect();
    format!(
        "{} Hz · LOD {} mm · DPI {} · debounce {} ms · sono {} · ângulo {}°{}",
        p.polling,
        format!("{}", p.lod).replace('.', ","),
        est.join(" "),
        p.debounce,
        if p.sono == 0 { "nunca".into() } else { format!("{} min", p.sono) },
        p.angulo,
        if extras.is_empty() { String::new() } else { format!(" · {}", extras.join(", ")) }
    )
}

fn esperar(d: &mut Device, ate: Duration) -> Result<(), String> {
    let t0 = Instant::now();
    let mut avisou = false;
    loop {
        match d.versao_mouse() {
            Ok(_) => return Ok(()),
            Err(Erro::MouseAusente) => {
                if !avisou {
                    eprintln!("O mouse está dormindo — mexa ou clique nele…");
                    avisou = true;
                }
            }
            Err(e) => return Err(e.to_string()),
        }
        if t0.elapsed() > ate {
            return Err("o mouse não acordou".into());
        }
        std::thread::sleep(Duration::from_millis(700));
    }
}

fn run(cli: Cli) -> Result<(), String> {
    let mut d = abrir(&cli)?;
    let e = |e: Erro| e.to_string();
    match cli.cmd.as_ref().unwrap_or(&Cmd::Status) {
        Cmd::Status => {
            println!("Conexão: {} ({})", d.ligacao.nome(), d.describe());
            let v = d.versoes();
            if let Some(r) = &v.receptor {
                println!("Receptor: firmware {r}{}", v.radio.as_ref().map(|x| format!(" / rádio {x}")).unwrap_or_default());
            }
            let Some(fw) = v.mouse else {
                println!("Mouse: não responde (dormindo ou desligado). Mexa nele ou use `wlmouse esperar`.");
                return Ok(());
            };
            println!("Mouse: firmware {fw}{}", v.eid.filter(|&x| x != 0).map(|x| format!(" · variante {x:#06x}")).unwrap_or_default());
            if let Ok((n, c)) = d.bateria() {
                println!("Bateria: {n}%{}", if c { " (carregando)" } else { "" });
            }
            let ativo = d.perfil_ativo().map_err(e)?;
            for p in 0..PERFIS {
                let perfil = d.ler_perfil(p).map_err(e)?;
                let nome = d.nome_perfil(p).unwrap_or_default();
                let nome = if nome == format!("Profile {}", p + 1) { String::new() } else { nome };
                println!(
                    "{} Perfil {}{}: {}",
                    if p == ativo { "▶" } else { " " },
                    p + 1,
                    if nome.is_empty() { String::new() } else { format!(" «{nome}»") },
                    resumo(&perfil)
                );
                let b: Vec<String> = perfil.botoes.iter().enumerate().map(|(i, f)| format!("{}={}", i + 1, f.nome)).collect();
                println!("    botões: {}", b.join(" · "));
            }
            if d.ligacao == Ligacao::Receptor8k {
                if let Ok(r) = d.ler_receptor() {
                    let ef = match r.efeito {
                        0 => "apagado",
                        4 => "cor fixa",
                        5 => "respiração",
                        _ => "outro",
                    };
                    println!("LED do receptor: {ef} {} · brilho {}% · velocidade {}", r.cor, r.brilho, r.velocidade);
                }
            }
            println!("({} pedidos)", d.trocas);
        }
        Cmd::Perfil => {
            let p = perfil_alvo(&cli, &mut d)?;
            let perfil = d.ler_perfil(p).map_err(e)?;
            println!("{}", serde_json::to_string_pretty(&perfil).unwrap());
        }
        Cmd::Esperar { segundos } => {
            esperar(&mut d, Duration::from_secs(*segundos))?;
            println!("O mouse respondeu.");
        }
        Cmd::Set { campo, valor } => {
            let p = perfil_alvo(&cli, &mut d)?;
            let mut atual = d.ler_perfil(p).map_err(e)?;
            let mut ed = edicao_de(campo, valor)?;
            ed.validar(&atual, &opcoes_polling(&d))?;
            ed.aplicar(&mut d, p, &mut atual).map_err(e)?;
            println!("Perfil {}: {} (conferido).", p + 1, ed.rotulo());
        }
        Cmd::Dpi { valores } => {
            let p = perfil_alvo(&cli, &mut d)?;
            let mut atual = d.ler_perfil(p).map_err(e)?;
            let est = valores
                .iter()
                .enumerate()
                .map(|(i, &v)| Estagio { x: v, y: v, cor: atual.estagios.get(i).map(|x| x.cor.clone()).unwrap_or(CORES_PADRAO[i.min(5)].into()) })
                .collect();
            let mut ed = Edicao::Estagios { valor: est };
            ed.validar(&atual, &[])?;
            ed.aplicar(&mut d, p, &mut atual).map_err(e)?;
            println!("Perfil {}: {}", p + 1, resumo(&atual));
        }
        Cmd::Ativar { perfil } => {
            if !(1..=PERFIS).contains(perfil) {
                return Err(format!("perfil vai de 1 a {PERFIS}"));
            }
            d.ativar_perfil(perfil - 1).map_err(e)?;
            println!("Perfil ativo: {}", d.perfil_ativo().map_err(e)? + 1);
        }
        Cmd::Backup { etiqueta } => {
            let ativo = d.perfil_ativo().map_err(e)?;
            let mut perfis = vec![];
            let mut nomes = vec![];
            for p in 0..PERFIS {
                perfis.push(d.ler_perfil(p).map_err(e)?);
                nomes.push(d.nome_perfil(p).unwrap_or_default());
            }
            let b = backup::Backup {
                formato: backup::FORMATO.into(),
                criado: backup::agora(),
                firmware: d.versao_mouse().ok(),
                ativo,
                perfis,
                nomes,
                macros: d.ler_macros().map_err(e)?,
                receptor: if d.ligacao == Ligacao::Receptor8k { d.ler_receptor().ok() } else { None },
            };
            let c = backup::novo_caminho(etiqueta);
            backup::salvar(&b, &c).map_err(|x| x.to_string())?;
            println!("{}", c.display());
        }
        Cmd::Backups => {
            for c in backup::listar() {
                println!("{}", c.display());
            }
        }
        Cmd::Restaurar { arquivo } => {
            let b = backup::abrir(arquivo)?;
            let lista: Vec<usize> = match cli.perfil {
                Some(p) => vec![p.clamp(1, PERFIS) - 1],
                None => (0..b.perfis.len().min(PERFIS)).collect(),
            };
            for p in lista {
                let mut atual = d.ler_perfil(p).map_err(e)?;
                gravar_perfil(&mut d, p, &b.perfis[p], &mut atual).map_err(e)?;
                println!("Perfil {} restaurado: {}", p + 1, resumo(&atual));
            }
        }
        Cmd::Macros => {
            let m = d.ler_macros().map_err(e)?;
            if m.is_empty() {
                println!("Nenhuma macro gravada.");
            }
            for x in m {
                println!("Macro {} «{}»: {} eventos", x.id, x.nome, x.eventos.len());
            }
        }
        Cmd::Monitor => monitor(&cli)?,
        Cmd::Bruto { bytes } => {
            let b: Vec<u8> = bytes.iter().map(|s| u8::from_str_radix(s, 16)).collect::<Result<_, _>>().map_err(|_| "use bytes em hex")?;
            if b.len() < 4 {
                return Err("formato: alvo len grupo cmd [dados…]".into());
            }
            let mut f = [0u8; REPORT];
            f[2..2 + b.len()].copy_from_slice(&b);
            match d.troca_frame(&f) {
                Ok(r) => println!("estado {:02x} · {}", r.estado, hex(&r.dados[..(r.len as usize + 1).min(r.dados.len())])),
                Err(x) => println!("{x}"),
            }
            let _ = Resposta::parse;
        }
    }
    Ok(())
}

fn monitor(cli: &Cli) -> Result<(), String> {
    let a = transport::procurar().into_iter().next().ok_or("Beast Max não encontrado")?;
    let i = entrada::procurar(&a.caminho);
    let mut ev = i.eventos.as_ref().map(|p| Leitor::open(p)).transpose().map_err(|e| e.to_string())?;
    let mut mo = i.mouse.as_ref().map(|p| Leitor::open(p)).transpose().map_err(|e| e.to_string())?;
    let _ = cli;
    println!("Mexa e clique no mouse (Ctrl+C para sair).");
    let mut buf = [0u8; 64];
    let mut n = 0u32;
    let mut janela = Instant::now();
    loop {
        if let Some(l) = ev.as_mut() {
            while let Ok(Some(k)) = l.ler(Duration::ZERO, &mut buf) {
                if buf[0] == 4 {
                    println!("aviso: {}", hex(&buf[..k]));
                }
            }
        }
        if let Some(l) = mo.as_mut() {
            if let Ok(Some(k)) = l.ler(Duration::from_millis(20), &mut buf) {
                if let Some(m) = Movimento::parse(&buf[..k]) {
                    if m.dx != 0 || m.dy != 0 {
                        n += 1;
                    }
                }
            }
        } else {
            std::thread::sleep(Duration::from_millis(20));
        }
        if janela.elapsed() >= Duration::from_secs(1) {
            if n > 0 {
                println!("movimento: {} relatórios/s", n);
            }
            n = 0;
            janela = Instant::now();
        }
    }
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(cli) {
        eprintln!("erro: {e}");
        std::process::exit(1);
    }
}
