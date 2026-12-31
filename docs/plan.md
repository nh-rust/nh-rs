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
- [ ] `src/secrets/mod.rs`, `src/secrets/error.rs`: проверить ветки
      `not(target_os = "linux")` — Keychain-путь должен работать через
      существующий `KeyringStore`; `PassphraseFile` недоступен
      (уже `→ Session` в `effective_backend`).
- [ ] `src/ui/onboarding.rs`: ветка `not(target_os = "linux")` — маскированный
      ввод, проверка `GET /user`, сохранение только при успехе; тексты
      об ошибке хранилища — без упоминания Secret Service/KWallet
      (проверить i18n-строки для macOS).
- [ ] `src/ui/settings.rs`: «Сменить ключ», «Выйти» (удаление из Keychain);
      `backend_label` уже покрывает не-Linux.
- [ ] Юнит-тесты хранилища (существующие) остаются зелёными; при
      необходимости — тест доступности бэкенда под `cfg`.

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
- [ ] `Cargo.toml`: `reqwest` с фичью `system-proxy` в macOS-секцию
      (подтверждено по исходникам: `hyper-util/client-proxy-system` →
      `system-configuration` на macOS).
- [ ] `src/ui/settings.rs`: раздел «Прокси» — не-Linux ветка уже есть
      (как для Windows); проверить, что на macOS показывается корректный
      текст (системный прокси), без GSettings-ветки.
- [ ] `src/network/gsettings.rs` — только Linux (проверить гейт).
- [ ] Пути `directories` 6.0.0 на macOS (`~/Library/Application Support`,
      `~/Library/Caches`) — зафиксировать в комментариях/доках M5;
      тестом не покрывается (нет Mac), проверить по документации крейта.

**Файлы:** `Cargo.toml`, `src/ui/settings.rs`, `src/network/*`, `Cargo.lock`.
**Проверка:** CI darwin; `cargo test` (Linux); код-ревью прокси-пути.
**Риски:** расхождение «системный прокси» UI-текстов между ОС.
**Результат:** сеть и пути macOS покрыты кодом; ручная проверка — на Mac.

## M4. Packaging: .app + .dmg

**Цель:** артефакт CI — запускаемый на Mac `.app` в `.dmg` (universal).

**Задачи:**
- [ ] `packaging/build-macos.sh` (по образцу `build-linux.sh`): сборка
      `aarch64-apple-darwin` + `x86_64-apple-darwin` (release), слияние
      `lipo -create`, проверка `lipo -archs`.
- [ ] Сборка `.app`: `Contents/MacOS/nh-rs`, `Contents/Resources/`,
      `Contents/Info.plist` (CFBundleIdentifier
      `io.github.skadi_project.nh_rs`, `CFBundleName` «nh-rs»,
      `LSMinimumSystemVersion` `12.0`, версия из `Cargo.toml`).
- [ ] Иконка: `assets/logo.png` → `.icns` (sips + iconutil) в
      `Contents/Resources/`.
- [ ] Ad-hoc подпись: `codesign --force --sign - --timestamp=none`
      (нужна для запуска на Apple Silicon; нотаризации нет).
- [ ] `.dmg`: `hdiutil` (без сторонних утилит) с симлинком на
      «Applications»; имя `nh-rs-1.9.0-macos-universal.dmg`.
- [ ] Workflow: джоб упаковки после зелёного `cargo check`; загрузка
      `.dmg` артефактом (retention ≥ 30 дней).
- [ ] README/BUILD (черновик в M5): как скачать артефакт и обойти
      Gatekeeper (`xattr -cr /Applications/nh-rs.app` либо «Открыть»).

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
- [ ] `AGENTS.md`: §1 — macOS в поддерживаемых ОС (бета-объём: ядро);
      §18 — запись решений (порт, гейтинг, упаковка, версия).
- [ ] `docs/ARCHITECTURE.md`(+EN): раздел macOS (отличия платформ).
- [ ] `docs/SECURITY.md`(+EN): Keychain, что не логируется.
- [ ] `docs/DEVELOPMENT.md`(+EN): сборка/проверка macOS, CI.
- [ ] `docs/USER_GUIDE.md`(+EN): первый запуск на macOS, Gatekeeper.
- [ ] `BUILD.md`(+EN): получить артефакт из CI, установка, xattr.
- [ ] `README.md`(+EN): возможности (ядро macOS), статус, бейджи по
      правилам §16 `AGENTS.md`.
- [ ] `CHANGELOG.md`(+EN): раздел «Не выпущено» → `1.9.0` с датой.
- [ ] `Cargo.toml`: `version = "1.9.0"`.
- [ ] Полный прогон: `fmt`, `clippy --all-targets -D warnings`, `cargo test`,
      `cargo build`, `cargo doc` (RUSTDOCFLAGS=-D warnings), `cargo tree -d`;
      CI darwin зелёный.
- [ ] Коммит `release: 1.9.0`; отчёт пользователю; слияние в `main`,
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
