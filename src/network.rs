//! Настройки подключения для всех встроенных HTTP-клиентов.

use std::sync::{Arc, RwLock};
use std::time::Duration;

use reqwest::{Client, ClientBuilder, Proxy, Url};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::secrets::{KeyringStore, SecretStore};

#[cfg(target_os = "linux")]
mod gsettings;

const CHECK_PATH: &str = "galleries/popular";
pub(crate) const USER_AGENT: &str = concat!("nh-rs/", env!("CARGO_PKG_VERSION"));
const API_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, thiserror::Error)]
pub(crate) enum BodyError {
    #[error("response exceeds size limit")]
    TooLarge,
    #[error("response read failed")]
    Read(#[source] reqwest::Error),
}

/// Cap the actual body, including responses without a length or with chunked transfer.
pub(crate) async fn read_body(
    mut response: reqwest::Response,
    limit: usize,
) -> Result<Vec<u8>, BodyError> {
    if response
        .content_length()
        .is_some_and(|size| size > limit as u64)
    {
        return Err(BodyError::TooLarge);
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| BodyError::Read(e.without_url()))?
    {
        if chunk.len() > limit - bytes.len() {
            return Err(BodyError::TooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// Способ маршрутизации HTTP-запросов приложения.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ProxyMode {
    #[default]
    System,
    Direct,
    Http,
    Https,
    Socks5,
}

impl ProxyMode {
    pub(crate) const ALL: [Self; 5] = [
        Self::System,
        Self::Direct,
        Self::Http,
        Self::Https,
        Self::Socks5,
    ];

    fn scheme(self) -> Option<&'static str> {
        match self {
            Self::System | Self::Direct => None,
            Self::Http => Some("http"),
            Self::Https => Some("https"),
            Self::Socks5 => Some("socks5h"),
        }
    }

    pub(crate) fn manual(self) -> bool {
        self.scheme().is_some()
    }
}

/// Несекретная часть конфигурации и идентификатор отдельной записи keyring.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ProxySettings {
    pub(crate) mode: ProxyMode,
    pub(crate) host: String,
    pub(crate) port: u16,
    pub(crate) username: String,
    pub(crate) credential: Option<Uuid>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(crate) enum ConnectionError {
    #[error("invalid proxy address")]
    Address,
    #[error("invalid proxy credentials")]
    Credentials,
    #[error("proxy password required")]
    PasswordRequired,
    #[error("proxy credential storage unavailable")]
    Storage,
    #[error("HTTP client creation failed")]
    Client,
}

impl ProxySettings {
    fn proxy_url(&self, password: Option<&SecretString>) -> Result<Url, ConnectionError> {
        let scheme = self.mode.scheme().ok_or(ConnectionError::Address)?;
        let host = self.host.trim();
        if self.port == 0
            || host.is_empty()
            || host.chars().any(|c| {
                c.is_whitespace()
                    || c.is_control()
                    || matches!(c, '/' | '\\' | '@' | '?' | '#' | '%')
            })
        {
            return Err(ConnectionError::Address);
        }
        let host = match host.parse::<std::net::Ipv6Addr>() {
            Ok(ip) => format!("[{ip}]"),
            Err(_) => host.to_owned(),
        };
        if host.contains(':')
            && !host
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
                .is_some_and(|ip| ip.parse::<std::net::Ipv6Addr>().is_ok())
        {
            return Err(ConnectionError::Address);
        }
        // Parse the host with the standard HTTP URL parser (including IDNA).
        let url = Url::parse(&format!("http://{host}/")).map_err(|_| ConnectionError::Address)?;
        // The URL crate disallows switching between special and non-special schemes.
        let authority = url.host_str().ok_or(ConnectionError::Address)?;
        let mut url = Url::parse(&format!("{scheme}://{authority}:{}/", self.port))
            .map_err(|_| ConnectionError::Address)?;

        if self.username.is_empty() {
            if password.is_some() {
                return Err(ConnectionError::Credentials);
            }
        } else {
            let password = password
                .ok_or(ConnectionError::PasswordRequired)?
                .expose_secret();
            if self.username.chars().any(char::is_control)
                || password.chars().any(char::is_control)
                || (self.mode != ProxyMode::Socks5 && self.username.contains(':'))
                || (self.mode == ProxyMode::Socks5
                    && (self.username.len() > 255 || password.is_empty() || password.len() > 255))
            {
                return Err(ConnectionError::Credentials);
            }
            // Encode literal percent signs as well as the characters escaped by Url.
            let username = zeroize::Zeroizing::new(self.username.replace('%', "%25"));
            let password = zeroize::Zeroizing::new(password.replace('%', "%25"));
            url.set_username(&username)
                .map_err(|_| ConnectionError::Credentials)?;
            url.set_password(Some(&password))
                .map_err(|_| ConnectionError::Credentials)?;
        }
        Ok(url)
    }
}

enum Route {
    System,
    Direct,
    Proxies(Vec<Proxy>),
}

impl Route {
    fn new(
        settings: &ProxySettings,
        password: Option<&SecretString>,
    ) -> Result<Self, ConnectionError> {
        match settings.mode {
            ProxyMode::System => {
                #[cfg(target_os = "linux")]
                if let Some(proxies) = gsettings::proxies()? {
                    return Ok(Self::Proxies(proxies));
                }
                Ok(Self::System)
            }
            ProxyMode::Direct => Ok(Self::Direct),
            _ => Ok(Self::Proxies(vec![
                Proxy::all(settings.proxy_url(password)?).map_err(|_| ConnectionError::Address)?,
            ])),
        }
    }

    fn builder(&self) -> ClientBuilder {
        let builder = Client::builder().user_agent(USER_AGENT);
        match self {
            Self::System => builder,
            Self::Direct => builder.no_proxy(),
            Self::Proxies(proxies) => proxies
                .iter()
                .cloned()
                .fold(builder.no_proxy(), ClientBuilder::proxy),
        }
    }
}

fn credential_store(id: Uuid) -> Result<KeyringStore, ConnectionError> {
    KeyringStore::for_entry(&format!("proxy-{id}")).ok_or(ConnectionError::Storage)
}

pub(crate) fn read_password(id: Uuid) -> Result<SecretString, ConnectionError> {
    credential_store(id)?
        .get()
        .map_err(|_| ConnectionError::Storage)?
        .ok_or(ConnectionError::PasswordRequired)
}

pub(crate) fn save_password(password: &SecretString) -> Result<Uuid, ConnectionError> {
    let id = Uuid::new_v4();
    credential_store(id)?
        .set(password)
        .map_err(|_| ConnectionError::Storage)?;
    Ok(id)
}

pub(crate) fn remove_password(id: Uuid) {
    if credential_store(id)
        .and_then(|store| store.delete().map_err(|_| ConnectionError::Storage))
        .is_err()
    {
        tracing::warn!("could not remove an unused proxy credential from keyring");
    }
}

struct Clients {
    route: Route,
    api: Client,
    images: Client,
}

/// Полностью подготовленная конфигурация, которую можно применить одним обновлением.
pub(crate) struct Connection {
    pub(crate) settings: ProxySettings,
    password: Option<SecretString>,
    clients: Result<Clients, ConnectionError>,
}

impl Connection {
    pub(crate) fn build(settings: ProxySettings, password: Option<SecretString>) -> Self {
        Self::with_timeout(settings, password, API_TIMEOUT)
    }

    fn with_timeout(
        settings: ProxySettings,
        password: Option<SecretString>,
        api_timeout: Duration,
    ) -> Self {
        let clients = (|| {
            let route = Route::new(&settings, password.as_ref())?;
            let api = route
                .builder()
                .timeout(api_timeout)
                .build()
                .map_err(|_| ConnectionError::Client)?;
            let images = route
                .builder()
                .timeout(Duration::from_secs(30))
                .build()
                .map_err(|_| ConnectionError::Client)?;
            Ok(Clients { route, api, images })
        })();
        Self {
            settings,
            password,
            clients,
        }
    }

    pub(crate) fn status(&self) -> Result<(), ConnectionError> {
        self.clients.as_ref().map(|_| ()).map_err(|error| *error)
    }

    pub(crate) async fn check(&self, base: &str) -> CheckResult {
        let clients = match &self.clients {
            Ok(clients) => clients,
            Err(error) => return CheckResult::Configuration(*error),
        };
        let client = match clients
            .route
            .builder()
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .build()
        {
            Ok(client) => client,
            Err(_) => return CheckResult::Configuration(ConnectionError::Client),
        };
        match client.get(format!("{}{CHECK_PATH}", base)).send().await {
            Ok(response) if response.status().is_success() => CheckResult::Success,
            Ok(response)
                if response.status() == reqwest::StatusCode::PROXY_AUTHENTICATION_REQUIRED =>
            {
                CheckResult::ProxyAuth
            }
            Ok(response) => CheckResult::Http(response.status().as_u16()),
            Err(error) if error.is_timeout() => CheckResult::Timeout,
            Err(error) if proxy_auth_required(&error) => CheckResult::ProxyAuth,
            Err(_) => CheckResult::Unavailable,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CheckResult {
    Success,
    Configuration(ConnectionError),
    ProxyAuth,
    Http(u16),
    Timeout,
    Unavailable,
}

/// Reqwest surfaces failed tunnel authentication as an error source, rather than a response.
pub(crate) fn proxy_auth_required(error: &reqwest::Error) -> bool {
    let mut source = std::error::Error::source(error);
    while let Some(error) = source {
        if matches!(
            error.to_string().as_str(),
            "tunnel error: proxy authorization required"
                | "proxy authentication required"
                | "SOCKS error: credentials not accepted"
                | "SOCKS error: server does not support user/pass authentication"
        ) {
            return true;
        }
        source = error.source();
    }
    false
}

/// Клиенты получают снимок активного подключения при начале запроса.
#[derive(Clone)]
pub(crate) struct Network(Arc<RwLock<Connection>>);

impl Network {
    pub(crate) fn new(settings: ProxySettings) -> Self {
        Self(Arc::new(RwLock::new(Connection::build(settings, None))))
    }

    #[cfg(test)]
    pub(crate) fn for_tests(timeout: Duration) -> Self {
        let settings = ProxySettings {
            mode: ProxyMode::Direct,
            ..ProxySettings::default()
        };
        Self(Arc::new(RwLock::new(Connection::with_timeout(
            settings, None, timeout,
        ))))
    }

    pub(crate) fn replace(&self, connection: Connection) {
        *self.0.write().expect("network state") = connection;
    }

    pub(crate) fn restore(settings: ProxySettings, id: Uuid) -> Connection {
        match read_password(id) {
            Ok(password) => Connection::build(settings, Some(password)),
            Err(error) => Connection {
                settings,
                password: None,
                clients: Err(error),
            },
        }
    }

    pub(crate) fn active(
        &self,
    ) -> (
        ProxySettings,
        Option<SecretString>,
        Result<(), ConnectionError>,
    ) {
        let active = self.0.read().expect("network state");
        (
            active.settings.clone(),
            active.password.clone(),
            active.status(),
        )
    }

    pub(crate) fn api(&self) -> Result<Client, ConnectionError> {
        self.0
            .read()
            .expect("network state")
            .clients
            .as_ref()
            .map(|clients| clients.api.clone())
            .map_err(|err| *err)
    }

    pub(crate) fn images(&self) -> Result<Client, ConnectionError> {
        self.0
            .read()
            .expect("network state")
            .clients
            .as_ref()
            .map(|clients| clients.images.clone())
            .map_err(|err| *err)
    }

    pub(crate) fn builder(&self) -> Result<ClientBuilder, ConnectionError> {
        let active = self.0.read().expect("network state");
        active
            .clients
            .as_ref()
            .map(|clients| clients.route.builder())
            .map_err(|error| *error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::net::{TcpListener, TcpStream};

    async fn headers(stream: &mut TcpStream) -> String {
        let mut bytes = Vec::new();
        while !bytes.ends_with(b"\r\n\r\n") {
            bytes.push(stream.read_u8().await.unwrap());
        }
        String::from_utf8(bytes).unwrap()
    }

    #[tokio::test]
    async fn body_limit_counts_chunked_bytes_and_allows_exact_limit() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().await.unwrap();
                headers(&mut stream).await;
                stream.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n").await.unwrap();
            }
        });
        let client = Client::builder().no_proxy().build().unwrap();
        let response = client.get(&url).send().await.unwrap();
        assert_eq!(read_body(response, 5).await.unwrap(), b"abcde");
        let response = client.get(&url).send().await.unwrap();
        assert!(matches!(
            read_body(response, 4).await,
            Err(BodyError::TooLarge)
        ));
        server.await.unwrap();
    }

    fn manual(mode: ProxyMode, listener: &TcpListener, username: &str) -> ProxySettings {
        ProxySettings {
            mode,
            host: "127.0.0.1".into(),
            port: listener.local_addr().unwrap().port(),
            username: username.into(),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn manual_http_routes_and_updates_all_clients() {
        let proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let settings = manual(ProxyMode::Http, &proxy, "demo");
        let connection = Connection::build(settings, Some("pass%25 /@".into()));
        let network = Network::for_tests(Duration::from_secs(2));
        network.replace(connection);

        let server = tokio::spawn(async move {
            for (path, authenticated) in [
                ("/api", true),
                ("/image", true),
                ("/update", true),
                ("/galleries/popular", false),
            ] {
                let (mut stream, _) = proxy.accept().await.unwrap();
                let request = headers(&mut stream).await;
                assert!(
                    request.starts_with(&format!("GET http://unresolvable.invalid{path} HTTP/1.1"))
                );
                assert_eq!(
                    request.contains("proxy-authorization: Basic ZGVtbzpwYXNzJTI1IC9A\r\n"),
                    authenticated
                );
                assert!(!request.contains("\r\nauthorization:"));
                stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .await
                    .unwrap();
            }
        });

        for (path, client) in [
            ("api", network.api().unwrap()),
            ("image", network.images().unwrap()),
            ("update", network.builder().unwrap().build().unwrap()),
        ] {
            let response = client
                .get(format!("http://unresolvable.invalid/{path}"))
                .timeout(Duration::from_secs(2))
                .send()
                .await
                .unwrap();
            assert!(response.status().is_success());
        }
        let (mut settings, _, _) = network.active();
        settings.username.clear();
        let result = Connection::build(settings, None)
            .check("http://unresolvable.invalid/")
            .await;
        assert!(matches!(result, CheckResult::Success));
        server.await.unwrap();
    }

    #[tokio::test]
    async fn rejected_connect_is_reported_as_proxy_authentication() {
        let proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let connection = Connection::build(manual(ProxyMode::Http, &proxy, ""), None);
        let server = tokio::spawn(async move {
            let (mut stream, _) = proxy.accept().await.unwrap();
            assert!(
                headers(&mut stream)
                    .await
                    .starts_with("CONNECT unresolvable.invalid:443 HTTP/1.1")
            );
            stream
                .write_all(
                    b"HTTP/1.1 407 Proxy Authentication Required\r\nContent-Length: 0\r\n\r\n",
                )
                .await
                .unwrap();
        });
        assert!(matches!(
            connection.check("https://unresolvable.invalid/").await,
            CheckResult::ProxyAuth
        ));
        server.await.unwrap();
    }

    #[tokio::test]
    async fn socks5_auth_preserves_credentials_and_sends_the_hostname_to_proxy() {
        let proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let connection = Connection::build(
            manual(ProxyMode::Socks5, &proxy, "user%"),
            Some("pass/@".into()),
        );
        let server = tokio::spawn(async move {
            let (mut stream, _) = proxy.accept().await.unwrap();
            assert_eq!(stream.read_u8().await.unwrap(), 5);
            let count = stream.read_u8().await.unwrap();
            let mut methods = vec![0; count.into()];
            stream.read_exact(&mut methods).await.unwrap();
            assert!(methods.contains(&2));
            stream.write_all(&[5, 2]).await.unwrap();

            let mut auth = [0; 14];
            stream.read_exact(&mut auth).await.unwrap();
            assert_eq!(&auth, b"\x01\x05user%\x06pass/@");
            stream.write_all(&[1, 0]).await.unwrap();

            let mut request = [0; 5];
            stream.read_exact(&mut request).await.unwrap();
            assert_eq!(request, [5, 1, 0, 3, 20]);
            let mut host_port = [0; 22];
            stream.read_exact(&mut host_port).await.unwrap();
            assert_eq!(&host_port, b"unresolvable.invalid\x00\x50");
            stream
                .write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 80])
                .await
                .unwrap();
            assert!(
                headers(&mut stream)
                    .await
                    .starts_with("GET /galleries/popular HTTP/1.1")
            );
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
                .await
                .unwrap();
        });
        assert!(matches!(
            connection.check("http://unresolvable.invalid/").await,
            CheckResult::Success
        ));
        server.await.unwrap();
    }

    #[tokio::test]
    async fn rejected_socks5_credentials_are_reported_as_proxy_authentication() {
        let proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let connection = Connection::build(
            manual(ProxyMode::Socks5, &proxy, "demo"),
            Some("pass".into()),
        );
        let server = tokio::spawn(async move {
            let (mut stream, _) = proxy.accept().await.unwrap();
            let mut methods = [0; 3];
            stream.read_exact(&mut methods).await.unwrap();
            assert_eq!(methods, [5, 1, 2]);
            stream.write_all(&[5, 2]).await.unwrap();
            let mut auth = [0; 11];
            stream.read_exact(&mut auth).await.unwrap();
            stream.write_all(&[1, 1]).await.unwrap();
        });
        assert!(matches!(
            connection.check("http://unresolvable.invalid/").await,
            CheckResult::ProxyAuth
        ));
        server.await.unwrap();
    }

    #[tokio::test]
    async fn manual_routes_do_not_fall_back_to_an_available_direct_origin() {
        let origin = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let dead_proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
        for mode in [ProxyMode::Http, ProxyMode::Https, ProxyMode::Socks5] {
            let connection = Connection::with_timeout(
                manual(mode, &dead_proxy, ""),
                None,
                Duration::from_millis(100),
            );
            let network = Network::for_tests(Duration::from_secs(1));
            network.replace(connection);
            let request = network
                .api()
                .unwrap()
                .get(format!("http://{}/", origin.local_addr().unwrap()));
            assert!(request.send().await.is_err());
        }
        assert!(
            tokio::time::timeout(Duration::from_millis(25), origin.accept())
                .await
                .is_err()
        );
    }

    #[test]
    fn saved_configuration_requires_a_password_and_cannot_serialize_it() {
        let settings = ProxySettings {
            mode: ProxyMode::Https,
            host: "::1".into(),
            port: 443,
            username: "demo".into(),
            credential: Some(Uuid::new_v4()),
        };
        assert_eq!(
            Connection::build(settings.clone(), None).status(),
            Err(ConnectionError::PasswordRequired)
        );
        let connection = Connection::build(settings.clone(), Some("only-in-memory".into()));
        assert!(connection.status().is_ok());
        let serialized = toml::to_string(&connection.settings).unwrap();
        assert!(!serialized.contains("password") && !serialized.contains("only-in-memory"));
        assert_eq!(
            toml::from_str::<ProxySettings>(&serialized).unwrap(),
            settings
        );
    }
}
