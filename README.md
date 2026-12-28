<div align="center">

<img src="assets/logo.png" alt="Логотип nh-rs" width="160">

# nh-rs

**Быстрый десктопный клиент для просмотра галерей через API nhentai — Rust + GPUI**

![Rust](https://img.shields.io/badge/Rust-stable-orange?style=for-the-badge&logo=rust&logoColor=white)
![GPUI](https://img.shields.io/badge/GUI-GPUI-5B8DEF?style=for-the-badge)
![Platform](https://img.shields.io/badge/Platform-Linux%20%7C%20Windows-lightgrey?style=for-the-badge)
![API](https://img.shields.io/badge/API-nhentai%20v2-ED2553?style=for-the-badge)
![Version](https://img.shields.io/badge/Version-v1.6.0-success?style=for-the-badge)
![License](https://img.shields.io/badge/License-MIT-green?style=for-the-badge)
![Audience](https://img.shields.io/badge/Service%20content-18%2B-critical?style=for-the-badge)

[Скачать](https://github.com/nh-rust/nh-rs/releases/latest) · [GitHub](https://github.com/nh-rust/nh-rs) · [Telegram](https://t.me/uly_lehanef)

[English README](README_EN.md)

</div>

> ⚠️ Неофициальный клиент: не связан с сервисом, не хранит и не распространяет контент.
> Контент сервиса предназначен для совершеннолетних (18+).

## ✨ Возможности

- **Каталог и поиск:** адаптивная сетка, поиск по названию, авторам, группам и тегам.
- **Популярно сейчас:** отдельная подборка сервиса с обновлением списка и фильтрами каталога.
- **Фильтры:** язык, объём, исключённые теги и сортировка с сохранением в пресет.
- **Страница тайтла:** крупная обложка, кликабельные авторы и теги, отдельные строки для групп, пародий и персонажей, дата и время публикации в местном часовом поясе, превью страниц с настраиваемым размером и быстрым увеличением.
- **Ридер:** вертикальная прокрутка или постраничное чтение с подсвеченными зонами листания и поддержкой RTL, предзагрузка и кэширование страниц.
- **Библиотека «Полка»:** локальные закладки, история и продолжение чтения с последней страницы.
- **Подписки:** отслеживание авторов и групп, счётчик новинок, кнопка подписки в каталоге автора или группы.
- **Теги и подписки:** обе таблицы занимают до пяти колонок. Все теги текущей страницы доступны с прокруткой, подписки — по 30 записей на странице. Сортировка тегов по алфавиту или популярности сохраняется отдельно для каждой вкладки.
- **Импорт и экспорт:** закладки и отслеживаемые авторы/группы сохраняются в JSON и импортируются обратно без дублей.
- **Офлайн и экспорт:** чтение скачанных работ и сохранение в CBZ.
- **Оформление:** семь тем с предпросмотром цветов и отключаемый оттенок страниц в читалке.
- **Настройки:** шесть разделов, включая управление ключом, параметры чтения, размер оффлайн-копий и раздельную очистку хранилищ.
- **Прокси:** системный (на Linux — в том числе GSettings), прямой, HTTP, HTTPS и SOCKS5 с DNS через прокси. Режим можно проверить и применить ещё до ввода ключа.
- **Язык интерфейса:** русский, English или автоматический выбор по языку системы; встроенный интерфейс переведён на английский на 100%.
- **Безопасность:** API-ключ хранится в системном keyring (в Linux есть запасной вариант с зашифрованным файлом).
- **Обновления:** проверка через GitHub Releases, встроенный журнал изменений и установка проверенных обновлений для AppImage и portable ZIP с меткой сборки.
- **Навигация:** боковые клавиши мыши возвращают вперёд и назад, а каталог имеет пагинацию
  сверху и снизу с переходом по введённому номеру страницы.
- **Масштаб:** 100%, 125% или 150% для текста, элементов управления и сетки каталога.
- **Анимации:** плавные переходы между экранами и сворачивание боковой панели отключаются в настройках.
- **Аккаунт nhentai:** синхронизируемое избранное, чтение комментариев и переход к публикации в браузере по умолчанию, отдельный раздел «Профиль». Закладки остаются локальными.
- **Удаление Linux:** `bash packaging/uninstall-linux.sh` удаляет выбранную установку и её ярлыки из меню приложений пользователя и с рабочего стола. Для DEB используется APT.

## 📦 Установка

1. Скачайте сборку Linux или Windows со [страницы релизов](https://github.com/nh-rust/nh-rs/releases/latest).
2. Установите или распакуйте её и запустите приложение.
3. Введите API-ключ (см. ниже).

Для установки последнего Linux-релиза интерактивно (DEB, AppImage, ZIP или Flatpak) запустите `bash packaging/install-linux.sh` из каталога исходников. После установки nh-rs появится в меню приложений.

## 🚀 Статус проекта

Версия исходников — **1.6.0**. Что изменилось, описано в [журнале изменений](CHANGELOG.md#160---2026-12-28). Опубликованные сборки доступны на [странице релизов](https://github.com/nh-rust/nh-rs/releases).

- [Что нового](CHANGELOG.md)
- [Сообщить о проблеме](https://github.com/nh-rust/nh-rs/issues)

## 📸 Скриншоты

<details>
<summary>Показать скриншоты</summary>

### Тёмная тема

**Каталог**

![Каталог nh-rs](docs/screenshots/nh-rs-catalog-black.png)

**Страница манги**

![Манга nh-rs](docs/screenshots/nh-rs-manga-black.png)

**Ридер**

![Ридер nh-rs](docs/screenshots/nh-rs-reader-black.png)

**Раздел тегов**

![Теги nh-rs](docs/screenshots/nh-rs-tags-black.png)

**Раздел настроек**

![Настройки nh-rs](docs/screenshots/nh-rs-settings-black.png)

### Белая тема

**Каталог**

![Каталог nh-rs](docs/screenshots/nh-rs-catalog-white.png)

**Страница манги**

![Манга nh-rs](docs/screenshots/nh-rs-manga-white.png)

**Ридер**

![Ридер nh-rs](docs/screenshots/nh-rs-reader-white.png)

**Раздел тегов**

![Теги nh-rs](docs/screenshots/nh-rs-tags-white.png)

**Раздел настроек**

![Настройки nh-rs](docs/screenshots/nh-rs-settings-white.png)

</details>

## 🎨 Темы

<details>
<summary>Показать скриншоты</summary>

**AMOLED**

![AMOLED](docs/screenshots/nh-rs-settings-amoled.png)

**Сепия**

![Сепия](docs/screenshots/nh-rs-settings-sepia.png)

**Полночь**

![Полночь](docs/screenshots/nh-rs-settings-midnight.png)

**Сакура**

![Сакура](docs/screenshots/nh-rs-settings-sakura.png)

**Матча**

![Матча](docs/screenshots/nh-rs-settings-matcha.png)

</details>

## 🛠 Сборка из исходников

[BUILD.md — зависимости, пошаговая сборка и упаковка для каждой ОС](BUILD.md)

Скрипты сохраняют готовые файлы всех форматов в `dist/` с номером версии:

- Linux: `bash packaging/build-linux.sh bin zip deb appimage flatpak`
- Windows: `.\packaging\windows\build.bat -Zip -Nsis -Msi` (MSVC-окружение загружается автоматически)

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

Переменные окружения для разработки: `NH_RS_MOCK_API=1` — тестовые данные без сети; `NH_RS_API_BASE_URL` — переопределение базового URL API; `NH_RS_IMAGE_HOSTS` — список зеркал изображений через запятую (для разработки без сети).

Системные зависимости (Linux/Windows) и подробные проверки — в [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

</details>

## 🔑 Первый запуск и API-ключ

Ключ получается на стороне сервиса nhentai и вводится при первом запуске приложения; он проверяется запросом `GET /user` и хранится в системном хранилище (подробности — в [docs/SECURITY.md](docs/SECURITY.md)).

## 🔐 Безопасность

API-ключ не хранится в открытом виде: Windows — Credential Manager, Linux — Secret Service; для Linux предусмотрен запасной вариант — файл, зашифрованный парольной фразой (формат age). Ключ не логируется и не попадает в настройки/кэш.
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
- [CHANGELOG.md](CHANGELOG.md) — история изменений ([English](CHANGELOG_EN.md))
- [CONTRIBUTING.md](CONTRIBUTING.md) — участие в разработке, переводах и создание issue ([English](CONTRIBUTING_EN.md))
- [docs/PLAN.md](docs/PLAN.md) · [docs/PROGRESS.md](docs/PROGRESS.md) — история разработки

## 📄 Лицензия

Проект распространяется по лицензии MIT — см. [LICENSE](LICENSE).

## 🙏 Благодарности

- [GPUI](https://www.gpui.rs/) — UI-фреймворк
- [gpui-component](https://github.com/longbridge/gpui-component) — библиотека компонентов
