// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod about;
mod dev;
mod host;
mod i18n;
mod photos;
mod rich;
mod theme;
mod ui;
#[cfg(win)]
mod win;

use eframe::egui;
use host::Host;
use std::sync::Arc;

pub const TITLE: &str = "Colert";
const UPDATED_FLAG: &str = "--updated";

fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    if let [_, flag, dll] = &args[..] {
        if flag == host::MOD_FLAG {
            i18n::from_parent();
            std::process::exit(run_mod(dll.as_ref()));
        }
    }
    // После обновления новая версия ждёт, пока прежняя остановит плагины и закроется.
    if let [_, flag, _pid] = &args[..] {
        if flag == UPDATED_FLAG {
            #[cfg(win)]
            win::wait_for_exit(_pid.to_str().and_then(|p| p.parse().ok()).unwrap_or(0));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        colert_core::update::sweep(&exe);
    }
    let background = std::env::args().any(|a| a == "--background");

    #[cfg(win)]
    if !win::claim_single_instance(!background) {
        return;
    }

    i18n::set("");
    let host = match Host::new() {
        Ok(host) => Arc::new(host),
        Err(e) => {
            fail(&format!("{e:#}"));
            return;
        }
    };
    i18n::set(&host.store().settings().language);
    // Если Colert упадёт, причина останется в файле, и её можно будет прислать.
    let report = host.home.join("crash.log");
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::write(&report, format!("Colert {}\n{info}\n{}\n", env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture()));
        usual(info);
    }));
    host.start_enabled();
    // Запоминаем путь сейчас: после обновления система может вернуть имя прежнего, переименованного файла.
    let exe = std::env::current_exe().unwrap_or_default();

    #[cfg(win)]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        let tray_host = host.clone();
        win::start_tray(move |event| {
            match event {
                win::TrayEvent::Open if tray_host.window_open() => win::focus_window(TITLE),
                win::TrayEvent::Quit => {
                    if tray_host.window_open() {
                        win::focus_window(TITLE); // свёрнутое окно не обработает просьбу закрыться
                    }
                    tray_host.request_quit();
                    let _ = tx.send(event);
                }
                win::TrayEvent::Open => drop(tx.send(event)),
            }
        });
        // Закрытое окно выгружается целиком. Моды и трей продолжают работать.
        let mut show = !background;
        while !host.quitting() {
            if show {
                run_window(&host);
                // Щелчки, пришедшие, пока окно было открыто, уже не нужны.
                while rx.try_recv().is_ok() {}
                if host.quitting() {
                    break;
                }
            }
            show = rx.recv() == Ok(win::TrayEvent::Open);
        }
    }
    #[cfg(not(win))]
    if !background {
        run_window(&host);
    }

    host.supervisor.stop_all();
    if host.restarting() {
        let _ = std::process::Command::new(exe).arg(UPDATED_FLAG).arg(std::process::id().to_string()).spawn();
    }
}

#[cfg(win)]
fn run_mod(dll: &std::path::Path) -> i32 {
    win::run_mod(dll)
}

/// Моды собраны для Windows. В других системах процесс только изображает работу, чтобы проверить интерфейс.
#[cfg(not(win))]
fn run_mod(dll: &std::path::Path) -> i32 {
    eprintln!("{}: {}", dll.display(), i18n::t("работает только в Windows"));
    let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
    0
}

fn run_window(host: &Arc<Host>) {
    #[cfg(windows)]
    let result = open_window(host, eframe::Renderer::Wgpu).or_else(|first| {
        // Очень старая видеокарта без DirectX 12: остаётся OpenGL.
        open_window(host, eframe::Renderer::Glow).map_err(|second| format!("{first}; {second}"))
    });
    #[cfg(not(windows))]
    let result = open_window(host, eframe::Renderer::Glow);
    if let Err(e) = result {
        fail(&format!("Не удалось открыть окно: {e}"));
    }
}

fn open_window(host: &Arc<Host>, renderer: eframe::Renderer) -> Result<(), String> {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/colert.png")).unwrap_or_default();
    let options = eframe::NativeOptions {
        renderer,
        viewport: egui::ViewportBuilder::default()
            .with_title(TITLE)
            .with_icon(icon)
            .with_inner_size([1180.0, 720.0])
            // Меньше нельзя: рядом должны помещаться меню, список, текст и миниатюры постоянного размера.
            .with_min_inner_size([1100.0, 620.0])
            .with_drag_and_drop(true),
        centered: true,
        ..Default::default()
    };
    let for_app = host.clone();
    let result = eframe::run_native(TITLE, options, Box::new(move |cc| Ok(Box::new(ui::App::new(cc, for_app)))));
    host.set_window(None);
    result.map_err(|e| e.to_string())
}

fn fail(text: &str) {
    let text = i18n::t(text);
    eprintln!("{text}");
    rfd::MessageDialog::new().set_title(TITLE).set_description(text).set_level(rfd::MessageLevel::Error).show();
}
