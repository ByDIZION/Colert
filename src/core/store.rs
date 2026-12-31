//! Установленные моды и настройки на диске.

use crate::source::{valid_id, Header, Kind, Mod, Translations};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Source {
    Catalog,
    Link(String),
    File(String),
    /// Собран из черновика в режиме разработчика.
    Draft,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Record {
    /// Запускать вместе с Colert.
    pub enabled: bool,
    pub source: Source,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Look {
    /// Как в Windows.
    #[default]
    Auto,
    Light,
    Dark,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Показывать мастерскую.
    pub workshop: bool,
    /// `ru`, `en` или пусто: как в системе.
    pub language: String,
    pub look: Look,
    /// Ярлыки утилит на рабочем столе: чтобы убрать их вместе с утилитой.
    pub shortcuts: BTreeMap<String, PathBuf>,
    pub mods: BTreeMap<String, Record>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { workshop: true, language: String::new(), look: Look::Auto, shortcuts: BTreeMap::new(), mods: BTreeMap::new() }
    }
}

#[derive(Clone, Debug)]
pub struct Installed {
    pub header: Header,
    pub record: Record,
    pub dir: PathBuf,
    /// В коде есть `ColertOpen`: окно можно вызвать кнопкой.
    pub opens: bool,
    /// В коде есть `ColertWindow`: настройки можно показать прямо в окне Colert.
    pub embeds: bool,
}

impl Installed {
    pub fn dll(&self) -> PathBuf {
        self.dir.join("main.dll")
    }
}

/// Настройки без открытия хранилища.
pub fn peek(home: &Path) -> Settings {
    let text = fs::read_to_string(home.join("settings.json")).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

pub struct Store {
    home: PathBuf,
    settings: Settings,
}

impl Store {
    pub fn open(home: &Path) -> Result<Self> {
        for dir in ["installed", "data", "staging"] {
            fs::create_dir_all(home.join(dir)).with_context(|| format!("Не удалось создать папку {}", home.display()))?;
        }
        let mut store = Self { home: home.to_owned(), settings: Settings::default() };
        store.recover();
        let path = store.settings_path();
        if let Ok(text) = fs::read_to_string(&path) {
            match serde_json::from_str(&text) {
                Ok(settings) => {
                    store.settings = settings;
                    store.sweep();
                }
                // Не теряем испорченный файл: вдруг его ещё можно спасти.
                Err(_) => drop(fs::rename(&path, path.with_extension("broken.json"))),
            }
        }
        Ok(store)
    }

    /// Доводит до конца установку, которую прервало выключение питания.
    fn recover(&self) {
        for entry in fs::read_dir(self.home.join("staging")).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(id) = name.strip_suffix(".old") {
                let live = self.mod_dir(id);
                if valid_id(id) && !live.exists() {
                    let _ = fs::rename(entry.path(), live);
                    continue;
                }
            }
            if entry.path().is_dir() {
                let _ = fs::remove_dir_all(entry.path());
            } else {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    /// Убирает папки, которые остались от удалённых программ.
    fn sweep(&self) {
        for place in ["installed", "data"] {
            for entry in fs::read_dir(self.home.join(place)).into_iter().flatten().flatten() {
                let known = entry.file_name().to_str().is_some_and(|id| self.settings.mods.contains_key(id));
                if !known && entry.file_type().is_ok_and(|t| t.is_dir()) {
                    let _ = fs::remove_dir_all(entry.path());
                }
            }
        }
    }

    fn settings_path(&self) -> PathBuf {
        self.home.join("settings.json")
    }

    fn mod_dir(&self, id: &str) -> PathBuf {
        self.home.join("installed").join(id)
    }

    /// Папка для данных мода. Переживает обновления.
    pub fn data_dir(&self, id: &str) -> PathBuf {
        self.home.join("data").join(id)
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn change(&mut self, edit: impl FnOnce(&mut Settings)) -> Result<()> {
        edit(&mut self.settings);
        let temp = self.home.join("settings.json.tmp");
        fs::write(&temp, serde_json::to_vec_pretty(&self.settings)?)?;
        fs::rename(temp, self.settings_path()).context("Не удалось сохранить настройки")
    }

    pub fn get(&self, id: &str) -> Option<Installed> {
        let record = self.settings.mods.get(id)?.clone();
        let dir = self.mod_dir(id);
        let text = fs::read_to_string(dir.join("main.cpp")).ok()?;
        let mut header = Header::parse(&text).ok()?;
        if let Some(texts) = fs::read(dir.join("texts.json")).ok().and_then(|t| serde_json::from_slice::<Translations>(&t).ok()) {
            header.add_texts(&texts);
        }
        if header.name.trim().is_empty() {
            header.name = id.to_owned();
        }
        let (opens, embeds) = (text.contains("void ColertOpen("), text.contains("HWND ColertWindow("));
        (header.id == id).then_some(Installed { header, record, dir, opens, embeds })
    }

    pub fn list(&self) -> Vec<Installed> {
        let mut all: Vec<_> = self.settings.mods.keys().filter_map(|id| self.get(id)).collect();
        all.sort_by_key(|p| p.header.name.to_lowercase());
        all
    }

    /// Чистая папка, в которой мод собирают перед установкой.
    pub fn stage(&self, id: &str) -> Result<PathBuf> {
        ensure!(valid_id(id), "Недопустимый id");
        let dir = self.home.join("staging").join(format!("{id}.new"));
        if dir.exists() {
            fs::remove_dir_all(&dir)?;
        }
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    /// Ставит собранный мод на место прежнего. Прежний к этому моменту должен быть остановлен.
    /// При ошибке он остаётся.
    pub fn commit(&mut self, m: &Mod, staged: &Path, source: Source) -> Result<Installed> {
        let id = &m.header.id;
        if !m.texts.is_empty() {
            fs::write(staged.join("texts.json"), serde_json::to_vec(&m.texts)?)?;
        }
        let live = self.mod_dir(id);
        let old = self.home.join("staging").join(format!("{id}.old"));
        if old.exists() {
            fs::remove_dir_all(&old)?;
        }
        let had_old = live.exists();
        if had_old {
            fs::rename(&live, &old).context("Файлы заняты. Остановите программу и попробуйте снова")?;
        }
        let previous = self.settings.mods.get(id).cloned();
        let record = Record {
            // Плагин нужен всё время, а утилиту открывают, когда она понадобилась.
            enabled: previous.as_ref().map_or(m.header.kind == Kind::Plugin, |r| r.enabled),
            source,
        };
        let done = fs::rename(staged, &live)
            .map_err(anyhow::Error::from)
            .and_then(|()| self.change(|s| drop(s.mods.insert(id.clone(), record))));
        if let Err(e) = done {
            let _ = fs::remove_dir_all(&live);
            if had_old {
                let _ = fs::rename(&old, &live);
            }
            match previous {
                Some(r) => self.settings.mods.insert(id.clone(), r),
                None => self.settings.mods.remove(id),
            };
            return Err(e.context("Установка не удалась"));
        }
        let _ = fs::remove_dir_all(&old);
        self.get(id).context("Файлы установлены, но не читаются")
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> Result<()> {
        ensure!(self.settings.mods.contains_key(id), "Не установлено");
        self.change(|s| {
            if let Some(r) = s.mods.get_mut(id) {
                r.enabled = enabled;
            }
        })
    }

    /// Удаляет всё, что относится к программе: код, настройки и данные.
    pub fn remove(&mut self, id: &str) -> Result<()> {
        ensure!(valid_id(id), "Недопустимый id");
        for dir in [self.mod_dir(id), self.data_dir(id)] {
            remove_stubborn(&dir).context("Файлы заняты. Остановите программу и попробуйте снова")?;
        }
        if let Some(link) = self.settings.shortcuts.get(id) {
            let _ = fs::remove_file(link);
        }
        self.change(|s| {
            s.shortcuts.remove(id);
            s.mods.remove(id);
        })
    }
}

/// Windows отпускает файлы закрытой программы не сразу, а антивирус любит их придержать.
fn remove_stubborn(dir: &Path) -> std::io::Result<()> {
    for attempt in 0.. {
        match fs::remove_dir_all(dir) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(_) if attempt < 20 => std::thread::sleep(std::time::Duration::from_millis(250)),
            done => return done,
        }
    }
    unreachable!()
}
