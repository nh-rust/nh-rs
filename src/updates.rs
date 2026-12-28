//! Проверка стабильного выпуска и установка portable-обновлений.

use std::time::Duration;

use reqwest::StatusCode;
use semver::Version;
use serde::Deserialize;

mod portable;
#[cfg(windows)]
pub(crate) use portable::clean_backup;
pub(crate) use portable::{InstallMessage, InstallPlan, install};

/// Версия установленной сборки из манифеста Cargo.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST: &str = "https://api.github.com/repos/nh-rust/nh-rs/releases/latest";

/// Результат проверки. Отсутствие публичного релиза не подтверждает актуальность.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Update {
    Current,
    Available {
        version: Version,
        install: Option<Box<InstallPlan>>,
    },
    NotFound,
    Limited,
    Invalid,
    Unavailable,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    assets: Vec<portable::Asset>,
}

fn compare(current: &str, tag: &str) -> Update {
    let tag = tag.strip_prefix('v').unwrap_or(tag);
    let (Ok(local), Ok(remote)) = (Version::parse(current), Version::parse(tag)) else {
        return Update::Invalid;
    };
    if remote.pre.is_empty() && remote.cmp_precedence(&local).is_gt() {
        Update::Available {
            version: remote,
            install: None,
        }
    } else {
        Update::Current
    }
}

/// Запрашивает только метаданные выпуска, без учётных данных сервиса манги.
pub(crate) async fn check(network: crate::network::Network) -> Update {
    check_at(LATEST, network).await
}

async fn check_at(url: &str, network: crate::network::Network) -> Update {
    let Ok(builder) = network.builder() else {
        return Update::Unavailable;
    };
    let Ok(client) = builder.timeout(Duration::from_secs(12)).build() else {
        return Update::Unavailable;
    };
    let Ok(response) = client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
    else {
        return Update::Unavailable;
    };
    match response.status() {
        StatusCode::OK => match response.json::<Release>().await {
            Ok(release) => match compare(VERSION, &release.tag_name) {
                Update::Available { version, .. } => {
                    let install = InstallPlan::detect(&version, &release.tag_name, release.assets)
                        .map(Box::new);
                    Update::Available { version, install }
                }
                other => other,
            },
            Err(_) => Update::Invalid,
        },
        StatusCode::NOT_FOUND => Update::NotFound,
        StatusCode::TOO_MANY_REQUESTS => Update::Limited,
        StatusCode::FORBIDDEN
            if response
                .headers()
                .get("x-ratelimit-remaining")
                .is_some_and(|v| v == "0") =>
        {
            Update::Limited
        }
        _ => Update::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{method, path},
    };

    #[test]
    fn stable_versions_use_numeric_precedence() {
        assert!(matches!(
            compare("1.9.0", "v1.10.0"),
            Update::Available { .. }
        ));
        assert_eq!(compare("1.0.0", "1.0.0+build.5"), Update::Current);
        assert_eq!(compare("1.0.0", "v0.9.9"), Update::Current);
        assert_eq!(compare("1.0.0", "v2.0.0-beta.1"), Update::Current);
        assert_eq!(compare("1.0.0", "latest"), Update::Invalid);
    }

    #[tokio::test]
    async fn public_check_distinguishes_release_from_missing_or_failed_response() {
        let server = MockServer::start().await;
        for (code, expected) in [
            (
                200,
                Update::Available {
                    version: Version::new(99, 0, 0),
                    install: None,
                },
            ),
            (404, Update::NotFound),
            (429, Update::Limited),
            (503, Update::Unavailable),
        ] {
            let endpoint = format!("/{code}/releases/latest");
            Mock::given(method("GET"))
                .and(path(&endpoint))
                .respond_with(
                    ResponseTemplate::new(code)
                        .set_body_json(serde_json::json!({"tag_name":"v99.0.0"})),
                )
                .expect(1)
                .mount(&server)
                .await;
            assert_eq!(
                check_at(
                    &format!("{}{endpoint}", server.uri()),
                    crate::network::Network::for_tests(Duration::from_secs(12))
                )
                .await,
                expected
            );
        }
        for request in server.received_requests().await.unwrap() {
            assert!(!request.headers.contains_key("authorization"));
            assert!(request.headers.contains_key("user-agent"));
        }
    }
}
