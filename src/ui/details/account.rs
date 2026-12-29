//! Избранное аккаунта и комментарии на странице работы.

use crate::ui::i18n::{tr, tr_static};
use gpui::prelude::*;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{Disableable as _, h_flex, v_flex};
use gpui_kit_assets::IconName;
use secrecy::SecretString;

use crate::api::models::{Comment, PublicProfile};
use crate::api::{ApiError, ApiHandle, Pagination};
use crate::ui::{profile, theme::current_palette};

use super::{action_button, compact_actions};

pub(super) struct GalleryAccount {
    network: crate::network::Network,
    api: ApiHandle,
    key: SecretString,
    id: u64,
    favorite: Option<bool>,
    favorite_error: Option<ApiError>,
    favorite_task: Option<Task<()>>,
    comments: Option<Pagination<Comment>>,
    comments_page: u32,
    comments_requested: u32,
    comments_error: Option<ApiError>,
    comments_task: Option<Task<()>>,
    profile: Option<Entity<profile::ProfileView>>,
}

impl GalleryAccount {
    pub(super) fn new(
        api: ApiHandle,
        key: SecretString,
        id: u64,
        network: crate::network::Network,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self {
            network,
            api,
            key,
            id,
            favorite: None,
            favorite_error: None,
            favorite_task: None,
            comments: None,
            comments_page: 1,
            comments_requested: 1,
            comments_error: None,
            comments_task: None,
            profile: None,
        };
        view.favorite_request(None, cx);
        view
    }

    fn favorite_request(&mut self, set: Option<bool>, cx: &mut Context<Self>) {
        if self.favorite_task.is_some() {
            return;
        }
        self.favorite_error = None;
        let request = self.api.favorite(&self.key, self.id, set);
        self.favorite_task = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |view, cx| {
                view.favorite_task = None;
                match result {
                    Ok(state) => view.favorite = Some(state.favorited),
                    Err(error) => {
                        view.favorite = None;
                        view.favorite_error = Some(error);
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn refresh_favorite(&mut self, cx: &mut Context<Self>) {
        self.favorite_request(None, cx);
    }

    pub(super) fn favorite_button(&self, entity: &Entity<Self>, compact: bool, cx: &App) -> Div {
        let label = if self.favorite_task.is_some() {
            "Избранное nhentai: загрузка…"
        } else {
            match self.favorite {
                Some(true) => "Убрать из избранного nhentai",
                Some(false) => "В избранное nhentai",
                None => "Проверить избранное nhentai",
            }
        };
        let entity = entity.clone();
        v_flex()
            .gap_1()
            .items_start()
            .min_w_0()
            .max_w_full()
            .child(
                action_button(
                    "account-favorite",
                    crate::ui::shelf::icon(
                        if self.favorite == Some(true) {
                            crate::ui::shelf::FILLED
                        } else {
                            crate::ui::shelf::HEART
                        },
                        cx,
                    ),
                    tr_static(label),
                    compact,
                )
                .disabled(self.favorite_task.is_some())
                .on_click(move |_, _, cx| {
                    entity.update(cx, |view, cx| {
                        view.favorite_request(view.favorite.map(|saved| !saved), cx)
                    })
                }),
            )
            .when_some(self.favorite_error.as_ref(), |row, error| {
                row.child(
                    div()
                        .text_sm()
                        .text_color(current_palette(cx).error)
                        .child(error.user_message()),
                )
            })
    }

    fn load_comments(&mut self, page: u32, cx: &mut Context<Self>) {
        if self.comments_task.is_some() {
            return;
        }
        self.comments_error = None;
        self.comments_requested = page;
        let request = self.api.comments(&self.key, self.id, page);
        self.comments_task = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |view, cx| {
                view.comments_task = None;
                match result {
                    Ok(comments) => {
                        view.comments_page = page;
                        view.comments = Some(comments);
                        view.profile = None;
                    }
                    Err(error) => view.comments_error = Some(error),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn open_profile(&mut self, user: PublicProfile, cx: &mut Context<Self>) {
        self.profile = Some(cx.new(|cx| {
            profile::ProfileView::author(
                self.api.clone(),
                &self.key,
                (user.id, &user.slug),
                self.network.clone(),
                cx,
            )
        }));
        cx.notify();
    }
}

impl Render for GalleryAccount {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = current_palette(cx);
        let compact = compact_actions(window, cx);
        let busy = self.comments_task.is_some();
        let (load_icon, load_label) = if busy {
            (IconName::LoaderCircle, "Загрузка…")
        } else if self.comments.is_some() {
            (IconName::RefreshCw, "Обновить")
        } else {
            (IconName::MessageSquare, "Показать комментарии")
        };
        let page = self.comments_page;
        let requested = self.comments_requested;
        let zone = jiff::tz::TimeZone::try_system().ok();
        let rows = self
            .comments
            .iter()
            .flat_map(|comments| &comments.result)
            .enumerate()
            .map(|(index, comment)| {
                let user = comment.poster.clone();
                v_flex()
                    .w_full()
                    .p_3()
                    .gap_1()
                    .rounded_md()
                    .bg(palette.surface)
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new(("comment-profile", index))
                                    .link()
                                    .label(user.username.clone())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_profile(user.clone(), cx)
                                    })),
                            )
                            .children(
                                super::publication_time(comment.post_date, zone.as_ref()).map(
                                    |date| {
                                        div()
                                            .text_sm()
                                            .text_color(palette.text_secondary)
                                            .child(date)
                                    },
                                ),
                            ),
                    )
                    .child(
                        div()
                            .text_sm()
                            .whitespace_normal()
                            .child(comment.body.clone()),
                    )
            });
        v_flex()
            .w_full()
            .gap_2()
            .pt_3()
            .border_t_1()
            .border_color(palette.border)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Комментарии")),
            )
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        action_button("comments-load", load_icon, tr(load_label), compact)
                            .disabled(busy)
                            .on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.load_comments(requested, cx)
                                }),
                            ),
                    )
                    .child(
                        action_button(
                            "comments-write",
                            IconName::SquarePen,
                            tr("Написать комментарий"),
                            compact,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.open_url(&format!("{}#comments", super::gallery_url(this.id)));
                        })),
                    ),
            )
            .when_some(self.comments_error.as_ref(), |el, error| {
                el.child(
                    div()
                        .text_sm()
                        .text_color(palette.error)
                        .child(error.user_message()),
                )
            })
            .when_some(self.profile.clone(), |el, profile| {
                el.child(
                    v_flex().gap_2().child(profile).child(
                        action_button(
                            "comment-close-profile",
                            IconName::X,
                            tr("Закрыть профиль"),
                            compact,
                        )
                        .self_start()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.profile = None;
                            cx.notify();
                        })),
                    ),
                )
            })
            .children(rows)
            .when_some(self.comments.as_ref(), |el, comments| {
                let pages = comments.num_pages.unwrap_or(page).max(1);
                el.when(comments.result.is_empty(), |el| {
                    el.child(tr("Комментариев нет."))
                })
                .when(pages > 1, |el| {
                    el.child(
                        h_flex()
                            .gap_2()
                            .child(
                                action_button(
                                    "comments-prev",
                                    IconName::ChevronLeft,
                                    tr("Предыдущая страница"),
                                    true,
                                )
                                .disabled(busy || page <= 1)
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.load_comments(page.saturating_sub(1).max(1), cx)
                                    },
                                )),
                            )
                            .child(format!("{page} / {pages}"))
                            .child(
                                action_button(
                                    "comments-next",
                                    IconName::ChevronRight,
                                    tr("Следующая страница"),
                                    true,
                                )
                                .disabled(busy || page >= pages)
                                .on_click(cx.listener(
                                    move |this, _, _, cx| this.load_comments(page + 1, cx),
                                )),
                            ),
                    )
                })
            })
    }
}
