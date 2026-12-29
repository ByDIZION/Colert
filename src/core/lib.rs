//! Ядро Colert: формат мода, каталог, компиляция, установка и запуск. Без интерфейса.
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod catalog;
pub mod changes;
pub mod compiler;
pub mod download;
pub mod drafts;
pub mod source;
pub mod store;
pub mod supervisor;
pub mod update;

pub use anyhow::{Error, Result};

pub fn sha256(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}
