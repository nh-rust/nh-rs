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

/// Release variant; the installed variant is determined at compile time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BuildVariant {
    Minimum,
    LocalWeb,
}

impl BuildVariant {
    pub(crate) const INSTALLED: Self = if cfg!(feature = "local-web") {
        Self::LocalWeb
    } else {
        Self::Minimum
    };

    fn artifact_prefix(self) -> &'static str {
        match self {
            Self::Minimum => "nh-rs",
            Self::LocalWeb => "nh-rs-local-web",
        }
    }
}

/// Результат проверки. Отсутствие публичного релиза не подтверждает актуальность.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Update {
    Current,
    Available {
        version: Version,
        variant: BuildVariant,
        install: Option<Box<InstallPlan>>,
    },
    NotFound,
    Limited,
    Invalid,
    Unavailable,
    LocalWebUnavailable,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    assets: Vec<portable::Asset>,
}

fn compare(current: &str, tag: &str, installed: BuildVariant, target: BuildVariant) -> Update {
    let tag = tag.strip_prefix('v').unwrap_or(tag);
    let (Ok(local), Ok(remote)) = (Version::parse(current), Version::parse(tag)) else {
        return Update::Invalid;
    };
    let order = remote.cmp_precedence(&local);
    if remote.pre.is_empty() && (order.is_gt() || (order.is_eq() && installed != target)) {
        Update::Available {
            version: remote,
            variant: target,
            install: None,
        }
    } else if installed != target {
        Update::LocalWebUnavailable
    } else {
        Update::Current
    }
}

/// Запрашивает только метаданные выпуска, без учётных данных сервиса манги.
pub(crate) async fn check(network: crate::network::Network, target: BuildVariant) -> Update {
    check_at(LATEST, network, target).await
}

async fn check_at(url: &str, network: crate::network::Network, target: BuildVariant) -> Update {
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
        StatusCode::OK => match crate::network::read_body(response, 1024 * 1024)
            .await
            .ok()
            .and_then(|body| serde_json::from_slice::<Release>(&body).ok())
        {
            Some(release) => {
                match compare(VERSION, &release.tag_name, BuildVariant::INSTALLED, target) {
                    Update::Available { version, .. } => {
                        if target == BuildVariant::LocalWeb
                            && !portable::has_local_web_asset(&version, &release.assets)
                        {
                            return Update::LocalWebUnavailable;
                        }
                        let install = InstallPlan::detect(
                            &version,
                            &release.tag_name,
                            &release.assets,
                            target,
                        )
                        .map(Box::new);
                        Update::Available {
                            version,
                            variant: target,
                            install,
                        }
                    }
                    other => other,
                }
            }
            None => Update::Invalid,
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
        let compare =
            |current, tag| compare(current, tag, BuildVariant::Minimum, BuildVariant::Minimum);
        assert!(matches!(
            compare("1.9.0", "v1.10.0"),
            Update::Available { .. }
        ));
        assert_eq!(compare("1.0.0", "1.0.0+build.5"), Update::Current);
        assert_eq!(compare("1.0.0", "v0.9.9"), Update::Current);
        assert_eq!(compare("1.0.0", "v2.0.0-beta.1"), Update::Current);
        assert_eq!(compare("1.0.0", "latest"), Update::Invalid);
    }

    #[test]
    fn switching_to_local_web_accepts_the_same_version_but_never_a_downgrade() {
        let compare = |tag| compare("2.0.0", tag, BuildVariant::Minimum, BuildVariant::LocalWeb);
        for tag in ["v2.0.0", "v2.0.1"] {
            assert!(matches!(
                compare(tag),
                Update::Available {
                    variant: BuildVariant::LocalWeb,
                    ..
                }
            ));
        }
        for tag in ["v1.9.0", "v2.1.0-beta.1"] {
            assert_eq!(compare(tag), Update::LocalWebUnavailable);
        }
    }

    #[tokio::test]
    async fn public_check_distinguishes_release_from_missing_or_failed_response() {
        let server = MockServer::start().await;
        let portable_name = if cfg!(windows) {
            "nh-rs-local-web-99.0.0-windows-x64.zip"
        } else {
            "nh-rs-local-web-99.0.0-linux-x86_64.zip"
        };
        for (code, expected) in [
            (
                200,
                Update::Available {
                    version: Version::new(99, 0, 0),
                    variant: BuildVariant::INSTALLED,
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
                        .set_body_json(serde_json::json!({"tag_name":"v99.0.0", "assets": [{
                            "name": portable_name,
                            "browser_download_url": format!("{}/releases/download/v99.0.0/{portable_name}", env!("CARGO_PKG_REPOSITORY")),
                            "size": 100,
                        }]})),
                )
                .expect(1)
                .mount(&server)
                .await;
            assert_eq!(
                check_at(
                    &format!("{}{endpoint}", server.uri()),
                    crate::network::Network::for_tests(Duration::from_secs(12)),
                    BuildVariant::INSTALLED,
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
