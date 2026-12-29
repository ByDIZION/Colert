//! Раздел каталога: репозиторий, где у каждого плагина или утилиты своя папка, а в `index.json` список и хеши.

use crate::source::{valid_id, Kind, Mod, MAX_SOURCE};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub version: semver::Version,
    pub kind: Kind,
    pub summary: String,
    #[serde(default)]
    pub description: String,
    pub author: String,
    pub license: String,
    #[serde(default)]
    pub homepage: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub sha256: String,
    #[serde(default)]
    pub icon: bool,
    #[serde(default)]
    pub photos: Vec<Photo>,
}

/// Снимок экрана для страницы. Лежит в папке `photos` рядом с кодом.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Photo {
    pub file: String,
    pub sha256: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Index {
    pub format: u32,
    pub items: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Base {
    /// Папка на диске: удобно проверить каталог до публикации.
    Dir(PathBuf),
    /// Адрес папки каталога, оканчивается на `/`.
    Web(String),
}

#[derive(Clone, Debug)]
pub struct Catalog {
    base: Base,
    pub index: Index,
}

impl Base {
    /// Раздел каталога у владельца на GitHub.
    pub fn github(owner: &str, kind: Kind) -> Self {
        Base::Web(format!("https://raw.githubusercontent.com/{owner}/{}/HEAD/", kind.repository()))
    }

    fn read(&self, path: &str, max: u64) -> Result<Vec<u8>> {
        match self {
            Base::Dir(dir) => fs::read(dir.join(path)).with_context(|| format!("В каталоге нет файла {path}")),
            Base::Web(base) => crate::download::get(&format!("{base}{path}"), max),
        }
    }
}

impl Catalog {
    /// Загружает список и сохраняет копию, чтобы каталог открывался и без сети.
    pub fn load(base: Base, kind: Kind, cache: &Path) -> Result<Self> {
        let bytes = base.read("index.json", 32 << 20)?;
        let index = parse_index(&bytes, kind)?;
        let _ = fs::write(cache, &bytes);
        Ok(Self { base, index })
    }

    pub fn from_cache(base: Base, kind: Kind, cache: &Path) -> Option<Self> {
        Some(Self { base, index: parse_index(&fs::read(cache).ok()?, kind).ok()? })
    }

    pub fn find(&self, id: &str) -> Option<&Entry> {
        self.index.items.iter().find(|e| e.id == id)
    }

    /// Есть ли в каталоге ровно этот код.
    pub fn vouches_for(&self, m: &Mod) -> bool {
        self.find(&m.header.id).is_some_and(|e| e.sha256 == m.sha256)
    }

    pub fn search(&self, query: &str) -> Vec<&Entry> {
        let words: Vec<String> = query.to_lowercase().split_whitespace().map(str::to_owned).collect();
        let mut found: Vec<(u32, &Entry)> = self
            .index
            .items
            .iter()
            .filter_map(|e| Some((score(e, &words)?, e)))
            .collect();
        found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase())));
        found.into_iter().map(|(_, e)| e).collect()
    }

    pub fn fetch(&self, entry: &Entry) -> Result<Mod> {
        let bytes = self.base.read(&format!("{}/main.cpp", entry.id), MAX_SOURCE)?;
        ensure!(
            crate::sha256(&bytes) == entry.sha256,
            "Код отличается от того, что указан в каталоге. Если его только что обновили, попробуйте через 10 минут"
        );
        let m = Mod::from_bytes(&bytes)?;
        ensure!(m.header.id == entry.id && m.header.kind == entry.kind, "В файле другой код. Установка отменена");
        Ok(m)
    }

    pub fn fetch_icon(&self, entry: &Entry) -> Option<Vec<u8>> {
        entry.icon.then(|| self.base.read(&format!("{}/icon.png", entry.id), 1 << 20).ok()).flatten()
    }

    /// Снимок из папки `cache`, а если его там нет, то из каталога.
    pub fn fetch_photo(&self, entry: &Entry, photo: &Photo, cache: &Path) -> Result<Vec<u8>> {
        let saved = cache.join(&photo.sha256);
        if let Ok(bytes) = fs::read(&saved) {
            if crate::sha256(&bytes) == photo.sha256 {
                return Ok(bytes);
            }
        }
        let bytes = self.base.read(&format!("{}/photos/{}", entry.id, photo.file), 8 << 20)?;
        ensure!(crate::sha256(&bytes) == photo.sha256, "Снимок отличается от того, что указан в каталоге");
        let _ = fs::create_dir_all(cache).and_then(|()| fs::write(saved, &bytes));
        Ok(bytes)
    }
}

impl Photo {
    /// Имя уходит в адрес, а хеш в имя файла, поэтому ничего лишнего.
    fn is_valid(&self) -> bool {
        let name = self.file.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
        name && !self.file.starts_with('.')
            && self.sha256.len() == 64
            && self.sha256.bytes().all(|b| b.is_ascii_hexdigit())
    }
}

fn parse_index(bytes: &[u8], kind: Kind) -> Result<Index> {
    let index: Index = serde_json::from_slice(bytes).context("Каталог повреждён")?;
    ensure!(index.format == 1, "Каталог в новом формате. Обновите Colert");
    ensure!(index.items.iter().all(|e| valid_id(&e.id) && e.kind == kind && e.photos.iter().all(Photo::is_valid)), "Каталог повреждён");
    Ok(index)
}

/// Каждое слово запроса должно где-то найтись. Совпадение в названии важнее.
fn score(e: &Entry, words: &[String]) -> Option<u32> {
    let name = e.name.to_lowercase();
    let near = format!("{} {} {}", e.summary, e.tags.join(" "), e.id).to_lowercase();
    let far = format!("{} {}", e.author, e.description).to_lowercase();
    words.iter().try_fold(0, |sum, w| {
        let points = if name.starts_with(w.as_str()) {
            8
        } else if name.contains(w.as_str()) {
            5
        } else if near.contains(w.as_str()) {
            2
        } else if far.contains(w.as_str()) {
            1
        } else {
            return None;
        };
        Some(sum + points)
    })
}
