const paths = {
  grid:'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z',
  heart:'M12 21 3.6 12.5C-2 6 6 0 12 6.5 18 0 26 6 20.4 12.5Z',
  clock:'M3 11a9 9 0 1 1 2 7M3 5v6h6M12 7v6l4 2',
  bell:'M4 17h16l-2-4V9A6 6 0 0 0 6 9v4zM10 20q2 3 4 0',
  tag:'M3 3h9l10 10-9 9L3 12ZM8 7a1 1 0 1 0 .01 0',
  book:'M12 6Q7 3 2 5v14q5-2 10 1 5-3 10-1V5q-5-2-10 1v14',
  search:'M17 10a7 7 0 1 1-14 0 7 7 0 0 1 14 0M15 15l6 6',
  filter:'M3 7h4m6 0h8M3 17h9m6 0h3M13 7a3 3 0 1 1-6 0 3 3 0 0 1 6 0M18 17a3 3 0 1 1-6 0 3 3 0 0 1 6 0',
  down:'M6 9l6 6 6-6', right:'M9 5l7 7-7 7', left:'M15 5l-7 7 7 7',close:'M5 5l14 14M19 5 5 19',
  dl:'M12 3v12m-5-5 5 5 5-5M3 15v5h18v-5', more:'M5 12h.1M12 12h.1M19 12h.1',
  gear:'M10 2h4l1 3 3-1 3 4-2 2v4l2 2-3 4-3-1-1 3h-4l-1-3-3 1-3-4 2-2v-4L3 8l3-4 3 1zM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0',
  sort:'M4 5h12M4 11h8M4 17h5M18 9v12l-3-3m3 3 3-3',
  expand:'M3 9V3h6M15 3h6v6M21 15v6h-6M9 21H3v-6',
  list:'M3 5h2m4 0h12M3 12h2m4 0h12M3 19h2m4 0h12',
};
const ico = name => `<svg class="ico" aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="${name==='more'?3.6:1.8}"><path d="${paths[name]}"/></svg>`;
const btn = (act,label,icon='',cls='') => `<button data-act="${act}" class="${cls}" title="${label}" aria-label="${label}">${icon?ico(icon):''}<span>${label}</span></button>`;
const only = (act,label,icon,cls='')=>btn(act,label,icon,'only '+cls);
const $ = sel=>document.querySelector(sel);
const themes = ['Полка','Витрина','Студия'];
const sections = ['Каталог','Избранное','История','Подписки','Теги'];
const icons = ['grid','heart','clock','bell','tag'];
const books = ['Станция в снегу','Море в августе','Врата заката','Ночной экспресс','Сны о воде','Время сакуры','Лунная тень','Эхо тишины','Голос леса','Токио, 02:17','Северный ветер','После дождя'];
const authors = ['Юки Мори','Аки Сора','Рэн Такахаси','Кэй Ито','Хару Кодзима','Мио Араи'];
const tags = ['Драма','Романтика','Фэнтези','Фантастика','Мистика','Повседневность'];
const ids = books.map((_,i)=>i);
const pages = [48,64,32,54,28,42,72,36,60,24,52,44];
const progress = new Map([[0,18],[4,12],[2,9],[6,61],[10,17],[8,32],[3,51],[1,10],[9,11],[5,21],[11,12]]);
const saved = new Set([1,4,6,9]);
const imageCache = new Map();
function image(i,wide=false,panel=false){
  const key = `${i}/${wide}/${panel}`;
  if (!imageCache.has(key)) imageCache.set(key,URL.createObjectURL(new Blob([art(i,wide,panel)],{type:'image/svg+xml'})));
  return `<img alt="" draggable="false" src="${imageCache.get(key)}">`;
}
const narrow = matchMedia('(max-width: 920px)');
let theme = ['1','2','3'].indexOf(location.hash.slice(1))+1 || 1;
let section=0, selected=0, recent=0, detail=false, reader=false, query='', sort=0, page=18, rtl=false, strip=false, dense=false, scroll=0;
const meter = i=>`<div class="meter"><b style="width:${100*progress.get(i)/pages[i]}%"></b></div>`;
const logo=`<button class="logo" data-act="nav:0" title="На главную" aria-label="На главную"><svg viewBox="0 0 36 36" width="34" height="34" fill="currentColor"><path d="M2 9 16 3v24L2 33zM20 3l14 6v24l-14-6z"/><path d="M9 6v24M27 6v24" stroke="var(--bg)" stroke-width="2.3"/></svg><span>nh-rs</span></button>`;
function nav(){
  const items=sections.map((s,i)=>btn(`nav:${i}`,s,icons[i],section===i?'active':'')).join('');
  const settings=btn('prefs','Настройки','gear','prefs');
  const last=`<button class="last" data-act="resume" title="Продолжить чтение">${image(recent)}<span><small>Продолжить</small><strong>${books[recent]}</strong>${meter(recent)}</span>${ico('right')}</button>`;
  return `<nav>${logo}<div class="links">${items}</div>${theme===1?last:''}${settings}</nav>`;
}
function searchBar(){
  return `<div class="tools"><label class="search">${ico('search')}<input type="search" placeholder="Название, автор или тег" aria-label="Поиск"><kbd>/</kbd></label>${btn('filters','Фильтры','filter','filters')}${only('more','Ещё','more')}</div>`;
}
function hero(){
  return `<section class="hero">${image(recent,true)}<div><small>${ico('book')} Продолжить чтение</small><h1>${books[recent]}</h1><p>${authors[recent%6]}　·　Стр. ${progress.get(recent)} из ${pages[recent]}</p>${btn('resume','Продолжить','right','primary')}</div></section>`;
}
function card(i){
  const history=section===2;
  const sub=history?`${progress.get(i)} / ${pages[i]} стр.`:`${authors[i%6]} · ${pages[i]} стр.`;
  return `<article class="${theme===3&&selected===i?'chosen':''}"><button class="card" title="${books[i]} · ${sub}" data-act="open:${i}"><div class="cover">${image(i)}${history?meter(i):''}</div><strong>${books[i]}</strong><small>${sub}</small>${history?`<small>${i===recent?'Сегодня':'Вчера'}</small>`:''}</button>${only('save:'+i,saved.has(i)?'Убрать из избранного':'В избранное','heart',`fav ${saved.has(i)?'on':''}`)}</article>`;
}
function matches(){
  let list=[ids,[...saved],[...progress.keys()],[0,1,6,7],ids][section];
  list=list.filter(i=>[books[i],authors[i%6],tags[i%6]].some(x=>x.toLowerCase().includes(query.toLowerCase().trim())));
  if(sort===1) list.sort((a,b)=>books[a].localeCompare(books[b],'ru'));
  if(sort===2) list.sort((a,b)=>pages[a]-pages[b]);
  return list;
}
function catalog(){
  const list=matches();
  const title=query?'Результаты поиска':theme===2&&!section?'Новые работы':sections[section];
  const featured=theme===2&&!section&&!query;
  const heading=`<div class="heading"><h1>${title}</h1><small>${list.length}</small>${btn('sort',['По умолчанию','По названию','По объёму'][sort],'sort','sort')}${only('density',dense?'Крупнее':'Компактнее','grid',dense?'active':'')}</div>`;
  const shortcuts=section===4?tags:section===3?authors.slice(0,2):[];
  return `${featured?hero():''}${heading}<div class="pills">${shortcuts.map(s=>btn('find:'+s,s)).join('')}</div>
    <section class="grid ${section===2?'history':''} ${dense?'dense':''}">${list.map(card).join('')}</section>
    ${list.length?'':`<div class="empty">${query?'Ничего не найдено':'Здесь пока пусто'}${btn(query?'find:':'nav:0',query?'Сбросить поиск':'В каталог','left')}</div>`}`;
}
function sheet(n){
  const seq = [[1,0,2],[6,3,0],[2,0,1],[0,1,3]][n%4];
  return `<div class="sheet p${n%2}">${seq.map(j=>`<div>${image(j,false,true)}</div>`).join('')}<small>${n}</small></div>`;
}
function details(side=false){
  const i=selected, p=progress.get(i), start=Math.max(1,(p||1)-1);
  return `<section class="details ${side?'inspector':''}">
    ${side?'':btn('back',sections[section],'left','back')}
    <div class="intro"><div class="poster">${image(i)}</div><div class="meta">
    <h1>${books[i]}</h1><p>${authors[i%6]}　·　${pages[i]} стр.</p>
    <div class="pills">${btn('find:'+tags[i%6],tags[i%6])}${btn('find:'+authors[i%6],authors[i%6])}</div>
    ${p?meter(i):''}<div class="actions">${btn('read:'+(p||1),p?`Со стр. ${p}`:'Читать','book','primary')}${only('save:'+i,saved.has(i)?'Убрать из избранного':'В избранное','heart',saved.has(i)?'on':'')}${only('export','Скачать','dl')}</div>
    ${p?btn('read:1','Читать сначала','','restart'):''}</div></div>
    <h3>Страницы</h3><div class="thumbs">${Array.from({length:side?6:12},(_,k)=>{
      const n= Math.min(start,pages[i]-(side?5:11))+k;
      return `<button data-act="read:${n}" class="${p===n?'current':''}">${sheet(n)}${n}</button>`;
    }).join('')}</div></section>`;
}
function reading(){
  return `<div class="reader"><header>${btn('back','Назад','left')}<strong>${books[selected]}</strong>${btn('strip',strip?'Лента':'По страницам','book')}${btn('rtl',rtl?'RTL':'LTR','',rtl?'active':'')}${only('focus','Скрыть панели','expand')}</header>
    <div class="paper ${strip?'strip':''}">${sheet(page)}${strip&&page<pages[selected]?sheet(page+1):''}</div>
    <footer>${only('turn:-1','Влево','left')}<input aria-label="Страница" type="range" min="1" max="${pages[selected]}" value="${page}" dir="${rtl?'rtl':'ltr'}">${page} / ${pages[selected]}${only('turn:1','Вправо','right')}</footer></div>`;
}
function render(){
  document.body.className='t'+theme;
  $('#switch').innerHTML=`<b>Макеты</b>`+themes.map((t,i)=>btn('theme:'+(i+1),`0${i+1}　${t}`,'',theme===i+1?'pick':'')).join('');
  const split=theme===3&&!narrow.matches;
  const show=detail&&!split;
  const app=$('#app');
  if(reader){app.innerHTML=reading();return;}
  const results=matches();
  if(!show&&!results.includes(selected)&&results.length) selected=results[0];
  app.innerHTML=`${nav()}<main>${!show?searchBar():''}<div class="content">${show?details():catalog()}</div></main>${split&&results.length?details(true):''}`;
  if(show)return;
  $('main').scrollTop=scroll;
  const input=$('.search input');
  input.value=query;
  input.oninput=()=>{const pos=input.selectionStart;query=input.value;scroll=0;render();const next=$('.search input');next.focus();next.setSelectionRange(pos,pos);};
}
const dialog=$('dialog');
function popup(title,content){
  dialog.innerHTML=`<header><h3>${title}</h3>${only('dismiss','Закрыть','close')}</header>${content}`;
  dialog.showModal();
}
function act(action){
  const [cmd,val]=action.split(':'), n=Number(val);
  if(dialog.open)dialog.close();
  if(!detail&&!reader&&$('main'))scroll=$('main').scrollTop;
  switch(cmd){
    case 'theme':theme=n;location.hash=n;scroll=0;break;
    case 'nav':section=n;detail=false;query='';sort=0;scroll=0;break;
    case 'find':query=val;section=0;detail=false;scroll=0;break;
    case 'open':selected=n;detail=true;break;
    case 'save':saved.has(n)?saved.delete(n):saved.add(n);break;
    case 'back':if(reader)reader=false;else detail=false;break;
    case 'density':dense=!dense;break;
    case 'sort':return popup('Сортировка',['По умолчанию','По названию','По объёму'].map((s,i)=>btn('order:'+i,s,'',i===sort?'active':'')).join(''));
    case 'order':sort=n;scroll=0;break;
    case 'filters':return popup('Фильтр по тегу',`<div class="pills">${tags.map(s=>btn('find:'+s,s)).join('')}</div>${btn('find:','Сбросить фильтр')}`);
    case 'prefs':return popup('Настройки чтения',btn('prefStrip',strip?'Лента':'По страницам','book')+btn('prefRtl',rtl?'Справа налево':'Слева направо',rtl?'left':'right'));
    case 'prefStrip':strip=!strip;return act('prefs');
    case 'prefRtl':rtl=!rtl;return act('prefs');
    case 'more':return popup('Действия',btn('batch','Экспорт страницы','dl')+btn('prefs','Настройки','gear'));
    case 'batch':case 'export':return popup(cmd==='batch'?'Экспорт страницы':books[selected],`<p>Демонстрация без загрузки файлов.</p>${btn('dismiss','Сохранить CBZ','dl','primary')}${cmd==='export'?btn('dismiss','Скачать для офлайн','book'):''}`);
    case 'dismiss':return;
    case 'resume':selected=recent;page=progress.get(recent);reader=true;break;
    case 'read':page=n;reader=true;break;
    case 'turn':page=Math.min(pages[selected],Math.max(1,page+n*(rtl?-1:1)));break;
    case 'strip':strip=!strip;break;
    case 'rtl':rtl=!rtl;break;
    case 'focus':$('.reader').classList.toggle('focus');return;
  }
  if(reader){recent=selected;progress.set(selected,page);}
  render();
}
document.onclick=e=>{
  const b=e.target.closest('button');
  if(b)return act(b.dataset.act);
  if(e.target===dialog)return dialog.close();
  if(e.target.closest('.paper')) act(e.clientX<innerWidth*.33?'turn:-1':e.clientX>innerWidth*.67?'turn:1':'focus');
};
document.onchange=e=>{if(e.target.type==='range')act('read:'+e.target.value);};
document.onkeydown=e=>{
  if(dialog.open||e.target.tagName==='INPUT')return;
  if(['1','2','3'].includes(e.key))act('theme:'+e.key);
  if(e.key==='Escape')act('back');
  if(reader&&['ArrowLeft','ArrowRight'].includes(e.key))act(e.key==='ArrowLeft'?'turn:-1':'turn:1');
  if(e.key==='/'){e.preventDefault();$('.search input')?.focus();}
};
narrow.onchange=render;
window.onhashchange=()=>{const num=Number(location.hash.slice(1));if([1,2,3].includes(num)&&num!==theme){theme=num;render();}};
render();
