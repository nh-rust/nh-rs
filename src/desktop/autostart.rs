//! Per-user login startup, using the installed launcher rather than a build path.

pub(super) async fn set(enabled: bool) -> anyhow::Result<()> {
    #[cfg(target_os = "linux")]
    if std::path::Path::new("/.flatpak-info").exists() {
        use ashpd::desktop::background::Background;
        let request = Background::request()
            .reason(crate::ui::i18n::tr_static("Запускать при входе в систему"))
            .auto_start(enabled)
            .send()
            .await?;
        anyhow::ensure!(
            request.response()?.auto_start() == enabled,
            "login startup request denied"
        );
        return Ok(());
    }
    set_native(enabled)
}

// macOS-бета (M1): автозапуск через LaunchAgent вне области беты — no-op.
#[cfg(target_os = "macos")]
fn set_native(_enabled: bool) -> anyhow::Result<()> {
    Ok(())
}

#[cfg(target_os = "linux")]
fn set_native(enabled: bool) -> anyhow::Result<()> {
    let dirs =
        directories::BaseDirs::new().ok_or_else(|| anyhow::anyhow!("no XDG config directory"))?;
    let file = dirs
        .config_dir()
        .join("autostart")
        .join(format!("{}.desktop", super::APP_ID));
    if !enabled {
        return match std::fs::remove_file(file) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.into()),
        };
    }
    let executable = std::env::var_os("APPIMAGE")
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_file())
        .map_or_else(std::env::current_exe, Ok)?;
    anyhow::ensure!(executable.is_file(), "login startup executable is missing");
    let exec = desktop_exec(
        executable
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("non-UTF-8 executable path"))?,
    )?;
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=nh-rs\nExec={exec}\nIcon={}\nTerminal=false\n",
        super::APP_ID
    );
    crate::settings::atomic_write(&file, entry.as_bytes())?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn desktop_exec(path: &str) -> anyhow::Result<String> {
    anyhow::ensure!(!path.contains(['\n', '\r']), "invalid desktop command path");
    // Exec quoting is applied after Desktop Entry string unescaping.
    let quoted = path
        .replace('\\', "\\\\\\\\")
        .replace('"', "\\\\\"")
        .replace('$', "\\\\$")
        .replace('`', "\\\\`")
        .replace('%', "%%")
        .replace('\t', "\\t");
    Ok(format!("\"{quoted}\""))
}

#[cfg(target_os = "windows")]
fn set_native(enabled: bool) -> anyhow::Result<()> {
    use windows_registry::CURRENT_USER;

    let key = CURRENT_USER.create(r"Software\Microsoft\Windows\CurrentVersion\Run")?;
    if enabled {
        let path = std::env::current_exe()?;
        key.set_string("nh-rs", format!("\"{}\"", path.display()))?;
    } else if let Err(error) = key.remove_value("nh-rs") {
        // ERROR_FILE_NOT_FOUND: removing an absent startup entry is success.
        if error.code().0 as u32 != 0x80070002 {
            return Err(error.into());
        }
    }
    Ok(())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn desktop_exec_quotes_path_and_leaves_no_field_codes() {
        assert_eq!(
            super::desktop_exec("/a path/100% $app").unwrap(),
            r#""/a path/100%% \\$app""#
        );
        assert!(super::desktop_exec("/line\nbreak").is_err());
    }
}
