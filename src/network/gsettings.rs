//! Ручной системный прокси Linux из org.gnome.system.proxy.

use gio::prelude::*;
use gio::{Settings, SettingsSchemaSource};
use reqwest::{NoProxy, Proxy, Url};
use secrecy::SecretString;

use super::{ConnectionError, ProxyMode, ProxySettings};

const SCHEMA: &str = "org.gnome.system.proxy";

/// Явно заданный через окружение маршрут оставляем стандартному клиенту reqwest.
pub(super) fn proxies() -> Result<Option<Vec<Proxy>>, ConnectionError> {
    if [
        "HTTP_PROXY",
        "http_proxy",
        "HTTPS_PROXY",
        "https_proxy",
        "ALL_PROXY",
        "all_proxy",
    ]
    .into_iter()
    .any(|key| std::env::var(key).is_ok_and(|value| !value.is_empty()))
    {
        return Ok(None);
    }
    let Some(schema) =
        SettingsSchemaSource::default().and_then(|source| source.lookup(SCHEMA, true))
    else {
        return Ok(None);
    };
    let settings = Settings::new_full(&schema, gio::SettingsBackend::NONE, None);
    if settings.string("mode") != "manual" {
        return Ok(None);
    }

    let http = endpoint(&settings.child("http"), ProxyMode::Http, true)?;
    let https = if settings.boolean("use-same-proxy") && http.is_some() {
        http.clone()
    } else {
        endpoint(&settings.child("https"), ProxyMode::Http, false)?.or_else(|| http.clone())
    };
    let socks = endpoint(&settings.child("socks"), ProxyMode::Socks5, false)?;
    let ignores = settings.strv("ignore-hosts");
    let env_ignores = std::env::var("NO_PROXY")
        .or_else(|_| std::env::var("no_proxy"))
        .unwrap_or_default();
    manual_proxies(
        http,
        https,
        socks,
        ignores.iter().map(|host| host.as_str()),
        &env_ignores,
    )
    .map(Some)
}

fn endpoint(
    settings: &Settings,
    mode: ProxyMode,
    allow_auth: bool,
) -> Result<Option<Url>, ConnectionError> {
    let host = settings.string("host");
    let port = settings.int("port");
    if host.trim().is_empty() || port == 0 {
        return Ok(None);
    }
    let use_auth = allow_auth && settings.boolean("use-authentication");
    let username = if use_auth {
        settings.string("authentication-user").into()
    } else {
        String::new()
    };
    let password = use_auth
        .then(|| SecretString::from(String::from(settings.string("authentication-password"))));
    let proxy = ProxySettings {
        mode,
        host: host.into(),
        port: u16::try_from(port).map_err(|_| ConnectionError::Address)?,
        username,
        ..ProxySettings::default()
    };
    proxy.proxy_url(password.as_ref()).map(Some)
}

fn manual_proxies<'a>(
    http: Option<Url>,
    https: Option<Url>,
    socks: Option<Url>,
    ignore_hosts: impl Iterator<Item = &'a str>,
    env_ignores: &str,
) -> Result<Vec<Proxy>, ConnectionError> {
    let ignores = ignore_hosts
        .map(normalize_ignore_host)
        .chain([env_ignores.to_owned()])
        .collect::<Vec<_>>()
        .join(",");
    let no_proxy = NoProxy::from_string(&ignores);
    let http = http.or_else(|| socks.clone()).map(Proxy::http);
    let https = https.or(socks).map(Proxy::https);
    [http, https]
        .into_iter()
        .flatten()
        .map(|proxy| {
            proxy
                .map(|proxy| proxy.no_proxy(no_proxy.clone()))
                .map_err(|_| ConnectionError::Address)
        })
        .collect()
}

fn normalize_ignore_host(host: &str) -> String {
    // reqwest accepts suffixes and CIDR rather than the wildcards used by GSettings.
    let host = host.trim();
    if let Some(prefix) = host.strip_suffix(".*") {
        let octets: Vec<_> = prefix.split('.').collect();
        if (1..=3).contains(&octets.len()) && octets.iter().all(|octet| octet.parse::<u8>().is_ok())
        {
            return format!(
                "{prefix}{}/{}",
                ".0".repeat(4 - octets.len()),
                octets.len() * 8
            );
        }
    }
    host.strip_prefix('*')
        .filter(|suffix| suffix.starts_with('.'))
        .unwrap_or(host)
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn manual_system_http_uses_proxy_and_honors_desktop_ip_exceptions() {
        use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

        let proxy = MockServer::start().await;
        let origin = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(202))
            .expect(1)
            .mount(&proxy)
            .await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&origin)
            .await;

        let url = Url::parse(&proxy.uri()).unwrap();
        let proxies = manual_proxies(
            Some(url.clone()),
            Some(url),
            None,
            ["127.*"].into_iter(),
            "",
        )
        .unwrap();
        let client = super::super::Route::Proxies(proxies)
            .builder()
            .build()
            .unwrap();
        let routed = client
            .get("http://unresolvable.invalid/")
            .send()
            .await
            .unwrap();
        assert_eq!(routed.status(), 202);
        let bypassed = client.get(origin.uri()).send().await.unwrap();
        assert_eq!(bypassed.status(), 200);
    }
}
