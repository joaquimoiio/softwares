//! Driver em espaço de usuário para o teclado magnético M30 HE (G-COME/Furycube, 19f5:fb28).
//!
//! Camadas:
//! * [`protocol`] — formato dos pacotes e mapa de memória
//! * [`transport`] — `/dev/hidrawN` e firmware simulado
//! * [`device`] — leitura/escrita confiável (casamento de resposta, retentativa, conferência)
//! * [`model`] — decodificação de cada região (luz, curso, mapa, avançadas, macros)
//! * [`snapshot`] — backups e perfis em JSON
//! * [`session`] — thread dona do teclado com cache, desfazer/refazer e modos ao vivo
//! * [`guardian`] — reaplica uma configuração de referência quando o teclado conecta

pub mod device;
pub mod guardian;
pub mod model;
pub mod ops;
pub mod protocol;
pub mod session;
pub mod snapshot;
pub mod transport;

pub use device::{Device, Error, Info, Result};
pub use protocol::Region;
