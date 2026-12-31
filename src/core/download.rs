//! Загрузка из сети: только HTTPS, с ограничением размера.

use crate::source::{Mod, MAX_ICON, MAX_SOURCE};
use anyhow::{bail, ensure, Context, Result};
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use url::Url;

pub fn get(url: &str, max: u64) -> Result<Vec<u8>> {
    get_with(url, max, |_| {})
}

#[cfg_attr(not(windows), allow(dead_code))]
/// Адрес прокси из строки настроек Windows: «адрес:порт» или «http=адрес:порт;https=адрес:порт;socks=адрес:порт».
fn parse_proxy(text: &str) -> Option<String> {
    let parts: Vec<&str> = text.split(';').map(str::trim).filter(|p| !p.is_empty()).collect();
    let named = |name: &str| parts.iter().find_map(|p| p.strip_prefix(name)?.strip_prefix('='));
    let http = named("https").or_else(|| named("http")).or_else(|| parts.iter().find(|p| !p.contains('=')).copied());
    match http {
        Some(address) if address.contains("://") => Some(address.to_owned()),
        Some(address) => Some(format!("http://{address}")),
        None => named("socks").map(|address| format!("socks5://{}", address.rsplit("://").next().unwrap_or(address))),
    }
}

/// Прокси, который включён в Windows. Его ставят программы для обхода блокировок, им же пользуется браузер.
#[cfg(windows)]
fn system_proxy() -> Option<String> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let key = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings");
    let read = |name: &str, kind: u32, data: *mut u8, mut size: u32| {
        let name = wide(name);
        // SAFETY: data указывает на size доступных байтов, строки заканчиваются нулём.
        let code = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), kind, std::ptr::null_mut(), data.cast(), &mut size) };
        code == 0
    };
    let (mut on, mut text) = (0u32, [0u16; 1024]);
    if !read("ProxyEnable", RRF_RT_REG_DWORD, (&raw mut on).cast(), 4) || on == 0 {
        return None;
    }
    if !read("ProxyServer", RRF_RT_REG_SZ, text.as_mut_ptr().cast(), size_of_val(&text) as u32) {
        return None;
    }
    let end = text.iter().position(|c| *c == 0).unwrap_or(text.len());
    parse_proxy(&String::from_utf16_lossy(&text[..end]))
}
#[cfg(not(windows))]
fn system_proxy() -> Option<String> {
    None
}

/// Сначала идём напрямую, а если не вышло, через прокси из настроек Windows. Удачный путь запоминаем.
fn call(url: &str) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
    static PROXY_FIRST: AtomicBool = AtomicBool::new(false);
    let proxy = system_proxy().and_then(|p| ureq::Proxy::new(&p).ok()).or_else(ureq::Proxy::try_from_env);
    let mut routes = vec![None];
    if let Some(proxy) = proxy {
        routes.insert(usize::from(!PROXY_FIRST.load(Ordering::Relaxed)), Some(proxy));
    }
    let mut last = ureq::Error::HostNotFound;
    for route in routes {
        let through_proxy = route.is_some();
        match agent(route).get(url).call() {
            Err(e) if !matches!(e, ureq::Error::StatusCode(_)) => last = e,
            answer => {
                PROXY_FIRST.store(through_proxy, Ordering::Relaxed);
                return answer;
            }
        }
    }
    Err(last)
}

fn agent(proxy: Option<ureq::Proxy>) -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(proxy)
        // Доверяем тем же сертификатам, что и система: иначе ломаемся за корпоративным прокси и антивирусом.
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .https_only(true) // действует и на перенаправления
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_global(Some(Duration::from_secs(3600)))
        .user_agent(concat!("Colert/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// `progress` получает число уже загруженных байтов.
pub fn get_with(url: &str, max: u64, mut progress: impl FnMut(u64)) -> Result<Vec<u8>> {
    let mut response = call(url).map_err(|e| match e {
        ureq::Error::StatusCode(404) => anyhow::anyhow!("По этому адресу ничего нет (404)"),
        ureq::Error::StatusCode(code) => anyhow::anyhow!("Сервер ответил отказом (код {code})"),
        other => anyhow::anyhow!("Не удалось связаться с {}: {other}", Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_owned)).unwrap_or_default()),
    })?;
    let mut reader = response.body_mut().as_reader().take(max + 1);
    let mut data = Vec::new();
    let mut buffer = vec![0; 256 << 10];
    loop {
        let n = reader.read(&mut buffer).context("Загрузка прервалась")?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buffer[..n]);
        ensure!(data.len() as u64 <= max, "Файл слишком большой");
        progress(data.len() as u64);
    }
    Ok(data)
}

/// Превращает то, что вставил пользователь, в прямой адрес файла.
pub fn direct_url(text: &str) -> Result<String> {
    let text = text.trim();
    let text = if text.contains("://") { text.to_owned() } else { format!("https://{text}") };
    let url = Url::parse(&text).context("Это не похоже на ссылку")?;
    ensure!(url.scheme() == "https", "Нужна ссылка, которая начинается с https://");
    ensure!(url.host_str().is_some_and(|h| h.contains('.')), "Это не похоже на ссылку");
    ensure!(url.username().is_empty() && url.password().is_none(), "В ссылке не должно быть логина и пароля");
    if matches!(url.host_str(), Some("github.com" | "www.github.com")) {
        let parts: Vec<&str> = url.path_segments().into_iter().flatten().filter(|s| !s.is_empty()).collect();
        return match parts[..] {
            [o, r, "blob" | "raw", ref rest @ ..] if rest.len() > 1 => {
                Ok(format!("https://raw.githubusercontent.com/{o}/{r}/{}", rest.join("/")))
            }
            [_, _, "releases", "download", ..] => Ok(url.into()),
            _ => bail!("Откройте на GitHub сам файл .cpp и скопируйте ссылку на него"),
        };
    }
    Ok(url.into())
}

pub fn fetch_link(text: &str) -> Result<Mod> {
    let url = direct_url(text)?;
    let folder = url.strip_suffix("main.cpp").map(str::to_owned);
    // Рядом с main.cpp могут лежать тексты и значок. Если их нет, не беда.
    Mod::with_files(&get(&url, MAX_SOURCE)?, |name| folder.as_ref().and_then(|f| get(&format!("{f}{name}"), MAX_ICON).ok()))
}

/// Где разрешено хранить картинки. Произвольный сайт узнавал бы адрес каждого, кто открыл страницу.
const IMAGE_HOSTS: [&str; 4] =
    ["i.imgur.com", "raw.githubusercontent.com", "user-images.githubusercontent.com", "github.com"];

/// Проверяет ссылку на картинку и превращает адреса страниц GitHub и Imgur в адрес самого файла.
pub fn image_url(text: &str) -> Result<String> {
    let mut url = Url::parse(text.trim()).context("Это не похоже на ссылку")?;
    ensure!(url.scheme() == "https" && url.username().is_empty(), "Нужна ссылка, которая начинается с https://");
    if matches!(url.host_str(), Some("imgur.com" | "www.imgur.com")) {
        let id = url.path().trim_matches('/').to_owned();
        ensure!(!id.contains('/'), "Это альбом Imgur. Откройте саму картинку и скопируйте её адрес");
        url = Url::parse(&format!("https://i.imgur.com/{id}.png"))?;
    }
    let attachment = url.path().starts_with("/user-attachments/assets/");
    if url.host_str() == Some("github.com") && !attachment {
        url = Url::parse(&direct_url(url.as_str())?)?;
    }
    ensure!(url.host_str().is_some_and(|h| IMAGE_HOSTS.contains(&h)), "Картинки можно хранить на GitHub или Imgur");
    Ok(url.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_windows_proxy() {
        let is = |text: &str, want: Option<&str>| {
            let got = parse_proxy(text);
            assert_eq!(got.as_deref(), want, "{text}");
            assert!(got.is_none_or(|p| ureq::Proxy::new(&p).is_ok()), "{text}");
        };
        is("127.0.0.1:10809", Some("http://127.0.0.1:10809"));
        is("http=127.0.0.1:1;https=127.0.0.1:2;socks=127.0.0.1:3", Some("http://127.0.0.1:2"));
        is("socks=127.0.0.1:10808", Some("socks5://127.0.0.1:10808"));
        is("http://proxy.local:8080", Some("http://proxy.local:8080"));
        is("", None);
    }
}
