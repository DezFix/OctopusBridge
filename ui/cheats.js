'use strict';
/* Читы: всё, что меняется в запущенной игре. */
const CHEATS = {
  rpgmaker: [['main', tx`Основное`], ['party', tx`Отряд`], ['items', tx`Предметы`], ['vars', tx`Переменные`], ['flags', tx`Переключатели`]],
  renpy: [['main', tx`Основное`], ['vars', tx`Переменные`], ['flags', tx`Переключатели`], ['rooms', tx`Сцены`]],
  godot: [['main', tx`Основное`], ['vars', tx`Переменные`], ['flags', tx`Переключатели`], ['rooms', tx`Сцены`]],
  twine: [['main', tx`Основное`], ['vars', tx`Переменные`], ['flags', tx`Переключатели`], ['rooms', tx`Места`]],
  qsp: [['main', tx`Основное`], ['vars', tx`Переменные`], ['rooms', tx`Места`]],
  tyrano: [['main', tx`Основное`], ['vars', tx`Переменные`], ['flags', tx`Переключатели`], ['rooms', tx`Метки`]],
  unity: [['main', tx`Основное`], ['vars', tx`Переменные`], ['flags', tx`Переключатели`], ['rooms', tx`Сцены`]],
  rgss: [['main', tx`Основное`], ['party', tx`Отряд`], ['items', tx`Предметы`], ['vars', tx`Переменные`], ['flags', tx`Переключатели`]]
};
const PARAMS = [tx`Макс. HP`, tx`Макс. MP`, tx`Атака`, tx`Защита`, tx`Маг. атака`, tx`Маг. защита`, tx`Ловкость`, tx`Удача`];
const SCREENS = [['Scene_Menu', tx`Меню`], ['Scene_Item', tx`Предметы`], ['Scene_Skill', tx`Навыки`], ['Scene_Equip', tx`Снаряжение`], ['Scene_Status', tx`Состояние`], ['Scene_Save', tx`Сохранить`], ['Scene_Load', tx`Загрузить`],
  ['Scene_Options', tx`Настройки`], ['Scene_Shop', tx`Магазин: всё даром`], ['Scene_Name', tx`Сменить имя героя`], ['Scene_Debug', tx`Отладка автора`], ['Scene_GameEnd', tx`Выход`]];
const screens = own => [...SCREENS.map(([k, n]) => [n, () => send({ op: 'scene', id: k })]), ...(own?.length ? ['-', tx`Экраны этой игры`, ...own.map(k => [k.slice(6), () => send({ op: 'scene', id: k })])] : [])];
const send = cmd => run('cheat', { id, cmd });
// Значок команды и правила: по имени, которым их зовёт игра
const CMDS = { heal: 'heart', clean: 'undo', win: 'check', escape: 'foot', reload: 'again', refresh: 'again', restart: 'again', back: 'back', forward: 'open', hide: 'x', show: 'eye', title: 'home2' };
const RULES = { autobattle: 'again', drops: 'bag', god: 'guard', mighty: 'sword', crit: 'spark', freeskills: 'bolt', noclip: 'ghost', clicktp: 'map', peace: 'calm', statue: 'group', timer: 'wait', anywhere: 'list', instant: 'text', skip: 'foot', background: 'play', fast: 'bolt', links: 'eye', save: 'saves', history: 'undo', transitions: 'calm', afm: 'play', rollback: 'undo', choices: 'list', console: 'gear', pause: 'stop' };
const SCENES = { Scene_Menu: 'list', Scene_Item: 'bag', Scene_Skill: 'bolt', Scene_Equip: 'sword', Scene_Status: 'heart', Scene_Save: 'saves', Scene_Load: 'files', Scene_Options: 'settings', Scene_Shop: 'coins', Scene_Name: 'pen', Scene_Debug: 'gear', Scene_GameEnd: 'open', menu: 'list', save: 'saves' };
const cmdBtn = (op, name, more = {}, off) => `<button data-cmd='${esc(JSON.stringify({ op, ...more }))}' title="${name}" ${off ? 'disabled' : ''}>${ic(CMDS[op] || SCENES[more.id] || 'spark')}<span>${name}</span></button>`;
/** Чьи экраны показаны внизу: движка или автора игры. */
let scrTab = 'game';
let cheat = 'main', find = '', kindOf = '', seenVals = new Map(), hero = 0;

function offline(title, text) {
  const wait = st.running;
  paint('off' + tab + wait + st.error, `<div class="empty">${oct(pct(st.stats))}<h1>${wait ? tx`Ждём игру` : title}</h1><p>${wait ? tx`Игра запускается. Как только она загрузится, здесь всё появится.` : text}</p>${wait && st.error ? `<p class="note s">${esc(st.error)}</p>` : ''}${wait ? '' : `<button class="go big" data-a="play">${ic('play')}${tx`Играть`}</button>`}</div>`);
}
/** Панель сверху и таблица под ней. Панель рисуем один раз, чтобы не сбивать набор текста. */
function sheetOf(key, tools, body = '<div id="g"></div>') {
  if (!paint(key, `<div class="view"><div class="bar">${tools}</div>${body}</div>`)) return false;
  if ($('#vq')) $('#vq').value = find;
  return true;
}
const search = hint => `<input id="vq" type="search" aria-label="${hint}" placeholder="${hint}">`;
const chooser = (list, v) => `<select data-kind aria-label="${tx`Что показать`}">${options(list, v)}</select>`;
const match = (...vals) => { const q = find.trim().toLowerCase(); return !q || vals.some(v => String(v ?? '').toLowerCase().includes(q)); };

function cheats(live) {
  if (!st.connected) return offline(tx`Читы работают в запущенной игре`, tx`Запустите игру отсюда. Значения появятся в таблицах, менять их можно прямо во время игры.`);
  const list = CHEATS[game.engine], bar = pills('cheat', list.map(([k, n]) => [k, n, { main: 'cheats', party: 'group', items: 'bag', vars: 'hash', flags: 'toggle', rooms: 'map' }[k]]), cheat);
  const wait = t => paint('w' + cheat + t, `<div class="view"><div class="bar">${bar}</div><p class="empty">${t}</p></div>`);
  if (live.unsupported) return wait(tx`Эта игра сделана на формате Twine, который не показывает свои значения. Перевод в ней работает, а читы нет.`);
  const data = live[cheat];
  if (!data) return wait(live.ready === false ? tx`Начните или загрузите игру, и значения появятся.` : tx`Читаем значения из игры.`);
  ({ main: mainCheats, party, items, vars: values, flags: values, rooms })[cheat](data, bar, live);
}

const tog = (attr, i, name, on) => `<label class="tog">${ic(i)}<span>${name}</span><input class="sw" type="checkbox" ${attr} ${on ? 'checked' : ''}></label>`;
const autoHint = `<p class="mist s">${tx`Бой идёт в 8 раз быстрее, разговоры в нём не пропускаются. Отряд может и проиграть.`}</p>`;
const check = (i, name, on) => tog(`data-mode="${i}"`, RULES[i], name, on);
/** Деньги у обоих поколений RPG Maker меняются одинаково. */
const purse = m => `<input type="number" min="0" id="gold" class="gold" data-gold aria-label="${tx`Деньги`}"><div class="row">${[1000, 10000, 100000, -1000].map(v => `<button data-add="${v}">${ic('coins')}${v > 0 ? '+' : '−'}${num(Math.abs(v))}</button>`).join('')}</div>${tog('data-freeze-gold', 'lock', tx`Деньги не меняются`, m.goldFrozen)}`;
/** Вид раздела «Основное»: правила сверху, экраны игры полосой внизу. */
const mainPage = (bar, sections, foot = '') => `<div class="view"><div class="bar">${bar}</div><div class="body" data-keep="cheat"><div class="cheat">${sections}</div>${foot}</div></div>`;
const scenes = (title, note, buttons, tabs = '') => `<section class="scr"><div class="row"><h2>${title}</h2>${tabs}<span class="grow"></span><span class="mist s">${note}</span></div>${buttons ? `<div class="scrs">${buttons}</div>` : ''}</section>`;
function mainCheats(m, bar) {
  if (game.engine === 'twine') return paint('m' + JSON.stringify(m), mainPage(bar, `<section><h2>${tx`Чтение`}</h2>${check('fast', tx`Без пауз и анимаций`, m.fast)}${check('links', tx`Показывать, куда ведёт ссылка`, m.links)}<div class="row">${cmdBtn('back', tx`Шаг назад`)}${cmdBtn('forward', tx`Шаг вперёд`)}</div></section>
    <section><h2>${tx`Правила игры`}</h2>${m.sugar ? check('save', tx`Сохраняться где угодно`, m.save) + check('history', tx`Помнить 200 шагов назад`, m.history) : `<p class="mist s">${tx`Сохранения и шаги назад меняются только в играх на SugarCube.`}</p>`}${m.vars ? '' : `<p class="mist s">${tx`Значения эта игра не показывает: таблицы переменных будут пустыми.`}</p>`}${m.rooms ? '' : `<p class="mist s">${tx`Переходить по местам в этой игре нельзя.`}</p>`}</section>`));
  if (game.engine === 'qsp') return paint('m' + JSON.stringify(m), mainPage(bar, `<section><h2>${tx`Чтение`}</h2>${check('fast', tx`Без пауз и анимаций`, m.fast)}</section>
    <section><h2>${tx`Место`}</h2><p class="s" style="overflow-wrap:anywhere">${esc(m.place || tx`Не загружено`)}</p>${m.errors ? `<p class="warn s">${tx`Ошибок в коде игры: ${num(m.errors)}. Часть старых игр написана для прежнего QSP, последняя ошибка видна в окне игры.`}</p>` : ''}</section>`));
  if (game.engine === 'renpy') return paint('m' + JSON.stringify(m), mainPage(bar, `<section><h2>${tx`Чтение`}</h2>${check('skip', tx`Пропускать и непрочитанный текст`, m.skip)}${check('instant', tx`Показывать текст сразу целиком`, m.instant)}${check('transitions', tx`Без переходов и вспышек`, m.transitions)}${check('afm', tx`Листать реплики автоматически`, m.afm)}${check('rollback', tx`Разрешить отмотку назад`, m.rollback)}<p class="mist s">${tx`Пропуск включается в самой игре клавишей Tab или Ctrl.`}</p></section>
    <section><h2>${tx`Выбор и доступ`}</h2>${check('choices', tx`Показывать закрытые варианты выбора`, m.choices)}${check('console', tx`Консоль движка, Shift+O в игре`, m.console)}<button data-unlock>${ic('pics')}${tx`Открыть галерею и все сцены`}</button><p class="mist s">${tx`Помечает все сцены и картинки просмотренными. Если галерея открывается по своим отметкам автора, ищите их в переключателях: persistent.`}</p></section>
`, scenes(tx`Экраны автора`, m.screens?.length ? '' : tx`Своих экранов в игре нет.`, m.screens?.length ? m.screens.map(k => cmdBtn('show', esc(k), { id: k })).join('') + cmdBtn('hide', tx`Скрыть их`) : '')));
  if (game.engine === 'godot') return paint('m' + JSON.stringify(m), mainPage(bar, `<section><h2>${tx`Время`}</h2><label class="f">${tx`Скорость игры: ×${+m.speed.toFixed(2)}`}<input type="range" min="0.25" max="8" step="0.25" data-op="speed" value="${m.speed}"></label>${check('pause', tx`Остановить игру`, m.paused)}<p class="mist s">${tx`Скорость ускоряет и печать текста, и анимации.`}</p></section>
    <section><h2>${tx`Сцена`}</h2><p class="s" style="overflow-wrap:anywhere">${esc(m.scene.replace('res://', '') || tx`Не загружена`)}</p><div class="row">${cmdBtn('restart', tx`Начать сцену заново`, {}, !m.scene)}</div></section>
    <section class="wide"><h2>${tx`Состояние`}</h2><p class="mist s">${tx`Движок Godot ${esc(m.info[0])}. Надписей на экране и рядом: ${num(m.info[1])}, из них переведено: ${num(m.info[2])}. В словаре строк: ${num(m.info[3])}.`}</p></section>`, scenes(tx`Скрытые панели`, m.screens.length ? tx`Автор прячет здесь окна, меню и экраны отладки. Не каждая панель покажет что-то полезное.` : tx`Сейчас в игре скрытых панелей нет.`, m.screens.map(k => cmdBtn('show', esc(k.split('/').slice(-2).join('/')), { id: k })).join('') + (m.opened ? cmdBtn('hide', tx`Скрыть открытые`) : ''))));
  if (game.engine === 'tyrano') return paint('m' + JSON.stringify(m), mainPage(bar, `<section><h2>${tx`Чтение`}</h2>${check('skip', tx`Листать диалоги автоматически`, m.skip)}${check('instant', tx`Показывать текст сразу целиком`, m.instant)}</section>
    <section><h2>${tx`Сцена`}</h2><p class="s" style="overflow-wrap:anywhere">${esc(m.scene || tx`Не загружена`)}</p></section>`));
  if (game.engine === 'unity') return paint('m' + JSON.stringify(m), mainPage(bar, `<section><h2>${tx`Время`}</h2><label class="f">${tx`Скорость игры: ×${+m.speed.toFixed(2)}`}<input type="range" min="0.25" max="8" step="0.25" data-op="speed" value="${m.speed}"></label>${check('pause', tx`Остановить игру`, m.paused)}</section>
    <section><h2>${tx`Сцена`}</h2><p class="s" style="overflow-wrap:anywhere">${esc(m.scene || tx`Не загружена`)}</p><div class="row">${cmdBtn('restart', tx`Начать сцену заново`, {}, !m.scene)}</div></section>
    <section class="wide"><h2>${tx`Состояние`}</h2><p class="mist s">${tx`Надписей показано: ${num(m.info[0])}, из них переведено: ${num(m.info[1])}. В словаре строк: ${num(m.info[2])}.`}</p>${m.error ? `<p class="warn s">${tx`Плагин споткнулся в этой игре: ${esc(m.error)}. Часть надписей могла остаться без перевода.`}</p>` : ''}</section>`));
  if (game.engine === 'rgss') return oldMaker(m, bar);
  const o = m.on, own = scrTab === 'own' && m.screens.length > 0, key = 'm' + JSON.stringify([o, m.speed, m.noclip, m.battle, m.goldFrozen, m.map, m.screens, own]);
  const slide = (id, name, v, a, b, attr) => `<label class="f">${name}<input type="range" min="${a}" max="${b}" ${attr}="${id}" value="${v}"></label>`;
  if (paint(key, mainPage(bar, `
    <section><h2>${tx`Деньги и опыт`}</h2>${purse(m)}${slide('gold', tx`Деньги за бой: ×${o.gold}`, o.gold, 1, 20, 'data-range')}${slide('exp', tx`Опыт за бой: ×${o.exp}`, o.exp, 1, 20, 'data-range')}${check('drops', tx`Враги роняют всё, что могут`, o.drops)}</section>
    <section><h2>${tx`Бой`}</h2>${check('god', tx`Отряд не получает урон`, o.god)}${check('mighty', tx`Враги падают с одного удара`, o.mighty)}${check('crit', tx`Всегда попадание и критический удар`, o.crit)}${check('freeskills', tx`Навыки ничего не тратят`, o.freeskills)}${check('autobattle', tx`Автобой: отряд дерётся сам и быстро`, o.autobattle)}${autoHint}
      <div class="row">${cmdBtn('win', tx`Победить`, {}, !m.battle)}${cmdBtn('escape', tx`Сбежать`, {}, !m.battle)}</div><div class="row">${cmdBtn('heal', tx`Вылечить отряд`)}${cmdBtn('clean', tx`Снять состояния`)}</div></section>
    <section><h2>${tx`Мир`}</h2>${check('noclip', tx`Ходить сквозь стены`, m.noclip)}${check('clicktp', tx`Ctrl+щелчок в игре переносит героя`, o.clicktp)}${check('peace', tx`Без случайных боёв`, o.peace)}${check('statue', tx`Персонажи стоят на месте`, o.statue)}${check('timer', tx`Остановить таймер`, o.timer)}${check('anywhere', tx`Меню и сохранение всегда доступны`, o.anywhere)}<div class="row">${cmdBtn('reload', tx`Обновить карту`, {}, !m.map)}</div></section>
    <section><h2>${tx`Скорость и текст`}</h2>${slide('speed', tx`Скорость игры: ×${m.speed}`, m.speed, 1, 8, 'data-op')}${slide('run', tx`Скорость ходьбы: +${o.run}`, o.run, 0, 3, 'data-range')}${check('instant', tx`Показывать текст сразу целиком`, o.instant)}${check('skip', tx`Листать диалоги автоматически`, o.skip)}${m.focus ? check('background', tx`Не останавливать игру в фоне`, o.background) : ''}</section>
    `, scenes(tx`Открыть экран в игре`, !m.map ? tx`Открываются, когда герой стоит на карте.` : own ? tx`Добавил автор игры: галереи, журналы, справочники` : '', own ? m.screens.map(k => cmdBtn('scene', esc(k.slice(6)), { id: k }, !m.map)).join('') : SCREENS.map(([k, n]) => cmdBtn('scene', n, { id: k }, !m.map)).join('') + cmdBtn('title', tx`В главное меню игры`, {}, !m.map),
      m.screens.length ? pills('scrtab', [['game', tx`Игровые`, 'app', SCREENS.length + 1], ['own', tx`Авторские`, 'spark', m.screens.length]], own ? 'own' : 'game') : '')))) $('#gold').value = m.gold;
  else if ($('#gold') !== document.activeElement) $('#gold').value = m.gold;
}

/** RPG Maker XP, VX и Ace: правил, которые можно менять, здесь меньше. */
function oldMaker(m, bar) {
  const o = m.on;
  if (paint('m' + JSON.stringify([o, m.speed, m.battle, m.goldFrozen, m.map]), mainPage(bar, `
    <section><h2>${tx`Деньги`}</h2>${purse(m)}</section>
    <section><h2>${tx`Бой`}</h2>${check('god', tx`Отряд не получает урон`, o.god)}${check('mighty', tx`Враги падают с одного удара`, o.mighty)}${m.auto ? check('autobattle', tx`Автобой: отряд дерётся сам и быстро`, o.autobattle) + autoHint : ''}<div class="row">${cmdBtn('win', tx`Победить`, {}, !m.battle)}${cmdBtn('heal', tx`Вылечить отряд`)}</div></section>
    <section><h2>${tx`Мир`}</h2>${check('noclip', tx`Ходить сквозь стены`, o.noclip)}${check('peace', tx`Без случайных боёв`, o.peace)}<label class="f">${tx`Скорость игры: ×${m.speed}`}<input type="range" min="1" max="8" data-op="speed" value="${m.speed}"></label></section>
    `, scenes(tx`Открыть экран в игре`, m.map ? '' : tx`Открываются, когда герой стоит на карте.`, cmdBtn('scene', tx`Меню`, { id: 'menu' }, !m.map) + cmdBtn('scene', tx`Сохранить`, { id: 'save' }, !m.map))))) $('#gold').value = m.gold;
  else if ($('#gold') !== document.activeElement) $('#gold').value = m.gold;
}

const freeze = x => ({ t: '❄', w: '34px', k: 'frozen', check: true, set: (x, on) => send({ op: 'freeze', id: x.id, on, value: x.value }) });
/** Флажки: что человек нашёл и хочет держать под рукой. Свои у каждой игры, переживают перезапуск. */
const PINS = { of: null, all: {} };
function pins() {
  if (PINS.of !== id) { PINS.of = id; try { PINS.all = JSON.parse(localStorage.getItem('pins-' + id)) || {}; } catch { PINS.all = {}; } }
  return PINS.all[cheat] ||= {};
}
/** В Unity номер достаётся объекту заново при каждом запуске, поэтому там сверяем и название. */
const pinned = (x, p = pins()) => x.id in p && (game.engine !== 'unity' || p[x.id] === x.name);
function pinSet(x, on) {
  const p = pins();
  if (on) p[x.id] = x.name || ''; else delete p[x.id];
  localStorage.setItem('pins-' + id, JSON.stringify(PINS.all));
  draw();
}
const Flag = { t: ic('flag'), name: tx`Держать наверху`, w: '38px', icon: 'flag', check: true, fixed: true, get: x => x.pin, set: pinSet };
const No = { t: NO, w: '58px', num: true, cls: 'mist', get: x => +x.id.slice(1) };
/** Значение, которое только что изменилось, легко найти: что поменялось в игре, то и ищем. */
function moved(list) {
  const now = Date.now();
  for (const x of list) {
    const k = game.engine + x.id, was = seenVals.get(k);
    if (!was) seenVals.set(k, [x.value, 0]);
    else if (was[0] !== x.value) seenVals.set(k, [x.value, now]);
    x.at = seenVals.get(k)[1];
  }
  return list;
}
function values(list, bar, live) {
  const flags = cheat === 'flags', rpg = ['rpgmaker', 'rgss'].includes(game.engine);
  sheetOf('v' + cheat, `${bar}${search(flags ? tx`Название или номер` : tx`Название, номер или значение`)}${chooser([['', tx`Все`], ...(game.engine === 'unity' ? [['player', tx`Игрок`]] : []), ['pin', tx`С флажком`], ['moved', tx`Недавно менялись`], ...(game.engine === 'unity' ? [] : [['named', tx`С названием`]]), ['frozen', tx`Замороженные`], ...(flags ? [['on', tx`Включённые`]] : [])], kindOf)}<span class="mist s n" id="count"></span>`);
  const mine = pins();
  // Пустые значения без названия RPG Maker не присылает, но отмеченное не должно пропадать на нуле
  if (game.engine === 'rpgmaker') { const have = new Set(list.map(x => x.id)); list = [...list, ...Object.keys(mine).filter(k => !have.has(k)).map(k => ({ id: k, name: mine[k], value: flags ? false : 0, frozen: false }))]; }
  let marked = 0;
  for (const x of list) if (x.pin = pinned(x, mine)) marked++;
  const away = Object.keys(mine).length - marked;
  let show = moved(list).filter(x => match(x.name, x.value, typeof x.value === 'number' ? Math.round(x.value) : '', rpg ? x.id.slice(1) : '') && ({ pin: x.pin, player: x.player, moved: x.at, named: x.name, frozen: x.frozen, on: x.value === true }[kindOf] ?? true));
  if (kindOf === 'moved') show.sort((a, b) => b.at - a.at);
  const set = (x, value) => send({ op: 'set', id: x.id, value: typeof x.value === 'number' ? +value : value });
  const val = flags ? { t: tx`Включён`, w: '80px', k: 'value', check: true, set } : { t: tx`Значение`, w: 'minmax(120px,260px)', k: 'value', cls: 'val', set };
  // Число и строка различаются: игра рассчитывает на свой тип
  if (!flags) val.set = (x, v) => { if (typeof x.value === 'number') { v = Number(v); if (!Number.isFinite(v)) return toast(tx`Здесь должно быть число`); } set(x, v); };
  if (!flags) val.keep = true;
  grid($('#g'), 'v' + cheat, [...(rpg ? [No] : []), Flag, { t: tx`Название`, k: 'name', html: x => x.name ? `<span>${esc(x.name)}</span>` : `<span class="mist">${tx`без названия`}</span>` }, val, freeze()], show, {
    fast: true, top: x => x.pin, cls: x => (x.pin ? 'pin ' : '') + (x.at && Date.now() - x.at < 4000 ? 'hot' : ''),
    menu: x => [[x.pin ? tx`Снять флажок` : tx`Держать наверху`, () => pinSet(x, !x.pin)], [x.frozen ? tx`Разморозить` : tx`Заморозить`, () => send({ op: 'freeze', id: x.id, on: !x.frozen, value: x.value })],
      ...(flags ? [[x.value ? tx`Выключить` : tx`Включить`, () => set(x, !x.value)]] : typeof x.value === 'number' ? [[tx`Обнулить`, () => set(x, 0)], [tx`Прибавить 100`, () => set(x, x.value + 100)], [tx`Удвоить`, () => set(x, x.value * 2)]] : []),
      ...(x.name ? [[tx`Копировать название`, () => copy(x.name)]] : [])]
  });
  $('#count').textContent = tx`${num(show.length)} из ${num(list.length)}` + (live.cut ? tx`, в игре есть ещё` : '') + (away ? tx`, с флажком сейчас нет в игре: ${away}` : '');
}
const BAGS = { i: tx`Предмет`, w: tx`Оружие`, a: tx`Броня` };
function items(list, bar) {
  sheetOf('items', `${bar}${search(tx`Название или описание`)}${chooser([['', tx`Все`], ['i', tx`Предметы`], ['w', tx`Оружие`], ['a', tx`Броня`], ['have', tx`Есть у отряда`]], kindOf)}<button data-give>${ic('bag')}${tx`Выдать всё из списка`}</button><span class="mist s n" id="count"></span>`);
  const show = list.filter(x => match(x.name, x.about) && (!kindOf || (kindOf === 'have' ? x.value > 0 : x.id[0] === kindOf)));
  items.show = show;
  const set = (x, v) => send({ op: 'item', id: x.id, value: Math.max(0, v | 0) });
  grid($('#g'), 'items', [No, { t: tx`Вид`, w: '84px', get: x => BAGS[x.id[0]] }, { t: tx`Название`, w: 'minmax(0,2fr)', k: 'name' }, { t: tx`Описание`, w: 'minmax(0,3fr)', k: 'about', cls: 'mist' }, { t: tx`Цена`, w: '80px', num: true, k: 'price', cls: 'mist' },
    { t: tx`Количество`, w: '100px', num: true, k: 'value', cls: 'val', set }, freeze()], show, {
    fast: true,
    menu: x => [[tx`Добавить 1`, () => set(x, x.value + 1)], [tx`Добавить 10`, () => set(x, x.value + 10)], [tx`Сделать 99`, () => set(x, 99)], [tx`Убрать все`, () => set(x, 0), { off: !x.value }], '-', [x.frozen ? tx`Разморозить` : tx`Заморозить количество`, () => send({ op: 'freeze', id: x.id, on: !x.frozen, value: x.value })]]
  });
  $('#count').textContent = tx`${num(show.length)} из ${num(list.length)}`;
}
const label = (list, i) => (N[list] || []).find(x => x[0] === i)?.[1] || (i ? NO + i : '');
function party(list, bar, live) {
  if (game.engine === 'rgss') {
    sheetOf('party', `${bar}${cmdBtn('heal', tx`Вылечить всех`)}`);
    const col = (k, t) => ({ t, w: '90px', num: true, k, set: (x, value) => send({ op: k, id: x.id, value }) });
    return grid($('#g'), 'party', [{ t: tx`Имя`, w: 'minmax(130px,1.5fr)', k: 'name' }, { t: tx`Класс`, w: 'minmax(110px,1fr)', k: 'cls', cls: 'mist' }, col('level', tx`Уровень`), col('hp', 'HP'), col('mp', 'MP')], list, {
      fast: true, empty: tx`В отряде никого нет.`, menu: x => [[tx`Вылечить`, () => send({ op: 'heal', id: x.id })]]
    });
  }
  const others = live.others || [];
  if (!list.some(a => a.id === hero)) hero = list[0]?.id || 0;
  const a = list.find(x => x.id === hero);
  sheetOf('party', `${bar}${cmdBtn('heal', tx`Вылечить всех`)}${cmdBtn('clean', tx`Снять состояния`)}<button data-join>${ic('plus')}${tx`Позвать в отряд`}</button><span class="mist s" id="count"></span>`,
    `<div id="g" style="flex:0 0 170px"></div><div class="three"><div><div class="bar"><h2>${tx`Навыки`}</h2><input id="sq" type="search" aria-label="${tx`Найти навык`}" placeholder="${tx`Найти навык`}"><button data-skills>${ic('bolt')}${tx`Все навыки класса`}</button></div><div id="g1"></div></div><div><div class="bar"><h2>${tx`Снаряжение`}</h2></div><div id="g2"></div></div><div><div class="bar"><h2>${tx`Состояния`}</h2></div><div id="g3"></div></div></div>`);
  party.others = others;
  const one = (k, w, op = k) => ({ t: k.toUpperCase(), w, num: true, k, set: (x, value) => send({ op, id: x.id, value }) });
  grid($('#g'), 'party', [{ t: tx`Имя`, w: 'minmax(130px,1.5fr)', k: 'name' }, { t: tx`Класс`, w: 'minmax(110px,1fr)', get: x => label('classes', x.cls), pick: x => N.classes.map(c => [c[1], () => send({ op: 'cls', id: x.id, value: c[0] }), { on: c[0] === x.cls }]) },
    { ...one('level', '70px'), t: tx`Уровень` }, one('hp', '64px'), one('mp', '64px'), one('tp', '50px'), ...PARAMS.map((t, param) => ({ t, w: '86px', num: true, get: x => x.params[param], set: (x, value) => send({ op: 'param', id: x.id, param, value }) }))], list, {
    fast: true, w: 'max(100%,1170px)', empty: tx`В отряде никого нет.`, select: x => { hero = x.id; draw(); },
    menu: x => [[tx`Вылечить`, () => send({ op: 'heal', id: x.id })], [tx`Самый высокий уровень`, () => send({ op: 'level', id: x.id, value: 999 })], [tx`Все навыки класса`, () => send({ op: 'skills', id: x.id })], '-', [tx`Убрать из отряда`, () => send({ op: 'leave', id: x.id }), { off: list.length < 2 }]]
  });
  $('#count').textContent = a ? tx`Ниже: ${a.name}` : '';
  if (!a) return;
  const q = $('#sq').value.trim().toLowerCase(), has = new Set(a.skills), sick = new Set(a.states);
  grid($('#g1'), 'skills', [{ t: tx`Знает`, w: '60px', k: 'on', check: true, set: (x, value) => send({ op: 'skill', id: a.id, skill: x.id, value }) }, { t: tx`Навык`, k: 'name' }], N.skills.filter(s => !q || s[1].toLowerCase().includes(q)).map(s => ({ id: s[0], name: s[1], on: has.has(s[0]) })));
  grid($('#g3'), 'states', [{ t: tx`Есть`, w: '56px', k: 'on', check: true, set: (x, value) => send({ op: 'state', id: a.id, state: x.id, value }) }, { t: tx`Состояние`, k: 'name' }], N.states.map(s => ({ id: s[0], name: s[1], on: sick.has(s[0]) })));
  const thing = k => k ? label(k[0] === 'w' ? 'weapons' : 'armors', +k.slice(1)) : '';
  grid($('#g2'), 'equip', [{ t: tx`Место`, w: '110px', k: 'slot', fixed: true }, { t: tx`Надето`, fixed: true, get: x => thing(x.item) || tx`Пусто`, pick: x => [[tx`Снять`, () => send({ op: 'equip', id: a.id, slot: x.id, item: '' })], '-',
    ...(x.type === 1 ? N.weapons.map(w => ['w' + w[0], w[1]]) : N.armors.filter(r => r[2] === x.type).map(r => ['a' + r[0], r[1]])).map(([item, name]) => [name, () => send({ op: 'equip', id: a.id, slot: x.id, item }), { on: item === x.item }])] }],
  a.slots.map((type, i) => ({ id: i, type, slot: N.etypes[type] || NO + type, item: a.equips[i] })));
}
function rooms(list, bar) {
  const renpy = game.engine !== 'twine';
  sheetOf('rooms', `${bar}${renpy ? '' : cmdBtn('back', tx`Шаг назад`) + cmdBtn('forward', tx`Шаг вперёд`) + cmdBtn('refresh', tx`Обновить страницу`)}${search(renpy && !['tyrano', 'qsp'].includes(game.engine) ? tx`Найти сцену` : tx`Найти место`)}<span class="mist s n" id="count"></span>`);
  const show = list.filter(n => match(n)).map((name, i) => ({ id: name, name, i: list.indexOf(name) + 1 }));
  const go = async x => { if (!rooms.told && !await ask(tx`Перейти?`, tx`Игра может не ждать вас там без нужных предметов и событий. Сначала сохранитесь.`, tx`Перейти`)) return; rooms.told = true; send({ op: 'goto', id: x.name }); };
  grid($('#g'), 'rooms', [{ t: NO, w: '58px', num: true, k: 'i', cls: 'mist' }, { t: game.engine === 'godot' ? tx`Файл сцены` : game.engine === 'unity' ? tx`Сцена` : game.engine === 'tyrano' ? tx`Метка в открытом файле сценария` : renpy && game.engine !== 'qsp' ? tx`Сцена в порядке автора` : tx`Место в истории`, k: 'name' }], show, { open: go, menu: x => [[tx`Перейти сюда`, () => go(x)]] });
  $('#count').textContent = tx`${num(show.length)}. Двойной щелчок переходит`;
}
