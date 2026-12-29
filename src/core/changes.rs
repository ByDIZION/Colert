//! История версий из поля `changes` паспорта.
//!
//! ```text
//! 1.1.0 (29.12.2026)
//! - что изменилось
//! 1.0.0
//! - первая версия
//! ```

use semver::Version;

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub version: Version,
    /// Дата или пояснение после номера.
    pub note: String,
    pub lines: Vec<String>,
}

/// Строки до первого номера версии пропускаются.
pub fn parse(text: &str) -> Vec<Change> {
    let mut all: Vec<Change> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let (first, rest) = line.split_once(' ').unwrap_or((line, ""));
        if let Ok(version) = Version::parse(first) {
            let note = rest.trim().trim_start_matches('(').trim_end_matches(')').to_owned();
            all.push(Change { version, note, lines: Vec::new() });
        } else if let Some(change) = all.last_mut() {
            change.lines.push(line.trim_start_matches(['-', '•', '*']).trim().to_owned());
        }
    }
    all
}
