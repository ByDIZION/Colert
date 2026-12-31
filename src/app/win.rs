//! То, чего нет в кроссплатформенных библиотеках: трей, автозапуск, один экземпляр, загрузка модов.

use crate::i18n::t;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;
use windows_sys::core::PCWSTR;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentThreadId, OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub enum TrayEvent {
    Open,
    /// Ярлык утилиты на рабочем столе.
    Launch(String),
    /// Удаление из списка программ Windows.
    Leave,
    Quit,
}

const WM_TRAY: u32 = WM_APP + 1;
const WM_SHOW: u32 = WM_APP + 2;
const WM_LEAVE: u32 = WM_APP + 3;
const WM_ASK_LEAVE: u32 = WM_APP + 4;
const CMD_OPEN: usize = 1;
const CMD_QUIT: usize = 2;
/// Метка в WM_COPYDATA: внутри id утилиты.
const LAUNCH: usize = 0xC01E;
const TRAY_CLASS: &str = "ColertTray";

static HANDLER: OnceLock<Box<dyn Fn(TrayEvent) + Send + Sync>> = OnceLock::new();
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Возвращает false, если Colert уже работает. Тогда передаёт ему просьбу.
pub fn claim_single_instance(ask: Option<TrayEvent>) -> bool {
    unsafe {
        // Дескриптор живёт до конца процесса.
        CreateMutexW(null(), 0, wide("Local\\Colert").as_ptr());
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return true;
        }
        if let Some(ask) = ask {
            // Окно в трее появляется через миг после запуска.
            let mut window = null_mut();
            for _ in 0..50 {
                window = FindWindowW(wide(TRAY_CLASS).as_ptr(), null());
                if !window.is_null() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            if !window.is_null() {
                let mut pid = 0;
                GetWindowThreadProcessId(window, &mut pid);
                AllowSetForegroundWindow(pid);
                match ask {
                    TrayEvent::Launch(id) => {
                        let data = COPYDATASTRUCT { dwData: LAUNCH, cbData: id.len() as u32, lpData: id.as_ptr() as *mut _ };
                        SendMessageTimeoutW(window, WM_COPYDATA, 0, &raw const data as LPARAM, SMTO_ABORTIFHUNG, 5000, null_mut());
                    }
                    TrayEvent::Leave => drop(PostMessageW(window, WM_ASK_LEAVE, 0, 0)),
                    _ => drop(PostMessageW(window, WM_SHOW, 0, 0)),
                }
            }
        }
        false
    }
}

pub fn thread_id() -> u32 {
    unsafe { GetCurrentThreadId() }
}

pub fn wake(thread: u32) {
    unsafe { PostThreadMessageW(thread, WM_NULL, 0, 0) };
}

/// Ждёт события и всё это время отвечает Windows: у потока остаются скрытые окна, и если бы они молчали,
/// другие программы замирали бы на каждом сообщении для всех окон.
pub fn wait<T>(events: &std::sync::mpsc::Receiver<T>) -> Option<T> {
    loop {
        match events.try_recv() {
            Ok(event) => return Some(event),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => return None,
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
        unsafe {
            let mut message: MSG = std::mem::zeroed();
            if GetMessageW(&mut message, null_mut(), 0, 0) <= 0 {
                return None;
            }
            DispatchMessageW(&message);
        }
    }
}

/// Просит работающий Colert закрыться и ждёт. false, если он не послушался.
pub fn close_running() -> bool {
    unsafe {
        let window = FindWindowW(wide(TRAY_CLASS).as_ptr(), null());
        if window.is_null() {
            return true;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(window, &mut pid);
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        PostMessageW(window, WM_LEAVE, 0, 0);
        if process.is_null() {
            return false;
        }
        let closed = WaitForSingleObject(process, 60_000) == WAIT_OBJECT_0;
        CloseHandle(process);
        closed
    }
}

/// Ждёт, пока закроется прежняя версия после обновления.
pub fn wait_for_exit(pid: u32) {
    unsafe {
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !process.is_null() {
            WaitForSingleObject(process, 30_000);
            CloseHandle(process);
        }
    }
}

pub fn let_foreground(pid: u32) {
    unsafe { AllowSetForegroundWindow(pid) };
}

/// Поднимает окно Colert поверх остальных.
pub fn focus_window(title: &str) {
    unsafe {
        let window = FindWindowW(null(), wide(title).as_ptr());
        if !window.is_null() {
            if IsIconic(window) != 0 {
                ShowWindow(window, SW_RESTORE);
            }
            SetForegroundWindow(window);
        }
    }
}

pub fn start_tray(handler: impl Fn(TrayEvent) + Send + Sync + 'static) {
    let _ = HANDLER.set(Box::new(handler));
    std::thread::spawn(|| unsafe { tray_thread() });
}

unsafe fn tray_thread() {
    let instance = GetModuleHandleW(null());
    let class_name = wide(TRAY_CLASS);
    TASKBAR_CREATED.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Ordering::Relaxed);
    let class = WNDCLASSW {
        style: 0,
        lpfnWndProc: Some(tray_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: null_mut(),
        hCursor: null_mut(),
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: class_name.as_ptr(),
    };
    RegisterClassW(&class);
    // Обычное скрытое окно, а не message-only: иначе не придёт TaskbarCreated.
    let window = CreateWindowExW(
        0, class_name.as_ptr(), class_name.as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), instance, null(),
    );
    if window.is_null() {
        return;
    }
    add_icon(window);
    let mut message: MSG = std::mem::zeroed();
    while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
        TranslateMessage(&message);
        DispatchMessageW(&message);
    }
}

unsafe fn icon_data(window: HWND) -> NOTIFYICONDATAW {
    let mut data: NOTIFYICONDATAW = std::mem::zeroed();
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = window;
    data.uID = 0xC01E; // не 1: моды тоже работают в colert.exe, а Windows помнит значки по файлу и номеру
    data
}

unsafe fn add_icon(window: HWND) {
    let mut data = icon_data(window);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    data.uCallbackMessage = WM_TRAY;
    data.hIcon = LoadIconW(GetModuleHandleW(null()), 1 as PCWSTR);
    for (to, from) in data.szTip.iter_mut().zip(wide("Colert")) {
        *to = from;
    }
    Shell_NotifyIconW(NIM_ADD, &data);
}

unsafe fn show_menu(window: HWND) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    AppendMenuW(menu, MF_STRING, CMD_OPEN, wide(&t("Открыть Colert")).as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, CMD_QUIT, wide(&t("Выход")).as_ptr());
    let mut at = POINT { x: 0, y: 0 };
    GetCursorPos(&mut at);
    // Без этого меню не закроется по щелчку мимо него.
    SetForegroundWindow(window);
    TrackPopupMenu(menu, TPM_RIGHTBUTTON, at.x, at.y, 0, window, null());
    PostMessageW(window, WM_NULL, 0, 0);
    DestroyMenu(menu);
}

unsafe extern "system" fn tray_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let send = |event| {
        if let Some(handler) = HANDLER.get() {
            handler(event);
        }
    };
    match message {
        WM_TRAY => match l as u32 {
            WM_LBUTTONUP => send(TrayEvent::Open),
            WM_RBUTTONUP => show_menu(window),
            _ => {}
        },
        WM_SHOW => send(TrayEvent::Open),
        WM_ASK_LEAVE => send(TrayEvent::Leave),
        WM_COPYDATA => {
            let data = &*(l as *const COPYDATASTRUCT);
            if data.dwData != LAUNCH || data.cbData > 200 || data.lpData.is_null() {
                return 0;
            }
            let id = std::slice::from_raw_parts(data.lpData.cast::<u8>(), data.cbData as usize);
            send(TrayEvent::Launch(String::from_utf8_lossy(id).into_owned()));
            return 1;
        }
        WM_LEAVE => {
            Shell_NotifyIconW(NIM_DELETE, &icon_data(window));
            send(TrayEvent::Quit);
        }
        WM_COMMAND => match w & 0xffff {
            CMD_OPEN => send(TrayEvent::Open),
            CMD_QUIT => {
                Shell_NotifyIconW(NIM_DELETE, &icon_data(window));
                send(TrayEvent::Quit);
            }
            _ => {}
        },
        m if m != 0 && m == TASKBAR_CREATED.load(Ordering::Relaxed) => add_icon(window), // Проводник перезапустился
        _ => return DefWindowProcW(window, message, w, l),
    }
    0
}

/// Ждёт, пока плагин заберёт свои настройки из окна: вместе с окном Windows стёрла бы и их.
pub fn wait_undocked(window: isize) {
    let (class, end) = (wide(crate::dock::CLASS), std::time::Instant::now() + std::time::Duration::from_secs(2));
    unsafe {
        while !FindWindowExW(window as HWND, null_mut(), class.as_ptr(), null()).is_null() && std::time::Instant::now() < end {
            // Плагин в это время обращается к нашему окну, и ему надо отвечать.
            let mut message: MSG = std::mem::zeroed();
            PeekMessageW(&mut message, null_mut(), 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn autostart() -> bool {
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), wide("Colert").as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(),
            null_mut(),
        ) == ERROR_SUCCESS
    }
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    write_autostart(on.then_some(&exe))
}

fn write_autostart(exe: Option<&std::path::Path>) -> Result<(), String> {
    let (key, name) = (wide(RUN_KEY), wide("Colert"));
    let code = unsafe {
        if let Some(exe) = exe {
            let command = wide(&format!("\"{}\" --background", exe.display()));
            let size = (command.len() * 2) as u32;
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, command.as_ptr().cast(), size)
        } else {
            match RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) {
                ERROR_FILE_NOT_FOUND => ERROR_SUCCESS,
                code => code,
            }
        }
    };
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("Не удалось изменить автозапуск (код {code})"))
    }
}

/// Процесс мода: загружает его библиотеку и ждёт команды остановиться.
/// Возвращает код выхода. Ошибки пишет в stderr, оттуда они попадают в консоль Colert.
pub fn run_mod(dll: &std::path::Path) -> i32 {
    use std::io::BufRead;
    use std::os::raw::c_int;
    let path: Vec<u16> = dll.to_string_lossy().encode_utf16().chain([0]).collect();
    unsafe {
        let library = LoadLibraryW(path.as_ptr());
        if library.is_null() {
            eprintln!("{}", t(&format!("Не удалось загрузить код (ошибка {}). Возможно, файл заблокировал антивирус", GetLastError())));
            return 2;
        }
        let find = |name: &[u8]| GetProcAddress(library, name.as_ptr());
        let (Some(init), Some(uninit)) = (find(b"ColertStart\0"), find(b"ColertStop\0")) else {
            eprintln!("{}", t(&format!("В коде нет функций ColertStart и ColertStop")));
            return 2;
        };
        let init: unsafe extern "C" fn() -> c_int = std::mem::transmute(init);
        let uninit: unsafe extern "C" fn() = std::mem::transmute(uninit);
        if init() == 0 {
            eprintln!("{}", t(&format!("Запуск отменён: ColertStart вернула FALSE")));
            return 2;
        }
        let open = find(b"ColertOpen\0").map(|f| std::mem::transmute::<_, unsafe extern "C" fn()>(f));
        // Канал закроется, когда Colert останавливает мод или завершился сам. Пока он открыт, по нему приходят просьбы.
        let settings = find(b"ColertWindow\0").map(|f| std::mem::transmute::<_, unsafe extern "C" fn() -> HWND>(f));
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let mut words = line.split(' ');
            match (words.next(), settings) {
                (Some("dock"), Some(settings)) => {
                    let numbers: Vec<isize> = words.filter_map(|w| w.parse().ok()).collect();
                    if let [host, x, y, w, h] = numbers[..] {
                        crate::dock::place(settings(), host, [x as i32, y as i32, w as i32, h as i32]);
                    }
                }
                (Some("undock"), _) => crate::dock::leave(),
                _ => {
                    if let Some(open) = open {
                        open();
                    }
                }
            }
        }
        crate::dock::leave();
        uninit();
    }
    0
}
