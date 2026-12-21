//! Ленивые превью с общим загрузчиком изображений. Результаты GPUI живут
//! в пределах экрана, оригиналы страниц в этот список не загружаются.

use std::cell::RefCell;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;

use gpui::*;

use crate::api::ApiHandle;
use crate::images::ImageLoaderHandle;
use crate::ui::theme::current_palette;

#[derive(Clone, Hash, PartialEq, Eq)]
enum PreviewKey {
    Path(String),
    Gallery(u64),
}

#[derive(Clone)]
struct HistoryLookup {
    api: ApiHandle,
    gate: Arc<tokio::sync::Semaphore>,
}

#[derive(Clone)]
struct PreviewSource {
    loader: ImageLoaderHandle,
    key: PreviewKey,
    lookup: Option<HistoryLookup>,
    scope: EntityId,
}

impl Hash for PreviewSource {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.scope.hash(state);
        self.key.hash(state);
    }
}

struct PreviewAsset;

impl Asset for PreviewAsset {
    type Source = PreviewSource;
    type Output = Option<Arc<RenderImage>>;

    fn load(
        source: Self::Source,
        _: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        async_compat::Compat::new(async move {
            let path = match source.key {
                PreviewKey::Path(path) => path,
                PreviewKey::Gallery(id) => {
                    let lookup = source.lookup?;
                    let _permit = lookup.gate.acquire().await.ok()?;
                    lookup
                        .api
                        .gallery(id)
                        .await
                        .ok()?
                        .preview_path()?
                        .to_owned()
                }
            };
            source
                .loader
                .load_preview(&path)
                .await
                .ok()
                .map(|image| image.image.clone())
        })
    }
}

pub(super) struct Previews {
    loader: ImageLoaderHandle,
    scope: EntityId,
    requested: Rc<RefCell<HashSet<PreviewKey>>>,
    lookup: Option<HistoryLookup>,
}

impl Previews {
    pub(super) fn new<T: 'static>(loader: ImageLoaderHandle, cx: &Context<T>) -> Self {
        let scope = cx.entity_id();
        let requested = Rc::new(RefCell::new(HashSet::new()));
        let cleanup = requested.clone();
        let loader_for_cleanup = loader.clone();
        cx.on_release(move |_, cx| {
            Self::remove_assets(&loader_for_cleanup, scope, &mut cleanup.borrow_mut(), cx);
        })
        .detach();
        Self {
            loader,
            scope,
            requested,
            lookup: None,
        }
    }

    pub(super) fn with_history_lookup(mut self, api: ApiHandle) -> Self {
        self.lookup = Some(HistoryLookup {
            api,
            gate: Arc::new(tokio::sync::Semaphore::new(1)),
        });
        self
    }

    pub(super) fn clear(&self, cx: &mut App) {
        Self::remove_assets(
            &self.loader,
            self.scope,
            &mut self.requested.borrow_mut(),
            cx,
        );
    }

    fn remove_assets(
        loader: &ImageLoaderHandle,
        scope: EntityId,
        requested: &mut HashSet<PreviewKey>,
        cx: &mut App,
    ) {
        for key in requested.drain() {
            cx.remove_asset::<PreviewAsset>(&PreviewSource {
                loader: loader.clone(),
                key,
                lookup: None,
                scope,
            });
        }
    }

    pub(super) fn render(
        &self,
        path: Option<&str>,
        width: Pixels,
        height: Pixels,
        cx: &App,
    ) -> Div {
        let key = path
            .filter(|path| !path.is_empty())
            .map(|path| PreviewKey::Path(path.to_owned()));
        self.render_key(key, width, height, cx)
    }

    pub(super) fn render_history(
        &self,
        id: u64,
        path: Option<&str>,
        width: Pixels,
        height: Pixels,
        cx: &App,
    ) -> Div {
        let key = path
            .filter(|path| !path.is_empty())
            .map_or(PreviewKey::Gallery(id), |path| {
                PreviewKey::Path(path.to_owned())
            });
        self.render_key(Some(key), width, height, cx)
    }

    fn render_key(&self, key: Option<PreviewKey>, width: Pixels, height: Pixels, cx: &App) -> Div {
        let palette = current_palette(cx);
        let mut frame = div()
            .w(width)
            .h(height)
            .flex_shrink_0()
            .rounded_sm()
            .overflow_hidden()
            .bg(palette.surface);
        if let Some(key) = key {
            let source = PreviewSource {
                loader: self.loader.clone(),
                key,
                lookup: self.lookup.clone(),
                scope: self.scope,
            };
            let requested = self.requested.clone();
            frame = frame.child(
                canvas(
                    move |bounds, window, cx| {
                        if !window.content_mask().bounds.intersects(&bounds) {
                            return None;
                        }
                        requested.borrow_mut().insert(source.key.clone());
                        window.use_asset::<PreviewAsset>(&source, cx).flatten()
                    },
                    |bounds, image, window, _| {
                        if let Some(image) = image {
                            let fitted = ObjectFit::Contain.get_bounds(bounds, image.size(0));
                            let _ = window.paint_image(
                                bounds,
                                fitted,
                                Corners::default(),
                                image,
                                0,
                                false,
                            );
                        }
                    },
                )
                .size_full(),
            );
        }
        frame
    }
}
