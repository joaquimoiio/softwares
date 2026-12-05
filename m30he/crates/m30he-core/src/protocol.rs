//! Formato dos pacotes e mapa de memória do M30 HE.
//!
//! Pedido (64 B, sem report ID): `55 sub 00 chk len lo hi 00 dados…`
//!  * leitura: `chk = len + lo + hi`, sem dados
//!  * escrita: `chk = soma(len, lo, hi, 0, dados…)`
//!
//! Resposta: `AA sub 00 chk len lo hi 00 dados…`. Comando desconhecido responde com
//! o texto `unknw` nos dados. Pacotes que começam com `A0`/`A1`/`A2` (ou `AA FA`) são
//! eventos espontâneos e nunca respostas.

pub const VID: u16 = 0x19F5;
pub const PID: u16 = 0xFB28;
pub const PACKET: usize = 64;
pub const CHUNK: usize = 56;
pub const NUM_PROFILES_MEM: usize = 4;

pub type Packet = [u8; PACKET];

pub mod sub {
    pub const INFO: u8 = 0x03;
    pub const BASE: u8 = 0x04;
    pub const FUNC_R: u8 = 0x05;
    pub const FUNC_W: u8 = 0x06;
    pub const DEFKEYS_R: u8 = 0x07;
    pub const KEYS_R: u8 = 0x08;
    pub const KEYS_W: u8 = 0x09;
    pub const COLORS_R: u8 = 0x0A;
    pub const COLORS_W: u8 = 0x0B;
    pub const MACRO_R: u8 = 0x0C;
    pub const MACRO_W: u8 = 0x0D;
    pub const PROFILE_SWITCH: u8 = 0x0E; // não suportado no firmware 1.10 ("unknw")
    pub const TRIGGER_R: u8 = 0xA0;
    pub const TRIGGER_W: u8 = 0xA1;
    pub const DKS_R: u8 = 0xA2;
    pub const DKS_W: u8 = 0xA3;
    pub const MT_R: u8 = 0xA4;
    pub const MT_W: u8 = 0xA5;
    pub const TGL_R: u8 = 0xA6;
    pub const TGL_W: u8 = 0xA7;
    pub const CALIB_START: u8 = 0xA8;
    pub const CALIB_END: u8 = 0xA9;
    pub const LIVE_LEDS: u8 = 0xDE;
    pub const FACTORY_RESET: u8 = 0xEE;
}

/// Eventos espontâneos (primeiro byte do relatório).
pub mod event {
    pub const KEY_TRAVEL: u8 = 0xA0;
    pub const PROFILE: u8 = 0xA1;
    pub const RESET: u8 = 0xA2;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Region {
    Func,
    Keys,
    DefaultKeys,
    Colors,
    Macros,
    Triggers,
    Dks,
    Mt,
    Tgl,
}

impl Region {
    pub const WRITABLE: [Region; 8] = [
        Region::Func,
        Region::Keys,
        Region::Colors,
        Region::Triggers,
        Region::Macros,
        Region::Dks,
        Region::Mt,
        Region::Tgl,
    ];
    pub const ALL: [Region; 9] = [
        Region::Func,
        Region::Keys,
        Region::Colors,
        Region::Macros,
        Region::Triggers,
        Region::Dks,
        Region::Mt,
        Region::Tgl,
        Region::DefaultKeys,
    ];

    /// Nome usado nos arquivos JSON (compatível com a versão Python).
    pub fn key(self) -> &'static str {
        match self {
            Region::Func => "func",
            Region::Keys => "keys",
            Region::DefaultKeys => "default_keys",
            Region::Colors => "colors",
            Region::Macros => "macros",
            Region::Triggers => "triggers",
            Region::Dks => "dks",
            Region::Mt => "mt",
            Region::Tgl => "tgl",
        }
    }

    pub fn from_key(k: &str) -> Option<Region> {
        Region::ALL.into_iter().find(|r| r.key() == k)
    }

    pub fn read_sub(self) -> u8 {
        match self {
            Region::Func => sub::FUNC_R,
            Region::Keys => sub::KEYS_R,
            Region::DefaultKeys => sub::DEFKEYS_R,
            Region::Colors => sub::COLORS_R,
            Region::Macros => sub::MACRO_R,
            Region::Triggers => sub::TRIGGER_R,
            Region::Dks => sub::DKS_R,
            Region::Mt => sub::MT_R,
            Region::Tgl => sub::TGL_R,
        }
    }

    pub fn write_sub(self) -> Option<u8> {
        match self {
            Region::Func => Some(sub::FUNC_W),
            Region::Keys => Some(sub::KEYS_W),
            Region::DefaultKeys => None,
            Region::Colors => Some(sub::COLORS_W),
            Region::Macros => Some(sub::MACRO_W),
            Region::Triggers => Some(sub::TRIGGER_W),
            Region::Dks => Some(sub::DKS_W),
            Region::Mt => Some(sub::MT_W),
            Region::Tgl => Some(sub::TGL_W),
        }
    }

    /// Bytes por perfil. O endereço de um perfil é `size * perfil`.
    pub fn size(self) -> usize {
        match self {
            Region::Func => 64,
            Region::Keys | Region::DefaultKeys | Region::Macros => 2048,
            Region::Colors => 512,
            Region::Triggers => 1024,
            Region::Dks => 768,
            Region::Mt => 256,
            Region::Tgl => 128,
        }
    }
}

fn header(sub: u8, len: usize, addr: u16) -> Packet {
    let mut p = [0u8; PACKET];
    p[0] = 0x55;
    p[1] = sub;
    p[4] = len as u8;
    p[5] = (addr & 0xFF) as u8;
    p[6] = (addr >> 8) as u8;
    p
}

pub fn build_read(sub: u8, len: usize, addr: u16) -> Packet {
    assert!(len <= CHUNK);
    let mut p = header(sub, len, addr);
    p[3] = (len as u32 + p[5] as u32 + p[6] as u32) as u8;
    p
}

pub fn build_write(sub: u8, addr: u16, data: &[u8]) -> Packet {
    assert!(data.len() <= CHUNK);
    let mut p = header(sub, data.len(), addr);
    p[8..8 + data.len()].copy_from_slice(data);
    let sum: u32 = p[4] as u32 + p[5] as u32 + p[6] as u32 + data.iter().map(|&b| b as u32).sum::<u32>();
    p[3] = sum as u8;
    p
}

/// Comando simples de 4 bytes, como `55 A8 00 00` (calibração).
pub fn build_simple(sub: u8) -> Packet {
    let mut p = [0u8; PACKET];
    p[0] = 0x55;
    p[1] = sub;
    p
}

pub fn is_response_to(p: &Packet, sub: u8, addr: u16) -> bool {
    p[0] == 0xAA && p[1] == sub && p[5] == (addr & 0xFF) as u8 && p[6] == (addr >> 8) as u8
}

pub fn is_unknown_cmd(p: &Packet) -> bool {
    &p[8..13] == b"unknw"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_matches_python_and_official() {
        // getInfo do site oficial: [0x55, 3, 0, 32, 32]
        let p = build_read(sub::INFO, 32, 0);
        assert_eq!(&p[..7], &[0x55, 3, 0, 32, 32, 0, 0]);
        // leitura do perfil 1 (endereço 64): chk = 56 + 64
        let p = build_read(sub::FUNC_R, 56, 64);
        assert_eq!(p[3], 120);
        // reset de fábrica: 55 EE 00 00 01 00 00 00 FF  (chk = 1 + 0xFF = 0x100 -> 0)
        let p = build_write(sub::FACTORY_RESET, 0, &[0xFF]);
        assert_eq!(&p[..9], &[0x55, 0xEE, 0, 0, 1, 0, 0, 0, 0xFF]);
    }
}
