# Changelog

Все значимые изменения проекта документируются в этом файле.

Формат основан на [Keep a Changelog](https://keepachangelog.com/ru/1.1.0/),
проект следует [семантическому версионированию](https://semver.org/lang/ru/).

## [Unreleased]

### Добавлено

- Каркас проекта: `Cargo.toml` (пакет `nh-rs`), `.gitignore`, скелет `src/main.rs`.
- Документы отслеживания: `PLAN.md`, `PROGRESS.md`, `CHANGELOG.md`.
- Скелеты документации в `docs/`: архитектура, API, безопасность, разработка.
- `README.md` с описанием проекта и статусом разработки.
- Spike-окно GPUI с маскированным полем ввода и кнопкой (этап 1); закреплены рабочие
  версии `gpui` 0.3.0 / `gpui_platform` 0.3.0 / `gpui-component` 1.0.0.
- Экран Onboarding (этап 2): маскированный ввод API-ключа, проверка `GET /user/profile`,
  сохранение ключа в системное хранилище (keyring) или в зашифрованный файл с парольной
  фразой (Linux), режим «только в памяти» (session); выбор хранилища при недоступном
  Secret Service (§6.2) с записью выбора в `settings.toml`.
- Каталог галерей (этап 3): экран Library со списком галерей, поиском по названию и
  пагинацией (25 на страницу, как в API); страница тайтла (экран Details) со списком
  страниц галереи; навигация Onboarding → Library → Details → Library. Данные — моки
  (`MockMangaApi`), реальный API подключается на этапе 4.
- Реальный API nhentai v2 (этап 4): клиент `NhentaiClient` (reqwest + rustls) со
  всеми методами `MangaApi` — проверка ключа, каталог `GET /galleries`, поиск
  `GET /search`, детали `GET /galleries/{id}`, популярные `GET /galleries/popular`,
  random `GET /galleries/random`; клиентский token bucket (120 запросов / 60 секунд),
  обработка 429 + `Retry-After` с сообщением для пользователя; модели сверены с
  живыми ответами сервиса и лояльны к их дополнениям. Library и Details работают
  через трейт `MangaApi` (серверная пагинация, дебаунс поиска); выбор реализации —
  `NH_RS_MOCK_API=1` (мок) или реальный клиент (базовый URL — `NH_RS_API_BASE_URL`).