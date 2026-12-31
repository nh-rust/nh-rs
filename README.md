<div align="center">

<img src="assets/logo.png" alt="Логотип nh-rs" width="160">

# nh-rs

**Быстрый десктопный клиент для просмотра галерей через API nhentai — Rust + GPUI**

![Rust](https://img.shields.io/badge/Rust-stable-orange?style=for-the-badge&logo=rust&logoColor=white)
![GPUI](https://img.shields.io/badge/GUI-GPUI-5B8DEF?style=for-the-badge)
![Platform](https://img.shields.io/badge/Platform-Linux%20%7C%20Windows%20%7C%20macOS-lightgrey?style=for-the-badge)
![API](https://img.shields.io/badge/API-nhentai%20v2-ED2553?style=for-the-badge)
![Version](https://img.shields.io/badge/Version-v1.9.0-green?style=for-the-badge)
![License](https://img.shields.io/badge/License-MIT-green?style=for-the-badge)
![Audience](https://img.shields.io/badge/Service%20content-18%2B-critical?style=for-the-badge)

[Скачать](https://github.com/nh-rust/nh-rs/releases/latest) · [GitHub](https://github.com/nh-rust/nh-rs) · [Telegram](https://t.me/uly_lehanef)

[English README](README_EN.md)

</div>

> ⚠️ Неофициальный клиент, не связанный с сервисом и не поставляющий его контент. Скачанные работы и кэш хранятся на устройстве пользователя.
> Контент сервиса предназначен для совершеннолетних (18+).

## ✨ Возможности

- **macOS (бета):** универсальная сборка (arm64 + x86_64), macOS 12+; API-ключ в Keychain; системный прокси HTTP/HTTPS; трей, автозапуск и portable-обновления на macOS недоступны.
- **Каталог и поиск:** адаптивная сетка, поиск по названию, авторам, группам и тегам.
- **Популярно сейчас:** отдельная подборка сервиса с обновлением списка и фильтрами каталога.
- **Фильтры:** язык, объём, исключённые теги и сортировка с сохранением в пресет.
- **Страница тайтла:** крупная обложка, кликабельные авторы и теги, отдельные строки для групп, пародий и персонажей, местное время публикации (UTC, если часовой пояс неизвестен), превью страниц и кнопки действий с компактным режимом для узких окон.
- **Ридер:** вертикальная прокрутка или постраничное чтение с подсвеченными зонами листания и поддержкой RTL, предзагрузка соседних страниц и отмена ненужных запросов. Кэш в памяти ограничен по объёму, на диске сохраняются исходные страницы.
- **Библиотека «Полка»:** локальные закладки, история и продолжение чтения с последней страницы.
- **Подписки:** отслеживание авторов и групп, счётчик новинок, кнопка подписки в каталоге автора или группы.
- **Теги и подписки:** обе таблицы занимают до пяти колонок. Все теги текущей страницы доступны с прокруткой, подписки — по 30 записей на странице. Сортировка тегов по алфавиту или популярности сохраняется отдельно для каждой вкладки.
- **Импорт и экспорт:** закладки и отслеживаемые авторы/группы сохраняются в JSON и импортируются обратно без дублей.
- **Офлайн и экспорт:** чтение скачанных работ и сохранение в CBZ.
- **Оформление:** семь тем с предпросмотром цветов и отключаемый оттенок страниц в читалке.
- **Настройки:** управление ключом, параметры чтения, размер оффлайн-копий и раздельная очистка хранилищ.
- **[Системный трей](docs/USER_GUIDE.md#системный-трей):** сворачивание при закрытии, автозапуск, очистка кэша, уведомления об обновлениях и управление локальным доступом в сборке `local-web`.
- **Прокси:** системный (на Linux — в том числе GSettings), прямой, HTTP, HTTPS и SOCKS5 с DNS через прокси. Режим можно проверить и применить ещё до ввода ключа.
- **Язык интерфейса:** русский, English или автоматический выбор по языку системы; встроенный интерфейс переведён на английский на 100%.
- **Первый запуск:** экран с логотипом, переключением русского/английского и предложением выбрать поддерживаемый язык системы.
- **Высокая герцовка:** прокрутка работает выше 60 кадров/с на дисплеях с высокой частотой обновления.
- **Безопасность:** API-ключ хранится в системном keyring (в Linux есть запасной вариант с зашифрованным файлом). При выходе из аккаунта через настройки приложение проверяет результат удаления ключа.
- **Обновления:** проверка через GitHub Releases и установка обновлений для AppImage, отдельных релизных BIN/EXE и portable ZIP с меткой сборки. Вариант сборки сохраняется; в «О приложении» можно отдельно выбрать переход на `local-web`.
- **Навигация:** боковые клавиши мыши возвращают вперёд и назад, а каталог имеет пагинацию
  сверху и снизу с переходом по введённому номеру страницы.
- **Масштаб:** 100%, 125% или 150% для текста, элементов управления и сетки каталога.
- **Анимации:** плавные переходы между экранами и сворачивание боковой панели отключаются в настройках.
- **Аккаунт nhentai:** синхронизируемое избранное, чтение комментариев и переход к публикации в браузере по умолчанию, отдельный раздел «Профиль». Закладки остаются локальными.
- **Удаление Linux:** `bash packaging/uninstall-linux.sh` удаляет выбранную установку и её ярлыки из меню приложений пользователя и с рабочего стола. Для DEB используется APT.
- **Локальный доступ** (опциональная сборка с `local-web`): каталог и ридер на телефоне, одноразовое QR-подключение, сохранение адреса сети для запуска из настроек и трея, общие закладки, история и оформление. [Инструкция](docs/USER_GUIDE.md#локальный-доступ).

## 📦 Установка

1. Скачайте сборку Linux, Windows или macOS (бета: универсальный `.dmg` из CI-артефактов) со [страницы релизов](https://github.com/nh-rust/nh-rs/releases/latest). Если нужен доступ с телефона, выберите файл с `local-web` в имени.
2. Установите или распакуйте её и запустите приложение.
3. Введите API-ключ (см. ниже).

Для интерактивной установки последнего релиза запустите из каталога исходников:

- **Linux:** `bash packaging/install-linux.sh` — DEB, AppImage, ZIP или Flatpak.
- **Windows:** `.\packaging\windows\install.bat` — NSIS или MSI.

Оба скрипта сначала предлагают выбрать сборку. Нажмите Enter для `local-web` или выберите `1` для сборки без него. Чтобы пропустить этот вопрос, передайте `--minimum` / `--local-web` на Linux или `-Minimum` / `-LocalWeb` на Windows.

## 🚀 Статус проекта

**Версия исходников 1.9.0** · macOS-бета (ядро) подготовлена; сборки и публикация ожидаются. [Журнал изменений](CHANGELOG.md#190---2026-12-31) · [План](docs/PLAN.md) · [План macOS-беты](docs/plan.md) · [Проверки 1.8.1](docs/AUDIT-1.8.1.md#финальная-проверка-linux)

Лимиты размеров изображений описаны в [руководстве по чтению](docs/USER_GUIDE.md#-чтение).

- [Что нового](CHANGELOG.md)
- [Сообщить о проблеме](https://github.com/nh-rust/nh-rs/issues)

## 📸 Скриншоты

<details>
<summary>Показать скриншоты</summary>

|                                                                                                       |                                                                                                          |
|:-----------------------------------------------------------------------------------------------------:|:--------------------------------------------------------------------------------------------------------:|
| **Каталог** <br><img src="docs/screenshots/nh-rs-catalog-black.png" width="600">                      | **Страница манги** <br><img src="docs/screenshots/nh-rs-manga-black.png" width="600">                    |
| **Ридер** <br><img src="docs/screenshots/nh-rs-reader-black.png" width="600">                         | **Настройки** <br><img src="docs/screenshots/nh-rs-settings-black.png" width="600">                      |
| **Локальный доступ выключен** <br><img src="docs/screenshots/nh-rs-local-web-off.png" width="600">    | **Локальный доступ включен** <br><img src="docs/screenshots/nh-rs-local-web-on.png" width="600">         |
| **Приложение в трее** <br><img src="docs/screenshots/nh-rs-tray.png" width="600">    | **Локальный доступ из трея** <br><img src="docs/screenshots/nh-rs-tray-local-web.png" width="600">         |
| **Каталог мобильной версии** <br> <img src="docs/screenshots/nh-rs-web-catalog.png" width="200">      | **Настройки мобильной версии** <br>  <img src="docs/screenshots/nh-rs-web-settings.png" width="200">     |
| **Страница манги мобильной версии** <br> <img src="docs/screenshots/nh-rs-web-manga.png" width="200"> | **Ридер мобильной версии** <br>  <img src="docs/screenshots/nh-rs-web-reader.png" width="200">           |
| **Теги манги мобильной версии** <br> <img src="docs/screenshots/nh-rs-web-tags.png" width="200">      | **Превью страниц мобильной версии** <br>  <img src="docs/screenshots/nh-rs-web-preview.png" width="200"> |

</details>

## 🎨 Темы

<details>
<summary>Показать скриншоты</summary>

|                                                                                   |                                                                                      |
|:---------------------------------------------------------------------------------:|:------------------------------------------------------------------------------------:|
| **Белая** <br><img src="docs/screenshots/nh-rs-settings-white.png" width="600">   | **AMOLED** <br><img src="docs/screenshots/nh-rs-settings-amoled.png" width="600">    |
| **Сепия** <br><img src="docs/screenshots/nh-rs-settings-sepia.png" width="600">   | **Полночь** <br><img src="docs/screenshots/nh-rs-settings-midnight.png" width="600"> |
| **Сакура** <br><img src="docs/screenshots/nh-rs-settings-sakura.png" width="600"> | **Матча** <br><img src="docs/screenshots/nh-rs-settings-matcha.png" width="600">     |

</details>

## 🛠 Сборка из исходников

[BUILD.md — зависимости, пошаговая сборка и упаковка для каждой ОС](BUILD.md)

[Сборка под конкретное железо](BUILD.md#сборка-под-конкретное-железо) — дополнительная оптимизация для личного компьютера.

Скрипты сохраняют готовые файлы всех форматов в `dist/` с номером версии:

- Linux: `bash packaging/build-linux.sh bin zip deb appimage flatpak`
- Windows: `.\packaging\windows\build.bat -Zip -Nsis -Msi` (MSVC-окружение загружается автоматически)
- macOS: `bash packaging/build-macos.sh` — universal `.dmg` (только на macOS или в CI; см. [BUILD.md](BUILD.md#macos))

Укажите только нужные форматы. Без аргументов собирается исполняемый файл.
На Arch команда `bash packaging/build-linux.sh deb` собирает [DEB в Docker с Debian 13](BUILD.md#deb).
При сборке [AppImage](BUILD.md#appimage) скрипт сам загружает недостающий `linuxdeploy`.

<details>
<summary>Кратко</summary>

```bash
git clone https://github.com/nh-rust/nh-rs.git
cd nh-rs
cargo run
```

Для быстрой проверки кода без компоновки приложения используйте `cargo check`. Настройки отладочной сборки описаны в [документации разработчика](docs/DEVELOPMENT.md#сборка-и-запуск).

Для разработки можно задать адрес API через `NH_RS_API_BASE_URL`. Переменная `NH_RS_MOCK_API=1` заменяет ответы API тестовыми данными. Для автономной проверки направьте `NH_RS_IMAGE_HOSTS` и `NH_RS_PREVIEW_HOSTS` на локальный сервер изображений и [изолируйте тестовый профиль](docs/DEVELOPMENT.md#тесты).

Системные зависимости (Linux/Windows/macOS) и подробные проверки — в [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

</details>

## 🔑 Первый запуск и API-ключ

Ключ получается на стороне сервиса nhentai и вводится при первом запуске приложения; он проверяется запросом `GET /user` и хранится в системном хранилище (подробности — в [docs/SECURITY.md](docs/SECURITY.md)).

## 🔐 Безопасность

API-ключ не записывается в открытом виде: Windows использует Credential Manager, Linux — Secret Service, macOS — Keychain; в Linux доступен и файл age с парольной фразой. Если системное хранилище недоступно, можно оставить ключ только в памяти на текущий сеанс. Ключ не логируется и не попадает в настройки или кэш.
Подробнее — [docs/SECURITY.md](docs/SECURITY.md).

## 📚 Документация

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — архитектура и потоки данных
- [docs/ARCHITECTURE_EN.md](docs/ARCHITECTURE_EN.md) — architecture and data flows in English
- [docs/API.md](docs/API.md) — эндпоинты и модели API
- [docs/API_EN.md](docs/API_EN.md) — API endpoints and models in English
- [docs/SECURITY.md](docs/SECURITY.md) — хранение ключа и модель угроз
- [docs/SECURITY_EN.md](docs/SECURITY_EN.md) — key storage and threat model in English
- [docs/USER_GUIDE.md](docs/USER_GUIDE.md) — инструкция пользователя
- [docs/USER_GUIDE_EN.md](docs/USER_GUIDE_EN.md) — user guide in English
- [BUILD.md](BUILD.md) — ручная сборка и форматы поставки ([English](BUILD_EN.md))
- [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) — окружение разработки и тесты
- [docs/DEVELOPMENT_EN.md](docs/DEVELOPMENT_EN.md) — development environment and checks in English
- [Палитры оформления](docs/THEMES.md) ([English](docs/THEMES_EN.md))
- [Тестовые машины](docs/TEST_MACHINE.md) ([English](docs/TEST_MACHINE_EN.md))
- [Замеры сборки 1.2.0](docs/BUILD_BENCHMARK.md) ([English](docs/BUILD_BENCHMARK_EN.md))
- [Проверка безопасности, зависимостей и производительности 1.8.1](docs/AUDIT-1.8.1.md)
- [CHANGELOG.md](CHANGELOG.md) — история изменений ([English](CHANGELOG_EN.md))
- [CONTRIBUTING.md](CONTRIBUTING.md) — участие в разработке, переводах и создание issue ([English](CONTRIBUTING_EN.md))
- [План](docs/PLAN.md) ([English](docs/PLAN_EN.md)) · [журнал разработки](docs/PROGRESS.md) ([English](docs/PROGRESS_EN.md))

## 📄 Лицензия

Проект распространяется по лицензии MIT — см. [LICENSE](LICENSE).

## 🙏 Благодарности

- [GPUI](https://www.gpui.rs/) — UI-фреймворк
- [gpui-component](https://github.com/longbridge/gpui-component) — библиотека компонентов
