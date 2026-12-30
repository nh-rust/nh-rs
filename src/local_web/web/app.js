'use strict';

const labels = {
  catalog: ['Каталог', 'Catalog'], bookmarks: ['Закладки', 'Bookmarks'], history: ['История', 'History'],
  gallery: ['О работе', 'Gallery details'],
  galleryLoading: ['Загрузка работы', 'Loading gallery'], galleryError: ['Ошибка загрузки работы', 'Could not load gallery'],
  reader: ['Ридер', 'Reader'], pageOf: ['Страница {page} из {total}', 'Page {page} of {total}'],
  settings: ['Настройки', 'Settings'], search: ['Поиск', 'Search'], query: ['Название, автор или тег', 'Title, artist or tag'],
  back: ['Назад', 'Back'], next: ['Далее', 'Next'], read: ['Читать', 'Read'], resume: ['Продолжить', 'Resume'],
  save: ['Добавить в закладки', 'Add bookmark'], remove: ['Убрать из закладок', 'Remove bookmark'],
  bookmark: ['Закладка', 'Bookmark'], pageShort: ['стр.', 'pp.'],
  favorite: ['Избранное nhentai', 'nhentai favorites'], favoriteAdd: ['В избранное nhentai', 'Add to nhentai favorites'],
  favoriteRemove: ['Убрать из избранного nhentai', 'Remove from nhentai favorites'],
  favoriteCheck: ['Проверить избранное nhentai', 'Check nhentai favorites'],
  pages: ['Страниц', 'Pages'], go: ['Перейти', 'Go'], page: ['Страница', 'Page'], retry: ['Повторить', 'Retry'],
  previews: ['Предпросмотр страниц', 'Page previews'], noImage: ['Изображение недоступно', 'Image unavailable'],
  comments: ['Комментарии', 'Comments'], noComments: ['Комментариев пока нет.', 'No comments yet.'],
  commentsSignIn: ['Для просмотра комментариев войдите в аккаунт на ПК.', 'Sign in on the PC to read comments.'],
  commentsError: ['Не удалось загрузить комментарии.', 'Could not load comments.'],
  readerMode: ['Режим чтения', 'Reading mode'], continuous: ['Вертикальная прокрутка', 'Vertical scrolling'],
  single: ['Постраничный', 'Single page'], edgeHint: ['Листайте касанием левого или правого края.', 'Tap the left or right edge to turn pages.'],
  readingFocus: ['Режим чтения', 'Reading focus'], exitReadingFocus: ['Выйти из режима чтения', 'Exit reading focus'],
  empty: ['Здесь пока пусто.', 'Nothing here yet.'], loading: ['Загрузка…', 'Loading…'],
  error: ['Не удалось загрузить данные. Попробуйте ещё раз.', 'Could not load data. Try again.'],
  busy: ['Слишком много запросов. Повторите позже.', 'Too many requests. Try again shortly.'],
  paired: ['Подключение завершено или срок сессии истёк.', 'The session ended or expired.'],
  invalid: ['Ссылка недействительна, уже использована или истекла.', 'The link is invalid, already used, or expired.'],
  connection: ['Подключение', 'Connection'],
  connect: ['Отсканируйте QR-код в настройках nh-rs на ПК или откройте полную одноразовую ссылку.', 'Scan the QR code in nh-rs Settings on your PC or open the full one-time link.'],
  warning: ['HTTP не шифрует трафик. Используйте только доверенную локальную сеть.', 'HTTP traffic is unencrypted. Use only a trusted local network.'],
  theme: ['Тема', 'Theme'], language: ['Язык', 'Language'], system: ['Системный', 'System'],
  dark: ['Тёмная', 'Dark'], light: ['Светлая', 'Light'], amoled: ['AMOLED', 'AMOLED'], sepia: ['Сепия', 'Sepia'],
  midnight: ['Полночь', 'Midnight'], sakura: ['Сакура', 'Sakura'], matcha: ['Матча', 'Matcha'],
  artist: ['Авторы', 'Artists'], group: ['Группы', 'Groups'], parody: ['Пародии', 'Parodies'],
  character: ['Персонажи', 'Characters'], tag: ['Теги', 'Tags'], category: ['Категория', 'Category'],
  languageTag: ['Язык', 'Language'],
};
const root = document.documentElement;
const header = document.querySelector('header');
const content = document.getElementById('content');
const menu = document.getElementById('menu');
const message = document.getElementById('notice');
const colorNames = ['bg', 'surface', 'bar', 'border', 'fg', 'muted', 'accent', 'on-accent', 'reader', 'tint', 'error', 'accent-hover'];
const navigation = ['catalog', 'bookmarks', 'history', 'settings'];
const readerModeKey = 'nh-rs.reader-mode';

let preferences;
let csrf;
let activeView;
let cleanupReader;
let readerSnapshot;
let webReaderMode;
let noticeKey;
let noticeTimer;
let progressWrites = Promise.resolve();
let bookmarkWrites = Promise.resolve();

function text(key) {
  return labels[key]?.[root.lang === 'ru' ? 0 : 1] ?? key;
}

function setTitle(position) {
  document.title = `nh-rs · ${position}`;
}

function element(tag, value, css) {
  const node = document.createElement(tag);
  if (value !== undefined) node.textContent = value;
  if (css) node.className = css;
  return node;
}

function link(label, destination, css = 'button') {
  const node = element('a', label, css);
  node.href = `#${destination}`;
  return node;
}

function button(label, action, css) {
  const node = element('button', label, css);
  node.type = 'button';
  node.addEventListener('click', action);
  return node;
}

function selectOption(choices, value) {
  const select = element('select');
  for (const [key, title] of Object.entries(choices)) {
    const option = element('option', title);
    option.value = key;
    select.append(option);
  }
  select.value = value;
  return select;
}

function readerModeSelect() {
  const select = selectOption({ page: text('single'), continuous: text('continuous') }, webReaderMode ?? preferences.reader_mode);
  select.addEventListener('change', () => {
    webReaderMode = select.value;
    try {
      localStorage.setItem(readerModeKey, webReaderMode);
    } catch {
      // Keep the selection for this tab when browser storage is unavailable.
    }
  });
  return select;
}

function notice(key) {
  clearTimeout(noticeTimer);
  noticeKey = key;
  message.textContent = text(key);
  message.hidden = false;
  noticeTimer = setTimeout(() => {
    noticeKey = undefined;
    message.hidden = true;
  }, 4000);
}

class RequestError extends Error {
  constructor(status) {
    super('Request failed');
    this.status = status;
  }
}

function report(error) {
  if (error.name !== 'AbortError' && error.status !== 401) notice(error.status === 429 ? 'busy' : 'error');
}

async function api(path, options = {}) {
  const { body, signal, pairing = false, keepalive = false } = options;
  const request = { credentials: 'same-origin', cache: 'no-store', redirect: 'error', signal, keepalive };
  if (body) {
    request.method = pairing ? 'POST' : 'PUT';
    request.headers = { 'Content-Type': 'application/json' };
    if (!pairing) request.headers['X-NH-CSRF'] = csrf;
    request.body = JSON.stringify(body);
  }
  const response = await fetch(`/api/${path}`, request);
  if (!response.ok) {
    if (response.status === 401 && !pairing) showPair('paired');
    throw new RequestError(response.status);
  }
  if (response.status !== 204) return response.json();
}

function applyTheme(next) {
  preferences = next;
  root.lang = next.locale;
  if (noticeKey) message.textContent = text(noticeKey);
  for (const [index, name] of colorNames.entries()) {
    const color = next.colors[index];
    if (/^#[0-9a-f]{6}$/.test(color)) root.style.setProperty(`--theme-${name}`, color);
  }
  root.style.setProperty('--theme-scheme', next.light ? 'light' : 'dark');
  root.style.fontSize = `${next.scale}%`;
  root.classList.toggle('dense', next.catalog_dense);
}

function clearView() {
  cleanupReader?.();
  cleanupReader = undefined;
  readerSnapshot = undefined;
  activeView?.abort();
  root.classList.remove('reading-focus');
  content.className = '';
  content.replaceChildren();
}

function showPair(reason) {
  csrf = undefined;
  clearView();
  menu.hidden = true;
  setTitle(text('connection'));
  const panel = element('section', undefined, 'panel');
  if (reason) panel.append(element('h1', text(reason)));
  panel.append(element('p', text('connect')), element('p', text('warning'), 'muted'));
  content.append(panel);
}

function route() {
  const hash = location.hash.slice(1);
  const [pathname, params] = hash.split('?', 2);
  const [name, id, page] = pathname.split('/');
  return { name: name === 'appearance' ? 'settings' : name, id, page: Number(page) || 1, params: new URLSearchParams(params) };
}

function catalogLink(query, page) {
  const params = new URLSearchParams({ page });
  if (query) params.set('q', query);
  return `catalog?${params}`;
}

function menuFor(active) {
  menu.hidden = false;
  menu.replaceChildren(...navigation.map(name => {
    const item = link(text(name), name, name === active ? 'button active' : 'button');
    if (name === active) item.setAttribute('aria-current', 'page');
    return item;
  }));
}

function heading(title, destination) {
  if (destination) content.append(link(`← ${text('back')}`, destination, 'button return-link'));
  content.append(element('h1', title));
}

function image(url, title) {
  const node = element('img');
  node.src = url;
  node.alt = title;
  node.loading = 'lazy';
  node.decoding = 'async';
  return node;
}

function previewImage(urls, css, eager = false) {
  const frame = element('div', undefined, css);
  const sources = urls.filter(Boolean);
  const preview = element('img');
  preview.alt = '';
  preview.decoding = 'async';
  preview.loading = eager ? 'eager' : 'lazy';
  preview.addEventListener('error', () => {
    const fallback = sources.shift();
    if (fallback) preview.src = fallback;
    else frame.replaceChildren(element('span', text('noImage'), 'image-unavailable muted'));
  });
  preview.src = sources.shift();
  frame.append(preview);
  return frame;
}

function bookmarkButton(card, onRemove, inDetails = false) {
  let saved = card.bookmarked;
  const control = button(undefined, async () => {
    control.disabled = true;
    try {
      await writeBookmark(card.id, !saved);
      saved = !saved;
      setState();
      if (!saved) onRemove?.();
    } catch (error) {
      report(error);
    } finally {
      control.disabled = false;
    }
  }, inDetails ? 'gallery-icon' : 'card-bookmark');
  function setState() {
    control.setAttribute('aria-pressed', saved);
    control.title = text(saved ? 'remove' : 'save');
  }
  control.setAttribute('aria-label', text('bookmark'));
  control.append(actionIcon(inDetails ? 'bookmark' : 'heart'));
  setState();
  return control;
}

function actionIcon(kind) {
  const ns = 'http://www.w3.org/2000/svg';
  const icon = document.createElementNS(ns, 'svg');
  icon.setAttribute('viewBox', '0 0 24 24');
  icon.setAttribute('aria-hidden', 'true');
  const path = document.createElementNS(ns, 'path');
  path.setAttribute('d', kind === 'bookmark' ? 'M6 3h12v18l-6-4-6 4z' : 'M12 21 3.6 12.5C-2 6 6 0 12 6.5 18 0 26 6 20.4 12.5Z');
  icon.append(path);
  return icon;
}

function writeBookmark(id, saved) {
  const session = csrf;
  const write = bookmarkWrites.then(() => {
    if (csrf !== session) throw new RequestError(401);
    return api(`bookmarks/${id}`, { body: { saved } });
  });
  bookmarkWrites = write.catch(() => {});
  return write;
}

function cards(rows, bookmarksOnly = false) {
  if (!rows.length) return element('p', text('empty'), 'muted');
  const grid = element('div', undefined, 'grid');
  for (const card of rows) {
    const entry = element('article', undefined, 'card');
    const gallery = link(undefined, `gallery/${card.id}`, 'card-main');
    gallery.title = card.title;
    const cover = previewImage([card.cover, `/api/cover/${card.id}`], 'card-cover');
    if (card.last_page) {
      const progress = element('progress', undefined, 'card-progress');
      progress.max = Math.max(1, card.pages);
      progress.value = card.last_page;
      progress.setAttribute('aria-label', text('page'));
      entry.append(progress);
    }
    gallery.append(cover, element('strong', card.title, 'card-title'));
    entry.append(gallery);
    if (card.artists?.length) {
      const [first, ...others] = card.artists;
      const authors = element('div', undefined, 'card-artists');
      authors.title = card.artists.join(', ');
      authors.append(link(first, tagLink('artist', first), 'card-artist'));
      if (others.length) {
        const more = root.lang === 'ru' ? `и ещё ${others.length}` : `and ${others.length} more`;
        authors.append(element('span', more, 'muted'));
      }
      entry.append(authors);
    }
    const count = card.last_page ? `${card.last_page} / ${card.pages}` : card.pages;
    entry.append(element('div', `${count} ${text('pageShort')}`, 'card-pages muted'));
    entry.append(bookmarkButton(card, bookmarksOnly ? () => {
      entry.remove();
      if (!grid.childElementCount) grid.replaceWith(cards([]));
    } : undefined));
    grid.append(entry);
  }
  return grid;
}

async function catalog(params, signal) {
  const q = params.get('q') ?? '';
  const page = Math.max(1, Number(params.get('page')) || 1);
  const list = await api(`catalog?${new URLSearchParams({ q, page })}`, { signal });
  if (signal.aborted) return;
  heading(text('catalog'));
  const form = element('form');
  const input = element('input');
  input.type = 'search';
  input.placeholder = text('query');
  input.setAttribute('aria-label', text('search'));
  input.maxLength = 200;
  input.value = q;
  const submit = element('button', text('search'), 'primary');
  form.append(input, submit);
  form.addEventListener('submit', event => {
    event.preventDefault();
    location.hash = catalogLink(input.value.trim(), 1);
  });
  content.append(form, cards(list.cards));
  const control = element('div', undefined, 'row pagination');
  if (page > 1) control.append(link(`‹ ${text('back')}`, catalogLink(q, page - 1)));
  control.append(element('span', `${page} / ${Math.max(list.pages, page)}`));
  if (page < list.pages) control.append(link(`${text('next')} ›`, catalogLink(q, page + 1)));
  content.append(control);
}

async function saved(name, signal) {
  const rows = await api(name, { signal });
  if (signal.aborted) return;
  heading(text(name));
  content.append(cards(rows, name === 'bookmarks'));
}

function tagLink(kind, name) {
  return catalogLink(`${kind}:"${name.replaceAll('"', '')}"`, 1);
}

async function details(id, signal) {
  const gallery = await api(`gallery/${id}`, { signal });
  if (signal.aborted) return;
  setTitle(gallery.title);
  heading(gallery.title, 'catalog');
  const cover = previewImage([gallery.cover], 'details-cover', true);
  if (gallery.pages.length) {
    const open = link(undefined, `reader/${id}/1`, 'details-cover-link');
    open.setAttribute('aria-label', `${text('read')}: ${text('page')} 1`);
    open.append(cover);
    content.append(open);
  } else {
    content.append(cover);
  }
  const info = element('section', undefined, 'panel gallery-info');
  info.append(element('p', `${text('pages')}: ${gallery.pages.length}`, 'muted'));
  const actions = element('div', undefined, 'row gallery-actions');
  if (gallery.pages.length) actions.append(link(text('read'), `reader/${id}/1`, 'button primary'));
  actions.append(bookmarkButton({ id, bookmarked: gallery.bookmarked }, undefined, true), favoriteButton(id, signal));
  info.append(actions);
  if (gallery.pages.length) addPagePreviews(actions, info, id, gallery.pages.length);
  if (gallery.last_page > 0 && gallery.last_page <= gallery.pages.length) {
    const resume = link(`${text('resume')} · ${gallery.last_page}`, `reader/${id}/${gallery.last_page}`, 'button gallery-resume');
    actions.append(resume);
  }
  for (const { kind, names } of gallery.tags) {
    const group = element('div', undefined, 'gallery-tag-group');
    const tags = element('div', undefined, 'tags');
    for (const name of names) tags.append(link(name, tagLink(kind, name), 'button tag'));
    group.append(element('h2', text(kind === 'language' ? 'languageTag' : kind)), tags);
    info.append(group);
  }
  content.append(info, galleryComments(id, signal));
}

function galleryComments(id, signal) {
  const panel = element('section', undefined, 'panel gallery-comments');
  const list = element('div', undefined, 'comments-list');
  const status = element('p', undefined, 'muted');
  status.setAttribute('role', 'status');
  const actions = element('div', undefined, 'row pagination');
  panel.append(element('h2', text('comments')), list, status, actions);

  async function load(page) {
    for (const control of actions.querySelectorAll('button')) control.disabled = true;
    status.textContent = text('loading');
    status.hidden = false;

    try {
      const result = await api(`gallery/${id}/comments?page=${page}`, { signal });
      if (signal.aborted) return;
      actions.replaceChildren();
      list.replaceChildren();
      if (result === null) {
        status.textContent = text('commentsSignIn');
        return;
      }

      for (const comment of result.comments) {
        const article = element('article', undefined, 'comment');
        const byline = element('div', undefined, 'row');
        byline.append(element('strong', comment.author));
        const date = new Date(comment.post_date * 1000);
        if (comment.post_date > 0 && Number.isFinite(date.getTime())) {
          const time = element('time', date.toLocaleString(root.lang), 'muted');
          time.dateTime = date.toISOString();
          byline.append(time);
        }
        article.append(byline, element('p', comment.body));
        list.append(article);
      }
      status.hidden = result.comments.length > 0;
      status.textContent = status.hidden ? '' : text('noComments');
      if (result.pages > 1 || page > 1) {
        const previous = button(`‹ ${text('back')}`, () => load(page - 1));
        const next = button(`${text('next')} ›`, () => load(page + 1));
        previous.disabled = page <= 1;
        next.disabled = page >= result.pages;
        actions.append(previous, element('span', `${Math.min(page, result.pages)} / ${result.pages}`), next);
      }
    } catch (error) {
      if (signal.aborted) return;
      status.textContent = text(error.status === 429 ? 'busy' : 'commentsError');
      actions.replaceChildren(button(text('retry'), () => load(page)));
    }
  }

  void load(1);
  return panel;
}

function favoriteButton(id, signal) {
  let saved;
  const control = button(undefined, () => update(true), 'gallery-icon');
  control.setAttribute('aria-label', text('favorite'));
  control.append(actionIcon('heart'));

  async function update(toggle) {
    control.disabled = true;
    try {
      const body = toggle && saved !== undefined ? { saved: !saved } : undefined;
      const state = await api(`favorites/${id}`, { body, signal });
      if (state === null) {
        control.hidden = true;
        return;
      }
      saved = state;
      control.setAttribute('aria-pressed', saved);
    } catch (error) {
      // A failed write can have reached the service. Recheck before toggling again.
      saved = undefined;
      control.removeAttribute('aria-pressed');
      if (toggle) report(error);
    } finally {
      control.disabled = false;
      control.title = text(saved === undefined ? 'favoriteCheck' : saved ? 'favoriteRemove' : 'favoriteAdd');
    }
  }
  update(false);
  return control;
}

function addPagePreviews(actions, info, id, count) {
  const grid = element('div', undefined, 'preview-grid');
  grid.id = 'gallery-page-previews';
  grid.hidden = true;
  const control = button(text('previews'), () => {
    grid.hidden = !grid.hidden;
    control.setAttribute('aria-expanded', !grid.hidden);
    if (grid.hidden || grid.childElementCount) return;
    for (let page = 1; page <= count; page += 1) {
      const entry = link(undefined, `reader/${id}/${page}`, 'preview-link');
      entry.append(previewImage([`/api/page-preview/${id}/${page}`], 'card-cover'));
      entry.append(element('span', `${text('page')} ${page}`));
      grid.append(entry);
    }
  }, 'page-preview-toggle');
  control.setAttribute('aria-expanded', 'false');
  control.setAttribute('aria-controls', grid.id);
  actions.append(control);
  info.append(grid);
}

function serializeProgress(id, page) {
  if (!csrf) return;
  const session = csrf;
  progressWrites = progressWrites.then(async () => {
    if (csrf === session) await api(`history/${id}`, { body: { page }, keepalive: true });
  }).catch(report);
}

async function reader(id, initialPage, signal, readingFocus) {
  const gallery = await api(`gallery/${id}`, { signal });
  if (signal.aborted) return;
  const toolbar = element('div', undefined, 'reader-top');
  toolbar.append(link(`← ${text('gallery')}`, `gallery/${id}`, 'button return-link'));
  content.append(toolbar, element('h1', gallery.title, 'reader-title'));
  if (!gallery.pages.length) {
    content.append(element('p', text('empty')));
    return;
  }
  content.className = 'reader';
  const focus = button(undefined, () => {
    const active = root.classList.toggle('reading-focus');
    updateFocus(active);
  }, 'reader-focus-toggle');
  function updateFocus(active) {
    focus.setAttribute('aria-pressed', active);
    focus.textContent = text(active ? 'exitReadingFocus' : 'readingFocus');
  }
  root.classList.toggle('reading-focus', readingFocus);
  updateFocus(readingFocus);
  toolbar.append(focus);
  const mode = readerModeSelect();
  let single = mode.value === 'page';
  const readingBody = element('div', undefined, 'reading-body');
  const pages = element('div', undefined, 'pages');
  const footer = element('div', undefined, 'reader-footer');
  const controls = element('div', undefined, 'row reader-controls');
  mode.setAttribute('aria-label', text('readerMode'));
  const edgeHint = element('p', text('edgeHint'), 'muted reader-hint');
  const count = gallery.pages.length;
  const bounded = value => Math.max(1, Math.min(count, Math.trunc(value) || 1));
  let current = bounded(initialPage);
  let savedPage;
  let pending;
  let scrollFrame;
  let alignFrame;
  let alignedScroll = window.scrollY;
  const number = element('input');
  number.setAttribute('aria-label', text('page'));
  number.type = 'number';
  number.min = '1';
  number.max = `${count}`;
  number.inputMode = 'numeric';
  const pageForm = element('form', undefined, 'row reader-controls');
  pageForm.append(number, element('span', `/ ${count}`), element('button', text('go')));
  pageForm.addEventListener('submit', event => { event.preventDefault(); show(Number(number.value)); });
  controls.append(mode, pageForm);
  footer.append(edgeHint, controls);
  readingBody.append(pages, footer);
  content.append(readingBody);

  function flush() {
    clearTimeout(pending);
    if (current !== savedPage) {
      savedPage = current;
      serializeProgress(id, current);
    }
  }

  function setPage(page) {
    current = page;
    number.value = `${current}`;
    setTitle(text('pageOf').replace('{page}', current).replace('{total}', count));
    clearTimeout(pending);
    pending = setTimeout(flush, 850);
  }

  function pageFigure(page) {
    const [width, height] = gallery.pages[page - 1];
    const wrap = element('figure', undefined, 'page');
    const picture = element('div', undefined, preferences.tint ? 'page-image tinted' : 'page-image');
    const url = `/api/page/${id}/${page}`;
    const pic = image(url, `${text('page')} ${page}`);
    if (single) pic.loading = 'eager';
    pic.width = width || 800;
    pic.height = height || 1200;
    const retry = button(text('retry'), () => { retry.hidden = true; picture.hidden = false; pic.src = url; }, 'page-retry');
    retry.hidden = true;
    pic.addEventListener('error', () => { picture.hidden = true; retry.hidden = false; });
    wrap.dataset.page = page;
    picture.append(pic);
    wrap.append(picture, retry);
    return wrap;
  }

  function show(value, align = true) {
    const page = bounded(value);
    if (single) pages.replaceChildren(pageFigure(page));
    setPage(page);
    cancelAnimationFrame(alignFrame);
    if (!align) return;
    const figure = single ? pages.firstElementChild : pages.children[page - 1];
    alignFrame = requestAnimationFrame(() => {
      const headerBottom = header.getBoundingClientRect().bottom;
      readingBody.style.setProperty('--reader-header', `${headerBottom}px`);
      const top = window.scrollY + figure.getBoundingClientRect().top - headerBottom;
      if (!single && page === count) {
        const available = readingBody.getBoundingClientRect().bottom - figure.getBoundingClientRect().top;
        const tail = parseFloat(readingBody.style.paddingBottom) || 0;
        readingBody.style.paddingBottom = `${Math.max(0, innerHeight - headerBottom - available + tail)}px`;
      }
      window.scrollTo({ top, behavior: 'instant' });
      alignedScroll = window.scrollY;
    });
  }

  function renderMode(align = true) {
    content.classList.toggle('single', single);
    readingBody.style.removeProperty('padding-bottom');
    edgeHint.hidden = !single;
    if (!single) {
      pages.replaceChildren();
      for (let page = 1; page <= count; page += 1) {
        pages.append(pageFigure(page));
      }
    }
    show(current, align);
  }

  function turn(side) {
    const step = preferences.rtl ? -side : side;
    const destination = current + step;
    if (destination > count) {
      flush();
      location.replace(`#gallery/${id}`);
    } else if (destination >= 1) show(destination);
  }

  mode.addEventListener('change', () => {
    single = mode.value === 'page';
    renderMode();
  });
  pages.addEventListener('click', event => {
    if (!single || event.target.closest('button') || (window.visualViewport?.scale ?? 1) > 1) return;
    const edge = root.clientWidth * .22;
    if (event.clientX < edge) turn(-1);
    else if (event.clientX > root.clientWidth - edge) turn(1);
  });
  window.addEventListener('keydown', event => {
    if (event.key === 'Escape' && root.classList.contains('reading-focus')) {
      focus.click();
      return;
    }
    if (!single || event.target.closest?.('a, button, input, select') || event.altKey || event.metaKey || event.ctrlKey) return;
    if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return;
    event.preventDefault();
    turn(event.key === 'ArrowLeft' ? -1 : 1);
  }, { signal });
  window.addEventListener('scroll', () => {
    if (single || scrollFrame !== undefined) return;
    scrollFrame = requestAnimationFrame(() => {
      scrollFrame = undefined;
      if (single || signal.aborted || window.scrollY === alignedScroll) return;
      alignedScroll = undefined;
      const visible = document.elementFromPoint(root.clientWidth / 2, innerHeight / 2)?.closest('.page');
      if (visible && Number(visible.dataset.page) !== current) setPage(Number(visible.dataset.page));
    });
  }, { signal, passive: true });

  renderMode(current > 1);
  readerSnapshot = () => ({ page: current, focus: root.classList.contains('reading-focus') });
  window.addEventListener('pagehide', flush);
  cleanupReader = () => {
    window.removeEventListener('pagehide', flush);
    cancelAnimationFrame(scrollFrame);
    cancelAnimationFrame(alignFrame);
    flush();
  };
}

function settings() {
  heading(text('settings'));
  const panel = element('section', undefined, 'panel preferences');
  const languages = { system: text('system'), russian: 'Русский', english: 'English' };
  const themes = Object.fromEntries(['dark', 'light', 'amoled', 'sepia', 'midnight', 'sakura', 'matcha'].map(key => [key, text(key)]));
  for (const [key, choices] of Object.entries({ theme: themes, language: languages })) {
    const title = text(key);
    const label = element('label', title);
    const select = selectOption(choices, preferences[key]);
    select.setAttribute('aria-label', title);
    select.addEventListener('change', async () => {
      select.disabled = true;
      try {
        await api('appearance', { body: { [key]: select.value } });
        await refreshSession();
        await render();
      } catch (error) {
        select.value = preferences[key];
        report(error);
      } finally {
        select.disabled = false;
      }
    });
    label.append(select);
    panel.append(label);
  }
  const readerModeLabel = text('readerMode');
  const readerMode = element('label', readerModeLabel);
  const mode = readerModeSelect();
  mode.setAttribute('aria-label', readerModeLabel);
  readerMode.append(mode);
  panel.append(readerMode);
  content.append(panel, element('p', text('warning'), 'muted'));
}

async function render({ savedReader, searchDraft } = {}) {
  if (!csrf) return;
  clearView();
  activeView = new AbortController();
  const { signal } = activeView;
  const { name: requested, id, page, params } = route();
  const galleryView = ['gallery', 'reader'].includes(requested) && /^[1-9]\d{0,19}$/.test(id ?? '');
  const name = navigation.includes(requested) || galleryView ? requested : 'catalog';
  const position = name === 'catalog' && params.get('q')?.trim() ? 'search' : name;
  setTitle(text(name === 'gallery' ? 'galleryLoading' : position));
  menuFor(name);
  window.scrollTo(0, 0);
  const loading = element('p', text('loading'), 'muted');
  content.append(loading);
  try {
    await Promise.all([progressWrites, bookmarkWrites]);
    if (signal.aborted) return;
    if (navigation.includes(name) && name !== 'catalog') {
      if (name === 'settings') settings();
      else await saved(name, signal);
    } else if (galleryView) {
      if (name === 'reader') await reader(id, savedReader?.page ?? page, signal, savedReader?.focus ?? false);
      else await details(id, signal);
    } else {
      await catalog(params, signal);
      const input = content.querySelector('input[type="search"]');
      if (!signal.aborted && input && searchDraft) {
        input.value = searchDraft.value;
        if (searchDraft.focused) input.focus();
      }
    }
  } catch (error) {
    if (!signal.aborted && error.status !== 401) {
      if (name === 'gallery') setTitle(text('galleryError'));
      const reason = error.status === 429 ? 'busy' : 'error';
      content.append(element('p', text(reason)), button(text('retry'), render));
    }
  } finally {
    loading.remove();
  }
}

async function refreshSession() {
  const session = await api('session');
  csrf = session.csrf;
  applyTheme(session.preferences);
}

async function start() {
  root.lang = /^ru(?:-|$)/i.test(navigator.language) ? 'ru' : 'en';
  setTitle(text('connection'));
  try {
    const storedMode = localStorage.getItem(readerModeKey);
    if (storedMode === 'page' || storedMode === 'continuous') webReaderMode = storedMode;
  } catch {
    // The desktop setting is used until a mode is selected in this tab.
  }
  let pairing = location.hash.slice(1);
  if (/^[A-Za-z0-9_-]{43}$/.test(pairing)) {
    history.replaceState(null, '', location.pathname);
    try {
      await api('pair', { pairing: true, body: { token: pairing } });
    } catch (error) {
      showPair(error.status === 401 ? 'invalid' : error.status === 429 ? 'busy' : 'error');
      return;
    } finally {
      pairing = undefined;
    }
  }
  try {
    await refreshSession();
    await render();
  } catch (error) {
    showPair(error.status === 401 ? undefined : 'error');
  }
}

window.addEventListener('hashchange', render);
// This check doesn't extend the server-side idle lifetime.
setInterval(async () => {
  if (!csrf || document.hidden) return;
  const before = preferences;
  try {
    await refreshSession();
    const current = route().name;
    const modeChanged = webReaderMode === undefined && before.reader_mode !== preferences.reader_mode;
    if (before.locale !== preferences.locale) {
      const input = content.querySelector('input[type="search"]');
      const searchDraft = input && { value: input.value, focused: document.activeElement === input };
      await render({ savedReader: readerSnapshot?.(), searchDraft });
    } else if ((before.theme !== preferences.theme || modeChanged) && current === 'settings') {
      await render();
    }
  } catch (error) {
    if (error.status !== 401) showPair('paired');
  }
}, 4000);
start();
