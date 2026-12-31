//! Запуск модов.
//!
//! Каждый мод работает в своём процессе Colert: если он упадёт, пострадает только он.
//! Процесс получает `COLERT_ID`, `COLERT_DATA_DIR` и открытый stdin. Когда stdin закрывается, мод
//! останавливается. Поэтому моды не остаются висеть, даже если главный Colert упал.

use anyhow::{Context, Result};
use std::collections::HashMap;
use std::fs;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MAX_RESTARTS: usize = 3;
const RESTART_WINDOW: Duration = Duration::from_secs(120);
const STOP_TIMEOUT: Duration = Duration::from_secs(if cfg!(debug_assertions) { 3 } else { 12 });

/// Как запустить мод.
#[derive(Clone, Debug)]
pub struct Launch {
    pub id: String,
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub data: PathBuf,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Stopped,
    Running,
    /// Падает раз за разом, больше не перезапускаем.
    Failed(String),
}

struct Slot {
    launch: Launch,
    child: Option<Child>,
    crashes: Vec<Instant>,
    failed: Option<String>,
}

type Slots = Arc<Mutex<HashMap<String, Slot>>>;

pub struct Supervisor {
    slots: Slots,
}

impl Supervisor {
    /// `on_change` вызывается, когда мод завершился или был перезапущен.
    pub fn new(on_change: impl Fn() + Send + 'static) -> Self {
        let slots = Slots::default();
        let weak = Arc::downgrade(&slots);
        std::thread::spawn(move || {
            while let Some(slots) = weak.upgrade() {
                let changed = lock(&slots).values_mut().fold(false, |acc, s| s.check() || acc);
                drop(slots);
                if changed {
                    on_change();
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        });
        Self { slots }
    }

    pub fn start(&self, launch: Launch) -> Result<()> {
        let mut slots = lock(&self.slots);
        let id = launch.id.clone();
        if slots.get(&id).is_some_and(|s| s.child.is_some()) {
            return Ok(());
        }
        let mut slot = Slot { launch, child: None, crashes: Vec::new(), failed: None };
        let result = slot.spawn();
        if let Err(e) = &result {
            slot.failed = Some(format!("{e:#}"));
        }
        slots.insert(id, slot);
        result
    }

    /// Просит показать окно. `before` получает номер процесса до того, как просьба уйдёт.
    pub fn open(&self, id: &str, before: impl FnOnce(u32)) {
        self.tell(id, "open", before);
    }

    /// Отправляет работающей программе строку с просьбой.
    pub fn tell(&self, id: &str, line: &str, before: impl FnOnce(u32)) {
        if let Some(child) = lock(&self.slots).get_mut(id).and_then(|s| s.child.as_mut()) {
            before(child.id());
            if let Some(stdin) = &mut child.stdin {
                let _ = std::io::Write::write_all(stdin, format!("{line}\n").as_bytes());
            }
        }
    }

    /// Номер процесса, пока программа работает.
    pub fn pid(&self, id: &str) -> Option<u32> {
        lock(&self.slots).get(id)?.child.as_ref().map(Child::id)
    }

    /// Ждёт завершения, поэтому не вызывайте из потока интерфейса.
    pub fn stop(&self, id: &str) {
        let slot = lock(&self.slots).remove(id);
        if let Some(slot) = slot {
            slot.stop();
        }
    }

    pub fn stop_all(&self) {
        let all: Vec<Slot> = lock(&self.slots).drain().map(|(_, s)| s).collect();
        let threads: Vec<_> = all.into_iter().map(|s| std::thread::spawn(|| s.stop())).collect();
        for t in threads {
            let _ = t.join();
        }
    }

    pub fn status(&self, id: &str) -> Status {
        match lock(&self.slots).get(id) {
            Some(Slot { failed: Some(why), .. }) => Status::Failed(why.clone()),
            Some(Slot { child: Some(_), .. }) => Status::Running,
            _ => Status::Stopped,
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Slot {
    fn spawn(&mut self) -> Result<()> {
        let l = &self.launch;
        fs::create_dir_all(&l.data)?;
        let log = fs::File::create(l.data.join("output.log"))?;
        let mut command = Command::new(&l.program);
        command
            .args(&l.args)
            .current_dir(&l.data)
            .env("COLERT_ID", &l.id)
            .env("COLERT_DATA_DIR", &l.data)
            .stdin(Stdio::piped())
            .stdout(log.try_clone()?)
            .stderr(log);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let child = command.spawn().context("Не удалось запустить")?;
        self.child = Some(child);
        Ok(())
    }

    /// Возвращает true, если состояние изменилось.
    fn check(&mut self) -> bool {
        let Some(child) = &mut self.child else { return false };
        let Ok(Some(exit)) = child.try_wait() else { return false };
        self.child = None;
        if exit.success() {
            return true; // пользователь сам закрыл мод
        }
        let now = Instant::now();
        self.crashes.retain(|t| now.duration_since(*t) < RESTART_WINDOW);
        self.crashes.push(now);
        if self.crashes.len() > MAX_RESTARTS {
            self.failed = Some(format!("Несколько раз завершился с ошибкой ({exit})"));
        } else if let Err(e) = self.spawn() {
            self.failed = Some(format!("{e:#}"));
        }
        true
    }

    fn stop(mut self) {
        let Some(mut child) = self.child.take() else { return };
        drop(child.stdin.take()); // сигнал завершиться
        let deadline = Instant::now() + STOP_TIMEOUT;
        while Instant::now() < deadline {
            if !matches!(child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}
