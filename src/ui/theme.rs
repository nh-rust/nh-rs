//! Цветовая палитра приложения (§9 `AGENTS.md`).
//!
//! Тёмная и светлая темы: набор цветовых ролей (фон, поверхность, акцент,
//! ошибка, успех, ...). Палитра хранится в GPUI-глобали ([`current_palette`]):
//! экраны читают её в `render`, поэтому смена темы не требует пересоздания
//! экранов — достаточно обновить глобаль, сохранить `settings.toml` и вызвать
//! [`gpui_component::Theme::change`] (он обновляет виджеты gpui-component и
//! перерисовывает окна).
//!
//! Акцент `#ED2553` (тёмная тема) используется дозированно — для кнопок,
//! ссылок и активных состояний; фон — `#121212`/`#1E1E1E`, не чистый
//! `#000000` (§9).

use gpui::{App, Global, Hsla};

use crate::settings::ThemeSetting;

/// [`Palette`] хранится в GPUI-глобали (`App::set_global`).
impl Global for Palette {}

/// HEX → [`Hsla`] (конвертация через [`gpui::rgb`]).
fn hsl(hex: u32) -> Hsla {
    gpui::rgb(hex).into()
}

/// Цветовая палитра: роли из §9 `AGENTS.md` для одной темы.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// Основной фон.
    pub background: Hsla,
    /// Карточки, панели.
    pub surface: Hsla,
    /// Хедер, меню, hover-блоки.
    pub elevated: Hsla,
    /// Разделители, обводки.
    pub border: Hsla,
    /// Заголовки, основной текст.
    pub text: Hsla,
    /// Подписи, метаданные.
    pub text_secondary: Hsla,
    /// Кнопки, ссылки, активные элементы.
    pub accent: Hsla,
    /// Hover/focus акцента.
    pub accent_hover: Hsla,
    /// Фоны тегов, второстепенные акценты.
    pub accent_muted: Hsla,
    /// Ошибки.
    pub error: Hsla,
    /// Успешные действия.
    pub success: Hsla,
    /// Цвет содержимого на акцентной кнопке.
    pub on_accent: Hsla,
    /// Фон боковой панели.
    pub sidebar: Hsla,
    /// Фон активного пункта боковой панели.
    pub active_item_bg: Hsla,
    /// Фон области вокруг страниц ридера.
    pub reader_bg: Hsla,
    /// Мягкий оттенок для страницы ридера.
    pub page_tint: Hsla,
}

impl Palette {
    /// Тёмная тема (§9).
    pub fn dark() -> Self {
        Self {
            background: hsl(0x121212),
            surface: hsl(0x1E1E1E),
            elevated: hsl(0x262626),
            border: hsl(0x333333),
            text: hsl(0xF2F2F2),
            text_secondary: hsl(0xA8A8A8),
            accent: hsl(0xED2553),
            accent_hover: hsl(0xFF3B6B),
            accent_muted: hsl(0x7A1F35),
            error: hsl(0xFF4D4D),
            success: hsl(0x3DDC97),
            on_accent: hsl(0xFFFFFF),
            sidebar: hsl(0x1E1E1E),
            active_item_bg: hsl(0x7A1F35),
            reader_bg: hsl(0x121212),
            page_tint: hsl(0xFFFFFF),
        }
    }

    /// Светлая тема (§9). На белом фоне акцент — `#D81B60` (яркий `#ED2553`
    /// для мелкого текста даёт недостаточный контраст).
    pub fn light() -> Self {
        Self {
            background: hsl(0xFFFFFF),
            surface: hsl(0xF7F7F8),
            elevated: hsl(0xFFFFFF),
            border: hsl(0xE0E0E0),
            text: hsl(0x1A1A1A),
            text_secondary: hsl(0x5F5F5F),
            accent: hsl(0xD81B60),
            accent_hover: hsl(0xC2185B),
            accent_muted: hsl(0xFCE4EC),
            error: hsl(0xD32F2F),
            success: hsl(0x2E7D32),
            on_accent: hsl(0xFFFFFF),
            sidebar: hsl(0xF7F7F8),
            active_item_bg: hsl(0xFCE4EC),
            reader_bg: hsl(0xFFFFFF),
            page_tint: hsl(0xFFFFFF),
        }
    }

    /// Палитра одной из пяти дополнительных тем из `docs/THEMES.md`.
    pub fn themed(setting: ThemeSetting) -> Self {
        let colors = match setting {
            ThemeSetting::Amoled => [
                0x000000, 0x0A0A0B, 0x151517, 0x2A2A2E, 0xCFCFD4, 0x8E8E96, 0xFF5478, 0x14000A,
                0x3A0F1C, 0x000000, 0xD6D6D6, 0x7BD88F,
            ],
            ThemeSetting::Sepia => [
                0xF1E6CE, 0xE8DABB, 0xF8F0DC, 0xCDBB96, 0x3B2E1E, 0x6B573C, 0x92381F, 0xFFF8EA,
                0xDCC69C, 0xE6D8B6, 0xF3E7C9, 0x2F6330,
            ],
            ThemeSetting::Midnight => [
                0x101728, 0x172038, 0x1F2A47, 0x34426A, 0xDDE4F6, 0x97A4C6, 0x82AAFF, 0x0A1124,
                0x2A3A66, 0x0B101D, 0xDADDE6, 0x7BD88F,
            ],
            ThemeSetting::Sakura => [
                0xFFF5F7, 0xFCE5EC, 0xFFFFFF, 0xEFC4D1, 0x3B1D29, 0x7C5263, 0xB51F59, 0xFFFFFF,
                0xF8CCDA, 0xFBE9EE, 0xFFF9FA, 0x2E7031,
            ],
            ThemeSetting::Matcha => [
                0x171F1A, 0x1F2922, 0x28342B, 0x3E4E42, 0xDEE6D7, 0x9DAD98, 0xADCD6E, 0x15200C,
                0x37492F, 0x111813, 0xDDDCCB, 0x7BD88F,
            ],
            _ => return Self::for_setting(setting),
        };
        let [
            bg,
            sidebar,
            card,
            border,
            text,
            muted,
            accent,
            on_accent,
            active,
            reader,
            tint,
            success,
        ] = colors;
        Self {
            background: hsl(bg),
            surface: hsl(card),
            elevated: hsl(sidebar),
            border: hsl(border),
            text: hsl(text),
            text_secondary: hsl(muted),
            accent: hsl(accent),
            accent_hover: hsl(match setting {
                ThemeSetting::Amoled => 0xFFB3C2,
                ThemeSetting::Sepia => 0xD56B48,
                ThemeSetting::Midnight => 0xC2D4FF,
                ThemeSetting::Sakura => 0xF06A9C,
                ThemeSetting::Matcha => 0xD7F29A,
                _ => accent,
            }),
            accent_muted: hsl(active),
            error: hsl(0xFF4D4D),
            success: hsl(success),
            on_accent: hsl(on_accent),
            sidebar: hsl(sidebar),
            active_item_bg: hsl(active),
            reader_bg: hsl(reader),
            page_tint: hsl(tint),
        }
    }

    /// Возвращает палитру для любой настройки.
    pub fn selected(setting: ThemeSetting) -> Self {
        match setting {
            ThemeSetting::Dark | ThemeSetting::Light => Self::for_setting(setting),
            _ => Self::themed(setting),
        }
    }

    /// Палитра для настройки темы из `settings.toml`.
    pub fn for_setting(theme: ThemeSetting) -> Self {
        match theme {
            ThemeSetting::Dark => Self::dark(),
            ThemeSetting::Light => Self::light(),
            other => Self::themed(other),
        }
    }
}

/// Текущая палитра из GPUI-глобали.
///
/// До [`set_palette`] (и в тестах без AppView) возвращается тёмная тема —
/// дефолт §9.
pub fn current_palette(cx: &App) -> Palette {
    cx.try_global::<Palette>()
        .copied()
        .unwrap_or_else(Palette::dark)
}

/// Выбираем установленные семейства до первого обращения виджетов к шрифтам.
pub fn init_components(cx: &mut App) {
    use gpui_component::{Theme, ThemeRegistry};

    let installed = cx.text_system().all_font_names();
    let pick = |families: &[&str]| {
        families
            .iter()
            .find_map(|name| installed.iter().find(|f| f == name).cloned())
    };
    let mut theme = Theme::default();
    let sans = if cfg!(target_os = "windows") {
        pick(&["Segoe UI", "Tahoma", "Arial"])
    } else {
        pick(&[
            "Noto Sans",
            "DejaVu Sans",
            "Liberation Sans",
            "Ubuntu",
            "Cantarell",
        ])
    };
    if let Some(family) = sans.or_else(|| installed.first().cloned()) {
        theme.font_family = family.into();
    }
    // gpui-component 1.0 probes a deliberately missing font when the mono
    // family is the platform default (Consolas or DejaVu Sans Mono).
    theme.mono_font_family = pick(&[
        "Cascadia Mono",
        "Liberation Mono",
        "Noto Sans Mono",
        "Courier New",
    ])
    .map(Into::into)
    .unwrap_or_else(|| theme.font_family.clone());
    cx.set_global(theme);
    gpui_component::init(cx);

    // With a preinstalled Theme, init skips attaching the registry defaults.
    let registry = ThemeRegistry::global(cx);
    let light = registry.default_light_theme().clone();
    let dark = registry.default_dark_theme().clone();
    let theme = Theme::global_mut(cx);
    theme.light_theme = light;
    theme.dark_theme = dark;
}

/// Устанавливает палитру в глобаль (вызывается при старте и при смене темы).
pub fn set_palette(palette: Palette, cx: &mut App) {
    cx.set_global(palette);
    gpui_component::Theme::update(cx, |theme| {
        theme.radius = gpui::px(9.);
        let c = &mut theme.colors;
        c.background = palette.background;
        c.foreground = palette.text;
        c.muted = palette.surface;
        c.muted_foreground = palette.text_secondary;
        c.border = palette.border;
        c.input = palette.border;
        c.primary = palette.accent;
        c.primary_hover = hover_color(palette.accent, palette.text);
        c.primary_active = palette.accent;
        c.primary_foreground = palette.on_accent;
        c.link = palette.accent;
        c.link_hover = palette.accent_hover;
        c.link_active = palette.accent;
        c.ring = palette.accent_hover;
        c.caret = palette.accent;
        c.accent = palette.accent_muted;
        c.accent_foreground = palette.text;
        c.secondary = palette.surface;
        c.secondary_foreground = palette.text;
        c.secondary_hover = hover_color(palette.surface, palette.text);
        c.secondary_active = palette.accent_muted;
        c.popover = palette.elevated;
        c.popover_foreground = palette.text;
        c.danger = palette.error;
        c.success = palette.success;
        c.sidebar = palette.sidebar;
        c.scrollbar_thumb = palette.border;
        c.scrollbar_thumb_hover = palette.text_secondary;
    });
}

fn hover_color(base: Hsla, text: Hsla) -> Hsla {
    Hsla {
        h: base.h + (text.h - base.h) * 0.08,
        s: base.s + (text.s - base.s) * 0.08,
        l: base.l + (text.l - base.l) * 0.08,
        a: base.a + (text.a - base.a) * 0.08,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Rgba;

    /// HEX-компоненты цвета с погрешностью (конвертация RGB→HSL→RGB не
    /// точна для насыщенных цветов: допускаем отклонение в 1/255).
    fn rgb0255(color: Hsla) -> (u8, u8, u8) {
        let rgba = Rgba::from(color);
        (
            (rgba.r * 255.0).round() as u8,
            (rgba.g * 255.0).round() as u8,
            (rgba.b * 255.0).round() as u8,
        )
    }

    fn assert_hex(color: Hsla, hex: u32) {
        let expected = [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8];
        let (r, g, b) = rgb0255(color);
        let actual = [r, g, b];
        for (a, e) in actual.iter().zip(expected) {
            assert!(
                a.abs_diff(e) <= 1,
                "цвет {:?} ≠ #{hex:06X} (получено {actual:?})",
                color
            );
        }
    }

    /// Тёмная палитра совпадает со спецификацией §9.
    #[test]
    fn dark_palette_matches_spec() {
        let p = Palette::dark();
        assert_hex(p.background, 0x121212);
        assert_hex(p.surface, 0x1E1E1E);
        assert_hex(p.elevated, 0x262626);
        assert_hex(p.border, 0x333333);
        assert_hex(p.text, 0xF2F2F2);
        assert_hex(p.text_secondary, 0xA8A8A8);
        assert_hex(p.accent, 0xED2553);
        assert_hex(p.accent_hover, 0xFF3B6B);
        assert_hex(p.accent_muted, 0x7A1F35);
        assert_hex(p.error, 0xFF4D4D);
        assert_hex(p.success, 0x3DDC97);
    }

    /// Светлая палитра совпадает со спецификацией §9.
    #[test]
    fn light_palette_matches_spec() {
        let p = Palette::light();
        assert_hex(p.background, 0xFFFFFF);
        assert_hex(p.surface, 0xF7F7F8);
        assert_hex(p.elevated, 0xFFFFFF);
        assert_hex(p.border, 0xE0E0E0);
        assert_hex(p.text, 0x1A1A1A);
        assert_hex(p.text_secondary, 0x5F5F5F);
        assert_hex(p.accent, 0xD81B60);
        assert_hex(p.accent_hover, 0xC2185B);
        assert_hex(p.accent_muted, 0xFCE4EC);
        assert_hex(p.error, 0xD32F2F);
        assert_hex(p.success, 0x2E7D32);
    }

    /// Темы различаются; `for_setting` выбирает нужную.
    #[test]
    fn themes_differ_and_select() {
        assert_ne!(Palette::dark(), Palette::light());
        assert_eq!(Palette::for_setting(ThemeSetting::Dark), Palette::dark());
        assert_eq!(Palette::for_setting(ThemeSetting::Light), Palette::light());
    }

    #[test]
    fn extra_theme_tokens_match_spec() {
        let cases = [
            (ThemeSetting::Amoled, 0x000000, 0xFF5478, 0x14000A, 0xD6D6D6),
            (ThemeSetting::Sepia, 0xF1E6CE, 0x92381F, 0xFFF8EA, 0xF3E7C9),
            (
                ThemeSetting::Midnight,
                0x101728,
                0x82AAFF,
                0x0A1124,
                0xDADDE6,
            ),
            (ThemeSetting::Sakura, 0xFFF5F7, 0xB51F59, 0xFFFFFF, 0xFFF9FA),
            (ThemeSetting::Matcha, 0x171F1A, 0xADCD6E, 0x15200C, 0xDDDCCB),
        ];
        for (setting, bg, accent, on_accent, tint) in cases {
            let palette = Palette::selected(setting);
            assert_hex(palette.background, bg);
            assert_hex(palette.accent, accent);
            assert_hex(palette.on_accent, on_accent);
            assert_hex(palette.page_tint, tint);
        }
    }
}

#[cfg(test)]
#[gpui::test]
fn shelf_theme_follows_both_palette_changes(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        init_components(cx);
        for setting in [ThemeSetting::Light, ThemeSetting::Dark] {
            let p = Palette::for_setting(setting);
            gpui_component::Theme::change(crate::theme_mode(setting), None, cx);
            set_palette(p, cx);
            let theme = gpui_component::Theme::global(cx);
            assert_eq!(theme.mode, crate::theme_mode(setting));
            assert!(!theme.theme_name().is_empty());
            let c = &theme.colors;
            assert_eq!(current_palette(cx), p);
            assert_eq!(c.primary, p.accent);
            assert_eq!(theme.tokens.primary, p.accent.into());
            assert_eq!(c.foreground, p.text);
            assert_eq!(c.background, p.background);
            assert_eq!(c.ring, p.accent_hover);
            assert_eq!(c.muted_foreground, p.text_secondary);
        }
    });
}
