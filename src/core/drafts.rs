//! Черновики режима разработчика: файлы `.cpp`, которые видит только их автор.

use crate::source::{valid_id, Kind};
use anyhow::{ensure, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

pub struct Drafts {
    dir: PathBuf,
}

const PLUGIN: &str = include_str!("../sdk/templates/plugin.cpp");
const UTILITY: &str = include_str!("../sdk/templates/utility.cpp");
const PLUGIN_EN: &str = include_str!("../sdk/templates/plugin.en.cpp");
const UTILITY_EN: &str = include_str!("../sdk/templates/utility.en.cpp");

impl Drafts {
    pub fn new(home: &Path) -> Self {
        Self { dir: home.join("drafts") }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.cpp"))
    }

    pub fn list(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.strip_suffix(".cpp").map(str::to_owned))
            .collect();
        names.sort();
        names
    }

    pub fn read(&self, name: &str) -> Result<String> {
        fs::read_to_string(self.path(name)).with_context(|| format!("Не удалось прочитать {name}.cpp"))
    }

    pub fn write(&self, name: &str, text: &str) -> Result<()> {
        let temp = self.dir.join(format!("{name}.tmp"));
        fs::write(&temp, text)?;
        fs::rename(temp, self.path(name)).with_context(|| format!("Не удалось сохранить {name}.cpp"))
    }

    pub fn create(&self, id: &str, kind: Kind, english: bool) -> Result<()> {
        ensure!(valid_id(id), "Для имени файла подойдут a-z, 0-9 и дефис, от 2 до 64 символов");
        ensure!(!self.path(id).exists(), "Файл с таким именем уже есть");
        fs::create_dir_all(&self.dir)?;
        let template = match (kind, english) {
            (Kind::Plugin, false) => PLUGIN,
            (Kind::Utility, false) => UTILITY,
            (Kind::Plugin, true) => PLUGIN_EN,
            (Kind::Utility, true) => UTILITY_EN,
        };
        self.write(id, &template.replace("MOD_ID", id))
    }

    pub fn delete(&self, name: &str) -> Result<()> {
        fs::remove_file(self.path(name)).with_context(|| format!("Не удалось удалить {name}.cpp"))
    }
}
