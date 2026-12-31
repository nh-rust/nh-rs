# nh-rs User Guide

[Русская версия](USER_GUIDE.md)

> English translation of [USER_GUIDE.md](USER_GUIDE.md). This document is AI-assisted and may contain errors.

Instructions for version `1.9.0`.

## 📦 Installation

To install the latest release interactively, run `bash packaging/install-linux.sh` on Linux or `packaging\windows\install.bat` on Windows. Choose the edition first (Enter for `local-web`, `1` for the edition without it), then the installation format.

On Linux, DEB requires `sudo` and APT; AppImage and ZIP are placed under `~/.local`. After installation, nh-rs appears in the application menu. To uninstall, run `bash packaging/uninstall-linux.sh` and select the installed format. If both Flatpak branches are installed, choose one; shared shortcuts are removed when the last branch is uninstalled. Uninstalling does not remove settings, keyring entries or user data.

- **Linux:** for DEB use `sudo apt install ./nh-rs_1.9.0-1_amd64.deb`. For AppImage, run `chmod +x nh-rs-1.9.0-x86_64.AppImage` and then start it. For portable ZIP, unpack the archive and run `nh-rs`. Flatpak requires Freedesktop Platform 25.08; see [Flatpak installation](../BUILD_EN.md#flatpak).
- **Windows:** open the MSI, choose a directory in the wizard and confirm the all-users installation. Start **nh-rs** from the Start menu. Use NSIS for a per-user installation, or EXE / unpacked ZIP for a portable run. The app starts without a console. If MSI fails, [create an installer log](../BUILD_EN.md#msi).
- **macOS (beta, macOS 12 Monterey minimum):** get `nh-rs-<version>-macos-universal.dmg` from a release or from CI artifacts (the **macOS** workflow, packaging job), open the `.dmg` and drag **nh-rs** to «Applications». The build is not certified by Apple (ad-hoc signature): on first launch Gatekeeper may block the window — open the app via its context menu ("Open") or run `xattr -dr com.apple.quarantine /Applications/nh-rs.app` in Terminal. The universal build runs on both Apple Silicon and Intel.

After a manual build, packages are in `dist/` at the repository root. Dependencies and format-specific instructions are in the [manual build guide](../BUILD_EN.md).
When downloading manually, choose a file with `local-web` in its name for local access.
MSI uses a Russian-language wizard; NSIS supports Russian and English.

### Interface language

Open **Settings → Interface → Interface language** and select **System**, **Russian** or **English**. System mode follows the OS locale and uses English when the locale is unsupported. The selector shows the English translation coverage: **100% of the built-in interface**. Gallery titles, tags, comments and profile data are shown in their original language. The English interface was prepared with AI assistance and may contain errors; suggest corrections through an issue or pull request.

### Appearance themes

**Settings → Interface → Theme** includes **Dark**, **Light**, **AMOLED**, **Sepia**,
**Midnight**, **Sakura** and **Matcha**. The circle next to each name shows the
theme's accent and background colors. The theme applies immediately and is
saved for the next launch. Use **Tint reader pages** to toggle the color layer
over reader pages; turn it off to see the original illustration colors.

### Exporting local lists

In **Bookmarks**, select **Export JSON** to save bookmarks to `nh-rs-bookmarks.json`, or **Import JSON** to add bookmarks from a previous export. In **Following**, **Export JSON** and **Import JSON** work with artists and groups through `nh-rs-followed.json`. Import merges records with the current data without duplicate IDs and does not overwrite existing records.

### Tags and following

The **Tags** section displays all records on the current page in one table. It can use up to five columns, while the number of rows depends on the number of records. Scroll the table to see the remaining tags. Arrows switch pages immediately. Name or popularity sorting applies to the loaded list and is saved separately for each tag type.

In the **Artists** and **Groups** tabs, **Follow** / **Unfollow** appears on the same line as the name and count. Hover over a row to see its full name.

The Following page shows up to 30 records. On a wide window they use up to five columns; on a narrow window, one. Long names wrap and are also available in a tooltip. Grids adapt to the width to the right of the sidebar. Clicking the logo opens the home page; the collapse button is beside the logo in the full sidebar and below it in the compact sidebar.

Requirements: Linux (X11/Wayland) or Windows 10/11. Linux system keyring storage requires a running Secret Service provider such as GNOME Keyring or KWallet; without one, the application offers fallback choices.

## 🚀 First launch

1. Start the application. The **Onboarding** screen shows the nh-rs logo and a language button. Select it before entering the key to switch between Russian and English. If the saved language differs from a supported system language, the screen offers to switch. You can dismiss the offer.
2. Enter the API key in the masked field and select **Validate and save**. The key is checked with `GET /user`:
   - accepted key → saved in protected storage and the catalog opens;
   - HTTP 401/403 → **The service rejected the key**; check the key and access rights;
   - network failure, service error or rate limit → the application reports the reason. A key is never saved after a failed validation.
3. If the system password store is unavailable, the application offers (§6.2 of `AGENTS.md`):
   - **Retry** after starting GNOME Keyring / KWallet;
   - **Encrypted file with password** (Linux only), which encrypts the key with an age passphrase. With this backend selected, onboarding asks for the API key, passphrase and confirmation, including after a restart. There is no separate file-unlock screen. The passphrase cannot be recovered; **Forgot password** deletes the file and clears the fields. Protection depends entirely on password strength (12+ characters recommended, eight-character minimum);
   - **Do not save**, which keeps the key in memory until exit and requires re-entry on every launch.

Windows uses Credential Manager. If storage fails, select **Retry** or **Do not save**. macOS uses Keychain; if storage fails, the same **Retry** and **Do not save** options are offered (there is no passphrase-file fallback on macOS).

The nhentai service issues API keys; see the [API documentation](https://nhentai.net/api/v2/docs).

## 📚 Catalog and search

**Trending now** in the sidebar shows the service's selection in its original order. **Refresh** requests it again. The section applies language, tag exclusions, and page-count filters. If incomplete metadata prevents verifying an exclusion, the card is hidden. Search and page controls are in the library.

**Back** sits in the upper-left corner of the content area. It returns to the previous section and is disabled on the home page when there is no history. Select a Shelf section from the sidebar. On a narrow window, the sidebar keeps icons with tooltips. **Catalog** returns to the current result, while the **nh-rs** logo opens the first page with saved filters. Select the last-work cover at the bottom of the panel to resume from the saved page.

- The heart on a cover adds or removes a work from local bookmarks.
- The sort button changes the order **on the current page**: original, title or page count. The grid button changes card size. The 3×3 and 2×2 icons indicate compact and normal modes. The selection survives restart.
- Filters are in Settings. Enter in the search field submits immediately.
- **Catalog** opens after the key is entered: the first result page with saved filters, `‹` / `›` pagination at the top and bottom of the feed.
- **Catalog filters** are set in Settings and apply to **all actions**: gallery lists, search and tag lists. When filters restrict the result (language, page count or exclusions), the heading becomes **Catalog · filters**.
- **Search** is the field in the list header. It accepts keywords and service tags, such as `language:...` and `-tag` for exclusions. Automatic search starts after one second without typing; Enter submits immediately. The saved filter preset is added to the query.
- After Enter, search, tag and settings fields lose focus; a click outside hides the cursor and outline. Clicking another field focuses it.
- **Tags** opens lists of tags, artists, groups, parodies, characters, categories and languages. It has type tabs, prefix search and pagination. Select **Artists** and enter the beginning of a name without `artist:`; the service returns up to 50 matches. Refine the query if the name is missing. In the catalog search use `artist:"artist name"`. Clicking a tag opens its gallery catalog (**Tag: {name}**); clearing the search in that catalog restores the galleries for the tag. Tags on gallery details are also clickable.
- Catalog, search and tag collections show up to 25 works in a grid of up to five columns in normal mode. Scroll to see lower rows. Click a card, or press Enter on a card selected with Tab, to open details.
- Hover over a title in catalog, favorites, history or offline-library cards to see the complete title. The reader header has the same tooltip.

### Pagination and navigation

Catalog page controls appear in the header and at the bottom of the feed. The bottom panel is centered: enter a page number between the arrows and press Enter. Navigation is available from page 1 through the last known page.

The mouse **Back** side button returns to the previous screen; **Forward** repeats a canceled transition.

If the service returns 401/403 because the key was rejected, the application removes the key and returns to Onboarding with a notice; enter a new key.

The first artist name appears below a card title. With multiple artists, the card shows **and N more**; hover to see all names. Click a name to open that artist’s works with the active filters. Each artist on a gallery page has its own link. Names can arrive after the cards: missing names, including those in old bookmarks and history, are loaded separately. If loading fails, select **Retry** beside the error.

## 📖 Reading

The reader reports an error if an image exceeds the size limits: 32 MiB per file, 16,384 pixels per side, 32 million pixels and 256 MiB for the main buffers of a single page. Very long pages and high-bit-depth images can exceed these limits even in small files.

While scrolling, the interface updates at the rate supported by the display and graphics stack. The app does not set a general 60 FPS cap. If Windows does not report the display rate, the graphics stack uses a fallback interval of about 60 Hz. The app does not redraw continuously while the screen is idle.

On a gallery page, **Copy link** puts its nhentai URL on the clipboard, and **Open in browser** opens the same page in your default browser.

In a narrow window, gallery action buttons show only their icons. Hover over a button to see its label. Widen the window to bring the labels back.

1. The catalog has a cover thumbnail beside each title. Gallery details show the cover and title. When present, groups, parodies and characters appear on separate rows beneath the artists, with the remaining tags listed below. Select a tag to browse its galleries. **Published on the site** shows the publication date and time in the computer’s time zone when present in service data; the UTC offset for that date is shown in parentheses. The page-preview grid is below; click a thumbnail to open it in the reader.
   If the time zone is unavailable, publication and comment times use `UTC+00:00`. Dates outside the supported range are hidden.
2. **Larger page previews** switches to larger thumbnails. The exact size depends on the window width. Select **Smaller page previews** to return to normal. The choice applies to all galleries.
3. Hold the left mouse button on a page preview to inspect it quickly. After 0.5 seconds, a full-size overlay opens over the details page. It remains open while the button is held and closes on release. A short click opens the regular reader at that page.
4. **Read** opens the reader in the selected mode. With vertical scrolling, pages load as you scroll and the next pages are preloaded. Loading pages reserve their expected height, so the scroll position does not jump.
5. A failed page load shows an error and **Retry**.
6. **← Back** returns to gallery details. **Home** opens the first catalog page with saved filters; leaving the reader records the current page in history.

Pages are cached in memory and on disk. When the memory cache fills up, older pages are evicted. Pages still on disk can reopen without another download. Clearing the cache leaves the current page on screen.

When you move quickly through a gallery, the reader cancels loads for skipped pages. Returning to them checks the cache and downloads missing pages as needed.

### Reading modes

The switches in the reader header apply immediately. The page layout and RTL settings are saved in `settings.toml` across restarts:

- **Reading focus** switches the reader interface to a black AMOLED background with muted white text. Image brightness and reading position are preserved. Select it again to return to the selected theme.
- **Mode: scrolling / Mode: single page** — vertical scrolling through all pages, or one page at a time with **‹ Back** / **Next ›** buttons. Neighboring pages are preloaded. When switching to scroll mode, the list opens at the current page.
- **RTL: on / off** — swaps the navigation buttons and page-turn areas in single-page mode.

In single-page mode, click the highlighted area on the right to go forward or on the left to go back. RTL swaps the sides. Available areas show arrows in every theme, and the highlight grows stronger on hover. On the last page, click the forward edge or **Back to gallery** to return to the current gallery. Reading history records the last page.

### Offline download

Select **Download for offline** on a gallery page. The download continues when changing sections. After all pages are saved, the gallery appears in the **Offline** grid with cover, page count and download date. Originals, previews and description are stored under the application data directory separately from the cache. **Offline: N pages** does not start another download.

Hover over an Offline cover and select **Delete**. The button is always visible on gallery details. Confirm the deletion, or select a highlighted card and press Delete in the grid. History, favorites and CBZ archives remain. Older versions stored only cache data; select **Download for offline** once to add such a gallery, using pages still available in cache.

## 💾 CBZ export

A gallery can be saved as a CBZ archive (a ZIP of pages that opens in any comic reader).

On gallery details, select **Save CBZ**. The application shows the full archive path. Choose another directory, confirm saving or select **Cancel**. After export, the full path to the completed file appears below the buttons.

In **Settings → Downloads and storage → CBZ export**, choose a permanent directory and enable **Do not ask where to save again**. The path and checkbox are saved immediately. The system Downloads directory is suggested by default. Replacing an existing archive requires separate confirmation even when the checkbox is enabled.

If a page cannot be exported, it is skipped and the final message reports the number skipped; the remaining pages are put in the archive. Export stops when leaving the screen and unfinished files are removed. Torrents are not supported because the service API has no torrent endpoint.

## 👣 Following artists and groups

1. In **Tags → Artists** or **Tags → Groups**, select **Follow**. In an artist or group catalog, select **Follow** beside the name. Open a group from gallery details or search for its exact name with `group:"group name"`. The application remembers the catalog filters and saves matching gallery IDs in `followed.json`. The first successful check creates the baseline without a notification, including for old follows. To change follow filters, unfollow and follow again with the desired settings.
2. Select **Refresh** in **Following**. The application checks every page of each followed tag. A bell and the number of new works appear beside the name. Repeated checks do not duplicate already found works. When rate limited, the app waits and retries the current page up to three times. Select **Cancel check** to stop waiting.
3. Open an artist or group row. After the collection loads successfully, the counter resets. If checking is interrupted, old data is retained. **Unfollow** removes the follow and its list.

## ⭐ Account favorites, bookmarks and reading history

- **Add to nhentai favorites** on gallery details adds the work to the account. The **Favorites** sidebar section shows the account list; **Refresh** reads it from the server again.
- **Add to local bookmarks** on gallery details and the catalog heart control bookmarks on this computer.
- **Bookmarks** and **History** in the sidebar open scrolling cover grids with up to ten columns. The heart removes a work from bookmarks. History shows the last page and date; lower rows are available by scrolling. Click a card to open details.
- If a gallery was already opened, its details page has **Continue from page N**, which opens the reader at the last visited page. History keeps no more than 100 recent galleries.

## 💬 Comments and profile

- On gallery details, select **Show comments**. Clicking the author name opens the author’s profile.
- **Write a comment** opens the gallery comments section in the default browser. Sign in on the website if necessary. Return to the application and select **Refresh** or **Show comments** if the list has not loaded yet.
- **Profile** in the sidebar shows the current account avatar, name, description and favorite tags. If there is no avatar, nh-rs displays its own icon. **Profile on nhentai** opens the public account page.
- **Edit profile on nhentai** opens the site settings, where you can upload an avatar, edit name, description and favorite tags, and change the password. Return to the application and select **Refresh profile**.

## ⚙️ Settings

Open **Settings** from the sidebar. Section tabs are on the left in wide windows and at the top in narrow windows. **Back** returns to the previous screen.

- **Interface:** language, [theme](#appearance-themes), scale (100%, 125%, 150%), and animations.
- **Reading and library:** reading mode, RTL, and page tint apply the next time the reader opens. Set a language (`english`), excluded tag slugs separated by commas, a sort order (`popular` or `date`), and a page-count condition (`>`, `>=`, `<`, `<=`, `=`). For example, `>= 24` keeps works with at least 24 pages. Clear a field to remove its restriction, then select **Save filters**.
- **Downloads and storage:** CBZ export folder, offline copy count, and storage use. **Clear cache** removes temporary images; **Clear offline** deletes downloaded copies. Cleanup is available once file operations finish. History, favorites, and CBZ archives are preserved.
- **[Connection](#connection-and-proxy):** configure the proxy, see the active mode, and test API access.
- **Account:** view the client's internal limit (120 requests per 60 seconds) and request count in the minute before the latest 429, see where the key is stored, change it, or log out. Logging out immediately ends account access and stops the local server. Wait for confirmation. If deletion fails, restore access to the credential store and click **Retry**. The key may remain stored until deletion succeeds.
- **Local access:** this entry is disabled in the standard edition. Install `local-web` to use it.
- **About:** version, links, and the built-in release notes, available offline.
- **Check for updates** compares the current version with the latest stable release. If GitHub provides a compatible file with a checksum, AppImage, standalone BIN/EXE with their release filenames, and portable ZIP installations with `nh-rs-portable.txt` show **Install update**. Close and restart after installation. If only **Open release** is available, update manually with the package, installer or package manager.
- Updates keep the installed edition. **Local access** is disabled in the standard edition. To enable it, choose **About → Switch to a version with local-web support**. The in-app installer can switch even at the same version. For other formats, open the release and install the asset with `local-web` in its name. The Linux install script also accepts `--local-web`.

The settings file contains no secrets: `settings.toml` is under the application config directory (XDG on Linux, Known Folders on Windows).

### System tray

Turn on **Show tray icon** in **Settings → Interface → System tray**. When a tray is available, you can enable **Close to tray** and **Start at sign-in**. Startup opens the normal window when you sign into your desktop. If you move a portable ZIP installation or AppImage, re-enable startup from its new location. Turning off the tray icon also turns off login startup.

- **Open nh-rs** restores the same screen, including the current reader page.
- **Clear cache** asks for confirmation and removes temporary images. Downloaded offline copies are kept.
- **Check for updates** posts a system notification when a newer version is available. Click it or select **A nh-rs update is available** in the tray to open **Settings → About**. From there, install a compatible portable update or open the release for manual installation.
- **Sign out of nh-rs** removes the saved API key after confirmation and quits. **Quit nh-rs** exits and keeps you signed in. Both actions stop local access.

The menu uses monochrome icons. On Linux, the tray needs a panel with StatusNotifierItem/AppIndicator support; whether icons appear in menus and whether notification actions work depends on the desktop environment. Flatpak needs a working Background portal for login startup. On macOS the tray, login startup and portable updates are unavailable — the **System tray** settings item is hidden and closing the window exits the application normally.

### Connection and proxy

Open **Connection** on the first-launch screen before entering a key, or from Settings. Choose a mode:

- **System proxy** (default): reads `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`, and `NO_PROXY` and their lowercase equivalents on all three platforms. On Linux, when the environment specifies no proxy address, the app reads the manual proxy configuration and bypass list from GSettings (`org.gnome.system.proxy`). Windows reads the user's manual proxy configuration. macOS reads the manual HTTP/HTTPS proxy settings from system preferences (SCDynamicStore). PAC and automatic discovery are unsupported on every platform. After changing the system proxy, select **Apply** to reload it without restarting.
- **No proxy:** direct connection; system and environment proxy settings are ignored.
- **HTTP / HTTPS:** enter a hostname or IP address and port. Enter credentials if the proxy requires Basic authentication. HTTPS uses TLS between the application and proxy.
- **SOCKS5 (DNS):** the proxy resolves destination hostnames. Enter credentials if required.

**Test connection** uses the draft settings to reach the public API without an API key. **Apply** updates the route for new requests without restarting. It covers the API, images, downloads, and built-in updates. Links opened in an external browser use that browser's settings.

If password saving is enabled, the password goes into the system credential store. If the store is unavailable, turn off saving and apply; re-enter the password after restarting. A failed manual proxy connection never falls back to a direct connection.

### Local access

In a build with `local-web`, open **Settings → Local access** and select
**Turn on local access**. With no saved address, the app automatically selects
the only available address. If the PC lists several addresses, pick the network
your phone is connected to. Both devices must be on the same private IPv4
subnet. Scan the QR code with your phone or open the full one-time link from
Settings on it. The QR and link share one use and expire after two minutes.
Select **New link and QR code** for another device or after expiration.

To save a network address, open **Settings → Local access → Show available addresses**, check **Set as default**, and select the address. After a successful start, the address is saved and used when you turn on local access from Settings or the tray, even after restarting the app. While local access is off, open the list again and leave the box unchecked to use a different address once. **Reset default address** clears the preference without stopping a running server. If the saved address is unavailable, nh-rs asks you to choose another address manually.

**Turn on local access** in the tray copies the one-time link and shows its QR code in Settings when the app is visible, or in the PC's default browser when the window is hidden or minimized. The browser page displays the nh-rs logo and uses the app theme selected when it opens. The QR code stays black and white for scanning. On Wayland desktops without background clipboard support, copy the link manually in Settings. Closing to tray keeps the server running; select **Turn off local access** to stop it.

The browser provides the catalog, search, gallery details and reader as well
as bookmarks and history shared with the PC, plus settings. The browser tab
shows the nh-rs icon and your current section, gallery title or reader page.
Lists show at most two cards per row. Tap a cover or title to open the gallery, the artist's name
to find their work, or the heart to add or remove a bookmark. On the gallery
page, tap the cover to start at page 1, or expand **Page previews** and tap a
thumbnail to start reading there. The bookmark icon saves a gallery locally;
the heart adds or removes it from the nhentai account signed in on the PC.
**Comments** load automatically below the gallery details, with author names,
dates, and pagination. The request uses the account signed in on the PC.

Choose **Single page** or **Vertical scrolling** in **Settings → Reading mode**
or below the reader pages. The reader uses the desktop setting until you choose
a mode in the browser. The browser remembers your choice for the current local
access address, and switching modes in the reader keeps your place. The controls
below the pages also let you see the current page number or jump to another page.
In single-page mode, tap either edge
of the reading area to turn pages. The desktop's RTL setting reverses the
directions. Turning forward from the last page returns to the gallery. Theme and language changes in the browser also apply on the PC.
API-key management remains in the desktop app.

**Reading focus** uses a black AMOLED background and muted white text for the
interface, while preserving the manga and your reading position. Use the button
above the pages to switch back to your selected theme. In the browser, `Esc`
also switches back.

**Disconnect all devices** revokes active sessions and the one-time link.
**Turn off local access** also stops the server, as does closing the app or
signing out. Sessions expire after 30 minutes without data requests or 8 hours
after pairing. If the phone cannot connect, check that you selected the correct
subnet and that your private-network firewall allows inbound app connections.

Use it only on a trusted network: HTTP is unencrypted. Ordinary builds exclude
this feature; see [build instructions](DEVELOPMENT_EN.md#build-and-run).

## 🔐 Security in brief

- The key is saved only in protected form: system keyring / Credential Manager / Keychain, or an optional Linux `api-key.age` file encrypted with a passphrase. It is never saved or logged in plaintext. With **Do not save**, the key stays in memory until exit.
- Details: [SECURITY_EN.md](SECURITY_EN.md).

## ❓ FAQ

**“Storage unavailable” on startup.** On Linux, start GNOME Keyring or KWallet and select **Retry**, or choose another backend. On Windows, check Credential Manager and select **Retry** or **Do not save**. On macOS, make sure you are signed in (Keychain is available only to an authenticated user) and select **Retry** or **Do not save**.

**The key was accepted, but the catalog does not open.** The service may have rejected it later with 401/403. The application returns to Onboarding and deletes the key; enter it again.

**Can I use the app without a network?** Signing in with a new key requires API validation. If the app already loads your key from system storage, downloaded works are available in **Offline** without a network. For network-free development, use `NH_RS_MOCK_API=1` with test data (see [DEVELOPMENT_EN.md](DEVELOPMENT_EN.md)).
