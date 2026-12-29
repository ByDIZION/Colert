//! Страница «О программе» и обновление Colert.

use crate::host::{current_version, Host, Message};
use crate::i18n::t;
use crate::theme::palette;
use crate::ui::{facts, primary, scroll, texture, App, Dialog};
use colert_core::update::Update;
use colert_core::Result;
use eframe::egui::{self, Align, Layout, Margin, RichText, Stroke};

const GITHUB: &str = "https://github.com/ByDIZION/Colert";
const DISCORD: &str = "https://discord.gg/6fXSvrYB5m";
// Большие буквы не встречаются в настоящих id, поэтому путаницы не будет.
const LOGO: &str = "COLERT";

#[derive(Default)]
pub enum Updating {
    #[default]
    Idle,
    Checking,
    Latest,
    Found(Update),
    Working(String),
    Failed(String),
}

impl App {
    pub fn about_page(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui.ctx());
        egui::TopBottomPanel::bottom("update")
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(Margin { right: 28, bottom: 24, ..Margin::ZERO }))
            .show_inside(ui, |ui| self.update_bar(ui));
        let logo = self.icons.entry(LOGO.into()).or_insert_with(|| {
            texture(ui.ctx(), LOGO, include_bytes!("../assets/colert.png")).expect("logo")
        });
        let logo = logo.texture.id();
        scroll(ui, |ui| {
            ui.set_max_width(620.0);
            ui.horizontal(|ui| {
                ui.add(egui::Image::new((logo, egui::Vec2::splat(76.0))));
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.add_space(12.0);
                    ui.heading("Colert");
                    ui.label(RichText::new(t("Плагины и утилиты для Windows")).color(p.muted));
                });
            });
            ui.add_space(14.0);
            ui.label(t("Одно приложение, в которое добавляются плагины и утилиты для Windows. Плагины дополняют саму систему, утилиты это отдельные инструменты. Всё хранится как открытый код: Colert скачивает его, собирает и запускает."));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if primary(ui, "GitHub").on_hover_text(GITHUB).clicked() {
                    let _ = open::that_detached(GITHUB);
                }
                if ui.button("Discord").on_hover_text(DISCORD).clicked() {
                    let _ = open::that_detached(DISCORD);
                }
            });
            ui.add_space(12.0);
            facts(ui, &[(t("Автор"), "ByDIZION".to_owned()), (t("Лицензия"), "GPL-3.0-or-later".to_owned())]);
        });
    }

    /// Полоса внизу: версия слева, кнопка справа. Кнопка на месте всегда, меняется только надпись.
    fn update_bar(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui.ctx());
        egui::Frame::new().fill(p.card).stroke(Stroke::new(1.0_f32, p.line)).corner_radius(10).inner_margin(Margin::symmetric(18, 12)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(t(&format!("Версия {}", current_version())));
                let (text, color) = match &self.updating {
                    Updating::Idle => (String::new(), p.muted),
                    Updating::Checking => (t("Проверяю"), p.muted),
                    Updating::Latest => (t("У вас установлена последняя версия"), p.good),
                    Updating::Found(u) => (t(&format!("Вышла версия {}", u.version)), p.accent),
                    Updating::Working(text) => (t(text), p.muted),
                    Updating::Failed(why) => (t(why), p.bad),
                };
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Updating::Found(update) = &self.updating {
                        let update = update.clone();
                        if primary(ui, t("Обновить программу")).clicked() {
                            self.install_update(ui.ctx(), update.clone());
                        }
                        if !update.notes.trim().is_empty() && ui.button(t("Что нового")).clicked() {
                            self.dialog = Some(Dialog::News(update));
                        }
                    } else {
                        let busy = matches!(self.updating, Updating::Checking | Updating::Working(_));
                        if ui.add_enabled(!busy, egui::Button::new(t("Проверить обновление"))).clicked() {
                            self.updating = Updating::Checking;
                            self.work(ui.ctx(), |_, tx| {
                                let _ = tx.send(Message::Checked(Host::check_update()));
                                Ok(())
                            });
                        }
                        if busy {
                            ui.spinner();
                        }
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(text).color(color)).truncate());
                    });
                });
            });
        });
    }

    pub fn install_update(&mut self, ctx: &egui::Context, update: Update) {
        self.updating = Updating::Working(String::new());
        let repaint = ctx.clone();
        self.work(ctx, move |_, tx| {
            let result = Host::install_update(&update, &|text| {
                let _ = tx.send(Message::UpdateProgress(text.into()));
                repaint.request_repaint();
            });
            let _ = tx.send(Message::Updated(result));
            Ok(())
        });
    }

    pub fn update_checked(&mut self, result: Result<Option<Update>>) {
        self.updating = match result {
            Ok(Some(update)) => Updating::Found(update),
            Ok(None) => Updating::Latest,
            Err(e) => Updating::Failed(format!("{e:#}")),
        };
    }

    pub fn updated(&mut self, result: Result<()>) {
        match result {
            Ok(()) => {
                self.updating = Updating::Working("Перезапускаюсь".into());
                self.dev_save();
                self.host.request_restart();
            }
            Err(e) => self.updating = Updating::Failed(format!("{e:#}")),
        }
    }
}
