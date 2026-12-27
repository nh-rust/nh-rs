# nh-rs User Guide

> English translation of [USER_GUIDE.md](USER_GUIDE.md). This document is AI-assisted and may contain errors.

## Installation

Download a Linux or Windows artifact from the releases page. Linux supports DEB, AppImage, portable ZIP and Flatpak. Windows supports MSI, NSIS, EXE and portable ZIP. The repository build instructions are in [BUILD_EN.md](../BUILD_EN.md).

## First launch

1. Start nh-rs and enter the API key in the masked field.
2. Select **Validate and save**. The key is checked with `GET /user` and saved only after a successful response.
3. If the Linux system keyring is unavailable, choose retry, encrypted passphrase file or session storage.

Session storage keeps the key only until exit. The passphrase file requires a passphrase of at least eight characters and cannot be recovered if forgotten.

## Language

Open **Settings → Interface language** and select **System**, **Русский**, or **English**. System mode uses the operating system locale and falls back to English for unsupported locales. As of version 1.5.0, the built-in UI is **100% translated into English**. Gallery titles, tags, comments, and profile data are shown in their original language. The English interface and this guide are AI-assisted translations and may contain errors.

## Catalog and search

The catalog supports pagination, title/tag search, sorting, filters, favorites and compact or large cards. Filters are saved in `settings.toml` and apply to the catalog, search and tag lists. Tags, artists and groups can be opened from the Tags screen or from gallery details.

## Reading

Open a gallery and select **Read**. The reader supports continuous scrolling and single-page mode. Page images are preloaded and cached in memory and on disk. RTL reverses single-page navigation. Leaving the reader records the current page in reading history.

The Details screen also supports offline download and CBZ export. Offline copies appear in the Offline section; CBZ archives are saved to the selected downloads folder.

## Account features

With a valid API key, nh-rs can read account favorites, comments and profile data. Publishing a comment, editing a profile, changing a password and uploading an avatar open the official website in the default browser.

## Troubleshooting

- For a 401/403 response, nh-rs removes the rejected key and returns to onboarding.
- For rate limits, wait for the displayed retry period and select Retry.
- On Linux, start GNOME Keyring or KWallet if you want system keyring storage.
- Use `NH_RS_MOCK_API=1` to test the interface without network access.
