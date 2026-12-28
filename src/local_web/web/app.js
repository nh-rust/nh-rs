'use strict';

const labels = {
  catalog: ['Каталог', 'Catalog'], bookmarks: ['Закладки', 'Bookmarks'], history: ['История', 'History'],
  appearance: ['Оформление', 'Appearance'], search: ['Поиск', 'Search'], query: ['Название, автор или тег', 'Title, artist or tag'],
  back: ['Назад', 'Back'], next: ['Далее', 'Next'], read: ['Читать', 'Read'], resume: ['Продолжить', 'Resume'],
  save: ['Добавить в закладки', 'Add bookmark'], remove: ['Убрать из закладок', 'Remove bookmark'],
  pages: ['Страниц', 'Pages'], go: ['Перейти', 'Go'], page: ['Страница', 'Page'], retry: ['Повторить', 'Retry'],
  empty: ['Здесь пока пусто.', 'Nothing here yet.'], loading: ['Загрузка…', 'Loading…'],
  error: ['Не удалось загрузить данные. Попробуйте ещё раз.', 'Could not load data. Try again.'],
  busy: ['Слишком много запросов. Повторите позже.', 'Too many requests. Try again shortly.'],
  paired: ['Подключение завершено или срок сессии истёк.', 'The session ended or expired.'],
  invalid: ['Ссылка недействительна, уже использована или истекла.', 'The link is invalid, already used, or expired.'],
  connect: ['Отсканируйте QR-код в настройках nh-rs на ПК или откройте полную одноразовую ссылку.', 'Scan the QR code in nh-rs Settings on your PC or open the full one-time link.'],
  warning: ['HTTP не шифрует трафик. Используйте только доверенную локальную сеть.', 'HTTP traffic is unencrypted. Use only a trusted local network.'],
  theme: ['Тема', 'Theme'], language: ['Язык', 'Language'], system: ['Системный', 'System'],
  dark: ['Тёмная', 'Dark'], light: ['Светлая', 'Light'], amoled: ['AMOLED', 'AMOLED'], sepia: ['Сепия', 'Sepia'],
  midnight: ['Полночь', 'Midnight'], sakura: ['Сакура', 'Sakura'], matcha: ['Матча', 'Matcha'],
  artist: ['Авторы', 'Artists'], group: ['Группы', 'Groups'], parody: ['Пародии', 'Parodies'],
  character: ['Персонажи', 'Characters'], tag: ['Теги', 'Tags'], category: ['Категории', 'Categories'],
};
const root = document.documentElement;
const content = document.getElementById('content');
const menu = document.getElementById('menu');
const message = document.getElementById('notice');
const colorNames = ['bg', 'surface', 'bar', 'border', 'fg', 'muted', 'accent', 'on-accent', 'reader', 'tint', 'error'];
const navigation = ['catalog', 'bookmarks', 'history', 'appearance'];

let preferences;
let csrf;
let activeView;
let cleanupReader;
let noticeTimer;
let progressWrites = Promise.resolve();

function text(key) {
  return labels[key]?.[root.lang === 'ru' ? 0 : 1] ?? key;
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

function notice(key) {
  clearTimeout(noticeTimer);
  message.textContent = text(key);
  message.hidden = false;
  noticeTimer = setTimeout(() => { message.hidden = true; }, 4000);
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
  for (const [index, name] of colorNames.entries()) {
    const color = next.colors[index];
    if (/^#[0-9a-f]{6}$/.test(color)) root.style.setProperty(`--${name}`, color);
  }
  root.style.colorScheme = next.light ? 'light' : 'dark';
  root.style.fontSize = `${next.scale}%`;
  root.classList.toggle('dense', next.catalog_dense);
}

function clearView() {
  cleanupReader?.();
  cleanupReader = undefined;
  activeView?.abort();
  content.className = '';
  content.replaceChildren();
}

function showPair(reason) {
  csrf = undefined;
  clearView();
  menu.hidden = true;
  const panel = element('section', undefined, 'panel');
  if (reason) panel.append(element('h1', text(reason)));
  panel.append(element('p', text('connect')), element('p', text('warning'), 'muted'));
  content.append(panel);
}

function route() {
  const hash = location.hash.slice(1);
  const [pathname, params] = hash.split('?', 2);
  const [name, id, page] = pathname.split('/');
  return { name, id, page: Number(page) || 1, params: new URLSearchParams(params) };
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
  if (destination) content.append(link(`← ${text('back')}`, destination));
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

function cards(rows) {
  if (!rows.length) return element('p', text('empty'), 'muted');
  const grid = element('div', undefined, 'grid');
  for (const card of rows) {
    const entry = link(undefined, `gallery/${card.id}`, 'card');
    entry.append(card.cover ? image(card.cover, '') : element('span', undefined, 'placeholder'), element('strong', card.title, 'card-title'));
    const count = card.last_page ? `${card.last_page} / ${card.pages}` : card.pages;
    entry.append(element('p', `${text('pages')}: ${count}`, 'muted'));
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
  content.append(cards(rows));
}

async function details(id, signal) {
  const gallery = await api(`gallery/${id}`, { signal });
  if (signal.aborted) return;
  heading(gallery.title, 'catalog');
  const panel = element('section', undefined, 'panel details');
  if (gallery.cover) panel.append(image(gallery.cover, ''));
  const info = element('div');
  info.append(element('p', `${text('pages')}: ${gallery.pages.length}`, 'muted'));
  const actions = element('div', undefined, 'row');
  if (gallery.pages.length) actions.append(link(text('read'), `reader/${id}/1`, 'button primary'));
  if (gallery.last_page > 0 && gallery.last_page <= gallery.pages.length) {
    actions.append(link(`${text('resume')} · ${gallery.last_page}`, `reader/${id}/${gallery.last_page}`));
  }
  let bookmarked = gallery.bookmarked;
  const bookmark = button(text(bookmarked ? 'remove' : 'save'), async () => {
    bookmark.disabled = true;
    try {
      await api(`bookmarks/${id}`, { body: { saved: !bookmarked } });
      bookmarked = !bookmarked;
      bookmark.textContent = text(bookmarked ? 'remove' : 'save');
    } catch (error) {
      report(error);
    } finally {
      bookmark.disabled = false;
    }
  });
  actions.append(bookmark);
  info.append(actions);
  const byKind = new Map();
  for (const tag of gallery.tags) {
    if (!byKind.has(tag.kind)) byKind.set(tag.kind, []);
    byKind.get(tag.kind).push(tag.name);
  }
  for (const [kind, names] of byKind) {
    const tags = element('div', undefined, 'tags');
    for (const name of names) tags.append(link(name, catalogLink(`${kind}:"${name.replaceAll('"', '')}"`, 1), 'button tag'));
    info.append(element('h2', text(kind)), tags);
  }
  panel.append(info);
  content.append(panel);
}

function serializeProgress(id, page) {
  if (!csrf) return;
  const session = csrf;
  progressWrites = progressWrites.then(async () => {
    if (csrf === session) await api(`history/${id}`, { body: { page }, keepalive: true });
  }).catch(report);
}

async function reader(id, initialPage, signal) {
  const gallery = await api(`gallery/${id}`, { signal });
  if (signal.aborted) return;
  heading(gallery.title, `gallery/${id}`);
  if (!gallery.pages.length) {
    content.append(element('p', text('empty')));
    return;
  }
  const single = preferences.reader_mode === 'page';
  content.className = single ? 'reader single' : 'reader';
  const controls = element('div', undefined, 'row reader-controls');
  const pages = element('div', undefined, 'pages');
  const count = gallery.pages.length;
  const bounded = value => Math.max(1, Math.min(count, Math.trunc(value) || 1));
  let current = bounded(initialPage);
  let savedPage;
  let pending;
  let target;
  const number = element('input');
  number.setAttribute('aria-label', text('page'));
  number.type = 'number';
  number.min = '1';
  number.max = `${count}`;
  const previous = button(`‹ ${text('back')}`, () => show(current - 1));
  const next = button(`${text('next')} ›`, () => show(current + 1));
  const pageForm = element('form', undefined, 'row reader-controls');
  pageForm.append(number, element('span', `/ ${count}`), element('button', text('go')));
  pageForm.addEventListener('submit', event => { event.preventDefault(); show(Number(number.value)); });
  controls.append(...(preferences.rtl && single ? [next, previous] : [previous, next]));
  content.append(controls, pageForm, pages);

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
    previous.disabled = current <= 1;
    next.disabled = current >= count;
    clearTimeout(pending);
    pending = setTimeout(flush, 850);
  }

  function pageFigure(page) {
    const [width, height] = gallery.pages[page - 1];
    const wrap = element('figure', undefined, preferences.tint ? 'page tinted' : 'page');
    const url = `/api/page/${id}/${page}`;
    const pic = image(url, `${text('page')} ${page}`);
    if (single) pic.loading = 'eager';
    pic.width = width || 800;
    pic.height = height || 1200;
    const retry = button(text('retry'), () => { retry.hidden = true; pic.hidden = false; pic.src = url; }, 'page-retry');
    retry.hidden = true;
    pic.addEventListener('error', () => { pic.hidden = true; retry.hidden = false; });
    wrap.dataset.page = page;
    wrap.append(pic, retry);
    return wrap;
  }

  const observer = single ? null : new IntersectionObserver(entries => {
    // Ignore intermediate pages while jumping to a specific page.
    if (target && !entries.some(entry => entry.isIntersecting && Number(entry.target.dataset.page) === target)) return;
    target = undefined;
    const visible = entries.filter(entry => entry.isIntersecting).sort((a, b) => b.intersectionRatio - a.intersectionRatio);
    if (visible.length) setPage(Number(visible[0].target.dataset.page));
  }, { rootMargin: `-${Math.round(innerHeight * .35)}px 0px -${Math.round(innerHeight * .45)}px 0px` });

  function show(value) {
    const page = bounded(value);
    if (single) {
      pages.replaceChildren(pageFigure(page));
      window.scrollTo(0, 0);
    } else {
      target = page;
      pages.children[page - 1]?.scrollIntoView();
    }
    setPage(page);
  }

  if (observer) {
    for (let page = 1; page <= count; page += 1) {
      const figure = pageFigure(page);
      pages.append(figure);
      observer.observe(figure);
    }
  }
  show(current);
  window.addEventListener('pagehide', flush);
  cleanupReader = () => {
    window.removeEventListener('pagehide', flush);
    observer?.disconnect();
    flush();
  };
}

function appearance() {
  heading(text('appearance'));
  const panel = element('section', undefined, 'panel preferences');
  const languages = { system: text('system'), russian: 'Русский', english: 'English' };
  const themes = Object.fromEntries(['dark', 'light', 'amoled', 'sepia', 'midnight', 'sakura', 'matcha'].map(key => [key, text(key)]));
  for (const [key, choices] of Object.entries({ theme: themes, language: languages })) {
    const label = element('label', text(key));
    const select = element('select');
    for (const [value, title] of Object.entries(choices)) {
      const option = element('option', title);
      option.value = value;
      select.append(option);
    }
    select.value = preferences[key];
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
  content.append(panel, element('p', text('warning'), 'muted'));
}

async function render() {
  if (!csrf) return;
  clearView();
  activeView = new AbortController();
  const { signal } = activeView;
  const { name, id, page, params } = route();
  menuFor(name || 'catalog');
  window.scrollTo(0, 0);
  const loading = element('p', text('loading'), 'muted');
  content.append(loading);
  try {
    await progressWrites;
    if (signal.aborted) return;
    if (navigation.includes(name) && name !== 'catalog') {
      if (name === 'appearance') appearance();
      else await saved(name, signal);
    } else if (/^[1-9]\d{0,19}$/.test(id ?? '') && ['gallery', 'reader'].includes(name)) {
      if (name === 'reader') await reader(id, page, signal);
      else await details(id, signal);
    } else {
      await catalog(params, signal);
    }
  } catch (error) {
    if (!signal.aborted && error.status !== 401) {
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
  root.lang = navigator.language?.toLowerCase().startsWith('ru') ? 'ru' : 'en';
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
    if ((before.locale !== preferences.locale || before.theme !== preferences.theme) && current === 'appearance') {
      await render();
    } else if (before.locale !== preferences.locale) {
      menuFor(current || 'catalog');
    }
  } catch (error) {
    if (error.status !== 401) showPair('paired');
  }
}, 4000);
start();
