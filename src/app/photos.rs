//! Снимки на странице: миниатюры справа и просмотр во весь экран.

use crate::i18n::t;
use crate::theme::palette;
use colert_core::catalog::Photo;
use colert_core::Result;
use eframe::egui::{self, Color32, Rect, Sense, Stroke, StrokeKind, TextureHandle};
use std::time::Duration;

/// Больше трёх миниатюр не помещаются в окно наименьшего размера. Остальные видны при просмотре.
const SHOWN: usize = 3;
/// Размер миниатюры. Не зависит от размера окна.
pub const SMALL: egui::Vec2 = egui::vec2(240.0, 135.0);
/// Во сколько раз можно растянуть маленький снимок при просмотре.
const STRETCH: f32 = 3.0;
const GROWTH: Duration = Duration::from_millis(180);

enum State {
    Loading,
    Ready { small: TextureHandle, full: TextureHandle },
    Failed,
}

#[derive(Default)]
pub struct Photos {
    /// Чьи снимки сейчас в памяти. Держим только их, чтобы память не росла.
    owner: String,
    list: Vec<(Photo, State)>,
    open: Option<Open>,
}

struct Open {
    index: usize,
    /// Откуда снимок вырастает.
    from: Rect,
    since: f64,
}

impl Photos {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Рисует миниатюры. Возвращает снимки, которые пора загрузить.
    pub fn column(&mut self, ui: &mut egui::Ui, id: &str, photos: &[Photo]) -> Vec<Photo> {
        let mut missing = Vec::new();
        if self.owner != id || !self.list.iter().map(|(p, _)| p).eq(photos) {
            self.clear();
            self.owner = id.to_owned();
            self.list = photos.iter().map(|p| (p.clone(), State::Loading)).collect();
            missing = photos.to_vec();
        }
        let p = palette(ui.ctx());
        let more = self.list.len().saturating_sub(SHOWN);
        ui.spacing_mut().item_spacing.y = 10.0;
        for (i, (_, state)) in self.list.iter().take(SHOWN).enumerate() {
            let (rect, response) = ui.allocate_exact_size(SMALL, Sense::click());
            let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
            painter.rect_filled(rect, 8, p.ground);
            match state {
                State::Loading => egui::Spinner::new().paint_at(ui, Rect::from_center_size(rect.center(), egui::Vec2::splat(22.0))),
                State::Failed => {
                    painter.text(rect.center(), egui::Align2::CENTER_CENTER, t("Снимок не загрузился"), egui::FontId::proportional(12.5), p.muted);
                }
                State::Ready { small, .. } => {
                    let at = fit(small.size_vec2(), rect.shrink(5.0), 1.0);
                    egui::Image::new((small.id(), at.size())).corner_radius(4).paint_at(ui, at);
                    if response.clicked() {
                        self.open = Some(Open { index: i, from: at, since: ui.input(|i| i.time) });
                    }
                    response.clone().on_hover_cursor(egui::CursorIcon::ZoomIn);
                }
            }
            if more > 0 && i + 1 == SHOWN {
                painter.rect_filled(rect, 8, Color32::from_black_alpha(130));
                painter.text(rect.center(), egui::Align2::CENTER_CENTER, format!("+{more}"), crate::theme::strong(22.0), Color32::WHITE);
            }
            let line = if response.hovered() || response.has_focus() { p.muted } else { p.line };
            painter.rect_stroke(rect, 8, Stroke::new(1.0_f32, line), StrokeKind::Inside);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, t(&format!("Снимок {}", i + 1))));
        }
        missing
    }

    pub fn received(&mut self, ctx: &egui::Context, id: &str, photo: &Photo, result: Result<Vec<u8>>) {
        if self.owner != id {
            return; // пользователь уже открыл другую страницу
        }
        let state = match result.ok().and_then(|bytes| decode(ctx, &format!("{id}/{}", photo.cache_name()), &bytes)) {
            Some((small, full)) => State::Ready { small, full },
            None => State::Failed,
        };
        if let Some(slot) = self.list.iter_mut().find(|(p, _)| p == photo) {
            slot.1 = state;
        }
    }

    /// Просмотр поверх окна. Щелчок или Esc закрывает, стрелки листают.
    pub fn viewer(&mut self, ctx: &egui::Context) {
        let Some(open) = &mut self.open else { return };
        let Some((_, State::Ready { full, .. })) = self.list.get(open.index) else {
            self.open = None;
            return;
        };
        let count = self.list.len();
        let screen = ctx.content_rect();
        let age = (ctx.input(|i| i.time) - open.since) as f32 / GROWTH.as_secs_f32();
        let grown = egui::emath::easing::cubic_out(age.clamp(0.0, 1.0));
        if age < 1.0 {
            ctx.request_repaint();
        }
        let space = screen.shrink2(egui::vec2(if count > 1 { 72.0 } else { 32.0 }, 40.0));
        let target = fit(full.size_vec2(), space, STRETCH);
        let at = open.from.lerp_towards(&target, grown);
        let (mut close, mut step) = (false, 0isize);
        egui::Area::new(egui::Id::new("viewer")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let (_, back) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(screen, 0, Color32::from_black_alpha((215.0 * grown) as u8));
            egui::Image::new((full.id(), at.size())).corner_radius(6).paint_at(ui, at);
            close = back.clicked();
            if count > 1 {
                for (side, sign, name) in [(screen.left() + 36.0, -1, "Назад"), (screen.right() - 36.0, 1, "Вперёд")] {
                    let area = Rect::from_center_size(egui::pos2(side, screen.center().y), egui::Vec2::splat(48.0));
                    let button = ui.interact(area, ui.id().with(name), Sense::click());
                    let fill = Color32::from_white_alpha(if button.hovered() { 60 } else { 28 });
                    ui.painter().circle_filled(area.center(), 22.0, fill);
                    let x = 4.0 * sign as f32;
                    let points = [(-x, -8.0), (x, 0.0), (-x, 8.0)].map(|(x, y)| area.center() + egui::vec2(x, y)).to_vec();
                    ui.painter().line(points, Stroke::new(2.5_f32, Color32::WHITE));
                    button.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, t(name)));
                    if button.clicked() {
                        step = sign;
                    }
                }
                let text = format!("{} / {count}", open.index + 1);
                let place = egui::pos2(screen.center().x, screen.bottom() - 18.0);
                ui.painter().text(place, egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(13.0), Color32::WHITE);
            }
        });
        ctx.input_mut(|i| {
            close |= i.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
                step = -1;
            }
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
                step = 1;
            }
        });
        if step != 0 && count > 1 {
            // Незагруженные пропускаем.
            for _ in 0..count {
                open.index = (open.index as isize + step).rem_euclid(count as isize) as usize;
                if matches!(self.list[open.index].1, State::Ready { .. }) {
                    break;
                }
            }
        }
        if close {
            self.open = None;
        }
    }
}

/// Вписывает картинку в место. `stretch`: во сколько раз её можно увеличить.
fn fit(size: egui::Vec2, place: Rect, stretch: f32) -> Rect {
    let scale = (place.width() / size.x).min(place.height() / size.y).min(stretch);
    Rect::from_center_size(place.center(), size * scale)
}

fn decode(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<(TextureHandle, TextureHandle)> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    reader.limits(limits);
    let picture = reader.decode().ok()?;
    let load = |suffix: &str, side: u32| {
        // Уменьшаем заранее с хорошим фильтром: видеокарта сжала бы текст на снимке в кашу.
        let picture = if picture.width().max(picture.height()) > side {
            picture.resize(side, side, image::imageops::FilterType::Triangle)
        } else {
            picture.clone()
        };
        let rgba = picture.into_rgba8();
        let image = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], &rgba);
        ctx.load_texture(format!("{name}-{suffix}"), image, egui::TextureOptions::LINEAR)
    };
    Some((load("small", 720), load("full", 2048)))
}
