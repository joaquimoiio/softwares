//! Quadro de comando do WLMOUSE (feature report de 64 B, sem report ID).
//!
//! Pedido:   `00 00 alvo len grupo cmd dados…`
//! Resposta: `st 00 alvo len grupo cmd dados…` (o mesmo layout; `st` = estado)
//!
//! `cmd` com o bit 7 ligado é leitura. O receptor responde `A0` enquanto espera o
//! mouse (sem fio); se o mouse estiver dormindo ou desligado, fica em `A0`.

pub const VID: u16 = 0x36A7;
pub const REPORT: usize = 64;
/// Offset dos dados no quadro (igual no pedido e na resposta).
pub const DATA: usize = 6;
pub const MAX_DATA: usize = REPORT - DATA;

/// Para quem vai o pedido.
pub mod alvo {
    /// chip USB do receptor
    pub const RECEPTOR: u8 = 0;
    /// chip de rádio do receptor (versão + PID; LED do receptor)
    pub const RADIO: u8 = 1;
    /// o mouse (pelo rádio ou pelo cabo)
    pub const MOUSE: u8 = 2;
}

pub mod estado {
    pub const OK: u8 = 0xA1;
    /// receptor ainda esperando o mouse responder
    pub const ESPERANDO: u8 = 0xA0;
    /// aceito pelo bootloader
    pub const OK_BL: u8 = 0x02;
}

/// Grupos de comando (byte 4).
pub mod grupo {
    pub const SISTEMA: u8 = 0;
    pub const SENSOR: u8 = 1;
    pub const LUZ: u8 = 2;
    pub const BOTOES: u8 = 3;
    pub const MACRO: u8 = 4;
}

pub type Frame = [u8; REPORT];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cmd {
    pub alvo: u8,
    pub grupo: u8,
    pub id: u8,
}

impl Cmd {
    pub const fn new(alvo: u8, grupo: u8, id: u8) -> Self {
        Self { alvo, grupo, id }
    }
    pub const fn mouse(grupo: u8, id: u8) -> Self {
        Self::new(alvo::MOUSE, grupo, id)
    }
    pub fn leitura(self) -> bool {
        self.id & 0x80 != 0
    }
}

/// Monta um pedido. `len` é o byte 3 (tamanho declarado); normalmente `dados.len()`,
/// mas nas leituras é o tamanho que se espera de volta.
pub fn pedido(cmd: Cmd, len: u8, dados: &[u8]) -> Frame {
    assert!(dados.len() <= MAX_DATA, "pacote grande demais");
    let mut f = [0u8; REPORT];
    f[2] = cmd.alvo;
    f[3] = len;
    f[4] = cmd.grupo;
    f[5] = cmd.id;
    f[DATA..DATA + dados.len()].copy_from_slice(dados);
    f
}

#[derive(Debug, Clone)]
pub struct Resposta {
    pub estado: u8,
    pub alvo: u8,
    pub len: u8,
    pub grupo: u8,
    pub cmd: u8,
    pub dados: Vec<u8>,
}

impl Resposta {
    /// Interpreta o buffer devolvido pelo kernel. Alguns sistemas devolvem o report ID
    /// (0) antes dos dados, outros não: o estado (`A0..A3` ou `02`) diz onde começa.
    pub fn parse(raw: &[u8]) -> Option<Self> {
        let off = if raw.len() > REPORT && is_status(raw[1]) && raw[0] == 0 {
            1
        } else if is_status(raw[0]) {
            0
        } else if raw.len() > REPORT {
            1
        } else {
            0
        };
        let f = raw.get(off..off + REPORT)?;
        Some(Self { estado: f[0], alvo: f[2], len: f[3], grupo: f[4], cmd: f[5], dados: f[DATA..].to_vec() })
    }

    pub fn ok(&self) -> bool {
        self.estado == estado::OK
    }

    /// A resposta é para este pedido? (o canal não tem número de sequência)
    pub fn casa(&self, p: &Frame) -> bool {
        let eco = self.alvo == p[2] && self.grupo == p[4] && self.cmd == p[5];
        // o receptor responde algumas gravações (ex.: efeito da luz) com A1 e o cabeçalho
        // zerado; o site oficial só olha o estado. Vale só para gravação (leitura traz dados).
        let zerado = self.alvo == 0 && self.len == 0 && self.grupo == 0 && self.cmd == 0;
        let gravacao = p[5] & 0x80 == 0 && (p[4], p[5]) != (0, 0);
        eco || (zerado && gravacao && self.estado == estado::OK)
    }

    pub fn u8(&self, i: usize) -> u8 {
        self.dados.get(i).copied().unwrap_or(0)
    }

    pub fn be16(&self, i: usize) -> u16 {
        (self.u8(i) as u16) << 8 | self.u8(i + 1) as u16
    }
}

fn is_status(b: u8) -> bool {
    (0xA0..=0xA3).contains(&b) || b == estado::OK_BL
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monta_e_le() {
        let p = pedido(Cmd::mouse(grupo::SENSOR, 0x80), 2, &[0]);
        assert_eq!(&p[..8], &[0, 0, 2, 2, 1, 0x80, 0, 0]);
        // resposta real do receptor, com report ID na frente (65 B)
        let mut raw = [0u8; 65];
        raw[..12].copy_from_slice(&[0x00, 0xa1, 0x00, 0x01, 0x06, 0x00, 0x81, 0x01, 0x00, 0x02, 0x07, 0xa8]);
        let r = Resposta::parse(&raw).unwrap();
        assert!(r.ok());
        assert_eq!((r.alvo, r.len, r.cmd), (1, 6, 0x81));
        assert_eq!(&r.dados[..5], &[1, 0, 2, 7, 0xa8]);
        // e sem o report ID
        let r2 = Resposta::parse(&raw[1..]).unwrap();
        assert_eq!(r2.dados[..5], r.dados[..5]);
    }
}
