//! Uma mudança de configuração: grava, confere lendo de volta e sabe se desfazer.

use crate::device::{Device, Erro, Res};
use crate::model::*;
use crate::ops::Chave;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "campo", rename_all = "snake_case")]
pub enum Edicao {
    Polling { valor: u16 },
    Lod { valor: f32 },
    Sono { valor: u16 },
    Debounce { valor: u8 },
    Angulo { valor: i8 },
    MotionSync { valor: bool },
    Ripple { valor: bool },
    Snap { valor: bool },
    AltaVelocidade { valor: bool },
    Turbo { valor: bool },
    Combinacao { valor: bool },
    DpiXy { valor: bool },
    DpiAtivo { valor: usize },
    Estagios { valor: Vec<Estagio> },
    Botao { botao: usize, valor: Funcao },
}

fn sim(b: bool) -> &'static str {
    if b {
        "ligado"
    } else {
        "desligado"
    }
}

fn mm(v: f32) -> String {
    format!("{v}").replace('.', ",")
}

impl Edicao {
    pub fn rotulo(&self) -> String {
        match self {
            Edicao::Polling { valor } => format!("Polling em {valor} Hz"),
            Edicao::Lod { valor } => format!("LOD em {} mm", mm(*valor)),
            Edicao::Sono { valor: 0 } => "Mouse nunca dorme".into(),
            Edicao::Sono { valor } => format!("Dormir depois de {valor} min"),
            Edicao::Debounce { valor } => format!("Atraso do clique em {valor} ms"),
            Edicao::Angulo { valor } => format!("Correção de ângulo em {valor}°"),
            Edicao::MotionSync { valor } => format!("Motion Sync {}", sim(*valor)),
            Edicao::Ripple { valor } => format!("Controle de ondulação {}", sim(*valor)),
            Edicao::Snap { valor } => format!("Correção de linha reta {}", sim(*valor)),
            Edicao::AltaVelocidade { valor } => format!("Modo de alta velocidade {}", sim(*valor)),
            Edicao::Turbo { valor } => format!("Modo turbo {}", sim(*valor)),
            Edicao::Combinacao { valor } => format!("Atalhos de combinação {}", sim(*valor)),
            Edicao::DpiXy { valor } => format!("DPI X/Y separado {}", sim(*valor)),
            Edicao::DpiAtivo { valor } => format!("Estágio de DPI {} em uso", valor + 1),
            Edicao::Estagios { .. } => "Estágios de DPI".into(),
            Edicao::Botao { botao, valor } => format!("{}: {}", NOME_BOTAO.get(*botao).unwrap_or(&"Botão"), valor.descrever()),
        }
    }

    /// Valida e normaliza antes de gravar.
    pub fn validar(&mut self, atual: &Perfil, opcoes_polling: &[u16]) -> Result<(), String> {
        match self {
            Edicao::Polling { valor } => {
                if !opcoes_polling.contains(valor) {
                    return Err(format!("{valor} Hz não está disponível nesta conexão"));
                }
            }
            Edicao::Lod { valor } => {
                let d = (*valor * 10.0).round() as u8;
                if !LOD_OPCOES.contains(&d) {
                    return Err("LOD inválido".into());
                }
                *valor = d as f32 / 10.0;
            }
            Edicao::Sono { valor } => *valor = (*valor).min(30),
            Edicao::Debounce { valor } => *valor = (*valor).min(15),
            Edicao::Angulo { valor } => *valor = (*valor).clamp(-30, 30),
            Edicao::Turbo { valor: true } if !atual.alta_velocidade => {
                return Err("O modo turbo só funciona com o modo de alta velocidade ligado".into());
            }
            Edicao::DpiAtivo { valor } => {
                if *valor >= atual.estagios.len() {
                    return Err("estágio inexistente".into());
                }
            }
            Edicao::Estagios { valor } => {
                if valor.is_empty() || valor.len() > ESTAGIOS_MAX {
                    return Err(format!("use de 1 a {ESTAGIOS_MAX} estágios"));
                }
                for e in valor.iter_mut() {
                    e.x = dpi_valido(e.x);
                    e.y = if atual.dpi_xy { dpi_valido(e.y) } else { e.x };
                    cor_rgb(&e.cor)?;
                    e.cor = e.cor.to_lowercase();
                }
            }
            Edicao::Botao { botao, valor } => {
                if *botao >= BOTOES {
                    return Err("botão inexistente".into());
                }
                valor.codificar()?;
                valor.nome = valor.descrever();
                // o site oficial não deixa o mouse ficar sem clique esquerdo
                let esq = Funcao::mouse(1);
                let sobra = atual.botoes.iter().enumerate().any(|(i, f)| i != *botao && f.tipo == esq.tipo && f.valor == 1);
                if !sobra && !(valor.tipo == esq.tipo && valor.valor == 1) {
                    return Err("Deixe pelo menos um botão com clique esquerdo".into());
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Edições que desfazem esta, a partir do estado antes dela.
    pub fn inversas(&self, antes: &Perfil) -> Vec<Edicao> {
        match self {
            Edicao::Polling { .. } => vec![Edicao::Polling { valor: antes.polling }],
            Edicao::Lod { .. } => vec![Edicao::Lod { valor: antes.lod }],
            Edicao::Sono { .. } => vec![Edicao::Sono { valor: antes.sono }],
            Edicao::Debounce { .. } => vec![Edicao::Debounce { valor: antes.debounce }],
            Edicao::Angulo { .. } => vec![Edicao::Angulo { valor: antes.angulo }],
            Edicao::MotionSync { .. } => vec![Edicao::MotionSync { valor: antes.motion_sync }],
            Edicao::Ripple { .. } => vec![Edicao::Ripple { valor: antes.ripple }],
            Edicao::Snap { .. } => vec![Edicao::Snap { valor: antes.snap }],
            Edicao::AltaVelocidade { .. } => {
                let mut v = vec![Edicao::AltaVelocidade { valor: antes.alta_velocidade }];
                if antes.turbo {
                    v.push(Edicao::Turbo { valor: true });
                }
                v
            }
            Edicao::Turbo { .. } => vec![Edicao::Turbo { valor: antes.turbo }],
            Edicao::Combinacao { .. } => vec![Edicao::Combinacao { valor: antes.combinacao }],
            Edicao::DpiXy { .. } => vec![Edicao::DpiXy { valor: antes.dpi_xy }, Edicao::Estagios { valor: antes.estagios.clone() }],
            Edicao::DpiAtivo { .. } => vec![Edicao::DpiAtivo { valor: antes.dpi_ativo }],
            Edicao::Estagios { .. } => {
                vec![Edicao::Estagios { valor: antes.estagios.clone() }, Edicao::DpiAtivo { valor: antes.dpi_ativo }]
            }
            Edicao::Botao { botao, .. } => vec![Edicao::Botao { botao: *botao, valor: antes.botoes[*botao].clone() }],
        }
    }

    /// Grava no mouse, confere lendo de volta e atualiza o espelho `p`.
    pub fn aplicar(&self, d: &mut Device, perfil: usize, p: &mut Perfil) -> Res<()> {
        let conf = |nome: &str, esperado: String, lido: String| -> Res<()> {
            if esperado == lido {
                Ok(())
            } else {
                Err(Erro::Conferencia(format!("{nome}: gravei {esperado}, o mouse tem {lido}")))
            }
        };
        let chave = |d: &mut Device, k: Chave, v: u8, nome: &str| -> Res<()> {
            d.gravar_chave(perfil, k, v)?;
            conf(nome, v.to_string(), d.ler_chave(perfil, k)?.to_string())
        };
        match self {
            Edicao::Polling { valor } => {
                let c = polling_cod(*valor).ok_or(Erro::Conferencia("polling inválido".into()))?;
                d.gravar_chave(perfil, Chave::Polling, c)?;
                conf("polling", valor.to_string(), polling_hz(d.ler_chave(perfil, Chave::Polling)?).to_string())?;
                p.polling = *valor;
            }
            Edicao::Lod { valor } => {
                let dec = (*valor * 10.0).round() as u8;
                d.gravar_lod(perfil, dec)?;
                conf("LOD", dec.to_string(), d.ler_lod(perfil)?.to_string())?;
                p.lod = *valor;
            }
            Edicao::Sono { valor } => {
                d.gravar_sono(perfil, *valor)?;
                conf("sono", valor.to_string(), d.ler_sono(perfil)?.to_string())?;
                p.sono = *valor;
            }
            Edicao::Debounce { valor } => {
                chave(d, Chave::Debounce, *valor, "debounce")?;
                p.debounce = *valor;
            }
            Edicao::Angulo { valor } => {
                chave(d, Chave::Angulo, *valor as u8, "ângulo")?;
                p.angulo = *valor;
            }
            Edicao::MotionSync { valor } => {
                chave(d, Chave::MotionSync, *valor as u8, "motion sync")?;
                p.motion_sync = *valor;
            }
            Edicao::Ripple { valor } => {
                chave(d, Chave::Ripple, *valor as u8, "ripple")?;
                p.ripple = *valor;
            }
            Edicao::Snap { valor } => {
                chave(d, Chave::Snap, *valor as u8, "angle snap")?;
                p.snap = *valor;
            }
            Edicao::AltaVelocidade { valor } => {
                // como o site oficial: desligar a alta velocidade desliga o turbo
                if !*valor && p.turbo {
                    chave(d, Chave::Turbo, 0, "turbo")?;
                    p.turbo = false;
                }
                chave(d, Chave::AltaVelocidade, *valor as u8, "alta velocidade")?;
                p.alta_velocidade = *valor;
            }
            Edicao::Turbo { valor } => {
                chave(d, Chave::Turbo, *valor as u8, "turbo")?;
                p.turbo = *valor;
            }
            Edicao::Combinacao { valor } => {
                chave(d, Chave::Combinacao, *valor as u8, "combinação")?;
                p.combinacao = *valor;
            }
            Edicao::DpiXy { valor } => {
                chave(d, Chave::DpiXy, *valor as u8, "DPI X/Y")?;
                p.dpi_xy = *valor;
                if !*valor && p.estagios.iter().any(|e| e.x != e.y) {
                    let mut est = p.estagios.clone();
                    for e in est.iter_mut() {
                        e.y = e.x;
                    }
                    gravar_estagios(d, perfil, p, &est)?;
                }
            }
            Edicao::DpiAtivo { valor } => {
                chave(d, Chave::DpiAtivo, *valor as u8 + 1, "estágio de DPI")?;
                p.dpi_ativo = *valor;
            }
            Edicao::Estagios { valor } => gravar_estagios(d, perfil, p, valor)?,
            Edicao::Botao { botao, valor } => {
                d.gravar_botao(perfil, *botao, valor)?;
                let lido = d.ler_botao(perfil, *botao)?;
                conf("botão", format!("{:?}", valor.codificar()), format!("{:?}", lido.codificar()))?;
                p.botoes[*botao] = lido;
            }
        }
        Ok(())
    }
}

fn gravar_estagios(d: &mut Device, perfil: usize, p: &mut Perfil, est: &[Estagio]) -> Res<()> {
    let n = est.len();
    if p.dpi_ativo >= n {
        d.gravar_chave(perfil, Chave::DpiAtivo, n as u8)?;
        p.dpi_ativo = n - 1;
    }
    let xy: Vec<(u16, u16)> = est.iter().map(|e| (e.x, e.y)).collect();
    d.gravar_dpi(perfil, &xy)?;
    // as cores vão sempre em 6; os estágios que não existem mantêm a cor atual
    let atuais = d.ler_cores(perfil)?;
    let mut cores = atuais.clone();
    for (i, e) in est.iter().enumerate() {
        cores[i] = cor_rgb(&e.cor).map_err(Erro::Conferencia)?;
    }
    if cores != atuais {
        d.gravar_cores(perfil, &cores)?;
    }
    let (lidos, ativo) = d.ler_dpi(perfil)?;
    if lidos != xy {
        return Err(Erro::Conferencia(format!("DPI: gravei {xy:?}, o mouse tem {lidos:?}")));
    }
    let cl = d.ler_cores(perfil)?;
    if cl[..n] != cores[..n] {
        return Err(Erro::Conferencia("as cores dos estágios não conferem".into()));
    }
    p.estagios = est.to_vec();
    p.dpi_ativo = ativo;
    Ok(())
}

/// Grava um perfil inteiro (restaurar backup, copiar perfil). Confere no fim.
pub fn gravar_perfil(d: &mut Device, perfil: usize, alvo: &Perfil, atual: &mut Perfil) -> Res<()> {
    let mut ed = vec![
        Edicao::Polling { valor: alvo.polling },
        Edicao::Lod { valor: alvo.lod },
        Edicao::Sono { valor: alvo.sono },
        Edicao::Debounce { valor: alvo.debounce },
        Edicao::Angulo { valor: alvo.angulo },
        Edicao::MotionSync { valor: alvo.motion_sync },
        Edicao::Ripple { valor: alvo.ripple },
        Edicao::Snap { valor: alvo.snap },
        Edicao::AltaVelocidade { valor: alvo.alta_velocidade },
        Edicao::Turbo { valor: alvo.turbo },
        Edicao::Combinacao { valor: alvo.combinacao },
        Edicao::DpiXy { valor: alvo.dpi_xy },
        Edicao::Estagios { valor: alvo.estagios.clone() },
        Edicao::DpiAtivo { valor: alvo.dpi_ativo.min(alvo.estagios.len().saturating_sub(1)) },
    ];
    for (b, f) in alvo.botoes.iter().enumerate() {
        ed.push(Edicao::Botao { botao: b, valor: f.clone() });
    }
    for e in ed {
        // só grava o que mudou (mais rápido e não mexe à toa na memória do mouse)
        let igual = match &e {
            Edicao::Botao { botao, valor } => atual.botoes[*botao].codificar() == valor.codificar(),
            Edicao::Estagios { valor } => &atual.estagios == valor,
            _ => e.inversas(atual).first() == Some(&e),
        };
        if !igual {
            e.aplicar(d, perfil, atual)?;
        }
    }
    Ok(())
}
