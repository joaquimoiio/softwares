//! Configurações do mouse em unidades humanas e a codificação de cada uma.

use serde::{Deserialize, Serialize};

pub const PERFIS: usize = 3;
pub const BOTOES: usize = 5;
pub const ESTAGIOS_MAX: usize = 6;
pub const DPI_MIN: u16 = 50;
pub const DPI_MAX: u16 = 30000;
pub const DPI_PASSO: u16 = 50;
pub const MACROS: usize = 4;

/// Ordem dos botões no app (e na foto): esquerdo, direito, roda, avançar, voltar.
/// Código de cada um no protocolo.
pub const CODIGO_BOTAO: [u8; BOTOES] = [1, 2, 3, 5, 4];
pub const NOME_BOTAO: [&str; BOTOES] = ["Botão esquerdo", "Botão direito", "Clique da roda", "Lateral da frente", "Lateral de trás"];

// ------------------------------------------------------------------ polling
pub const POLLING: [(u16, u8); 7] = [(125, 0x08), (250, 0x04), (500, 0x02), (1000, 0x01), (2000, 0x20), (4000, 0x40), (8000, 0x80)];

pub fn polling_cod(hz: u16) -> Option<u8> {
    POLLING.iter().find(|(h, _)| *h == hz).map(|(_, c)| *c)
}

pub fn polling_hz(cod: u8) -> u16 {
    let cod = if cod == 0x10 { 0x01 } else { cod };
    POLLING.iter().find(|(_, c)| *c == cod).map(|(h, _)| *h).unwrap_or(1000)
}

// ------------------------------------------------------------------ LOD (em décimos de mm)
pub const LOD_OPCOES: [u8; 3] = [7, 10, 20];

pub fn lod_cod(decimos: u8) -> u8 {
    match decimos {
        d if d < 10 => 0x80 | d,
        10 => 0x01,
        20 => 0x02,
        d => ((d / 10) << 4) | (d % 10),
    }
}

pub fn lod_decimos(c: u8) -> u8 {
    if c >= 0x80 {
        c - 0x80
    } else if c == 1 || c == 2 {
        c * 10
    } else {
        (c >> 4) * 10 + (c & 15)
    }
}

// ------------------------------------------------------------------ cores
pub fn cor_hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

pub fn cor_rgb(s: &str) -> Result<[u8; 3], String> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return Err(format!("cor inválida: {s}"));
    }
    let v = u32::from_str_radix(h, 16).map_err(|_| format!("cor inválida: {s}"))?;
    Ok([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

pub const CORES_PADRAO: [&str; ESTAGIOS_MAX] = ["#ff0000", "#0000ff", "#00ff00", "#ff00ff", "#ffff00", "#ffffff"];
pub const DPI_PADRAO: [u16; ESTAGIOS_MAX] = [400, 800, 1600, 3200, 6400, 30000];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Estagio {
    pub x: u16,
    pub y: u16,
    pub cor: String,
}

pub fn dpi_valido(v: u16) -> u16 {
    let v = v.clamp(DPI_MIN, DPI_MAX);
    v / DPI_PASSO * DPI_PASSO
}

// ------------------------------------------------------------------ funções dos botões

/// Tipos do protocolo (byte 9 de SetButton).
pub mod tipo {
    pub const DESLIGADO: u8 = 0;
    pub const BOTAO: u8 = 1;
    pub const CLIQUE_X: u8 = 2;
    pub const TECLA: u8 = 4;
    pub const CONSUMO: u8 = 5;
    pub const DPI: u8 = 7;
    pub const PERFIL: u8 = 8;
    pub const POLLING: u8 = 13;
    pub const LOD: u8 = 14;
    pub const MACRO_VEZES: u8 = 0x10;
    pub const MACRO_SEGURAR: u8 = 0x11;
    pub const MACRO_ALTERNAR: u8 = 0x12;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoFuncao {
    Mouse,
    Rolagem,
    Dpi,
    Tecla,
    Midia,
    Macro,
    Desligado,
    Outro,
}

/// O que um botão faz. `valor` depende do tipo:
/// mouse = código do botão (1 esq, 2 dir, 3 meio, 4 voltar, 5 avançar);
/// rolagem = 0x10 cima / 0x11 baixo; dpi = 1 (+), 2 (−), 6 (ciclo), 5 (trava em `dpi`);
/// tecla = uso HID (com `mods`); midia = uso da página Consumer; macro = id (1..4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Funcao {
    pub tipo: TipoFuncao,
    #[serde(default)]
    pub valor: u16,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub mods: u8,
    /// macro: 0x10 N vezes, 0x11 enquanto segurar, 0x12 até apertar de novo
    #[serde(default, skip_serializing_if = "is_zero")]
    pub modo: u8,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub vezes: u8,
    #[serde(default, skip_serializing_if = "is_zero16")]
    pub dpi: u16,
    /// tipo e dados crus de funções que o app não conhece (preservados ao regravar)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bruto: Vec<u8>,
    #[serde(default)]
    pub nome: String,
}

fn is_zero(v: &u8) -> bool {
    *v == 0
}
fn is_zero16(v: &u16) -> bool {
    *v == 0
}

impl Funcao {
    fn base(tipo: TipoFuncao, valor: u16) -> Self {
        let mut f = Self { tipo, valor, mods: 0, modo: 0, vezes: 0, dpi: 0, bruto: vec![], nome: String::new() };
        f.nome = f.descrever();
        f
    }

    pub fn mouse(cod: u8) -> Self {
        Self::base(TipoFuncao::Mouse, cod as u16)
    }

    /// Função de fábrica de cada botão (na ordem do app).
    pub fn padrao(botao: usize) -> Self {
        Self::mouse(CODIGO_BOTAO[botao])
    }

    /// Bytes de SetButton: (tipo, dados).
    pub fn codificar(&self) -> Result<(u8, Vec<u8>), String> {
        Ok(match self.tipo {
            TipoFuncao::Desligado => (tipo::DESLIGADO, vec![]),
            TipoFuncao::Mouse => {
                if !(1..=5).contains(&self.valor) {
                    return Err("botão do mouse inválido".into());
                }
                (tipo::BOTAO, vec![self.valor as u8])
            }
            TipoFuncao::Rolagem => {
                if self.valor != 0x10 && self.valor != 0x11 {
                    return Err("rolagem inválida".into());
                }
                (tipo::BOTAO, vec![self.valor as u8])
            }
            TipoFuncao::Dpi => match self.valor {
                1 | 2 | 6 => (tipo::DPI, vec![self.valor as u8]),
                5 => {
                    let d = dpi_valido(self.dpi);
                    (tipo::DPI, vec![5, (d >> 8) as u8, d as u8, (d >> 8) as u8, d as u8])
                }
                _ => return Err("função de DPI inválida".into()),
            },
            TipoFuncao::Tecla => {
                if self.valor == 0 && self.mods == 0 {
                    return Err("escolha uma tecla".into());
                }
                (tipo::TECLA, vec![self.mods, self.valor as u8])
            }
            TipoFuncao::Midia => (tipo::CONSUMO, vec![(self.valor >> 8) as u8, self.valor as u8]),
            TipoFuncao::Macro => {
                if !(1..=MACROS as u16).contains(&self.valor) {
                    return Err("macro inválida".into());
                }
                match self.modo {
                    tipo::MACRO_SEGURAR | tipo::MACRO_ALTERNAR => (self.modo, vec![0, self.valor as u8]),
                    _ => (tipo::MACRO_VEZES, vec![0, self.valor as u8, self.vezes.max(1)]),
                }
            }
            TipoFuncao::Outro => {
                let (t, d) = self.bruto.split_first().ok_or("função desconhecida sem dados")?;
                (*t, d.to_vec())
            }
        })
    }

    /// Interpreta a resposta de GetButton (tipo, n, dados).
    pub fn decodificar(t: u8, d: &[u8]) -> Self {
        let b = |i: usize| d.get(i).copied().unwrap_or(0);
        let outro = || {
            let mut f = Self::base(TipoFuncao::Outro, t as u16);
            f.bruto = std::iter::once(t).chain(d.iter().copied()).collect();
            f.nome = f.descrever();
            f
        };
        let mut f = match t {
            tipo::DESLIGADO => Self::base(TipoFuncao::Desligado, 0),
            tipo::BOTAO => match b(0) {
                1..=5 => Self::base(TipoFuncao::Mouse, b(0) as u16),
                0x10 | 0x11 => Self::base(TipoFuncao::Rolagem, b(0) as u16),
                _ => outro(),
            },
            tipo::DPI => match b(0) {
                1 | 2 | 6 => Self::base(TipoFuncao::Dpi, b(0) as u16),
                5 => {
                    let mut f = Self::base(TipoFuncao::Dpi, 5);
                    f.dpi = (b(1) as u16) << 8 | b(2) as u16;
                    f
                }
                _ => outro(),
            },
            tipo::TECLA => {
                let mut f = Self::base(TipoFuncao::Tecla, b(1) as u16);
                f.mods = b(0);
                f
            }
            tipo::CONSUMO => Self::base(TipoFuncao::Midia, (b(0) as u16) << 8 | b(1) as u16),
            tipo::MACRO_VEZES | tipo::MACRO_SEGURAR | tipo::MACRO_ALTERNAR => {
                let mut f = Self::base(TipoFuncao::Macro, b(1) as u16);
                f.modo = t;
                f.vezes = if t == tipo::MACRO_VEZES { b(2).max(1) } else { 0 };
                f
            }
            _ => outro(),
        };
        f.nome = f.descrever();
        f
    }

    pub fn descrever(&self) -> String {
        match self.tipo {
            TipoFuncao::Desligado => "Desativado".into(),
            TipoFuncao::Mouse => match self.valor {
                1 => "Clique esquerdo",
                2 => "Clique direito",
                3 => "Clique do meio",
                4 => "Voltar",
                5 => "Avançar",
                _ => "Botão",
            }
            .into(),
            TipoFuncao::Rolagem => if self.valor == 0x10 { "Rolar para cima" } else { "Rolar para baixo" }.into(),
            TipoFuncao::Dpi => match self.valor {
                1 => "DPI +".into(),
                2 => "DPI −".into(),
                6 => "Trocar estágio de DPI".into(),
                5 => format!("Travar DPI em {}", self.dpi),
                _ => "DPI".into(),
            },
            TipoFuncao::Tecla => {
                let mut s = String::new();
                for (bit, n) in [(1u8, "Ctrl"), (2, "Shift"), (4, "Alt"), (8, "Win"), (16, "Ctrl dir."), (32, "Shift dir."), (64, "AltGr"), (128, "Win dir.")] {
                    if self.mods & bit != 0 {
                        s.push_str(n);
                        s.push('+');
                    }
                }
                if self.valor != 0 {
                    s.push_str(&crate::teclas::nome(self.valor as u8));
                } else {
                    s.pop();
                }
                s
            }
            TipoFuncao::Midia => MIDIA.iter().find(|(c, _)| *c == self.valor).map(|(_, n)| n.to_string()).unwrap_or_else(|| format!("Mídia {:#06x}", self.valor)),
            TipoFuncao::Macro => {
                let modo = match self.modo {
                    tipo::MACRO_SEGURAR => " (enquanto segurar)".to_string(),
                    tipo::MACRO_ALTERNAR => " (liga/desliga)".to_string(),
                    _ if self.vezes > 1 => format!(" ({}×)", self.vezes),
                    _ => String::new(),
                };
                format!("Macro {}{}", self.valor, modo)
            }
            TipoFuncao::Outro => format!("Função de fábrica ({})", crate::protocol::hex(&self.bruto)),
        }
    }
}

/// Usos da página Consumer oferecidos pelo site oficial.
pub const MIDIA: [(u16, &str); 14] = [
    (0x00CD, "Tocar / pausar"),
    (0x00B5, "Próxima faixa"),
    (0x00B6, "Faixa anterior"),
    (0x00B7, "Parar"),
    (0x00E9, "Volume +"),
    (0x00EA, "Volume −"),
    (0x00E2, "Mudo"),
    (0x0183, "Abrir player de mídia"),
    (0x0192, "Calculadora"),
    (0x0194, "Explorador de arquivos"),
    (0x0223, "Navegador (página inicial)"),
    (0x018A, "E-mail"),
    (0x006F, "Brilho da tela +"),
    (0x0070, "Brilho da tela −"),
];

/// Itens prontos do seletor de função (grupo, função).
pub fn catalogo() -> Vec<(&'static str, Funcao)> {
    let mut v = vec![];
    for c in [1u8, 2, 3, 5, 4] {
        v.push(("Mouse", Funcao::mouse(c)));
    }
    v.push(("Rolagem", Funcao::base(TipoFuncao::Rolagem, 0x10)));
    v.push(("Rolagem", Funcao::base(TipoFuncao::Rolagem, 0x11)));
    for d in [6u16, 1, 2] {
        v.push(("DPI", Funcao::base(TipoFuncao::Dpi, d)));
    }
    for (c, _) in MIDIA {
        v.push(("Mídia e atalhos", Funcao::base(TipoFuncao::Midia, c)));
    }
    v.push(("Outros", Funcao::base(TipoFuncao::Desligado, 0)));
    v
}

// ------------------------------------------------------------------ perfil

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Perfil {
    pub polling: u16,
    /// mm (0.7, 1, 2)
    pub lod: f32,
    /// minutos até dormir; 0 = nunca
    pub sono: u16,
    pub debounce: u8,
    pub angulo: i8,
    pub motion_sync: bool,
    pub ripple: bool,
    pub snap: bool,
    pub alta_velocidade: bool,
    pub turbo: bool,
    pub combinacao: bool,
    pub dpi_xy: bool,
    pub dpi_ativo: usize,
    pub estagios: Vec<Estagio>,
    pub botoes: Vec<Funcao>,
}

impl Perfil {
    pub fn lod_decimos(&self) -> u8 {
        (self.lod * 10.0).round() as u8
    }
}

impl Default for Perfil {
    fn default() -> Self {
        Self {
            polling: 1000,
            lod: 1.0,
            sono: 1,
            debounce: 0,
            angulo: 0,
            motion_sync: false,
            ripple: false,
            snap: false,
            alta_velocidade: false,
            turbo: false,
            combinacao: true,
            dpi_xy: false,
            dpi_ativo: 2,
            estagios: (0..5).map(|i| Estagio { x: DPI_PADRAO[i], y: DPI_PADRAO[i], cor: CORES_PADRAO[i].into() }).collect(),
            botoes: (0..BOTOES).map(Funcao::padrao).collect(),
        }
    }
}

/// LED do receptor 8K (global).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receptor {
    /// 0 apagado, 4 cor fixa, 5 respiração
    pub efeito: u8,
    /// 0..100 %
    pub brilho: u8,
    /// 1..6
    pub velocidade: u8,
    pub cor: String,
}

pub fn brilho_pct(v: u8) -> u8 {
    ((v as u32 * 100 + 254) / 255) as u8
}
pub fn brilho_byte(pct: u8) -> u8 {
    (pct.min(100) as u32 * 255 / 100) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polling_e_lod() {
        for (hz, c) in POLLING {
            assert_eq!(polling_cod(hz), Some(c));
            assert_eq!(polling_hz(c), hz);
        }
        assert_eq!(polling_hz(0x10), 1000);
        for d in LOD_OPCOES {
            assert_eq!(lod_decimos(lod_cod(d)), d);
        }
        assert_eq!(lod_cod(7), 0x87);
        assert_eq!(lod_decimos(0x15), 15);
    }

    #[test]
    fn funcoes_ida_e_volta() {
        let casos = [
            (Funcao::mouse(1), (1u8, vec![1u8])),
            (Funcao { tipo: TipoFuncao::Tecla, valor: 0x06, mods: 1, ..Funcao::mouse(1) }, (4, vec![1, 6])),
            (Funcao { tipo: TipoFuncao::Midia, valor: 0xE9, ..Funcao::mouse(1) }, (5, vec![0, 0xE9])),
            (Funcao { tipo: TipoFuncao::Dpi, valor: 5, dpi: 800, ..Funcao::mouse(1) }, (7, vec![5, 3, 0x20, 3, 0x20])),
            (Funcao { tipo: TipoFuncao::Macro, valor: 1, modo: 0x10, vezes: 3, ..Funcao::mouse(1) }, (0x10, vec![0, 1, 3])),
            (Funcao { tipo: TipoFuncao::Desligado, valor: 0, ..Funcao::mouse(1) }, (0, vec![])),
        ];
        for (f, esperado) in casos {
            let cod = f.codificar().unwrap();
            assert_eq!(cod, esperado, "{f:?}");
            let volta = Funcao::decodificar(cod.0, &cod.1);
            assert_eq!(volta.codificar().unwrap(), cod);
        }
        assert_eq!(Funcao::decodificar(4, &[1, 6]).nome, "Ctrl+C");
        // função desconhecida é preservada
        let x = Funcao::decodificar(2, &[1, 1, 2, 0, 0x64]);
        assert_eq!(x.tipo, TipoFuncao::Outro);
        assert_eq!(x.codificar().unwrap(), (2, vec![1, 1, 2, 0, 0x64]));
    }
}
