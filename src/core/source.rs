//! Плагин или утилита: один файл `.cpp`. В его начале, в комментарии `/*colert ... */`, лежит паспорт в формате TOML.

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

/// Переводы по языкам: `en`, `ru`. Автор пишет их в комментариях `/*colert-en ... */` сразу после паспорта.
pub type Translations = BTreeMap<String, Words>;

impl Words {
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
    pub name: String,
    #[serde(deserialize_with = "version")]
    pub version: semver::Version,
    pub kind: Kind,
    /// Одна строка для списка.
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
}

impl Mod {
    pub fn open(path: &Path) -> Result<Self> {
        let size = std::fs::metadata(path).with_context(|| format!("Не удалось открыть {}", path.display()))?.len();
        ensure!(size <= MAX_SOURCE, "Файл слишком большой");
        Self::from_bytes(&std::fs::read(path)?)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let text = std::str::from_utf8(bytes).context("Нужен файл .cpp в кодировке UTF-8")?;
        let header = Header::parse(text)?;
        ensure!(text.contains("ColertStart"), "В коде нет функции ColertStart");
        ensure!(text.contains("ColertStop"), "В коде нет функции ColertStop");
        Ok(Self { header, text: text.into(), sha256: crate::sha256(bytes) })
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

    /// Переводы лежат отдельно от паспорта, поэтому прежние версии Colert их просто не замечают.
    fn read_translations(mut rest: &str) -> Result<Translations> {
        let mut all = Translations::new();
        while let Some(block) = rest.trim_start().strip_prefix("/*colert-") {
            let (body, after) = block.split_once("*/").context("Перевод /*colert-... не закрыт")?;
            let lang = body.get(..2).filter(|l| l.bytes().all(|b| b.is_ascii_lowercase()));
            let lang = lang.context("После /*colert- нужен язык из двух букв, например en")?;
            let mut words: Words = toml::from_str(&body[2..]).map_err(|e| anyhow::anyhow!("Ошибка в переводе. {}", e.message()))?;
            words.description = words.description.trim().to_owned();
            for (field, value, max) in [("name", &words.name, 60), ("summary", &words.summary, 200)] {
                ensure!(value.chars().count() <= max, "Поле {field} длиннее {max} символов");
                ensure!(!value.chars().any(char::is_control), "В поле {field} есть управляющие символы");
            }
            all.insert(lang.to_owned(), words);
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
            ensure!(!value.trim().is_empty(), "В паспорте пустое поле {field}");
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
