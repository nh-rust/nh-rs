<div align="center">

# 📖 nh-rs

**Быстрый десктопный клиент для просмотра галерей через API nhentai — Rust + GPUI**

![Rust](https://img.shields.io/badge/Rust-stable-orange?style=for-the-badge&logo=rust&logoColor=white)
![GPUI](https://img.shields.io/badge/GUI-GPUI-5B8DEF?style=for-the-badge)
![Platform](https://img.shields.io/badge/Platform-Linux%20%7C%20Windows-lightgrey?style=for-the-badge)
![API](https://img.shields.io/badge/API-nhentai%20v2-ED2553?style=for-the-badge)
![Stage](https://img.shields.io/badge/Release-v0.1.0-success?style=for-the-badge)
![Status](https://img.shields.io/badge/Status-released-brightgreen?style=for-the-badge)
![License](https://img.shields.io/badge/License-MIT-green?style=for-the-badge)
![Audience](https://img.shields.io/badge/Service%20content-18%2B-critical?style=for-the-badge)

</div>

> ⚠️ Неофициальный клиент: не связан с сервисом, не хранит и не распространяет контент.
> Контент сервиса предназначен для совершеннолетних (18+).

## ✨ Возможности

Легенда: ✅ реализовано · 🚧 в работе · 🗓️ запланировано

- ✅ Первый запуск: ввод и проверка API-ключа, безопасное хранение (keyring; Linux —
  запасной вариант: зашифрованный файл с парольной фразой)
- ✅ Каталог и поиск через API nhentai v2: серверная пагинация, дебаунс поиска,
  обработка 429 + `Retry-After`, клиентский rate limiting
- ✅ Страница тайтла: название, теги, список страниц (`GET /galleries/{id}`)
- ✅ Ридер: вертикальная прокрутка с плейсхолдерами, предзагрузка страниц,
  ротация зеркал CDN; кэш изображений (память + диск)
- ✅ Настройки: тёмная и светлая темы (§9), смена ключа, выход; стартовая
  проверка ключа и ленивая валидация (401/403 → возврат на Onboarding)
- ✅ Теги, авторы, группы: экран «Теги» (`GET /tags/{type}`) с вкладками
  типов и фильтром; клик по тегу — каталог галерей с тегом
  (`GET /galleries/tagged`); кликабельные теги на странице деталей (этап 7a)
- ✅ Пользовательские фильтры: пресет в настройках (язык, исключённые теги,
  сортировка), применяется «на все действия» (этап 7b)
- ✅ Избранное и история чтения: локальное хранилище, экраны «Избранное» /
  «История», «Продолжить со стр. N» (этап 8a)
- ✅ Постраничный и RTL-режимы чтения, оффлайн-кэш страниц: «Скачать для
  оффлайн» на странице тайтла, переключатели режимов в шапке ридера
  (этап 8b)
- ✅ Выгрузка манги в CBZ: «Сохранить CBZ» на странице тайтла и пакетный
  «Экспорт страницы» в каталоге — архив страниц в оригинальном качестве
  в каталог загрузок (этап 9a)
- ✅ Отслеживание авторов и групп: «Следить» на экранах «Теги» (вкладки
  «Авторы»/«Группы»), «Подписки» в шапке каталога — галереи по тегу
  (этап 9b)

## 🚦 Статус разработки

| Этап | Название                      | Статус |
| ---- | ----------------------------- | ------ |
| 0    | Bootstrap                     | ✅     |
| 1    | Spike                         | ✅     |
| 2    | Секреты и Onboarding          | ✅     |
| 3    | Каркас приложения на моках    | ✅     |
| 4    | Реальный API                  | ✅     |
| 5    | Ридер и кэш изображений       | ✅     |
| 6    | Настройки и полировка ядра    | ✅     |
| 7    | Теги, авторы, группы, фильтры | ✅     |
| 8    | Закладки и режимы чтения      | ✅     |
| 9    | Выгрузка и отслеживание       | ✅     |
| 10   | Релиз                         | ✅     |

Подробности — в [PROGRESS.md](PROGRESS.md) и [PLAN.md](PLAN.md).

## 📦 Установка

Версия `0.1.0`. Готовые пакеты собираются из исходников (релизы в репозитории
пока не опубликованы):

- **Linux:** deb-пакет (`cargo deb`), AppImage или portable-zip — команды и
  требования в [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md), раздел «Релизные
  артефакты».
- **Windows:** соберите `nh-rs.exe` (`cargo build --release`, toolchain
  `x86_64-pc-windows-msvc`) и установщик NSIS по скрипту
  [packaging/windows/nh-rs.nsis](packaging/windows/nh-rs.nsis); portable-вариант
  — просто бинарник. Сборка на машине разработчика не проверялась (нет машины
  с Windows).

После установки запустите приложение и введите API-ключ (см. ниже).

## 🔑 Первый запуск и API-ключ

Ключ получается на стороне сервиса nhentai и вводится при первом запуске приложения;
он проверяется запросом `GET /user/profile` и хранится в системном хранилище
(подробности — в [docs/SECURITY.md](docs/SECURITY.md)).

## 🔐 Безопасность

API-ключ не хранится в открытом виде: Windows — Credential Manager, Linux — Secret
Service; для Linux предусмотрен запасной вариант — файл, зашифрованный парольной фразой
(формат age). Ключ не логируется и не попадает в настройки/кэш.
Подробнее — [docs/SECURITY.md](docs/SECURITY.md).

## 🛠 Сборка из исходников

<details>
<summary>Кратко</summary>

```bash
git clone https://github.com/skadi-project/unnamed.git
cd unnamed
cargo run
```

Переменные окружения для разработки: `NH_RS_MOCK_API=1` — тестовые данные без
сети; `NH_RS_API_BASE_URL` — переопределение базового URL API;
`NH_RS_IMAGE_HOSTS` — список зеркал изображений через запятую (для разработки
без сети).

Системные зависимости (Linux/Windows) и подробные проверки —
в [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

</details>

## 📚 Документация

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — архитектура и потоки данных
- [docs/API.md](docs/API.md) — эндпоинты и модели API
- [docs/SECURITY.md](docs/SECURITY.md) — хранение ключа и модель угроз
- [docs/USER_GUIDE.md](docs/USER_GUIDE.md) — инструкция пользователя
- [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) — сборка и окружение
- [PLAN.md](PLAN.md) · [PROGRESS.md](PROGRESS.md) · [CHANGELOG.md](CHANGELOG.md)

## 📄 Лицензия

Проект распространяется по лицензии MIT — см. [LICENSE](LICENSE).

## 🙏 Благодарности

- [GPUI](https://www.gpui.rs/) — UI-фреймворк
- [gpui-component](https://github.com/longbridge/gpui-component) — библиотека компонентов