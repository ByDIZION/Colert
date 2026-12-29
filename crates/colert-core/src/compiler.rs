//! Компилятор C++. Это Zig (внутри него clang), Colert скачивает его один раз при первой сборке.

use crate::source::Mod;
use anyhow::{bail, ensure, Context, Result};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

const VERSION: &str = "0.17.1";

/// Официальная сборка Zig на PyPI. Хеш зашит, поэтому подменить файл нельзя.
#[cfg(not(target_os = "linux"))]
const ARCHIVE: (&str, &str) = (
    "https://files.pythonhosted.org/packages/c8/6c/2013114fa780f0cf490cdc98bdd5bf7dce706a5dbd86e50ec4132cf7d4b1/ziglang-0.17.1-py3-none-win_amd64.whl",
    "69c3dfc3aff6a297ec4017aa904782c0e450eb988982d7f675d83edce27526fb",
);
#[cfg(target_os = "linux")]
const ARCHIVE: (&str, &str) = (
    "https://files.pythonhosted.org/packages/59/e3/2a34676370a11c36b7cd04ffb2439c1089c0530cf4b01408c77cf7f8d9c3/ziglang-0.17.1-py3-none-manylinux_2_12_x86_64.manylinux2010_x86_64.musllinux_1_1_x86_64.whl",
    "ea6cc5d87b033cf0aedfbc8f9549a908cae6c50ac31f1698188fa48a74524b54",
);
const ARCHIVE_SIZE: u64 = 102 << 20;

const API: &[(&str, &str)] = &[
    ("colert_api.h", include_str!("../../../runtime/colert_api.h")),
    ("eventtoken.h", include_str!("../../../runtime/eventtoken.h")),
    ("windows.system.power.h", include_str!("../../../runtime/windows.system.power.h")),
    ("windows.devices.power.h", include_str!("../../../runtime/windows.devices.power.h")),
    ("windows.gaming.input.h", include_str!("../../../runtime/windows.gaming.input.h")),
];

pub struct Compiler {
    root: PathBuf,
    install: Mutex<()>,
}

/// Сборка не удалась из-за ошибки в коде. Внутри вывод компилятора.
#[derive(Debug)]
pub struct CodeError(pub String);

impl std::fmt::Display for CodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let first = self.0.lines().find(|l| l.contains("error")).unwrap_or("неизвестная ошибка");
        write!(f, "Код не скомпилировался. {first}")
    }
}

impl std::error::Error for CodeError {}

impl Compiler {
    pub fn new(home: &Path) -> Self {
        Self { root: home.join("compiler"), install: Mutex::new(()) }
    }

    /// Освобождает место. При следующей установке компилятор скачается снова.
    pub fn remove(&self) -> Result<()> {
        let _guard = self.install.lock().unwrap_or_else(|e| e.into_inner());
        if self.root.exists() {
            fs::remove_dir_all(&self.root).context("Компилятор сейчас занят. Дождитесь конца установки")?;
        }
        Ok(())
    }

    fn zig(&self) -> PathBuf {
        let name = if cfg!(windows) { "zig.exe" } else { "zig" };
        self.root.join(format!("zig-{VERSION}")).join(name)
    }

    /// Скачивает компилятор, если его ещё нет.
    fn prepare(&self, progress: &dyn Fn(&str)) -> Result<PathBuf> {
        let _guard = self.install.lock().unwrap_or_else(|e| e.into_inner());
        let zig = self.zig();
        if !zig.exists() {
            progress("Скачиваю компилятор (один раз)");
            let bytes = crate::download::get_with(ARCHIVE.0, ARCHIVE_SIZE, |n| {
                progress(&format!("Скачиваю компилятор (один раз): {} из 97 МБ", n >> 20));
            })
            .context("Не удалось скачать компилятор")?;
            ensure!(crate::sha256(&bytes) == ARCHIVE.1, "Компилятор загрузился с ошибкой. Попробуйте ещё раз");
            let temp = self.root.join("unpacking");
            if temp.exists() {
                fs::remove_dir_all(&temp)?;
            }
            unpack(&bytes, &temp, progress).context("Не удалось распаковать компилятор")?;
            fs::rename(&temp, zig.parent().unwrap())?;
            // Компилятор прежней версии больше не нужен.
            for entry in fs::read_dir(&self.root)?.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with("zig-") && entry.path() != zig.parent().unwrap() {
                    let _ = fs::remove_dir_all(entry.path());
                }
            }
        }
        let include = self.root.join("include");
        fs::create_dir_all(&include)?;
        for (name, text) in API {
            let path = include.join(name);
            if fs::read_to_string(&path).ok().as_deref() != Some(text) {
                fs::write(path, text)?;
            }
        }
        Ok(zig)
    }

    /// Собирает код в папке `dir`: там появятся `main.cpp` и `main.dll`. Возвращает предупреждения.
    pub fn build(&self, m: &Mod, dir: &Path, progress: &dyn Fn(&str)) -> Result<String> {
        let zig = self.prepare(progress)?;
        let first = !self.root.join("cache").exists();
        progress(if first || m.text.len() > 1 << 20 { "Компилирую, это может занять несколько минут" } else { "Компилирую" });
        fs::create_dir_all(dir)?;
        fs::write(dir.join("main.cpp"), m.text.as_bytes())?;
        let cache = self.root.join("cache");
        let mut command = Command::new(zig);
        command
            .current_dir(dir)
            .env("ZIG_GLOBAL_CACHE_DIR", &cache)
            .env("ZIG_LOCAL_CACHE_DIR", &cache)
            .args(["c++", "-shared", "-target", "x86_64-windows-gnu", "-std=c++23", "-O2", "-s"])
            .args(["-fno-sanitize=all", "-fno-color-diagnostics", "-Wno-deprecated-enum-enum-conversion", "-Wno-#warnings"])
            .args(["-DUNICODE", "-D_UNICODE", "-DWINVER=0x0A00", "-D_WIN32_IE=0x0A00"])
            .args(["-DNTDDI_VERSION=0x0A000008", "-D__USE_MINGW_ANSI_STDIO=0"])
            .arg("-I")
            .arg(self.root.join("include"))
            .args(["-include", "colert_api.h", "main.cpp", "-o", "main.dll", "-luser32", "-lgdi32", "-lshell32", "-lole32"])
            .stdin(Stdio::null());
        for lib in &m.header.libs {
            command.arg(format!("-l{lib}"));
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let output = command.output().context("Не удалось запустить компилятор. Возможно, его заблокировал антивирус")?;
        let log = String::from_utf8_lossy(&output.stderr).replace('\r', "");
        if !output.status.success() || !dir.join("main.dll").exists() {
            bail!(CodeError(log));
        }
        Ok(log)
    }
}

/// Библиотеки для других систем. Нам нужна только Windows, а без них распаковка заметно быстрее.
fn needed(path: &str) -> bool {
    let Some(libc) = path.strip_prefix("lib/libc/") else {
        return path == "zig" || path == "zig.exe" || (path.starts_with("lib/") && !path.starts_with("lib/docs/"));
    };
    match libc.strip_prefix("include/") {
        Some(include) => include.starts_with("any-windows-any/"),
        None => libc.starts_with("mingw/") || !libc.contains('/'),
    }
}

fn unpack(bytes: &[u8], dir: &Path, progress: &dyn Fn(&str)) -> Result<()> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    let count = zip.len();
    for i in 0..count {
        if i % 500 == 0 {
            progress(&format!("Распаковываю компилятор: {}%", i * 100 / count));
        }
        let mut file = zip.by_index(i)?;
        let Some(path) = file.enclosed_name() else { continue };
        let Ok(path) = path.strip_prefix("ziglang") else { continue };
        if file.is_dir() || !needed(&path.to_string_lossy().replace('\\', "/")) {
            continue;
        }
        let target = dir.join(path);
        fs::create_dir_all(target.parent().unwrap())?;
        std::io::copy(&mut file, &mut fs::File::create(&target)?)?;
        #[cfg(unix)]
        if path.as_os_str() == "zig" {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&target, fs::Permissions::from_mode(0o755))?;
        }
    }
    Ok(())
}
