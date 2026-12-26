//! Нижняя секция настроек: ссылки, проверка выпуска и локальные заметки к версии.

use gpui::prelude::*;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{Disableable as _, Icon, IconName, h_flex, v_flex};

use super::SettingsView;
use crate::ui::theme::current_palette;
use crate::updates::{self, InstallPlan, Update, VERSION};

const TELEGRAM: &str = "https://t.me/uly_lehanef";
const TELEGRAM_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><path d="M2 10.5 20.6 3Q23 2 22.5 4.6L19.6 20Q19.3 22 17.4 20.8L11 16.1Q10 15.4 11.2 14.3L18 7.6Q18.8 6.7 17.6 7.4L8 13.6Q7 14.2 5.8 13.8L2 12.5Q-.4 11.7 2 10.5Z"/></svg>"#;

/// Включаем только раздел установленной версии, без Unreleased и старых выпусков.
fn notes() -> impl Iterator<Item = &'static str> {
    let heading = concat!("## [", env!("CARGO_PKG_VERSION"), "]");
    include_str!("../../../CHANGELOG.md")
        .lines()
        .skip_while(move |line| !line.starts_with(heading))
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .filter(|line| !line.trim().is_empty())
}

impl SettingsView {
    fn check_version(&mut self, cx: &mut Context<Self>) {
        if self.checking.is_some()
            || self.installing.is_some()
            || matches!(self.install_result, Some(Ok(())))
        {
            return;
        }
        self.update = None;
        self.install_result = None;
        let request = cx
            .background_executor()
            .spawn(async_compat::Compat::new(updates::check()));
        self.checking = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |view, cx| {
                view.checking = None;
                view.update = Some(result);
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn install_update(&mut self, plan: InstallPlan, cx: &mut Context<Self>) {
        if self.installing.is_some() || matches!(self.install_result, Some(Ok(()))) {
            return;
        }
        self.install_result = None;
        let work = cx
            .background_executor()
            .spawn(async_compat::Compat::new(updates::install(plan)));
        self.installing = Some(cx.spawn(async move |this, cx| {
            let result = work.await.map_err(|error| error.to_string());
            let _ = this.update(cx, |view, cx| {
                view.installing = None;
                view.install_result = Some(result);
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn update_notice(&self, result: &Update, cx: &mut Context<Self>) -> Div {
        let palette = current_palette(cx);
        let (text, color) = match result {
            Update::Current => ("Обновлений нет.".to_owned(), palette.success),
            Update::Available { version, .. } => {
                (format!("Доступна версия {version}."), palette.success)
            }
            Update::NotFound => (
                "Публичный релиз на GitHub не найден.".to_owned(),
                palette.text_secondary,
            ),
            Update::Limited => (
                "Достигнут лимит запросов GitHub. Повторите позже.".to_owned(),
                palette.error,
            ),
            Update::Invalid => (
                "Не удалось определить версию релиза на GitHub.".to_owned(),
                palette.error,
            ),
            Update::Unavailable => (
                "Не удалось связаться с GitHub. Повторите проверку позже.".to_owned(),
                palette.error,
            ),
        };
        h_flex()
            .w_full()
            .flex_wrap()
            .gap_2()
            .child(div().min_w_0().text_sm().text_color(color).child(text))
            .when(matches!(result, Update::Available { .. }), |row| {
                row.child(
                    Button::new("open-release")
                        .link()
                        .icon(IconName::ExternalLink)
                        .label("Открыть релиз")
                        .on_click(|_, _, cx| {
                            cx.open_url(concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest"))
                        }),
                )
            })
            .when_some(
                match result {
                    Update::Available { install, .. } => install.clone(),
                    _ => None,
                },
                |row, plan| {
                    let installing = self.installing.is_some();
                    let installed = matches!(self.install_result, Some(Ok(())));
                    row.child(
                        Button::new("install-update")
                            .primary()
                            .label(if installing {
                                "Загрузка и установка…"
                            } else {
                                "Установить обновление"
                            })
                            .loading(installing)
                            .disabled(installing || installed)
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.install_update(*plan.clone(), cx)
                            })),
                    )
                },
            )
    }

    fn changelog(&self, cx: &mut Context<Self>) -> Div {
        let palette = current_palette(cx);
        let arrow = if self.changelog_open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        let toggle = Button::new("about-changelog")
            .ghost()
            .icon(arrow)
            .label(format!("Что нового в версии {VERSION}"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.changelog_open = !this.changelog_open;
                cx.notify();
            }));
        v_flex()
            .w_full()
            .items_start()
            .gap_2()
            .border_t_1()
            .border_color(palette.border)
            .pt_2()
            .child(toggle)
            .when(self.changelog_open, |el| {
                el.children(notes().map(|line| {
                    let row = div()
                        .w_full()
                        .min_w_0()
                        .text_sm()
                        .whitespace_normal()
                        .line_height(rems(1.3125));
                    if let Some(section) = line.strip_prefix("### ") {
                        row.mt_1().font_weight(FontWeight::SEMIBOLD).child(section)
                    } else {
                        row.text_color(palette.text_secondary)
                            .child(line.replacen("- ", "• ", 1))
                    }
                }))
            })
    }

    pub(super) fn about(&self, cx: &mut Context<Self>) -> Div {
        let palette = current_palette(cx);
        let busy = self.checking.is_some();
        let version = h_flex()
            .gap_2()
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .child(env!("CARGO_PKG_NAME")),
            )
            .child(
                div()
                    .rounded_md()
                    .px_2()
                    .py_1()
                    .text_xs()
                    .bg(palette.accent_muted)
                    .text_color(palette.text)
                    .child(format!("v{VERSION}")),
            );
        let check = Button::new("check-version")
            .icon(IconName::RefreshCw)
            .loading(busy)
            .disabled(
                busy || self.installing.is_some() || matches!(self.install_result, Some(Ok(()))),
            )
            .label(if busy {
                "Проверяем…"
            } else {
                "Проверить обновления"
            })
            .on_click(cx.listener(|this, _, _, cx| this.check_version(cx)));
        let links = h_flex()
            .w_full()
            .flex_wrap()
            .gap_2()
            .child(
                Button::new("about-github")
                    .icon(IconName::Github)
                    .label("GitHub")
                    .on_click(|_, _, cx| cx.open_url(env!("CARGO_PKG_REPOSITORY"))),
            )
            .child(
                Button::new("about-telegram")
                    .icon(Icon::default().data(TELEGRAM_ICON))
                    .label("Telegram")
                    .on_click(|_, _, cx| cx.open_url(TELEGRAM)),
            );
        v_flex().mt_2().mb_2().w_full().max_w(rems(42.5)).min_w_0().flex_shrink_0()
            .p_4().gap_3().rounded_lg().bg(palette.surface).border_1().border_color(palette.border)
            .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("О приложении"))
            .child(h_flex().w_full().flex_wrap().gap_2().justify_between()
                .child(version).child(check))
            .when_some(self.update.as_ref(), |el, result| el.child(self.update_notice(result, cx)))
            .when_some(self.install_result.as_ref(), |el, result| {
                let (text, color) = match result {
                    Ok(()) => ("Обновление установлено. Закройте и снова запустите nh-rs.".to_owned(), palette.success),
                    Err(error) => (error.clone(), palette.error),
                };
                el.child(div().text_sm().text_color(color).child(text))
            })
            .child(div().w_full().text_sm().whitespace_normal().text_color(palette.text_secondary)
                .child("Неофициальный клиент nhentai для поиска и чтения манги на Linux и Windows."))
            .child(links)
            .child(self.changelog(cx))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn built_version_has_release_notes() {
        assert!(
            super::notes().any(|line| line.starts_with("- ")),
            "Добавьте раздел текущей версии в CHANGELOG.md"
        );
    }
}
