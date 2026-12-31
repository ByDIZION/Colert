//! Всё, что живёт дольше окна: хранилище, запущенные моды, фоновые задачи.

use colert_core::catalog::{Base, Catalog, Photo};
use colert_core::compiler::Compiler;
use colert_core::drafts::Drafts;
use colert_core::source::{Kind, Mod};
use colert_core::store::{Installed, Source, Store};
use colert_core::supervisor::{Launch, Status, Supervisor};
use colert_core::update::{Channel, Update};
use colert_core::{Error, Result};
use egui::Context;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard};

pub const MOD_FLAG: &str = "--run";
/// Владелец репозиториев каталога на GitHub. Задаётся при сборке.
const OWNER: &str = match option_env!("COLERT_OWNER") {
    Some(owner) => owner,
    None => "",
};

pub enum Message {
    Catalog(Kind, Catalog),
    CatalogFailed { kind: Kind, why: String, cached: Option<Catalog> },
    CatalogsLoaded,
    Icon(String, Vec<u8>),
    Photo { id: String, photo: Photo, result: Result<Vec<u8>> },
    /// Код проверен, ждём решения пользователя.
    Candidate(Box<Mod>, Source),
    Progress { id: String, text: String },
    /// Работа над модом закончена.
    Done { id: String, result: Result<String> },
    /// Ответ на «Проверить обновления»: пусто, если новее ничего нет.
    Checked(Result<Option<Update>>),
    UpdateProgress(String),
    /// Новая программа на месте, осталось перезапуститься.
    Updated(Result<()>),
    Failed(Error),
}

type Window = Arc<Mutex<Option<Context>>>;

pub struct Host {
    pub home: PathBuf,
    pub supervisor: Supervisor,
    pub drafts: Drafts,
    compiler: Compiler,
    store: Mutex<Store>,
    window: Window,
    /// Окно Colert для Windows, пусто пока оно не открывалось.
    handle: AtomicIsize,
    quit: AtomicBool,
    restart: AtomicBool,
    /// Просьба из списка программ Windows: показать вопрос об удалении.
    leaving: AtomicBool,
    /// Colert запустили только ради этого вопроса.
    visiting: AtomicBool,
}

impl Host {
    pub fn new() -> Result<Self> {
        let home = home_dir()?;
        let store = Mutex::new(Store::open(&home)?);
        let window = Window::default();
        let for_watch = window.clone();
        let supervisor = Supervisor::new(move || {
            if let Some(ctx) = &*for_watch.lock().unwrap() {
                ctx.request_repaint();
            }
        });
        Ok(Self {
            supervisor,
            drafts: Drafts::new(&home),
            compiler: Compiler::new(&home),
            store,
            window,
            handle: AtomicIsize::new(0),
            quit: AtomicBool::new(false),
            restart: AtomicBool::new(false),
            leaving: AtomicBool::new(false),
            visiting: AtomicBool::new(false),
            home,
        })
    }

    pub fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set_window(&self, ctx: Option<Context>) {
        *self.window.lock().unwrap() = ctx;
    }

    #[cfg_attr(not(win), allow(dead_code))]
    pub fn set_handle(&self, window: isize) {
        self.handle.store(window, Ordering::SeqCst);
    }

    #[cfg_attr(not(win), allow(dead_code))]
    pub fn handle(&self) -> isize {
        self.handle.load(Ordering::SeqCst)
    }

    #[cfg_attr(not(win), allow(dead_code))]
    pub fn window_open(&self) -> bool {
        self.window.lock().unwrap().is_some()
    }

    #[cfg_attr(not(win), allow(dead_code))]
    pub fn request_quit(&self) {
        self.quit.store(true, Ordering::SeqCst);
        if let Some(ctx) = &*self.window.lock().unwrap() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            ctx.request_repaint();
        }
    }

    #[cfg_attr(not(win), allow(dead_code))]
    pub fn quitting(&self) -> bool {
        self.quit.load(Ordering::SeqCst)
    }

    /// Закрывает Colert и запускает его снова, уже новой версии.
    pub fn request_restart(&self) {
        self.restart.store(true, Ordering::SeqCst);
        self.request_quit();
    }

    /// Перезапускает работающие плагины: новый язык они узнают при запуске.
    pub fn restart_running(&self) {
        let mods = self.store().list();
        for m in mods.iter().filter(|m| self.supervisor.status(&m.header.id) == Status::Running) {
            self.supervisor.stop(&m.header.id);
            let _ = self.start(m); // ошибка видна в списке модов
        }
    }

    #[cfg_attr(not(win), allow(dead_code))]
    pub fn ask_leave(&self, visiting: bool) {
        self.visiting.store(visiting, Ordering::SeqCst);
        self.leaving.store(true, Ordering::SeqCst);
        if let Some(ctx) = &*self.window.lock().unwrap() {
            ctx.request_repaint();
        }
    }

    pub fn take_leave(&self) -> bool {
        self.leaving.swap(false, Ordering::SeqCst)
    }

    pub fn visiting(&self) -> bool {
        self.visiting.load(Ordering::SeqCst)
    }

    /// Ставит программу заново: берёт сохранённый установщик, а если его нет, последний из GitHub.
    #[cfg_attr(not(win), allow(dead_code))]
    pub fn installer() -> Result<PathBuf> {
        let kept = std::env::current_exe()?.with_file_name(colert_core::update::INSTALLER);
        let bytes = std::fs::read(kept).or_else(|_| channel()?.installer(&|_| {}))?;
        let path = std::env::temp_dir().join(colert_core::update::INSTALLER);
        std::fs::write(&path, bytes)?;
        Ok(path)
    }

    pub fn restarting(&self) -> bool {
        self.restart.load(Ordering::SeqCst)
    }

    pub fn check_update() -> Result<Option<Update>> {
        channel()?.check(&current_version())
    }

    pub fn install_update(update: &Update, progress: &dyn Fn(&str)) -> Result<()> {
        let program = channel()?.download(update, progress)?;
        progress("Устанавливаю");
        let exe = std::env::current_exe()?;
        colert_core::update::replace(&exe, &program)?;
        // Сохранённый установщик поставил бы прежнюю версию.
        let _ = std::fs::remove_file(exe.with_file_name(colert_core::update::INSTALLER));
        Ok(())
    }

    /// Просит плагин или утилиту показать своё окно.
    pub fn open_window(&self, id: &str) {
        self.supervisor.open(id, |_pid| {
            // Без разрешения Windows не даст чужому процессу вывести окно вперёд.
            #[cfg(win)]
            crate::win::let_foreground(_pid);
        });
    }

    /// Запускает утилиту, если она ещё не работает, и показывает её окно. false: такой нет.
    #[cfg_attr(not(win), allow(dead_code))]
    pub fn launch(&self, id: &str) -> bool {
        let Some(m) = self.store().get(id) else { return false };
        if self.supervisor.status(id) != Status::Running {
            self.supervisor.stop(id);
            if self.start(&m).is_err() {
                return false;
            }
        }
        self.open_window(id);
        true
    }

    pub fn log_path(&self, id: &str) -> PathBuf {
        self.store().data_dir(id).join("output.log")
    }

    pub fn start(&self, m: &Installed) -> Result<()> {
        let launch = Launch {
            id: m.header.id.clone(),
            program: std::env::current_exe()?,
            args: vec![MOD_FLAG.into(), m.dll().into()],
            data: self.store().data_dir(&m.header.id),
        };
        self.supervisor.start(launch)
    }

    pub fn start_enabled(&self) {
        let mods = self.store().list();
        for m in mods.iter().filter(|m| m.record.enabled) {
            let _ = self.start(m); // ошибка видна в списке модов
        }
    }

    pub fn load_catalogs(&self, tx: &Sender<Message>) {
        for kind in Kind::ALL {
            let cache = self.home.join(format!("{}.json", kind.repository()));
            // Папка на диске вместо GitHub: чтобы проверить каталог до публикации.
            let base = match std::env::var_os("COLERT_CATALOG") {
                Some(dir) => Base::Dir(PathBuf::from(dir).join(kind.repository())),
                None if OWNER.is_empty() => {
                    let why = "Эта сборка не знает, чей каталог открывать. Соберите её с переменной COLERT_OWNER.".into();
                    let _ = tx.send(Message::CatalogFailed { kind, why, cached: None });
                    continue;
                }
                None => Base::github(OWNER, kind),
            };
            let _ = tx.send(match Catalog::load(base.clone(), kind, &cache) {
                Ok(catalog) => Message::Catalog(kind, catalog),
                Err(e) => {
                    let cached = Catalog::from_cache(base, kind, &cache);
                    Message::CatalogFailed { kind, why: format!("{e:#}"), cached }
                }
            });
        }
        let _ = tx.send(Message::CatalogsLoaded);
        self.sweep_cache();
    }

    /// Удаляет сохранённые снимки, которых больше нет в каталоге.
    fn sweep_cache(&self) {
        let cached = |k: Kind| Catalog::from_cache(Base::Dir(PathBuf::new()), k, &self.home.join(format!("{}.json", k.repository())));
        let mut used: Vec<String> = Kind::ALL
            .into_iter()
            .filter_map(cached)
            .flat_map(|c| c.index.items)
            .flat_map(|e| e.photos)
            .map(|p| p.cache_name())
            .collect();
        let installed = self.store().list();
        used.extend(installed.iter().flat_map(|i| &i.header.photos).map(|url| Photo::link(url).cache_name()));
        for entry in std::fs::read_dir(self.home.join("cache")).into_iter().flatten().flatten() {
            if !used.iter().any(|name| entry.file_name() == name.as_str()) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }

    pub fn remove_compiler(&self) -> Result<()> {
        self.compiler.remove()
    }

    /// Компилирует и ставит мод. Прежняя версия работает, пока новая не собралась.
    pub fn install(
        &self,
        m: &Mod,
        source: Source,
        icon: Option<Vec<u8>>,
        run: bool,
        progress: &dyn Fn(&str),
    ) -> Result<String> {
        let h = &m.header;
        let staged = self.store().stage(&h.id)?;
        let built = self.compiler.build(m, &staged, progress);
        if let Err(e) = built {
            let _ = std::fs::remove_dir_all(&staged);
            return Err(e);
        }
        // У мода из каталога значок свой, у остальных берём по ссылке из паспорта.
        let icon = icon.or_else(|| m.icon.clone()).or_else(|| match h.icon.as_str() {
            "" => None,
            url => colert_core::download::get(url, 1 << 20).ok(),
        });
        if let Some(png) = icon {
            std::fs::write(staged.join("icon.png"), png)?;
        }
        let updated = self.store().get(&h.id).is_some();
        self.supervisor.stop(&h.id);
        let result = self.store().commit(m, &staged, source);
        // При ошибке на месте осталась прежняя версия, возвращаем её в строй.
        let current = self.store().get(&h.id);
        let started = match &current {
            Some(p) if p.record.enabled || run => self.start(p),
            _ => Ok(()),
        };
        result?;
        started?;
        Ok(format!("{} {}: {}", h.words(crate::i18n::lang()).name, h.version, if updated { "обновлено" } else { "установлено" }))
    }
}

pub fn current_version() -> semver::Version {
    semver::Version::parse(env!("CARGO_PKG_VERSION")).expect("version")
}

fn channel() -> Result<Channel> {
    Ok(match std::env::var_os("COLERT_RELEASES") {
        Some(dir) => Channel::Dir(dir.into()),
        None if OWNER.is_empty() => return Err(Error::msg("Эта сборка не знает, где искать обновления. Соберите её с переменной COLERT_OWNER.")),
        None => Channel::GitHub(OWNER.into()),
    })
}

pub fn home_dir() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("COLERT_HOME") {
        return Ok(dir.into());
    }
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share"));
    base.map(|b| b.join("Colert")).ok_or_else(|| Error::msg("Не найдена папка пользователя"))
}
