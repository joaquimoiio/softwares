//! Leitura das outras interfaces do receptor/mouse:
//! - a interface de mouse comum (movimento e botões), para o teste de cliques e o
//!   medidor de polling — ler o hidraw não tira os eventos do sistema;
//! - a interface de eventos do fabricante (report ID 4), que avisa quando o mouse
//!   muda algo sozinho (botão de DPI, perfil, bateria).

use std::fs::File;
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Default, Clone)]
pub struct Interfaces {
    pub mouse: Option<PathBuf>,
    pub eventos: Option<PathBuf>,
}

fn phys(dev: &Path) -> Option<String> {
    let name = dev.file_name()?;
    let ue = std::fs::read_to_string(Path::new("/sys/class/hidraw").join(name).join("device/uevent")).ok()?;
    let p = ue.lines().find_map(|l| l.strip_prefix("HID_PHYS="))?;
    Some(p.split("/input").next().unwrap_or(p).to_string())
}

/// Itens de um descritor: (tag com tipo, valor)
fn itens(desc: &[u8]) -> Vec<(u8, u32)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < desc.len() {
        let b = desc[i];
        if b == 0xFE {
            i += 3 + desc.get(i + 1).copied().unwrap_or(0) as usize;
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
        out.push((b & 0xFC, v));
        i += 1 + size;
    }
    out
}

/// É a interface de mouse comum (página 1, uso 2) sem report IDs?
pub fn eh_mouse(desc: &[u8]) -> bool {
    let it = itens(desc);
    let mouse = it.windows(2).any(|w| w[0] == (0x04, 1) && w[1] == (0x08, 2));
    let com_id = it.iter().any(|&(t, _)| t == 0x84);
    mouse && !com_id
}

/// Tem o report ID 4 em página de fabricante (eventos)?
pub fn eh_eventos(desc: &[u8]) -> bool {
    let it = itens(desc);
    let mut vendor = false;
    for &(t, v) in &it {
        match t {
            0x04 => vendor = v >= 0xFF00,
            0x84 if v == 4 && vendor => return true,
            _ => {}
        }
    }
    false
}

/// Acha as outras interfaces do mesmo aparelho que `cmd` (o canal de comando).
pub fn procurar(cmd: &Path) -> Interfaces {
    let mut r = Interfaces::default();
    let Some(base) = phys(cmd) else { return r };
    let Ok(rd) = std::fs::read_dir("/sys/class/hidraw") else { return r };
    for e in rd.flatten() {
        let dev = Path::new("/dev").join(e.file_name());
        if dev == cmd || phys(&dev).as_deref() != Some(base.as_str()) {
            continue;
        }
        let desc = std::fs::read(e.path().join("device/report_descriptor")).unwrap_or_default();
        if eh_mouse(&desc) && r.mouse.is_none() {
            r.mouse = Some(dev);
        } else if eh_eventos(&desc) && r.eventos.is_none() {
            r.eventos = Some(dev);
        }
    }
    r
}

/// Um relatório da interface de mouse: botões, X, Y, roda.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Movimento {
    pub botoes: u8,
    pub dx: i16,
    pub dy: i16,
    pub roda: i8,
}

impl Movimento {
    /// Layout do Beast Max: botões(1) roda(1) X(2) Y(2) pan(1) …
    pub fn parse(b: &[u8]) -> Option<Self> {
        if b.len() < 6 {
            return None;
        }
        Some(Self {
            botoes: b[0] & 0x1F,
            roda: b[1] as i8,
            dx: i16::from_le_bytes([b[2], b[3]]),
            dy: i16::from_le_bytes([b[4], b[5]]),
        })
    }
}

/// Leitor de um hidraw de entrada com tempo-limite.
pub struct Leitor {
    file: File,
}

impl Leitor {
    pub fn open(p: &Path) -> io::Result<Self> {
        Ok(Self { file: File::open(p)? })
    }

    /// Lê um relatório; `Ok(None)` se nada chegou no tempo.
    pub fn ler(&mut self, timeout: Duration, buf: &mut [u8]) -> io::Result<Option<usize>> {
        let mut pfd = libc::pollfd { fd: self.file.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        let r = unsafe { libc::poll(&mut pfd, 1, timeout.as_millis().min(i32::MAX as u128) as i32) };
        if r < 0 {
            let e = io::Error::last_os_error();
            return if e.kind() == io::ErrorKind::Interrupted { Ok(None) } else { Err(e) };
        }
        if r == 0 {
            return Ok(None);
        }
        if pfd.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
            return Err(io::Error::new(io::ErrorKind::BrokenPipe, "desconectado"));
        }
        let n = self.file.read(buf)?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::BrokenPipe, "desconectado"));
        }
        Ok(Some(n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hexb(s: &str) -> Vec<u8> {
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }

    #[test]
    fn descritores_do_receptor() {
        // input0 e input1 do receptor 8K
        let mouse = hexb("05010902a1010901a10005091901290515002501950575018102950175038101050109381581257f75089501810605010930093116018026ff7f751095028106050c0a38021581257f750895018106050c090915002501750895018106c0c0");
        let ev = hexb("050c0901a101850119002a3c021500263c02751095018100c005010980a1018502198129831500250195037501810295058101c005010906a1018503050719e029e71500250175019508810295017508810195057501050819012905910295017503910195067508150026ff000507190029df8100c006a0ff0901a10185040902150026ff00950875088102c006ffff0901a10185050901150026ff00950875088102c0");
        assert!(eh_mouse(&mouse));
        assert!(!eh_eventos(&mouse));
        assert!(eh_eventos(&ev));
        assert!(!eh_mouse(&ev));
    }

    #[test]
    fn movimento() {
        let m = Movimento::parse(&[0x01, 0xff, 0x05, 0x00, 0xfe, 0xff, 0, 0]).unwrap();
        assert_eq!(m, Movimento { botoes: 1, roda: -1, dx: 5, dy: -2 });
    }
}
