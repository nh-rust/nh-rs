//! Профиль текущего аккаунта и карточки авторов комментариев.

use crate::ui::i18n::tr_format;
use crate::ui::i18n::{tr, tr_static};
use gpui::prelude::*;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{Disableable as _, IconName, h_flex, v_flex};
use secrecy::SecretString;
use std::sync::{Arc, LazyLock};

use crate::api::{ApiError, ApiHandle, models::PublicProfile};
use crate::ui::theme::current_palette;

const ACCOUNT_SETTINGS: &str = "https://nhentai.net/user/settings";
static DEFAULT_AVATAR: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../../assets/logo.png").to_vec(),
    ))
});

/// Карточка своего аккаунта или автора комментария.
pub(crate) struct ProfileView {
    network: crate::network::Network,
    account: Option<(ApiHandle, SecretString)>,
    profile: Option<PublicProfile>,
    error: Option<ApiError>,
    avatar: Option<Arc<RenderImage>>,
    task: Option<Task<()>>,
}

fn profile_url(profile: &PublicProfile) -> reqwest::Url {
    let mut url = reqwest::Url::parse("https://nhentai.net/users/").expect("valid URL");
    url.path_segments_mut()
        .expect("hierarchical URL")
        .pop_if_empty()
        .push(&profile.id.to_string())
        .push(&profile.slug);
    url
}

fn avatar_url(path: &str) -> Option<reqwest::Url> {
    let path = path.trim();
    if path.is_empty() {
        return None;
    }
    let url = reqwest::Url::parse("https://i.nhentai.net/")
        .ok()?
        .join(path)
        .ok()?;
    let host = url.host_str()?;
    (url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && (host == "nhentai.net" || host.ends_with(".nhentai.net"))
        && url.path() != "/avatars/yomi.png")
        .then_some(url)
}

async fn load_avatar(
    url: reqwest::Url,
    network: crate::network::Network,
) -> Option<Arc<RenderImage>> {
    let client = network
        .builder()
        .ok()?
        .timeout(std::time::Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() < 5 && avatar_url(attempt.url().as_str()).is_some() {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .ok()?;
    let mut response = client.get(url).send().await.ok()?.error_for_status().ok()?;
    avatar_url(response.url().as_str())?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if bytes.len() + chunk.len() > 2 * 1024 * 1024 {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    reader.limits(limits);
    let mut rgba = reader.decode().ok()?.thumbnail(128, 128).into_rgba8();
    for pixel in rgba.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(rgba)])))
}

impl ProfileView {
    /// Загружает свой профиль; API-ключ позволяет обновлять данные с сервера.
    pub(crate) fn own(
        api: ApiHandle,
        key: SecretString,
        network: crate::network::Network,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self::empty(network);
        view.account = Some((api, key));
        view.refresh(cx);
        view
    }

    /// Загружает общедоступную карточку автора комментария.
    pub(crate) fn author(
        api: ApiHandle,
        key: &SecretString,
        user: (u64, &str),
        network: crate::network::Network,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self::empty(network);
        view.load(api.profile(key, Some(user)), cx);
        view
    }

    fn empty(network: crate::network::Network) -> Self {
        Self {
            network,
            account: None,
            profile: None,
            error: None,
            avatar: None,
            task: None,
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.task.is_none()
            && let Some((api, key)) = &self.account
        {
            self.load(api.profile(key, None), cx);
        }
    }

    fn load(&mut self, request: crate::api::AccountFuture<PublicProfile>, cx: &mut Context<Self>) {
        self.error = None;
        let network = self.network.clone();
        self.task = Some(cx.spawn(async move |this: WeakEntity<Self>, cx| {
            let result = request.await;
            let url = this.update(cx, |view, cx| {
                let url = match result {
                    Ok(profile) => {
                        let url = avatar_url(&profile.avatar_url);
                        if view
                            .profile
                            .as_ref()
                            .is_some_and(|old| old.avatar_url != profile.avatar_url)
                        {
                            view.avatar = None;
                        }
                        view.profile = Some(profile);
                        url
                    }
                    Err(error) => {
                        view.error = Some(error);
                        None
                    }
                };
                if url.is_none() {
                    view.task = None;
                }
                cx.notify();
                url
            });
            if let Ok(Some(url)) = url {
                let image = cx
                    .background_executor()
                    .spawn(async_compat::Compat::new(load_avatar(url, network)))
                    .await;
                let _ = this.update(cx, |view, cx| {
                    view.avatar = image;
                    view.task = None;
                    cx.notify();
                });
            }
        }));
        cx.notify();
    }
}

impl Render for ProfileView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = current_palette(cx);
        let card = v_flex()
            .w_full()
            .gap_2()
            .p_3()
            .rounded_lg()
            .bg(palette.surface);
        let own = self.account.is_some();
        let busy = self.task.is_some();
        let card = card
            .when_some(self.error.as_ref(), |el, error| {
                el.child(div().text_color(palette.error).child(error.user_message()))
            })
            .when(busy && self.profile.is_none(), |el| {
                el.child(tr("Загрузка профиля…"))
            })
            .when_some(self.profile.as_ref(), |el, profile| {
                let avatar = self
                    .avatar
                    .clone()
                    .map(ImageSource::from)
                    .or_else(|| own.then(|| ImageSource::from(Arc::clone(&DEFAULT_AVATAR))));
                el.when_some(avatar, |el, avatar| {
                    el.child(
                        img(avatar)
                            .size_12()
                            .rounded_md()
                            .object_fit(ObjectFit::Contain),
                    )
                })
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(profile.username.clone()),
                )
                .when(own || !profile.about.is_empty(), |el| {
                    el.child(div().text_sm().whitespace_normal().child(if own {
                        tr_format!("О себе: {}", "About: {}", field_value(&profile.about))
                    } else {
                        profile.about.clone()
                    }))
                })
                .when(own || !profile.favorite_tags.is_empty(), |el| {
                    el.child(div().text_sm().whitespace_normal().child(tr_format!(
                        "Любимые теги: {}",
                        "Favorite tags: {}",
                        field_value(&profile.favorite_tags)
                    )))
                })
                .child(
                    Button::new("open-nhentai-profile")
                        .link()
                        .label(tr("Профиль на nhentai"))
                        .on_click({
                            let url = profile_url(profile);
                            move |_, _, cx| cx.open_url(url.as_str())
                        }),
                )
            });
        if !own {
            return card;
        }
        v_flex().w_full().max_w(rems(44.)).p_4().gap_3()
            .child(div().text_2xl().font_weight(FontWeight::BOLD).child(tr("Профиль")))
            .child(card)
            .child(h_flex().gap_2().flex_wrap().child(
                Button::new("profile-refresh").label(tr_static(if busy { "Загрузка…" } else { "Обновить профиль" }))
                    .disabled(busy).on_click(cx.listener(|view, _, _, cx| view.refresh(cx)))
            ).child(
                Button::new("profile-account-settings").icon(IconName::ExternalLink).label(tr("Изменить профиль на nhentai"))
                    .on_click(|_, _, cx| cx.open_url(ACCOUNT_SETTINGS))
            ))
            .child(div().text_sm().text_color(palette.text_secondary).whitespace_normal()
                .child(tr("В настройках nhentai можно загрузить аватар, изменить имя, описание и любимые теги, а также сменить пароль. После сохранения нажмите «Обновить профиль».")))
    }
}

fn field_value(value: &str) -> &str {
    if value.trim().is_empty() {
        tr_static("Не указано")
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::{PublicProfile, avatar_url, profile_url};

    #[test]
    fn public_profile_link_uses_id_and_slug() {
        let profile = PublicProfile {
            id: 7186444,
            username: "Display name".into(),
            slug: "diasvixub".into(),
            avatar_url: String::new(),
            about: String::new(),
            favorite_tags: String::new(),
        };
        assert_eq!(
            profile_url(&profile).as_str(),
            "https://nhentai.net/users/7186444/diasvixub"
        );
    }

    #[test]
    fn only_custom_avatars_are_loaded_from_the_cdn() {
        assert!(avatar_url("").is_none());
        assert!(avatar_url("avatars/yomi.png").is_none());
        assert!(avatar_url("https://i1.nhentai.net/avatars/yomi.png?v=1").is_none());
        assert_eq!(
            avatar_url("avatars/123.png?_=updated").unwrap().as_str(),
            "https://i.nhentai.net/avatars/123.png?_=updated"
        );
        assert!(avatar_url("https://example.org/avatars/123.png").is_none());
    }
}
