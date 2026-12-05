//! Transporte: feature reports em `/dev/hidrawN` (ioctl HIDIOCSFEATURE/HIDIOCGFEATURE).

use crate::protocol::{Frame, REPORT, VID};
use serde::Serialize;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

pub trait Transport: Send {
    fn set_feature(&mut self, f: &Frame) -> io::Result<()>;
    /// Lê o feature report atual (65 B: report ID + 64 de dados).
    fn get_feature(&mut self) -> io::Result<Vec<u8>>;
    fn describe(&self) -> String;
}

const fn ioc_rw(nr: u64, size: u64) -> u64 {
    // _IOC(_IOC_READ|_IOC_WRITE, 'H', nr, size)
    (3 << 30) | (size << 16) | ((b'H' as u64) << 8) | nr
}
const HIDIOCSFEATURE: u64 = ioc_rw(0x06, (REPORT + 1) as u64);
const HIDIOCGFEATURE: u64 = ioc_rw(0x07, (REPORT + 1) as u64);

pub struct Hidraw {
    file: File,
    path: PathBuf,
}

impl Hidraw {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open(path)?;
        Ok(Self { file, path: path.to_path_buf() })
    }
}

fn gone(e: io::Error) -> io::Error {
    // ENODEV/EPIPE/ENXIO: o receptor foi desconectado
    match e.raw_os_error() {
        Some(libc::ENODEV) | Some(libc::EPIPE) | Some(libc::ENXIO) | Some(libc::ESHUTDOWN) => {
            io::Error::new(io::ErrorKind::BrokenPipe, "receptor desconectado")
        }
        _ => e,
    }
}

impl Transport for Hidraw {
    fn set_feature(&mut self, f: &Frame) -> io::Result<()> {
        let mut buf = [0u8; REPORT + 1];
        buf[1..].copy_from_slice(f);
        let r = unsafe { libc::ioctl(self.file.as_raw_fd(), HIDIOCSFEATURE as _, buf.as_mut_ptr()) };
        if r < 0 {
            return Err(gone(io::Error::last_os_error()));
        }
        Ok(())
    }

    fn get_feature(&mut self) -> io::Result<Vec<u8>> {
        let mut buf = [0u8; REPORT + 1];
        let r = unsafe { libc::ioctl(self.file.as_raw_fd(), HIDIOCGFEATURE as _, buf.as_mut_ptr()) };
        if r < 0 {
            return Err(gone(io::Error::last_os_error()));
        }
        Ok(buf.to_vec())
    }

    fn describe(&self) -> String {
        self.path.display().to_string()
    }
}

/// Como o mouse está ligado ao computador.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ligacao {
    /// receptor de luz (36a7:a880), o mesmo código para 4K e 8K
    #[serde(rename = "receptor_8k")]
    Receptor8k,
    #[serde(rename = "receptor_1k")]
    Receptor1k,
    Cabo,
    Outro,
}

impl Ligacao {
    pub fn from_pid(pid: u16) -> Self {
        match pid {
            0xA880 => Ligacao::Receptor8k,
            0xA882 => Ligacao::Receptor1k,
            0xA881 => Ligacao::Cabo,
            _ => Ligacao::Outro,
        }
    }
    pub fn sem_fio(self) -> bool {
        matches!(self, Ligacao::Receptor8k | Ligacao::Receptor1k)
    }
    pub fn nome(self) -> &'static str {
        match self {
            Ligacao::Receptor8k => "receptor 4K/8K",
            Ligacao::Receptor1k => "receptor 1K",
            Ligacao::Cabo => "cabo USB",
            Ligacao::Outro => "USB",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Achado {
    pub caminho: PathBuf,
    pub pid: u16,
    pub nome: String,
    pub ligacao: Ligacao,
}

/// Procura a interface de comandos (página de uso 0xFFxx com feature report de 64 B).
pub fn procurar() -> Vec<Achado> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir("/sys/class/hidraw") else { return out };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let dev = e.path().join("device");
        let ue = std::fs::read_to_string(dev.join("uevent")).unwrap_or_default();
        let Some(id) = ue.lines().find_map(|l| l.strip_prefix("HID_ID=")) else { continue };
        // HID_ID=0003:000036A7:0000A880
        let parts: Vec<&str> = id.split(':').collect();
        if parts.len() != 3 {
            continue;
        }
        let vid = u32::from_str_radix(parts[1], 16).unwrap_or(0) as u16;
        let pid = u32::from_str_radix(parts[2], 16).unwrap_or(0) as u16;
        if vid != VID {
            continue;
        }
        let desc = std::fs::read(dev.join("report_descriptor")).unwrap_or_default();
        if !canal_de_comando(&desc) {
            continue;
        }
        let nome = ue.lines().find_map(|l| l.strip_prefix("HID_NAME=")).unwrap_or("WLMOUSE").trim().to_string();
        out.push(Achado { caminho: Path::new("/dev").join(e.file_name()), pid, nome, ligacao: Ligacao::from_pid(pid) });
    }
    // prefere o cabo (mais rápido e não depende do rádio)
    out.sort_by_key(|a| match a.ligacao {
        Ligacao::Cabo => 0,
        Ligacao::Receptor8k => 1,
        Ligacao::Receptor1k => 2,
        Ligacao::Outro => 3,
    });
    out
}

/// O descritor declara página de uso de fabricante e um feature report de 64 bytes?
pub fn canal_de_comando(desc: &[u8]) -> bool {
    let mut i = 0;
    let mut vendor = false;
    let mut count = 0u32;
    while i < desc.len() {
        let b = desc[i];
        if b == 0xFE {
            // item longo
            let n = desc.get(i + 1).copied().unwrap_or(0) as usize;
            i += 3 + n;
            continue;
        }
        let size = match b & 3 {
            3 => 4,
            s => s as usize,
        };
        let mut v = 0u32;
        for k in 0..size {
            v |= (desc.get(i + 1 + k).copied().unwrap_or(0) as u32) << (8 * k);
        }
        match b & 0xFC {
            0x04 => vendor = v >= 0xFF00,  // Usage Page
            0x94 => count = v,             // Report Count
            0xB0 if vendor && count == 64 => return true, // Feature
            _ => {}
        }
        i += 1 + size;
    }
    false
}

#[cfg(test)]
mod tests {
    #[test]
    fn nome_da_ligacao_para_a_interface() {
        // app/ui/src/lib/types.ts espera exatamente estes textos
        for (l, t) in [(Ligacao::Receptor8k, "receptor_8k"), (Ligacao::Receptor1k, "receptor_1k"), (Ligacao::Cabo, "cabo"), (Ligacao::Outro, "outro")] {
            assert_eq!(serde_json::to_value(l).unwrap(), t);
        }
    }

    use super::*;

    #[test]
    fn descritor_do_receptor() {
        // interface 2 do receptor 8K (36a7:a880)
        let d = [
            0x06, 0xff, 0xff, 0x09, 0x00, 0xa1, 0x01, 0x09, 0x00, 0x15, 0x00, 0x25, 0x01, 0x75, 0x08, 0x95, 0x40,
            0xb1, 0x02, 0xc0,
        ];
        assert!(canal_de_comando(&d));
        // interface de mouse comum: não
        let m = [0x05, 0x01, 0x09, 0x02, 0xa1, 0x01, 0x95, 0x05, 0x81, 0x02, 0xc0];
        assert!(!canal_de_comando(&m));
    }
}
