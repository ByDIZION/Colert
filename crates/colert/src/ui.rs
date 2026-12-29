//! Окно Colert.

use crate::dev::Dev;
use crate::host::{Host, Message};
use crate::theme::{self, palette, strong};
use colert_core::catalog::Catalog;
use colert_core::source::{Kind, Mod};
use colert_core::store::{Installed, Source};
use colert_core::supervisor::Status;
use colert_core::Result;
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, TextureHandle};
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
}

enum Dialog {
    Link { text: String, loading: bool },
    Confirm { code: Box<Mod>, source: Source },
    Remove { id: String, name: String, with_data: bool },
    RemoveDraft(String),
}

enum Action {
    Install(String),
    Select(String),
    Launch(String),
    Stop(String),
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
}

struct Icon {
    texture: TextureHandle,
    /// Средний цвет значка, им окрашиваем обложку.
    color: Color32,
}

pub struct App {
    pub host: Arc<Host>,
    tx: Sender<Message>,
    rx: Receiver<Message>,
    page: Page,
    query: String,
    selected: Option<String>,
    catalogs: HashMap<Kind, Arc<Catalog>>,
    loading: bool,
    notices: HashMap<Kind, String>,
    pub installed: Vec<Installed>,
    icons: HashMap<String, Icon>,
    /// Моды, с которыми идёт работа, и что именно происходит.
    pub busy: HashMap<String, String>,
    pub dev: Dev,
    developer: bool,
    dialog: Option<Dialog>,
    toast: Option<(String, bool, Instant)>,
    #[cfg_attr(not(win), allow(dead_code))]
    autostart: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, host: Arc<Host>) -> Self {
        theme::install(&cc.egui_ctx);
        host.set_window(Some(cc.egui_ctx.clone()));
        let (tx, rx) = std::sync::mpsc::channel();
        let developer = host.store().settings().developer;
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
            selected: None,
            catalogs: HashMap::new(),
            loading: false,
            notices: HashMap::new(),
            installed: Vec::new(),
            icons: HashMap::new(),
            busy: HashMap::new(),
            dev: Dev::default(),
            developer,
            dialog: None,
            toast: None,
            autostart,
        };
        app.refresh_installed(&cc.egui_ctx);
        app.reload_catalog(&cc.egui_ctx);
        app
    }

    fn work(&self, ctx: &egui::Context, job: impl FnOnce(&Host, &Sender<Message>) -> Result<()> + Send + 'static) {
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

    pub fn say(&mut self, text: impl Into<String>, good: bool) {
        self.toast = Some((text.into(), good, Instant::now()));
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
                    let text = if shown { format!("Нет связи, показан сохранённый список. {why}") } else { why };
                    self.notices.insert(kind, text);
                }
                Message::CatalogsLoaded => self.loading = false,
                Message::Icon(id, png) => {
                    if let Some(t) = texture(ctx, &id, &png) {
                        self.icons.insert(id, t);
                    }
                }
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
            Ok("Остановлено".into())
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
                self.mod_job(ctx, &id, move |host, _| host.start(&m).map(|()| format!("{}: работает", m.header.name)));
            }
            Action::Stop(id) => self.stop_mod(ctx, &id),
            Action::Enable(id, on) => {
                if let Err(e) = self.host.store().set_enabled(&id, on) {
                    self.toast = Some((format!("{e:#}"), false, Instant::now()));
                }
                self.refresh_installed(ctx);
            }
            Action::AskRemove(id, name) => self.dialog = Some(Dialog::Remove { id, name, with_data: false }),
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.receive(ctx);
        let p = palette(ctx);

        egui::SidePanel::left("menu")
            .exact_width(204.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(p.side).inner_margin(Margin::symmetric(12, 18)))
            .show(ctx, |ui| self.menu(ui));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.ground).inner_margin(if matches!(self.page, Page::Shelf(_) | Page::Installed) {
                Margin::ZERO
            } else {
                Margin { left: 28, right: 0, top: 24, bottom: 0 }
            }))
            .show(ctx, |ui| {
                let mut action = None;
                match self.page {
                    Page::Shelf(_) | Page::Installed => self.library(ui, &mut action),
                    Page::Dev => self.dev_page(ui),
                    Page::Settings => self.settings_page(ui),
                }
                if let Some(action) = action {
                    self.perform(ctx, action);
                }
            });

        self.dialogs(ctx);
        self.file_drop(ctx);
        self.show_toast(ctx);
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.dev_save();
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
        let mut pages = vec![
            (Page::Shelf(Kind::Plugin), Kind::Plugin.plural().to_owned()),
            (Page::Shelf(Kind::Utility), Kind::Utility.plural().to_owned()),
            (Page::Installed, if updates > 0 { format!("Установленные ({updates})") } else { "Установленные".into() }),
            (Page::Settings, "Настройки".into()),
        ];
        if self.developer {
            pages.insert(3, (Page::Dev, "Мастерская".into()));
        }
        for (page, title) in pages {
            let on = self.page == page;
            let text = RichText::new(title).color(if on { p.text } else { p.muted });
            let button = egui::Button::new(text)
                .fill(if on { p.raised } else { Color32::TRANSPARENT })
                .min_size(egui::vec2(ui.available_width(), 36.0));
            // Кнопки egui центрируют текст, а в меню он нужен слева.
            if ui.with_layout(Layout::top_down_justified(Align::Min), |ui| ui.add(button)).inner.clicked() {
                self.dev_save();
                if !on {
                    self.selected = None;
                }
                self.page = page;
            }
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.label(RichText::new("Или перетащите сюда\nфайл .cpp").small().color(p.muted));
            ui.add_space(2.0);
            let wide = egui::vec2(ui.available_width(), 34.0);
            if ui.add(egui::Button::new("Выбрать файл").min_size(wide)).clicked() {
                self.work(ui.ctx(), |_, tx| {
                    let picked = rfd::FileDialog::new().add_filter("Код для Colert", &["cpp"]).pick_file();
                    if let Some(path) = picked {
                        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        let _ = tx.send(Message::Candidate(Mod::open(&path)?.into(), Source::File(name)));
                    }
                    Ok(())
                });
            }
            if ui.add(egui::Button::new("Добавить по ссылке").min_size(wide)).clicked() {
                self.dialog = Some(Dialog::Link { text: String::new(), loading: false });
            }
        });
    }

    /// Список слева, страница выбранного справа.
    fn library(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        let p = palette(ui.ctx());
        let items = self.items();
        let chosen = items.iter().find(|i| Some(&i.id) == self.selected.as_ref()).or(items.first());
        egui::SidePanel::left("list")
            .exact_width(286.0)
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
                self.installed.iter().map(from_installed).filter(|i| i.name.to_lowercase().contains(query.trim())).collect()
            }
        }
    }

    fn list(&mut self, ui: &mut egui::Ui, items: &[Item], chosen: Option<&str>, action: &mut Option<Action>) {
        let p = palette(ui.ctx());
        ui.horizontal(|ui| {
            let search = egui::TextEdit::singleline(&mut self.query)
                .hint_text(RichText::new("Найти").color(p.muted))
                .margin(Margin::symmetric(12, 8))
                .desired_width(ui.available_width() - if matches!(self.page, Page::Shelf(_)) { 136.0 } else { 24.0 });
            ui.add(search);
            if matches!(self.page, Page::Shelf(_)) {
                if self.loading {
                    ui.spinner();
                } else if ui.button("Обновить").clicked() {
                    self.reload_catalog(ui.ctx());
                }
            }
        });
        if let Page::Shelf(kind) = self.page {
            if let Some(why) = self.notices.get(&kind) {
                ui.label(RichText::new(why).small().color(p.muted));
            }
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
            return (Some("Устанавливается".into()), p.accent);
        }
        let Some(installed) = self.installed.iter().find(|i| i.header.id == id) else { return (None, p.muted) };
        if self.update_for(installed).is_some() {
            return (Some("Есть обновление".into()), p.accent);
        }
        match self.host.supervisor.status(id) {
            Status::Running => (Some("Работает".into()), p.good),
            Status::Stopped => (Some("Остановлено".into()), p.muted),
            Status::Failed(_) => (Some("Ошибка".into()), p.bad),
        }
    }

    fn nothing(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui.ctx());
        let text = match self.page {
            _ if self.loading => "Загружаю список",
            _ if !self.query.trim().is_empty() => "Ничего не нашлось. Попробуйте другое слово.",
            Page::Shelf(kind) if !self.catalogs.contains_key(&kind) => "Список не загрузился. Нажмите «Обновить».",
            Page::Shelf(Kind::Plugin) => "Плагинов пока нет.",
            Page::Shelf(Kind::Utility) => "Утилит пока нет. Они появятся здесь, когда их выложат.",
            _ => "Здесь появится всё, что вы установите.",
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
            egui::Frame::new().inner_margin(Margin { left: 28, right: 28, top: 38, bottom: 28 }).show(ui, |ui| {
                ui.heading(&item.name);
                ui.label(RichText::new(&item.summary).color(p.muted));
                ui.add_space(8.0);
                ui.horizontal(|ui| self.controls(ui, &item.id, action));
                ui.add_space(12.0);
                ui.set_max_width(ui.available_width().min(620.0));
                if !item.description.is_empty() {
                    ui.label(&item.description);
                    ui.add_space(12.0);
                }
                let mut rows = vec![
                    ("Автор", item.author.clone()),
                    ("Версия", item.version.clone()),
                    ("Лицензия", item.license.clone()),
                ];
                if self.page == Page::Installed {
                    rows.insert(0, ("Тип", item.kind.title().into()));
                }
                if let Some(installed) = self.installed.iter().find(|i| i.header.id == item.id) {
                    rows.push(("Откуда", match &installed.record.source {
                        Source::Catalog => "Каталог Colert".to_owned(),
                        Source::Link(url) => url.clone(),
                        Source::File(name) => format!("Файл {name}"),
                        Source::Draft => "Ваша мастерская".to_owned(),
                    }));
                }
                facts(ui, &rows);
                if !item.homepage.is_empty() && ui.link(RichText::new("Страница проекта").color(p.text).underline()).clicked() {
                    let _ = open::that_detached(&item.homepage);
                }
            });
        });
    }

    fn settings_page(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui.ctx());
        ui.heading("Настройки");
        ui.add_space(10.0);
        scroll(ui, |ui| {
            ui.set_max_width(620.0);
            #[cfg(win)]
            {
                let mut on = self.autostart;
                if ui.checkbox(&mut on, "Запускать Colert вместе с Windows").changed() {
                    match crate::win::set_autostart(on) {
                        Ok(()) => self.autostart = on,
                        Err(e) => self.say(e, false),
                    }
                }
                let hint = "Окно при этом не открывается, плагины включаются сами. \
                            Если закрыть окно, Colert останется в трее.";
                ui.label(RichText::new(hint).small().color(p.muted));
                ui.add_space(16.0);
            }
            let mut on = self.developer;
            if ui.checkbox(&mut on, "Режим разработчика").changed() {
                let saved = self.host.store().change(|s| s.developer = on);
                match saved {
                    Ok(()) => self.developer = on,
                    Err(e) => self.say(format!("{e:#}"), false),
                }
            }
            let hint = "Добавляет страницу «Мастерская»: редактор кода и консоль, чтобы писать свои плагины и утилиты.";
            ui.label(RichText::new(hint).small().color(p.muted));
            ui.add_space(16.0);
            ui.label(RichText::new("Файлы").font(strong(15.0)));
            if ui.button("Открыть папку Colert").clicked() {
                let _ = open::that_detached(&self.host.home);
            }
            ui.add_space(16.0);
            let version = format!("Colert {}. Лицензия GPL-3.0.", env!("CARGO_PKG_VERSION"));
            ui.label(RichText::new(version).small().color(p.muted));
        });
    }
}

// Части страниц

impl App {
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

    fn controls(&mut self, ui: &mut egui::Ui, id: &str, action: &mut Option<Action>) {
        let p = palette(ui.ctx());
        if let Some(text) = self.busy.get(id) {
            ui.spinner();
            ui.label(RichText::new(text).color(p.muted));
            return;
        }
        let Some(plugin) = self.installed.iter().find(|i| i.header.id == id).cloned() else {
            if primary(ui, "Установить").clicked() {
                *action = Some(Action::Install(id.into()));
            }
            return;
        };
        if let Some(version) = self.update_for(&plugin) {
            if primary(ui, &format!("Обновить до {version}")).clicked() {
                *action = Some(Action::Install(id.into()));
            }
        }
        let status = self.host.supervisor.status(id);
        if status == Status::Running {
            if ui.button("Остановить").clicked() {
                *action = Some(Action::Stop(id.into()));
            }
        } else if ui.button("Запустить").clicked() {
            *action = Some(Action::Launch(id.into()));
        }
        if ui.button("Удалить").clicked() {
            *action = Some(Action::AskRemove(id.into(), plugin.header.name.clone()));
        }
        let mut on = plugin.record.enabled;
        if ui.checkbox(&mut on, "Включать вместе с Colert").changed() {
            *action = Some(Action::Enable(id.into(), on));
        }
        if let Status::Failed(why) = status {
            ui.label(RichText::new("Ошибка").color(p.bad)).on_hover_text(why);
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        self.new_mod_dialog(ctx);
        let Some(mut dialog) = self.dialog.take() else { return };
        let p = palette(ctx);
        let mut keep = true;
        let modal = egui::Modal::new(egui::Id::new("dialog"))
            .frame(egui::Frame::window(&ctx.style()).inner_margin(22))
            .show(ctx, |ui| {
            ui.set_width(460.0);
            match &mut dialog {
                Dialog::Link { text, loading } => {
                    ui.label(RichText::new("Добавить по ссылке").font(strong(18.0)));
                    ui.label("Подойдёт прямая ссылка на файл .cpp, в том числе со страницы файла на GitHub.");
                    let field = egui::TextEdit::singleline(text)
                        .hint_text(RichText::new("https://github.com/автор/репозиторий/blob/main/main.cpp").color(p.muted))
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
                        } else if primary(ui, "Продолжить").clicked() || enter {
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
                    let known = self.catalogs.values().any(|c| c.vouches_for(code));
                    let old = self.installed.iter().find(|i| i.header.id == m.id).cloned();
                    let title = match &old {
                        Some(_) => format!("Заменить {}?", m.name),
                        None => format!("Установить {}?", m.name),
                    };
                    ui.label(RichText::new(title).font(strong(18.0)));
                    ui.label(&m.summary);
                    let mut rows = vec![
                        ("Тип", m.kind.title().to_owned()),
                        ("Автор", m.author.clone()),
                        ("Версия", m.version.to_string()),
                        ("Код", file_size(code.text.len() as u64)),
                        match &*source {
                            Source::Link(url) => ("Ссылка", url.clone()),
                            Source::File(name) => ("Файл", name.clone()),
                            _ => ("Источник", "Colert".into()),
                        },
                    ];
                    if let Some(old) = &old {
                        rows.push(("Сейчас стоит", format!("{}, {}", old.header.version, old.header.author)));
                    }
                    facts(ui, &rows);
                    ui.add_space(4.0);
                    if known {
                        ui.label(RichText::new("Этот код есть в каталоге Colert, он не изменён.").color(p.good));
                    } else {
                        let warning = "Этого кода нет в каталоге, его никто не проверял. Он получит такой же \
                                       доступ к компьютеру, как любая программа. Ставьте его, только если доверяете автору.";
                        ui.label(RichText::new(warning).color(p.bad));
                    }
                    ui.add_space(6.0);
                    buttons(ui, &mut keep, |ui| {
                        if primary(ui, if old.is_some() { "Заменить" } else { "Установить" }).clicked() {
                            let (code, source, id) = (code.clone(), source.clone(), m.id.clone());
                            self.mod_job(ui.ctx(), &id, move |host, progress| {
                                host.install(&code, source, None, false, progress)
                            });
                            self.page = if known { Page::Shelf(m.kind) } else { Page::Installed };
                            self.selected = Some(id);
                            self.query.clear();
                            return false;
                        }
                        if ui.button("Показать код").clicked() {
                            // Как .txt: чтобы открылся текстовый редактор, а не среда разработки.
                            let path = self.host.home.join("staging").join(format!("{}.txt", m.id));
                            if std::fs::write(&path, code.text.as_bytes()).is_ok() {
                                let _ = open::that_detached(path);
                            }
                        }
                        true
                    });
                }
                Dialog::Remove { id, name, with_data } => {
                    ui.label(RichText::new(format!("Удалить {name}?")).font(strong(18.0)));
                    ui.checkbox(with_data, "Удалить и данные, которые он сохранил в Colert");
                    ui.add_space(6.0);
                    buttons(ui, &mut keep, |ui| {
                        if ui.button(RichText::new("Удалить").color(p.bad)).clicked() {
                            let (id, name, with_data) = (id.clone(), name.clone(), *with_data);
                            self.mod_job(ui.ctx(), &id.clone(), move |host, _| {
                                host.supervisor.stop(&id);
                                host.store().remove(&id, with_data)?;
                                Ok(format!("{name} удалён"))
                            });
                            return false;
                        }
                        true
                    });
                }
                Dialog::RemoveDraft(name) => {
                    ui.label(RichText::new(format!("Удалить {name}.cpp?")).font(strong(18.0)));
                    ui.label("Файл с кодом исчезнет насовсем. Если вы его уже собрали, программа останется в «Установленных».");
                    ui.add_space(6.0);
                    buttons(ui, &mut keep, |ui| {
                        if ui.button(RichText::new("Удалить").color(p.bad)).clicked() {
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
        if keep && !modal.should_close() {
            self.dialog = Some(dialog);
        }
    }

    fn new_mod_dialog(&mut self, ctx: &egui::Context) {
        let Some((mut name, mut kind)) = self.dev.new.take() else { return };
        let p = palette(ctx);
        let mut keep = true;
        let modal = egui::Modal::new(egui::Id::new("new-mod"))
            .frame(egui::Frame::window(&ctx.style()).inner_margin(22))
            .show(ctx, |ui| {
                ui.set_width(420.0);
                ui.label(RichText::new("Что создаём?").font(strong(18.0)));
                ui.radio_value(&mut kind, Kind::Plugin, "Плагин: дополняет Windows, работает в фоне");
                ui.radio_value(&mut kind, Kind::Utility, "Утилита: инструмент со своим окном");
                let field = egui::TextEdit::singleline(&mut name)
                    .hint_text(RichText::new("Имя латиницей, например my-clock").color(p.muted))
                    .margin(Margin::symmetric(12, 8))
                    .desired_width(f32::INFINITY);
                let field = ui.add(field);
                if name.is_empty() {
                    field.request_focus();
                }
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.add_space(6.0);
                buttons(ui, &mut keep, |ui| {
                    if primary(ui, "Создать").clicked() || enter {
                        match self.host.drafts.create(name.trim(), kind) {
                            Ok(()) => {
                                self.dev_open(name.trim());
                                return false;
                            }
                            Err(e) => self.say(format!("{e:#}"), false),
                        }
                    }
                    true
                });
            });
        if keep && !modal.should_close() {
            self.dev.new = Some((name, kind));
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
            painter.text(screen.center(), egui::Align2::CENTER_CENTER, "Отпустите файл, чтобы установить", strong(22.0), p.text);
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
    Item {
        id: e.id.clone(),
        name: e.name.clone(),
        kind: e.kind,
        summary: e.summary.clone(),
        description: e.description.clone(),
        author: e.author.clone(),
        version: e.version.to_string(),
        license: e.license.clone(),
        homepage: e.homepage.clone(),
    }
}

fn from_installed(i: &Installed) -> Item {
    let h = &i.header;
    Item {
        id: h.id.clone(),
        name: h.name.clone(),
        kind: h.kind,
        summary: h.summary.clone(),
        description: h.description.clone(),
        author: h.author.clone(),
        version: h.version.to_string(),
        license: h.license.clone(),
        homepage: h.homepage.clone(),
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

pub fn primary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let p = palette(ui.ctx());
    ui.add(egui::Button::new(RichText::new(text).color(p.on_accent)).fill(p.accent))
}

/// Кнопки внизу окна: главная справа, рядом «Отмена». `main` возвращает false, если окно пора закрыть.
fn buttons(ui: &mut egui::Ui, keep: &mut bool, main: impl FnOnce(&mut egui::Ui) -> bool) {
    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
        *keep &= main(ui);
        if ui.button("Отмена").clicked() {
            *keep = false;
        }
    });
}

fn facts(ui: &mut egui::Ui, rows: &[(&str, String)]) {
    let p = palette(ui.ctx());
    egui::Grid::new("facts").num_columns(2).spacing([24.0, 6.0]).min_row_height(20.0).show(ui, |ui| {
        for (name, value) in rows {
            ui.label(RichText::new(*name).color(p.muted));
            ui.add(egui::Label::new(value).truncate().selectable(true));
            ui.end_row();
        }
    });
}

fn scroll(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        egui::Frame::new().inner_margin(Margin { right: 28, bottom: 24, ..Margin::ZERO }).show(ui, body);
    });
}

fn file_size(size: u64) -> String {
    if size < 1 << 20 {
        return format!("{} КБ", size.div_ceil(1024));
    }
    format!("{:.1} МБ", size as f64 / 1_048_576.0).replace('.', ",")
}

fn texture(ctx: &egui::Context, id: &str, png: &[u8]) -> Option<Icon> {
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
