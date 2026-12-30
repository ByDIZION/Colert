//! Язык интерфейса.
//!
//! В коде строки написаны по-русски, `t` переводит их при показе. В таблице `{}` значит «что угодно»:
//! так переводятся и готовые сообщения вроде «Обновить до 1.2.0», и ошибки из ядра.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

static ENGLISH: AtomicBool = AtomicBool::new(false);
const VARIABLE: &str = "COLERT_LANG";

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// Язык, на котором показываем названия и описания плагинов.
pub fn lang() -> &'static str {
    if english() {
        "en"
    } else {
        "ru"
    }
}

/// `choice`: `ru`, `en` или пусто, если пользователь ещё не выбирал.
pub fn set(choice: &str) {
    let english = match choice {
        "ru" => false,
        "en" => true,
        _ => !system_is_russian(),
    };
    ENGLISH.store(english, Ordering::Relaxed);
    // Процессы плагинов узнают язык отсюда.
    std::env::set_var(VARIABLE, if english { "en" } else { "ru" });
}

pub fn from_parent() {
    set(&std::env::var(VARIABLE).unwrap_or_default());
}

#[cfg(windows)]
fn system_is_russian() -> bool {
    const RUSSIAN: u16 = 0x19;
    unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() & 0x3ff == RUSSIAN }
}

#[cfg(not(windows))]
fn system_is_russian() -> bool {
    std::env::var("LANG").is_ok_and(|l| l.starts_with("ru"))
}

struct Table {
    exact: HashMap<&'static str, &'static str>,
    /// Куски русской строки между `{}` и перевод.
    patterns: Vec<(Vec<&'static str>, &'static str)>,
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = Table { exact: HashMap::new(), patterns: Vec::new() };
        for (russian, english) in WORDS {
            if russian.contains("{}") {
                table.patterns.push((russian.split("{}").collect(), english));
            } else {
                table.exact.insert(russian, english);
            }
        }
        table
    })
}

pub fn t(text: &str) -> String {
    if !english() {
        return text.to_owned();
    }
    translate(text).unwrap_or_else(|| text.to_owned())
}

fn translate(text: &str) -> Option<String> {
    let table = table();
    if let Some(english) = table.exact.get(text) {
        return Some((*english).to_owned());
    }
    if text.is_ascii() {
        return None; // уже по-английски или имя файла
    }
    for (parts, english) in &table.patterns {
        if let Some(found) = capture(text, parts) {
            let mut out = String::new();
            let mut found = found.into_iter();
            for (i, piece) in english.split("{}").enumerate() {
                if i > 0 {
                    let value = found.next().unwrap_or_default();
                    out += &translate(value).unwrap_or_else(|| value.to_owned());
                }
                out += piece;
            }
            return Some(out);
        }
    }
    // Цепочка ошибок: «что случилось: почему».
    let (head, tail) = text.split_once(": ")?;
    let (first, second) = (translate(head), translate(tail));
    if first.is_none() && second.is_none() {
        return None;
    }
    Some(format!("{}: {}", first.unwrap_or_else(|| head.into()), second.unwrap_or_else(|| tail.into())))
}

fn capture<'a>(text: &'a str, parts: &[&str]) -> Option<Vec<&'a str>> {
    let mut rest = text.strip_prefix(parts[0])?;
    let mut found = Vec::new();
    for (i, part) in parts.iter().enumerate().skip(1) {
        let at = if part.is_empty() || i + 1 == parts.len() {
            rest.len().checked_sub(part.len()).filter(|at| rest.ends_with(part) && rest.is_char_boundary(*at))?
        } else {
            rest.find(part)?
        };
        found.push(&rest[..at]);
        rest = &rest[at + part.len()..];
    }
    rest.is_empty().then_some(found)
}

include!("words.rs");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_messages() {
        for (russian, english) in [
            ("Обновить до 1.2.0", "Update to 1.2.0"),
            ("Удалить Battery Live?", "Remove Battery Live?"),
            ("Не удалось скачать компилятор: По этому адресу ничего нет (404)", "Could not download the compiler: There is nothing at this address (404)"),
            ("Battery Live 1.0.0: обновлено", "Battery Live 1.0.0: updated"),
        ] {
            assert_eq!(translate(russian).as_deref(), Some(english));
        }
        assert_eq!(translate("Просто текст"), None);
    }

    /// Каждая русская строка в коде должна иметь перевод.
    #[test]
    fn nothing_is_left_untranslated() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../");
        let mut missing = Vec::new();
        for dir in ["app", "core"] {
            for file in std::fs::read_dir(format!("{root}{dir}")).unwrap() {
                let path = file.unwrap().path();
                if path.extension().is_none_or(|e| e != "rs") || matches!(path.file_name().unwrap().to_str(), Some("i18n.rs" | "words.rs" | "build.rs")) {
                    continue;
                }
                for text in literals(&std::fs::read_to_string(&path).unwrap()) {
                    let known = WORDS.iter().any(|(russian, _)| *russian == text);
                    if text != "Русский" && !text.starts_with("йцукен") && text.chars().any(|c| ('а'..='я').contains(&c)) && !known {
                        missing.push(text);
                    }
                }
            }
        }
        assert!(missing.is_empty(), "нет перевода:\n{}", missing.join("\n"));
    }

    /// Строковые литералы файла. Подстановки `{name}` заменены на `{}`.
    fn literals(code: &str) -> Vec<String> {
        let code: Vec<char> = code.chars().collect();
        let (mut out, mut i) = (Vec::new(), 0);
        while i < code.len() {
            if code[i] == '/' && code.get(i + 1) == Some(&'/') {
                while i < code.len() && code[i] != '\n' {
                    i += 1;
                }
            } else if code[i] == '\'' && code.get(i + 1) == Some(&'"') {
                i += 3;
            } else if code[i] == '"' {
                let (mut text, mut hole) = (String::new(), false);
                i += 1;
                while code[i] != '"' {
                    match code[i] {
                        '\\' if code[i + 1] == '\n' => {
                            i += 1;
                            while code[i + 1].is_whitespace() {
                                i += 1;
                            }
                        }
                        '\\' => {
                            i += 1;
                            text.push(if code[i] == 'n' { '\n' } else { code[i] });
                        }
                        '{' => {
                            hole = true;
                            text.push('{');
                        }
                        '}' => {
                            hole = false;
                            text.push('}');
                        }
                        c if !hole => text.push(c),
                        _ => {}
                    }
                    i += 1;
                }
                i += 1;
                out.push(text);
            } else {
                i += 1;
            }
        }
        out
    }
}
