//! Плагин или утилита: файл `main.cpp`. В его начале, в комментарии `/*colert ... */`, лежит паспорт в формате TOML.
//!
//! Название и описание можно писать прямо в паспорте, а можно в файлах `ru.toml` и `eng.toml` рядом с кодом.

use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const MAX_SOURCE: u64 = 20 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Дополняет Windows: виджеты, панели, значки.
    Plugin,
    /// Самостоятельный инструмент со своим окном.
    Utility,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Plugin, Kind::Utility];

    pub fn title(self) -> &'static str {
        match self {
            Kind::Plugin => "Плагин",
            Kind::Utility => "Утилита",
        }
    }

    pub fn plural(self) -> &'static str {
        match self {
            Kind::Plugin => "Плагины",
            Kind::Utility => "Утилиты",
        }
    }

    /// Папка в репозитории каталога, внутри которой лежат папки с кодом.
    pub fn folder(self) -> &'static str {
        match self {
            Kind::Plugin => "plugins",
            Kind::Utility => "utilities",
        }
    }

    /// У каждого раздела каталога свой репозиторий.
    pub fn repository(self) -> &'static str {
        match self {
            Kind::Plugin => "colert-plugins",
            Kind::Utility => "colert-utilities",
        }
    }
}

/// Тексты, которые видит пользователь. В переводе пустое поле значит «как в оригинале».
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Words {
    pub name: String,
    pub summary: String,
    pub description: String,
    pub changes: String,
}

/// Тексты по языкам: `en`, `ru`. Лежат в файлах рядом с кодом или в комментариях `/*colert-en ... */` после паспорта.
pub type Translations = BTreeMap<String, Words>;

/// Файлы с текстами рядом с `main.cpp`.
pub const TEXT_FILES: [(&str, &str); 2] = [("ru", "ru.toml"), ("en", "eng.toml")];
pub const MAX_ICON: u64 = 1 << 20;

impl Words {
    pub fn parse(text: &str) -> Result<Words> {
        let mut words: Words = toml::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| anyhow::anyhow!("Ошибка в переводе. {}", e.message()))?;
        words.description = words.description.trim().to_owned();
        for (field, value, max) in [("name", &words.name, 60), ("summary", &words.summary, 200)] {
            ensure!(value.chars().count() <= max, "Поле {field} длиннее {max} символов");
            ensure!(!value.chars().any(char::is_control), "В поле {field} есть управляющие символы");
        }
        Ok(words)
    }

    /// Перевод на `lang`, а если его нет, оригинал.
    pub(crate) fn pick(original: Words, translations: &Translations, lang: &str) -> Words {
        let Some(t) = translations.get(lang) else { return original };
        let or = |a: &String, b: String| if a.trim().is_empty() { b } else { a.clone() };
        Words {
            name: or(&t.name, original.name),
            summary: or(&t.summary, original.summary),
            description: or(&t.description, original.description),
            changes: or(&t.changes, original.changes),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Header {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(deserialize_with = "version")]
    pub version: semver::Version,
    pub kind: Kind,
    /// Одна строка для списка.
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub description: String,
    pub author: String,
    pub license: String,
    #[serde(default)]
    pub homepage: String,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Прямая ссылка на значок: для тех, кто делится одним файлом.
    #[serde(default)]
    pub icon: String,
    /// Прямые ссылки на снимки экрана.
    #[serde(default)]
    pub photos: Vec<String>,
    /// Системные библиотеки, с которыми нужно собрать код.
    #[serde(default)]
    pub libs: Vec<String>,
    /// История версий, формат в модуле `changes`.
    #[serde(default)]
    pub changes: String,
    #[serde(skip)]
    pub translations: Translations,
}

/// Прочитанный исходник. Устанавливаем ровно тот текст, который видел пользователь.
#[derive(Clone, Debug)]
pub struct Mod {
    pub header: Header,
    pub text: std::sync::Arc<str>,
    pub sha256: String,
    /// Тексты из файлов рядом с кодом.
    pub texts: Translations,
    /// Значок `icon.png` рядом с кодом.
    pub icon: Option<Vec<u8>>,
}

impl Mod {
    pub fn open(path: &Path) -> Result<Self> {
        let size = std::fs::metadata(path).with_context(|| format!("Не удалось открыть {}", path.display()))?.len();
        ensure!(size <= MAX_SOURCE, "Файл слишком большой");
        let near = |name: &str| std::fs::read(path.with_file_name(name)).ok();
        // Рядом с файлом из «Загрузок» могли оказаться тексты от чего-то другого.
        let own = path.file_name().is_some_and(|n| n == "main.cpp");
        Self::with_files(&std::fs::read(path)?, |name| own.then(|| near(name)).flatten())
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        Self::with_files(bytes, |_| None)
    }

    /// `near` читает файлы, которые лежат рядом с кодом: тексты и значок.
    pub fn with_files(bytes: &[u8], near: impl Fn(&str) -> Option<Vec<u8>>) -> Result<Self> {
        let mut m = Self::read(bytes)?;
        for (lang, file) in TEXT_FILES {
            if let Some(text) = near(file) {
                let text = String::from_utf8(text).ok().with_context(|| format!("Нужен файл {file} в кодировке UTF-8"))?;
                m.texts.insert(lang.to_owned(), Words::parse(&text)?);
            }
        }
        m.icon = near("icon.png").filter(|png| png.len() as u64 <= MAX_ICON);
        m.add_texts()?;
        Ok(m)
    }

    /// Код из каталога: тексты для него уже есть в списке.
    pub(crate) fn with_texts(bytes: &[u8], texts: Translations) -> Result<Self> {
        let mut m = Self::read(bytes)?;
        m.texts = texts;
        m.add_texts()?;
        Ok(m)
    }

    fn add_texts(&mut self) -> Result<()> {
        self.header.add_texts(&self.texts);
        for (field, value) in [("name", &self.header.name), ("summary", &self.header.summary)] {
            ensure!(!value.trim().is_empty(), "Нет поля {field}. Его пишут в паспорте или в файле ru.toml рядом с main.cpp");
        }
        Ok(())
    }

    fn read(bytes: &[u8]) -> Result<Self> {
        let text = std::str::from_utf8(bytes).context("Нужен файл .cpp в кодировке UTF-8")?;
        let header = Header::parse(text)?;
        ensure!(text.contains("ColertStart"), "В коде нет функции ColertStart");
        ensure!(text.contains("ColertStop"), "В коде нет функции ColertStop");
        Ok(Self { header, text: text.into(), sha256: crate::sha256(bytes), texts: Translations::new(), icon: None })
    }
}

impl Header {
    pub fn words(&self, lang: &str) -> Words {
        let original = Words {
            name: self.name.clone(),
            summary: self.summary.clone(),
            description: self.description.clone(),
            changes: self.changes.clone(),
        };
        Words::pick(original, &self.translations, lang)
    }

    /// Дополняет паспорт текстами из файлов. Чего нет в самом паспорте, берётся оттуда: сначала русское, потом английское.
    pub(crate) fn add_texts(&mut self, texts: &Translations) {
        self.translations.extend(texts.clone());
        for lang in ["ru", "en"] {
            let Some(words) = self.translations.get(lang).cloned() else { continue };
            for (own, other) in [
                (&mut self.name, words.name),
                (&mut self.summary, words.summary),
                (&mut self.description, words.description),
                (&mut self.changes, words.changes),
            ] {
                if own.trim().is_empty() {
                    *own = other;
                }
            }
        }
    }

    /// Для тех, кто делится одним файлом, переводы лежат в комментариях сразу после паспорта.
    fn read_translations(mut rest: &str) -> Result<Translations> {
        let mut all = Translations::new();
        while let Some(block) = rest.trim_start().strip_prefix("/*colert-") {
            let (body, after) = block.split_once("*/").context("Перевод /*colert-... не закрыт")?;
            let lang = body.get(..2).filter(|l| l.bytes().all(|b| b.is_ascii_lowercase()));
            let lang = lang.context("После /*colert- нужен язык из двух букв, например en")?;
            all.insert(lang.to_owned(), Words::parse(&body[2..])?);
            rest = after;
        }
        Ok(all)
    }

    pub fn parse(text: &str) -> Result<Self> {
        let body = text.trim_start_matches('\u{feff}').trim_start().strip_prefix("/*colert");
        let Some((passport, rest)) = body.and_then(|b| b.split_once("*/")) else {
            bail!("Это не файл Colert: в начале нет паспорта /*colert ... */");
        };
        let mut h: Header = toml::from_str(passport).map_err(|e| anyhow::anyhow!("Ошибка в паспорте. {}", e.message()))?;
        h.translations = Self::read_translations(rest)?;
        h.description = h.description.trim().to_owned();
        ensure!(valid_id(&h.id), "Недопустимый id {:?}. Можно a-z, 0-9 и дефис, от 2 до 64 символов", h.id);
        for (field, value, max) in
            [("name", &h.name, 60), ("summary", &h.summary, 200), ("author", &h.author, 80), ("license", &h.license, 60)]
        {
            ensure!(matches!(field, "name" | "summary") || !value.trim().is_empty(), "В паспорте пустое поле {field}");
            ensure!(value.chars().count() <= max, "Поле {field} длиннее {max} символов");
            ensure!(!value.chars().any(char::is_control), "В поле {field} есть управляющие символы");
        }
        ensure!(h.homepage.is_empty() || h.homepage.starts_with("https://"), "homepage должен начинаться с https://");
        ensure!(h.photos.len() <= 12, "Снимков в photos не может быть больше 12");
        if !h.icon.is_empty() {
            h.icon = crate::download::image_url(&h.icon).context("Ссылка в icon")?;
        }
        for photo in &mut h.photos {
            *photo = crate::download::image_url(photo).context("Ссылка в photos")?;
        }
        for lib in &h.libs {
            // Имя уходит в командную строку компилятора, поэтому никаких путей и параметров.
            let ok = !lib.is_empty() && lib.chars().all(|c| c.is_ascii_alphanumeric() || "._-+".contains(c));
            ensure!(ok && !lib.starts_with(['.', '-']), "Недопустимая библиотека {lib:?} в libs");
        }
        Ok(h)
    }
}

/// Принимаем и короткие версии: 1.0 это 1.0.0.
fn version<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<semver::Version, D::Error> {
    let text = String::deserialize(d)?;
    let full = match text.matches('.').count() {
        0 => format!("{text}.0.0"),
        1 => format!("{text}.0"),
        _ => text.clone(),
    };
    semver::Version::parse(&full).map_err(|_| serde::de::Error::custom(format!("Непонятная version {text:?}. Пример: 1.0.0")))
}

/// Имена устройств Windows: папку с таким именем создать нельзя.
fn reserved(id: &str) -> bool {
    matches!(id, "con" | "prn" | "aux" | "nul")
        || (id.len() == 4 && (id.starts_with("com") || id.starts_with("lpt")) && id.as_bytes()[3].is_ascii_digit())
}

pub fn valid_id(id: &str) -> bool {
    (2..=64).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !id.starts_with('-')
        && !id.ends_with('-')
        && !reserved(id)
}
