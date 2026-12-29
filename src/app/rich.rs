//! Описание со ссылками: `[текст](https://адрес)`.

use crate::theme::palette;
use eframe::egui::{self, RichText};

pub fn show(ui: &mut egui::Ui, text: &str) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 2.0);
        ui.spacing_mut().interact_size.y = 0.0;
        for line in text.lines() {
            if line.trim().is_empty() {
                ui.add_space(12.0);
                continue;
            }
            ui.horizontal_wrapped(|ui| {
                for (text, url) in parse(line) {
                    match url {
                        None => drop(ui.label(text)),
                        Some(url) => {
                            let color = palette(ui.ctx()).text;
                            let link = ui.link(RichText::new(text).color(color).underline());
                            if link.on_hover_text(url).clicked() {
                                let _ = open::that_detached(url);
                            }
                        }
                    }
                }
            });
        }
    });
}

/// Делит строку на обычный текст и ссылки. Всё, что не https, остаётся текстом.
fn parse(line: &str) -> Vec<(&str, Option<&str>)> {
    let mut parts = Vec::new();
    let (mut rest, mut from) = (line, 0);
    while let Some(open) = rest[from..].find('[').map(|i| i + from) {
        let found = rest[open..].find("](https://").map(|i| i + open).and_then(|middle| {
            let start = middle + 2;
            let end = start + rest[start..].find(')')?;
            let (title, url) = (&rest[open + 1..middle], &rest[start..end]);
            (!title.is_empty() && !title.contains('[') && !url.contains(char::is_whitespace)).then_some((title, url, end + 1))
        });
        match found {
            Some((title, url, end)) => {
                if open > 0 {
                    parts.push((&rest[..open], None));
                }
                parts.push((title, Some(url)));
                rest = &rest[end..];
                from = 0;
            }
            None => from = open + 1,
        }
    }
    if !rest.is_empty() {
        parts.push((rest, None));
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn finds_links() {
        assert_eq!(parse("a [b](https://c.d/e) f"), [("a ", None), ("b", Some("https://c.d/e")), (" f", None)]);
        assert_eq!(parse("[x] [b](https://c)"), [("[x] ", None), ("b", Some("https://c"))]);
        for plain in ["no links", "[a](http://b)", "[a](javascript:x)", "[a](https://b", "[](https://b)", "[["] {
            assert_eq!(parse(plain), [(plain, None)]);
        }
    }
}
