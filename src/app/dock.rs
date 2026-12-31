//! Окно настроек плагина внутри окна Colert.
//!
//! Плагин работает в своём процессе, поэтому переносит окно он сам: Colert присылает место, а здесь создаётся
//! дочернее окно с прокруткой, и настройки переезжают в него. На прощание окно становится прежним.

use crate::win::wide;
use std::cell::Cell;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::OnceLock;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Controls::{SetScrollInfo, SetWindowTheme};
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: &str = "ColertDock";
const FRAME: u32 = WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_POPUP;

enum Order {
    /// Окно плагина, окно Colert и место в нём: x, y, ширина, высота.
    Place { child: isize, host: isize, area: [i32; 4] },
    Leave(Sender<()>),
}

static ORDERS: OnceLock<(u32, Sender<Order>)> = OnceLock::new();

fn send(order: Order) {
    let (thread, orders) = ORDERS.get_or_init(|| {
        let (tx, rx) = channel();
        let (ready, started) = channel();
        std::thread::spawn(move || unsafe { work(&rx, &ready) });
        (started.recv().unwrap_or(0), tx)
    });
    let _ = orders.send(order);
    unsafe { PostThreadMessageW(*thread, WM_NULL, 0, 0) };
}

pub fn place(child: HWND, host: isize, area: [i32; 4]) {
    send(Order::Place { child: child as isize, host, area });
}

/// Возвращает окно плагину. Ждёт, пока это случится.
pub fn leave() {
    if ORDERS.get().is_some() {
        let (tx, rx) = channel();
        send(Order::Leave(tx));
        let _ = rx.recv_timeout(std::time::Duration::from_secs(2));
    }
}

#[derive(Clone, Copy)]
struct Docked {
    frame: HWND,
    child: HWND,
    host: HWND,
    area: [i32; 4],
    /// Размер настроек при масштабе `dpi`.
    size: (i32, i32),
    dpi: u32,
    scroll: (i32, i32),
    /// Каким окно было до переезда.
    style: isize,
    place: RECT,
}

// Окна отвечают прямо во время вызовов Windows, поэтому Cell: состояние никогда не занято.
thread_local!(static NOW: Cell<Option<Docked>> = const { Cell::new(None) });

unsafe fn work(orders: &Receiver<Order>, ready: &Sender<u32>) {
    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let mut message: MSG = std::mem::zeroed();
    PeekMessageW(&mut message, null_mut(), 0, 0, PM_NOREMOVE); // создаёт очередь
    let _ = ready.send(GetCurrentThreadId());
    let name = wide(CLASS);
    let class = WNDCLASSW {
        style: 0,
        lpfnWndProc: Some(proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: GetModuleHandleW(null()),
        hIcon: null_mut(),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: name.as_ptr(),
    };
    RegisterClassW(&class);
    // Просьба, пришедшая, пока тянут полосу прокрутки, подождёт следующего удара таймера.
    SetTimer(null_mut(), 0, 100, None);
    while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
        DispatchMessageW(&message);
        while let Ok(order) = orders.try_recv() {
            match order {
                Order::Place { child, host, area } => dock(child as HWND, host as HWND, area),
                Order::Leave(done) => {
                    undock();
                    let _ = done.send(());
                }
            }
        }
        watch();
    }
}

unsafe fn dock(child: HWND, host: HWND, area: [i32; 4]) {
    if let Some(now) = NOW.get() {
        if now.child == child && now.host == host && IsWindow(now.frame) != 0 {
            NOW.set(Some(Docked { area, ..now }));
            return arrange();
        }
        undock();
    }
    if IsWindow(child) == 0 || IsWindow(host) == 0 {
        return;
    }
    let mut client: RECT = std::mem::zeroed();
    let mut place = client;
    ShowWindow(child, SW_HIDE);
    GetClientRect(child, &mut client);
    GetWindowRect(child, &mut place);
    let style = WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;
    let frame = CreateWindowExW(
        WS_EX_NOPARENTNOTIFY, wide(CLASS).as_ptr(), null(), style, area[0], area[1], 10, 10, host, null_mut(),
        GetModuleHandleW(null()), null(),
    );
    if frame.is_null() {
        return;
    }
    SetWindowTheme(frame, wide("DarkMode_Explorer").as_ptr(), null());
    let old = GetWindowLongPtrW(child, GWL_STYLE) & !(WS_VISIBLE as isize);
    SetWindowLongPtrW(child, GWL_STYLE, (old & !(FRAME as isize)) | WS_CHILD as isize);
    if SetParent(child, frame).is_null() {
        SetWindowLongPtrW(child, GWL_STYLE, old);
        DestroyWindow(frame);
        ShowWindow(child, SW_SHOWNORMAL); // лучше отдельным окном, чем никак
        return;
    }
    NOW.set(Some(Docked {
        frame, child, host, area, size: (client.right, client.bottom), dpi: GetDpiForWindow(child).max(1), scroll: (0, 0), style: old, place,
    }));
    rescale();
    SetWindowPos(child, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_NOACTIVATE);
    arrange();
    SetWindowPos(child, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    SetWindowPos(frame, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    // Окно узнаёт, что им пользуются, как если бы его открыли обычным способом.
    SendMessageW(child, WM_ACTIVATE, WA_ACTIVE as usize, 0);
    SetFocus(child);
}

unsafe fn undock() {
    let Some(now) = NOW.take() else { return };
    if IsWindow(now.child) != 0 {
        let inside = GetFocus();
        if inside == now.child || IsChild(now.child, inside) != 0 {
            SetFocus(now.host);
        }
        ShowWindow(now.child, SW_HIDE);
        SetParent(now.child, null_mut());
        SetWindowLongPtrW(now.child, GWL_STYLE, now.style);
        let RECT { left, top, right, bottom } = now.place;
        SetWindowPos(now.child, null_mut(), left, top, right - left, bottom - top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        let dpi = GetDpiForWindow(now.child);
        if dpi != 0 && dpi != now.dpi {
            let rect = now.place;
            SendMessageW(now.child, WM_DPICHANGED, both(dpi), &raw const rect as LPARAM);
        }
    }
    DestroyWindow(now.frame);
}

fn both(dpi: u32) -> WPARAM {
    (dpi | dpi << 16) as WPARAM
}

/// Дочерним окнам Windows не присылает WM_DPICHANGED, поэтому о новом масштабе говорим сами.
unsafe fn rescale() {
    let Some(now) = NOW.get() else { return };
    let dpi = GetDpiForWindow(now.frame);
    if dpi == 0 || dpi == now.dpi {
        return;
    }
    let scaled = |v: i32| (i64::from(v) * i64::from(dpi) / i64::from(now.dpi)) as i32;
    let size = (scaled(now.size.0), scaled(now.size.1));
    NOW.set(Some(Docked { size, dpi, scroll: (0, 0), ..now }));
    let rect = RECT { left: 0, top: 0, right: size.0, bottom: size.1 };
    SendMessageW(now.child, WM_DPICHANGED, both(dpi), &raw const rect as LPARAM);
}

/// Настройки стоят посередине отведённого места, а если не помещаются, появляется прокрутка.
unsafe fn arrange() {
    let Some(mut now) = NOW.get() else { return };
    let ([x, y, width, height], (w, h)) = (now.area, now.size);
    let bar = GetSystemMetricsForDpi(SM_CXVSCROLL, now.dpi);
    let mut tall = h > height;
    let wide = w + if tall { bar } else { 0 } > width;
    tall |= h + if wide { bar } else { 0 } > height;
    let (right, bottom) = (if tall { bar } else { 0 }, if wide { bar } else { 0 });
    let (full_w, full_h) = ((w + right).min(width), (h + bottom).min(height));
    let page = ((full_w - right).max(1), (full_h - bottom).max(1));
    now.scroll = (now.scroll.0.clamp(0, (w - page.0).max(0)), now.scroll.1.clamp(0, (h - page.1).max(0)));
    NOW.set(Some(now));
    SetWindowPos(now.frame, HWND_TOP, x + (width - full_w) / 2, y, full_w, full_h, SWP_NOACTIVATE);
    for (bar, size, page, at) in [(SB_HORZ, w, page.0, now.scroll.0), (SB_VERT, h, page.1, now.scroll.1)] {
        let info = SCROLLINFO {
            cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_PAGE | SIF_POS | SIF_RANGE, nMin: 0, nMax: size - 1, nPage: page as u32, nPos: at, nTrackPos: 0,
        };
        SetScrollInfo(now.frame, bar, &info, 1);
    }
    SetWindowPos(now.child, null_mut(), -now.scroll.0, -now.scroll.1, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
}

unsafe fn watch() {
    let Some(now) = NOW.get() else { return };
    if IsWindow(now.frame) == 0 || IsWindow(now.child) == 0 {
        NOW.set(None);
        if IsWindow(now.frame) != 0 {
            DestroyWindow(now.frame);
        }
        return;
    }
    if GetDpiForWindow(now.frame) != now.dpi {
        rescale();
        arrange();
    }
    // По Esc отдельное окно прячется, а здесь на его месте осталась бы дыра.
    if GetWindowLongPtrW(now.child, GWL_STYLE) & WS_VISIBLE as isize == 0 {
        ShowWindow(now.child, SW_SHOWNA);
    }
}

unsafe fn scroll(bar: SCROLLBAR_CONSTANTS, to: impl Fn(i32, i32, i32) -> i32) {
    let Some(mut now) = NOW.get() else { return };
    let mut info: SCROLLINFO = std::mem::zeroed();
    info.cbSize = size_of::<SCROLLINFO>() as u32;
    info.fMask = SIF_ALL;
    GetScrollInfo(now.frame, bar, &mut info);
    let at = if bar == SB_VERT { &mut now.scroll.1 } else { &mut now.scroll.0 };
    *at = to(*at, info.nPage as i32, info.nTrackPos);
    NOW.set(Some(now));
    arrange();
}

unsafe extern "system" fn proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_VSCROLL | WM_HSCROLL => {
            let line = NOW.get().map_or(40, |n| (n.dpi * 40 / 96) as i32);
            scroll(if message == WM_VSCROLL { SB_VERT } else { SB_HORZ }, |at, page, track| match (w & 0xffff) as i32 {
                SB_LINEUP => at - line,
                SB_LINEDOWN => at + line,
                SB_PAGEUP => at - page,
                SB_PAGEDOWN => at + page,
                SB_THUMBTRACK | SB_THUMBPOSITION => track,
                SB_TOP => 0,
                SB_BOTTOM => i32::MAX / 2,
                _ => at,
            });
        }
        WM_MOUSEWHEEL => {
            let turn = i32::from((w >> 16) as u16 as i16);
            scroll(SB_VERT, |at, _, _| at - turn * 100 / 120);
        }
        // Щелчок по настройкам: сами дочерние окна фокус не берут.
        WM_PARENTNOTIFY => {
            if let (Some(now), WM_LBUTTONDOWN | WM_RBUTTONDOWN) = (NOW.get(), (w & 0xffff) as u32) {
                let focus = GetFocus();
                if focus != now.child && IsChild(now.child, focus) == 0 {
                    SetFocus(now.child);
                }
            }
        }
        WM_SETFOCUS => {
            if let Some(now) = NOW.get() {
                SetFocus(now.child);
            }
        }
        WM_ERASEBKGND => return 1,
        _ => return DefWindowProcW(window, message, w, l),
    }
    0
}
