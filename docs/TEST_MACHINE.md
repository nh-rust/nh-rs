# Машина для тестирования

[English version](TEST_MACHINE_EN.md)

Здесь записаны характеристики тестовых машин и исторические результаты
проверок от 26–27 декабря 2026 года. Результаты для новых выпусков приведены
в журнале разработки: [1.7.0](PROGRESS.md#версия-170--локальный-веб-доступ-2026-12-28)
и [1.8.0](PROGRESS.md#версия-180--ссылки-на-мангу-и-системный-трей-2026-12-29).
Стенды и результаты сборки 1.8.1 приведены в [отчёте об аудите](AUDIT-1.8.1.md#финальная-проверка-linux).

## Краткая информация

| Параметр           | Значение                                    |
| ------------------ | ------------------------------------------- |
| ОС                 | Arch Linux rolling                          |
| Архитектура        | x86_64                                      |
| Ядро               | `7.4.0-2-cachyos-eac`, `PREEMPT_DYNAMIC`    |
| Процессор          | AMD Ryzen 7 5700X, 8 ядер / 16 потоков      |
| ОЗУ                | 62 GiB                                      |
| GPU                | NVIDIA GeForce RTX 5060, 8 GiB              |
| Драйвер GPU        | NVIDIA 620.85.02                            |
| Графическая сессия | Wayland                                     |
| Композитор         | Mango WM 0.19.19                            |
| Текущий монитор    | 2560×1440, 164.998 Гц, масштаб Wayland 1.25 |
| Проект             | `nh-rs` 1.2.0 (исходный замер)               |
| Ветка проекта      | `dev`                                       |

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

| Инструмент                             | Версия / состояние                        |
| -------------------------------------- | ----------------------------------------- |
| `rustc`                                | 1.100.0, host `x86_64-unknown-linux-gnu`  |
| `cargo`                                | 1.100.0                                   |
| `rustup`                               | активен `stable-x86_64-unknown-linux-gnu` |
| Установленный дополнительный toolchain | `1.100.1-x86_64-unknown-linux-gnu`        |
| GCC                                    | 16.2.1                                    |
| Clang                                  | 23.1.7                                    |
| CMake                                  | 4.5.2                                     |
| GNU Make                               | 4.4.1                                     |
| pkg-config                             | 3.0.11                                    |
| Python                                 | 3.14.10                                   |
| Git                                    | 2.98.0                                    |
| Docker                                 | 29.10.2                                   |

В проекте зафиксированы следующие основные версии GPUI:

| Компонент         | Версия   |
| ----------------- | -------- |
| `gpui`            | `=0.3.0` |
| `gpui_platform`   | `=0.3.0` |
| `gpui-component`  | `=1.0.0` |
| `gpui-kit-assets` | `=1.0.0` |

## Системные зависимости GPUI

Проверенные через `pkg-config` версии:

| Библиотека     | Версия  |
| -------------- | ------- |
| fontconfig     | 2.18.4  |
| wayland-client | 1.26.0  |
| libxkbcommon   | 1.13.3  |
| xcb            | 1.17.0  |
| Vulkan loader  | 1.4.370 |
| freetype2      | 2.15.0  |
| Mesa           | 26.3.3  |
| Wayland        | 1.26.0  |
| Xorg common    | 26.1.0  |
| D-Bus          | 1.16.6  |
| GNOME Keyring  | 51.1    |

Установлены инструменты, необходимые для упаковки Linux-артефактов:

- `desktop-file-validate` 0.29;
- Flatpak 1.18.6;
- `flatpak-builder` 1.4.12;
- Docker 29.10.2.

## Состояние проекта при сборе данных

- Ветка: `dev`.
- Версия пакета из `Cargo.toml` при исходном замере: `1.2.0`.
- GPUI собирается с одной версией `gpui` 0.3.0 и одной версией
  `gpui-component` 1.0.0.

## Проверки, выполненные на этой машине

Из корня проекта:

```bash
cargo fmt --all -- --check
cargo check
cargo test
```

Результат исходной проверки среды:

```text
cargo fmt: pass
cargo check: pass
cargo test: 144 passed; 0 failed
```

Для подготовки исходников 1.3.0 на этой Linux-машине дополнительно прошли
`cargo fmt --all -- --check`, `cargo check`, `cargo test` (154 теста),
`cargo clippy --all-targets -- -D warnings`, `cargo build` и
`RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`.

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

# Машина для тестирования Windows

## Краткая информация

| Параметр         | Значение                                                                                                |
| ---------------- | ------------------------------------------------------------------------------------------------------- |
| ОС и редакция    | Windows 10 Pro                                                                                          |
| Версия ОС        | 26H2, build `26300.9974`                                                                                |
| Архитектура      | x86_64                                                                                                  |
| Процессор        | AMD Ryzen 7 5700X, 8 ядер / 16 потоков                                                                  |
| ОЗУ              | 63.9 GiB (около 64 GiB)                                                                                 |
| GPU              | NVIDIA GeForce RTX 5060                                                                                 |
| Драйвер GPU      | `32.0.16.1692`                                                                                          |
| Монитор          | 2560×1440, 164 Гц, масштаб Windows 125%                                                                 |
| Режим рендеринга | GPUI Windows backend; в графе зависимостей собирается `gpui_renderer_d3d11` (runtime не профилировался) |
| Проект           | `nh-rs` 1.2.0                                                                                           |
| Ветка проекта    | `dev`                                                                                                   |
| Коммит           | `45c180a`                                                                                               |

## Инструменты разработки

| Инструмент       | Версия / состояние                                                                                                                         |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| `rustc`          | 1.101.0, host `x86_64-pc-windows-msvc`                                                                                                     |
| `cargo`          | 1.101.0                                                                                                                                    |
| `rustup`         | `stable-x86_64-pc-windows-msvc` (directory override)                                                                                       |
| MSVC Build Tools | Visual Studio Community 2026 `18.13.2` установлена; Build Tools 2026 обнаружены                                                            |
| Windows SDK      | `10.0.26100.0`                                                                                                                             |
| `link.exe`       | доступен после инициализации окружения `VsDevCmd.bat` из `packaging/windows/build.bat`; прямой вызов из обычного PowerShell не находит его |
| `rc.exe`         | SDK `10.0.26100.0`; путь добавляет окружение Visual Studio                                                                                 |
| WiX CLI          | найден, версия 5.0.2                                                                                                                       |
| NSIS             | не найден в текущем `PATH`                                                                                                                 |
| Git              | `2.56.1.windows.1`                                                                                                                         |
| CMake            | не найден в текущем `PATH`                                                                                                                 |
| PowerShell       | `5.1.26100.9818`                                                                                                                           |

## Графика и системные компоненты

Сведения сняты командами PowerShell и средствами диагностики:

```powershell
Get-ComputerInfo | Select-Object WindowsProductName, WindowsDisplayVersion, OsBuildNumber, CsSystemType
Get-CimInstance Win32_Processor | Select-Object Name, NumberOfCores, NumberOfLogicalProcessors
Get-CimInstance Win32_VideoController | Select-Object Name, DriverVersion, AdapterRAM
Get-CimInstance Win32_DesktopMonitor | Select-Object Name, ScreenWidth, ScreenHeight
rustc -Vv
cargo -V
```

| Компонент                            | Значение                                                                                        |
| ------------------------------------ | ----------------------------------------------------------------------------------------------- |
| Windows display scale                | 125% (`AppliedDPI=120`)                                                                         |
| GPU API / драйвер                    | NVIDIA D3D11-capable backend; версия драйвера `32.0.16.1692`                                    |
| Visual C++ runtime                   | не проверялся отдельно                                                                          |
| Рабочий стол                         | Windows desktop                                                                                 |
| Масштабирование нескольких мониторов | конфигурация с одним активным монитором 2560×1440; DPI-переходы между мониторами не проверялись |

## Сборка и проверки

| Проверка                                                    | Результат                                       | Дата       |
| ----------------------------------------------------------- | ----------------------------------------------- | ---------- |
| `cargo fmt --all -- --check`                                | pass                                            | 2026-12-26 |
| `cargo check`                                               | pass                                            | 2026-12-26 |
| `cargo clippy --all-targets -- -D warnings`                 | pass                                            | 2026-12-26 |
| `cargo test`                                                | 136 passed; 0 failed                            | 2026-12-26 |
| `cargo build --release` через `packaging/windows/build.bat` | pass; создан `dist/nh-rs-1.2.0-windows-x64.exe` | 2026-12-26 |
| Запуск debug-сборки                                         | pass                                            | 2026-12-26 |
| Запуск release-сборки                                       | pass                                            | 2026-12-26 |
| Встроенная иконка EXE                                       | pass                                            | 2026-12-26 |
| Windows Credential Manager                                  | pass                                            | 2026-12-26 |
| Portable ZIP                                                | pass                                            | 2026-12-26 |
| NSIS installer                                              | не проверялся                                   | —          |
| MSI installer                                               | pass                                            | 2026-12-26 |

## Визуальные сценарии

- [x] Окно открывается без консоли.
- [x] Масштабы `100%`, `125%` и `150%` сразу меняют текст, кнопки, поля и сетку каталога.
- [x] Выбранный масштаб сохраняется при смене темы и после перезапуска.
- [x] Прокрутка колесом работает в каталоге, деталях, настройках, тегах,
  библиотеке и ридере.
- [x] Боковые кнопки мыши перемещают назад и вперёд по истории экранов.
- [x] Иконка отображается в EXE, ярлыке, панели задач и установленных пакетах.
- [x] Заголовок окна показывает текущий раздел и текущую страницу ридера.
- [x] Офлайн-загрузка и экспорт CBZ отображают корректное состояние.
