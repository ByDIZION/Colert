//! Ярлыки и полное удаление Colert.
//!
//! Ставит программу обычный установщик (`setup/colert.iss`), он же убирает её файлы. А остановить плагины,
//! вернуть Windows прежний вид и стереть их данные может только сам Colert.

use crate::i18n::t;
use crate::win::{self, wide};
use colert_core::store;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::Duration;
use windows_sys::core::GUID;
use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::Shell::{FOLDERID_Desktop, SHGetKnownFolderPath};

pub const FLAG: &str = "--uninstall";
/// Из списка программ Windows: показать вопрос, удалить или поставить заново.
pub const LEAVE: &str = "--leave";
/// Ярлык утилиты: `--open id`.
pub const OPEN: &str = "--open";
/// Подтверждение уже получено в самом Colert.
const YES: &str = "--yes";
/// Без единого окна, так удаляет установщик.
const QUIET: &str = "--quiet";
/// Раздел, который создаёт Inno Setup. Номер тот же, что в `setup/colert.iss`.
const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{7C0E1E27-5C1D-4B52-9C0B-C01E27D1210A}_is1";

/// Программа удаления, которую оставил установщик. Если её нет, Colert работает прямо из файла.
fn remover() -> Option<PathBuf> {
    let path = std::env::current_exe().ok()?.with_file_name("unins000.exe");
    path.exists().then_some(path)
}

/// После обновления в списке программ Windows должна стоять новая версия, а ярлыки вести к этой программе.
pub fn refresh(home: &Path) {
    if remover().is_some() {
        let value = wide(env!("CARGO_PKG_VERSION"));
        write("DisplayVersion", REG_SZ, value.as_ptr().cast(), value.len() * 2);
        if let Ok(exe) = std::env::current_exe() {
            let value = wide(&format!("\"{}\" {LEAVE}", exe.display()));
            write("UninstallString", REG_SZ, value.as_ptr().cast(), value.len() * 2);
        }
    }
    for (id, link) in store::peek(home).shortcuts {
        if link.exists() {
            let _ = save_shortcut(home, &id, &link);
        }
    }
}

/// Можно ли поставить заново: да, если программу ставил установщик.
pub fn installed() -> bool {
    remover().is_some()
}

/// Запускает полное удаление. Подтверждение уже получено.
pub fn leave() -> std::io::Result<()> {
    match remover() {
        Some(remover) => spawn(&remover, &["/SILENT"]),
        // Отдельная копия дождётся, пока эта всё остановит и закроется.
        None => spawn(&std::env::current_exe()?, &[FLAG, YES]),
    }
}

/// Ставит программу заново. Установщик сам закроет Colert, заменит файлы и запустит его снова.
pub fn reinstall(installer: &Path) -> std::io::Result<()> {
    spawn(installer, &["/SILENT", "/REINSTALL"])
}

fn spawn(program: &Path, args: &[&str]) -> std::io::Result<()> {
    std::process::Command::new(program).args(args).current_dir(std::env::temp_dir()).spawn().map(drop)
}

fn write(name: &str, kind: u32, data: *const c_void, size: usize) {
    // SAFETY: data указывает на size байт, строка заканчивается нулём.
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(KEY).as_ptr(), wide(name).as_ptr(), kind, data, size as u32) };
}

fn desktop() -> Option<PathBuf> {
    // SAFETY: Windows отдаёт строку с нулём на конце, её освобождаем сами.
    unsafe {
        let mut path = null_mut();
        let code = SHGetKnownFolderPath(&FOLDERID_Desktop, 0, null_mut(), &mut path);
        let text = (code >= 0 && !path.is_null()).then(|| {
            let length = (0..).take_while(|&i| *path.add(i) != 0).count();
            String::from_utf16_lossy(std::slice::from_raw_parts(path, length))
        });
        CoTaskMemFree(path.cast());
        text.map(PathBuf::from)
    }
}

/// Кладёт на рабочий стол ярлык утилиты и возвращает его путь.
pub fn add_shortcut(home: &Path, id: &str, name: &str) -> Result<PathBuf, String> {
    let desktop = desktop().ok_or("Не найден рабочий стол")?;
    let name: String = name.chars().map(|c| if ['\\', '/', ':', '*', '?', '"', '<', '>', '|'].contains(&c) { ' ' } else { c }).collect();
    let name = name.trim().trim_end_matches('.');
    let mut link = desktop.join(format!("{name}.lnk"));
    if link.exists() {
        link = desktop.join(format!("{name} (Colert).lnk"));
    }
    save_shortcut(home, id, &link)?;
    Ok(link)
}

fn save_shortcut(home: &Path, id: &str, link: &Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let icon = home.join("shortcuts").join(format!("{id}.ico"));
    let made = std::fs::read(home.join("installed").join(id).join("icon.png")).ok().and_then(|png| ico(&png));
    if let Some(bytes) = made {
        let _ = std::fs::create_dir_all(home.join("shortcuts")).and_then(|()| std::fs::write(&icon, bytes));
    }
    create_shortcut(link, &exe, &format!("{OPEN} {id}"), if icon.exists() { &icon } else { &exe })
}

/// Значок Windows из картинки: внутри те же PNG разных размеров.
fn ico(png: &[u8]) -> Option<Vec<u8>> {
    let picture = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?;
    let sizes = [256u32, 64, 48, 32, 16];
    let mut head = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut body = Vec::new();
    for size in sizes {
        let mut one = std::io::Cursor::new(Vec::new());
        picture.resize_exact(size, size, image::imageops::FilterType::Lanczos3).into_rgba8().write_to(&mut one, image::ImageFormat::Png).ok()?;
        let one = one.into_inner();
        head.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]); // 256 записывается нулём
        head.extend((one.len() as u32).to_le_bytes());
        head.extend((6 + 16 * sizes.len() as u32 + body.len() as u32).to_le_bytes());
        body.extend(one);
    }
    head.extend(body);
    Some(head)
}

/// Ярлык делает сама Windows через IShellLink: так он работает с любыми именами папок.
fn create_shortcut(link: &Path, exe: &Path, args: &str, icon: &Path) -> Result<(), String> {
    const SHELL_LINK: GUID = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
    const ISHELL_LINK: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
    const IPERSIST_FILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);
    type Query = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32;
    type Release = unsafe extern "system" fn(*mut c_void) -> u32;
    type SetText = unsafe extern "system" fn(*mut c_void, *const u16) -> i32;
    type SetIcon = unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32;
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
            slot::<SetText>(shell, 11)(shell, wide(args).as_ptr());
            slot::<SetIcon>(shell, 17)(shell, wide(&icon.to_string_lossy()).as_ptr(), 0);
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
        for link in store::peek(home).shortcuts.values() {
            let _ = std::fs::remove_file(link);
        }
        for dir in [home.to_owned(), std::env::temp_dir().join("Colert")] {
            if !erase(&dir) {
                failed.push(t(&format!("Не удалось удалить папку {}", dir.display())));
            }
        }
    }
    if !failed.is_empty() {
        say(failed.join("\n"), rfd::MessageLevel::Warning);
        return 2;
    }
    say(t("Colert удалён, Windows такая же, как до него. Осталось удалить сам файл colert.exe."), rfd::MessageLevel::Info);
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
