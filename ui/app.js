'use strict';
/* Окно программы: шапка, вкладки, перевод, настройки. */
const call = (name, args) => window.__TAURI__.core.invoke(name, args);
const LANGS = [['ru', tx`Русский`], ['uk', tx`Украинский`], ['be', tx`Белорусский`], ['kk', tx`Казахский`], ['en', tx`Английский`], ['de', tx`Немецкий`], ['es', tx`Испанский`], ['pt', tx`Португальский`], ['fr', tx`Французский`], ['pl', tx`Польский`], ['tr', tx`Турецкий`]];
const SOURCES = [['auto', tx`Определить сам`], ['en', tx`Английский`], ['ja', tx`Японский`], ['zh-CN', tx`Китайский`], ['ko', tx`Корейский`], ['de', tx`Немецкий`], ['fr', tx`Французский`], ['es', tx`Испанский`]];
const ENGINES = [['auto', tx`Авто: быстро, бесплатно`], ['ai', tx`ИИ: точнее, медленнее`], ['google', tx`Только Google`], ['yandex', tx`Только Яндекс`], ['bing', tx`Только Bing`], ['deepl', tx`DeepL: свой ключ`]];
// Название, адрес, модель по умолчанию, где взять ключ или саму программу
const CLOUD = [
  ['DeepSeek', 'https://api.deepseek.com/v1', 'deepseek-chat', 'https://platform.deepseek.com/api_keys'],
  ['OpenRouter', 'https://openrouter.ai/api/v1', '', 'https://openrouter.ai/keys'],
  ['Gemini', 'https://generativelanguage.googleapis.com/v1beta/openai', '', 'https://aistudio.google.com/apikey'],
  ['OpenAI', 'https://api.openai.com/v1', '', 'https://platform.openai.com/api-keys'],
  ['Claude', 'https://api.anthropic.com/v1', '', 'https://console.anthropic.com/settings/keys'],
  ['Groq', 'https://api.groq.com/openai/v1', '', 'https://console.groq.com/keys'],
  ['Mistral', 'https://api.mistral.ai/v1', '', 'https://console.mistral.ai/api-keys']
];
const LOCAL = [
  ['Ollama', 'http://localhost:11434/v1', '', 'https://ollama.com/download'],
  ['LM Studio', 'http://localhost:1234/v1', '', 'https://lmstudio.ai'],
  ['KoboldCpp', 'http://localhost:5001/v1', '', 'https://github.com/LostRuins/koboldcpp/releases'],
  ['llama.cpp', 'http://localhost:8080/v1', '', 'https://github.com/ggml-org/llama.cpp/releases']
];
const isLocal = u => /^\w+:\/\/(localhost|127\.|192\.168\.|10\.)/.test(u);
let models = { url: '', list: [], error: '' };
const TABS = { rpgmaker: ['home', 'text', 'pics', 'cheats', 'saves', 'map', 'files', 'guard'], renpy: ['home', 'text', 'pics', 'cheats', 'files', 'guard'], godot: ['home', 'text', 'cheats', 'files', 'guard'], twine: ['home', 'text', 'pics', 'cheats', 'saves', 'files', 'guard'], tyrano: ['home', 'text', 'pics', 'cheats', 'files', 'guard'], rgss: ['home', 'text', 'pics', 'cheats', 'saves', 'files', 'guard'], unity: ['home', 'text', 'cheats', 'guard'], wolf: ['home', 'text', 'pics', 'files', 'guard'], rm2k: ['home', 'text', 'saves', 'guard'], kirikiri: ['home', 'text', 'guard'] };
const TITLES = { home: tx`Обзор`, text: tx`Перевод`, pics: tx`Картинки`, cheats: tx`Читы`, map: tx`Карта`, files: tx`Файлы`, guard: tx`Безопасность`, saves: tx`Сохранения` };
const STATUS = { new: tx`Ждёт`, done: tx`Готово`, edited: tx`Исправлено`, skip: tx`Пропущено`, broken: tx`Коды потеряны` };

let cfg = null, id = null, game = null, st = null, tab = 'home', shape = '', timer = 0;

function toast(t) {
  $('#toast').innerHTML = `<div>${esc(told(t))}</div>`;
  clearTimeout(toast.t);
  toast.t = setTimeout(() => { $('#toast').innerHTML = ''; }, 4500);
}
/** Выполнить и показать ошибку человеку. Возвращает undefined, если не вышло. */
async function run(name, args) {
  try { return (await call(name, args)) ?? null; } catch (e) { toast(e); }
}
function ask(title, text, yes) {
  $('#ask-t').textContent = title; $('#ask-p').textContent = text; $('#ask-y').textContent = yes;
  $('#ask').showModal();
  return new Promise(r => {
    const end = v => { $('#ask').onclose = null; $('#ask').close(); r(v); };
    $('#ask-y').onclick = () => end(true);
    $('#ask-n').onclick = () => end(false);
    $('#ask').onclose = () => r(false);
  });
}
const oct = p => `<div class="oct" role="img" aria-label="${tx`Готово ${p}%`}" style="--p:${p}"><b></b><b></b></div>`;
const options = (list, v) => list.map(([k, n]) => `<option value="${k}" ${k === v ? 'selected' : ''}>${n}</option>`).join('');
const pct = s => { const all = s.total - s.skipped; return all ? Math.floor(s.done / all * 100) : 0; };
const chips = (name, list, v) => `<div class="chips">${list.map(([k, n]) => `<button data-${name}="${k}" aria-pressed="${k === v}">${n}</button>`).join('')}</div>`;
const bar100 = p => `<div class="line"><i style="width:${p}%"></i></div>`;

/* ── Шапка окна ── */
const icon = d => `<svg viewBox="0 0 11 11" aria-hidden="true"><path d="${d}"/></svg>`;
/** Значки 16 на 16, одной линией: рядом с подписью, а не вместо неё. */
const ICONS = {
  games: 'M2 2h5v5H2zM9 2h5v5H9zM2 9h5v5H2zM9 9h5v5H9z', home: 'M2 13h12M3.5 10.5v-3M6.5 10.5v-6M9.5 10.5V6M12.5 10.5V3', text: 'M1.5 3h7M5 1.5V3M7 3c-.6 3-2.6 5-5 6M3.2 5c.8 1.8 2.2 3 4 3.8M7.5 14.5L11 6.5l3.5 8M8.7 12h4.6',
  cheats: 'M2 4h6M12 4h2M2 8h2M8 8h6M2 12h7M13 12h1M10 2.2v3.6M6 6.2v3.6M11 10.2v3.6', map: 'M1.5 4L6 2l4 2 4.5-2v10L10 14l-4-2-4.5 2zM6 2v10M10 4v10', files: 'M1.5 13V3h4.5l1.5 2h7v8z', guard: 'M8 1.5l5.5 2v4c0 3.5-2.3 5.8-5.5 7-3.2-1.2-5.5-3.5-5.5-7v-4zM5.5 8l2 2 3.2-3.7',
  pics: 'M2 3h12v10H2zM2 11l3.5-3.5 3 3 2-2L14 12M10.5 5.5h.01', words: 'M3 2.5h8.5a1.5 1.5 0 011.5 1.5v9.5H4.5A1.5 1.5 0 013 12zM3 12a1.5 1.5 0 011.5-1.5H13M6 5.5h4', zoom: 'M7 2.5a4.5 4.5 0 100 9 4.5 4.5 0 000-9zM10.3 10.3L14 14M5 7h4M7 5v4', saves: 'M2 2h9.5L14 4.5V14H2zM5 2v4h5V2M4.5 14V9.5h7V14', play: 'M4 2.5l9 5.5-9 5.5z', stop: 'M3.5 3.5h9v9h-9z', settings: 'M8 1.5l5.6 3.2v6.6L8 14.5l-5.6-3.2V4.7zM8 5.7a2.3 2.3 0 100 4.6 2.3 2.3 0 000-4.6z'
};
const ic = k => `<svg class="ic" viewBox="0 0 16 16" aria-hidden="true"><path d="${ICONS[k]}"/></svg>`;
/* Масштаб. Хранится выбор человека, а на деле крупнее не становится, чем позволяет окно:
   иначе в маленьком окне кнопки уехали бы за край. */
const ZOOMS = [80, 90, 100, 110, 125, 150, 175, 200];
// При смене языка страница загружается заново, а масштаб окна остаётся: помним его до закрытия программы
const Z = { want: localStorage.getItem('zoom') || '100', now: +sessionStorage.getItem('zoom') || 100 };
/** Процент для окна w на h точек. Расчётный размер 1280 на 800, наименьший 900 на 560. */
function zoomFor(want, w, h) {
  const top = Math.min(w / 900, h / 560) * 100, auto = Math.floor(Math.min(w / 1280, h / 800) * 20) * 5;
  return Math.round(Math.max(80, Math.min(200, top, want === 'auto' ? Math.max(100, auto) : +want || 100)));
}
const winSize = () => [innerWidth * Z.now / 100, innerHeight * Z.now / 100];
async function zoomApply() {
  if (zoomApply.busy) return;
  const v = zoomFor(Z.want, ...winSize());
  // Размер страницы целый, а процент дробный: на один процент туда-сюда не дёргаемся
  if (v === Z.now || Math.abs(v - Z.now) < 2 && !ZOOMS.includes(v)) return;
  zoomApply.busy = true;
  const width = innerWidth;
  try { await window.__TAURI__.webview.getCurrentWebview().setZoom(v / 100); Z.now = v; sessionStorage.setItem('zoom', v); } catch (e) { toast(e); }
  // Размер страницы меняется чуть позже ответа: до этого считать окно нельзя
  for (let i = 0; i < 20 && innerWidth === width; i++) await new Promise(r => setTimeout(r, 15));
  zoomApply.busy = false;
  const l = $('#zoom b'); if (l) l.textContent = Z.now + '%';
  // Пока меняли масштаб, окно могли растянуть
  if (Z.now === v) zoomApply();
}
function zoomSet(v) { Z.want = String(v); localStorage.setItem('zoom', Z.want); return zoomApply(); }
/** Следующий размер крупнее или мельче текущего. */
const zoomStep = d => zoomSet((d > 0 ? ZOOMS.find(z => z > Z.now) : ZOOMS.findLast(z => z < Z.now)) || Z.now);
function zoomMenu() {
  const r = $('#zoom').getBoundingClientRect(), big = zoomFor(200, ...winSize());
  menu(r.left, r.bottom, [[tx`По размеру окна`, () => zoomSet('auto'), { on: Z.want === 'auto' }], '-', ...ZOOMS.map(z => [z + '%', () => zoomSet(z), { on: Z.want === String(z), off: z > big, key: z === 100 ? 'Ctrl 0' : '' }]), ...(big < 200 ? ['-', tx`Крупнее ${big}% не поместится в это окно`] : [])]);
}
/** Название для шапки: авторы вписывают в него и подсказки по клавишам. Целиком оно в подсказке. */
function shortName(s, max = 40) {
  const all = [...s];
  return all.length > max ? all.slice(0, max - 1).join('').trimEnd() + '…' : s;
}
function capbar(title, act = '', tabs = '', p = 100, back = !!id) {
  capbar.args = [title, act, tabs, p, back];
  const html = `${back ? `<button id="toall" data-a="home">${ic('games')}${tx`Все игры`}</button>` : ''}<div id="logo" data-tauri-drag-region title="${esc(title)}">${oct(p)}<span>${esc(shortName(title))}</span></div>${tabs}<div class="drag" data-tauri-drag-region></div><div class="act">${upButton()}${act}<button id="zoom" data-a="zoom" aria-haspopup="menu" title="${tx`Масштаб окна`}" aria-label="${tx`Масштаб окна`}">${ic('zoom')}<b class="n">${Z.now}%</b></button></div>
    <button class="win" data-a="min" aria-label="${tx`Свернуть`}">${icon('M1 6h9')}</button><button class="win" data-a="max" aria-label="${tx`Развернуть`}">${icon('M1.5 1.5h8v8h-8z')}</button><button class="win x" data-a="close" aria-label="${tx`Закрыть`}">${icon('M1 1l9 9M10 1l-9 9')}</button>`;
  if (capbar.last !== html) { capbar.last = html; $('#head').innerHTML = html; }
}
const win = () => window.__TAURI__.window.getCurrentWindow();
const hint = t => { const h = $('#hint'); if (h && h.textContent !== t) h.textContent = t; };
function head() {
  const [cls, text] = st.connected ? ['on', tx`Игра на связи`] : st.running ? ['wait', tx`Игра запускается`] : ['', tx`Игра не запущена`], p = pct(st.stats);
  capbar(st.title || game.name, `<span class="dot s ${cls}">${text}</span><button class="go" data-a="play" ${st.running ? 'disabled' : ''}>${ic('play')}${tx`Играть`}</button><button data-a="settings">${ic('settings')}${tx`Настройки`}</button>`,
    `<div class="tabs" role="tablist">${TABS[game.engine].map(t => `<button role="tab" data-tab="${t}" aria-selected="${t === tab}">${ic(t)}${TITLES[t]}</button>`).join('')}</div>`, p);
  const s = st.stats, html = `<span>${esc(told(game.label))}</span><span class="n">${tx`Переведено ${num(s.done)} из ${num(s.total - s.skipped)} (${p}%)`}</span>${st.busy ? `${bar100(p)}<span>${st.service ? tx`Переводит ${told(st.service)}` : tx`Переводим`}</span><button class="link" data-a="stop">${tx`Остановить`}</button>` : ''}${st.hidden ? `<span class="warn">${tx`Перевод убран из игры`}</span>` : ''}`;
  let f = $('#foot');
  if (!$('#hint')) { f.innerHTML = '<div id="fs" style="display:flex;gap:16px;align-items:center"></div><span id="hint"></span>'; head.foot = ''; }
  if (head.foot !== html) { head.foot = html; $('#fs').innerHTML = html; }
}
/** Меню на пустом месте: главное, что можно сделать отсюда. */
function appMenu() {
  if (!id) return [[tx`Добавить папку игры`, A.folder], [tx`Добавить exe или html`, A.file], '-', [tx`Настройки`, A.settings]];
  return [[tx`Играть`, A.play, { off: st?.running }], st?.busy ? [tx`Остановить перевод`, A.stop] : [tx`Перевести игру`, A.translate], '-', ...TABS[game.engine].map(t => [TITLES[t], () => openTab(t), { on: t === tab }]), '-', [tx`Открыть папку игры`, A.reveal], [tx`Все игры`, A.home], [tx`Настройки`, A.settings]];
}

/* ── Главное меню ── */
async function home() {
  if (!await leave()) return;
  I.ev = null; id = game = st = null; shape = 'lib';
  clearTimeout(timer);
  capbar('OctopusBridge', `<button data-a="settings">${ic('settings')}${tx`Настройки`}</button>`);
  $('#foot').innerHTML = `<span>${tx`Игру можно бросить прямо в это окно`}</span>`;
  const list = await run('library') || [];
  if (id) return;
  const gone = list.filter(g => g.gone).length;
  $('#main').innerHTML = `<div class="home"><section class="drop">${oct(100)}<h1>${tx`Перетащите сюда игру`}</h1><p class="mist">${tx`Папку или exe. Ren'Py, RPG Maker, Wolf RPG, TyranoScript, Kirikiri, Godot, Unity, Twine: движок определится сам.`}</p><button class="go big" data-a="folder">${ic('files')}${tx`Выбрать папку игры`}</button><button class="link" data-a="file">${tx`Выбрать exe или html`}</button><p class="mist s">${tx`Программа не знает движок игры?`} <button class="link s" data-scr="open">${tx`Перевести с экрана`}</button></p></section><section class="pane"><div class="bar"><h2>${tx`Мои игры`}</h2><span class="mist s">${list.length || ''}</span>${gone ? `<button id="clean" style="margin-left:auto">${tx`Убрать удалённые: ${num(gone)}`}</button>` : ''}</div><div id="g"></div></section></div>`;
  const forget = async g => { if (await ask(tx`Убрать «${g.name}» из списка?`, tx`Файлы игры и перевод останутся на месте.`, tx`Убрать из списка`) && await run('forget', { id: g.id }) !== undefined) home(); };
  if (gone) $('#clean').onclick = async () => { if (await ask(tx`Убрать удалённые игры из списка?`, tx`Их файлов на диске уже нет: ${num(gone)}. Остальные игры останутся в списке.`, tx`Убрать`) && await run('clean') !== undefined) home(); };
  const play = async g => { await openGame(g.id); if (id === g.id) A.play(); };
  grid($('#g'), 'games', [{ t: tx`Игра`, w: 'minmax(0,2fr)', k: 'name', html: g => `<b title="${esc(g.name)}">${esc(g.name)}</b>` }, { t: tx`Движок`, w: 'minmax(0,1fr)', get: g => told(g.label), cls: 'mist' }, { t: tx`Перевод`, w: '200px', get: g => pct(g.stats), html: g => g.missing ? `<span class="warn">${tx`Файлы не найдены`}</span>` : g.stats.done ? `${bar100(pct(g.stats))}<span class="n">${pct(g.stats)}%</span>` : `<span class="mist">${tx`Нет`}</span>` }, { t: '', w: '96px', fixed: true, html: g => `<button class="link" data-open="${esc(g.id)}">${tx`Открыть`}</button>` }], list, {
    empty: tx`Пока пусто. Добавьте первую игру, и она появится здесь.`, open: g => openGame(g.id), menu: g => [[tx`Открыть`, () => openGame(g.id)], [tx`Играть`, () => play(g), { off: g.missing }], [tx`Открыть папку`, () => run('show_folder', { id: g.id }), { off: g.missing }], '-', [tx`Убрать из списка`, () => forget(g)]]
  });
}
async function add(path) {
  if (!await leave()) return;
  const v = await run('add', { path });
  if (v) openGame(v);
}
async function openGame(v) {
  const g = await run('open', { id: v });
  if (!g) return;
  id = v; game = g; tab = 'home'; cheat = 'main'; find = kindOf = ''; shape = ''; head.foot = ''; $('#foot').innerHTML = '';
  // Всё, что относилось к прошлой игре
  N = structuredClone(NAMES0); I.ev = null; I.sent = ''; I.tr.clear(); seenVals.clear();
  Object.assign(M, { list: null, id: 0, data: null, base: null, sel: null, asked: undefined, wait: false, gen: M.gen + 1, follow: true }); M.img.clear();
  Object.assign(X, { list: null, show: null, byName: null, wait: null, dir: '', q: '', kind: '', cur: null });
  Object.assign(T, { q: '', f: 'all', place: '', cur: null });
  if (g.engine === 'rpgmaker') loadNames();
  G.list = []; G.from = null;
  run('langs', { id: v }).then(r => { if (r && id === v) { Object.assign(G, r); draw(); } });
  guardRun();
  await tick();
  if (st && !st.busy && (!st.stats.total || st.stale)) {
    // Сразу показываем, сколько в игре текста. После обновления программы ищем заново
    if (await run('scan', { id: v }) !== undefined && id === v) { shape = ''; tick(); }
  }
}
async function loadNames() {
  const v = id, r = await run('names', { id });
  if (r && id === v) { const maps = N.maps; N = { ...NAMES0, ...Object.fromEntries(Object.entries(r).filter(e => e[1])), maps }; I.last = ''; }
}
async function openTab(t) {
  if (t === tab && shape !== 'settings' || !await leave()) return;
  if (tab === 'cheats' && game.engine === 'rpgmaker' || t === 'map') loadNames();
  tab = t; find = kindOf = ''; shape = ''; hint('');
  if (t === 'map') { I.ev = null; I.sent = ''; }
  tick();
}

/* ── Опрос программы ── */
async function tick() {
  clearTimeout(timer);
  if (!id || shape === 'settings') return;
  const mine = id, want = { cheats: cheat, map: 'map', saves: game.engine === 'twine' ? 'saves' : '' }[tab] || '';
  try { const s = await call('status', { id, want }); if (mine !== id || shape === 'settings') return; st = s; sensorsWatch(); } catch (e) { toast(e); I.ev = null; return home(); }
  head();
  draw();
  clearTimeout(timer);
  timer = setTimeout(tick, st.busy || st.running ? 400 : 1500);
}
/** Перерисовываем, только когда меняется вид: иначе сбивается набор текста. */
function draw() {
  if (!st || shape === 'settings') return;
  const live = st.connected && st.state || {};
  ({ home: overview, text: sheet, cheats, map: mapView, pics: picsView, files: filesView, guard: guardView, saves })[tab](live);
}
function paint(key, html) {
  if (shape === key) return false;
  shape = key;
  $('#main').innerHTML = html;
  return true;
}

/* ── Обзор ── */
/** Языки, которые вложил сам автор: переводить хватит с одного. */
const G = { list: [], from: null, font: null, busy: false };
const FONTS = [['', tx`Заменять, если нет букв`], ['always', tx`Всегда заменять`], ['off', tx`Не менять`]];
async function setFont(mode) {
  const v = id;
  let file = null;
  if (mode === 'own') {
    file = await window.__TAURI__.dialog.open({ title: tx`Шрифт для перевода`, filters: [{ name: tx`Шрифт`, extensions: ['ttf', 'otf', 'ttc'] }] });
    if (!file) { shape = ''; return draw(); }
  }
  const warn = await run('set_font', { id: v, mode, file });
  if (warn !== undefined) toast(warn || tx`Шрифт выбран. Игра покажет его при следующем запуске`);
  const r = await run('langs', { id: v });
  if (r && id === v) { Object.assign(G, r); shape = ''; draw(); }
}
const madeByAuthor = () => G.list.find(l => l.code === G.from && l.short && l.short === cfg.target);
async function setFrom(code) {
  const v = id;
  G.busy = true; draw();
  if (await run('set_from', { id: v, code }) !== undefined && id === v) { G.from = code; toast(tx`Язык выбран. Переводы с других языков сохранены`); }
  G.busy = false;
  const r = await run('langs', { id: v });
  if (r && id === v) { Object.assign(G, r); overview.at = 0; shape = ''; tick(); }
}
/** Пора играть: переводчик всегда может не справиться с парой строк, из-за них игру не держим. */
const playable = s => { const left = s.fresh + s.broken; return left ? left * 100 <= s.done : s.total > 0; };
/** Игры, которые берут кодировку букв у Windows. */
const OLD = ['wolf', 'rm2k', 'rgss', 'kirikiri'];
const PAGES = [['', tx`Авто`], ['off', tx`Как в моей Windows`], ['ja', tx`Японский`], ['ru', tx`Русский`], ['zh', tx`Китайский`], ['ko', tx`Корейский`], ['en', tx`Английский`]];
function overview() {
  const s = st.stats, p = pct(s), left = s.fresh + s.broken, ready = playable(s), full = ready && !left;
  const key = 'home' + JSON.stringify([st.busy, st.busy || s, st.error, st.hidden, st.running, st.mouse, st.locale, cfg.windowed, cfg.target, cfg.provider, G, guardLine()]);
  if (paint(key, `<div class="split"><div class="side pad">${oct(p)}<h1 id="pc" class="n"></h1><p class="s" id="cn"></p>
    ${st.error ? `<div class="note s">${esc(told(st.error))}<br><button class="link s" data-doc="open">${tx`Почему не работает?`}</button></div>` : ''}
    ${G.list.length > 1 ? `<label class="f">${tx`Язык игры, с которого переводим`}<select data-from ${st.busy || st.running || G.busy ? 'disabled' : ''}>${options(G.list.map(l => [l.code, esc(told(l.name))]), G.from)}</select></label><p class="mist s">${madeByAuthor() ? tx`Этот перевод уже сделал автор игры, и программа включит его. Переведём только то, что он пропустил.` : tx`Автор вложил несколько языков. Игра будет показывать выбранный, остальные не трогаем.`}</p>` : ''}
    <div class="pick"><label class="f">${tx`Перевести на`}<select data-set="target" ${st.busy ? 'disabled' : ''}>${options(LANGS, cfg.target)}</select></label><label class="f">${tx`Переводчик`}<select data-set="provider" ${st.busy ? 'disabled' : ''}>${options(ENGINES, cfg.provider)}</select></label></div>
    ${['renpy', 'godot', 'unity'].includes(game.engine) ? `<label class="f">${tx`Шрифт в игре`}<select data-font ${st.running ? 'disabled' : ''}>${options([...FONTS, ...(G.font?.startsWith('font.') ? [[G.font, tx`Свой файл`]] : []), ...(game.engine === 'unity' ? [] : [['own', G.font?.startsWith('font.') ? tx`Выбрать другой файл…` : tx`Выбрать свой файл…`]])], G.font || '')}</select></label>` : ''}${cfg.provider === 'ai' ? `<div><button class="link" data-a="settings">${tx`Выбрать сервис и модель ИИ`}</button></div>` : ''}
    ${st.busy ? `<button class="big" data-a="stop">${ic('stop')}${tx`Остановить перевод`}</button>` : ready ? `<button class="go big" data-a="play" ${st.running ? 'disabled' : ''}>${ic('play')}${tx`Играть`}</button>` : `<button class="go big" data-a="translate">${ic('text')}${s.done ? tx`Продолжить перевод` : tx`Перевести игру`}</button>`}
    ${['twine', 'rgss', 'kirikiri'].includes(game.engine) ? '' : `<label class="chk"><input type="checkbox" data-set="windowed" ${cfg.windowed ? 'checked' : ''}>${tx`Открывать игры в окне, а не на весь экран`}</label>`}${game.engine === 'wolf' ? `<label class="chk"><input type="checkbox" data-mouse ${st.mouse ? 'checked' : ''} ${st.running || st.busy ? 'disabled' : ''}>${tx`Мышь: листать текст и выбирать ответы`}</label>` : ''}
    ${OLD.includes(game.engine) ? `<label class="f">${tx`Язык Windows для этой игры`}<select data-locale ${st.running ? 'disabled' : ''}>${options(PAGES, st.locale)}</select></label><p class="mist s">${tx`Нужен, если вместо букв значки. Меняется только для самой игры, Windows остаётся прежней.`}</p>` : ''}
    ${game.engine === 'wolf' ? `<p class="mist s">${tx`Wolf RPG не показывает программе, что происходит в игре. Перевод записывается в её файлы, исходные лежат рядом и возвращаются одной кнопкой. Читов и перевода на ходу здесь нет.`}</p>` : ''}
    ${game.engine === 'rm2k' ? `<p class="mist s">${tx`Поддержка новая, на настоящих играх ещё не проверена. Перевод записывается в файлы игры, исходные лежат рядом и возвращаются одной кнопкой. Читов и перевода на ходу здесь нет.`}</p>` : ''}
    ${game.engine === 'kirikiri' ? `<p class="mist s">${tx`Поддержка новая, на настоящих играх ещё не проверена. Перевод лежит в отдельном архиве рядом с игрой и убирается одной кнопкой. Меню движка, читы и перевод на ходу здесь недоступны.`}</p>` : ''}
    ${game.engine === 'unity' && game.label.endsWith('IL2CPP') ? `<p class="mist s">${tx`Сборка IL2CPP: поддержка пробная, на настоящих играх ещё не проверена.`}</p>` : ''}
    <div class="row">${s.done && !st.busy ? `<button data-a="translate">${ready && left ? tx`Доперевести строки: ${num(left)}` : tx`Поискать новый текст`}</button>` : ''}${game.engine === 'twine' ? (s.done ? `<button data-a="export">${tx`Сохранить отдельной игрой`}</button>` : '') : s.done ? `<button data-a="${st.hidden ? 'show' : 'hide'}">${st.hidden ? tx`Вернуть перевод в игру` : tx`Убрать перевод из игры`}</button>` : ''}<button data-a="reveal">${ic('files')}${tx`Папка игры`}</button></div><div><button class="link" data-doc="open">${tx`Почему не работает?`}</button></div>${guardLine()}</div>
    <div class="pane grow"><div class="bar"><h2>${tx`Где в игре текст`}</h2><span class="mist s">${tx`Двойной щелчок открывает строки этого места`}</span><span class="grow"></span>${s.skipped ? `<button data-filter-open="skip">${tx`Служебные строки: ${num(s.skipped)}`}</button>` : ''}</div><div id="g"></div></div></div>`)) overview.at = 0;
  $('#main .oct').style.setProperty('--p', p);
  $('#pc').textContent = st.busy ? tx`Переводим: ${p}%` : full ? tx`Игра переведена` : s.done ? tx`Переведено ${p}%` : s.total ? tx`Ещё не переведена` : tx`Ищем текст`;
  // Без нашего скрипта в игре на ходу ничего не переводится, и обещать этого нельзя
  const mute = ['wolf', 'rm2k', 'kirikiri'].includes(game.engine);
  $('#cn').textContent = st.busy && !mute ? tx`${num(s.done)} из ${num(s.total - s.skipped)} строк. Уже можно играть: перевод появляется по ходу.` : full && !mute ? tx`${num(s.done)} строк. Чего не было в файлах, переведётся по ходу игры.` : tx`${num(s.done)} из ${num(s.total - s.skipped)} строк готово.`;
  const list = list => list && $('#g') && tab === 'home' && grid($('#g'), 'places', [{ t: tx`Место`, k: 'name', w: 'minmax(0,1fr)' }, { t: tx`Строк`, w: '90px', num: true, k: 'n' }, { t: tx`Готово`, w: '90px', num: true, k: 'done' }, { t: tx`Перевод`, w: '180px', get: x => x.p, html: x => `${bar100(x.p)}<span class="n">${x.p}%</span>` }], list, { open: x => showPlace(x.id), menu: x => [[tx`Показать строки`, () => showPlace(x.id)]], empty: s.total ? tx`Текста нет.` : tx`Ищем текст в файлах игры.` });
  list(overview.of === id ? overview.list : []);
  // Большой список пересчитываем не чаще раза в две секунды и только если что-то изменилось
  const sig = id + JSON.stringify(s);
  if (overview.sig !== sig && Date.now() - overview.at > 2000 || !overview.at) {
    overview.at = Date.now(); overview.sig = sig;
    const mine = id;
    call('places', { id }).then(r => { if (id === mine) { overview.of = id; overview.list = r.map(([name, n, done]) => ({ id: name, name: placed(name) || tx`Без места`, n, done, p: Math.floor(done / n * 100) })); list(overview.list); } }, () => {});
  }
}
function showPlace(name) { Object.assign(T, { place: name, q: '', f: 'all' }); openTab('text'); }

/* ── Таблица перевода ── */
const T = { q: '', f: 'all', place: '', total: 0, rows: new Map(), cur: null, gen: 0, busy: new Set() };
const TCOLS = [{ t: NO, w: '62px', num: true, cls: 'mist', html: (x, n) => `<span>${n + 1}</span>` }, { t: tx`Оригинал`, k: 'src' }, { t: tx`Перевод`, k: 'tr', area: true, keep: true, set: saveRow }, { t: tx`Место`, w: '150px', get: x => placed(x.place), cls: 'mist' }, { t: tx`Статус`, w: '150px', html: x => x.flaw ? told(x.flaw) : STATUS[x.status], cls: x => x.flaw ? 'warn' : x.status }];
function sheet() {
  if (paint('text', `<div class="view"><div class="bar"><input id="q" type="search" aria-label="${tx`Поиск по строкам`}" placeholder="${tx`Найти в оригинале и переводе`}">${chips('f', [['all', tx`Все`], ['new', tx`Без перевода`], ['done', tx`Готовые`], ['edited', tx`Исправленные`], ['bad', tx`Подозрительные`], ['skip', tx`Служебные`]], T.f)}<button data-bad id="again">${tx`Перевести заново`}</button><button data-place id="pl"></button><span class="mist s n" id="count"></span><span class="grow"></span><button data-rep="bar" aria-pressed="${R.on}">${tx`Заменить`}</button><button data-rep="share" aria-haspopup="menu">${tx`Обмен`}</button><button data-cast="open">${tx`Персонажи`}</button><button data-lexopen="game">${ic('words')}${tx`Словарь`}</button></div><div class="bar" id="rep" hidden></div><div id="g"></div><div class="full" id="full"></div></div>`)) {
    $('#q').value = T.q;
    reload();
  } else if (!$('#g')._g?.edit && T.was !== JSON.stringify(st.stats)) reload(true);
  T.was = JSON.stringify(st.stats);
  replaceBar();
}
function reload(keep) {
  T.gen++; T.busy.clear();
  if (!keep) { T.rows.clear(); T.cur = null; if ($('#g')._g) $('#g')._g.key = ''; }
  $('#pl').hidden = !T.place; $('#pl').textContent = `${placed(T.place)} ✕`; $('#pl').title = tx`Показать строки всей игры`;
  load(true);
  if (R.on) replaceCount();
}
async function load(force) {
  const g = $('#g');
  if (!g || tab !== 'text') return;
  const first = Math.max(0, Math.floor(g.scrollTop / RH) - 20), last = first + Math.ceil(g.clientHeight / RH) + 60;
  lines();
  // Грузим страницами: в игре бывает и сто тысяч строк
  for (let pg = Math.floor(first / 100); pg <= Math.floor(last / 100); pg++) {
    if (T.busy.has(pg) || (!force && (T.rows.has(pg * 100) || pg * 100 >= T.total))) continue;
    T.busy.add(pg);
    const gen = T.gen, r = await run('rows', { id, look: look(), from: pg * 100, count: 100 });
    if (gen !== T.gen || !r || tab !== 'text' || !$('#g')) return;
    T.busy.delete(pg);
    T.total = r.total;
    r.rows.forEach((x, k) => T.rows.set(pg * 100 + k, x));
    lines();
  }
}
function lines() {
  const g = $('#g');
  if (!g || g._g?.edit) return;
  grid(g, 'text' + T.f + T.q + T.place, TCOLS, { total: T.total, at: n => T.rows.get(n) }, { more: load, wait: T.busy.size, empty: tx`Таких строк нет.`, select: full, menu: rowActions, cls: () => '' });
  $('#count').textContent = tx`Строк: ${num(T.total)}`;
  $('#again').hidden = T.f !== 'bad' || !T.total; $('#again').disabled = !!st.busy;
  full(T.rows.get(g._g.cur));
}
function rowActions(x) {
  return [[tx`Перевести заново`, () => again1(x)], [tx`Вставить оригинал`, async () => { await saveRow(x, x.src); reload(true); }], [tx`Очистить перевод`, async () => { await saveRow(x, ''); reload(true); }, { off: !x.tr }], '-', [tx`Копировать оригинал`, () => copy(x.src)], [tx`Копировать перевод`, () => copy(x.tr), { off: !x.tr }], [tx`Только это место`, () => { T.place = x.place.split(', ')[0]; reload(); }]];
}
async function again1(x) { if (await run('translate_row', { id, row: x.i }) !== undefined) toast(tx`Строка переведена заново`); reload(true); }
async function saveRow(x, text) {
  const s = await run('edit', { id, row: x.i, text });
  if (s) { x.tr = text; x.status = s; x.flaw = null; }
  if (s === 'broken') toast(tx`В переводе не хватает кодов из оригинала`);
}
function full(x) {
  const el = $('#full');
  if (!el) return;
  const html = x ? `<div><p>${esc(x.src)}</p><p class="mist s">${esc([placed(x.place), x.who].filter(Boolean).join(' · '))}</p></div><div><p>${esc(x.tr)}</p>${x.status === 'broken' ? `<p class="warn s">${tx`Не хватает кодов игры, поэтому в игру строка не попадёт. Верните их из оригинала.`}</p>` : ''}</div>` : `<p class="mist">${tx`Выберите строку. Второй щелчок или Enter открывает правку, Enter ещё раз сохраняет и переходит ниже.`}</p>`;
  if (el.dataset.h !== html) { el.dataset.h = html; el.innerHTML = html; }
}

/* ── Копии сохранений Twine ── */
async function saves() {
  if (game.engine !== 'twine') return slotsView();
  const list = await run('saves', { id }) || [];
  if (tab !== 'saves' || shape === 'settings') return;
  paint('saves' + st.connected, `<div class="view"><div class="bar"><button class="go" data-cmd='{"op":"dump"}' ${st.connected ? '' : 'disabled'}>${tx`Сделать копию`}</button><span class="mist s">${st.connected ? tx`Копия хранит все сохранения игры и лежит в её папке.` : tx`Сначала запустите игру.`}</span></div><div id="g"></div></div>`);
  const back = async x => { if (await ask(tx`Вернуть эту копию?`, tx`Нынешние сохранения игры будут заменены. Игра перезагрузится.`, tx`Вернуть копию`) && await run('save_restore', { id, name: x.id }) !== undefined) toast(tx`Копия возвращена`); };
  grid($('#g'), 'saves', [{ t: tx`Копия`, get: x => x.id, html: x => `<span>${new Date(x.id * 1000).toLocaleString(LOCALE, { dateStyle: 'long', timeStyle: 'short' })}</span>` }], list.map(s => ({ id: s })), { empty: tx`Копий пока нет.`, open: x => st.connected && back(x), menu: x => [[tx`Вернуть`, () => back(x), { off: !st.connected }]] });
}

/* ── Настройки ── */
function settings() {
  clearTimeout(timer);
  const back = id;
  LEX.on = CAST.on = DOC.on = SCR.on = false;
  shape = 'settings';
  capbar(tx`Настройки`, `<button class="go" data-a="${back ? 'back' : 'home'}">${tx`Готово`}</button>`);
  $('#foot').innerHTML = `<span>${tx`Настройки сохраняются сразу`}</span>`;
  const near = isLocal(cfg.ai_url), mine = [...CLOUD, ...LOCAL].find(p => p[1] === cfg.ai_url), list = models.url === cfg.ai_url ? models.list : [];
  const set = l => `<div class="chips wrap">${l.map(p => `<button data-ai="${p[1]}" aria-pressed="${p[1] === cfg.ai_url}">${p[0]}</button>`).join('')}</div>`;
  const known = list.includes(cfg.ai_model) ? list : [cfg.ai_model, ...list];
  $('#main').innerHTML = `<div class="cols" style="grid-template-columns:repeat(auto-fit,minmax(270px,1fr))">
    <section><h2>${tx`Перевод`}</h2><label class="f">${tx`С какого языка`}<select data-set="source">${options(SOURCES, cfg.source)}</select></label><label class="f">${tx`На какой язык`}<select data-set="target">${options(LANGS, cfg.target)}</select></label><label class="f">${tx`Переводчик`}<select data-set="provider">${options(ENGINES, cfg.provider)}</select></label><p class="mist s">${tx`«Авто» перебирает Google, Яндекс и Bing: если один просит подождать, переводит следующий.`}</p>${cfg.provider === 'deepl' ? `<label class="f">${tx`Ключ DeepL`}<input type="password" id="dkey" autocomplete="off" placeholder="${cfg.has_deepl ? tx`Сохранён. Вставьте новый, чтобы заменить` : tx`Вставьте ключ`}"></label><div class="row"><button data-dkey>${tx`Сохранить ключ`}</button><button class="link" data-url="https://www.deepl.com/your-account/keys">${tx`Получить ключ`}</button>${cfg.has_deepl ? `<button class="link" data-dkey-del>${tx`Удалить ключ`}</button>` : ''}</div><p class="mist s">${tx`Нужен ключ DeepL API. Бесплатный тоже подходит, у него есть лимит знаков в месяц.`}</p>` : ''}<div class="row"><button data-check>${tx`Проверить переводчик`}</button></div></section>
    <section><h2>${tx`ИИ`}</h2>${cfg.provider === 'ai' ? '' : `<p class="mist s">${tx`Сейчас переводит не ИИ.`} <button class="link s" data-use-ai>${tx`Переводить через ИИ`}</button></p>`}
      <p class="s">${tx`Через интернет, нужен ключ`}</p>${set(CLOUD)}<p class="s">${tx`На своём компьютере, бесплатно`}</p>${set(LOCAL)}
      <label class="f">${tx`Адрес`}<input data-set="ai_url" value="${esc(cfg.ai_url)}"></label>
      ${near ? `<p class="mist s">${tx`Ключ не нужен. Запустите ${mine ? mine[0] : tx`программу`} и загрузите модель.`}${mine ? ` <button class="link s" data-url="${mine[3]}">${tx`Скачать ${mine[0]}`}</button>` : ''}</p>` : `<label class="f">${tx`Ключ`}<input type="password" id="key" autocomplete="off" placeholder="${cfg.has_key ? tx`Сохранён. Вставьте новый, чтобы заменить` : tx`Вставьте ключ`}"></label><div class="row"><button data-key>${tx`Сохранить ключ`}</button>${mine ? `<button class="link" data-url="${mine[3]}">${tx`Получить ключ`}</button>` : ''}${cfg.has_key ? `<button class="link" data-key-del>${tx`Удалить ключ`}</button>` : ''}</div><p class="mist s">${tx`Ключ лежит в хранилище паролей Windows, у каждого сервиса свой.`}</p>`}
      <label class="f">${tx`Модель`}${list.length ? `<select data-set="ai_model">${options(known.map(m => [esc(m), esc(m) || tx`Выберите модель`]), esc(cfg.ai_model))}</select>` : `<input data-set="ai_model" value="${esc(cfg.ai_model)}" placeholder="${tx`Название модели`}">`}</label>
      ${models.url === cfg.ai_url && models.error ? `<p class="note s">${esc(told(models.error))}</p>` : ''}<div class="row"><button data-models>${list.length ? tx`Обновить список моделей` : tx`Показать модели`}</button></div>${near ? '' : priceBox()}</section>
    <section><h2>${tx`Мой словарь`}</h2><p class="mist s">${tx`Имена и названия, которые всегда переводятся одинаково`}</p><div class="row"><button data-lexopen="settings">${ic('words')}${tx`Открыть словарь: ${num(cfg.glossary.length)}`}</button></div><label class="chk"><input type="checkbox" data-set="ready_words" ${cfg.ready_words ? 'checked' : ''}>${tx`Использовать готовые слова`}</label><p class="mist s">${tx`«Новая игра», «Продолжить», «Сохранить» и другие пункты меню переводятся сразу верно, без переводчика.`}</p></section>
    <section><h2>${tx`Память переводов`}</h2><label class="chk"><input type="checkbox" data-set="memory" ${cfg.memory ? 'checked' : ''}>${tx`Брать готовые переводы из других игр`}</label><p class="mist s">${tx`Одинаковые строки не переводятся дважды, а ваши правки действуют везде. Память лежит только на этом компьютере.`}</p><div class="row"><button data-memory>${tx`Очистить память`}</button><span class="mist s n" id="mem"></span></div></section>
    <section><h2>${tx`Программа`}</h2><label class="f">${tx`Язык программы`}<select data-ui>${options([['auto', tx`Авто, как в Windows`], ['ru', 'Русский'], ['en', 'English']], UI)}</select></label><label class="chk"><input type="checkbox" data-set="windowed" ${cfg.windowed ? 'checked' : ''}>${tx`Открывать игры в окне, а не на весь экран`}</label><label class="chk"><input type="checkbox" data-set="updates" ${cfg.updates ? 'checked' : ''}>${tx`Искать новую версию при запуске`}</label><div class="row"><button data-a="${UP.found ? 'update' : 'updateCheck'}">${UP.found ? tx`Обновить до ${UP.found.version}` : tx`Проверить обновления`}</button><span class="mist s">${tx`Сейчас версия ${UP.now}`}</span></div><p>${tx`Бесплатная, с открытым кодом, лицензия GPL-3.0.`}</p><div class="row"><button data-url="https://github.com/DezFix/OctopusBridge">${tx`Код на GitHub`}</button><button data-url="https://ko-fi.com/dezfix">${tx`Поддержать на Ko-fi`}</button></div></section></div>`;
  memoryShow();
}
/** Цена у каждой модели своя и часто меняется, поэтому её вписывает сам человек. */
const priceKey = () => `${(cfg.ai_url.split('://')[1] || cfg.ai_url).split(/[/?#]/)[0].toLowerCase()} ${cfg.ai_model}`;
function priceBox() {
  const p = cfg.ai_prices[priceKey()] || ['', ''], own = cfg.ai_url.includes('openrouter.ai');
  return `<div class="pick"><label class="f">${tx`Цена отправки, $`}<input data-price="0" inputmode="decimal" value="${p[0]}"></label><label class="f">${tx`Цена ответа, $`}<input data-price="1" inputmode="decimal" value="${p[1]}"></label></div><p class="mist s">${own ? tx`За миллион токенов. Можно не вписывать: OpenRouter сообщает цену сам.` : tx`За миллион токенов, есть на сайте сервиса. По ней программа скажет сумму до перевода.`}${cfg.spent[0] ? ' ' + tx`С запуска потрачено токенов: ${num(cfg.spent[0])} туда, ${num(cfg.spent[1])} обратно.` : ''}</p>`;
}
async function priceSet() {
  const v = [0, 1].map(i => $(`[data-price="${i}"]`).value.trim().replace(',', '.')), all = { ...cfg.ai_prices };
  if (v.every(x => x === '')) delete all[priceKey()];
  else if (v.every(x => x !== '' && +x >= 0)) all[priceKey()] = v.map(Number);
  else return;
  await setting('ai_prices', all);
}
async function memoryShow() { const n = await run('memory_size'); if (n !== undefined && $('#mem')) $('#mem').textContent = tx`Строк: ${num(n)}`; }
async function memoryClear() {
  if (await ask(tx`Очистить память переводов?`, tx`Переводы в самих играх останутся.`, tx`Очистить память`) && await run('memory_clear') !== undefined) memoryShow();
}
async function badAgain() {
  if (!await payOk(true)) return;
  const n = await run('translate_again', { id, who: null });
  if (n) toast(tx`Переводим заново: ${num(n)}`);
  tick();
}
/** Список моделей спрашиваем у самого сервиса: он всегда свежий. */
async function loadModels() {
  const url = cfg.ai_url;
  try { models = { url, list: await call('ai_models'), error: '' }; } catch (e) { models = { url, list: [], error: String(e) }; }
  if (url !== cfg.ai_url) return;
  if (!cfg.ai_model && isLocal(url) && models.list.length) await setting('ai_model', models.list[0]);
  if (shape === 'settings' && !LEX.on && !CAST.on && !DOC.on && !SCR.on) settings();
}
async function pickAi(url) {
  const p = [...CLOUD, ...LOCAL].find(x => x[1] === url), { has_key, ...old } = cfg;
  if (await run('set_settings', { value: { ...old, ai_url: url, ai_model: url === cfg.ai_url ? cfg.ai_model : p ? p[2] : '' } }) === undefined) return;
  cfg = await run('settings');
  settings();
  if (isLocal(url) || cfg.has_key) loadModels();
}
async function setting(name, value) {
  const { has_key, ...old } = cfg;
  if (await run('set_settings', { value: { ...old, [name]: value } }) !== undefined) cfg[name] = value;
  if (id && shape !== 'settings') {
    shape = '';
    const v = id;
    await tick();
    if (name === 'target' && st && !st.stats.total) { await run('scan', { id: v }); if (id === v) tick(); }
  } else if (shape === 'settings') { const el = $(`[data-set=${name}]`); if (el) el.value = cfg[name]; }
}

/* ── Нажатия ── */
const A = {
  home, settings: async () => { if (await leave()) { cfg = await run('settings') || cfg; settings(); } },
  update: updateAsk, updateCheck, zoom: zoomMenu, min: () => win().minimize(), max: () => win().toggleMaximize(), close: async () => { if (await leave()) win().close(); },
  back: () => { LEX.on = CAST.on = DOC.on = false; shape = ''; $('#foot').innerHTML = ''; tick(); },
  folder: async () => { const p = await window.__TAURI__.dialog.open({ directory: true, title: tx`Папка игры` }); if (p) add(p); },
  file: async () => { const p = await window.__TAURI__.dialog.open({ title: tx`Файл игры`, filters: [{ name: tx`Игра`, extensions: ['exe', 'html', 'htm'] }] }); if (p) add(p); },
  play: async () => { if (!await guardOk()) return; await run('play', { id }); tick(); },
  translate: async () => { if (!await payOk()) return; await run('translate_all', { id }); tick(); },
  stop: async () => { await run('cancel', { id }); toast(tx`Останавливаем. Готовое сохранено.`); },
  hide: async () => { if (await ask(tx`Убрать перевод из игры?`, tx`Игра снова будет на своём языке. Сам перевод останется в папке игры, его можно вернуть.`, tx`Убрать перевод`) && await run('set_shown', { id, on: false }) !== undefined) toast(tx`Перевод убран из игры`); tick(); },
  show: async () => { if (await run('set_shown', { id, on: true }) !== undefined) toast(tx`Перевод снова в игре`); tick(); },
  export: async () => { const p = await run('export', { id }); if (p) toast(tx`Сохранено: ${p}`); },
  reveal: () => run('show_folder', { id })
};
document.addEventListener('click', async e => {
  const b = e.target.closest('button');
  if (!b || b.closest('#menu')) return;
  const d = b.dataset, r = b.getBoundingClientRect();
  if (d.a) A[d.a](b);
  else if (d.open) openGame(d.open);
  else if (d.tab) openTab(d.tab);
  else if (d.cheat) { if (game.engine === 'rpgmaker' && (cheat === 'items' || cheat === 'party')) loadNames(); cheat = d.cheat; find = kindOf = ''; shape = ''; if (st.state) delete st.state[cheat]; tick(); }
  else if (d.f && TCOLS && b.closest('.chips')) { T.f = d.f; document.querySelectorAll('.chips [data-f]').forEach(x => x.setAttribute('aria-pressed', x === b)); reload(); }
  else if (d.filterOpen) { Object.assign(T, { f: d.filterOpen, q: '', place: '' }); openTab('text'); }
  else if ('place' in d) { T.place = ''; reload(); }
  else if ('unlock' in d) { if (await ask(tx`Открыть галерею и все сцены?`, tx`Игра запомнит их просмотренными навсегда, это не отменить.`, tx`Открыть`) && await send({ op: 'unlock' }) !== undefined) toast(tx`Готово. Откройте галерею в игре`); }
  else if (d.cmd) { await send(JSON.parse(d.cmd)); if (tab === 'saves') setTimeout(tick, 900); }
  else if (d.add) { const v = Math.max(0, +$('#gold').value + +d.add); $('#gold').value = v; send({ op: 'set', id: 'gold', value: v }); }
  else if ('join' in d) menu(r.left, r.bottom, party.others.length ? party.others.map(([k, n]) => [n || NO + k, () => send({ op: 'join', id: k })]) : [tx`Все герои уже в отряде`], true);
  else if ('skills' in d) send({ op: 'skills', id: hero });
  else if ('give' in d) { const l = items.show || [], n = l.length; if (n && await ask(tx`Выдать вещей: ${num(n)}?`, tx`Каждой станет 99 штук, снаряжения по одной.`, tx`Выдать`)) for (const x of l) if (x.value < (x.id[0] === 'i' ? 99 : 1)) await send({ op: 'item', id: x.id, value: x.id[0] === 'i' ? 99 : 1 }); }
  else if (d.zoom) zoomMap(+d.zoom ? M.zoom * (+d.zoom > 0 ? 1.25 : 0.8) : 0);
  else if ('screens' in d) menu(r.right - 220, r.bottom, screens(st.state?.main?.screens));
  else if ('new' in d) { const s = M.sel || [0, 0]; if (eventAt(...s)) toast(tx`Щёлкните по пустой клетке карты, событие появится на ней`); else newEvent(...s); }
  else if (d.url) window.__TAURI__.opener.openUrl(d.url);
  else if (d.ai) pickAi(d.ai);
  else if ('useAi' in d) { await setting('provider', 'ai'); settings(); }
  else if ('memory' in d) memoryClear();
  else if ('bad' in d) badAgain();
  else if ('models' in d) { b.disabled = true; await loadModels(); }
  else if ('check' in d) { b.disabled = true; const r = await run('check', { provider: cfg.provider }); if (r) toast(tx`Работает: The door is open, ${r}`); b.disabled = false; }
  else if ('key' in d) { const v = $('#key').value; if (v.trim() && await run('set_key', { key: v, deepl: false }) !== undefined) { cfg.has_key = true; settings(); toast(tx`Ключ сохранён`); loadModels(); } }
  else if ('dkey' in d) { const v = $('#dkey').value; if (v.trim() && await run('set_key', { key: v, deepl: true }) !== undefined) { cfg.has_deepl = true; settings(); toast(tx`Ключ сохранён`); } }
  else if ('dkeyDel' in d) { if (await run('set_key', { key: '', deepl: true }) !== undefined) { cfg.has_deepl = false; settings(); toast(tx`Ключ удалён`); } }
  else if ('keyDel' in d) { if (await run('set_key', { key: '', deepl: false }) !== undefined) { cfg.has_key = false; settings(); toast(tx`Ключ удалён`); } }
});
document.addEventListener('input', e => {
  const t = e.target;
  if (t.id === 'q') { T.q = t.value; clearTimeout(sheet.t); sheet.t = setTimeout(reload, 150); }
  else if (t.id === 'vq') { find = t.value; if ($('#g')) $('#g').scrollTop = 0; draw(); }
  else if (t.id === 'sq') draw();
});
document.addEventListener('change', async e => {
  const t = e.target, d = t.dataset;
  if (d.set === 'ai_url') pickAi(t.value.trim());
  else if ('ui' in d) {
    // Надписи собраны при загрузке, поэтому окно открываем заново на том же месте
    localStorage.setItem('ui', t.value);
    sessionStorage.setItem('back', id || '-');
    location.reload();
  }
  else if ('from' in d) setFrom(t.value);
  else if ('font' in d) setFont(t.value);
  else if ('locale' in d) { if (await run('set_locale', { id, to: t.value }) !== undefined) toast(tx`Язык сменится при следующем запуске игры`); shape = ''; tick(); }
  else if ('price' in d) priceSet();
  else if ('mouse' in d) { if (await run('set_mouse', { id, on: t.checked }) !== undefined) toast(t.checked ? tx`Мышь включится при следующем запуске игры` : tx`Мышь выключена`); shape = ''; tick(); }
  else if (d.set) { await setting(d.set, t.type === 'checkbox' ? t.checked : t.value); if (d.set === 'provider' && shape === 'settings') settings(); }
  else if ('kind' in d) { kindOf = t.value; draw(); }
  else if (d.show) { M.show[d.show] = t.checked; drawMap(); }
  else if ('follow' in d) { M.follow = t.checked; M.asked = 0; draw(); }
  else if ('gold' in d) send({ op: 'set', id: 'gold', value: +t.value });
  else if ('freezeGold' in d) send({ op: 'freeze', id: 'gold', on: t.checked, value: +$('#gold').value });
  else if (d.op) send({ op: d.op, value: +t.value });
  else if (d.range) send({ op: 'mode', id: d.range, value: +t.value });
  else if (d.mode) send(d.mode === 'noclip' && game.engine !== 'rgss' || ['renpy', 'godot', 'tyrano', 'unity'].includes(game.engine) ? { op: d.mode, value: t.checked } : { op: 'mode', id: d.mode, value: t.checked });
});
document.addEventListener('keydown', e => {
  if (e.key === 'Enter' && e.target.id === 'gold') return e.target.blur();
  // Клавиши браузера здесь ни к чему: обновление страницы сбросило бы окно
  if (e.key === 'F5' || (e.ctrlKey && ['KeyR', 'KeyP', 'KeyU', 'KeyG', 'KeyJ'].includes(e.code)) || (e.altKey && /Arrow(Left|Right)/.test(e.key))) e.preventDefault();
  if (e.ctrlKey && !e.altKey && ['Equal', 'NumpadAdd', 'Minus', 'NumpadSubtract', 'Digit0', 'Numpad0'].includes(e.code)) {
    e.preventDefault();
    if (/0$/.test(e.code)) zoomSet(100); else zoomStep(/Equal|Add/.test(e.code) ? 1 : -1);
  }
  if (e.ctrlKey && e.code === 'KeyF') { e.preventDefault(); const q = $('#main input[type=search]'); q?.focus(); q?.select(); }
  if (e.ctrlKey && id && /^Digit[1-9]$/.test(e.code) && TABS[game.engine][+e.code[5] - 1]) { e.preventDefault(); openTab(TABS[game.engine][+e.code[5] - 1]); }
});
addEventListener('wheel', e => {
  if (!e.ctrlKey) return;
  e.preventDefault();
  if (e.deltaY && !e.target.closest('#mapbox')) zoomStep(-e.deltaY);
}, { passive: false });
addEventListener('resize', zoomApply);
zoomApply();
addEventListener('resize', () => document.querySelectorAll('.grid').forEach(g => g._g && gridLines(g)));

(async () => {
  cfg = await run('settings');
  UP.now = await window.__TAURI__.app.getVersion();
  const back = sessionStorage.getItem('back');
  sessionStorage.removeItem('back');
  if (!back || back === '-') await home(); else await openGame(back);
  if (back) settings();
  const on = window.__TAURI__.event.listen, over = v => document.body.classList.toggle('over', v);
  on('tauri://drag-enter', () => over(true));
  on('tauri://drag-leave', () => over(false));
  on('tauri://drag-drop', e => { over(false); const p = e.payload.paths?.[0]; if (p) add(p); });
  on('update', e => updateStep(e.payload));
  if (cfg.updates) updateLook();
})();
