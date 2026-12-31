//! Обновление самого Colert из выпусков на GitHub.

use anyhow::{ensure, Context, Result};
use semver::Version;
use serde::Deserialize;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

const ARCHIVE: &str = "Colert-windows.zip";
/// Установщик в выпуске и его копия рядом с установленной программой.
pub const INSTALLER: &str = "Colert-Setup.exe";
const MAX_ARCHIVE: u64 = 200 << 20;
const PROGRAM: &str = "colert.exe";

#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub version: Version,
    /// Описание выпуска.
    pub notes: String,
    url: String,
    sha256: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

/// Откуда берём выпуски. Папка на диске нужна, чтобы проверить обновление до публикации.
pub enum Channel {
    GitHub(String),
    Dir(PathBuf),
}

impl Channel {
    pub fn check(&self, current: &Version) -> Result<Option<Update>> {
        newest(&self.releases()?, current)
    }

    fn releases(&self) -> Result<Vec<u8>> {
        Ok(match self {
            Channel::GitHub(owner) => either(
                || crate::download::get(&format!("{}releases.json", mirror(owner)), 4 << 20),
                || crate::download::get(&format!("https://api.github.com/repos/{owner}/Colert/releases?per_page=20"), 4 << 20),
            )?,
            Channel::Dir(dir) => fs::read(dir.join("releases.json"))?,
        })
    }

    /// Скачивает установщик последнего выпуска, чтобы поставить программу заново.
    pub fn installer(&self, progress: &dyn Fn(&str)) -> Result<Vec<u8>> {
        progress("Скачиваю установщик");
        let releases: Vec<Release> = serde_json::from_slice(&self.releases()?).context("GitHub ответил непонятно")?;
        let found = releases.into_iter().filter(|r| !r.draft && !r.prerelease).filter_map(|r| {
            let asset = r.assets.into_iter().find(|a| a.name == INSTALLER)?;
            let sha256 = asset.digest?.strip_prefix("sha256:")?.to_lowercase();
            Some((Version::parse(r.tag_name.trim_start_matches('v')).ok()?, asset.browser_download_url, sha256))
        });
        let (_, url, sha256) = found.max_by(|a, b| a.0.cmp(&b.0)).context("В последнем выпуске нет установщика")?;
        let load = |url: &str| {
            let exe = crate::download::get(url, MAX_ARCHIVE)?;
            ensure!(exe.starts_with(b"MZ") && crate::sha256(&exe) == sha256, "Обновление загрузилось с ошибкой. Попробуйте ещё раз");
            Ok(exe)
        };
        match self {
            Channel::GitHub(owner) => either(|| load(&format!("{}{INSTALLER}", mirror(owner))), || load(&url)),
            Channel::Dir(dir) => Ok(fs::read(dir.join(INSTALLER))?),
        }
    }

    /// Скачивает новую программу. Файл, у которого не совпал хеш, не принимаем.
    pub fn download(&self, update: &Update, progress: &dyn Fn(&str)) -> Result<Vec<u8>> {
        progress("Скачиваю обновление");
        let zip = match self {
            Channel::GitHub(owner) => {
                let load = |url: &str| {
                    let zip = crate::download::get_with(url, MAX_ARCHIVE, |n| progress(&format!("Скачиваю обновление: {} МБ", n >> 20)))?;
                    ensure!(crate::sha256(&zip) == update.sha256, "Обновление загрузилось с ошибкой. Попробуйте ещё раз");
                    Ok(zip)
                };
                either(|| load(&format!("{}{ARCHIVE}", mirror(owner))), || load(&update.url))?
            }
            Channel::Dir(dir) => fs::read(dir.join(ARCHIVE))?,
        };
        ensure!(crate::sha256(&zip) == update.sha256, "Обновление загрузилось с ошибкой. Попробуйте ещё раз");
        extract(&zip)
    }
}

/// Копия последнего выпуска в ветке update. Лежит там же, откуда берётся каталог: этот адрес открывается и у тех,
/// у кого не открываются api.github.com и загрузки GitHub.
fn mirror(owner: &str) -> String {
    format!("https://raw.githubusercontent.com/{owner}/Colert/update/")
}

/// Пробует первый путь, а если не вышло, второй.
fn either<T>(first: impl FnOnce() -> Result<T>, second: impl FnOnce() -> Result<T>) -> Result<T> {
    first().or_else(|_| second())
}

fn newest(json: &[u8], current: &Version) -> Result<Option<Update>> {
    let releases: Vec<Release> = serde_json::from_slice(json).context("GitHub ответил непонятно")?;
    let found = releases.into_iter().filter(|r| !r.draft && !r.prerelease).filter_map(|r| {
        let version = Version::parse(r.tag_name.trim_start_matches('v')).ok()?;
        let asset = r.assets.into_iter().find(|a| a.name == ARCHIVE)?;
        let sha256 = asset.digest?.strip_prefix("sha256:")?.to_lowercase();
        (version > *current).then_some(Update { version, notes: r.body.unwrap_or_default(), url: asset.browser_download_url, sha256 })
    });
    Ok(found.max_by(|a, b| a.version.cmp(&b.version)))
}

fn extract(zip: &[u8]) -> Result<Vec<u8>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(zip)).context("Архив обновления повреждён")?;
    for i in 0..archive.len() {
        let file = archive.by_index(i)?;
        if file.name().replace('\\', "/").rsplit('/').next() == Some(PROGRAM) {
            let mut exe = Vec::new();
            file.take(MAX_ARCHIVE).read_to_end(&mut exe)?;
            ensure!(exe.starts_with(b"MZ"), "Архив обновления повреждён");
            return Ok(exe);
        }
    }
    anyhow::bail!("Архив обновления повреждён")
}

fn beside(exe: &Path, extension: &str) -> PathBuf {
    exe.with_extension(extension)
}

/// Ставит новую программу на место работающей. Windows не даёт перезаписать запущенный файл, но даёт переименовать.
pub fn replace(exe: &Path, new: &[u8]) -> Result<()> {
    let (fresh, old) = (beside(exe, "new"), beside(exe, "old"));
    let why = "Не удалось заменить файл программы. Переложите Colert в папку, куда можно записывать, или проверьте антивирус";
    let _ = fs::remove_file(&old);
    fs::write(&fresh, new).context(why)?;
    if let Err(e) = fs::rename(exe, &old) {
        let _ = fs::remove_file(&fresh);
        return Err(e).context(why);
    }
    if let Err(e) = fs::rename(&fresh, exe) {
        let _ = fs::rename(&old, exe);
        let _ = fs::remove_file(&fresh);
        return Err(e).context(why);
    }
    Ok(())
}

/// Убирает прежнюю программу после обновления.
pub fn sweep(exe: &Path) {
    let _ = fs::remove_file(beside(exe, "old"));
    let _ = fs::remove_file(beside(exe, "new"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn picks_newest_release_and_checks_hash() {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("Colert/colert.exe", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(b"MZ new").unwrap();
        let zip = zip.finish().unwrap().into_inner();
        let release = |tag: &str, extra: &str, digest: &str| {
            format!("{{\"tag_name\":\"{tag}\",\"body\":\"text\"{extra},\"assets\":[{{\"name\":\"{ARCHIVE}\",\"browser_download_url\":\"https://x\",\"digest\":\"{digest}\"}}]}}")
        };
        let good = format!("sha256:{}", crate::sha256(&zip));
        let json = format!(
            "[{},{},{},{},{{\"tag_name\":\"v0.9.0\",\"body\":null,\"assets\":[]}}]",
            release("v0.4.0", "", &good),
            release("v0.5.0", ",\"draft\":true", &good),
            release("v0.6.0", ",\"prerelease\":true", &good),
            release("v0.3.5", "", &good)
        );
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("releases.json"), &json).unwrap();
        fs::write(dir.path().join(ARCHIVE), &zip).unwrap();
        let channel = Channel::Dir(dir.path().into());
        let found = channel.check(&Version::new(0, 3, 0)).unwrap().unwrap();
        assert_eq!(found.version, Version::new(0, 4, 0));
        assert_eq!(channel.check(&Version::new(0, 4, 0)).unwrap(), None);
        assert_eq!(either(|| anyhow::bail!("one"), || Ok(1)).unwrap(), 1);
        assert_eq!(either::<()>(|| anyhow::bail!("one"), || anyhow::bail!("two")).unwrap_err().to_string(), "two");
        assert_eq!(newest(b"[]", &Version::new(0, 3, 0)).unwrap(), None);

        let exe = dir.path().join("colert.exe");
        fs::write(&exe, "MZ old").unwrap();
        replace(&exe, &channel.download(&found, &|_| {}).unwrap()).unwrap();
        assert_eq!((fs::read(&exe).unwrap(), fs::read(dir.path().join("colert.old")).unwrap()), (b"MZ new".to_vec(), b"MZ old".to_vec()));
        sweep(&exe);
        assert!(!dir.path().join("colert.old").exists());
        assert!(channel.download(&Update { sha256: "0".into(), ..found }, &|_| {}).is_err());
    }
}
