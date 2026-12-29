//! Режим разработчика: список черновиков, редактор и консоль.

use crate::i18n::t;
use crate::theme::{palette, strong};
use crate::ui::{choice, primary, scroll, App};
use colert_core::compiler::CodeError;
use colert_core::source::{Kind, Mod};
use colert_core::store::Source;
use colert_core::supervisor::Status;
use colert_core::Error;
use eframe::egui::{self, Align, Layout, Margin, RichText, Stroke};
use std::io::{Read, Seek, SeekFrom};
use std::time::{Duration, Instant};

/// Большие файлы редактор egui рисует слишком медленно.
const MAX_EDIT: usize = 200 << 10;
const MAX_CONSOLE: u64 = 64 << 10;

#[derive(Default)]
pub struct Dev {
    drafts: Vec<String>,
    open: Option<Open>,
    /// Имя и тип нового файла на начальной странице.
    name: String,
    utility: bool,
}

struct Open {
    name: String,
    text: String,
    dirty: Option<Instant>,
    /// id из заголовка: под ним мод установлен и запущен.
    id: Option<String>,
    build: String,
    output: String,
    read_at: Option<Instant>,
}

impl App {
    pub fn dev_page(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui.ctx());
        self.dev.drafts = self.host.drafts.list();
        // Файл могли удалить снаружи.
        if self.dev.open.as_ref().is_some_and(|o| !self.dev.drafts.contains(&o.name)) {
            self.dev.open = None;
        }
        let Some(name) = self.dev.open.as_ref().map(|o| o.name.clone()) else { return self.dev_start(ui) };
        ui.horizontal(|ui| {
            ui.heading(format!("{name}.cpp"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(28.0);
                if ui.button(t("Закрыть")).on_hover_text(t("Вернуться к списку, файл сохранится")).clicked() {
                    self.dev_save();
                    self.dev.open = None;
                }
                if ui.button(RichText::new(t("Удалить файл")).color(p.bad)).clicked() {
                    self.ask_delete_draft(&name);
                }
            });
        });
        if self.dev.open.is_none() {
            return;
        }
        ui.add_space(4.0);
        self.dev_toolbar(ui);
        let height = ui.available_height();
        let console = (height * 0.32).clamp(110.0, 260.0);
        self.dev_editor(ui, height - console - 34.0);
        self.dev_console(ui, console);
        // Консоль живая: перечитываем вывод, пока страница открыта.
        ui.ctx().request_repaint_after(Duration::from_millis(500));
    }

    /// Начальная страница: новый файл и список своих.
    fn dev_start(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui.ctx());
        ui.heading(t("Мастерская"));
        ui.add_space(4.0);
        scroll(ui, |ui| {
            ui.set_max_width(620.0);
            let text = t("Здесь можно написать свой плагин или утилиту на C++. \
                        Они работают только у вас, пока вы сами не поделитесь файлом.");
            ui.label(RichText::new(text).color(p.muted));
            ui.add_space(14.0);
            choice(ui, &mut self.dev.utility, &[(false, "Плагин"), (true, "Утилита")]);
            let kind = if self.dev.utility { Kind::Utility } else { Kind::Plugin };
            let about = if self.dev.utility { "Инструмент со своим окном" } else { "Дополняет Windows, работает в фоне" };
            ui.label(RichText::new(t(about)).small().color(p.muted));
            ui.horizontal(|ui| {
                let field = egui::TextEdit::singleline(&mut self.dev.name)
                    .hint_text(RichText::new(t("Имя латиницей, например my-clock")).color(p.muted))
                    .margin(Margin::symmetric(12, 8))
                    .desired_width(320.0);
                let field = ui.add(field);
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let name = self.dev.name.trim().to_owned();
                let clicked = ui.add_enabled_ui(!name.is_empty(), |ui| primary(ui, t("Создать")).clicked()).inner;
                if clicked || (enter && !name.is_empty()) {
                    match self.host.drafts.create(&name, kind, crate::i18n::english()) {
                        Ok(()) => {
                            self.dev.name.clear();
                            self.dev_open(&name);
                        }
                        Err(e) => self.say(format!("{e:#}"), false),
                    }
                }
            });
            if self.dev.drafts.is_empty() {
                return;
            }
            ui.add_space(20.0);
            ui.label(RichText::new(t("Ваши файлы")).font(strong(15.0)));
            let mut pick = None;
            for draft in &self.dev.drafts {
                let button = egui::Button::new(format!("{draft}.cpp")).min_size(egui::vec2(ui.available_width(), 38.0));
                if ui.with_layout(Layout::top_down_justified(Align::Min), |ui| ui.add(button)).inner.clicked() {
                    pick = Some(draft.clone());
                }
            }
            if let Some(draft) = pick {
                self.dev_open(&draft);
            }
        });
    }

    pub fn dev_open(&mut self, name: &str) {
        self.dev_save();
        match self.host.drafts.read(name) {
            Ok(text) => {
                let id = draft_id(&text);
                self.dev.open = Some(Open {
                    name: name.into(),
                    text,
                    dirty: None,
                    id,
                    build: String::new(),
                    output: String::new(),
                    read_at: None,
                });
            }
            Err(e) => self.say(format!("{e:#}"), false),
        }
    }

    /// Записывает правки на диск. Вызывается само через секунду после ввода и при уходе со страницы.
    pub fn dev_save(&mut self) {
        let Some(open) = &mut self.dev.open else { return };
        if open.dirty.is_none() {
            return;
        }
        match self.host.drafts.write(&open.name, &open.text) {
            Ok(()) => open.dirty = None,
            Err(e) => {
                open.dirty = Some(Instant::now());
                self.say(format!("{e:#}"), false);
            }
        }
    }

    fn dev_toolbar(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui.ctx());
        let Some((name, id)) = self.dev.open.as_ref().map(|o| (o.name.clone(), o.id.clone())) else { return };
        let busy = id.as_ref().is_some_and(|id| self.busy.contains_key(id));
        let status = id.as_ref().map(|id| self.host.supervisor.status(id));
        ui.horizontal(|ui| {
            let save = egui::KeyboardShortcut::new(egui::Modifiers::NONE, egui::Key::F5);
            let run = ui.add_enabled(!busy, egui::Button::new(RichText::new(t("Собрать и запустить")).color(p.on_accent)).fill(p.accent));
            if run.on_hover_text("F5").clicked() || (!busy && ui.input_mut(|i| i.consume_shortcut(&save))) {
                self.dev_build(ui.ctx());
            }
            if status == Some(Status::Running) && ui.add_enabled(!busy, egui::Button::new(t("Остановить"))).clicked() {
                if let Some(id) = id.clone() {
                    self.stop_mod(ui.ctx(), &id);
                }
            }
            ui.menu_button(t("Файл"), |ui| {
                if ui.button(t("Открыть в другом редакторе")).clicked() {
                    self.dev_save();
                    let _ = open::that_detached(self.host.drafts.path(&name));
                }
                if ui.button(t("Перечитать с диска")).clicked() {
                    self.dev_save();
                    self.dev_open(&name);
                }
                if ui.button(t("Показать папку")).clicked() {
                    let _ = open::that_detached(self.host.home.join("drafts"));
                }
            });
            if let Some(text) = id.as_ref().and_then(|id| self.busy.get(id)) {
                ui.spinner();
                ui.label(RichText::new(t(text)).small().color(p.muted));
            } else {
                match status {
                    Some(Status::Running) => ui.label(RichText::new(t("Работает")).small().color(p.good)),
                    Some(Status::Failed(_)) => ui.label(RichText::new(t("Ошибка")).small().color(p.bad)),
                    _ => ui.label(RichText::new(t("Не запущен")).small().color(p.muted)),
                };
            }
        });
    }

    fn dev_editor(&mut self, ui: &mut egui::Ui, height: f32) {
        let p = palette(ui.ctx());
        let Some(open) = &mut self.dev.open else { return };
        if open.text.len() > MAX_EDIT {
            ui.allocate_ui(egui::vec2(ui.available_width() - 28.0, height), |ui| {
                let text = t("Файл слишком большой для встроенного редактора. Откройте его через «Файл» в другом редакторе, \
                            а собирайте здесь.");
                ui.label(RichText::new(text).color(p.muted));
                ui.set_min_height(height);
            });
            return;
        }
        let dark = ui.visuals().dark_mode;
        let theme = if dark {
            egui_extras::syntax_highlighting::CodeTheme::dark(13.5)
        } else {
            egui_extras::syntax_highlighting::CodeTheme::light(13.5)
        };
        let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _wrap: f32| {
            let mut job =
                egui_extras::syntax_highlighting::highlight(ui.ctx(), ui.style(), &theme, text.as_str(), "cpp");
            job.wrap.max_width = f32::INFINITY;
            ui.fonts_mut(|f| f.layout_job(job))
        };
        egui::Frame::new().inner_margin(Margin { right: 28, ..Margin::ZERO }).show(ui, |ui| {
            egui::Frame::new().fill(p.side).stroke(Stroke::new(1.0_f32, p.line)).corner_radius(8).inner_margin(2).show(ui, |ui| {
                egui::ScrollArea::both().id_salt(("code", &open.name)).max_height(height).auto_shrink(false).show(ui, |ui| {
                    let editor = egui::TextEdit::multiline(&mut open.text)
                        .id_salt(("editor", &open.name))
                        .code_editor()
                        .frame(false)
                        .margin(Margin::same(10))
                        .desired_width(f32::INFINITY)
                        .min_size(egui::vec2(0.0, height - 8.0))
                        .layouter(&mut layouter);
                    if ui.add(editor).changed() {
                        open.dirty.get_or_insert_with(Instant::now);
                        open.id = draft_id(&open.text);
                    }
                });
            });
        });
        if open.dirty.is_some_and(|since| since.elapsed() > Duration::from_secs(1)) {
            self.dev_save();
        }
    }

    fn dev_console(&mut self, ui: &mut egui::Ui, height: f32) {
        let p = palette(ui.ctx());
        let host = self.host.clone();
        let Some(open) = &mut self.dev.open else { return };
        if open.read_at.is_none_or(|t| t.elapsed() > Duration::from_millis(400)) {
            open.read_at = Some(Instant::now());
            open.output = open.id.as_ref().map(|id| tail(&host.log_path(id))).unwrap_or_default();
        }
        ui.label(RichText::new(t("Консоль")).font(strong(14.0)));
        egui::Frame::new().inner_margin(Margin { right: 28, bottom: 14, ..Margin::ZERO }).show(ui, |ui| {
            egui::Frame::new().fill(p.side).stroke(Stroke::new(1.0_f32, p.line)).corner_radius(8).inner_margin(10).show(ui, |ui| {
                egui::ScrollArea::both().id_salt("console").max_height(height - 54.0).auto_shrink(false).stick_to_bottom(true).show(
                    ui,
                    |ui| {
                        if open.build.is_empty() && open.output.is_empty() {
                            let hint = t("Здесь появятся ошибки сборки и строки из ColertLog.");
                            ui.label(RichText::new(hint).small().color(p.muted));
                        }
                        for (text, color) in [(&open.build, p.muted), (&open.output, p.text)] {
                            for line in text.lines() {
                                let color = if line.contains("error:") { p.bad } else { color };
                                let line = RichText::new(line).monospace().color(color);
                                ui.add(egui::Label::new(line).extend().selectable(true));
                            }
                        }
                    },
                );
            });
        });
    }

    fn dev_build(&mut self, ctx: &egui::Context) {
        self.dev_save();
        // Файл могли поменять в другом редакторе: если тут правок нет, собираем то, что на диске.
        let Some(name) = self.dev.open.as_ref().map(|o| o.name.clone()) else { return };
        let read = self.host.drafts.read(&name).and_then(|text| {
            let parsed = Mod::from_bytes(text.as_bytes());
            if let Some(open) = &mut self.dev.open {
                open.text = text;
            }
            parsed
        });
        let m = match read {
            Ok(m) => m,
            Err(e) => return self.dev_report(&name, format!("error: {}", t(&format!("{e:#}")))),
        };
        let id = m.header.id.clone();
        if let Some(other) = self.installed.iter().find(|i| i.header.id == id && i.record.source != Source::Draft) {
            let text = t(&format!("error: id {id} уже занят: установлено «{}». Выберите другой", other.header.name));
            return self.dev_report(&name, text);
        }
        if let Some(open) = &mut self.dev.open {
            open.id = Some(id.clone());
        }
        self.dev_report(&name, String::new());
        self.mod_job(ctx, &id, move |host, progress| host.install(&m, Source::Draft, None, true, progress));
    }

    fn dev_report(&mut self, name: &str, text: String) {
        if let Some(open) = self.dev.open.as_mut().filter(|o| o.name == name) {
            open.build = text;
            open.read_at = None;
        }
    }

    /// Ошибки сборки показываем в консоли целиком. Возвращает true, если сообщение забрали.
    pub fn dev_result(&mut self, id: &str, result: &Result<String, Error>) -> bool {
        let Some(open) = self.dev.open.as_mut().filter(|o| o.id.as_deref() == Some(id)) else { return false };
        open.read_at = None;
        match result {
            Err(e) => {
                open.build = match e.downcast_ref::<CodeError>() {
                    Some(CodeError(log)) => log.replace("main.cpp:", &format!("{}.cpp:", open.name)),
                    None => format!("error: {}", t(&format!("{e:#}"))),
                };
                self.dev_visible()
            }
            Ok(_) => false,
        }
    }

    pub fn dev_deleted(&mut self, name: &str) {
        if self.dev.open.as_ref().is_some_and(|o| o.name == name) {
            self.dev.open = None;
        }
    }
}

fn draft_id(text: &str) -> Option<String> {
    colert_core::source::Header::parse(text).ok().map(|h| h.id)
}

/// Конец файла с выводом мода.
fn tail(path: &std::path::Path) -> String {
    let read = || -> std::io::Result<Vec<u8>> {
        let mut file = std::fs::File::open(path)?;
        let size = file.metadata()?.len();
        file.seek(SeekFrom::Start(size.saturating_sub(MAX_CONSOLE)))?;
        let mut data = Vec::new();
        file.take(MAX_CONSOLE).read_to_end(&mut data)?;
        Ok(data)
    };
    String::from_utf8_lossy(&read().unwrap_or_default()).into_owned()
}
