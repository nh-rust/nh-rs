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
        }
    }

    /// Палитра для настройки темы из `settings.toml`.
    pub fn for_setting(theme: ThemeSetting) -> Self {
        match theme {
            ThemeSetting::Dark => Self::dark(),
            ThemeSetting::Light => Self::light(),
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
        c.primary_hover = palette.accent_hover;
        c.primary_active = palette.accent;
        c.primary_foreground = Palette::light().background;
        c.link = palette.accent;
        c.link_hover = palette.accent_hover;
        c.link_active = palette.accent;
        c.ring = palette.accent_hover;
        c.caret = palette.accent;
        c.accent = palette.accent_muted;
        c.accent_foreground = palette.text;
        c.secondary = palette.surface;
        c.secondary_foreground = palette.text;
        c.secondary_hover = palette.elevated;
        c.secondary_active = palette.accent_muted;
        c.popover = palette.elevated;
        c.popover_foreground = palette.text;
        c.danger = palette.error;
        c.success = palette.success;
        c.scrollbar_thumb = palette.border;
        c.scrollbar_thumb_hover = palette.text_secondary;
    });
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
