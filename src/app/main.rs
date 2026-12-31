// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod about;
mod dev;
#[cfg(win)]
mod dock;
mod host;
mod i18n;
mod photos;
mod rich;
#[cfg(win)]
mod setup;
mod theme;
mod ui;
#[cfg(win)]
mod win;
mod window;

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
    #[cfg(win)]
    if args.get(1).is_some_and(|a| a == setup::FLAG) {
        let home = host::home_dir();
        i18n::set(&home.as_ref().map(|h| colert_core::store::peek(h).language).unwrap_or_default());
        std::process::exit(home.map_or(2, |home| setup::uninstall(&home, &args)));
    }
    let background = std::env::args().any(|a| a == "--background");

    // Ярлык утилиты: само окно Colert не нужно.
    #[cfg(win)]
    let wanted = match &args[..] {
        [_, flag, id] if flag == setup::OPEN => Some(id.to_string_lossy().into_owned()),
        _ => None,
    };
    #[cfg(win)]
    let leaving = args.get(1).is_some_and(|a| a == setup::LEAVE);
    #[cfg(win)]
    if !win::claim_single_instance(match &wanted {
        Some(id) => Some(win::TrayEvent::Launch(id.clone())),
        None if leaving => Some(win::TrayEvent::Leave),
        None => (!background).then_some(win::TrayEvent::Open),
    }) {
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
    // Ради вопроса об удалении плагины не запускаем.
    #[cfg(win)]
    if leaving {
        host.ask_leave(true);
    }
    if !host.visiting() {
        host.start_enabled();
    }
    #[cfg(win)]
    setup::refresh(&host.home);
    let mut screen = match window::Screen::new() {
        Ok(screen) => screen,
        Err(e) => return fail(&format!("Не удалось открыть окно: {e}")),
    };
    // Запоминаем путь сейчас: после обновления система может вернуть имя прежнего, переименованного файла.
    let exe = std::env::current_exe().unwrap_or_default();

    #[cfg(win)]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        let tray_host = host.clone();
        let main = win::thread_id();
        let act = move |event| {
            match event {
                win::TrayEvent::Launch(id) => {
                    // Запуск может занять время, а трей должен отвечать.
                    let (host, tx) = (tray_host.clone(), tx.clone());
                    std::thread::spawn(move || {
                        if !host.launch(&id) {
                            let _ = tx.send(win::TrayEvent::Open);
                            win::wake(main);
                        }
                    });
                }
                win::TrayEvent::Leave => {
                    tray_host.ask_leave(false);
                    if tray_host.window_open() {
                        win::focus_window(TITLE);
                    } else {
                        let _ = tx.send(win::TrayEvent::Open);
                        win::wake(main);
                    }
                }
                win::TrayEvent::Open if tray_host.window_open() => win::focus_window(TITLE),
                win::TrayEvent::Quit => {
                    if tray_host.window_open() {
                        win::focus_window(TITLE); // свёрнутое окно не обработает просьбу закрыться
                    }
                    tray_host.request_quit();
                    let _ = tx.send(event);
                    win::wake(main);
                }
                win::TrayEvent::Open => {
                    let _ = tx.send(event);
                    win::wake(main);
                }
            }
        };
        let mut show = !background && wanted.is_none();
        if let Some(id) = wanted {
            act(win::TrayEvent::Launch(id));
        }
        win::start_tray(act);
        // Закрытое окно выгружается целиком. Моды и трей продолжают работать.
        while !host.quitting() {
            if show {
                run_window(&mut screen, &host);
                // Щелчки, пришедшие, пока окно было открыто, уже не нужны.
                while rx.try_recv().is_ok() {}
                if host.quitting() {
                    break;
                }
            }
            show = win::wait(&rx) == Some(win::TrayEvent::Open);
        }
    }
    #[cfg(not(win))]
    if !background {
        run_window(&mut screen, &host);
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

fn run_window(screen: &mut window::Screen, host: &Arc<Host>) {
    let icon = image::load_from_memory(include_bytes!("../assets/colert.png")).map(|i| i.into_rgba8()).ok();
    let mut look = egui::ViewportBuilder::default()
        .with_title(TITLE)
        .with_inner_size([1180.0, 720.0])
        // Меньше нельзя: рядом должны помещаться меню, список, текст и миниатюры постоянного размера.
        .with_min_inner_size([1100.0, 620.0])
        .with_drag_and_drop(true);
    if let Some(icon) = icon {
        look = look.with_icon(egui::IconData { width: icon.width(), height: icon.height(), rgba: icon.into_raw() });
    }
    let result = screen.show(look, |ctx| ui::App::new(ctx, host.clone()));
    host.set_window(None);
    if let Err(e) = result {
        fail(&format!("Не удалось открыть окно: {e}"));
    }
}

fn fail(text: &str) {
    let text = i18n::t(text);
    eprintln!("{text}");
    rfd::MessageDialog::new().set_title(TITLE).set_description(text).set_level(rfd::MessageLevel::Error).show();
}
