//! Раздел каталога: репозиторий, где у каждого плагина или утилиты своя папка, а в `index.json` список и хеши.

use crate::source::{valid_id, Kind, Mod, Translations, Words, MAX_ICON, MAX_SOURCE};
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
    /// Значок по ссылке, если файла рядом с кодом нет.
    #[serde(default)]
    pub icon_url: String,
    #[serde(default)]
    pub photos: Vec<Photo>,
    /// История версий, формат в модуле `changes`.
    #[serde(default)]
    pub changes: String,
    #[serde(default)]
    pub translations: Translations,
}

impl Entry {
    pub fn words(&self, lang: &str) -> Words {
        let original = Words {
            name: self.name.clone(),
            summary: self.summary.clone(),
            description: self.description.clone(),
            changes: self.changes.clone(),
        };
        Words::pick(original, &self.translations, lang)
    }

    fn file(&self, name: &str) -> String {
        format!("{}/{}/{name}", self.kind.folder(), self.id)
    }
}

/// Снимок экрана: файл из папки `photos` рядом с кодом или ссылка.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Photo {
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub url: String,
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
        // Каждое слово пробуем и так, как его набрали бы в другой раскладке: «ифееукн» это battery.
        let words: Vec<[String; 2]> = query.to_lowercase().split_whitespace().map(|w| [w.to_owned(), other_layout(w)]).collect();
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
        let bytes = self.base.read(&entry.file("main.cpp"), MAX_SOURCE)?;
        ensure!(
            crate::sha256(&bytes) == entry.sha256,
            "Код отличается от того, что указан в каталоге. Если его только что обновили, попробуйте через 10 минут"
        );
        let mut texts = entry.translations.clone();
        texts.entry("ru".into()).or_insert_with(|| entry.words(""));
        let m = Mod::with_texts(&bytes, texts)?;
        ensure!(m.header.id == entry.id && m.header.kind == entry.kind, "В файле другой код. Установка отменена");
        Ok(m)
    }

    pub fn fetch_icon(&self, entry: &Entry) -> Option<Vec<u8>> {
        if !entry.icon && crate::download::image_url(&entry.icon_url).is_ok_and(|url| url == entry.icon_url) {
            return crate::download::get(&entry.icon_url, MAX_ICON).ok();
        }
        entry.icon.then(|| self.base.read(&entry.file("icon.png"), MAX_ICON).ok()).flatten()
    }

    /// Снимок из папки `cache`, а если его там нет, то из каталога.
    pub fn fetch_photo(&self, entry: &Entry, photo: &Photo, cache: &Path) -> Result<Vec<u8>> {
        if !photo.url.is_empty() {
            return photo.fetch(cache);
        }
        let saved = cache.join(photo.cache_name());
        if let Ok(bytes) = fs::read(&saved) {
            if crate::sha256(&bytes) == photo.sha256 {
                return Ok(bytes);
            }
        }
        let bytes = self.base.read(&entry.file(&format!("photos/{}", photo.file)), MAX_PHOTO)?;
        ensure!(crate::sha256(&bytes) == photo.sha256, "Снимок отличается от того, что указан в каталоге");
        let _ = fs::create_dir_all(cache).and_then(|()| fs::write(saved, &bytes));
        Ok(bytes)
    }
}

const MAX_PHOTO: u64 = 8 << 20;

impl Photo {
    pub fn link(url: &str) -> Self {
        Self { url: url.to_owned(), ..Self::default() }
    }

    /// Имя сохранённой копии.
    pub fn cache_name(&self) -> String {
        if self.url.is_empty() {
            self.sha256.clone()
        } else {
            crate::sha256(self.url.as_bytes())
        }
    }

    /// Загружает снимок по ссылке.
    pub fn fetch(&self, cache: &Path) -> Result<Vec<u8>> {
        let saved = cache.join(self.cache_name());
        if let Ok(bytes) = fs::read(&saved) {
            return Ok(bytes);
        }
        let bytes = crate::download::get(&self.url, MAX_PHOTO)?;
        let _ = fs::create_dir_all(cache).and_then(|()| fs::write(saved, &bytes));
        Ok(bytes)
    }

    /// Имя уходит в адрес, а хеш в имя файла, поэтому ничего лишнего.
    fn is_valid(&self) -> bool {
        if !self.url.is_empty() {
            return crate::download::image_url(&self.url).is_ok_and(|url| url == self.url);
        }
        let name = self.file.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
        name && !self.file.starts_with('.')
            && self.sha256.len() == 64
            && self.sha256.bytes().all(|b| b.is_ascii_hexdigit())
    }
}

fn parse_index(bytes: &[u8], kind: Kind) -> Result<Index> {
    #[derive(Deserialize)]
    struct Format {
        format: u32,
    }
    let Format { format } = serde_json::from_slice(bytes).context("Каталог повреждён")?;
    ensure!(format == 3, "Каталог в новом формате. Обновите Colert");
    let index: Index = serde_json::from_slice(bytes).context("Каталог повреждён")?;
    ensure!(index.items.iter().all(|e| valid_id(&e.id) && e.kind == kind && e.photos.iter().all(Photo::is_valid)), "Каталог повреждён");
    Ok(index)
}

/// Каждое слово запроса должно где-то найтись. Совпадение в названии важнее.
fn score(e: &Entry, words: &[[String; 2]]) -> Option<u32> {
    let all = |get: fn(&Words) -> &str| e.translations.values().map(get).collect::<Vec<_>>().join("\n");
    let name = format!("{}\n{}", e.name, all(|w| &w.name)).to_lowercase();
    let near = format!("{} {} {} {}", e.summary, e.tags.join(" "), e.id, all(|w| &w.summary)).to_lowercase();
    let far = format!("{} {} {}", e.author, e.description, all(|w| &w.description)).to_lowercase();
    let points = |w: &str| {
        if name.lines().any(|n| n.starts_with(w)) {
            8
        } else if name.contains(w) {
            5
        } else if near.contains(w) {
            2
        } else {
            u32::from(far.contains(w))
        }
    };
    words.iter().try_fold(0, |sum, [typed, meant]| match points(typed).max(points(meant)) {
        0 => None,
        found => Some(sum + found),
    })
}

/// То же слово, набранное в другой раскладке: русской вместо английской или наоборот.
fn other_layout(word: &str) -> String {
    const LATIN: &str = "qwertyuiop[]asdfghjkl;'zxcvbnm,.`";
    const RUSSIAN: &str = "йцукенгшщзхъфывапролджэячсмитьбюё";
    let swap = |c: char, from: &str, to: &str| from.chars().position(|x| x == c).and_then(|i| to.chars().nth(i));
    word.chars().map(|c| swap(c, LATIN, RUSSIAN).or_else(|| swap(c, RUSSIAN, LATIN)).unwrap_or(c)).collect()
}
