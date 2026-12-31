//! Обновление упакованных portable-сборок через GitHub Releases.

// macOS-бета (M1): `fs::` используется только в portable-ветках Linux/
// Windows (marked_portable и т.п.) — под macOS импорт раздельный.
#[cfg(not(target_os = "macos"))]
use std::fs;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use anyhow::{Context as _, Result, ensure};
use reqwest::Url;
use semver::Version;
use serde::Deserialize;
use sha2::{Digest as _, Sha256};
use tempfile::NamedTempFile;

use super::BuildVariant;
use crate::ui::i18n::tr;
#[cfg(windows)]
use crate::ui::i18n::tr_format;

#[derive(Debug, thiserror::Error)]
pub(crate) enum InstallMessage {
    #[error("{0}")]
    Text(&'static str),
    #[cfg(windows)]
    #[error("Restore {} from {}", target.display(), backup.display())]
    Restore { target: PathBuf, backup: PathBuf },
}

impl InstallMessage {
    pub(crate) fn user_message(&self) -> String {
        match self {
            Self::Text(key) => tr(key),
            #[cfg(windows)]
            Self::Restore { target, backup } => tr_format!(
                "Восстановите файл {} из резервной копии {}.",
                "Restore {} from the backup at {}.",
                target.display(),
                backup.display()
            ),
        }
    }
}

use InstallMessage::Text;

const MAX_BYTES: u64 = 256 * 1024 * 1024;
// macOS-бета (M1): portable-метки нужны только там, где есть portable-
// обновления; на macOS `current_target()` всегда None.
#[cfg(not(target_os = "macos"))]
const MARKER: &str = "nh-rs-portable.txt";
#[cfg(not(target_os = "macos"))]
const MARKER_CONTENTS: &[u8] = b"nh-rs portable v1\n";
#[cfg(windows)]
const BACKUP: &str = ".nh-rs-update-previous.exe";

#[derive(Deserialize)]
pub(super) struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    LinuxZip,
    WindowsZip,
    AppImage,
    Standalone,
}

impl Format {
    fn suffix(self) -> &'static str {
        match self {
            Self::LinuxZip => "-linux-x86_64.zip",
            Self::WindowsZip => "-windows-x64.zip",
            Self::AppImage => "-x86_64.AppImage",
            Self::Standalone if cfg!(windows) => "-windows-x64.exe",
            Self::Standalone => "-linux-x86_64.bin",
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn is_named_binary(self, path: &Path) -> bool {
        let Some(stem) = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_suffix(self.suffix()))
        else {
            return false;
        };
        [BuildVariant::LocalWeb, BuildVariant::Minimum]
            .into_iter()
            .any(|variant| {
                stem.strip_prefix(variant.artifact_prefix())
                    .and_then(|version| version.strip_prefix('-'))
                    .is_some_and(|version| Version::parse(version).is_ok())
            })
    }
}

pub(super) fn has_local_web_asset(version: &Version, assets: &[Asset]) -> bool {
    let name = format!("{}-{version}", BuildVariant::LocalWeb.artifact_prefix());
    let mut compatible = vec![format!("{name}{}", Format::Standalone.suffix())];
    if cfg!(windows) {
        compatible.extend([
            format!("{name}{}", Format::WindowsZip.suffix()),
            format!("{name}-setup-x64.exe"),
            format!("{name}-x64.msi"),
        ]);
    } else {
        compatible.extend([
            format!("{name}{}", Format::LinuxZip.suffix()),
            format!("{name}{}", Format::AppImage.suffix()),
            format!("{name}-x86_64.flatpak"),
            format!("nh-rs-local-web_{version}-1_amd64.deb"),
        ]);
    }
    cfg!(target_arch = "x86_64") && assets.iter().any(|asset| compatible.contains(&asset.name))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InstallPlan {
    target: PathBuf,
    metadata: (u64, SystemTime),
    format: Format,
    url: Url,
    size: u64,
    digest: [u8; 32],
    zip_member: Option<String>,
}

#[cfg(not(target_os = "macos"))]
fn marked_portable(target: &Path) -> bool {
    let Some(parent) = target.parent() else {
        return false;
    };
    let marker = parent.join(MARKER);
    let Ok(meta) = marker.symlink_metadata() else {
        return false;
    };
    meta.is_file()
        && meta.len() == MARKER_CONTENTS.len() as u64
        && fs::read(marker).is_ok_and(|contents| contents == MARKER_CONTENTS)
}

// macOS-бета (M1): portable-замена исполняемого файла не поддерживается —
// macOS-сборка распространяется .app/.dmg; план установки не строится.
#[cfg(target_os = "macos")]
fn current_target() -> Option<(Format, PathBuf)> {
    None
}

#[cfg(not(target_os = "macos"))]
fn current_target() -> Option<(Format, PathBuf)> {
    if !cfg!(target_arch = "x86_64") {
        return None;
    }
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    #[cfg(target_os = "linux")]
    {
        if Path::new("/.flatpak-info").exists() {
            return None;
        }
        if let (Some(image), Some(app_dir)) =
            (std::env::var_os("APPIMAGE"), std::env::var_os("APPDIR"))
        {
            let app_dir = PathBuf::from(app_dir).canonicalize().ok()?;
            let image = PathBuf::from(image);
            if !app_dir.is_absolute()
                || !exe.starts_with(&app_dir)
                || !image.is_absolute()
                || !image.symlink_metadata().ok()?.is_file()
            {
                return None;
            }
            let image = image.canonicalize().ok()?;
            check_binary(&mut File::open(&image).ok()?, Format::AppImage).ok()?;
            return Some((Format::AppImage, image));
        }
        if Format::Standalone.is_named_binary(&exe) {
            return Some((Format::Standalone, exe));
        }
        (exe.file_name()? == "nh-rs" && marked_portable(&exe)).then_some((Format::LinuxZip, exe))
    }
    #[cfg(windows)]
    {
        let folder = exe.parent()?;
        if Format::Standalone.is_named_binary(&exe) {
            return Some((Format::Standalone, exe));
        }
        (exe.file_name()? == "nh-rs.exe"
            && !folder.join("Uninstall.exe").exists()
            && marked_portable(&exe))
        .then_some((Format::WindowsZip, exe))
    }
}

fn stamp(path: &Path) -> io::Result<(u64, SystemTime)> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a regular file",
        ));
    }
    Ok((meta.len(), meta.modified()?))
}

impl InstallPlan {
    pub(super) fn detect(
        version: &Version,
        tag: &str,
        assets: &[Asset],
        variant: BuildVariant,
    ) -> Option<Self> {
        let (format, target) = current_target()?;
        Self::from_assets(version, tag, assets, format, target, variant)
    }

    fn from_assets(
        version: &Version,
        tag: &str,
        assets: &[Asset],
        format: Format,
        target: PathBuf,
        variant: BuildVariant,
    ) -> Option<Self> {
        let name = format!("{}-{version}{}", variant.artifact_prefix(), format.suffix());
        let asset = assets.iter().find(|asset| asset.name == name)?;
        let expected_url = format!(
            "{}/releases/download/{tag}/{name}",
            env!("CARGO_PKG_REPOSITORY")
        );
        if asset.browser_download_url != expected_url || !(1..=MAX_BYTES).contains(&asset.size) {
            return None;
        }
        let digest = asset.digest.as_deref()?.strip_prefix("sha256:")?;
        if digest.len() != 64 || !digest.is_ascii() {
            return None;
        }
        let mut bytes = [0; 32];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&digest[index * 2..index * 2 + 2], 16).ok()?;
        }
        let zip_member = match format {
            Format::LinuxZip => Some(format!("{}/nh-rs", name.strip_suffix(".zip")?)),
            Format::WindowsZip => Some("nh-rs.exe".into()),
            Format::AppImage | Format::Standalone => None,
        };
        Some(Self {
            metadata: stamp(&target).ok()?,
            target,
            format,
            url: Url::parse(&expected_url).ok()?,
            size: asset.size,
            digest: bytes,
            zip_member,
        })
    }
}

fn release_host(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && matches!(
            url.host_str(),
            Some(
                "github.com"
                    | "release-assets.githubusercontent.com"
                    | "objects.githubusercontent.com"
            )
        )
}

/// Загружает проверенный файл, подменяет исполняемый файл и оставляет перезапуск пользователю.
pub(crate) async fn install(plan: InstallPlan, network: crate::network::Network) -> Result<()> {
    let parent = plan
        .target
        .parent()
        .context(Text("Не найден каталог установки."))?;
    let mut downloaded =
        NamedTempFile::new_in(parent).context(Text("Нет доступа к каталогу установки."))?;
    let client = network
        .builder()
        .context(Text("Проверьте параметры в разделе «Подключение»."))?
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(300))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() < 5 && release_host(attempt.url()) {
                attempt.follow()
            } else {
                attempt.error("unexpected release redirect")
            }
        }))
        .build()?;
    let mut response = client
        .get(plan.url.clone())
        .send()
        .await
        .context(Text("Не удалось загрузить файл обновления."))?
        .error_for_status()
        .context(Text("GitHub не выдал файл обновления."))?;
    let mut digest = Sha256::new();
    let mut received = 0;
    while let Some(chunk) = response
        .chunk()
        .await
        .context(Text("Загрузка прервалась."))?
    {
        received += chunk.len() as u64;
        ensure!(
            received <= plan.size,
            Text("Размер файла не совпадает с размером в релизе.")
        );
        digest.update(&chunk);
        downloaded
            .write_all(&chunk)
            .context(Text("Не удалось записать файл обновления."))?;
    }
    verify(received, digest, &plan)?;
    install_verified(downloaded, &plan)
}

fn install_verified(downloaded: NamedTempFile, plan: &InstallPlan) -> Result<()> {
    if let Some(member) = &plan.zip_member {
        let parent = plan
            .target
            .parent()
            .context(Text("Не найден каталог установки."))?;
        let mut zip =
            zip::ZipArchive::new(downloaded.reopen()?).context(Text("Некорректный ZIP-архив."))?;
        let mut entry = zip
            .by_name(member)
            .context(Text("В ZIP нет исполняемого файла nh-rs."))?;
        ensure!(
            entry.is_file() && !entry.is_symlink() && entry.size() <= MAX_BYTES,
            Text("Некорректный исполняемый файл в ZIP.")
        );
        let mut staged = NamedTempFile::new_in(parent)?;
        let copied = io::copy(&mut (&mut entry).take(MAX_BYTES + 1), &mut staged)?;
        ensure!(
            copied == entry.size(),
            Text("Неверный размер исполняемого файла в ZIP.")
        );
        commit(staged, plan)
    } else {
        commit(downloaded, plan)
    }
}

fn verify(received: u64, digest: Sha256, plan: &InstallPlan) -> Result<()> {
    let digest: [u8; 32] = digest.finalize().into();
    ensure!(
        received == plan.size && digest == plan.digest,
        Text("Проверка SHA-256 или размера файла не пройдена.")
    );
    Ok(())
}

fn check_binary(file: &mut File, format: Format) -> Result<()> {
    file.rewind()?;
    let mut header = [0; 12];
    file.read_exact(&mut header)?;
    let valid = match format {
        Format::LinuxZip => header.starts_with(b"\x7fELF"),
        Format::AppImage => header.starts_with(b"\x7fELF") && &header[8..11] == b"AI\x02",
        Format::WindowsZip => header.starts_with(b"MZ"),
        Format::Standalone if cfg!(windows) => header.starts_with(b"MZ"),
        Format::Standalone => header.starts_with(b"\x7fELF"),
    };
    ensure!(
        valid,
        Text("Формат исполняемого файла не совпадает с форматом установки.")
    );
    Ok(())
}

fn commit(mut file: NamedTempFile, plan: &InstallPlan) -> Result<()> {
    check_binary(file.as_file_mut(), plan.format)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(plan.target.with_file_name(".nh-rs-update.lock"))?;
    lock.try_lock()
        .context(Text("В этом каталоге уже устанавливается обновление."))?;
    ensure!(
        stamp(&plan.target)? == plan.metadata,
        Text("Файл установки изменился. Проверьте обновления заново.")
    );
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&plan.target)?.permissions().mode() & 0o777;
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(mode))?;
    }
    file.as_file().sync_all()?;
    replace(file, &plan.target).context(Text("Не удалось заменить файл установки."))
}

// macOS-бета (M1): под macOS компилируется, но недостижимо —
// `current_target()` всегда None, план установки не строится.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn replace(file: NamedTempFile, target: &Path) -> Result<()> {
    file.persist(target)?;
    Ok(())
}

#[cfg(windows)]
fn replace(file: NamedTempFile, target: &Path) -> Result<()> {
    let backup = target.with_file_name(BACKUP);
    ensure!(
        !backup.exists(),
        Text("Предыдущее обновление ещё не завершено. Перезапустите приложение.")
    );
    fs::rename(target, &backup)?;
    if let Err(error) = file.persist_noclobber(target) {
        fs::rename(&backup, target).with_context(|| InstallMessage::Restore {
            target: target.to_owned(),
            backup,
        })?;
        return Err(error.into());
    }
    Ok(())
}

/// После запуска новой Windows-сборки старый исполняемый файл больше не нужен.
#[cfg(windows)]
pub(crate) fn clean_backup() {
    if let Some((Format::WindowsZip | Format::Standalone, target)) = current_target() {
        let _ = fs::remove_file(target.with_file_name(BACKUP));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    const ELF: &[u8] = b"\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00 test binary";
    const IMAGE: &[u8] = b"\x7fELF\x02\x01\x01\x00AI\x02\x00 test AppImage";

    fn variant_asset(variant: BuildVariant, format: Format, bytes: &[u8]) -> Asset {
        let name = format!("{}-2.0.0{}", variant.artifact_prefix(), format.suffix());
        Asset {
            browser_download_url: format!(
                "{}/releases/download/v2.0.0/{name}",
                env!("CARGO_PKG_REPOSITORY")
            ),
            name,
            size: bytes.len() as u64,
            digest: Some(format!("sha256:{:x}", Sha256::digest(bytes))),
        }
    }

    fn asset(format: Format, bytes: &[u8]) -> Asset {
        variant_asset(BuildVariant::Minimum, format, bytes)
    }

    #[test]
    fn local_web_assets_match_platform_and_exact_version() {
        let version = Version::new(2, 0, 0);
        for (format, supported) in [
            (Format::LinuxZip, cfg!(target_os = "linux")),
            (Format::AppImage, cfg!(target_os = "linux")),
            (Format::WindowsZip, cfg!(windows)),
            (Format::Standalone, true),
        ] {
            let assets = [variant_asset(BuildVariant::LocalWeb, format, ELF)];
            assert_eq!(
                has_local_web_asset(&version, &assets),
                supported && cfg!(target_arch = "x86_64")
            );
            assert!(!has_local_web_asset(&Version::new(2, 0, 1), &assets));
            assert!(!has_local_web_asset(&version, &[asset(format, ELF)]));
        }
    }

    fn plan(target: &Path, format: Format, asset: Asset) -> Option<InstallPlan> {
        InstallPlan::from_assets(
            &Version::new(2, 0, 0),
            "v2.0.0",
            &[asset],
            format,
            target.to_owned(),
            BuildVariant::Minimum,
        )
    }

    // macOS-бета (M1): portable-тесты — только там, где есть portable.
    #[test]
    #[cfg(not(target_os = "macos"))]
    fn selects_only_matching_platform_asset_with_github_digest_and_url() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("nh-rs");
        fs::write(&target, ELF).unwrap();
        assert!(!marked_portable(&target));
        fs::write(dir.path().join(MARKER), MARKER_CONTENTS).unwrap();
        assert!(marked_portable(&target));
        assert!(plan(&target, Format::LinuxZip, asset(Format::WindowsZip, ELF)).is_none());
        let mut wrong = asset(Format::LinuxZip, ELF);
        wrong.browser_download_url = wrong.browser_download_url.replace("nh-rust", "unexpected");
        assert!(plan(&target, Format::LinuxZip, wrong).is_none());
        let mut missing = asset(Format::LinuxZip, ELF);
        missing.digest = None;
        assert!(plan(&target, Format::LinuxZip, missing).is_none());
        assert!(plan(&target, Format::LinuxZip, asset(Format::LinuxZip, ELF)).is_some());
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn standalone_binary_names_keep_working_after_an_in_place_variant_switch() {
        let format = Format::Standalone;
        for variant in [BuildVariant::Minimum, BuildVariant::LocalWeb] {
            let filename = format!("{}-2.0.0{}", variant.artifact_prefix(), format.suffix());
            assert!(format.is_named_binary(Path::new(&filename)));
        }
        assert!(!format.is_named_binary(Path::new("nh-rs-2.0.0-setup-x64.exe")));
        assert!(!format.is_named_binary(Path::new(&format!("nh-rs{}", format.suffix()))));
    }

    #[test]
    fn selects_the_requested_variant_and_its_archive_member_without_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("nh-rs");
        fs::write(&target, ELF).unwrap();
        let version = Version::new(2, 0, 0);
        let format = Format::LinuxZip;
        let assets = [
            variant_asset(BuildVariant::LocalWeb, format, ELF),
            asset(format, ELF),
        ];
        let select = |assets: &[Asset], variant| {
            InstallPlan::from_assets(&version, "v2.0.0", assets, format, target.clone(), variant)
        };
        assert!(select(&assets[..1], BuildVariant::Minimum).is_none());
        assert!(select(&assets[1..], BuildVariant::LocalWeb).is_none());
        for (variant, member) in [
            (BuildVariant::Minimum, "nh-rs-2.0.0-linux-x86_64/nh-rs"),
            (
                BuildVariant::LocalWeb,
                "nh-rs-local-web-2.0.0-linux-x86_64/nh-rs",
            ),
        ] {
            assert_eq!(
                select(&assets, variant).unwrap().zip_member.as_deref(),
                Some(member)
            );
        }
    }

    #[test]
    fn verifies_appimage_and_rejects_corruption_or_stale_target() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("nh-rs.AppImage");
        fs::write(&target, ELF).unwrap();
        let plan = plan(&target, Format::AppImage, asset(Format::AppImage, IMAGE)).unwrap();
        assert!(verify(plan.size, Sha256::new_with_prefix(ELF), &plan).is_err());
        assert!(verify(plan.size - 1, Sha256::new_with_prefix(IMAGE), &plan).is_err());
        verify(plan.size, Sha256::new_with_prefix(IMAGE), &plan).unwrap();

        let stage = || {
            let mut image = NamedTempFile::new_in(dir.path()).unwrap();
            image.write_all(IMAGE).unwrap();
            image
        };
        install_verified(stage(), &plan).unwrap();
        assert_eq!(fs::read(&target).unwrap(), IMAGE);
        assert!(install_verified(stage(), &plan).is_err());
        assert_eq!(fs::read(&target).unwrap(), IMAGE);
    }

    #[test]
    fn deflated_zip_updates_only_the_expected_executable() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("nh-rs");
        fs::write(&target, b"old executable").unwrap();
        let plan = plan(&target, Format::LinuxZip, asset(Format::LinuxZip, ELF)).unwrap();
        let mut archive = NamedTempFile::new_in(dir.path()).unwrap();
        let mut zip = zip::ZipWriter::new(archive.as_file_mut());
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("../unexpected", options).unwrap();
        zip.write_all(b"should not be installed").unwrap();
        zip.start_file(plan.zip_member.as_deref().unwrap(), options)
            .unwrap();
        zip.write_all(ELF).unwrap();
        zip.finish().unwrap();
        install_verified(archive, &plan).unwrap();
        assert_eq!(fs::read(&target).unwrap(), ELF);
        assert!(!dir.path().join("unexpected").exists());
    }

    #[tokio::test]
    async fn download_checks_digest_before_replacing_file() {
        use wiremock::{
            Mock, MockServer, ResponseTemplate,
            matchers::{method, path},
        };

        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/wrong"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![0; IMAGE.len()]))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/verified"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(IMAGE.to_vec()))
            .expect(1)
            .mount(&server)
            .await;
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("nh-rs.AppImage");
        fs::write(&target, ELF).unwrap();
        let mut plan = plan(&target, Format::AppImage, asset(Format::AppImage, IMAGE)).unwrap();
        plan.url = Url::parse(&format!("{}/wrong", server.uri())).unwrap();
        let network = crate::network::Network::for_tests(Duration::from_secs(12));
        assert!(install(plan.clone(), network.clone()).await.is_err());
        assert_eq!(fs::read(&target).unwrap(), ELF);
        plan.url.set_path("/verified");
        install(plan, network).await.unwrap();
        assert_eq!(fs::read(&target).unwrap(), IMAGE);
    }
}
