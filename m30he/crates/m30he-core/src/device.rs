//! Operações de alto nível sobre o transporte: leitura/escrita em blocos com
//! casamento de resposta, retentativa, checagem de limites e conferência.

use crate::protocol::*;
use crate::transport::{find_hidraw, Hidraw, Transport};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("M30 HE não encontrado (conecte o teclado)")]
    NotFound,
    #[error("sem permissão para abrir {0} (regra udev?)")]
    Permission(String),
    #[error("teclado desconectado ou com erro: {0}")]
    Io(#[from] std::io::Error),
    #[error("o teclado não respondeu (sub 0x{sub:02X}, endereço {addr})")]
    Timeout { sub: u8, addr: u16 },
    #[error("comando não suportado por este firmware (sub 0x{0:02X})")]
    Unsupported(u8),
    #[error("{0}")]
    Invalid(String),
    #[error("{region}: {count} byte(s) não gravaram (perfil {profile}, primeiro no offset {offset})")]
    Verify { region: &'static str, profile: usize, count: usize, offset: usize },
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Info {
    pub fw: String,
    pub fw_raw: u16,
    pub build: String,
    pub keycode_new: u8,
}

pub struct Device {
    t: Box<dyn Transport>,
    pub timeout: Duration,
    pub retries: usize,
    events: VecDeque<Packet>,
    path: Option<PathBuf>,
}

impl Device {
    pub fn open() -> Result<Self> {
        let path = find_hidraw().ok_or(Error::NotFound)?;
        Self::open_path(path)
    }

    pub fn open_path(path: PathBuf) -> Result<Self> {
        let h = Hidraw::open(&path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                Error::Permission(path.display().to_string())
            } else {
                Error::Io(e)
            }
        })?;
        let mut d = Self::with_transport(Box::new(h));
        d.path = Some(path);
        Ok(d)
    }

    pub fn with_transport(t: Box<dyn Transport>) -> Self {
        Self { t, timeout: Duration::from_millis(400), retries: 3, events: VecDeque::new(), path: None }
    }

    pub fn path(&self) -> Option<&PathBuf> {
        self.path.as_ref()
    }

    pub fn describe(&self) -> String {
        self.t.describe()
    }

    /// Eventos espontâneos recebidos enquanto esperava respostas.
    pub fn take_events(&mut self) -> Vec<Packet> {
        self.events.drain(..).collect()
    }

    /// Espera eventos por até `timeout` (para modos ao vivo).
    pub fn poll_events(&mut self, timeout: Duration) -> Result<Vec<Packet>> {
        let end = Instant::now() + timeout;
        loop {
            let rem = end.saturating_duration_since(Instant::now());
            match self.t.recv(rem)? {
                Some(p) => self.events.push_back(p),
                None => break,
            }
            if Instant::now() >= end {
                break;
            }
        }
        Ok(self.take_events())
    }

    fn drain(&mut self) -> Result<()> {
        while let Some(p) = self.t.recv(Duration::ZERO)? {
            self.events.push_back(p);
        }
        Ok(())
    }

    fn wait_for(&mut self, sub: u8, addr: u16) -> Result<Option<Packet>> {
        let end = Instant::now() + self.timeout;
        loop {
            let rem = end.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                return Ok(None);
            }
            match self.t.recv(rem)? {
                None => return Ok(None),
                Some(p) if is_response_to(&p, sub, addr) => return Ok(Some(p)),
                Some(p) => {
                    // respostas a pedidos de outro programa (AA) são descartadas; eventos guardados
                    if p[0] != 0xAA || p[1] == 0xFA {
                        self.events.push_back(p)
                    }
                }
            }
        }
    }

    /// Envia um pacote e espera a resposta casada (sub + endereço).
    pub fn transact(&mut self, pkt: &Packet) -> Result<Packet> {
        let (sub, addr) = (pkt[1], pkt[5] as u16 | (pkt[6] as u16) << 8);
        for _ in 0..self.retries.max(1) {
            self.drain()?;
            self.t.send(pkt)?;
            if let Some(r) = self.wait_for(sub, addr)? {
                if is_unknown_cmd(&r) && sub != sub::INFO {
                    return Err(Error::Unsupported(sub));
                }
                return Ok(r);
            }
        }
        Err(Error::Timeout { sub, addr })
    }

    pub fn read_raw(&mut self, sub: u8, addr: usize, size: usize) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(size);
        let mut a = addr;
        while a < addr + size {
            let n = CHUNK.min(addr + size - a);
            let r = self.transact(&build_read(sub, n, a as u16))?;
            out.extend_from_slice(&r[8..8 + n]);
            a += n;
        }
        Ok(out)
    }

    fn check_bounds(region: Region, profile: usize, offset: usize, len: usize) -> Result<()> {
        if profile >= NUM_PROFILES_MEM {
            return Err(Error::Invalid(format!("perfil {profile} fora de 0..3")));
        }
        if offset + len > region.size() {
            return Err(Error::Invalid(format!(
                "{}: offset {offset} + {len} passa do limite de {} bytes",
                region.key(),
                region.size()
            )));
        }
        Ok(())
    }

    pub fn read_region(&mut self, region: Region, profile: usize) -> Result<Vec<u8>> {
        Self::check_bounds(region, profile, 0, region.size())?;
        self.read_raw(region.read_sub(), region.size() * profile, region.size())
    }

    pub fn read_region_part(&mut self, region: Region, profile: usize, offset: usize, len: usize) -> Result<Vec<u8>> {
        Self::check_bounds(region, profile, offset, len)?;
        self.read_raw(region.read_sub(), region.size() * profile + offset, len)
    }

    /// Grava `data` no offset da região do perfil e confere lendo de volta.
    pub fn write_region(&mut self, region: Region, profile: usize, offset: usize, data: &[u8]) -> Result<()> {
        Self::check_bounds(region, profile, offset, data.len())?;
        let wsub = region
            .write_sub()
            .ok_or_else(|| Error::Invalid(format!("{} é somente leitura", region.key())))?;
        let base = region.size() * profile + offset;
        for (i, part) in data.chunks(CHUNK).enumerate() {
            self.transact(&build_write(wsub, (base + i * CHUNK) as u16, part))?;
        }
        let back = self.read_raw(region.read_sub(), base, data.len())?;
        let bad: Vec<usize> = (0..data.len()).filter(|&i| back[i] != data[i]).collect();
        if let Some(&first) = bad.first() {
            return Err(Error::Verify { region: region.key(), profile, count: bad.len(), offset: offset + first });
        }
        Ok(())
    }

    /// Compara com o conteúdo atual e grava só os pedaços de 56 B diferentes.
    /// Devolve os pedaços alterados como (offset, antigo, novo).
    pub fn write_region_diff(
        &mut self,
        region: Region,
        profile: usize,
        current: &[u8],
        target: &[u8],
    ) -> Result<Vec<(usize, Vec<u8>, Vec<u8>)>> {
        if current.len() != region.size() || target.len() != region.size() {
            return Err(Error::Invalid(format!("{}: tamanho errado", region.key())));
        }
        let mut changed = Vec::new();
        for off in (0..region.size()).step_by(CHUNK) {
            let end = (off + CHUNK).min(region.size());
            if current[off..end] != target[off..end] {
                self.write_region(region, profile, off, &target[off..end])?;
                changed.push((off, current[off..end].to_vec(), target[off..end].to_vec()));
            }
        }
        Ok(changed)
    }

    pub fn info(&mut self) -> Result<Info> {
        let r = self.transact(&build_read(sub::INFO, 32, 0))?;
        let len = (r[4] as usize).min(56);
        let d = &r[8..8 + len.max(8)];
        let build: String = d[2..]
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| b as char)
            .collect();
        Ok(Info {
            fw: format!("{:x}.{:02x}", d[1], d[0]),
            fw_raw: (d[1] as u16) << 8 | d[0] as u16,
            build,
            keycode_new: d[7],
        })
    }

    /// Perfil ativo (0..3). Obs.: o firmware responde e depois manda um evento A1.
    pub fn active_profile(&mut self) -> Result<u8> {
        Ok(self.transact(&build_read(sub::BASE, 32, 0))?[8])
    }

    /// Cor real de cada LED neste instante (128 × RGB).
    pub fn live_leds(&mut self) -> Result<Vec<u8>> {
        self.read_raw(sub::LIVE_LEDS, 0, 384)
    }

    pub fn calibration(&mut self, start: bool) -> Result<()> {
        let s = if start { sub::CALIB_START } else { sub::CALIB_END };
        self.drain()?;
        self.t.send(&build_simple(s))?;
        let _ = self.wait_for(s, 0)?;
        Ok(())
    }

    /// Reset de fábrica (apaga toda a configuração do teclado).
    pub fn factory_reset(&mut self) -> Result<()> {
        self.drain()?;
        self.t.send(&build_write(sub::FACTORY_RESET, 0, &[0xFF]))?;
        let _ = self.wait_for(sub::FACTORY_RESET, 0)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::mock::MockFirmware;

    #[test]
    fn a1_event_in_the_middle_does_not_shift_responses() {
        let fw = MockFirmware::new();
        {
            let mut st = fw.state.lock().unwrap();
            let m = st.mem.get_mut(&sub::FUNC_R).unwrap();
            for (i, b) in m.iter_mut().enumerate() {
                *b = i as u8;
            }
            st.inject_a1_after = Some(1);
        }
        let mut d = Device::with_transport(Box::new(fw.clone()));
        let data = d.read_region(Region::Func, 1).unwrap();
        assert_eq!(data, (64..128).map(|i| i as u8).collect::<Vec<_>>());
        assert_eq!(d.take_events().len(), 1);
    }

    #[test]
    fn retries_after_lost_response() {
        let fw = MockFirmware::new();
        fw.state.lock().unwrap().drop_request = Some(1);
        let mut d = Device::with_transport(Box::new(fw.clone()));
        d.timeout = Duration::from_millis(5);
        assert!(d.read_region(Region::Tgl, 0).is_ok());
    }

    #[test]
    fn unknown_command_is_reported() {
        let fw = MockFirmware::new();
        let mut d = Device::with_transport(Box::new(fw));
        let r = d.transact(&build_write(sub::PROFILE_SWITCH, 0, &[1]));
        assert!(matches!(r, Err(Error::Unsupported(0x0E))));
    }

    #[test]
    fn out_of_bounds_writes_are_refused() {
        let mut d = Device::with_transport(Box::new(MockFirmware::new()));
        assert!(d.write_region(Region::Colors, 0, 500, &[0; 20]).is_err());
        assert!(d.write_region(Region::Func, 4, 0, &[0; 4]).is_err());
        assert!(d.write_region(Region::DefaultKeys, 0, 0, &[0; 4]).is_err());
    }

    #[test]
    fn write_diff_only_touches_changed_chunks() {
        let fw = MockFirmware::new();
        let mut d = Device::with_transport(Box::new(fw.clone()));
        let cur = d.read_region(Region::Colors, 2).unwrap();
        let mut tgt = cur.clone();
        tgt[3] = 7;
        tgt[200] = 9;
        let ch = d.write_region_diff(Region::Colors, 2, &cur, &tgt).unwrap();
        assert_eq!(ch.iter().map(|c| c.0).collect::<Vec<_>>(), vec![0, 168]);
        assert_eq!(d.read_region(Region::Colors, 2).unwrap(), tgt);
        // perfil vizinho intacto
        assert!(d.read_region(Region::Colors, 1).unwrap().iter().all(|&b| b == 0));
    }
}
