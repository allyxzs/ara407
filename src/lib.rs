//! ARA 407 — Fôlego.
//!
//! Medidor local de tamanho de pastas: quanto cada arquivo, extensão e
//! diretório pesa, onde estão os pontos quentes (hotspots) e se uma nova
//! medição regrediu em relação a uma anterior.
//!
//! Tudo roda na máquina do usuário, só com a biblioteca padrão do Rust:
//! nenhuma crate externa, nenhuma chamada de rede. O servidor web escuta
//! apenas em `127.0.0.1:4070`.

pub mod exemplo;
pub mod grafico;
pub mod json;
pub mod nucleo;
pub mod snapshot;
pub mod web;

/// Porta local da interface web.
pub const PORTA: u16 = 4070;
/// Endereço de escuta — sempre e somente o loopback.
pub const ENDERECO: &str = "127.0.0.1";
/// Nome do agente.
pub const NOME: &str = "ARA 407 — Fôlego";
/// Slogan do agente.
pub const SLOGAN: &str = "Quanto ar o seu projeto respira";
/// Versão do formato de snapshot gravado em JSON.
pub const VERSAO_SNAPSHOT: u64 = 1;
