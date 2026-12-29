//! Загрузка из сети: только HTTPS, с ограничением размера.

use crate::source::{Mod, MAX_SOURCE};
use anyhow::{bail, ensure, Context, Result};
use std::io::Read;
use std::time::Duration;
use url::Url;

pub fn get(url: &str, max: u64) -> Result<Vec<u8>> {
    get_with(url, max, |_| {})
}

/// `progress` получает число уже загруженных байтов.
pub fn get_with(url: &str, max: u64, mut progress: impl FnMut(u64)) -> Result<Vec<u8>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        // Доверяем тем же сертификатам, что и система: иначе ломаемся за корпоративным прокси и антивирусом.
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .https_only(true) // действует и на перенаправления
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_global(Some(Duration::from_secs(3600)))
        .user_agent(concat!("Colert/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    let mut response = agent.get(url).call().map_err(|e| match e {
        ureq::Error::StatusCode(404) => anyhow::anyhow!("По этому адресу ничего нет (404)"),
        ureq::Error::StatusCode(code) => anyhow::anyhow!("Сервер ответил отказом (код {code})"),
        other => anyhow::anyhow!("Не удалось связаться с сервером: {other}"),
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
    Mod::from_bytes(&get(&direct_url(text)?, MAX_SOURCE)?)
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
