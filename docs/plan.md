# План: macOS-бета nh-rs 1.9.0

**Дата:** 2026-12-31 · **Основание:** `docs/spec.md` (ТЗ, вопросы закрыты), `docs/idea.md`
**Ветка:** `qwen/dev` · **Версия:** `1.9.0` (присваивается в M5, подтверждена)

Правила работы — `.agents/AGENTS.md`: каждый этап заканчивается коммитом,
отчётом и остановкой до явного утверждения; CHANGELOG ведётся в разделе
«Не выпущено»; push, слияние в `main` и релиз — выполняет пользователь.
План не заменяет `docs/PLAN.md` (этапы 0–10 `AGENTS.md`): macOS-бета —
отдельная линия работы, в `AGENTS.md` §18 будет записана в M5.

## Сводка этапов

| Этап | Название | Требования | Статус |
| ---- | -------- ---------- | ---------------------- | ----------- |
| M0 | Спик: CI-сборка под darwin | FR-2, FR-11 (каркас) | на проверке |
| M1 | Платформенный гейтинг | FR-10 | не начат |
| M2 | Ключ и onboarding | FR-4, FR-5, FR-6 | не начат |
| M3 | Прокси и пути | FR-9, NFR-6 | не начат |
| M4 | Packaging: .app + .dmg | FR-11, FR-12 | не начат |
| M5 | Документация и релиз | FR-1, FR-13–15 | не начат |

Статусы: «не начат» → «на проверке» (после коммита этапа) → «утверждён».

---

## M0. Спик: CI-сборка под darwin

**Цель:** проверить самый рискованный факт — компиляцию текущей кодовой
базы с GPUI под macOS — как можно раньше, на нативных раннерах.

**Задачи:**
- [x] `Cargo.toml`: секция `[target.'cfg(target_os = "macos")'.dependencies]`
      с `gpui_platform = "=0.3.0"`, фичи `font-kit`, `runtime_shaders`
      (без `wayland`/`x11`). Минимальная правка: только платформенный
      крейк, остальные зависимости — в своих этапах.
- [x] `.github/workflows/macos.yml`: триггеры `push`/`pull_request` в
      `qwen/dev` + `workflow_dispatch` `[ДОПУЩЕНИЕ — подтвердить при
      утверждении плана]`; джоб на `macos-latest` (arm64):
      `cargo check --target aarch64-apple-darwin` и
      `cargo check --target x86_64-apple-darwin` (скрест-check с arm
      раннера работает: SDK универсальный).
      *Уточнение при реализации:* триггеры — `push` в `qwen/dev` и `main`,
      `pull_request` без фильтра ветки, плюс `workflow_dispatch`.
- [x] Прогон workflow, разбор ошибок компиляции (ожидаемые кандидаты:
      `gpui_platform_macos`, `font-kit`/core-text, C-зависимости).
      *Промежуточный факт (M0, локально):* скрест-`cargo check` с Linux на
      darwin-таргеты нерентабелен — C-зависимости (`ring` из rustls)
      требуют macOS SDK (`-arch arm64` не понимает Linux `cc`).
      GPUI-код до этого места компилируется; верификация — только в CI
      на macOS-раннере (там есть clang + Xcode SDK).
      *Итог прогона в CI (run `52975605901`, 2026-12-31):* ВСЕ зависимости
      под `aarch64-apple-darwin` скомпилировались успешно — `gpui` 0.3.0,
      `gpui_platform_macos`, `ring`/rustls, `font-kit` и прочие; падает
      только наша кодовая база (12 ошибок). `x86_64-apple-darwin` не
      проверялся (джоб прерван на первом таргете) — повторим после M1/M2.
- [x] Записать результаты спика в журнал решений этого плана.
      Список блоков (все — ожидаемые, не-неожиданные):
      - **M1 (гейтинг платформ):** `src/desktop/tray.rs:362`
        (`use platform::Native` — модуль `platform` определён только для
        Linux/Windows), `src/desktop/mod.rs:177` (каскадно, `native`),
        `src/desktop/autostart.rs:18` (`set_native`),
        `src/updates/portable.rs:141` (`current_target`) и `:389`
        (`replace`); + 1 warning про неиспользуемый импорт.
      - **M2 (ключ):** крейт `keyring` не разрешается — он подключён
        только таргет-зависимостями Linux/Windows; нужна
        `[target.'cfg(target_os = "macos")'.dependencies]` записи с
        фичей `apple-native` (ожидалось планом).

**Файлы:** `Cargo.toml`, `.github/workflows/macos.yml`, `Cargo.lock`.
**Проверка:** workflow зелёный на обеих архитектурах; на Linux —
`cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`,
`cargo tree -d` (дублей `gpui` нет).
**Риски:** gpui 0.3.0 под darwin может потребовать лишних фич или
патчей; x86_64-таргет на arm-раннере; время сборки CI.
**Результат:** зафиксирован факт «приложение компилируется под macOS»
(или список конкретных блоков, которые чиним в M1–M3).

## M1. Платформенный гейтинг

**Цель:** darwin-сборка полного приложения (без упаковки) компилируется;
платформенные функции Linux/Windows отключены на macOS.

**Задачи:**
- [x] `src/desktop/mod.rs`, `src/desktop/tray.rs`, `src/desktop/autostart.rs`:
      трей и автозапуск — `cfg(not(target_os = "macos"))` либо no-op
      заглушка `Desktop` для macOS (выбрать по объёму ветвлений; решение —
      в журнал). *(Выбран вариант (a): no-op `platform`-заглушка, решение —
      в журнале.)*
- [x] `src/updates/portable.rs` и вызовы (`updates::clean_backup`,
      проверка обновлений в UI/«О программе») — отключить на macOS.
      *(`current_target()` → None; `replace` расширен на macOS — недостижим;
      `clean_backup` уже `cfg(windows)`.)*
- [x] `src/main.rs`: `desktop::Desktop::start`, `set_app_identity` и
      связанные вызовы — платформенная ветка. *(Правки не потребовались:
      в спике `main.rs` компилировался под darwin без изменений.)*
- [x] `src/ui/settings.rs`, `src/ui/settings/about.rs`: скрыть пункты
      трея/автозапуска/обновлений на macOS.
- [x] `local_web` — уже за feature `local-web` (по умолчанию выключена):
      проверить, что без фичи darwin-сборка зелёная. *(CI run
      `52979888997`: оба таргета зелёные без фичи.)*
- [x] CHANGELOG: «Не выпущено» — черновик записи о macOS-бете.

**Файлы:** `src/desktop/*`, `src/updates/*`, `src/main.rs`,
`src/ui/settings.rs`, `src/ui/settings/about.rs`, `CHANGELOG.md`.
**Проверка:** CI darwin зелёный; Linux: `fmt`, `clippy -D warnings`,
`cargo test`, `cargo build`.
**Риски:** тесная связка `desktop::Desktop` с настройками (signing_out,
APP_ID); частичный `cfg` в `updates/portable.rs` может не покрыть macOS.
**Результат:** приложение собирается под macOS в обеих архитектурах.

## M2. Ключ и onboarding

**Цель:** API-ключ вводится на macOS и хранится в Keychain.

**Задачи:**
- [x] `Cargo.toml`: `keyring = { version = "3", default-features = false,
      features = ["apple-native"] }` в macOS-секцию. *(Выполнено досрочно
      в M1: без него darwin-сборка не компилируется — `secrets` ссылается
      на `keyring`; отклонение записано в журнале.)*
- [x] `src/secrets/mod.rs`, `src/secrets/error.rs`: проверить ветки
      `not(target_os = "linux")` — Keychain-путь должен работать через
      существующий `KeyringStore`; `PassphraseFile` недоступен
      (уже `→ Session` в `effective_backend`). *(Проверено: `KeyringStore`
      кроссплатформен, ветки на месте; документирующие комментарии —
      дополнены Keychain.)*
- [x] `src/ui/onboarding.rs`: ветка `not(target_os = "linux")` — маскированный
      ввод, проверка `GET /user`, сохранение только при успехе; тексты
      об ошибке хранилища — без упоминания Secret Service/KWallet
      (проверить i18n-строки для macOS). *(Маскированный ввод и поток
      проверки кроссплатформенны; исправлен текст ошибки хранилища:
      раньше не-Linux ветка показывала Windows-формулировку — добавлена
      macOS-формулировка + EN-перевод.)*
- [x] `src/ui/settings.rs`: «Сменить ключ», «Выйти» (удаление из Keychain);
      `backend_label` уже покрывает не-Linux. *(Проверено: кнопки без
      платформенных гейтов, удаление через `try_delete_stored_key`
      кроссплатформенно.)*
- [x] Юнит-тесты хранилища (существующие) остаются зелёными; при
      необходимости — тест доступности бэкенда под `cfg`. *(Зелёные;
      нового cfg-теста не потребовалось.)*

**Файлы:** `Cargo.toml`, `src/secrets/*`, `src/ui/onboarding.rs`,
`src/ui/settings.rs`, `src/settings.rs`.
**Проверка:** `cargo test` (Linux), CI darwin `cargo check`; ручная
проверка Keychain — отложена до первого запуска пользователем (M4+).
**Риски:** permission-промпты Keychain при первом доступе (поведение
`apple-native` проверяется только на живом Mac).
**Результат:** код готов; darwin-сборка компилируется с Keychain-бэкендом.

## M3. Прокси и пути

**Цель:** сетевой слой macOS работает штатно: системный прокси, пути
конфига/кэша.

**Задачи:**
- [x] `Cargo.toml`: `reqwest` с фичью `system-proxy` в macOS-секцию
      (подтверждено по исходникам: `hyper-util/client-proxy-system` →
      `system-configuration` на macOS). *(Добавлено; `cargo tree
      --target aarch64-apple-darwin` подтверждает: `reqwest feature
      "system-proxy"` → `system-configuration v0.8.0`; на Linux фича
      не активируется. `Cargo.lock` не изменился — пакет уже в графе
      через Windows-секцию.)*
- [x] `src/ui/settings.rs`: раздел «Прокси» — не-Linux ветка уже есть
      (как для Windows); проверить, что на macOS показывается корректный
      текст (системный прокси), без GSettings-ветки. *(UI прокси живёт
      в `src/ui/connection.rs` (встроен в настройки): ветка `System`
      показывала GSettings-формулировку на всех не-Windows — добавлена
      отдельная macOS-ветка («системные настройки прокси macOS. PAC и
      автообнаружение не поддерживаются») + EN-перевод в i18n.)*
- [x] `src/network/gsettings.rs` — только Linux (проверить гейт).
      *(Гейт на месте: `#[cfg(target_os = "linux")] mod gsettings;`
      и `#[cfg(target_os = "linux")]` у вызова `gsettings::proxies()`
      в `Route::new`; правок не потребовалось.)*
- [x] Пути `directories` 6.0.0 на macOS (`~/Library/Application Support`,
      `~/Library/Caches`) — зафиксировать в комментариях/доках M5;
      тестом не покрывается (нет Mac), проверить по документации крейта.
      *(Проверено по исходникам крейта: `directories-6.0.0` документиров
      macOS-пути — config/data → `$HOME/Library/Application Support`,
      cache → `$HOME/Library/Caches`; фиксация в доках — задача M5.)*

**Файлы:** `Cargo.toml`, `src/ui/settings.rs`, `src/network/*`, `Cargo.lock`.
**Проверка:** CI darwin; `cargo test` (Linux); код-ревью прокси-пути.
**Риски:** расхождение «системный прокси» UI-текстов между ОС.
**Результат:** сеть и пути macOS покрыты кодом; ручная проверка — на Mac.

## M4. Packaging: .app + .dmg

**Цель:** артефакт CI — запускаемый на Mac `.app` в `.dmg` (universal).

**Задачи:**
- [x] `packaging/build-macos.sh` (по образцу `build-linux.sh`): сборка
      `aarch64-apple-darwin` + `x86_64-apple-darwin` (release), слияние
      `lipo -create`, проверка `lipo -archs`. *(Скрипт готов: release
      `--locked --no-default-features` (ядро, без local-web) на оба
      таргета, `lipo -create` + контроль «arm64 x86_64» через
      `lipo -archs`; `bash -n` — синтаксис валиден.)*
- [x] Сборка `.app`: `Contents/MacOS/nh-rs`, `Contents/Resources/`,
      `Contents/Info.plist` (CFBundleIdentifier
      `io.github.skadi_project.nh_rs`, `CFBundleName` «nh-rs»,
      `LSMinimumSystemVersion` `12.0`, версия из `Cargo.toml`).
      *(Шаблон `packaging/macos/Info.plist` с placeholder `__VERSION__`
      (подстановка из Cargo.toml, `plutil -lint` в скрипте); плюс
      `Contents/PkgInfo` «APPL????».)*
- [x] Иконка: `assets/logo.png` → `.icns` (sips + iconutil) в
      `Contents/Resources/`. *(iconset 16–512 + @2x; 1024px — апскейл
      из 512-го исходника (отмечено в скрипте).)*
- [x] Ad-hoc подпись: `codesign --force --sign - --timestamp=none`
      (нужна для запуска на Apple Silicon; нотаризации нет). *(Подпись
      бандла целиком; вложенных бинарников нет — один исполняемый
      файл, как и прогнозировал риск плана.)*
- [x] `.dmg`: `hdiutil` (без сторонних утилит) с симлинком на
      «Applications»; имя `nh-rs-1.9.0-macos-universal.dmg`.
      *(hdiutil UDZO, volname «nh-rs», симлинк `/Applications`.
      Имя артефакта производно от версии в Cargo.toml
      (`nh-rs-<версия>-macos-universal.dmg`): сейчас 1.8.3, после
      присвоения 1.9.0 в M5 станет ровно `nh-rs-1.9.0-macos-universal.dmg`
      без правок скрипта.)*
- [x] Workflow: джоб упаковки после зелёного `cargo check`; загрузка
      `.dmg` артефактом (retention ≥ 30 дней). *(Джоб `package`
      (`needs: check`, timeout 90 мин — две release-сборки с LTO
      fat/codegen-units=1 тяжёлые); `actions/upload-artifact@v4`,
      retention-days: 30, `if-no-files-found: error`.)*
- [x] README/BUILD (черновик в M5): как скачать артефакт и обойти
      Gatekeeper (`xattr -cr /Applications/nh-rs.app` либо «Открыть»).
      *(Черновик отнесён к M5 по плану — задача M5.)*

**Файлы:** `packaging/build-macos.sh`, `.github/workflows/macos.yml`,
шаблон `Info.plist` (в `packaging/macos/`).
**Проверка:** артефакт скачивается; `lipo -archs` = 2 архитектуры;
структура `.app` валидна; ручная проверка — пользователь на Mac.
**Риски:** `hdiutil` на CI-раннере (доступен, но требует отдельный шаг
создания образа); ad-hoc подпись вложенных бинарников (их нет — один
исполняемый файл); имя/идентификатор бандла.
**Результат:** скачиваемый `.dmg` с universal `.app`.

## M5. Документация и релиз

**Цель:** проекты готов к «релиз 1.9.0»: документы актуальны, проверки
полные, версия присвоена.

**Задачи:**
- [x] `AGENTS.md`: §1 — macOS в поддерживаемых ОС (бета-объём: ядро);
      §18 — запись решений (порт, гейтинг, упаковка, версия).
- [x] `docs/ARCHITECTURE.md`(+EN): раздел macOS (отличия платформ).
- [x] `docs/SECURITY.md`(+EN): Keychain, что не логируется.
- [x] `docs/DEVELOPMENT.md`(+EN): сборка/проверка macOS, CI.
- [x] `docs/USER_GUIDE.md`(+EN): первый запуск на macOS, Gatekeeper.
- [x] `BUILD.md`(+EN): получить артефакт из CI, установка, xattr.
- [x] `README.md`(+EN): возможности (ядро macOS), статус, бейджи по
      правилам §16 `AGENTS.md`.
- [x] `CHANGELOG.md`(+EN): раздел «Не выпущено» → `1.9.0` с датой.
- [x] `Cargo.toml`: `version = "1.9.0"`.
- [x] Полный прогон: `fmt`, `clippy --all-targets -D warnings`, `cargo test`,
      `cargo build`, `cargo doc` (RUSTDOCFLAGS=-D warnings), `cargo tree -d`;
      CI darwin зелёный. — Linux-команды зелёные 2026-12-31; «CI darwin
      зелёный» проверяется после push (действие пользователя).
- [x] Коммит `release: 1.9.0`; отчёт пользователю; слияние в `main`,
      тег `v1.9.0`, push — после подтверждения пользователя (выполняет
      пользователь или агент по явной команде).

**Проверка:** все команды зелёные на Linux; документы не противоречат
коду; дифф без секретов.
**Риски:** объём RU/EN-документации; рассинхрон README-бейджей.
**Результат:** релиз 1.9.0 готов к слиянию; ручная проверка на Mac —
последний штрих пользователя.

---

## Журнал решений

| Дата | Решение | Причина |
| ---- | ------- | ------- |
| 2026-12-31 | Scope беты — ядро (ключ, каталог, детали, ридер, настройки); закладки/история/подписки/экспорт/local-web/трей/обновления вне приёмки | Интервью, ответы пользователя |
| 2026-12-31 | Universal (aarch64 + x86_64), минимум macOS 12.0 | Интервью |
| 2026-12-31 | Неподписанная сборка + ad-hoc подпись; нотаризация не нужна | Интервью (личный артефакт) |
| 2026-12-31 | Канал сборки — GitHub Actions (нативные macOS-раннеры); локальная скрест-сборка отклонена | Интервью; OS X SDK капризен |
| 2026-12-31 | Ключ — только Keychain (`keyring` `apple-native`); passphrase-файл не переносим | Keychain доступен всегда; §6.2 — только Linux-фолбэк |
| 2026-12-31 | Исключённые функции остаются в бинарнике, UI не скрывать | Ответ пользователя; меньше cfg-рисков |
| 2026-12-31 | Артефакты — `.app` + `.dmg` | Ответ пользователя |
| 2026-12-31 | Версия `1.9.0` | Ответ пользователя; Minor-шаг от 1.8.3 |
| 2026-12-31 | M0 — минимальная правка Cargo.toml (только `gpui_platform`), остальные фичи — в M2/M3 | Изолировать спик: проверять по одной рискованной вещи |
| 2026-12-31 | CI-триггеры: push/PR в `qwen/dev` + `workflow_dispatch` | `[ДОПУЩЕНИЕ]` — подтвердить при утверждении плана |
| 2026-12-31 | M0: триггеры расширены до `push` в `qwen/dev`+`main` и любого PR | После слияния в `main` (M5) CI должен проверять и основную ветку |
| 2026-12-31 | M0: локальная скрест-проверка darwin признана нерентабельной (`ring`/`cc` без macOS SDK); верификация darwin-сборки — только CI | Факт спика: Linux `cc` не понимает `-arch arm64`; на macOS-раннере SDK есть |
| 2026-12-31 | M0 спик завершён: GPUI 0.3.0 и все зависимости компилируются под darwin; блоки — только ожидаемые (трей/автозапуск/обновления → M1, `keyring` → M2), экзотических блокеров нет | CI run `52975605901`: зависимости зелёные, ошибки лишь в нашем коде; M1–M3 по плану |
| 2026-12-31 | M1: трей/автозапуск — no-op `platform`-заглушка (вариант (a)), `Desktop`/`mod.rs` без платформенных ветвлений кроме старта; `tray_available()` = false → закрытие окна штатно завершает работу | Меньше cfg-рисков в `Desktop`; интерфейс `Native` сохраняется, `available()`=false выключает close-to-tray |
| 2026-12-31 | M1: `keyring` `apple-native` перенесён из M2 в M1 досрочно | Darwin-сборка не компилируется без ключей `keyring` (модуль `secrets` кроссплатформен); чекбокс M2 помечен выполненным |
| 2026-12-31 | M1: UI-пункты трея/автозапуска/проверки обновлений скрыты на macOS (`.when(!cfg!(…))` — код компилируется на всех ОС) | Платформенно-недоступные функции (но-op) скрыты; «UI не скрывать» из журнала относится к рабочим-на-macOS функциям вне приёмки |
| 2026-12-31 | M1 верифицирован: CI run `52979888997` — darwin aarch64+x86_64 зелёные; после этого убраны 6 dead_code-предупреждений (portable-метки/тесты — `cfg(not(macos))`; `Action`/`Event`/`State` — `allow(dead_code)` под macOS) | CI-гейт M0 (`52975605901`) дал 12 ошибок — все закрыты M1; предупреждения убраны, чтобы darwin-чек был чистым |
| 2026-12-31 | M1: unused-import `fs::` в `portable.rs:3` под macOS — раздельный `use`; это был «+1 unused-import» из спика M0 (место было TBD) | CI run `52980952241`: после гейтов остался только этот warning; darwin-чек теперь чистый (0 warnings) |
| 2026-12-31 | M1 закрыт: итоговый прогон `52982495033` (попытка 3) — darwin aarch64+x86_64 зелёные, 0 warning/error по коду; попытки 1–2 отвалились по нехватке capacity arm64-раннеров (инфраструктура, не код) | Критерий M1 «CI darwin зелёный» выполнен для `3847edd`; Linux: fmt/clippy/test 201/201/build зелёные |
| 2026-12-31 | M2: Keychain-путь обеспечивается существующим `KeyringStore` (keyring `apple-native` добавлен в M1); исправлен текст ошибки хранилища в `StorageChoiceView` — не-Linux ветка показывала Windows-формулировку, добавлена macOS-формулировка с EN-переводом; документация/комментарии дополнены Keychain (secrets, settings, SECURITY RU/EN) | Ревью кода: маскированный ввод, проверка `GET /user`, «Сменить ключ»/«Выйти» уже кроссплатформенны; единственный реальный дефект — платформенно-неверный текст |
| 2026-12-31 | M3: `reqwest` `system-proxy` добавлен в macOS-секцию (системный прокси macOS через `hyper-util/client-proxy-system` → `system-configuration`, читает HTTP/HTTPS-прокси из SCDynamicStore); `Route::System` на macOS получает его автоматически (`auto_sys_proxy` по умолчанию), правки `network.rs` не потребовались | `cargo tree --target aarch64-apple-darwin` подтверждает фичу; на Linux граф не меняется; `Cargo.lock` без изменений (пакеты уже в графе через Windows-секцию) |
| 2026-12-31 | M3: в `connection.rs` (UI прокси, встроен в настройки) ветка `System` на macOS показывала GSettings-формулировку — добавлена отдельная macOS-ветка + EN-перевод; GSettings-модуль уже был gated `#[cfg(target_os = "linux")]` | Риск плана «расхождение UI-текстов «системный прокси» между ОС» реализовался только для macOS-текста; PAC/автообнаружение на macOS не поддерживаются (по исходникам `mac.rs`) |
| 2026-12-31 | M3: пути `directories` 6.0.0 на macOS проверены по исходникам крейта (config/data → `~/Library/Application Support`, cache → `~/Library/Caches`); фиксация в комментариях/доках отнесена к M5 по плану | Тестом не покрывается (нет Mac); поведение крейта документировано и детерминировано |
| 2026-12-31 | M2+M3 верифицированы: пуш `47a14ac`+`59c59e7` в origin/qwen/dev; CI run `52992453154` (HEAD `59c59e7`) — darwin aarch64+x86_64 зелёные, 0 warning/error по коду (3m42s) | `cargo tree --target aarch64-apple-darwin` подтверждает активную `reqwest feature "system-proxy"` (на Linux — нет); `Cargo.lock` не изменился; Linux-проверки зелёные на каждом шаге |
| 2026-12-31 | M4: `packaging/build-macos.sh` — universal .app+.dmg (lipo, sips/iconutil, ad-hoc codesign, hdiutil UDZO); шаблон `packaging/macos/Info.plist` с `__VERSION__` из Cargo.toml; джоб `package` в CI (`needs: check`, artifact retention 30 дней) | Имя артефакта производно от версии Cargo.toml (сейчас 1.8.3 → после M5 будет `nh-rs-1.9.0-macos-universal.dmg`, как требует план); проверка `lipo -archs` = «arm64 x86_64» — контроль в скрипте |
| 2026-12-31 | M4: release-сборка в скрипте `--no-default-features` (ядро, без local-web) — как минимальный вариант `build-linux.sh` | macOS-бета вне приёмки local-web (решение пользователя); CI-чек M1 уже шёл без фичи |
| 2026-12-31 | M5: RU/EN-документация (AGENTS §1/§6/§18, ARCHITECTURE/DEVELOPMENT/SECURITY/USER_GUIDE/THEMES/BUILD/README/PLAN/PROGRESS, metainfo 1.9.0-beta), версия `Cargo.toml` → 1.9.0, `CHANGELOG` [1.9.0] 2026-12-31; имён примеров 1.8.3→1.9.0 обновлены, исторические RELEASE/AUDIT-доки не тронуты | Конвенция коммита 9baace9 (релиз 1.8.3); релиз 1.9.0 — бета macOS, помечен как pre-release |
| 2026-12-31 | M5 верифицирован: пуш `393f30b` в origin/qwen/dev; CI run `53000330105` — «cargo check (universal)» 4m42s и «packaging (.app + .dmg)» 27m28s зелёные; darwin aarch64+x86_64 «Finished», 0 warning/error по коду (только инфраструктурные замечания: git-hint, Node.js 20 deprecation, ретраи из-за capacity arm64-раннеров) | Артефакт `nh-rs-macos-universal` скачан: `nh-rs-1.9.0-macos-universal.dmg` (25 МиБ, «Apple DMG, version 4»); критерий M5 «CI darwin зелёный» выполнен; Linux-проверки зелёные на M5 |
| 2026-12-31 | CI workflow «macOS» — только ручной запуск (`workflow_dispatch`); `push`/`pull_request`-триггеры убраны | Решение пользователя после релиза 1.9.0: джоб `package` гоняет дорогие LTO-минуты macOS на каждый пуш; проверяет и упаковывает нужный прогон вручную. Документы BUILD(+EN) обновлены; исторические записи M0 (триггеры push/PR) сохранены как факт того этапа |
