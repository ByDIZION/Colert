//! Окно Colert.

use crate::about::Updating;
use crate::dev::Dev;
use crate::i18n::{self, t};
use crate::photos::{self, Photos};
use crate::host::{Host, Message};
use crate::theme::{self, palette, strong};
use colert_core::catalog::{Catalog, Photo};
use colert_core::changes::{self, Change};
use colert_core::source::{Kind, Mod};
use colert_core::store::{Installed, Look, Source};
use colert_core::supervisor::Status;
use colert_core::update::Update;
use colert_core::Result;
use egui::{self, Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, TextureHandle};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Shelf(Kind),
    Installed,
    Dev,
    Settings,
    About,
}

pub enum Dialog {
    Link { text: String, loading: bool },
    Confirm { code: Box<Mod>, source: Source },
    Remove { id: String, name: String },
    RemoveCompiler,
    /// Удаление самого Colert.
    #[cfg(win)]
    Leave,
    RemoveDraft(String),
    /// История версий: название, список и версия, которая стоит сейчас.
    Changes { name: String, changes: Vec<Change>, current: Option<semver::Version> },
    /// Что нового в самом Colert.
    News(Update),
}

enum Action {
    Install(String),
    Select(String),
    Launch(String),
    Stop(String),
    Open(String),
    /// Настройки прямо в окне Colert.
    Tune(String),
    Shortcut { id: String, name: String, on: bool },
    Changes(String, Vec<Change>),
    Enable(String, bool),
    AskRemove(String, String),
}

/// Всё, что нужно странице: из каталога, а если там такого нет, то из установленного.
struct Item {
    id: String,
    name: String,
    kind: Kind,
    summary: String,
    description: String,
    author: String,
    version: String,
    license: String,
    homepage: String,
    photos: Vec<String>,
    changes: String,
}

// Большие буквы не встречаются в настоящих id, поэтому путаницы не будет.
const COMPILER: &str = "COMPILER";

pub struct Icon {
    pub texture: TextureHandle,
    /// Средний цвет значка, им окрашиваем обложку.
    color: Color32,
}

pub struct App {
    pub host: Arc<Host>,
    tx: Sender<Message>,
    rx: Receiver<Message>,
    page: Page,
    query: String,
    /// Что показывать в «Установленных». Пусто: всё.
    only: Option<Kind>,
    selected: Option<String>,
    /// Чьи настройки сейчас открыты вместо страницы.
    tuning: Option<String>,
    /// Чьё окно стоит внутри нашего: id, номер процесса и место.
    #[cfg(win)]
    docked: Option<(String, u32, [i32; 4])>,
    catalogs: HashMap<Kind, Arc<Catalog>>,
    loading: bool,
    notices: HashMap<Kind, String>,
    pub installed: Vec<Installed>,
    pub icons: HashMap<String, Icon>,
    /// Моды, с которыми идёт работа, и что именно происходит.
    pub busy: HashMap<String, String>,
    pub dev: Dev,
    pub updating: Updating,
    workshop: bool,
    photos: Photos,
    pub dialog: Option<Dialog>,
    toast: Option<(String, bool, Instant)>,
    #[cfg_attr(not(win), allow(dead_code))]
    autostart: bool,
}

impl App {
    pub fn new(ctx: &egui::Context, host: Arc<Host>) -> Self {
        theme::install(ctx);
        host.set_window(Some(ctx.clone()));
        let (tx, rx) = std::sync::mpsc::channel();
        let (workshop, language, look) = {
            let store = host.store();
            let s = store.settings();
            (s.workshop, s.language.clone(), s.look)
        };
        i18n::set(&language);
        theme::set_look(ctx, look);
        #[cfg(win)]
        let autostart = crate::win::autostart();
        #[cfg(not(win))]
        let autostart = false;
        let mut app = Self {
            host,
            tx,
            rx,
            page: Page::Shelf(Kind::Plugin),
            query: String::new(),
            only: None,
            selected: None,
            tuning: None,
            #[cfg(win)]
            docked: None,
            catalogs: HashMap::new(),
            loading: false,
            notices: HashMap::new(),
            installed: Vec::new(),
            icons: HashMap::new(),
            busy: HashMap::new(),
            dev: Dev::default(),
            updating: Updating::default(),
            workshop,
            photos: Photos::default(),
            dialog: None,
            toast: None,
            autostart,
        };
        app.refresh_installed(ctx);
        if !app.installed.is_empty() {
            app.page = Page::Installed;
        }
        app.reload_catalog(ctx);
        app
    }

    pub fn work(&self, ctx: &egui::Context, job: impl FnOnce(&Host, &Sender<Message>) -> Result<()> + Send + 'static) {
        let (host, tx, ctx) = (self.host.clone(), self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            if let Err(e) = job(&host, &tx) {
                let _ = tx.send(Message::Failed(e));
            }
            ctx.request_repaint();
        });
    }

    fn reload_catalog(&mut self, ctx: &egui::Context) {
        self.loading = true;
        self.notices.clear();
        self.work(ctx, |host, tx| {
            host.load_catalogs(tx);
            Ok(())
        });
    }

    fn refresh_installed(&mut self, ctx: &egui::Context) {
        self.installed = self.host.store().list();
        for p in &self.installed {
            let id = &p.header.id;
            if !self.icons.contains_key(id) {
                if let Some(t) = std::fs::read(p.dir.join("icon.png")).ok().and_then(|png| texture(ctx, id, &png)) {
                    self.icons.insert(id.clone(), t);
                }
            }
        }
    }

    pub fn say(&mut self, text: impl AsRef<str>, good: bool) {
        self.toast = Some((t(text.as_ref()), good, Instant::now()));
    }

    fn receive(&mut self, ctx: &egui::Context) {
        while let Ok(message) = self.rx.try_recv() {
            match message {
                Message::Catalog(kind, catalog) => self.set_catalog(ctx, kind, catalog),
                Message::CatalogFailed { kind, why, cached } => {
                    let shown = cached.is_some() || self.catalogs.contains_key(&kind);
                    if let Some(catalog) = cached {
                        self.set_catalog(ctx, kind, catalog);
                    }
                    let text = if shown { t(&format!("Нет связи, показан сохранённый список. {why}")) } else { why };
                    self.notices.insert(kind, text);
                }
                Message::CatalogsLoaded => self.loading = false,
                Message::Icon(id, png) => {
                    if let Some(t) = texture(ctx, &id, &png) {
                        self.icons.insert(id, t);
                    }
                }
                Message::Photo { id, photo, result } => self.photos.received(ctx, &id, &photo, result),
                Message::Candidate(code, source) => {
                    // Пользователь мог уже закрыть окно со ссылкой: тогда он передумал.
                    let cancelled = matches!(source, Source::Link(_)) && !matches!(self.dialog, Some(Dialog::Link { .. }));
                    if !cancelled {
                        self.dialog = Some(Dialog::Confirm { code, source });
                    }
                }
                Message::Progress { id, text } => {
                    if let Some(shown) = self.busy.get_mut(&id) {
                        *shown = text;
                    }
                }
                Message::Done { id, result } => {
                    self.busy.remove(&id);
                    self.refresh_installed(ctx);
                    if !self.dev_result(&id, &result) {
                        match result {
                            Ok(text) => self.say(text, true),
                            Err(e) => self.say(format!("{e:#}"), false),
                        }
                    }
                }
                Message::Checked(result) => self.update_checked(result),
                Message::UpdateProgress(text) => self.updating = Updating::Working(text),
                Message::Updated(result) => self.updated(result),
                Message::Failed(e) => {
                    if let Some(Dialog::Link { loading, .. }) = &mut self.dialog {
                        *loading = false;
                    }
                    self.say(format!("{e:#}"), false);
                }
            }
        }
    }

    fn set_catalog(&mut self, ctx: &egui::Context, kind: Kind, catalog: Catalog) {
        let catalog = Arc::new(catalog);
        self.catalogs.insert(kind, catalog.clone());
        self.photos.clear();
        self.work(ctx, move |_, tx| {
            for e in &catalog.index.items {
                if let Some(png) = catalog.fetch_icon(e) {
                    let _ = tx.send(Message::Icon(e.id.clone(), png));
                }
            }
            Ok(())
        });
    }

    /// Работа с одним модом в фоне. Пока она идёт, его кнопки заблокированы.
    pub fn mod_job(
        &mut self,
        ctx: &egui::Context,
        id: &str,
        job: impl FnOnce(&Host, &dyn Fn(&str)) -> Result<String> + Send + 'static,
    ) {
        if self.busy.contains_key(id) {
            return;
        }
        self.busy.insert(id.to_owned(), String::new());
        let (id, repaint) = (id.to_owned(), ctx.clone());
        self.work(ctx, move |host, tx| {
            let result = job(host, &|text| {
                let _ = tx.send(Message::Progress { id: id.clone(), text: text.into() });
                repaint.request_repaint();
            });
            let _ = tx.send(Message::Done { id, result });
            Ok(())
        });
    }

    pub fn stop_mod(&mut self, ctx: &egui::Context, id: &str) {
        let stop = id.to_owned();
        self.mod_job(ctx, id, move |host, _| {
            host.supervisor.stop(&stop);
            Ok(t("Остановлено").into())
        });
    }

    pub fn dev_visible(&self) -> bool {
        self.page == Page::Dev
    }

    pub fn ask_delete_draft(&mut self, name: &str) {
        self.dialog = Some(Dialog::RemoveDraft(name.into()));
    }

    fn open_file(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.work(ctx, move |_, tx| {
            let code = Mod::open(&path)?;
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let _ = tx.send(Message::Candidate(code.into(), Source::File(name)));
            Ok(())
        });
    }

    fn perform(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::Select(id) => self.selected = Some(id),
            Action::Install(id) => {
                let Some(catalog) = self.catalogs.values().find(|c| c.find(&id).is_some()).cloned() else { return };
                let entry_id = id.clone();
                self.mod_job(ctx, &id, move |host, progress| {
                    let entry = catalog.find(&entry_id).ok_or_else(|| colert_core::Error::msg("В каталоге этого больше нет"))?;
                    progress("Скачиваю код");
                    let code = catalog.fetch(entry)?;
                    host.install(&code, Source::Catalog, catalog.fetch_icon(entry), false, progress)
                });
            }
            Action::Launch(id) => {
                let Some(m) = self.installed.iter().find(|p| p.header.id == id).cloned() else { return };
                self.mod_job(ctx, &id, move |host, _| host.start(&m).map(|()| t(&format!("{}: работает", m.header.words(i18n::lang()).name))));
            }
            Action::Stop(id) => self.stop_mod(ctx, &id),
            Action::Open(id) => self.host.open_window(&id),
            Action::Tune(id) => self.tuning = Some(id),
            Action::Shortcut { id, name, on } => self.shortcut(&id, &name, on),
            Action::Changes(id, changes) => {
                let installed = self.installed.iter().find(|i| i.header.id == id).map(|i| i.header.clone());
                let entry = self.catalog_entry(&id).map(|(_, e)| e.words(i18n::lang()).name);
                let name = entry.or(installed.as_ref().map(|h| h.words(i18n::lang()).name)).unwrap_or(id);
                self.dialog = Some(Dialog::Changes { name, changes, current: installed.map(|h| h.version) });
            }
            Action::Enable(id, on) => {
                let saved = self.host.store().set_enabled(&id, on);
                if let Err(e) = saved {
                    self.say(format!("{e:#}"), false);
                }
                self.refresh_installed(ctx);
            }
            Action::AskRemove(id, name) => self.dialog = Some(Dialog::Remove { id, name }),
        }
    }
}

impl App {
    pub fn update(&mut self, ctx: &egui::Context) {
        self.receive(ctx);
        if self.host.take_leave() {
            #[cfg(win)]
            {
                self.dialog = Some(Dialog::Leave);
            }
        }
        let p = palette(ctx);
        ctx.layer_painter(egui::LayerId::background()).rect_filled(ctx.content_rect(), 0.0, p.side);

        egui::SidePanel::left("menu")
            .exact_width(204.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(p.side).inner_margin(Margin::symmetric(12, 18)))
            .show(ctx, |ui| self.menu(ui));

        // Страница лежит на фоне меню островом с круглыми углами.
        const GAP: f32 = 8.0;
        let mut island = ctx.available_rect().shrink(GAP);
        island.min.x -= GAP;
        if self.tuning.as_ref().is_some_and(|id| self.host.supervisor.status(id) != Status::Running) {
            self.tuning = None;
        }
        let mut place = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.ground).outer_margin(Margin { left: 0, right: 8, top: 8, bottom: 8 }).inner_margin(if self.tuning.is_none() && matches!(self.page, Page::Shelf(_) | Page::Installed) {
                Margin::ZERO
            } else {
                Margin { left: 28, right: 0, top: 24, bottom: 0 }
            }))
            .show(ctx, |ui| {
                let mut action = None;
                match self.page {
                    _ if self.tuning.is_some() => place = Some(self.tuning_page(ui)),
                    Page::Shelf(_) | Page::Installed => self.library(ui, &mut action),
                    Page::Dev => self.dev_page(ui),
                    Page::Settings => self.settings_page(ui),
                    Page::About => self.about_page(ui),
                }
                if let Some(action) = action {
                    self.perform(ctx, action);
                }
                // Углы закрываем рамкой цвета меню: обрезать содержимое по кругу egui не умеет.
                ui.painter()
                    .with_clip_rect(egui::Rect::EVERYTHING)
                    .rect_stroke(island, 14.0, egui::Stroke::new(GAP, p.side), egui::StrokeKind::Outside);
            });

        self.photos.viewer(ctx);
        self.dialogs(ctx);
        self.file_drop(ctx);
        self.show_toast(ctx);
        self.dock(ctx, place);
    }

    pub fn closing(&mut self) {
        self.dev_save();
        #[cfg(win)]
        if let Some((id, ..)) = self.docked.take() {
            self.host.supervisor.tell(&id, "undock", |_| {});
            crate::win::wait_undocked(self.host.handle());
        }
    }

    /// Просит плагин поставить свои настройки в отведённое место или забрать их.
    #[cfg(win)]
    fn dock(&mut self, ctx: &egui::Context, place: Option<egui::Rect>) {
        // Чужое окно лежит поверх нашего и закрыло бы вопросы и подсказки.
        let covered = self.dialog.is_some() || ctx.input(|i| !i.raw.hovered_files.is_empty());
        let wanted = place.filter(|_| !covered).and_then(|rect| {
            let id = self.tuning.clone()?;
            let pid = self.host.supervisor.pid(&id)?;
            let pixels = |v: f32| (v * ctx.pixels_per_point()).round() as i32;
            Some((id, pid, [pixels(rect.min.x), pixels(rect.min.y), pixels(rect.width()), pixels(rect.height())]))
        });
        if wanted == self.docked {
            return;
        }
        if let Some((old, ..)) = &self.docked {
            if wanted.as_ref().is_none_or(|(id, ..)| id != old) {
                self.host.supervisor.tell(old, "undock", |_| {});
            }
        }
        if let Some((id, _, [x, y, w, h])) = &wanted {
            self.host.supervisor.tell(id, &format!("dock {} {x} {y} {w} {h}", self.host.handle()), |_| {});
        }
        self.docked = wanted;
    }

    #[cfg(not(win))]
    fn dock(&mut self, _: &egui::Context, _: Option<egui::Rect>) {}

    /// Страница с настройками плагина. Возвращает место, куда он поставит своё окно.
    fn tuning_page(&mut self, ui: &mut egui::Ui) -> egui::Rect {
        let p = palette(ui.ctx());
        let id = self.tuning.clone().unwrap_or_default();
        let name = self.installed.iter().find(|i| i.header.id == id).map(|i| i.header.words(i18n::lang()).name).unwrap_or_default();
        ui.horizontal(|ui| {
            if ui.button(t("Вернуться")).clicked() {
                self.tuning = None;
            }
            ui.add_space(6.0);
            self.icon(ui, &id, &name, 28.0);
            ui.label(RichText::new(name).font(strong(17.0)).color(p.text));
        });
        ui.add_space(8.0);
        let mut place = ui.available_rect_before_wrap();
        place.max.x -= 28.0;
        place.max.y -= 20.0;
        place
    }

    #[cfg_attr(not(win), allow(unused_variables))]
    fn shortcut(&mut self, id: &str, name: &str, on: bool) {
        #[cfg(win)]
        if on {
            match crate::setup::add_shortcut(&self.host.home, id, name) {
                Ok(link) => {
                    self.save(|s| drop(s.shortcuts.insert(id.to_owned(), link)));
                    self.say("Ярлык на рабочем столе", true);
                }
                Err(e) => self.say(e, false),
            }
        } else {
            if let Some(link) = self.host.store().settings().shortcuts.get(id) {
                let _ = std::fs::remove_file(link);
            }
            self.save(|s| drop(s.shortcuts.remove(id)));
        }
    }
}

// Страницы

impl App {
    fn menu(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui.ctx());
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(RichText::new("Colert").font(strong(21.0)));
        });
        ui.add_space(16.0);
        let updates = self.installed.iter().filter(|i| self.update_for(i).is_some()).count();
        let installed = if updates > 0 { t(&format!("Установленные ({updates})")) } else { t("Установленные").to_owned() };
        self.menu_item(ui, Page::Installed, &installed);
        divider(ui, 7.0);
        self.menu_item(ui, Page::Shelf(Kind::Plugin), Kind::Plugin.plural());
        self.menu_item(ui, Page::Shelf(Kind::Utility), Kind::Utility.plural());
        if self.workshop {
            self.menu_item(ui, Page::Dev, "Мастерская");
        }
        divider(ui, 7.0);
        self.menu_item(ui, Page::Settings, "Настройки");
        self.menu_item(ui, Page::About, "О программе");
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.label(RichText::new(t("Или перетащите сюда\nфайл .cpp")).small().color(p.muted));
            ui.add_space(2.0);
            let wide = egui::vec2(ui.available_width(), 34.0);
            if ui.add(egui::Button::new(t("Выбрать файл")).min_size(wide)).clicked() {
                self.work(ui.ctx(), |_, tx| {
                    let picked = rfd::FileDialog::new().add_filter(t("Код для Colert"), &["cpp"]).pick_file();
                    if let Some(path) = picked {
                        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        let _ = tx.send(Message::Candidate(Mod::open(&path)?.into(), Source::File(name)));
                    }
                    Ok(())
                });
            }
            if ui.add(egui::Button::new(t("Добавить по ссылке")).min_size(wide)).clicked() {
                self.dialog = Some(Dialog::Link { text: String::new(), loading: false });
            }
        });
    }

    fn menu_item(&mut self, ui: &mut egui::Ui, page: Page, title: &str) {
        let p = palette(ui.ctx());
        let on = self.page == page;
        let text = RichText::new(t(title)).color(if on { p.text } else { p.muted });
        let button = egui::Button::new(text)
            .fill(if on { p.raised } else { Color32::TRANSPARENT })
            .min_size(egui::vec2(ui.available_width(), 36.0));
        // Кнопки egui центрируют текст, а в меню он нужен слева.
        if ui.with_layout(Layout::top_down_justified(Align::Min), |ui| ui.add(button)).inner.clicked() {
            self.dev_save();
            if !on {
                self.selected = None;
            }
            self.tuning = None;
            self.page = page;
        }
    }

    /// Список слева, страница выбранного справа.
    fn library(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        let p = palette(ui.ctx());
        let items = self.items();
        let chosen = items.iter().find(|i| Some(&i.id) == self.selected.as_ref()).or(items.first());
        egui::SidePanel::left("list")
            .exact_width((ui.available_width() * 0.28).clamp(240.0, 300.0))
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(p.ground).inner_margin(Margin { left: 16, right: 10, top: 18, bottom: 0 }))
            .show_inside(ui, |ui| self.list(ui, &items, chosen.map(|i| i.id.as_str()), action));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.card)).show_inside(ui, |ui| match chosen {
            Some(item) => self.details(ui, item, action),
            None => self.nothing(ui),
        });
    }

    fn items(&self) -> Vec<Item> {
        match self.page {
            Page::Shelf(kind) => self.catalogs.get(&kind).map(|c| c.search(&self.query)).unwrap_or_default().into_iter().map(from_catalog).collect(),
            _ => {
                let query = self.query.to_lowercase();
                self.installed.iter().map(from_installed)
                    .filter(|i| self.only.is_none_or(|kind| i.kind == kind) && i.name.to_lowercase().contains(query.trim()))
                    .collect()
            }
        }
    }

    fn list(&mut self, ui: &mut egui::Ui, items: &[Item], chosen: Option<&str>, action: &mut Option<Action>) {
        let p = palette(ui.ctx());
        ui.horizontal(|ui| {
            let search = egui::TextEdit::singleline(&mut self.query)
                .hint_text(RichText::new(t("Найти")).color(p.muted))
                .margin(Margin::symmetric(12, 8))
                .desired_width(ui.available_width() - if matches!(self.page, Page::Shelf(_)) { 136.0 } else { 24.0 });
            ui.add(search);
            if matches!(self.page, Page::Shelf(_)) {
                if self.loading {
                    ui.spinner();
                } else if ui.button(t("Обновить")).clicked() {
                    self.reload_catalog(ui.ctx());
                }
            }
        });
        if let Page::Shelf(kind) = self.page {
            if let Some(why) = self.notices.get(&kind) {
                ui.label(RichText::new(t(why)).small().color(p.muted));
            }
        } else {
            ui.add_space(4.0);
            tabs(ui, &mut self.only, &[(None, "Все"), (Some(Kind::Plugin), "Плагины"), (Some(Kind::Utility), "Утилиты")]);
            ui.add_space(2.0);
        }
        ui.add_space(4.0);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for item in items {
                let on = chosen == Some(item.id.as_str());
                let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 58.0), Sense::click());
                if on || response.hovered() || response.has_focus() {
                    ui.painter().rect_filled(rect, 8, if on { p.raised } else { p.card });
                }
                let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(9.0, 9.0))).layout(Layout::left_to_right(Align::Center)));
                self.icon(&mut row, &item.id, &item.name, 40.0);
                row.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.add_space(1.0);
                    ui.add(egui::Label::new(RichText::new(&item.name).font(strong(14.5))).truncate());
                    let (text, color) = self.state(&item.id, p);
                    ui.add(egui::Label::new(RichText::new(text.unwrap_or_else(|| item.author.clone())).small().color(color)).truncate());
                });
                response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, &item.name));
                if response.clicked() {
                    *action = Some(Action::Select(item.id.clone()));
                }
            }
        });
    }

    /// Короткое состояние для списка.
    fn state(&self, id: &str, p: theme::Palette) -> (Option<String>, Color32) {
        if self.busy.contains_key(id) {
            return (Some(t("Устанавливается").into()), p.accent);
        }
        let Some(installed) = self.installed.iter().find(|i| i.header.id == id) else { return (None, p.muted) };
        if self.update_for(installed).is_some() {
            return (Some(t("Есть обновление").into()), p.accent);
        }
        match self.host.supervisor.status(id) {
            Status::Running => (Some(t("Работает").into()), p.good),
            Status::Stopped => (Some(t("Остановлено").into()), p.muted),
            Status::Failed(_) => (Some(t("Ошибка").into()), p.bad),
        }
    }

    fn nothing(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui.ctx());
        let text = match self.page {
            _ if self.loading => t("Загружаю список"),
            _ if !self.query.trim().is_empty() => t("Ничего не нашлось. Попробуйте другое слово."),
            Page::Shelf(kind) if !self.catalogs.contains_key(&kind) => t("Список не загрузился. Нажмите «Обновить»."),
            Page::Shelf(Kind::Plugin) => t("Плагинов пока нет."),
            Page::Shelf(Kind::Utility) => t("Утилит пока нет. Они появятся здесь, когда их выложат."),
            _ if !self.installed.is_empty() && self.only == Some(Kind::Plugin) => t("Плагины вы пока не ставили."),
            _ if !self.installed.is_empty() && self.only == Some(Kind::Utility) => t("Утилиты вы пока не ставили."),
            _ => t("Здесь появится всё, что вы установите."),
        };
        ui.centered_and_justified(|ui| ui.label(RichText::new(text).color(p.muted)));
    }

    fn details(&mut self, ui: &mut egui::Ui, item: &Item, action: &mut Option<Action>) {
        let p = palette(ui.ctx());
        egui::ScrollArea::vertical().id_salt(&item.id).auto_shrink(false).show(ui, |ui| {
            // Обложка цвета значка. Название стоит под ней, чтобы читалось на любом фоне.
            let (cover, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 132.0), Sense::hover());
            let color = self.icons.get(&item.id).map_or(p.raised, |i| i.color);
            paint_cover(ui, cover, color, p.card);
            let icon = egui::Rect::from_min_size(cover.left_bottom() + egui::vec2(28.0, -58.0), egui::Vec2::splat(92.0));
            ui.painter().rect_filled(icon.expand(5.0), 25, p.card);
            self.icon(&mut ui.new_child(egui::UiBuilder::new().max_rect(icon)), &item.id, &item.name, 92.0);
            // Снимки каталога проверены вместе с кодом. У остального берём ссылки из паспорта.
            let entry = self.catalog_entry(&item.id).filter(|(_, e)| !e.photos.is_empty());
            let (catalog, photos) = match entry {
                Some((catalog, entry)) => (Some(catalog.clone()), entry.photos.clone()),
                None => (None, item.photos.iter().map(|url| Photo::link(url)).collect()),
            };
            let side = if photos.is_empty() { 0.0 } else { photos::SMALL.x + 28.0 };
            let text = (ui.available_width() - 56.0 - side).min(720.0);
            egui::Frame::new().inner_margin(Margin { left: 28, right: 28, top: 38, bottom: 28 }).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 28.0;
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.set_width(text);
                        self.about_item(ui, item, action);
                    });
                    if !photos.is_empty() {
                        ui.vertical(|ui| {
                            for photo in self.photos.column(ui, &item.id, &photos) {
                                let (catalog, id) = (catalog.clone(), item.id.clone());
                                self.work(ui.ctx(), move |host, tx| {
                                    let cache = host.home.join("cache");
                                    let result = match catalog {
                                        Some(catalog) => match catalog.find(&id) {
                                            Some(entry) => catalog.fetch_photo(entry, &photo, &cache),
                                            None => photo.fetch(&cache),
                                        },
                                        None => photo.fetch(&cache),
                                    };
                                    let _ = tx.send(Message::Photo { id, photo, result });
                                    Ok(())
                                });
                            }
                        });
                    }
                });
            });
        });
    }

    fn catalog_entry(&self, id: &str) -> Option<(&Arc<Catalog>, &colert_core::catalog::Entry)> {
        self.catalogs.values().find_map(|c| Some((c, c.find(id)?)))
    }

    fn about_item(&mut self, ui: &mut egui::Ui, item: &Item, action: &mut Option<Action>) {
        let p = palette(ui.ctx());
        ui.heading(&item.name);
        ui.label(RichText::new(&item.summary).color(p.muted));
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| self.controls(ui, item, action));
        ui.add_space(12.0);
        if !item.description.is_empty() {
            crate::rich::show(ui, &item.description);
            ui.add_space(12.0);
        }
        let mut rows = vec![
            (t("Автор"), item.author.clone()),
            (t("Версия"), item.version.clone()),
            (t("Лицензия"), item.license.clone()),
        ];
        if self.page == Page::Installed {
            rows.insert(0, (t("Тип"), t(item.kind.title())));
        }
        if let Some(installed) = self.installed.iter().find(|i| i.header.id == item.id) {
            rows.push((t("Откуда"), match &installed.record.source {
                Source::Catalog => t("Каталог Colert").to_owned(),
                Source::Link(url) => url.clone(),
                Source::File(name) => t(&format!("Файл {name}")),
                Source::Draft => t("Ваша мастерская").to_owned(),
            }));
        }
        facts(ui, &rows);
        if !item.homepage.is_empty() {
            link(ui, "Страница проекта", &item.homepage);
        }
    }

    fn settings_page(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui.ctx());
        ui.heading(t("Настройки"));
        ui.add_space(10.0);
        scroll(ui, |ui| {
            ui.set_max_width(620.0);
            let hint = |ui: &mut egui::Ui, text: &str| {
                ui.label(RichText::new(t(text)).small().color(p.muted));
                ui.add_space(18.0);
            };
            let title = |ui: &mut egui::Ui, text: &str| ui.label(RichText::new(t(text)).font(strong(15.0)));

            title(ui, "Язык");
            let mut language = if i18n::english() { "en" } else { "ru" };
            if choice(ui, &mut language, &[("ru", "Русский"), ("en", "English")]) {
                i18n::set(language);
                self.save(|s| s.language = language.to_owned());
                self.work(ui.ctx(), |host, _| {
                    host.restart_running();
                    Ok(())
                });
            }
            hint(ui, "Плагины и утилиты тоже переключатся, если автор их перевёл.");

            title(ui, "Тема");
            let mut look = self.host.store().settings().look;
            let looks = [(Look::Light, "Светлая"), (Look::Dark, "Тёмная"), (Look::Auto, "Авто")];
            if choice(ui, &mut look, &looks) {
                theme::set_look(ui.ctx(), look);
                self.save(|s| s.look = look);
            }
            hint(ui, "Авто: как в Windows.");

            #[cfg(win)]
            {
                title(ui, "Запуск");
                let mut on = self.autostart;
                if check(ui, &mut on, "Запускать Colert вместе с Windows") {
                    match crate::win::set_autostart(on) {
                        Ok(()) => self.autostart = on,
                        Err(e) => self.say(e, false),
                    }
                }
                hint(ui, "Окно при этом не открывается, плагины включаются сами. Если закрыть окно, Colert останется в трее.");
            }

            title(ui, "Для разработчиков");
            let mut on = self.workshop;
            if check(ui, &mut on, "Показывать мастерскую") {
                self.workshop = on;
                self.save(|s| s.workshop = on);
            }
            hint(ui, "Мастерская это редактор кода и консоль, чтобы писать свои плагины и утилиты.");

            title(ui, "Файлы");
            ui.horizontal(|ui| {
                if ui.button(t("Открыть папку Colert")).clicked() {
                    let _ = open::that_detached(&self.host.home);
                }
                if ui.button(t("Удалить компилятор")).clicked() {
                    self.dialog = Some(Dialog::RemoveCompiler);
                }
            });
            hint(ui, "Компилятор собирает плагины и утилиты при установке. Он занимает больше 300 МБ.");

            #[cfg(win)]
            {
                title(ui, "Программа");
                if ui.button(t("Удалить или переустановить")).clicked() {
                    self.dialog = Some(Dialog::Leave);
                }
                hint(ui, "Colert спросит, стереть всё или поставить программу заново с вашими плагинами и настройками.");
            }
        });
    }

    fn save(&mut self, edit: impl FnOnce(&mut colert_core::store::Settings)) {
        let saved = self.host.store().change(edit);
        if let Err(e) = saved {
            self.say(format!("{e:#}"), false);
        }
    }
}

// Части страниц

impl App {
    fn installed_from_catalog(&self, id: &str) -> bool {
        self.installed.iter().any(|i| i.header.id == id && i.record.source == Source::Catalog)
    }

    fn update_for(&self, plugin: &Installed) -> Option<String> {
        let entry = self.catalogs.values().find_map(|c| c.find(&plugin.header.id))?;
        // Поставленное из чужого источника не подменяем каталожным без спроса.
        (plugin.record.source == Source::Catalog && entry.version > plugin.header.version)
            .then(|| entry.version.to_string())
    }

    fn icon(&self, ui: &mut egui::Ui, id: &str, name: &str, size: f32) {
        let p = palette(ui.ctx());
        let radius = CornerRadius::same((size * 0.22) as u8);
        match self.icons.get(id) {
            Some(t) => {
                ui.add(egui::Image::new((t.texture.id(), egui::Vec2::splat(size))).corner_radius(radius));
            }
            None => {
                let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size), Sense::hover());
                ui.painter().rect_filled(rect, radius, p.raised);
                let letter = name.chars().next().unwrap_or('?').to_uppercase().to_string();
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, letter, strong(size * 0.45), p.muted);
            }
        }
    }

    fn controls(&mut self, ui: &mut egui::Ui, item: &Item, action: &mut Option<Action>) {
        let p = palette(ui.ctx());
        let id = item.id.as_str();
        // В каталоге история полнее: там уже есть версия, до которой можно обновиться.
        let changes = match self.catalog_entry(id) {
            Some((_, e)) if e.version.to_string() == item.version || self.installed_from_catalog(id) => e.words(i18n::lang()).changes,
            _ => item.changes.clone(),
        };
        let changes = changes::parse(&changes);
        if let Some(text) = self.busy.get(id) {
            ui.spinner();
            ui.label(RichText::new(t(text)).color(p.muted));
            return;
        }
        let Some(plugin) = self.installed.iter().find(|i| i.header.id == id).cloned() else {
            if primary(ui, t("Установить")).clicked() {
                *action = Some(Action::Install(id.into()));
            }
            changes_button(ui, id, changes, action);
            return;
        };
        if let Some(version) = self.update_for(&plugin) {
            if primary(ui, &t(&format!("Обновить до {version}"))).clicked() {
                *action = Some(Action::Install(id.into()));
            }
        }
        // Поставили файлом или по ссылке, а потом то же самое появилось в каталоге: без этого обновлений не было бы.
        let own = plugin.record.source != Source::Catalog;
        let hint = "Сейчас стоит копия из файла или по ссылке, она не обновляется. Настройки сохранятся";
        if own && self.catalog_entry(id).is_some() && ui.button(t("Взять из каталога")).on_hover_text(t(hint)).clicked() {
            *action = Some(Action::Install(id.into()));
        }
        let status = self.host.supervisor.status(id);
        if status == Status::Running {
            let title = if item.kind == Kind::Plugin { "Настроить" } else { "Показать окно" };
            if plugin.embeds {
                if primary(ui, t("Настроить")).clicked() {
                    *action = Some(Action::Tune(id.into()));
                }
            } else if plugin.opens && primary(ui, t(title)).clicked() {
                *action = Some(Action::Open(id.into()));
            }
            if ui.button(t("Остановить")).clicked() {
                *action = Some(Action::Stop(id.into()));
            }
        } else if ui.button(t("Запустить")).clicked() {
            *action = Some(Action::Launch(id.into()));
        }
        if ui.button(t("Удалить")).clicked() {
            *action = Some(Action::AskRemove(id.into(), item.name.clone()));
        }
        changes_button(ui, id, changes, action);
        if cfg!(win) && item.kind == Kind::Utility && plugin.opens {
            // Ярлык могли стереть прямо с рабочего стола.
            let there = self.host.store().settings().shortcuts.get(id).is_some_and(|link| link.exists());
            if ui.button(if there { t("Убрать ярлык") } else { t("Ярлык на рабочий стол") }).clicked() {
                *action = Some(Action::Shortcut { id: id.into(), name: item.name.clone(), on: !there });
            }
        }
        let mut on = plugin.record.enabled;
        if check(ui, &mut on, "Включать вместе с Colert") {
            *action = Some(Action::Enable(id.into(), on));
        }
        if let Status::Failed(why) = status {
            ui.label(RichText::new(t("Ошибка")).color(p.bad)).on_hover_text(t(&why));
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.dialog.take() else { return };
        let p = palette(ctx);
        let mut keep = true;
        #[cfg_attr(not(win), allow(unused_mut))]
        let mut cancelled = false;
        let modal = egui::Modal::new(egui::Id::new("dialog"))
            .frame(egui::Frame::window(&ctx.style()).inner_margin(22))
            .show(ctx, |ui| {
            ui.set_width(460.0);
            match &mut dialog {
                Dialog::Link { text, loading } => {
                    ui.label(RichText::new(t("Добавить по ссылке")).font(strong(18.0)));
                    ui.label(t("Подойдёт прямая ссылка на файл .cpp, в том числе со страницы файла на GitHub."));
                    let field = egui::TextEdit::singleline(text)
                        .hint_text(RichText::new(t("https://github.com/автор/репозиторий/blob/main/main.cpp")).color(p.muted))
                        .margin(Margin::symmetric(12, 8))
                        .desired_width(f32::INFINITY);
                    let field = ui.add_enabled(!*loading, field);
                    if text.is_empty() && !*loading {
                        field.request_focus();
                    }
                    let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.add_space(6.0);
                    buttons(ui, &mut keep, |ui| {
                        if *loading {
                            ui.spinner();
                        } else if primary(ui, t("Продолжить")).clicked() || enter {
                            *loading = true;
                            let link = text.trim().to_owned();
                            self.work(ui.ctx(), move |_, tx| {
                                let code = colert_core::download::fetch_link(&link)?;
                                let _ = tx.send(Message::Candidate(code.into(), Source::Link(link)));
                                Ok(())
                            });
                        }
                        true
                    });
                }
                Dialog::Confirm { code, source } => {
                    let m = &code.header;
                    let words = m.words(i18n::lang());
                    let known = self.catalogs.values().any(|c| c.vouches_for(code));
                    let old = self.installed.iter().find(|i| i.header.id == m.id).cloned();
                    let title = match &old {
                        Some(_) => t(&format!("Заменить {}?", words.name)),
                        None => t(&format!("Установить {}?", words.name)),
                    };
                    ui.label(RichText::new(title).font(strong(18.0)));
                    ui.label(&words.summary);
                    let mut rows = vec![
                        (t("Тип"), m.kind.title().to_owned()),
                        (t("Автор"), m.author.clone()),
                        (t("Версия"), m.version.to_string()),
                        (t("Код"), file_size(code.text.len() as u64)),
                        match &*source {
                            Source::Link(url) => (t("Ссылка"), url.clone()),
                            Source::File(name) => (t("Файл"), name.clone()),
                            _ => (t("Источник"), "Colert".into()),
                        },
                    ];
                    if let Some(old) = &old {
                        rows.push((t("Сейчас стоит"), format!("{}, {}", old.header.version, old.header.author)));
                    }
                    facts(ui, &rows);
                    ui.add_space(4.0);
                    if known {
                        ui.label(RichText::new(t("Этот код есть в каталоге Colert, он не изменён.")).color(p.good));
                    } else {
                        let warning = t("Этого кода нет в каталоге, его никто не проверял. Он получит такой же \
                                       доступ к компьютеру, как любая программа. Ставьте его, только если доверяете автору.");
                        ui.label(RichText::new(warning).color(p.bad));
                    }
                    ui.add_space(6.0);
                    buttons(ui, &mut keep, |ui| {
                        if primary(ui, if old.is_some() { t("Заменить") } else { t("Установить") }).clicked() {
                            let (code, source, id) = (code.clone(), source.clone(), m.id.clone());
                            self.mod_job(ui.ctx(), &id, move |host, progress| {
                                host.install(&code, source, None, false, progress)
                            });
                            self.page = if known { Page::Shelf(m.kind) } else { Page::Installed };
                            self.selected = Some(id);
                            self.query.clear();
                            return false;
                        }
                        if ui.button(t("Показать код")).clicked() {
                            // Как .txt: чтобы открылся текстовый редактор, а не среда разработки.
                            let path = self.host.home.join("staging").join(format!("{}.txt", m.id));
                            if std::fs::write(&path, code.text.as_bytes()).is_ok() {
                                let _ = open::that_detached(path);
                            }
                        }
                        true
                    });
                }
                Dialog::Remove { id, name } => {
                    ui.label(RichText::new(t(&format!("Удалить {name}?"))).font(strong(18.0)));
                    ui.label(t("С компьютера сотрётся всё: код, настройки и сохранённые данные."));
                    ui.add_space(6.0);
                    buttons(ui, &mut keep, |ui| {
                        if ui.button(RichText::new(t("Удалить")).color(p.bad)).clicked() {
                            let (id, name) = (id.clone(), name.clone());
                            self.mod_job(ui.ctx(), &id.clone(), move |host, _| {
                                host.supervisor.stop(&id);
                                host.store().remove(&id)?;
                                Ok(t(&format!("{name}: удалено")))
                            });
                            return false;
                        }
                        true
                    });
                }
                Dialog::RemoveCompiler => {
                    ui.label(RichText::new(t("Удалить компилятор?")).font(strong(18.0)));
                    ui.label(t("Установленное продолжит работать. При следующей установке или обновлении компилятор скачается снова (97 МБ)."));
                    ui.add_space(6.0);
                    buttons(ui, &mut keep, |ui| {
                        if ui.button(RichText::new(t("Удалить")).color(p.bad)).clicked() {
                            self.mod_job(ui.ctx(), COMPILER, |host, _| {
                                host.remove_compiler()?;
                                Ok(t("Компилятор удалён").into())
                            });
                            return false;
                        }
                        true
                    });
                }
                #[cfg(win)]
                Dialog::Leave => {
                    ui.label(RichText::new(t("Удалить Colert?")).font(strong(18.0)));
                    ui.add_space(6.0);
                    if crate::setup::installed()
                        && option(ui, t("Переустановить"), t("Программа поставится заново. Плагины, утилиты и настройки останутся."), p.text)
                    {
                        keep = false;
                        self.say("Готовлю переустановку", true);
                        self.work(ui.ctx(), |_, _| Ok(crate::setup::reinstall(&Host::installer()?)?));
                    }
                    let all = "Плагины вернут Windows прежний вид. Сотрутся программа, плагины, утилиты, их настройки и данные.";
                    if option(ui, t("Удалить полностью"), t(all), p.bad) {
                        keep = false;
                        if let Err(e) = crate::setup::leave() {
                            self.say(format!("Не удалось запустить: {e}"), false);
                        }
                    }
                    ui.add_space(6.0);
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        if ui.button(t("Отмена")).clicked() {
                            keep = false;
                            cancelled = true;
                        }
                    });
                }
                Dialog::Changes { name, changes, current } => {
                    ui.label(RichText::new(t(&format!("Изменения: {name}"))).font(strong(18.0)));
                    egui::ScrollArea::vertical().max_height(380.0).auto_shrink([false, true]).show(ui, |ui| {
                        for change in changes.iter() {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(change.version.to_string()).font(strong(15.0)));
                                ui.label(RichText::new(&change.note).small().color(p.muted));
                                match current {
                                    Some(v) if change.version > *v => drop(ui.label(RichText::new(t("Новое")).small().color(p.accent))),
                                    Some(v) if change.version == *v => drop(ui.label(RichText::new(t("Стоит у вас")).small().color(p.good))),
                                    _ => {}
                                }
                            });
                            for line in &change.lines {
                                ui.horizontal_top(|ui| {
                                    ui.label(RichText::new("•").color(p.muted));
                                    ui.vertical(|ui| crate::rich::show(ui, line));
                                });
                            }
                        }
                    });
                    ui.add_space(6.0);
                    close(ui, &mut keep);
                }
                Dialog::News(update) => {
                    ui.label(RichText::new(format!("Colert {}", update.version)).font(strong(18.0)));
                    egui::ScrollArea::vertical().max_height(380.0).auto_shrink([false, true]).show(ui, |ui| {
                        crate::rich::show(ui, &update.notes.replace("**", ""));
                    });
                    ui.add_space(6.0);
                    close(ui, &mut keep);
                }
                Dialog::RemoveDraft(name) => {
                    ui.label(RichText::new(t(&format!("Удалить {name}.cpp?"))).font(strong(18.0)));
                    ui.label(t("Файл с кодом исчезнет насовсем. Если вы его уже собрали, программа останется в «Установленных»."));
                    ui.add_space(6.0);
                    buttons(ui, &mut keep, |ui| {
                        if ui.button(RichText::new(t("Удалить")).color(p.bad)).clicked() {
                            match self.host.drafts.delete(name) {
                                Ok(()) => self.dev_deleted(name),
                                Err(e) => self.say(format!("{e:#}"), false),
                            }
                            return false;
                        }
                        true
                    });
                }
            }
        });
        let dismissed = modal.should_close();
        if keep && !dismissed {
            self.dialog = Some(dialog);
        } else if (cancelled || dismissed) && self.host.visiting() {
            self.host.request_quit(); // Colert открывали только ради вопроса об удалении
        }
    }

    fn file_drop(&mut self, ctx: &egui::Context) {
        let p = palette(ctx);
        let (hovering, dropped) = ctx.input(|i| (!i.raw.hovered_files.is_empty(), i.raw.dropped_files.clone()));
        if hovering {
            let screen = ctx.content_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("drop")));
            painter.rect_filled(screen, 0, p.ground.gamma_multiply(0.92));
            painter.rect_stroke(screen.shrink(16.0), 14, Stroke::new(2.0_f32, p.accent), egui::StrokeKind::Inside);
            painter.text(screen.center(), egui::Align2::CENTER_CENTER, t("Отпустите файл, чтобы установить"), strong(22.0), p.text);
        }
        match &dropped[..] {
            [] => {}
            [one] => {
                if let Some(path) = one.path.clone() {
                    self.open_file(ctx, path);
                }
            }
            _ => self.say("Перетаскивайте по одному файлу", false),
        }
    }

    fn show_toast(&mut self, ctx: &egui::Context) {
        let p = palette(ctx);
        let Some((text, good, since)) = &self.toast else { return };
        let left = Duration::from_secs(if *good { 4 } else { 9 }).saturating_sub(since.elapsed());
        if left.is_zero() {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(left);
        let shown = egui::Area::new(egui::Id::new("toast"))
            .order(egui::Order::Tooltip)
            .sense(Sense::click())
            .anchor(egui::Align2::RIGHT_BOTTOM, [-20.0, -20.0])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.raised)
                    .stroke(Stroke::new(1.0_f32, if *good { p.good } else { p.bad }))
                    .corner_radius(9)
                    .inner_margin(Margin::symmetric(16, 11))
                    .show(ui, |ui| {
                        ui.set_max_width(420.0);
                        ui.label(text);
                    });
            });
        if shown.response.clicked() {
            self.toast = None;
        }
    }
}

fn from_catalog(e: &colert_core::catalog::Entry) -> Item {
    let words = e.words(i18n::lang());
    Item {
        id: e.id.clone(),
        name: words.name,
        kind: e.kind,
        summary: words.summary,
        description: words.description,
        author: e.author.clone(),
        version: e.version.to_string(),
        license: e.license.clone(),
        homepage: e.homepage.clone(),
        photos: Vec::new(),
        changes: words.changes,
    }
}

fn from_installed(i: &Installed) -> Item {
    let h = &i.header;
    let words = h.words(i18n::lang());
    Item {
        id: h.id.clone(),
        name: words.name,
        kind: h.kind,
        summary: words.summary,
        description: words.description,
        author: h.author.clone(),
        version: h.version.to_string(),
        license: h.license.clone(),
        homepage: h.homepage.clone(),
        photos: h.photos.clone(),
        changes: words.changes,
    }
}

/// Обложка: цвет значка сверху растворяется в фоне страницы.
fn paint_cover(ui: &egui::Ui, rect: egui::Rect, color: Color32, ground: Color32) {
    let mix = |a: Color32, b: Color32, t: f32| a.lerp_to_gamma(b, t);
    let mut mesh = egui::Mesh::default();
    for (at, color) in [
        (rect.left_top(), mix(color, ground, 0.1)),
        (rect.right_top(), mix(color, ground, 0.45)),
        (rect.right_bottom(), mix(color, ground, 0.85)),
        (rect.left_bottom(), mix(color, ground, 0.55)),
    ] {
        mesh.colored_vertex(at, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(mesh);
}

pub fn primary(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    let p = palette(ui.ctx());
    ui.add(egui::Button::new(RichText::new(text).color(p.on_accent)).fill(p.accent))
}

fn link(ui: &mut egui::Ui, text: &str, url: &str) {
    let color = palette(ui.ctx()).text;
    if ui.link(RichText::new(t(text)).color(color).underline()).on_hover_text(url).clicked() {
        let _ = open::that_detached(url);
    }
}

fn divider(ui: &mut egui::Ui, space: f32) {
    let line = palette(ui.ctx()).line;
    ui.add_space(space);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0, line);
    ui.add_space(space);
}

/// Галочка с заметной рамкой: у стандартной она сливается с фоном. Возвращает true после щелчка.
fn check(ui: &mut egui::Ui, on: &mut bool, text: &str) -> bool {
    let p = palette(ui.ctx());
    let text = t(text);
    let galley = ui.painter().layout_no_wrap(text.clone(), egui::TextStyle::Body.resolve(ui.style()), p.text);
    let size = egui::vec2(28.0 + galley.size().x, ui.spacing().interact_size.y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let side = egui::Rect::from_center_size(rect.left_center() + egui::vec2(9.0, 0.0), egui::Vec2::splat(18.0));
    let line = if response.has_focus() {
        p.text
    } else if *on {
        p.accent
    } else {
        p.muted
    };
    ui.painter().rect(side, 5, if *on { p.accent } else { p.card }, Stroke::new(1.0_f32, line), egui::StrokeKind::Inside);
    if *on {
        let at = |x: f32, y: f32| side.min + egui::vec2(x, y);
        ui.painter().line(vec![at(4.5, 9.5), at(7.8, 12.8), at(13.5, 5.8)], Stroke::new(2.0_f32, p.on_accent));
    }
    let text_at = egui::pos2(rect.left() + 28.0, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(text_at, galley, p.text);
    if response.clicked() {
        *on = !*on;
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *on, &text));
    response.clicked()
}

/// Вкладки во всю ширину, как переключатель: выбранная приподнята.
fn tabs<T: Copy + PartialEq>(ui: &mut egui::Ui, value: &mut T, options: &[(T, &str)]) {
    let p = palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), Sense::hover());
    ui.painter().rect_filled(rect, 9, p.card);
    let width = rect.width() / options.len() as f32;
    for (i, (option, title)) in options.iter().enumerate() {
        let tab = egui::Rect::from_min_size(rect.min + egui::vec2(width * i as f32, 0.0), egui::vec2(width, rect.height())).shrink(3.0);
        let title = t(title);
        let response = ui.interact(tab, ui.id().with(("tab", i)), Sense::click());
        let on = *value == *option;
        if on {
            ui.painter().rect_filled(tab, 7, p.raised);
        }
        if response.has_focus() {
            ui.painter().rect_stroke(tab, 7, Stroke::new(1.0_f32, p.accent), egui::StrokeKind::Inside);
        }
        let color = if on || response.hovered() { p.text } else { p.muted };
        ui.painter().text(tab.center(), egui::Align2::CENTER_CENTER, &title, egui::FontId::proportional(13.0), color);
        response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, &title));
        if response.clicked() {
            *value = *option;
        }
    }
}

/// Ряд кнопок, из которых выбрана одна. Возвращает true, если выбор изменился.
pub fn choice<T: Copy + PartialEq>(ui: &mut egui::Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let p = palette(ui.ctx());
    let before = *value;
    ui.horizontal(|ui| {
        for (option, title) in options {
            let on = *value == *option;
            let button = egui::Button::new(t(title))
                .fill(if on { p.raised } else { Color32::TRANSPARENT })
                .stroke(Stroke::new(1.0_f32, if on { p.accent } else { p.line }))
                .min_size(egui::vec2(96.0, 0.0));
            if ui.add(button).clicked() {
                *value = *option;
            }
        }
    });
    before != *value
}

/// Крупный выбор в окне вопроса: название и пояснение под ним.
#[cfg(win)]
fn option(ui: &mut egui::Ui, title: String, text: String, color: Color32) -> bool {
    let p = palette(ui.ctx());
    let inner = ui.available_width() - 32.0;
    let title_job = ui.painter().layout_no_wrap(title.clone(), strong(15.0), color);
    let text_job = ui.painter().layout(text, egui::TextStyle::Small.resolve(ui.style()), p.muted, inner);
    let size = egui::vec2(ui.available_width(), 28.0 + title_job.size().y + 4.0 + text_job.size().y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let on = response.hovered() || response.has_focus();
    ui.painter().rect(rect, 9, if on { p.raised } else { p.card }, Stroke::new(1.0_f32, if on { color } else { p.line }), egui::StrokeKind::Inside);
    let at = rect.min + egui::vec2(16.0, 14.0);
    let below = at + egui::vec2(0.0, title_job.size().y + 4.0);
    ui.painter().galley(at, title_job, color);
    ui.painter().galley(below, text_job, p.muted);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &title));
    ui.add_space(4.0);
    response.clicked()
}

fn close(ui: &mut egui::Ui, keep: &mut bool) {
    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
        if ui.button(t("Закрыть")).clicked() {
            *keep = false;
        }
    });
}

/// Без истории версий кнопки нет.
fn changes_button(ui: &mut egui::Ui, id: &str, changes: Vec<Change>, action: &mut Option<Action>) {
    if !changes.is_empty() && ui.button(t("Изменения")).clicked() {
        *action = Some(Action::Changes(id.into(), changes));
    }
}

/// Кнопки внизу окна: главная справа, рядом «Отмена». `main` возвращает false, если окно пора закрыть.
fn buttons(ui: &mut egui::Ui, keep: &mut bool, main: impl FnOnce(&mut egui::Ui) -> bool) {
    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
        *keep &= main(ui);
        if ui.button(t("Отмена")).clicked() {
            *keep = false;
        }
    });
}

pub fn facts(ui: &mut egui::Ui, rows: &[(String, String)]) {
    let p = palette(ui.ctx());
    egui::Grid::new("facts").num_columns(2).spacing([24.0, 6.0]).min_row_height(20.0).show(ui, |ui| {
        for (name, value) in rows {
            ui.label(RichText::new(t(name)).color(p.muted));
            ui.add(egui::Label::new(t(value)).truncate().selectable(true));
            ui.end_row();
        }
    });
}

pub fn scroll(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        egui::Frame::new().inner_margin(Margin { right: 28, bottom: 24, ..Margin::ZERO }).show(ui, body);
    });
}

fn file_size(size: u64) -> String {
    if size < 1 << 20 {
        return t(&format!("{} КБ", size.div_ceil(1024)));
    }
    t(&format!("{:.1} МБ", size as f64 / 1_048_576.0)).replace('.', ",")
}

pub fn texture(ctx: &egui::Context, id: &str, png: &[u8]) -> Option<Icon> {
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    reader.limits(limits);
    let rgba = reader.decode().ok()?.thumbnail(256, 256).into_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
    let solid: Vec<_> = rgba.pixels().filter(|p| p[3] > 200).collect();
    let average = |c: usize| (solid.iter().map(|p| u64::from(p[c])).sum::<u64>() / solid.len().max(1) as u64) as u8;
    let color = Color32::from_rgb(average(0), average(1), average(2));
    let texture = ctx.load_texture(format!("icon-{id}"), image, egui::TextureOptions::LINEAR);
    Some(Icon { texture, color })
}
