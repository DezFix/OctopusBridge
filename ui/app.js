'use strict';
/* Окно программы: шапка, вкладки, перевод, настройки. */
const call = (name, args) => window.__TAURI__.core.invoke(name, args);
const LANGS = [['ru', 'Русский'], ['uk', 'Украинский'], ['be', 'Белорусский'], ['kk', 'Казахский'], ['en', 'Английский'], ['de', 'Немецкий'], ['es', 'Испанский'], ['pt', 'Португальский'], ['fr', 'Французский'], ['pl', 'Польский'], ['tr', 'Турецкий']];
const SOURCES = [['auto', 'Определить сам'], ['en', 'Английский'], ['ja', 'Японский'], ['zh-CN', 'Китайский'], ['ko', 'Корейский'], ['de', 'Немецкий'], ['fr', 'Французский'], ['es', 'Испанский']];
const ENGINES = [['auto', 'Авто: быстро, бесплатно'], ['ai', 'ИИ: точнее, медленнее'], ['google', 'Только Google'], ['yandex', 'Только Яндекс'], ['bing', 'Только Bing']];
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
const TABS = { rpgmaker: ['home', 'text', 'cheats', 'map', 'files'], renpy: ['home', 'text', 'cheats', 'files'], godot: ['home', 'text', 'cheats', 'files'], twine: ['home', 'text', 'cheats', 'saves', 'files'] };
const TITLES = { home: 'Обзор', text: 'Перевод', cheats: 'Читы', map: 'Карта', files: 'Файлы', saves: 'Сохранения' };
const STATUS = { new: 'Ждёт', done: 'Готово', edited: 'Исправлено', skip: 'Пропущено', broken: 'Коды потеряны' };

let cfg = null, id = null, game = null, st = null, tab = 'home', shape = '', timer = 0;

function toast(t) {
  $('#toast').innerHTML = `<div>${esc(t)}</div>`;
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
const oct = p => `<div class="oct" role="img" aria-label="Готово ${p}%" style="--p:${p}"><b></b><b></b></div>`;
const options = (list, v) => list.map(([k, n]) => `<option value="${k}" ${k === v ? 'selected' : ''}>${n}</option>`).join('');
const pct = s => { const all = s.total - s.skipped; return all ? Math.floor(s.done / all * 100) : 0; };
const chips = (name, list, v) => `<div class="chips">${list.map(([k, n]) => `<button data-${name}="${k}" aria-pressed="${k === v}">${n}</button>`).join('')}</div>`;
const bar100 = p => `<div class="line"><i style="width:${p}%"></i></div>`;

/* ── Шапка окна ── */
const icon = d => `<svg viewBox="0 0 11 11" aria-hidden="true"><path d="${d}"/></svg>`;
function capbar(title, act = '', tabs = '', p = 100) {
  const html = `<button id="logo" data-a="home" title="Все игры">${oct(p)}<span>${esc(title)}</span></button>${tabs}<div class="drag" data-tauri-drag-region></div><div class="act">${act}</div>
    <button class="win" data-a="min" aria-label="Свернуть">${icon('M1 6h9')}</button><button class="win" data-a="max" aria-label="Развернуть">${icon('M1.5 1.5h8v8h-8z')}</button><button class="win x" data-a="close" aria-label="Закрыть">${icon('M1 1l9 9M10 1l-9 9')}</button>`;
  if (capbar.last !== html) { capbar.last = html; $('#head').innerHTML = html; }
}
const win = () => window.__TAURI__.window.getCurrentWindow();
const hint = t => { const h = $('#hint'); if (h && h.textContent !== t) h.textContent = t; };
function head() {
  const [cls, text] = st.connected ? ['on', 'Игра на связи'] : st.running ? ['wait', 'Игра запускается'] : ['', 'Игра не запущена'], p = pct(st.stats);
  capbar(st.title || game.name, `<span class="dot s ${cls}">${text}</span><button class="go" data-a="play" ${st.running ? 'disabled' : ''}>Играть</button><button data-a="settings">Настройки</button>`,
    `<div class="tabs" role="tablist">${TABS[game.engine].map(t => `<button role="tab" data-tab="${t}" aria-selected="${t === tab}">${TITLES[t]}</button>`).join('')}</div>`, p);
  const s = st.stats, html = `<span>${esc(game.label)}</span><span class="n">Переведено ${num(s.done)} из ${num(s.total - s.skipped)} (${p}%)</span>${st.busy ? `${bar100(p)}<span>${st.service ? 'Переводит ' + st.service : 'Переводим'}</span><button class="link" data-a="stop">Остановить</button>` : ''}${st.hidden ? '<span class="warn">Перевод убран из игры</span>' : ''}`;
  let f = $('#foot');
  if (!$('#hint')) { f.innerHTML = '<div id="fs" style="display:flex;gap:16px;align-items:center"></div><span id="hint"></span>'; head.foot = ''; }
  if (head.foot !== html) { head.foot = html; $('#fs').innerHTML = html; }
}
/** Меню на пустом месте: главное, что можно сделать отсюда. */
function appMenu() {
  if (!id) return [['Добавить папку игры', A.folder], ['Добавить exe или html', A.file], '-', ['Настройки', A.settings]];
  return [['Играть', A.play, { off: st?.running }], st?.busy ? ['Остановить перевод', A.stop] : ['Перевести игру', A.translate], '-', ...TABS[game.engine].map(t => [TITLES[t], () => openTab(t), { on: t === tab }]), '-', ['Открыть папку игры', A.reveal], ['Все игры', A.home], ['Настройки', A.settings]];
}

/* ── Главное меню ── */
async function home() {
  if (!await leave()) return;
  I.ev = null; id = game = st = null; shape = 'lib';
  clearTimeout(timer);
  capbar('OctopusBridge', '<button data-a="settings">Настройки</button>');
  $('#foot').innerHTML = '<span>Игру можно бросить прямо в это окно</span>';
  const list = await run('library') || [];
  if (id) return;
  $('#main').innerHTML = `<div class="home"><section class="drop">${oct(100)}<h1>Перетащите сюда игру</h1><p class="mist">Папку или exe. Ren'Py, RPG Maker MV и MZ, Godot, Twine: движок определится сам.</p><button class="go big" data-a="folder">Выбрать папку игры</button><button class="link" data-a="file">Выбрать exe или html</button></section><section class="pane"><div class="bar"><h2>Мои игры</h2><span class="mist s">${list.length || ''}</span></div><div id="g"></div></section></div>`;
  const forget = async g => { if (await ask(`Убрать «${g.name}» из списка?`, 'Файлы игры и перевод останутся на месте.', 'Убрать из списка') && await run('forget', { id: g.id }) !== undefined) home(); };
  const play = async g => { await openGame(g.id); if (id === g.id) A.play(); };
  grid($('#g'), 'games', [{ t: 'Игра', w: 'minmax(0,2fr)', k: 'name', html: g => `<b>${esc(g.name)}</b>` }, { t: 'Движок', w: 'minmax(0,1fr)', k: 'label', cls: 'mist' }, { t: 'Перевод', w: '200px', get: g => pct(g.stats), html: g => g.missing ? '<span class="warn">Файлы не найдены</span>' : g.stats.done ? `${bar100(pct(g.stats))}<span class="n">${pct(g.stats)}%</span>` : '<span class="mist">Нет</span>' }, { t: '', w: '96px', fixed: true, html: g => `<button class="link" data-open="${esc(g.id)}">Открыть</button>` }], list, {
    empty: 'Пока пусто. Добавьте первую игру, и она появится здесь.', open: g => openGame(g.id), menu: g => [['Открыть', () => openGame(g.id)], ['Играть', () => play(g), { off: g.missing }], ['Открыть папку', () => run('show_folder', { id: g.id }), { off: g.missing }], '-', ['Убрать из списка', () => forget(g)]]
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
  id = v; game = g; tab = 'home'; cheat = CHEATS[g.engine][0][0]; find = kindOf = ''; shape = ''; head.foot = ''; $('#foot').innerHTML = '';
  // Всё, что относилось к прошлой игре
  N = structuredClone(NAMES0); I.ev = null; I.sent = ''; I.tr.clear(); seenVals.clear();
  Object.assign(M, { list: null, id: 0, data: null, base: null, sel: null, asked: undefined, wait: false, gen: M.gen + 1, follow: true }); M.img.clear();
  Object.assign(X, { list: null, byName: null, wait: null, dir: '', q: '', kind: '', cur: null });
  Object.assign(T, { q: '', f: 'all', place: '', cur: null });
  if (g.engine === 'rpgmaker') loadNames();
  G.list = []; G.from = null;
  run('langs', { id: v }).then(r => { if (r && id === v) { Object.assign(G, r); draw(); } });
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
  const mine = id, want = { cheats: cheat, map: 'map', saves: 'saves' }[tab] || '';
  try { const s = await call('status', { id, want }); if (mine !== id || shape === 'settings') return; st = s; } catch (e) { toast(e); I.ev = null; return home(); }
  head();
  draw();
  clearTimeout(timer);
  timer = setTimeout(tick, st.busy || st.running ? 400 : 1500);
}
/** Перерисовываем, только когда меняется вид: иначе сбивается набор текста. */
function draw() {
  if (!st || shape === 'settings') return;
  const live = st.connected && st.state || {};
  ({ home: overview, text: sheet, cheats, map: mapView, files: filesView, saves })[tab](live);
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
const FONTS = [['', 'Заменять, если нет букв'], ['always', 'Всегда заменять'], ['off', 'Не менять']];
async function setFont(mode) {
  const v = id;
  let file = null;
  if (mode === 'own') {
    file = await window.__TAURI__.dialog.open({ title: 'Шрифт для перевода', filters: [{ name: 'Шрифт', extensions: ['ttf', 'otf', 'ttc'] }] });
    if (!file) { shape = ''; return draw(); }
  }
  const warn = await run('set_font', { id: v, mode, file });
  if (warn !== undefined) toast(warn || 'Шрифт выбран. Игра покажет его при следующем запуске');
  const r = await run('langs', { id: v });
  if (r && id === v) { Object.assign(G, r); shape = ''; draw(); }
}
const madeByAuthor = () => G.list.find(l => l.code === G.from && l.short && l.short === cfg.target);
async function setFrom(code) {
  const v = id;
  G.busy = true; draw();
  if (await run('set_from', { id: v, code }) !== undefined && id === v) { G.from = code; toast('Язык выбран. Переводы с других языков сохранены'); }
  G.busy = false;
  const r = await run('langs', { id: v });
  if (r && id === v) { Object.assign(G, r); overview.at = 0; shape = ''; tick(); }
}
function overview() {
  const s = st.stats, p = pct(s), left = s.fresh + s.broken, ready = !left && (s.done || s.total);
  const key = 'home' + JSON.stringify([st.busy, st.busy || s, st.error, st.hidden, st.running, cfg.target, cfg.provider, G]);
  if (paint(key, `<div class="split"><div class="side pad">${oct(p)}<h1 id="pc" class="n"></h1><p class="s" id="cn"></p>
    ${st.error ? `<p class="note s">${esc(st.error)}</p>` : ''}
    ${G.list.length > 1 ? `<label class="f">Язык игры, с которого переводим<select data-from ${st.busy || st.running || G.busy ? 'disabled' : ''}>${options(G.list.map(l => [l.code, esc(l.name)]), G.from)}</select></label><p class="mist s">${madeByAuthor() ? 'Этот перевод уже сделал автор игры, и программа включит его. Переведём только то, что он пропустил.' : 'Автор вложил несколько языков. Игра будет показывать выбранный, остальные не трогаем.'}</p>` : ''}
    <div class="pick"><label class="f">Перевести на<select data-set="target" ${st.busy ? 'disabled' : ''}>${options(LANGS, cfg.target)}</select></label><label class="f">Переводчик<select data-set="provider" ${st.busy ? 'disabled' : ''}>${options(ENGINES, cfg.provider)}</select></label></div>
    ${['renpy', 'godot'].includes(game.engine) ? `<label class="f">Шрифт в игре<select data-font ${st.running ? 'disabled' : ''}>${options([...FONTS, ...(G.font?.startsWith('font.') ? [[G.font, 'Свой файл']] : []), ['own', G.font?.startsWith('font.') ? 'Выбрать другой файл…' : 'Выбрать свой файл…']], G.font || '')}</select></label>` : ''}${cfg.provider === 'ai' ? '<div><button class="link" data-a="settings">Выбрать сервис и модель ИИ</button></div>' : ''}
    ${st.busy ? '<button class="big" data-a="stop">Остановить перевод</button>' : ready ? `<button class="go big" data-a="play" ${st.running ? 'disabled' : ''}>Играть</button>` : `<button class="go big" data-a="translate">${s.done ? 'Продолжить перевод' : 'Перевести игру'}</button>`}
    <div class="row">${s.done && !st.busy ? `<button data-a="translate">Поискать новый текст</button>` : ''}${game.engine === 'twine' ? (s.done ? '<button data-a="export">Сохранить отдельной игрой</button>' : '') : s.done ? `<button data-a="${st.hidden ? 'show' : 'hide'}">${st.hidden ? 'Вернуть перевод в игру' : 'Убрать перевод из игры'}</button>` : ''}<button data-a="reveal">Папка игры</button></div></div>
    <div class="pane grow"><div class="bar"><h2>Где в игре текст</h2><span class="mist s">Двойной щелчок открывает строки этого места</span><span class="grow"></span>${s.skipped ? `<button data-filter-open="skip">Служебные строки: ${num(s.skipped)}</button>` : ''}</div><div id="g"></div></div></div>`)) overview.at = 0;
  $('#main .oct').style.setProperty('--p', p);
  $('#pc').textContent = st.busy ? `Переводим: ${p}%` : ready ? 'Игра переведена' : s.done ? `Переведено ${p}%` : s.total ? 'Ещё не переведена' : 'Ищем текст';
  $('#cn').textContent = st.busy ? `${num(s.done)} из ${num(s.total - s.skipped)} строк. Уже можно играть: перевод появляется по ходу.` : ready ? `${num(s.done)} строк. Чего не было в файлах, переведётся по ходу игры.` : `${num(s.done)} из ${num(s.total - s.skipped)} строк готово.`;
  const list = list => list && $('#g') && tab === 'home' && grid($('#g'), 'places', [{ t: 'Место', k: 'name', w: 'minmax(0,1fr)' }, { t: 'Строк', w: '90px', num: true, k: 'n' }, { t: 'Готово', w: '90px', num: true, k: 'done' }, { t: 'Перевод', w: '180px', get: x => x.p, html: x => `${bar100(x.p)}<span class="n">${x.p}%</span>` }], list, { open: x => showPlace(x.name), menu: x => [['Показать строки', () => showPlace(x.name)]], empty: s.total ? 'Текста нет.' : 'Ищем текст в файлах игры.' });
  list(overview.of === id ? overview.list : []);
  // Большой список пересчитываем не чаще раза в две секунды и только если что-то изменилось
  const sig = id + JSON.stringify(s);
  if (overview.sig !== sig && Date.now() - overview.at > 2000 || !overview.at) {
    overview.at = Date.now(); overview.sig = sig;
    const mine = id;
    call('places', { id }).then(r => { if (id === mine) { overview.of = id; overview.list = r.map(([name, n, done]) => ({ id: name, name: name || 'Без места', n, done, p: Math.floor(done / n * 100) })); list(overview.list); } }, () => {});
  }
}
function showPlace(name) { Object.assign(T, { place: name, q: '', f: 'all' }); openTab('text'); }

/* ── Таблица перевода ── */
const T = { q: '', f: 'all', place: '', total: 0, rows: new Map(), cur: null, gen: 0, busy: new Set() };
const TCOLS = [{ t: '№', w: '62px', num: true, cls: 'mist', html: (x, n) => `<span>${n + 1}</span>` }, { t: 'Оригинал', k: 'src' }, { t: 'Перевод', k: 'tr', area: true, keep: true, set: saveRow }, { t: 'Место', w: '150px', k: 'place', cls: 'mist' }, { t: 'Статус', w: '112px', html: x => STATUS[x.status], cls: x => x.status }];
function sheet() {
  if (paint('text', `<div class="view"><div class="bar"><input id="q" type="search" aria-label="Поиск по строкам" placeholder="Найти в оригинале и переводе">${chips('f', [['all', 'Все'], ['new', 'Без перевода'], ['done', 'Готовые'], ['edited', 'Исправленные'], ['skip', 'Служебные']], T.f)}<button data-place id="pl"></button><span class="mist s n" id="count"></span></div><div id="g"></div><div class="full" id="full"></div></div>`)) {
    $('#q').value = T.q;
    reload();
  } else if (!$('#g')._g?.edit && T.was !== JSON.stringify(st.stats)) reload(true);
  T.was = JSON.stringify(st.stats);
}
function reload(keep) {
  T.gen++; T.busy.clear();
  if (!keep) { T.rows.clear(); T.cur = null; if ($('#g')._g) $('#g')._g.key = ''; }
  $('#pl').hidden = !T.place; $('#pl').textContent = `${T.place} ✕`; $('#pl').title = 'Показать строки всей игры';
  load(true);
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
    const gen = T.gen, r = await run('rows', { id, query: T.q, filter: T.f, place: T.place, from: pg * 100, count: 100 });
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
  grid(g, 'text' + T.f + T.q + T.place, TCOLS, { total: T.total, at: n => T.rows.get(n) }, { more: load, wait: T.busy.size, empty: 'Таких строк нет.', select: full, menu: rowActions, cls: () => '' });
  $('#count').textContent = `Строк: ${num(T.total)}`;
  full(T.rows.get(g._g.cur));
}
function rowActions(x) {
  return [['Перевести заново', () => again1(x)], ['Вставить оригинал', async () => { await saveRow(x, x.src); reload(true); }], ['Очистить перевод', async () => { await saveRow(x, ''); reload(true); }, { off: !x.tr }], '-', ['Копировать оригинал', () => copy(x.src)], ['Копировать перевод', () => copy(x.tr), { off: !x.tr }], ['Только это место', () => { T.place = x.place.split(', ')[0]; reload(); }]];
}
async function again1(x) { if (await run('translate_row', { id, row: x.i }) !== undefined) toast('Строка переведена заново'); reload(true); }
async function saveRow(x, text) {
  const s = await run('edit', { id, row: x.i, text });
  if (s) { x.tr = text; x.status = s; }
  if (s === 'broken') toast('В переводе не хватает кодов из оригинала');
}
function full(x) {
  const el = $('#full');
  if (!el) return;
  const html = x ? `<div><p>${esc(x.src)}</p><p class="mist s">${esc(x.place)}</p></div><div><p>${esc(x.tr)}</p>${x.status === 'broken' ? '<p class="warn s">Не хватает кодов игры, поэтому в игру строка не попадёт. Верните их из оригинала.</p>' : ''}</div>` : '<p class="mist">Выберите строку. Второй щелчок или Enter открывает правку, Enter ещё раз сохраняет и переходит ниже.</p>';
  if (el.dataset.h !== html) { el.dataset.h = html; el.innerHTML = html; }
}

/* ── Копии сохранений Twine ── */
async function saves() {
  const list = await run('saves', { id }) || [];
  if (tab !== 'saves' || shape === 'settings') return;
  paint('saves' + st.connected, `<div class="view"><div class="bar"><button class="go" data-cmd='{"op":"dump"}' ${st.connected ? '' : 'disabled'}>Сделать копию</button><span class="mist s">${st.connected ? 'Копия хранит все сохранения игры и лежит в её папке.' : 'Сначала запустите игру.'}</span></div><div id="g"></div></div>`);
  const back = async x => { if (await ask('Вернуть эту копию?', 'Нынешние сохранения игры будут заменены. Игра перезагрузится.', 'Вернуть копию') && await run('save_restore', { id, name: x.id }) !== undefined) toast('Копия возвращена'); };
  grid($('#g'), 'saves', [{ t: 'Копия', get: x => x.id, html: x => `<span>${new Date(x.id * 1000).toLocaleString('ru-RU', { dateStyle: 'long', timeStyle: 'short' })}</span>` }], list.map(s => ({ id: s })), { empty: 'Копий пока нет.', open: x => st.connected && back(x), menu: x => [['Вернуть', () => back(x), { off: !st.connected }]] });
}

/* ── Настройки ── */
function settings() {
  clearTimeout(timer);
  const back = id;
  shape = 'settings';
  capbar('Настройки', `<button class="go" data-a="${back ? 'back' : 'home'}">Готово</button>`);
  $('#foot').innerHTML = '<span>Настройки сохраняются сразу</span>';
  const near = isLocal(cfg.ai_url), mine = [...CLOUD, ...LOCAL].find(p => p[1] === cfg.ai_url), list = models.url === cfg.ai_url ? models.list : [];
  const set = l => `<div class="chips wrap">${l.map(p => `<button data-ai="${p[1]}" aria-pressed="${p[1] === cfg.ai_url}">${p[0]}</button>`).join('')}</div>`;
  const known = list.includes(cfg.ai_model) ? list : [cfg.ai_model, ...list];
  $('#main').innerHTML = `<div class="cols" style="grid-template-columns:repeat(auto-fit,minmax(270px,1fr))">
    <section><h2>Перевод</h2><label class="f">С какого языка<select data-set="source">${options(SOURCES, cfg.source)}</select></label><label class="f">На какой язык<select data-set="target">${options(LANGS, cfg.target)}</select></label><label class="f">Переводчик<select data-set="provider">${options(ENGINES, cfg.provider)}</select></label><p class="mist s">«Авто» перебирает Google, Яндекс и Bing: если один просит подождать, переводит следующий.</p><div class="row"><button data-check>Проверить переводчик</button></div></section>
    <section><h2>ИИ</h2>${cfg.provider === 'ai' ? '' : '<p class="mist s">Сейчас переводит не ИИ. <button class="link s" data-use-ai>Переводить через ИИ</button></p>'}
      <p class="s">Через интернет, нужен ключ</p>${set(CLOUD)}<p class="s">На своём компьютере, бесплатно</p>${set(LOCAL)}
      <label class="f">Адрес<input data-set="ai_url" value="${esc(cfg.ai_url)}"></label>
      ${near ? `<p class="mist s">Ключ не нужен. Запустите ${mine ? mine[0] : 'программу'} и загрузите модель.${mine ? ` <button class="link s" data-url="${mine[3]}">Скачать ${mine[0]}</button>` : ''}</p>` : `<label class="f">Ключ<input type="password" id="key" autocomplete="off" placeholder="${cfg.has_key ? 'Сохранён. Вставьте новый, чтобы заменить' : 'Вставьте ключ'}"></label><div class="row"><button data-key>Сохранить ключ</button>${mine ? `<button class="link" data-url="${mine[3]}">Получить ключ</button>` : ''}${cfg.has_key ? '<button class="link" data-key-del>Удалить ключ</button>' : ''}</div><p class="mist s">Ключ лежит в хранилище паролей Windows, у каждого сервиса свой.</p>`}
      <label class="f">Модель${list.length ? `<select data-set="ai_model">${options(known.map(m => [esc(m), esc(m) || 'Выберите модель']), esc(cfg.ai_model))}</select>` : `<input data-set="ai_model" value="${esc(cfg.ai_model)}" placeholder="Название модели">`}</label>
      ${models.url === cfg.ai_url && models.error ? `<p class="note s">${esc(models.error)}</p>` : ''}<div class="row"><button data-models>${list.length ? 'Обновить список моделей' : 'Показать модели'}</button></div></section>
    <section><h2>Свой словарь</h2><p class="mist s">Имена и слова, которые всегда переводятся одинаково. По одному на строку: Anna = Анна</p><textarea id="gloss" rows="8" aria-label="Словарь">${esc(cfg.glossary.map(p => p.join(' = ')).join('\n'))}</textarea></section>
    <section><h2>О программе</h2><p>Бесплатная, с открытым кодом, лицензия GPL-3.0.</p><div class="row"><button data-url="https://github.com/DezFix/OctopusBridge">Код на GitHub</button><button data-url="https://ko-fi.com/k_k">Поддержать на Ko-fi</button></div></section></div>`;
}
/** Список моделей спрашиваем у самого сервиса: он всегда свежий. */
async function loadModels() {
  const url = cfg.ai_url;
  try { models = { url, list: await call('ai_models'), error: '' }; } catch (e) { models = { url, list: [], error: String(e) }; }
  if (url !== cfg.ai_url) return;
  if (!cfg.ai_model && isLocal(url) && models.list.length) await setting('ai_model', models.list[0]);
  if (shape === 'settings') settings();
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
  home, settings: async () => { if (await leave()) settings(); },
  min: () => win().minimize(), max: () => win().toggleMaximize(), close: async () => { if (await leave()) win().close(); },
  back: () => { shape = ''; $('#foot').innerHTML = ''; tick(); },
  folder: async () => { const p = await window.__TAURI__.dialog.open({ directory: true, title: 'Папка игры' }); if (p) add(p); },
  file: async () => { const p = await window.__TAURI__.dialog.open({ title: 'Файл игры', filters: [{ name: 'Игра', extensions: ['exe', 'html', 'htm'] }] }); if (p) add(p); },
  play: async () => { await run('play', { id }); tick(); },
  translate: async () => { await run('translate_all', { id }); tick(); },
  stop: async () => { await run('cancel', { id }); toast('Останавливаем. Готовое сохранено.'); },
  hide: async () => { if (await ask('Убрать перевод из игры?', 'Игра снова будет на своём языке. Сам перевод останется в папке игры, его можно вернуть.', 'Убрать перевод') && await run('set_shown', { id, on: false }) !== undefined) toast('Перевод убран из игры'); tick(); },
  show: async () => { if (await run('set_shown', { id, on: true }) !== undefined) toast('Перевод снова в игре'); tick(); },
  export: async () => { const p = await run('export', { id }); if (p) toast('Сохранено: ' + p); },
  reveal: () => run('show_folder', { id })
};
document.addEventListener('click', async e => {
  const b = e.target.closest('button');
  if (!b || b.closest('#menu')) return;
  const d = b.dataset, r = b.getBoundingClientRect();
  if (d.a) A[d.a](b);
  else if (d.open) openGame(d.open);
  else if (d.tab) openTab(d.tab);
  else if (d.cheat) { if (cheat === 'items' || cheat === 'party') loadNames(); cheat = d.cheat; find = kindOf = ''; shape = ''; if (st.state) delete st.state[cheat]; tick(); }
  else if (d.f && TCOLS && b.closest('.chips')) { T.f = d.f; document.querySelectorAll('.chips [data-f]').forEach(x => x.setAttribute('aria-pressed', x === b)); reload(); }
  else if (d.filterOpen) { Object.assign(T, { f: d.filterOpen, q: '', place: '' }); openTab('text'); }
  else if ('place' in d) { T.place = ''; reload(); }
  else if ('unlock' in d) { if (await ask('Открыть галерею и все сцены?', 'Игра запомнит их просмотренными навсегда, это не отменить.', 'Открыть') && await send({ op: 'unlock' }) !== undefined) toast('Готово. Откройте галерею в игре'); }
  else if (d.cmd) { await send(JSON.parse(d.cmd)); if (tab === 'saves') setTimeout(tick, 900); }
  else if (d.add) { const v = Math.max(0, +$('#gold').value + +d.add); $('#gold').value = v; send({ op: 'set', id: 'gold', value: v }); }
  else if ('join' in d) menu(r.left, r.bottom, party.others.length ? party.others.map(([k, n]) => [n || '№' + k, () => send({ op: 'join', id: k })]) : ['Все герои уже в отряде'], true);
  else if ('skills' in d) send({ op: 'skills', id: hero });
  else if ('give' in d) { const l = items.show || [], n = l.length; if (n && await ask(`Выдать вещей: ${num(n)}?`, 'Каждой станет 99 штук, снаряжения по одной.', 'Выдать')) for (const x of l) if (x.value < (x.id[0] === 'i' ? 99 : 1)) await send({ op: 'item', id: x.id, value: x.id[0] === 'i' ? 99 : 1 }); }
  else if (d.zoom) zoomMap(+d.zoom ? M.zoom * (+d.zoom > 0 ? 1.25 : 0.8) : 0);
  else if ('screens' in d) menu(r.right - 220, r.bottom, screens(st.state?.main?.screens));
  else if ('new' in d) { const s = M.sel || [0, 0]; if (eventAt(...s)) toast('Щёлкните по пустой клетке карты, событие появится на ней'); else newEvent(...s); }
  else if (d.url) window.__TAURI__.opener.openUrl(d.url);
  else if (d.ai) pickAi(d.ai);
  else if ('useAi' in d) { await setting('provider', 'ai'); settings(); }
  else if ('models' in d) { b.disabled = true; await loadModels(); }
  else if ('check' in d) { b.disabled = true; const r = await run('check', { provider: cfg.provider }); if (r) toast(`Работает: The door is open, ${r}`); b.disabled = false; }
  else if ('key' in d) { const v = $('#key').value; if (v.trim() && await run('set_key', { key: v }) !== undefined) { cfg.has_key = true; settings(); toast('Ключ сохранён'); loadModels(); } }
  else if ('keyDel' in d) { if (await run('set_key', { key: '' }) !== undefined) { cfg.has_key = false; settings(); toast('Ключ удалён'); } }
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
  else if ('from' in d) setFrom(t.value);
  else if ('font' in d) setFont(t.value);
  else if (d.set) { await setting(d.set, t.value); if (d.set === 'provider' && shape === 'settings') settings(); }
  else if (t.id === 'gloss') setting('glossary', t.value.split('\n').map(l => l.split('=').map(s => s.trim())).filter(p => p.length === 2 && p[0] && p[1]));
  else if ('kind' in d) { kindOf = t.value; draw(); }
  else if (d.show) { M.show[d.show] = t.checked; drawMap(); }
  else if ('follow' in d) { M.follow = t.checked; M.asked = 0; draw(); }
  else if ('gold' in d) send({ op: 'set', id: 'gold', value: +t.value });
  else if ('freezeGold' in d) send({ op: 'freeze', id: 'gold', on: t.checked, value: +$('#gold').value });
  else if (d.op) send({ op: d.op, value: +t.value });
  else if (d.range) send({ op: 'mode', id: d.range, value: +t.value });
  else if (d.mode) send(d.mode === 'noclip' || ['renpy', 'godot'].includes(game.engine) ? { op: d.mode, value: t.checked } : { op: 'mode', id: d.mode, value: t.checked });
});
document.addEventListener('keydown', e => {
  if (e.key === 'Enter' && e.target.id === 'gold') return e.target.blur();
  // Клавиши браузера здесь ни к чему: обновление страницы сбросило бы окно
  if (e.key === 'F5' || (e.ctrlKey && ['KeyR', 'KeyP', 'KeyU', 'KeyG', 'KeyJ'].includes(e.code)) || (e.altKey && /Arrow(Left|Right)/.test(e.key))) e.preventDefault();
  if (e.ctrlKey && e.code === 'KeyF') { e.preventDefault(); const q = $('#main input[type=search]'); q?.focus(); q?.select(); }
  if (e.ctrlKey && id && /^Digit[1-9]$/.test(e.code) && TABS[game.engine][+e.code[5] - 1]) { e.preventDefault(); openTab(TABS[game.engine][+e.code[5] - 1]); }
});
addEventListener('wheel', e => { if (e.ctrlKey) e.preventDefault(); }, { passive: false });
addEventListener('resize', () => document.querySelectorAll('.grid').forEach(g => g._g && gridLines(g)));

(async () => {
  cfg = await run('settings');
  await home();
  const on = window.__TAURI__.event.listen, over = v => document.body.classList.toggle('over', v);
  on('tauri://drag-enter', () => over(true));
  on('tauri://drag-leave', () => over(false));
  on('tauri://drag-drop', e => { over(false); const p = e.payload.paths?.[0]; if (p) add(p); });
})();
