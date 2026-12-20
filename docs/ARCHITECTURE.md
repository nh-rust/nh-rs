# Архитектура

> Документ описывает архитектуру приложения. Реализованное помечено ✅, целевое —
> 🚧 (реализуется на соответствующем этапе, см. `PLAN.md`).

## Текущее состояние

Этап 0 (bootstrap): проект собран, есть точка входа `src/main.rs`. UI и сервисный слой
не реализованы.

## Целевая структура модулей 🚧

```
src/
  main.rs            // запуск, инициализация GPUI, выбор стартового экрана
  secrets/
    mod.rs           // трейт SecretStore, выбор бэкенда; единственное место работы с ключом
    keyring_store.rs // Windows + Linux (Secret Service)
    passphrase_file.rs // ТОЛЬКО Linux: запасное хранилище (age + парольная фраза)
  api/
    mod.rs           // трейт MangaApi
    client.rs        // реализация на reqwest (nhentai)
    models.rs        // serde-модели
    error.rs         // ApiError (thiserror)
  images/
    mod.rs           // загрузка, декодирование, RenderImage
    cache.rs         // moka + дисковый кэш
  settings.rs        // toml-конфиг (без секретов)
  ui/
    onboarding.rs    // ввод ключа
    library.rs       // каталог / поиск
    details.rs       // страница тайтла
    reader.rs        // ридер
    components.rs    // общие виджеты
```

Правила:

- Весь код сервиса прячется за трейтом `MangaApi`; UI зависит от трейта, а не от reqwest
  (моки, тесты, смена сервиса).
- До подключения реального API используется `MockMangaApi` с тестовыми данными.

## Потоки данных 🚧

```mermaid
flowchart LR
  UI[UI экраны GPUI] -->|треит MangaApi| API[api::client reqwest]
  API -->|JSON| Models[models]
  UI -->|URL страниц| IMG[images]
  IMG -->|декодирование| Cache[images::cache]
  Cache -->|moka память| Mem[(in-memory кэш)]
  Cache -->|cache_dir| Disk[(дисковый кэш)]
  Secrets[secrets::SecretStore] -->|SecretString| API
```

## Модель потоков 🚧

- Блокирующие операции (keyring, декодирование изображений, дисковый кэш) —
  `cx.background_executor().spawn(...)`.
- reqwest-фьючерсы оборачиваются в `async_compat::Compat` (исполнитель GPUI).
- Состояние UI меняется только через `cx.spawn` + `entity.update(...)` на главном потоке.
- Параллельные загрузки страниц ограничиваются `Semaphore` (4–6).
- Отмена: при выходе из экрана незавершённые загрузки отменяются (drop задач).

## Различия платформ

| Что                | Linux                              | Windows                          |
| ------------------ | ---------------------------------- | -------------------------------- |
| Хранилище ключа    | Secret Service (keyring)           | Credential Manager               |
| Запасное хранилище | `passphrase_file` (age, раздел 6.2 `AGENTS.md`) | нет (только сообщение и «Повторить») |
| Платформа UI       | Wayland / X11                      | Win32                            |

macOS не поддерживается: код под `cfg(target_os = "macos")` не добавляется.