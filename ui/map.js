'use strict';
/* Карта: рисуется из файлов игры, поэтому работает и без запуска. Запущенная игра добавляет героя и живые события. */
const M = { list: null, id: 0, data: null, base: null, img: new Map(), zoom: 0.5, sel: null, follow: true, show: { events: true, pass: false, grid: false }, place: null, gen: 0 };
const fileUrl = f => `http://obfile.localhost/${encodeURIComponent(id)}/${f.pack ? encodeURIComponent(f.pack) : '-'}/${encodeURIComponent(f.path)}?v=${X.rev}`;
/** Картинка игры по имени без расширения: у разных игр оно png, png_ или rpgmvp. */
function picture(path) {
  const k = path.toLowerCase();
  if (!M.img.has(k)) {
    const f = X.byName?.get(k), box = { img: null };
    box.ready = f ? new Promise(done => { const i = new Image(); i.onload = () => { box.img = i; done(); if (tab === 'map') drawMap(); }; i.onerror = () => done(); i.src = fileUrl(f); }) : Promise.resolve();
    M.img.set(k, box);
  }
  return M.img.get(k);
}
async function loadMaps() {
  await loadFiles();
  M.list = await run('maps', { id }) || [];
  N.maps = M.list.map(m => [m.id, m.name]);
}
async function loadMap(map, keep) {
  const gen = ++M.gen, d = await run('map', { id, map });
  if (gen !== M.gen || !d) return;
  const old = M.id;
  M.id = map; M.data = d; M.sel = keep ? M.sel : null;
  if (!keep) { M.base = null; I.ev = null; }
  const m = d.map, back = m.parallaxShow && m.parallaxName ? picture('img/parallaxes/' + m.parallaxName) : null, sheets = (d.sheets || []).map(n => n ? picture('img/tilesets/' + n) : null);
  await Promise.all([...sheets, back].map(x => x?.ready));
  if (gen !== M.gen) return;
  if (!keep || old !== map) M.base = bake(d, sheets.map(x => x?.img), back?.img);
  M.sheets = sheets.map(x => x?.img);
  M.lost = [...sheets, back].filter(x => x && !x.img).length;
  if (tab === 'map') { draw(); drawMap(); }
}
const mapEvents = () => (M.data?.map.events || []).filter(Boolean);
const goes = e => e.pages.some(p => p.list.some(c => c.code === 201));
const own = e => goes(e) ? 'move' : e.pages.some(p => p.trigger > 2) ? 'auto' : '';
/** Где событие сейчас: в запущенной игре оно могло уйти. */
function where(e) { const l = liveHere()?.events.find(x => x[0] === e.id); return l ? { x: l[1], y: l[2], page: l[3], gone: !!l[4] } : { x: e.x, y: e.y, page: 0, gone: false }; }
const liveNow = () => st?.connected ? st.state?.live : null;
const liveHere = () => { const l = liveNow(); return l && l.id === M.id ? l : null; };

function mapView(live) {
  if (!M.list) { paint('mapw', `<p class="empty">${tx`Открываем карты.`}</p>`); if (!M.wait) { M.wait = true; const g = id; loadMaps().then(() => { M.wait = false; if (id === g && tab === 'map') draw(); }); } return; }
  const L = live.live;
  if (!M.list.length) return paint('map0', `<p class="empty">${tx`Список карт в файлах игры не нашёлся.`}</p>`);
  if (paint('map', `<div class="split"><div class="pane" ${wide('maps', 280)}><div class="bar"><input id="vq" type="search" aria-label="${tx`Найти карту`}" placeholder="${tx`Найти карту`}"></div><div id="g"></div></div>${grip(1)}
    <div class="pane grow"><div class="bar"><button data-zoom="-1" aria-label="${tx`Мельче`}">−</button><button data-zoom="0" id="mz" title="${tx`Вся карта`}"></button><button data-zoom="1" aria-label="${tx`Крупнее`}">+</button>
      ${[['events', tx`События`], ['pass', tx`Стены`], ['grid', tx`Сетка`]].map(([k, n]) => `<label class="chk"><input type="checkbox" data-show="${k}" ${M.show[k] ? 'checked' : ''}>${n}</label>`).join('')}<label class="chk"><input type="checkbox" data-follow ${M.follow ? 'checked' : ''}>${tx`За героем`}</label><span class="grow"></span><span class="warn s" id="lost"></span><button data-screens id="mscr">${ic('app')}${tx`Экраны игры`}</button></div>
      <div class="mapbox" id="mapbox" tabindex="0" data-menu="map" aria-label="${tx`Карта`}"><canvas id="map"></canvas><div id="mapsize"></div></div></div>
    ${grip(-1)}<div class="pane" id="ins" ${wide('ins', 430)}></div></div>`)) {
    $('#vq').value = find; I.last = '';
    const b = $('#mapbox');
    b.onscroll = drawMap;
    b.onwheel = e => { if (e.ctrlKey) { e.preventDefault(); zoomMap(M.zoom * (e.deltaY < 0 ? 1.25 : 0.8), e.offsetX, e.offsetY); } };
    new ResizeObserver(() => { if (b.isConnected) drawMap(); }).observe(b);
  }
  if (L && M.follow && L.id !== M.id && M.asked !== L.id && !dirty()) { M.asked = L.id; loadMap(L.id); }
  else if (!M.id && M.asked === undefined) { M.asked = M.list[0].id; loadMap(M.list[0].id); }
  const mark = L?.id;
  const maps = M.list.filter(m => match(m.name, m.id));
  const go = async x => { if (x.id === M.id || !await leave()) return; M.follow = false; $('[data-follow]').checked = false; loadMap(x.id); };
  grid($('#g'), 'maps', [{ t: NO, w: '48px', num: true, k: 'id', cls: 'mist' }, { t: tx`Карта`, k: 'name', html: x => `<span style="padding-left:${find ? 0 : x.depth * 10}px" class="${x.id === mark ? 'ok' : ''}">${x.id === M.id ? '<b>' : ''}${esc(x.name || tx`без названия`)}${x.id === M.id ? '</b>' : ''}</span>` }], maps, { select: go, menu: x => [[tx`Открыть`, () => go(x)], [tx`Перенести героя сюда`, async () => { await go(x); jumpInto(x.id); }, { off: !L?.on }]] });
  $('#mscr').disabled = !L?.on;
  $('#lost').textContent = M.lost ? tx`Не открылись картинки: ${M.lost}` : '';
  if (I.ev && I.map) inspector($('#ins'), live); else eventList($('#ins'), L);
  drawMap();
}
/** Первая клетка, где можно стоять: ближе к середине карты. */
async function jumpInto(map) {
  const d = map === M.id ? M.data : await run('map', { id, map });
  if (!d) return;
  const { width: w, height: h } = d.map, all = [];
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (passable(d, x, y)) all.push([Math.abs(x - w / 2) + Math.abs(y - h / 2), x, y]);
  all.sort((a, b) => a[0] - b[0]);
  if (all.length) send({ op: 'teleport', map, x: all[0][1], y: all[0][2] }); else toast(tx`На этой карте негде стоять`);
}
function eventList(host, L) {
  const list = mapEvents(), key = 'list' + M.id;
  if (host._k !== key) {
    host._k = key;
    host.innerHTML = `<div class="bar"><h2 class="grow">${tx`События карты`}</h2><button data-new ${M.data ? '' : 'disabled'}>${ic('plus')}${tx`Новое событие`}</button></div><div id="g4"></div><p class="mist s" style="padding:6px 8px">${tx`Щелчок открывает событие. На карте: двойной щелчок переносит героя, правая кнопка показывает действия.`}</p>`;
  }
  const rows = list.map(e => { const w = where(e); return { id: e.id, e, name: say(e.name), x: w.x, y: w.y, kind: goes(e) ? tx`Переход` : TRIGGER[e.pages[0].trigger].split(',')[0], pages: e.pages.length, gone: w.gone }; });
  grid($('#g4'), 'mapevents' + M.id, [{ t: NO, w: '46px', num: true, k: 'id', cls: 'mist' }, { t: tx`Название`, w: 'minmax(0,1.3fr)', k: 'name' }, { t: 'X', w: '40px', num: true, k: 'x' }, { t: 'Y', w: '40px', num: true, k: 'y' }, { t: tx`Запуск`, k: 'kind', cls: 'mist' }, { t: tx`Стр.`, w: '44px', num: true, k: 'pages', cls: 'mist' }], rows, {
    empty: M.data ? tx`На этой карте нет событий.` : tx`Выберите карту.`, select: x => pickEvent(x.e, true), menu: x => eventMenu(x.e)
  });
}
async function pickEvent(e, center) {
  if (I.ev?.id === e.id && I.map === M.id) return;
  if (!await leave()) return;
  const w = where(e);
  M.sel = [w.x, w.y];
  openEvent(M.id, e, M.data.changed, Math.max(0, Math.min(w.page, e.pages.length - 1)));
  if (center) scrollTo2(w.x, w.y);
  draw();
}
function scrollTo2(x, y) {
  const b = $('#mapbox'), z = cell();
  if (b) b.scrollTo({ left: (x + 0.5) * z - b.clientWidth / 2, top: (y + 0.5) * z - b.clientHeight / 2 });
}
const cell = () => (M.data?.tile || 48) * M.zoom;
function zoomMap(z, ox, oy) {
  const b = $('#mapbox'), m = M.data?.map, src = M.data?.tile || 48;
  if (!m) return;
  if (!z) z = Math.min(b.clientWidth / (m.width * src), b.clientHeight / (m.height * src));
  const old = cell(), cx = ox ?? b.clientWidth / 2, cy = oy ?? b.clientHeight / 2, px = (b.scrollLeft + cx) / old, py = (b.scrollTop + cy) / old;
  M.zoom = Math.max(4 / src, Math.min(2, z));
  drawMap();
  b.scrollLeft = px * cell() - cx; b.scrollTop = py * cell() - cy;
  drawMap();
}
/** Рисуем только видимый кусок: карта бывает в десять тысяч точек шириной. */
function drawMap() {
  const b = $('#mapbox'), c = $('#map');
  if (!b || !M.data || !M.base) return;
  const m = M.data.map, z = cell(), W = m.width * z, H = m.height * z, k = devicePixelRatio, src = M.data.tile;
  Object.assign($('#mapsize').style, { width: W + 'px', height: Math.max(0, H - b.clientHeight) + 'px' });
  const vw = b.clientWidth, vh = b.clientHeight;
  if (c.width !== Math.round(vw * k) || c.height !== Math.round(vh * k)) { c.width = Math.round(vw * k); c.height = Math.round(vh * k); Object.assign(c.style, { width: vw + 'px', height: vh + 'px' }); }
  const g = c.getContext('2d'), ox = b.scrollLeft, oy = b.scrollTop, f = M.base.z / z;
  g.setTransform(k, 0, 0, k, 0, 0);
  g.fillStyle = '#05041a'; g.fillRect(0, 0, vw, vh);
  const w = Math.min(vw, W - ox), h = Math.min(vh, H - oy), layer = i => { if (w > 0 && h > 0) g.drawImage(i, ox * f, oy * f, w * f, h * f, 0, 0, w, h); };
  g.imageSmoothingEnabled = M.zoom < 1;
  layer(M.base.low);
  const L = liveHere(), list = mapEvents().map(e => ({ e, ...where(e) })).filter(x => !x.gone), X0 = Math.floor(ox / z) - 2, Y0 = Math.floor(oy / z) - 2, X1 = X0 + vw / z + 4, Y1 = Y0 + vh / z + 4;
  const seen = list.filter(({ x, y }) => x >= X0 && x <= X1 && y >= Y0 && y <= Y1).sort((a, b) => a.y - b.y);
  const body = (name, i, dir, pat, x, y) => { const p = name && picture('img/characters/' + name).img; if (p) sprite(g, p, name, i, dir, pat, x * z - ox, y * z - oy, z, src); return !!p; };
  if (M.show.events) for (const s of seen) {
    const im = (s.e.pages[s.page] || (L ? null : s.e.pages[0]))?.image;
    if (im?.characterName) body(im.characterName, im.characterIndex, im.direction, im.pattern, s.x, s.y);
    else if (im?.tileId) tile(g, M.sheets || [], im.tileId, s.x * z - ox, s.y * z - oy, z, src, M.data.flags || []);
  }
  if (L) body(L.sprite?.[0], L.sprite?.[1] || 0, L.dir, 1, L.x, L.y);
  layer(M.base.high);
  if (M.show.pass) { g.fillStyle = 'rgba(232,60,90,.38)'; for (let y = Math.max(0, Y0); y < Math.min(m.height, Y1); y++) for (let x = Math.max(0, X0); x < Math.min(m.width, X1); x++) if (!passable(M.data, x, y)) g.fillRect(x * z - ox, y * z - oy, z, z); }
  if (M.show.grid && z >= 8) { g.strokeStyle = 'rgba(180,182,230,.28)'; g.lineWidth = 1; g.beginPath(); for (let x = Math.max(0, X0); x <= Math.min(m.width, X1); x++) { g.moveTo(Math.round(x * z - ox) + .5, -oy); g.lineTo(Math.round(x * z - ox) + .5, H - oy); } for (let y = Math.max(0, Y0); y <= Math.min(m.height, Y1); y++) { g.moveTo(-ox, Math.round(y * z - oy) + .5); g.lineTo(W - ox, Math.round(y * z - oy) + .5); } g.stroke(); }
  const box = (x, y, col, lw) => { g.strokeStyle = col; g.lineWidth = lw; g.strokeRect(x * z - ox + lw / 2 + .5, y * z - oy + lw / 2 + .5, z - lw - 1, z - lw - 1); };
  if (M.show.events) for (const s of seen) box(s.x, s.y, { move: '#ffc27a', auto: '#c9a6ff', '': '#b4b6e6' }[own(s.e)], z > 20 ? 1.5 : 1);
  if (L) { box(L.x, L.y, '#ff5fa0', Math.max(2, z / 12)); }
  const sel = I.ev && I.map === M.id ? [where(I.ev).x, where(I.ev).y] : M.sel;
  if (sel) box(sel[0], sel[1], '#26e0e0', Math.max(2, z / 14));
  const t = Math.round(M.zoom * 100) + '%';
  if ($('#mz').textContent !== t) $('#mz').textContent = t;
}
function cellAt(e) {
  const b = $('#mapbox'), r = b.getBoundingClientRect(), z = cell(), m = M.data?.map;
  if (!m) return null;
  const x = Math.floor((e.clientX - r.left + b.scrollLeft) / z), y = Math.floor((e.clientY - r.top + b.scrollTop) / z);
  return x >= 0 && y >= 0 && x < m.width && y < m.height ? [x, y] : null;
}
const eventAt = (x, y) => mapEvents().filter(e => { const w = where(e); return w.x === x && w.y === y && !w.gone; }).pop();
const teleport = (x, y) => send({ op: 'teleport', map: M.id, x, y });
function eventMenu(e) {
  const L = liveNow(), here = liveHere(), w = where(e), off = { off: !L?.on }, on = here ? here.self : [];
  return [`${e.id}. ${say(e.name)}`, [tx`Открыть`, () => pickEvent(e), { key: tx`Щелчок` }], [tx`Запустить сцену`, e.pages.map((p, i) => [tx`Страница ${i + 1}${here && w.page === i ? tx` (работает сейчас)` : ''}`, () => send({ op: 'list', list: p.list, event: here ? e.id : 0 })]), { off: !L?.on || L.busy }], [tx`Перенести героя к нему`, () => teleport(w.x, w.y), off], '-',
    [tx`Подвинуть в игре`, () => { M.place = { e }; toast(tx`Щёлкните по клетке, куда поставить событие`); }, { off: !here?.on }], [tx`Стереть до перезахода на карту`, () => send({ op: 'erase', id: e.id }), { off: !here?.on }],
    [tx`Личные переключатели`, ['A', 'B', 'C', 'D'].map(k => [k + (on.includes(`${e.id},${k}`) ? tx`: включён` : tx`: выключен`), () => send({ op: 'self', map: M.id, event: e.id, id: k, value: !on.includes(`${e.id},${k}`) })]), { off: !here }], '-',
    [tx`Копировать событие`, () => { M.clip = structuredClone(e); toast(tx`Событие скопировано. Вставьте его правой кнопкой на пустой клетке`); }], [tx`Удалить из игры`, () => dropEvent(e)]];
}
MENUS.map = e => {
  const at = cellAt(e);
  if (!at) return [];
  const [x, y] = at, ev = M.show.events && eventAt(x, y), L = liveNow();
  if (ev) return eventMenu(ev);
  M.sel = at; if (!dirty()) I.ev = null; draw();
  return [tx`Клетка ${x}, ${y}`, [tx`Перенести героя сюда`, () => teleport(x, y), { off: !L?.on, key: tx`Двойной щелчок` }], '-', [tx`Новое событие`, () => newEvent(x, y)], [tx`Вставить событие`, () => newEvent(x, y, M.clip), { off: !M.clip }], '-', [tx`Обновить карту в игре`, () => send({ op: 'reload' }), { off: !L?.on }], [tx`Экраны игры`, screens(st.state?.main?.screens), { off: !L?.on }]];
};
async function newEvent(x, y, from) {
  if (!await leave()) return;
  const list = M.data.map.events;
  let n = list.findIndex((e, i) => i > 0 && !e);
  if (n < 0) n = Math.max(1, list.length);
  const page = { conditions: { actorId: 1, actorValid: false, itemId: 1, itemValid: false, selfSwitchCh: 'A', selfSwitchValid: false, switch1Id: 1, switch1Valid: false, switch2Id: 1, switch2Valid: false, variableId: 1, variableValid: false, variableValue: 0 }, directionFix: false,
    image: { characterIndex: 0, characterName: '', direction: 2, pattern: 1, tileId: 0 }, list: [cmd(0, 0)], moveFrequency: 3, moveRoute: { list: [cmd(0, 0)].map(({ code, parameters }) => ({ code, parameters })), repeat: true, skippable: false, wait: false }, moveSpeed: 3, moveType: 0, priorityType: 1, stepAnime: false, through: false, trigger: 0, walkAnime: true };
  const ev = { ...(from ? structuredClone(from) : { name: `EV${String(n).padStart(3, '0')}`, note: '', pages: [page] }), id: n, x, y };
  // Пока не записано, событие живёт только здесь
  openEvent(M.id, ev, M.data.changed); I.was = 'новое'; M.sel = [x, y];
  toast(tx`Добавьте команды и нажмите «Записать в игру»`); draw();
}
async function dropEvent(e) {
  if (!await ask(tx`Удалить событие «${say(e.name)}»?`, tx`Оно исчезнет из файла карты. Исходный файл сохранится, его можно вернуть.`, tx`Удалить`)) return;
  if (I.was === 'новое' && I.ev?.id === e.id) { I.ev = null; return draw(); }
  const map = I.ev ? I.map : M.id;
  if (await run('event_save', { id, map, index: e.id, event: null }) === undefined) return;
  I.ev = null;
  await loadMap(map, true);
  await refreshLive(map);
  toast(tx`Событие удалено`); draw();
}
let pan = null;
document.addEventListener('pointerdown', e => {
  const b = e.target.closest?.('#mapbox');
  if (!b || e.button > 1 || e.offsetX > b.clientWidth + b.scrollLeft && e.target === b) return;
  pan = { x: e.clientX, y: e.clientY, l: b.scrollLeft, t: b.scrollTop, b, go: false, id: e.pointerId, left: e.button === 0 };
  if (e.button === 1) e.preventDefault();
});
document.addEventListener('pointermove', e => {
  if (pan) {
    const dx = e.clientX - pan.x, dy = e.clientY - pan.y;
    if (!pan.go && Math.hypot(dx, dy) > 5) { pan.go = true; pan.b.classList.add('pan'); }
    if (pan.go) { pan.b.scrollLeft = pan.l - dx; pan.b.scrollTop = pan.t - dy; }
  }
  if (tab === 'map' && e.target.closest?.('#mapbox')) {
    const at = cellAt(e), ev = at && eventAt(...at);
    hint(at ? `${at[0]}, ${at[1]}${ev ? `: ${ev.id}. ${say(ev.name)}${goes(ev) ? tx`, переход` : ''}` : passable(M.data, ...at) ? '' : tx`: не пройти`}` : '');
  }
});
document.addEventListener('pointerup', async e => {
  const p = pan;
  pan = null;
  if (!p) return;
  p.b.classList.remove('pan');
  if (p.go || !p.left || !p.b.isConnected) return;
  const at = cellAt(e);
  if (!at) return;
  if (M.place) { send({ op: 'locate', id: M.place.e.id, x: at[0], y: at[1] }); M.place = null; return; }
  const ev = M.show.events && eventAt(...at);
  if (ev) return pickEvent(ev);
  if (!await leave()) return;
  I.ev = null; M.sel = at; draw();
});
document.addEventListener('dblclick', e => { if (e.target.closest('#mapbox')) { const at = cellAt(e); if (!at) return; if (liveNow()?.on) teleport(...at); else toast(tx`Чтобы перенести героя, запустите игру и выйдите на карту`); } });
document.addEventListener('keydown', e => {
  if (e.target.id !== 'mapbox') return;
  if (e.key === 'Escape') { M.place = null; }
  else if (e.key === '+' || e.key === '=') zoomMap(M.zoom * 1.25); else if (e.key === '-') zoomMap(M.zoom * 0.8);
});
