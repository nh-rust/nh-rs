<div align="center">

<img src="assets/logo.png" alt="Логотип nh-rs" width="160">

# nh-rs

**Быстрый десктопный клиент для просмотра галерей через API nhentai — Rust + GPUI**

![Rust](https://img.shields.io/badge/Rust-stable-orange?style=for-the-badge&logo=rust&logoColor=white)
![GPUI](https://img.shields.io/badge/GUI-GPUI-5B8DEF?style=for-the-badge)
![Platform](https://img.shields.io/badge/Platform-Linux%20%7C%20Windows-lightgrey?style=for-the-badge)
![API](https://img.shields.io/badge/API-nhentai%20v2-ED2553?style=for-the-badge)
![Version](https://img.shields.io/badge/Version-v1.3.0-success?style=for-the-badge)
![License](https://img.shields.io/badge/License-MIT-green?style=for-the-badge)
![Audience](https://img.shields.io/badge/Service%20content-18%2B-critical?style=for-the-badge)

[Скачать](https://github.com/nh-rust/nh-rs/releases/latest) · [GitHub](https://github.com/nh-rust/nh-rs) · [Telegram](https://t.me/uly_lehanef)

</div>

> ⚠️ Неофициальный клиент: не связан с сервисом, не хранит и не распространяет контент.
> Контент сервиса предназначен для совершеннолетних (18+).

## ✨ Возможности

- **Каталог и поиск:** адаптивная сетка, поиск по названию, авторам, группам и тегам; недостающие имена подгружаются из деталей, полный список виден при наведении.
- **Фильтры:** язык, объём, исключённые теги и сортировка с сохранением в пресет.
- **Страница тайтла:** крупная обложка, кликабельные авторы и теги, дата и время публикации в местном часовом поясе, превью страниц с настраиваемым размером и быстрым увеличением.
- **Ридер:** вертикальный, постраничный и RTL-режимы, предзагрузка и кэширование страниц.
- **Библиотека «Полка»:** избранное, история и продолжение чтения с последней страницы.
- **Подписки:** отслеживание авторов и групп, счётчик новинок, кнопка подписки в каталоге автора.
- **Теги и подписки:** обе таблицы занимают до пяти колонок. Все теги текущей страницы доступны с прокруткой, подписки — по 30 записей на странице. Сортировка тегов по алфавиту или популярности сохраняется отдельно для каждой вкладки.
- **Импорт и экспорт:** закладки и отслеживаемые авторы/группы сохраняются в JSON и импортируются обратно без дублей.
- **Офлайн и экспорт:** чтение скачанных работ и сохранение в CBZ.
- **Настройки:** тёмная и светлая темы, управление ключом, раздельная очистка кэша и офлайн-копий.
- **Безопасность:** API-ключ хранится в системном keyring (в Linux есть запасной вариант с зашифрованным файлом).
- **Обновления:** проверка новых версий через GitHub Releases и встроенный журнал изменений.
- **Навигация:** боковые клавиши мыши возвращают вперёд и назад, а каталог имеет пагинацию
  сверху и снизу с переходом по введённому номеру страницы.
- **Масштаб:** 100%, 125% или 150% для текста, элементов управления и сетки каталога.

## 📦 Установка

1. Скачайте сборку Linux или Windows со [страницы релизов](https://github.com/nh-rust/nh-rs/releases/latest).
2. Установите или распакуйте её и запустите приложение.
3. Введите API-ключ (см. ниже).

Для установки последнего Linux-релиза интерактивно (DEB, AppImage, ZIP или Flatpak) запустите `bash packaging/install-linux.sh`.

## 🚀 Статус проекта

Текущая версия — **1.3.0**. Проект поддерживается: исправляются ошибки и добавляются улучшения.

- [Что нового](CHANGELOG.md)
- [Сообщить о проблеме](https://github.com/nh-rust/nh-rs/issues)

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
- [docs/API.md](docs/API.md) — эндпоинты и модели API
- [docs/SECURITY.md](docs/SECURITY.md) — хранение ключа и модель угроз
- [docs/USER_GUIDE.md](docs/USER_GUIDE.md) — инструкция пользователя
- [BUILD.md](BUILD.md) — ручная сборка и форматы поставки
- [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) — окружение разработки и тесты
- [CHANGELOG.md](CHANGELOG.md) — история изменений
- [docs/PLAN.md](docs/PLAN.md) · [docs/PROGRESS.md](docs/PROGRESS.md) — история разработки

## 📄 Лицензия

Проект распространяется по лицензии MIT — см. [LICENSE](LICENSE).

## 🙏 Благодарности

- [GPUI](https://www.gpui.rs/) — UI-фреймворк
- [gpui-component](https://github.com/longbridge/gpui-component) — библиотека компонентов
