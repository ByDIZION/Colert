//! Установка и полное удаление Colert.
//!
//! Отдельного установщика нет: colert.exe сам переезжает в папку программ и сам за собой убирает. Права
//! администратора не нужны, всё лежит у пользователя.

use crate::i18n::t;
use crate::win::{self, wide};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::Duration;
use windows_sys::core::GUID;
use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::Registry::*;

pub const FLAG: &str = "--uninstall";
/// Подтверждение уже получено в самом Colert.
pub const YES: &str = "--yes";
/// Без единого окна, так удаляют программы winget и администраторы.
pub const QUIET: &str = "--quiet";
const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Colert";

fn folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs").join("Colert"))
}

fn shortcut() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\Start Menu\Programs\Colert.lnk"))
}

fn same(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// Работает ли сейчас именно установленная программа.
pub fn installed() -> bool {
    let (Ok(exe), Some(folder)) = (std::env::current_exe(), folder()) else { return false };
    exe.parent().is_some_and(|dir| same(dir, &folder))
}

/// Копирует программу на место и прописывает её в Windows. Возвращает путь к новой копии.
pub fn install() -> Result<PathBuf, String> {
    let folder = folder().ok_or("Не найдена папка пользователя")?;
    let to = folder.join("colert.exe");
    let from = std::env::current_exe().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&folder).and_then(|()| std::fs::copy(&from, &to)).map_err(|e| format!("Не удалось скопировать программу: {e}"))?;
    if let Some(link) = shortcut() {
        create_shortcut(&link, &to)?;
    }
    register(&to)?;
    if win::autostart() {
        win::set_autostart_for(&to)?;
    }
    Ok(to)
}

/// После обновления в списке программ Windows должна стоять новая версия.
pub fn refresh() {
    if installed() {
        if let Ok(exe) = std::env::current_exe() {
            let _ = register(&exe);
        }
    }
}

fn register(exe: &Path) -> Result<(), String> {
    let quoted = format!("\"{}\"", exe.display());
    let folder = exe.parent().unwrap_or(exe).display().to_string();
    for (name, value) in [
        ("DisplayName", "Colert".to_owned()),
        ("DisplayVersion", env!("CARGO_PKG_VERSION").to_owned()),
        ("Publisher", "ByDIZION".to_owned()),
        ("DisplayIcon", exe.display().to_string()),
        ("InstallLocation", folder),
        ("URLInfoAbout", "https://github.com/ByDIZION/Colert".to_owned()),
        ("UninstallString", format!("{quoted} {FLAG}")),
        ("QuietUninstallString", format!("{quoted} {FLAG} {QUIET}")),
    ] {
        let value = wide(&value);
        write(name, REG_SZ, value.as_ptr().cast(), value.len() * 2)?;
    }
    let size = std::fs::metadata(exe).map_or(0, |m| (m.len() / 1024) as u32);
    for (name, value) in [("NoModify", 1u32), ("NoRepair", 1), ("EstimatedSize", size)] {
        write(name, REG_DWORD, (&raw const value).cast(), 4)?;
    }
    Ok(())
}

fn write(name: &str, kind: u32, data: *const c_void, size: usize) -> Result<(), String> {
    // SAFETY: data указывает на size байт, строки заканчиваются нулём.
    match unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(KEY).as_ptr(), wide(name).as_ptr(), kind, data, size as u32) } {
        0 => Ok(()),
        code => Err(format!("Не удалось записать программу в реестр (код {code})")),
    }
}

/// Ярлык в меню «Пуск». Делает сама Windows через IShellLink: так он работает с любыми именами папок.
fn create_shortcut(link: &Path, exe: &Path) -> Result<(), String> {
    const SHELL_LINK: GUID = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
    const ISHELL_LINK: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
    const IPERSIST_FILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);
    type Query = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32;
    type Release = unsafe extern "system" fn(*mut c_void) -> u32;
    type SetText = unsafe extern "system" fn(*mut c_void, *const u16) -> i32;
    type Save = unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32;
    // SAFETY: номера функций взяты из shobjidl_core.h и objidl.h, объекты освобождаются здесь же.
    unsafe {
        unsafe fn slot<T: Copy>(object: *mut c_void, number: usize) -> T {
            let table = *(object as *const *const *const c_void);
            std::mem::transmute_copy(&*table.add(number))
        }
        let started = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) >= 0;
        let mut shell = null_mut();
        let mut code = CoCreateInstance(&SHELL_LINK, null_mut(), CLSCTX_INPROC_SERVER, &ISHELL_LINK, &mut shell);
        if code >= 0 {
            slot::<SetText>(shell, 20)(shell, wide(&exe.to_string_lossy()).as_ptr());
            slot::<SetText>(shell, 9)(shell, wide(&exe.parent().unwrap_or(exe).to_string_lossy()).as_ptr());
            let mut file = null_mut();
            code = slot::<Query>(shell, 0)(shell, &IPERSIST_FILE, &mut file);
            if code >= 0 {
                code = slot::<Save>(file, 6)(file, wide(&link.to_string_lossy()).as_ptr(), 1);
                slot::<Release>(file, 2)(file);
            }
            slot::<Release>(shell, 2)(shell);
        }
        if started {
            CoUninitialize();
        }
        if code < 0 { Err(format!("Не удалось создать ярлык (код {code:#x})")) } else { Ok(()) }
    }
}

/// Стирает всё. `home` это папка с плагинами, их настройками и компилятором.
pub fn uninstall(home: &Path, args: &[std::ffi::OsString]) -> i32 {
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let (quiet, sure) = (has(QUIET), has(YES) || has(QUIET));
    let say = |text: String, level| {
        if !quiet {
            rfd::MessageDialog::new().set_title("Colert").set_description(text).set_level(level).show();
        }
    };
    if !sure {
        let answer = rfd::MessageDialog::new()
            .set_title("Colert")
            .set_description(format!(
                "{}\n\n{}",
                t("Удалить Colert?"),
                t("Плагины остановятся и вернут Windows прежний вид. Сотрутся все плагины, утилиты, их настройки и данные.")
            ))
            .set_level(rfd::MessageLevel::Warning)
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if answer != rfd::MessageDialogResult::Yes {
            return 1;
        }
    }
    // Плагины возвращают всё как было, только если остановить их, поэтому сначала Colert закрывается сам.
    let mut failed = Vec::new();
    if !win::close_running() {
        failed.push(t("Colert не закрылся. Закройте его в трее и повторите"));
    } else {
        let _ = win::set_autostart(false);
        if let Some(link) = shortcut() {
            let _ = std::fs::remove_file(link);
        }
        for dir in [home.to_owned(), std::env::temp_dir().join("Colert")] {
            if !erase(&dir) {
                failed.push(t(&format!("Не удалось удалить папку {}", dir.display())));
            }
        }
        // SAFETY: строка заканчивается нулём. Удаляется только наш раздел.
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(KEY).as_ptr()) };
    }
    if !failed.is_empty() {
        say(failed.join("\n"), rfd::MessageLevel::Warning);
        return 2;
    }
    if installed() {
        say(t("Colert удалён, Windows такая же, как до него."), rfd::MessageLevel::Info);
        erase_program();
    } else {
        say(t("Colert удалён, Windows такая же, как до него. Осталось удалить сам файл colert.exe."), rfd::MessageLevel::Info);
    }
    0
}

/// Файлы закрытых программ Windows отпускает не сразу.
fn erase(dir: &Path) -> bool {
    for _ in 0..40 {
        match std::fs::remove_dir_all(dir) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return true,
            Ok(()) => return true,
            Err(_) => std::thread::sleep(Duration::from_millis(250)),
        }
    }
    false
}

/// Работающая программа не может стереть свой файл. Это делает командная строка, когда программа закроется.
fn erase_program() {
    use std::os::windows::process::CommandExt;
    let Some(folder) = folder() else { return };
    let command = format!("/d /c for /l %i in (1,1,30) do if exist \"{0}\" (rmdir /s /q \"{0}\" 2>nul & ping -n 2 127.0.0.1 >nul)", folder.display());
    let _ = std::process::Command::new("cmd.exe")
        .raw_arg(command)
        .current_dir(std::env::temp_dir())
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn();
}
