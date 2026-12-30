# nh-rs 1.8.3

[Русская версия](RELEASE-1.8.3.md)

## Changes

- In single-page mode, turning forward from the last page returns to the gallery. This works in the desktop app and the browser reader on phones.
- Account settings show the client's internal request limit and the number of requests before the latest 429. API measurements are documented separately.
- Following checks pause between pages, wait after a 429 and retry the interrupted page up to three times. Filtered searches use the account API key when available.
- The Linux installer adds runtime libraries for DEB and ZIP on Debian/Ubuntu and Arch Linux derivatives.

## Update

Download the build for your system from the [release page](https://github.com/nh-rust/nh-rs/releases/latest). For phone access, choose the `local-web` edition; keep the desktop app running on the same network.
