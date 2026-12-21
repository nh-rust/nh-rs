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

/// Устанавливает палитру в глобаль (вызывается при старте и при смене темы).
pub fn set_palette(palette: Palette, cx: &mut App) {
    cx.set_global(palette);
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
