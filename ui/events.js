'use strict';
/* Событие: что в нём происходит, запуск в игре, правка и запись в файл. */
const TRIGGER = [tx`Кнопка действия`, tx`Герой коснулся`, tx`Событие коснулось`, tx`Само, останавливает игру`, tx`Само, в фоне`], LAYER = [tx`Под героем`, tx`Наравне с героем`, tx`Над героем`], MOVE = [tx`Стоит`, tx`Случайно`, tx`Идёт к герою`, tx`Свой маршрут`];
const COMMON = [tx`Только по вызову`, tx`Само, останавливает игру`, tx`Само, в фоне`];
const I = { map: 0, ev: null, was: '', page: 0, cur: 0, changed: false, tr: new Map(), sent: '', clip: null, undo: [] };
const dirty = () => !!I.ev && JSON.stringify(I.ev) !== I.was;
/** Несохранённую правку нельзя потерять молча. */
async function leave() {
  if (!dirty()) return true;
  if (!await ask(tx`Бросить правку события?`, tx`Изменения ещё не записаны в игру и пропадут.`, tx`Бросить`)) return false;
  drop();
  return true;
}
function openEvent(map, ev, changed, page = 0) {
  Object.assign(I, { map, ev: ev && structuredClone(ev), was: JSON.stringify(ev), page, cur: 0, changed, last: '', undo: [] });
}
/** Вернуть записанное. Новое событие ещё не записано, поэтому просто исчезает. */
function drop() { I.ev = I.was === 'новое' ? null : JSON.parse(I.was); I.undo = []; }
const pageOf = () => I.map ? I.ev.pages[I.page] : I.ev;
const say = s => I.tr.get(String(s).trim()) || s;
async function translateList(list) {
  const want = new Set();
  const add = s => { s = String(s ?? '').trim(); if (s && !I.tr.has(s)) want.add(s); };
  list.forEach((c, i) => { if (c.code === 101) { add(tailText(list, i)); add(c.parameters[4]); } else if (c.code === 105) add(tailText(list, i)); else if (c.code === 102) c.parameters[0].forEach(add); });
  if (!want.size) return;
  const all = [...want];
  all.forEach(s => I.tr.set(s, ''));
  const r = await run('lookup', { id, list: all });
  r?.forEach((t, i) => I.tr.set(all[i], t || ''));
  I.last = '';
  draw();
}
/** Условия страницы: [включено?, вид, чего ждёт, как выполнить]. */
const NEED = [
  { v: 'switch1Valid', t: tx`Переключатель`, id: 'switch1Id', kind: 'switches', key: c => 's' + c.switch1Id, ok: (c, x) => x === true, now: x => x ? tx`вкл` : tx`выкл`, set: c => ({ op: 'set', id: 's' + c.switch1Id, value: true }) },
  { v: 'switch2Valid', t: tx`И ещё один`, id: 'switch2Id', kind: 'switches', key: c => 's' + c.switch2Id, ok: (c, x) => x === true, now: x => x ? tx`вкл` : tx`выкл`, set: c => ({ op: 'set', id: 's' + c.switch2Id, value: true }) },
  { v: 'variableValid', t: tx`Переменная ≥`, id: 'variableId', kind: 'vars', val: 'variableValue', key: c => 'v' + c.variableId, ok: (c, x) => x >= c.variableValue, now: x => x, set: c => ({ op: 'set', id: 'v' + c.variableId, value: c.variableValue }) },
  { v: 'selfSwitchValid', t: tx`Личный`, id: 'selfSwitchCh', self: true },
  { v: 'itemValid', t: tx`Есть предмет`, id: 'itemId', kind: 'items', key: c => 'i' + c.itemId, ok: (c, x) => x > 0, now: x => x, set: c => ({ op: 'item', id: 'i' + c.itemId, value: 1 }) },
  { v: 'actorValid', t: tx`Герой в отряде`, id: 'actorId', kind: 'actors', key: c => 'p' + c.actorId, ok: (c, x) => x === true, now: x => x ? tx`да` : tx`нет`, set: c => ({ op: 'join', id: c.actorId }) }
];
const conds = () => I.map ? pageOf().conditions : { switch1Valid: I.ev.trigger > 0, switch1Id: I.ev.switchId };
const needs = () => NEED.filter(n => conds()?.[n.v]);

function inspector(host, live) {
  const L = live.live, on = st.connected && !!L, here = on && L.id === I.map, ready = on && L.on;
  const watch = I.ev ? needs().filter(n => n.key).map(n => n.key(conds())) : [];
  const want = JSON.stringify([I.map, watch]);
  if (!st.connected) I.sent = '';
  else if (I.sent !== want && I.ev) { I.sent = want; send({ op: 'look', map: I.map }); send({ op: 'watch', ids: watch }); }
  if (!I.ev) { host.innerHTML = ''; host._k = ''; return; }
  const spot = here && L.events.find(e => e[0] === I.ev.id), self = on ? L.self : [];
  const key = JSON.stringify([I.map, I.ev.id, I.page, on, ready, L?.busy, spot && [spot[3], spot[4]], live.watch, self, I.changed]);
  if (host._k === key && I.last === 'ok') return;
  // Пока человек печатает в условии, форму под ним не меняем
  if (host._k && host.contains(document.activeElement) && document.activeElement.matches('input:not([type=checkbox]),select')) return;
  host._k = key; I.last = 'ok';
  const ev = I.ev, pg = pageOf(), list = pg.list, c = conds() || {}, w = live.watch || {};
  const selfOn = ch => self.includes(`${ev.id},${ch}`);
  const row = n => {
    const have = c[n.v], x = n.key && w[n.key(c)], good = n.self ? selfOn(c.selfSwitchCh) : n.ok?.(c, x);
    if (!I.map && n.v !== 'switch1Valid') return '';
    return `<div class="c ${have ? '' : 'off'}"><label class="chk"><input type="checkbox" data-need="${n.v}" ${have ? 'checked' : ''} ${I.map ? '' : 'disabled'}>${n.t}</label>${have ? `<select data-need="${n.id}" aria-label="${n.t}">${n.self ? ['A', 'B', 'C', 'D'].map(k => `<option ${k === c[n.id] ? 'selected' : ''}>${k}</option>`).join('') : choices(n.kind).map(([k, t]) => `<option value="${k}" ${k === c[n.id] ? 'selected' : ''}>${esc(t)}</option>`).join('')}</select>${n.val ? `<input type="number" data-need="${n.val}" value="${c[n.val]}" aria-label="${tx`Значение`}">` : ''}${on && (n.self || x !== undefined) ? `<b class="${good ? 'ok' : 'no'}" title="${n.self ? '' : tx`Сейчас: ${esc(n.now(x))}`}">${good ? '✓' : '✗'}</b>` : '<b></b>'}` : ''}</div>`;
  };
  const top = host.querySelector('.cmds')?.scrollTop || 0, focus = document.activeElement?.classList.contains('cmds');
  const sel = (name, l, v) => `<select data-prop="${name}" aria-label="${{ trigger: tx`Запуск`, priorityType: tx`Высота`, moveType: tx`Движение` }[name]}">${l.map((t, i) => `<option value="${i}" ${i === v ? 'selected' : ''}>${t}</option>`).join('')}</select>`;
  host.innerHTML = `<div class="ev"><div class="bar">${I.map ? `<button data-e="list" title="${tx`Все события карты`}">‹</button>` : ''}<h2 class="grow" style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${ev.id}. ${esc(say(ev.name) || tx`без названия`)}</h2>${I.map ? `<span class="mist s n">${ev.x}, ${ev.y}</span>` : ''}<button data-e="more" aria-label="${tx`Ещё действия`}">⋯</button></div>
    <div class="bar" style="padding-top:0"><button class="go" data-e="run" ${ready && !L.busy ? '' : 'disabled'} title="${tx`Показать открытую страницу в игре прямо сейчас`}">${ic('play')}${tx`Запустить`}</button>${I.map ? `<button data-e="goto" ${ready ? '' : 'disabled'}>${ic('map')}${tx`К нему`}</button>` : ''}${I.map && here ? `<button data-e="erase" ${ready && !spot?.[4] ? '' : 'disabled'}>${ic('trash')}${tx`Стереть`}</button>` : ''}
      ${I.map ? `<span class="chips" title="${tx`Личные переключатели события`}">${['A', 'B', 'C', 'D'].map(k => `<button data-self="${k}" aria-pressed="${selfOn(k)}" ${on ? '' : 'disabled'}>${k}</button>`).join('')}</span>` : ''}</div>
    ${on ? L.busy ? `<p class="mist s" style="padding:0 8px 4px">${tx`В игре уже идёт сцена, дождитесь её конца.`}</p>` : ready ? '' : `<p class="mist s" style="padding:0 8px 4px">${tx`Вернитесь в игре на карту, чтобы запускать сцены.`}</p>` : `<p class="mist s" style="padding:0 8px 4px">${tx`Запустите игру, чтобы показать сцену. Править можно и так.`}</p>`}
    ${I.map ? `<div class="pages" role="tablist">${ev.pages.map((_, i) => `<button role="tab" data-page="${i}" aria-selected="${i === I.page}" class="${spot && spot[3] === i && !spot[4] ? 'now' : ''}" title="${spot && spot[3] === i ? tx`Работает сейчас` : tx`Страница ${i + 1}`}">${i + 1}</button>`).join('')}<button data-e="page" title="${tx`Новая страница`}">+</button></div>` : ''}
    <div class="conds">${NEED.map(row).join('')}<div class="row">${I.map ? sel('trigger', TRIGGER, pg.trigger) + sel('priorityType', LAYER, pg.priorityType) + sel('moveType', MOVE, pg.moveType) : sel('trigger', COMMON, ev.trigger)}${needs().length ? `<button data-e="fit" ${on ? '' : 'disabled'} title="${tx`Сделать так, чтобы игра показала эту страницу`}">${ic('check')}${tx`Выполнить условия`}</button>` : ''}${I.map ? `<label class="chk s"><input type="checkbox" data-prop="through" ${pg.through ? 'checked' : ''}>${tx`Сквозь него можно пройти`}</label>` : ''}</div></div>
    <div class="cmds" tabindex="0" data-menu="cmd" aria-label="${tx`Команды события`}">${lineup(list)}</div>
    <div class="bar"><button data-e="add">${ic('plus')}${tx`Добавить`}</button><button data-e="edit">${ic('pen')}${tx`Изменить`}</button><button data-e="up" aria-label="${tx`Выше`}">↑</button><button data-e="down" aria-label="${tx`Ниже`}">↓</button><button data-e="del">${ic('trash')}${tx`Удалить`}</button><span class="grow"></span>
      ${dirty() ? `<button data-e="undo">${ic('undo')}${tx`Отменить`}</button><button class="go" data-e="save">${ic('check')}${tx`Записать в игру`}</button>` : I.changed ? `<button data-e="restore">${ic('undo')}${I.map ? tx`Вернуть исходную карту` : tx`Вернуть исходные события`}</button>` : ''}</div></div>`;
  host.querySelector('.cmds').scrollTop = top;
  if (focus) host.querySelector('.cmds').focus({ preventScroll: true });
  translateList(list);
}
function lineup(list) {
  const skip = new Set(Object.values(TAIL));
  let h = '';
  list.forEach((c, i) => {
    if (skip.has(c.code)) return;
    h += `<div class="cmd ${tint(c.code)} ${i === I.cur ? 'cur' : ''}" data-l="${i}" style="padding-left:${8 + c.indent * 16}px">${esc(tell(list, i, say))}</div>`;
  });
  return h;
}
/** Любая правка идёт через одно место: так работает отмена. */
function change(f) {
  I.undo.push([JSON.stringify(I.ev), I.page, I.cur]);
  if (I.undo.length > 100) I.undo.shift();
  f();
  I.last = '';
  draw();
}
const fixed = c => !c || c.code === 0 || !CMD[c.code];
function removeCmd() {
  const l = pageOf().list, c = l[I.cur];
  if (!fixed(c)) change(() => l.splice(I.cur, stop(l, I.cur) - I.cur));
}
/** Соседняя команда того же уровня: переставляем блоки целиком, вместе с ветками. */
function moveCmd(d) {
  const l = pageOf().list, i = I.cur, c = l[i];
  if (fixed(c)) return;
  const end = stop(l, i);
  if (d > 0) {
    if (fixed(l[end]) || l[end].indent !== c.indent) return;
    const e2 = stop(l, end);
    change(() => { const b = l.splice(i, end - i); l.splice(e2 - b.length, 0, ...b); I.cur = e2 - b.length; });
  } else {
    let p = i - 1;
    while (p >= 0 && (l[p].indent > c.indent || (l[p].indent === c.indent && !CMD[l[p].code] && l[p].code !== 0))) p--;
    if (p < 0 || fixed(l[p]) || l[p].indent !== c.indent || stop(l, p) !== i) return;
    change(() => { const b = l.splice(i, end - i); l.splice(p, 0, ...b); I.cur = p; });
  }
}
const isMz = () => /MZ/.test(game.label);
/** Поля команды вместе с текстом, который лежит в строках-продолжениях. */
async function askCmd(code, params, text) {
  const v = { p: params, text }, deep = f => ({ ...f, p: 'p.' + f.p }), d = CMD[code];
  const r = await form(d ? d[0] : tx`Команда ${code}`, v, v => {
    const base = fieldsOf(code, v.p);
    const words = code === 101 ? [{ t: tx`Текст`, p: 'text', k: 'ta', rows: 5 }, ...(isMz() ? [F.s(tx`Кто говорит`, 'p.4')] : [])] : code === 102 ? [{ t: tx`Ответы, каждый с новой строки`, p: 'text', k: 'ta' }] : [105, 108, 355].includes(code) ? [{ t: code === 355 ? tx`Скрипт` : tx`Текст`, p: 'text', k: 'ta', rows: 8 }] : [];
    // Для редких команд отдаём параметры как есть: лучше так, чем никак
    return base ? [...words, ...base.map(deep)] : [...words, { t: tx`Параметры команды, запись JSON`, p: 'json', k: 'ta', rows: 8 }];
  }, tx`Готово`);
  if (!r) return null;
  if (r.json !== undefined) { try { r.p = JSON.parse(r.json); if (!Array.isArray(r.p)) throw 0; } catch { toast(tx`Параметры записаны с ошибкой, команда не изменена`); return null; } }
  return r;
}
function build(code, indent, r) {
  const lines = String(r.text ?? '').replace(/\r/g, '').split('\n'), tail = TAIL[code];
  if (code === 101 || code === 105) return [cmd(code, indent, r.p), ...lines.map(s => cmd(tail, indent, [s]))];
  if (code === 108 || code === 355) return [cmd(code, indent, [lines[0]]), ...lines.slice(1).map(s => cmd(tail, indent, [s]))];
  return [cmd(code, indent, r.p)];
}
async function addCmd(code) {
  const def = structuredClone(CMD[code][3]), text = code === 102 ? def[0].join('\n') : '';
  const quiet = !(CMD[code][2] || []).length && ![102, 105, 108, 355].includes(code) && typeof CMD[code][2] !== 'function';
  const r = quiet ? { p: def, text } : await askCmd(code, def, text);
  if (!r) return;
  const l = pageOf().list, i = Math.min(I.cur, l.length - 1), n = l[i].indent, in0 = cmd(0, n + 1);
  let b = build(code, n, r);
  if (code === 102) { r.p[0] = String(r.text).split('\n').map(s => s.trim()).filter(Boolean); if (!r.p[0].length) return toast(tx`Нужен хотя бы один ответ`); r.p[1] = Math.min(r.p[1], r.p[0].length - 1); b = [cmd(102, n, r.p), ...r.p[0].flatMap((s, k) => [cmd(402, n, [k, s]), structuredClone(in0)]), cmd(404, n)]; }
  if (code === 111) b = [...b, in0, cmd(411, n), structuredClone(in0), cmd(412, n)];
  if (code === 112) b = [...b, in0, cmd(413, n)];
  if (code === 301 && (r.p[2] || r.p[3])) b = [...b, cmd(601, n), in0, ...(r.p[2] ? [cmd(602, n), structuredClone(in0)] : []), ...(r.p[3] ? [cmd(603, n), structuredClone(in0)] : []), cmd(604, n)];
  change(() => { l.splice(i, 0, ...b); I.cur = i; });
}
async function editCmd() {
  const l = pageOf().list, i = I.cur, c = l[i];
  if (!c) return;
  if (c.code === 0) return addMenu();
  if (fixed(c)) return toast(tx`Это часть другой команды, меняйте её саму`);
  const p = structuredClone(c.parameters), own = [108, 355].includes(c.code), text = c.code === 102 ? p[0].join('\n') : own ? [p[0], ...l.slice(i + 1, stop(l, i)).map(x => x.parameters[0])].join('\n') : tailText(l, i);
  const raw = !fieldsOf(c.code, p);
  const r = await askCmdRaw(c.code, p, text, raw);
  if (!r) return;
  if (c.code === 102) {
    const a = String(r.text).split('\n').map(s => s.trim()).filter(Boolean);
    if (a.length !== p[0].length) return toast(tx`Число ответов здесь менять нельзя: за каждым стоит своя ветка`);
    return change(() => { c.parameters = r.p; c.parameters[0] = a; for (let j = i + 1; j < stop(l, i); j++) if (l[j].code === 402 && l[j].indent === c.indent) l[j].parameters[1] = a[l[j].parameters[0]]; });
  }
  if (![101, 105, 108, 355].includes(c.code)) return change(() => { c.parameters = r.p; });
  change(() => l.splice(i, stop(l, i) - i, ...build(c.code, c.indent, r)));
}
const askCmdRaw = (code, p, text, raw) => raw ? form(CMD[code]?.[0] || tx`Команда ${code}`, { json: JSON.stringify(p, null, 1) }, () => [{ t: tx`Параметры команды, запись JSON`, p: 'json', k: 'ta', rows: 10 }]).then(r => {
  if (!r) return null;
  try { const v = JSON.parse(r.json); if (Array.isArray(v)) return { p: v }; } catch {}
  toast(tx`Параметры записаны с ошибкой, команда не изменена`);
  return null;
}) : askCmd(code, p, text);
function addMenu() {
  const r = document.querySelector('[data-e=add]').getBoundingClientRect();
  menu(r.left, r.top - 260, ADD.map(([t, l]) => [t, l.map(code => [CMD[code][0], () => addCmd(code)])]));
}
const depth = (b, d) => structuredClone(b).map(c => ({ ...c, indent: c.indent + d }));
function pasteCmd() {
  if (!I.clip) return;
  const l = pageOf().list, i = I.cur;
  change(() => l.splice(i, 0, ...depth(I.clip, l[i].indent - I.clip[0].indent)));
}
function copyCmd() { const l = pageOf().list; if (!fixed(l[I.cur])) { I.clip = structuredClone(l.slice(I.cur, stop(l, I.cur))); } }
MENUS.cmd = e => {
  const row = e.target.closest('[data-l]');
  if (row) pickCmd(+row.dataset.l);
  const l = pageOf().list, c = l[I.cur], no = { off: fixed(c) }, live = st.state?.live;
  return [[tx`Изменить`, editCmd, { ...no, key: 'Enter' }], [tx`Добавить перед ней`, ADD.map(([t, a]) => [t, a.map(code => [CMD[code][0], () => addCmd(code)])])], [tx`Запустить сцену отсюда`, () => runList(l.slice(I.cur)), { off: !live?.on || live.busy || l[I.cur]?.indent > 0 }], '-',
    [tx`Копировать`, copyCmd, { ...no, key: 'Ctrl+C' }], [tx`Вставить`, pasteCmd, { off: !I.clip, key: 'Ctrl+V' }], [tx`Выше`, () => moveCmd(-1), no], [tx`Ниже`, () => moveCmd(1), no], '-', [tx`Удалить`, removeCmd, { ...no, key: 'Delete' }]];
};
function pickCmd(i) {
  I.cur = i;
  document.querySelectorAll('.cmd').forEach(x => x.classList.toggle('cur', +x.dataset.l === i));
}
const runList = list => send({ op: 'list', list, event: I.map && I.map === st.state?.live?.id ? I.ev.id : 0 });

async function saveEvent() {
  const ev = I.ev, map = I.map;
  if (await run('event_save', { id, map, index: ev.id, event: ev }) === undefined) return;
  I.was = JSON.stringify(ev); I.changed = true; I.undo = []; I.last = '';
  toast(tx`Событие записано в игру. Исходный файл сохранён рядом.`);
  await refreshLive(map, ev);
  await loadMap(map, true);
  draw();
}
/** Запущенная игра держит карту в памяти: просим перечитать. */
async function refreshLive(map, ev) {
  const L = st.state?.live;
  if (!st.connected || !L) return;
  if (!map) { if (ev) await send({ op: 'commons', id: ev.id, event: ev }); }
  else if (L.id === map) await send({ op: 'reload' });
}
const EV = {
  list: async () => { if (await leave()) { I.ev = null; draw(); } },
  run: () => runList(pageOf().list),
  goto: () => { const s = st.state?.live, e = s?.id === I.map && s.events.find(x => x[0] === I.ev.id); send({ op: 'teleport', map: I.map, x: e ? e[1] : I.ev.x, y: e ? e[2] : I.ev.y }); },
  erase: () => send({ op: 'erase', id: I.ev.id }),
  fit: () => { const c = conds(), w = st.state?.watch || {};
    // Уже выполненное не трогаем: переменная могла уйти дальше нужного
    needs().filter(n => n.self || !n.ok(c, w[n.key(c)])).forEach(n => send(n.self ? { op: 'self', map: I.map, event: I.ev.id, id: c.selfSwitchCh, value: true } : n.set(c))); toast(tx`Условия выполнены`); },
  add: addMenu, edit: editCmd, del: removeCmd, up: () => moveCmd(-1), down: () => moveCmd(1),
  undo: () => { const u = I.undo.pop(); if (u) [I.ev, I.page, I.cur] = [JSON.parse(u[0]), u[1], u[2]]; else drop(); I.last = ''; draw(); },
  save: saveEvent,
  restore: async () => {
    if (!await ask(I.map ? tx`Вернуть карту, какой она была?` : tx`Вернуть общие события?`, tx`Все ваши правки событий в этом файле пропадут.`, tx`Вернуть`)) return;
    const map = I.map, n = I.ev.id;
    if (await run('event_restore', { id, map }) === undefined) return;
    await loadMap(map, true);
    const ev = M.data.map.events[n];
    openEvent(map, ev, false);
    await refreshLive(map, ev);
    toast(tx`Исходный файл возвращён`); draw();
  },
  page: () => change(() => { const p = structuredClone(pageOf()); I.ev.pages.splice(I.page + 1, 0, p); I.page++; I.cur = 0; }),
  more: b => { const r = b.getBoundingClientRect(); menu(r.right - 220, r.bottom, moreMenu()); }
};
function moreMenu() {
  const ev = I.ev;
  return [[tx`Переименовать`, async () => { const r = await form(tx`Название события`, { n: ev.name }, () => [F.s(tx`Название`, 'n')]); if (r) change(() => { ev.name = r.n; }); }],
    ...(I.map ? [[tx`Место на карте`, async () => { const r = await form(tx`Место на карте`, { x: ev.x, y: ev.y }, () => [F.n('X', 'x'), F.n('Y', 'y')]); const m = M.data.map; if (r) { if (r.x < 0 || r.y < 0 || r.x >= m.width || r.y >= m.height || r.x % 1 || r.y % 1) return toast(tx`Такой клетки на карте нет`); change(() => { ev.x = r.x; ev.y = r.y; }); } }],
      '-', [tx`Скопировать страницу`, EV.page], [tx`Удалить страницу`, () => change(() => { ev.pages.splice(I.page, 1); I.page = Math.max(0, I.page - 1); I.cur = 0; }), { off: ev.pages.length < 2 }], '-', [tx`Удалить событие`, () => dropEvent(ev)]] : [])];
}
document.addEventListener('click', e => {
  const b = e.target.closest('[data-e],[data-page],[data-self],[data-l]');
  if (!b || !I.ev && b.dataset.e !== 'list') return;
  const d = b.dataset;
  if (d.e) EV[d.e](b);
  else if (d.page) { I.page = +d.page; I.cur = 0; I.last = ''; draw(); }
  else if (d.self) send({ op: 'self', map: I.map, event: I.ev.id, id: d.self, value: b.getAttribute('aria-pressed') !== 'true' });
  else pickCmd(+d.l);
});
document.addEventListener('dblclick', e => { if (e.target.closest('[data-l]')) editCmd(); });
document.addEventListener('change', e => {
  const t = e.target, d = t.dataset;
  if (!I.ev || !(d.need || d.prop)) return;
  const v = t.type === 'checkbox' ? t.checked : d.need === 'selfSwitchCh' ? t.value : +t.value;
  t.blur();
  change(() => {
    if (d.need) { if (I.map) { const c = pageOf().conditions; c[d.need] = v; } else if (d.need === 'switch1Id') I.ev.switchId = v; }
    else if (I.map) pageOf()[d.prop] = v; else I.ev[d.prop] = v;
  });
});
document.addEventListener('keydown', e => {
  if (!e.target.classList?.contains('cmds')) return;
  const all = [...e.target.querySelectorAll('[data-l]')].map(x => +x.dataset.l), i = all.indexOf(I.cur);
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); const n = all[Math.max(0, Math.min(all.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)))]; pickCmd(n); e.target.querySelector('.cur')?.scrollIntoView({ block: 'nearest' }); }
  else if (e.key === 'Enter') { e.preventDefault(); editCmd(); }
  else if (e.key === 'Delete') removeCmd();
  else if (e.ctrlKey && e.code === 'KeyC') copyCmd();
  else if (e.ctrlKey && e.code === 'KeyV') pasteCmd();
  else if (e.ctrlKey && e.code === 'KeyZ' && I.undo.length) EV.undo();
});

/* ── Вкладка общих событий ── */
