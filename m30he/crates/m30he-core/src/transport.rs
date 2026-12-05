//! Transporte de pacotes: `/dev/hidrawN` real e um firmware simulado para testes.

use crate::protocol::{Packet, PACKET, PID, VID};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub trait Transport: Send {
    fn send(&mut self, pkt: &Packet) -> io::Result<()>;
    /// Espera até `timeout` por um relatório de entrada.
    fn recv(&mut self, timeout: Duration) -> io::Result<Option<Packet>>;
    fn describe(&self) -> String;
}

pub struct Hidraw {
    file: File,
    path: PathBuf,
}

impl Hidraw {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open(path)?;
        Ok(Self { file, path: path.to_path_buf() })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Transport for Hidraw {
    fn send(&mut self, pkt: &Packet) -> io::Result<()> {
        // sem report IDs: o primeiro byte é 0 e o kernel envia os 64 seguintes
        let mut buf = [0u8; PACKET + 1];
        buf[1..].copy_from_slice(pkt);
        self.file.write_all(&buf)
    }

    fn recv(&mut self, timeout: Duration) -> io::Result<Option<Packet>> {
        let mut pfd = libc::pollfd { fd: self.file.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        let ms = timeout.as_millis().min(i32::MAX as u128) as i32;
        let r = unsafe { libc::poll(&mut pfd, 1, ms) };
        if r < 0 {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::Interrupted {
                return Ok(None);
            }
            return Err(e);
        }
        if r == 0 {
            return Ok(None);
        }
        if pfd.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
            return Err(io::Error::new(io::ErrorKind::BrokenPipe, "teclado desconectado"));
        }
        let mut buf = [0u8; PACKET];
        let n = self.file.read(&mut buf)?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::BrokenPipe, "teclado desconectado"));
        }
        Ok(Some(buf))
    }

    fn describe(&self) -> String {
        self.path.display().to_string()
    }
}

/// Procura a interface de configuração (interface 1) do M30 HE em `/sys/class/hidraw`.
pub fn find_hidraw() -> Option<PathBuf> {
    let want = format!("{:08X}:{:08X}", VID, PID);
    let mut entries: Vec<_> = std::fs::read_dir("/sys/class/hidraw").ok()?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let ue = std::fs::read_to_string(e.path().join("device/uevent")).unwrap_or_default().to_uppercase();
        if ue.contains(&want) && ue.contains("/INPUT1") {
            return Some(Path::new("/dev").join(e.file_name()));
        }
    }
    None
}

// ---------------------------------------------------------------- firmware simulado
pub mod mock {
    use super::*;
    use crate::protocol::{is_unknown_cmd, sub, Region, CHUNK};
    use std::collections::{HashMap, VecDeque};
    use std::sync::{Arc, Mutex};

    /// Estado compartilhado do firmware simulado (o teste pode inspecionar/alterar).
    #[derive(Default)]
    pub struct MockState {
        pub mem: HashMap<u8, Vec<u8>>, // sub de leitura -> memória plana
        pub queue: VecDeque<Packet>,
        pub active_profile: u8,
        /// injeta um evento A1 depois de N pedidos
        pub inject_a1_after: Option<usize>,
        /// derruba (não responde) o pedido número N
        pub drop_request: Option<usize>,
        pub requests: usize,
        pub sent: Vec<Packet>,
        pub live_leds: Vec<u8>,
    }

    #[derive(Clone)]
    pub struct MockFirmware {
        pub state: Arc<Mutex<MockState>>,
    }

    impl MockFirmware {
        pub fn new() -> Self {
            let mut st = MockState::default();
            for r in Region::ALL {
                st.mem.insert(r.read_sub(), vec![0; r.size() * 4]);
            }
            st.live_leds = vec![0; 384];
            Self { state: Arc::new(Mutex::new(st)) }
        }

        /// Carrega a memória a partir de regiões cruas por perfil.
        pub fn load(&self, profiles: &[std::collections::BTreeMap<Region, Vec<u8>>]) {
            let mut st = self.state.lock().unwrap();
            for (p, regs) in profiles.iter().enumerate() {
                for (r, data) in regs {
                    let m = st.mem.get_mut(&r.read_sub()).unwrap();
                    let base = r.size() * p;
                    m[base..base + data.len()].copy_from_slice(data);
                }
            }
        }
    }

    impl Default for MockFirmware {
        fn default() -> Self {
            Self::new()
        }
    }

    fn write_to_read(s: u8) -> Option<u8> {
        Region::WRITABLE.into_iter().find(|r| r.write_sub() == Some(s)).map(|r| r.read_sub())
    }

    impl Transport for MockFirmware {
        fn send(&mut self, p: &Packet) -> io::Result<()> {
            let mut st = self.state.lock().unwrap();
            st.sent.push(*p);
            st.requests += 1;
            let n = st.requests;
            if st.drop_request == Some(n) {
                return Ok(());
            }
            if p[0] != 0x55 {
                return Ok(());
            }
            let (s, len, addr) = (p[1], p[4] as usize, p[5] as usize | (p[6] as usize) << 8);
            let mut r = [0u8; PACKET];
            r[0] = 0xAA;
            r[1..8].copy_from_slice(&p[1..8]);
            match s {
                sub::INFO => {
                    r[4] = 22;
                    r[8] = 0x10;
                    r[9] = 0x01;
                    r[10..30].copy_from_slice(b"Oct 25 2025,14:15:09");
                }
                sub::BASE => {
                    r[8] = st.active_profile;
                    r[9] = 4;
                }
                sub::LIVE_LEDS => {
                    let d = st.live_leds[addr..addr + len].to_vec();
                    r[8..8 + len].copy_from_slice(&d);
                }
                sub::CALIB_START | sub::CALIB_END | sub::FACTORY_RESET => {}
                _ if st.mem.contains_key(&s) => {
                    let m = &st.mem[&s];
                    let total = m.len();
                    for i in 0..len.min(CHUNK) {
                        r[8 + i] = m[(addr + i) % total];
                    }
                }
                _ => match write_to_read(s) {
                    Some(rs) => {
                        let data = p[8..8 + len].to_vec();
                        let m = st.mem.get_mut(&rs).unwrap();
                        let total = m.len();
                        for (i, b) in data.into_iter().enumerate() {
                            m[(addr + i) % total] = b;
                        }
                    }
                    None => r[8..13].copy_from_slice(b"unknw"),
                },
            }
            debug_assert!(!is_unknown_cmd(&r) || write_to_read(s).is_none());
            if st.inject_a1_after == Some(n) {
                let mut ev = [0u8; PACKET];
                ev[0] = 0xA1;
                ev[2] = st.active_profile;
                st.queue.push_back(ev);
            }
            st.queue.push_back(r);
            Ok(())
        }

        fn recv(&mut self, _timeout: Duration) -> io::Result<Option<Packet>> {
            Ok(self.state.lock().unwrap().queue.pop_front())
        }

        fn describe(&self) -> String {
            "firmware simulado".into()
        }
    }
}
