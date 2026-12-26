# Машина для тестирования

Документ описывает окружение, на котором проверяется `nh-rs`. Данные собраны
26 декабря 2026 года. Серийные номера устройств, UUID и пользовательские пути
за пределами проекта намеренно не фиксируются: они не влияют на сборку и запуск.

## Краткая информация

| Параметр | Значение |
| --- | --- |
| ОС | Arch Linux rolling |
| Архитектура | x86_64 |
| Ядро | `7.4.0-2-cachyos-eac`, `PREEMPT_DYNAMIC` |
| Процессор | AMD Ryzen 7 5700X, 8 ядер / 16 потоков |
| ОЗУ | 62 GiB |
| GPU | NVIDIA GeForce RTX 5060, 8 GiB |
| Драйвер GPU | NVIDIA 620.85.02 |
| Графическая сессия | Wayland |
| Композитор | Mango WM 0.19.19 |
| Текущий монитор | 2560×1440, 164.998 Гц, масштаб Wayland 1.25 |
| Проект | `nh-rs` 1.2.0 |
| Ветка проекта | `dev` |

## Операционная система и графика

Используется Arch Linux rolling с активной Wayland-сессией:

```text
XDG_SESSION_TYPE=wayland
XDG_CURRENT_DESKTOP=mango
WAYLAND_DISPLAY=wayland-0
DISPLAY=:0
```

`DISPLAY=:0` указывает на доступный XWayland-дисплей; основной тип сессии —
Wayland. Для вывода используется NVIDIA DRM-модуль (`nvidia_drm`), а Vulkan
видит дискретную карту NVIDIA:

```text
Vulkan Instance Version: 1.4.370
GPU: NVIDIA GeForce RTX 5060
Vulkan driver: NVIDIA 620.85.02
VK_KHR_wayland_surface: available
VK_KHR_xcb_surface: available
VK_KHR_xlib_surface: available
```

Подключён монитор DNS KQ27N1 с текущим режимом 2560×1440 при 164.998 Гц.
Масштаб композитора — 1.25. Этот системный масштаб учитывается при визуальной
проверке GPUI и должен быть записан отдельно от встроенной настройки масштаба
`nh-rs` (100%, 125%, 150%).

## Инструменты разработки

| Инструмент | Версия / состояние |
| --- | --- |
| `rustc` | 1.100.0, host `x86_64-unknown-linux-gnu` |
| `cargo` | 1.100.0 |
| `rustup` | активен `stable-x86_64-unknown-linux-gnu` |
| Установленный дополнительный toolchain | `1.100.1-x86_64-unknown-linux-gnu` |
| GCC | 16.2.1 |
| Clang | 23.1.7 |
| CMake | 4.5.2 |
| GNU Make | 4.4.1 |
| pkg-config | 3.0.11 |
| Python | 3.14.10 |
| Git | 2.98.0 |
| Docker | 29.10.2 |

В проекте зафиксированы следующие основные версии GPUI:

| Компонент | Версия |
| --- | --- |
| `gpui` | `=0.3.0` |
| `gpui_platform` | `=0.3.0` |
| `gpui-component` | `=1.0.0` |
| `gpui-kit-assets` | `=1.0.0` |

## Системные зависимости GPUI

Проверенные через `pkg-config` версии:

| Библиотека | Версия |
| --- | --- |
| fontconfig | 2.18.4 |
| wayland-client | 1.26.0 |
| libxkbcommon | 1.13.3 |
| xcb | 1.17.0 |
| Vulkan loader | 1.4.370 |
| freetype2 | 2.15.0 |
| Mesa | 26.3.3 |
| Wayland | 1.26.0 |
| Xorg common | 26.1.0 |
| D-Bus | 1.16.6 |
| GNOME Keyring | 51.1 |

Установлены инструменты, необходимые для упаковки Linux-артефактов:

- `desktop-file-validate` 0.29;
- Flatpak 1.18.6;
- `flatpak-builder` 1.4.12;
- Docker 29.10.2.

## Состояние проекта при сборе данных

- Ветка: `dev`.
- Версия пакета из `Cargo.toml`: `1.2.0`.
- GPUI собирается с одной версией `gpui` 0.3.0 и одной версией
  `gpui-component` 1.0.0.
- Рабочее дерево на момент сбора данных содержало незакоммиченные изменения.
  Описание машины не является фиксацией состояния исходного кода.

## Проверки, выполненные на этой машине

Из корня проекта:

```bash
cargo fmt --all -- --check
cargo check
cargo test
```

Результат на момент сбора данных:

```text
cargo fmt: pass
cargo check: pass
cargo test: 144 passed; 0 failed
```

В отдельной Wayland-сессии Mango WM на `MockMangaApi` проверены переключение
масштаба 100/125/150% в настройках, перестроение сетки каталога и сохранение
масштаба при смене темы. Системный масштаб вложенной сессии составлял 100%.
Повторный запуск с сохранённым масштабом 150% проверен по ширине поля ввода
на экране первого запуска.

Для Linux-метаданных дополнительно проверяются:

```bash
python3 -m json.tool packaging/nh-rs.flatpak.json
desktop-file-validate assets/io.github.skadi_project.nh_rs.desktop
```

Для полного набора проверок проекта используются также:

```bash
cargo clippy --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
cargo tree -d
```

## Что можно проверять здесь

- Linux-сборку в debug и release-режимах.
- GPUI через Wayland и XWayland.
- Vulkan-рендеринг на NVIDIA RTX 5060.
- Linux desktop entry, сопоставление app ID с иконкой и запуск из меню.
- Secret Service через GNOME Keyring.
- Масштаб интерфейса при системном масштабе монитора 125%.
- Каталог, пагинацию, прокрутку, ридер, локальные загрузки и экспорт CBZ.
- Linux-упаковку DEB, AppImage, Flatpak и ZIP при наличии соответствующих
  инструментов.

## Машина для тестирования Windows

> Шаблон для заполнения агентом, работающим непосредственно в Windows 10/11.
> Не заполнять данными Linux-машины и не указывать серийные номера, UUID,
> учётные данные или другие секреты.

### Краткая информация

| Параметр | Значение |
| --- | --- |
| ОС и редакция | `<Windows 10/11, редакция>` |
| Версия ОС | `<например, 22H2 или номер сборки>` |
| Архитектура | `<x86_64>` |
| Процессор | `<модель, ядра / потоки>` |
| ОЗУ | `<объём>` |
| GPU | `<модель>` |
| Драйвер GPU | `<версия>` |
| Монитор | `<разрешение, частота, масштаб Windows>` |
| Режим рендеринга | `<GPUI / DirectX / Vulkan — фактически используемый вариант>` |
| Проект | `<версия nh-rs>` |
| Ветка проекта | `<ветка>` |
| Коммит | `<короткий hash>` |

### Инструменты разработки

| Инструмент | Версия / состояние |
| --- | --- |
| `rustc` | `<версия и host target>` |
| `cargo` | `<версия>` |
| `rustup` | `<активный toolchain>` |
| MSVC Build Tools | `<версия Visual Studio / Build Tools>` |
| Windows SDK | `<версия>` |
| `link.exe` | `<версия>` |
| `rc.exe` | `<версия>` |
| WiX CLI | `<версия или не установлен>` |
| NSIS | `<версия или не установлен>` |
| Git | `<версия>` |
| CMake | `<версия или не установлен>` |
| PowerShell | `<версия>` |

### Графика и системные компоненты

Заполнить фактическими результатами команд PowerShell и средствами диагностики,
не копируя персональные идентификаторы устройств:

```powershell
Get-ComputerInfo | Select-Object WindowsProductName, WindowsDisplayVersion, OsBuildNumber, CsSystemType
Get-CimInstance Win32_Processor | Select-Object Name, NumberOfCores, NumberOfLogicalProcessors
Get-CimInstance Win32_VideoController | Select-Object Name, DriverVersion, AdapterRAM
Get-CimInstance Win32_DesktopMonitor | Select-Object Name, ScreenWidth, ScreenHeight
rustc -Vv
cargo -V
```

| Компонент | Значение |
| --- | --- |
| Windows display scale | `<100/125/150% или фактическое значение>` |
| GPU API / драйвер | `<данные из диагностики>` |
| Visual C++ runtime | `<версия / наличие>` |
| Рабочий стол | `<Explorer / другое>` |
| Масштабирование нескольких мониторов | `<один монитор или описание конфигурации>` |

### Сборка и проверки

| Проверка | Результат | Дата |
| --- | --- | --- |
| `cargo fmt --all -- --check` | `<pass/fail>` | `<YYYY-MM-DD>` |
| `cargo check` | `<pass/fail>` | `<YYYY-MM-DD>` |
| `cargo clippy --all-targets -- -D warnings` | `<pass/fail>` | `<YYYY-MM-DD>` |
| `cargo test` | `<количество passed/failed>` | `<YYYY-MM-DD>` |
| `cargo build --release` | `<pass/fail>` | `<YYYY-MM-DD>` |
| Запуск debug-сборки | `<pass/fail>` | `<YYYY-MM-DD>` |
| Запуск release-сборки | `<pass/fail>` | `<YYYY-MM-DD>` |
| Встроенная иконка EXE | `<pass/fail>` | `<YYYY-MM-DD>` |
| Windows Credential Manager | `<pass/fail>` | `<YYYY-MM-DD>` |
| Portable ZIP | `<pass/fail>` | `<YYYY-MM-DD>` |
| NSIS installer | `<pass/fail/not tested>` | `<YYYY-MM-DD>` |
| MSI installer | `<pass/fail/not tested>` | `<YYYY-MM-DD>` |

### Визуальные сценарии

- [ ] Окно открывается без консоли.
- [ ] Масштабы `100%`, `125%` и `150%` сразу меняют текст, кнопки, поля и сетку каталога.
- [ ] Выбранный масштаб сохраняется при смене темы и после перезапуска.
- [ ] Прокрутка колесом работает в каталоге, деталях, настройках, тегах,
      библиотеке и ридере.
- [ ] Боковые кнопки мыши перемещают назад и вперёд по истории экранов.
- [ ] Иконка отображается в EXE, ярлыке, панели задач и установленных пакетах.
- [ ] Заголовок окна показывает текущий раздел и текущую страницу ридера.
- [ ] Офлайн-загрузка и экспорт CBZ отображают корректное состояние.

### Ограничения Windows-машины

- `<непроверенные версии Windows, GPU, режимы DPI или упаковки>`
- `<известные отличия от Linux-окружения>`
- `<дополнительные ограничения>`

## Ограничения тестового окружения

- Настоящая Windows 10/11 в этой машине недоступна; Windows-сборка и поведение
  Windows Credential Manager здесь не проверяются нативно.
- Визуальные сценарии GPUI зависят от Wayland-композитора Mango WM, драйвера
  NVIDIA и системного масштаба 1.25; результаты не заменяют проверку на другой
  видеокарте, композиторе или масштабе дисплея.
- Наличие XWayland (`DISPLAY=:0`) не является отдельной проверкой полноценной
  X11-сессии.
- Реальный API и CDN могут дополнительно зависеть от сети, rate limit и ответа
  сервиса. Для детерминированных тестов проекта используется `MockMangaApi`.
