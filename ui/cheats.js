'use strict';
/* Читы: всё, что меняется в запущенной игре. */
const CHEATS = {
  rpgmaker: [['main', 'Основное'], ['party', 'Отряд'], ['items', 'Предметы'], ['vars', 'Переменные'], ['flags', 'Переключатели']],
  renpy: [['main', 'Основное'], ['vars', 'Переменные'], ['flags', 'Переключатели'], ['rooms', 'Сцены']],
  godot: [['main', 'Основное'], ['vars', 'Переменные'], ['flags', 'Переключатели'], ['rooms', 'Сцены']],
  twine: [['main', 'Основное'], ['vars', 'Переменные'], ['flags', 'Переключатели'], ['rooms', 'Места']]
};
const PARAMS = ['Макс. HP', 'Макс. MP', 'Атака', 'Защита', 'Маг. атака', 'Маг. защита', 'Ловкость', 'Удача'];
const SCREENS = [['Scene_Menu', 'Меню'], ['Scene_Item', 'Предметы'], ['Scene_Skill', 'Навыки'], ['Scene_Equip', 'Снаряжение'], ['Scene_Status', 'Состояние'], ['Scene_Save', 'Сохранить'], ['Scene_Load', 'Загрузить'],
  ['Scene_Options', 'Настройки'], ['Scene_Shop', 'Магазин: всё даром'], ['Scene_Name', 'Сменить имя героя'], ['Scene_Debug', 'Отладка автора'], ['Scene_GameEnd', 'Выход']];
const screens = own => [...SCREENS.map(([k, n]) => [n, () => send({ op: 'scene', id: k })]), ...(own?.length ? ['-', 'Экраны этой игры', ...own.map(k => [k.slice(6), () => send({ op: 'scene', id: k })])] : [])];
const send = cmd => run('cheat', { id, cmd });
const cmdBtn = (op, name, more = {}, off) => `<button data-cmd='${esc(JSON.stringify({ op, ...more }))}' ${off ? 'disabled' : ''}>${name}</button>`;
let cheat = 'main', find = '', kindOf = '', seenVals = new Map(), hero = 0;

function offline(title, text) {
  const wait = st.running;
  paint('off' + tab + wait + st.error, `<div class="empty">${oct(pct(st.stats))}<h1>${wait ? 'Ждём игру' : title}</h1><p>${wait ? 'Игра запускается. Как только она загрузится, здесь всё появится.' : text}</p>${wait && st.error ? `<p class="note s">${esc(st.error)}</p>` : ''}${wait ? '' : '<button class="go big" data-a="play">Играть</button>'}</div>`);
}
/** Панель сверху и таблица под ней. Панель рисуем один раз, чтобы не сбивать набор текста. */
function sheetOf(key, tools, body = '<div id="g"></div>') {
  if (!paint(key, `<div class="view"><div class="bar">${tools}</div>${body}</div>`)) return false;
  if ($('#vq')) $('#vq').value = find;
  return true;
}
const search = hint => `<input id="vq" type="search" aria-label="${hint}" placeholder="${hint}">`;
const chooser = (list, v) => `<select data-kind aria-label="Что показать">${options(list, v)}</select>`;
const match = (...vals) => { const q = find.trim().toLowerCase(); return !q || vals.some(v => String(v ?? '').toLowerCase().includes(q)); };

function cheats(live) {
  if (!st.connected) return offline('Читы работают в запущенной игре', 'Запустите игру отсюда. Значения появятся в таблицах, менять их можно прямо во время игры.');
  const list = CHEATS[game.engine], bar = chips('cheat', list, cheat);
  const wait = t => paint('w' + cheat + t, `<div class="view"><div class="bar">${bar}</div><p class="empty">${t}</p></div>`);
  if (live.unsupported) return wait('Эта игра сделана на формате Twine, который не показывает свои значения. Перевод в ней работает, а читы нет.');
  const data = live[cheat];
  if (!data) return wait(live.ready === false ? 'Начните или загрузите игру, и значения появятся.' : 'Читаем значения из игры.');
  ({ main: mainCheats, party, items, vars: values, flags: values, rooms })[cheat](data, bar, live);
}

const check = (i, name, on) => `<label class="chk"><input type="checkbox" data-mode="${i}" ${on ? 'checked' : ''}>${name}</label>`;
function mainCheats(m, bar) {
  if (game.engine === 'twine') return paint('m' + JSON.stringify(m), `<div class="view"><div class="bar">${bar}</div><div class="cols"><section><h2>Чтение</h2>${check('fast', 'Без пауз и анимаций', m.fast)}${check('links', 'Показывать, куда ведёт ссылка', m.links)}<div class="row">${cmdBtn('back', 'Шаг назад')}${cmdBtn('forward', 'Шаг вперёд')}</div></section>
    <section><h2>Правила игры</h2>${m.sugar ? check('save', 'Сохраняться где угодно', m.save) + check('history', 'Помнить 200 шагов назад', m.history) : '<p class="mist s">Сохранения и шаги назад меняются только в играх на SugarCube.</p>'}${m.vars ? '' : '<p class="mist s">Значения эта игра не показывает: таблицы переменных будут пустыми.</p>'}${m.rooms ? '' : '<p class="mist s">Переходить по местам в этой игре нельзя.</p>'}</section></div></div>`);
  if (game.engine === 'renpy') return paint('m' + JSON.stringify(m), `<div class="view"><div class="bar">${bar}</div><div class="cols"><section><h2>Чтение</h2>${check('skip', 'Пропускать и непрочитанный текст', m.skip)}${check('instant', 'Показывать текст сразу целиком', m.instant)}${check('transitions', 'Без переходов и вспышек', m.transitions)}${check('afm', 'Листать реплики автоматически', m.afm)}${check('rollback', 'Разрешить отмотку назад', m.rollback)}<p class="mist s">Пропуск включается в самой игре клавишей Tab или Ctrl.</p></section>
    <section><h2>Выбор и доступ</h2>${check('choices', 'Показывать закрытые варианты выбора', m.choices)}${check('console', 'Консоль движка, Shift+O в игре', m.console)}<button data-unlock>Открыть галерею и все сцены</button><p class="mist s">Помечает все сцены и картинки просмотренными. Если галерея открывается по своим отметкам автора, ищите их в переключателях: persistent.</p></section>
    <section class="wide"><h2>Экраны автора</h2>${m.screens?.length ? `<div class="row">${m.screens.map(k => cmdBtn('show', esc(k), { id: k })).join('')}</div><div class="row">${cmdBtn('hide', 'Скрыть их')}</div>` : '<p class="mist s">Своих экранов в игре нет.</p>'}</section></div></div>`);
  if (game.engine === 'godot') return paint('m' + JSON.stringify(m), `<div class="view"><div class="bar">${bar}</div><div class="cols"><section><h2>Время</h2><label class="f">Скорость игры: ×${+m.speed.toFixed(2)}<input type="range" min="0.25" max="8" step="0.25" data-op="speed" value="${m.speed}"></label>${check('pause', 'Остановить игру', m.paused)}<p class="mist s">Скорость ускоряет и печать текста, и анимации.</p></section>
    <section><h2>Сцена</h2><p class="s" style="overflow-wrap:anywhere">${esc(m.scene.replace('res://', '') || 'Не загружена')}</p><div class="row">${cmdBtn('restart', 'Начать сцену заново', {}, !m.scene)}</div></section>
    <section class="wide"><h2>Скрытые панели</h2>${m.screens.length ? `<p class="mist s">Автор прячет здесь окна, меню и экраны отладки. Не каждая панель покажет что-то полезное.</p><div class="row">${m.screens.map(k => cmdBtn('show', esc(k.split('/').slice(-2).join('/')), { id: k })).join('')}</div>` : '<p class="mist s">Сейчас в игре скрытых панелей нет.</p>'}${m.opened ? `<div class="row">${cmdBtn('hide', 'Скрыть открытые')}</div>` : ''}</section>
    <section class="wide"><h2>Состояние</h2><p class="mist s">Движок Godot ${esc(m.info[0])}. Надписей на экране и рядом: ${num(m.info[1])}, из них переведено: ${num(m.info[2])}. В словаре строк: ${num(m.info[3])}.</p></section></div></div>`);
  const o = m.on, key = 'm' + JSON.stringify([o, m.speed, m.noclip, m.battle, m.goldFrozen, m.map, m.screens]);
  const slide = (id, name, v, a, b, attr) => `<label class="f">${name}<input type="range" min="${a}" max="${b}" ${attr}="${id}" value="${v}"></label>`;
  if (paint(key, `<div class="view"><div class="bar">${bar}</div><div class="cols">
    <section><h2>Деньги и опыт</h2><div class="row"><input type="number" min="0" id="gold" data-gold aria-label="Деньги" style="width:120px"><label class="chk"><input type="checkbox" data-freeze-gold ${m.goldFrozen ? 'checked' : ''}>Заморозить</label></div>
      <div class="row">${[1000, 10000, 100000, -1000].map(v => `<button data-add="${v}">${v > 0 ? '+' : '−'}${num(Math.abs(v))}</button>`).join('')}</div>${slide('gold', `Деньги за бой: ×${o.gold}`, o.gold, 1, 20, 'data-range')}${slide('exp', `Опыт за бой: ×${o.exp}`, o.exp, 1, 20, 'data-range')}${check('drops', 'Враги роняют всё, что могут', o.drops)}</section>
    <section><h2>Бой</h2>${check('god', 'Отряд не получает урон', o.god)}${check('mighty', 'Враги падают с одного удара', o.mighty)}${check('crit', 'Всегда попадание и критический удар', o.crit)}${check('freeskills', 'Навыки ничего не тратят', o.freeskills)}
      <div class="row">${cmdBtn('win', 'Победить', {}, !m.battle)}${cmdBtn('escape', 'Сбежать', {}, !m.battle)}</div><div class="row">${cmdBtn('heal', 'Вылечить отряд')}${cmdBtn('clean', 'Снять состояния')}</div></section>
    <section><h2>Мир</h2>${check('noclip', 'Ходить сквозь стены', m.noclip)}${check('clicktp', 'Ctrl+щелчок в игре переносит героя', o.clicktp)}${check('peace', 'Без случайных боёв', o.peace)}${check('statue', 'Персонажи стоят на месте', o.statue)}${check('timer', 'Остановить таймер', o.timer)}${check('anywhere', 'Меню и сохранение всегда доступны', o.anywhere)}<div class="row">${cmdBtn('reload', 'Обновить карту', {}, !m.map)}</div></section>
    <section><h2>Скорость и текст</h2>${slide('speed', `Скорость игры: ×${m.speed}`, m.speed, 1, 8, 'data-op')}${slide('run', `Скорость ходьбы: +${o.run}`, o.run, 0, 3, 'data-range')}${check('instant', 'Показывать текст сразу целиком', o.instant)}${check('skip', 'Листать диалоги автоматически', o.skip)}${m.focus ? check('background', 'Не останавливать игру в фоне', o.background) : ''}</section>
    <section class="wide"><h2>Экраны игры</h2>${m.map ? '' : '<p class="mist s">Открываются, когда герой стоит на карте.</p>'}<div class="row">${SCREENS.map(([k, n]) => cmdBtn('scene', n, { id: k }, !m.map)).join('')}${cmdBtn('title', 'В главное меню игры', {}, !m.map)}</div>
      ${m.screens.length ? `<h3>Добавил автор игры: галереи, журналы, справочники</h3><div class="row">${m.screens.map(k => cmdBtn('scene', esc(k.slice(6)), { id: k }, !m.map)).join('')}</div>` : ''}</section></div></div>`)) $('#gold').value = m.gold;
  else if ($('#gold') !== document.activeElement) $('#gold').value = m.gold;
}

const freeze = x => ({ t: '❄', w: '34px', k: 'frozen', check: true, set: (x, on) => send({ op: 'freeze', id: x.id, on, value: x.value }) });
const No = { t: '№', w: '58px', num: true, cls: 'mist', get: x => +x.id.slice(1) };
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
function values(list, bar) {
  const flags = cheat === 'flags', rpg = game.engine === 'rpgmaker';
  sheetOf('v' + cheat, `${bar}${search(flags ? 'Название или номер' : 'Название, номер или значение')}${chooser([['', 'Все'], ['moved', 'Недавно менялись'], ['named', 'С названием'], ['frozen', 'Замороженные'], ...(flags ? [['on', 'Включённые']] : [])], kindOf)}<span class="mist s n" id="count"></span>`);
  let show = moved(list).filter(x => match(x.name, x.value, rpg ? x.id.slice(1) : '') && ({ moved: x.at, named: x.name, frozen: x.frozen, on: x.value === true }[kindOf] ?? true));
  if (kindOf === 'moved') show.sort((a, b) => b.at - a.at);
  const set = (x, value) => send({ op: 'set', id: x.id, value: typeof x.value === 'number' ? +value : value });
  const val = flags ? { t: 'Включён', w: '80px', k: 'value', check: true, set } : { t: 'Значение', w: 'minmax(120px,260px)', k: 'value', cls: 'val', set };
  // Число и строка различаются: игра рассчитывает на свой тип
  if (!flags) val.set = (x, v) => { if (typeof x.value === 'number') { v = Number(v); if (!Number.isFinite(v)) return toast('Здесь должно быть число'); } set(x, v); };
  if (!flags) val.keep = true;
  grid($('#g'), 'v' + cheat, [...(rpg ? [No] : []), { t: 'Название', k: 'name', html: x => x.name ? `<span>${esc(x.name)}</span>` : '<span class="mist">без названия</span>' }, val, freeze()], show, {
    fast: true, cls: x => x.at && Date.now() - x.at < 4000 ? 'hot' : '',
    menu: x => [[x.frozen ? 'Разморозить' : 'Заморозить', () => send({ op: 'freeze', id: x.id, on: !x.frozen, value: x.value })],
      ...(flags ? [[x.value ? 'Выключить' : 'Включить', () => set(x, !x.value)]] : typeof x.value === 'number' ? [['Обнулить', () => set(x, 0)], ['Прибавить 100', () => set(x, x.value + 100)], ['Удвоить', () => set(x, x.value * 2)]] : []),
      ...(x.name ? [['Копировать название', () => copy(x.name)]] : [])]
  });
  $('#count').textContent = `${num(show.length)} из ${num(list.length)}`;
}
const BAGS = { i: 'Предмет', w: 'Оружие', a: 'Броня' };
function items(list, bar) {
  sheetOf('items', `${bar}${search('Название или описание')}${chooser([['', 'Все'], ['i', 'Предметы'], ['w', 'Оружие'], ['a', 'Броня'], ['have', 'Есть у отряда']], kindOf)}<button data-give>Выдать всё из списка</button><span class="mist s n" id="count"></span>`);
  const show = list.filter(x => match(x.name, x.about) && (!kindOf || (kindOf === 'have' ? x.value > 0 : x.id[0] === kindOf)));
  items.show = show;
  const set = (x, v) => send({ op: 'item', id: x.id, value: Math.max(0, v | 0) });
  grid($('#g'), 'items', [No, { t: 'Вид', w: '84px', get: x => BAGS[x.id[0]] }, { t: 'Название', w: 'minmax(0,2fr)', k: 'name' }, { t: 'Описание', w: 'minmax(0,3fr)', k: 'about', cls: 'mist' }, { t: 'Цена', w: '80px', num: true, k: 'price', cls: 'mist' },
    { t: 'Количество', w: '100px', num: true, k: 'value', cls: 'val', set }, freeze()], show, {
    fast: true,
    menu: x => [['Добавить 1', () => set(x, x.value + 1)], ['Добавить 10', () => set(x, x.value + 10)], ['Сделать 99', () => set(x, 99)], ['Убрать все', () => set(x, 0), { off: !x.value }], '-', [x.frozen ? 'Разморозить' : 'Заморозить количество', () => send({ op: 'freeze', id: x.id, on: !x.frozen, value: x.value })]]
  });
  $('#count').textContent = `${num(show.length)} из ${num(list.length)}`;
}
const label = (list, i) => (N[list] || []).find(x => x[0] === i)?.[1] || (i ? '№' + i : '');
function party(list, bar, live) {
  const others = live.others || [];
  if (!list.some(a => a.id === hero)) hero = list[0]?.id || 0;
  const a = list.find(x => x.id === hero);
  sheetOf('party', `${bar}${cmdBtn('heal', 'Вылечить всех')}${cmdBtn('clean', 'Снять состояния')}<button data-join>Позвать в отряд</button><span class="mist s" id="count"></span>`,
    '<div id="g" style="flex:0 0 170px"></div><div class="three"><div><div class="bar"><h2>Навыки</h2><input id="sq" type="search" aria-label="Найти навык" placeholder="Найти навык"><button data-skills>Все навыки класса</button></div><div id="g1"></div></div><div><div class="bar"><h2>Снаряжение</h2></div><div id="g2"></div></div><div><div class="bar"><h2>Состояния</h2></div><div id="g3"></div></div></div>');
  party.others = others;
  const one = (k, w, op = k) => ({ t: k.toUpperCase(), w, num: true, k, set: (x, value) => send({ op, id: x.id, value }) });
  grid($('#g'), 'party', [{ t: 'Имя', w: 'minmax(130px,1.5fr)', k: 'name' }, { t: 'Класс', w: 'minmax(110px,1fr)', get: x => label('classes', x.cls), pick: x => N.classes.map(c => [c[1], () => send({ op: 'cls', id: x.id, value: c[0] }), { on: c[0] === x.cls }]) },
    { ...one('level', '70px'), t: 'Уровень' }, one('hp', '64px'), one('mp', '64px'), one('tp', '50px'), ...PARAMS.map((t, param) => ({ t, w: '86px', num: true, get: x => x.params[param], set: (x, value) => send({ op: 'param', id: x.id, param, value }) }))], list, {
    fast: true, w: 'max(100%,1170px)', empty: 'В отряде никого нет.', select: x => { hero = x.id; draw(); },
    menu: x => [['Вылечить', () => send({ op: 'heal', id: x.id })], ['Самый высокий уровень', () => send({ op: 'level', id: x.id, value: 999 })], ['Все навыки класса', () => send({ op: 'skills', id: x.id })], '-', ['Убрать из отряда', () => send({ op: 'leave', id: x.id }), { off: list.length < 2 }]]
  });
  $('#count').textContent = a ? `Ниже: ${a.name}` : '';
  if (!a) return;
  const q = $('#sq').value.trim().toLowerCase(), has = new Set(a.skills), sick = new Set(a.states);
  grid($('#g1'), 'skills', [{ t: 'Знает', w: '60px', k: 'on', check: true, set: (x, value) => send({ op: 'skill', id: a.id, skill: x.id, value }) }, { t: 'Навык', k: 'name' }], N.skills.filter(s => !q || s[1].toLowerCase().includes(q)).map(s => ({ id: s[0], name: s[1], on: has.has(s[0]) })));
  grid($('#g3'), 'states', [{ t: 'Есть', w: '56px', k: 'on', check: true, set: (x, value) => send({ op: 'state', id: a.id, state: x.id, value }) }, { t: 'Состояние', k: 'name' }], N.states.map(s => ({ id: s[0], name: s[1], on: sick.has(s[0]) })));
  const thing = k => k ? label(k[0] === 'w' ? 'weapons' : 'armors', +k.slice(1)) : '';
  grid($('#g2'), 'equip', [{ t: 'Место', w: '110px', k: 'slot', fixed: true }, { t: 'Надето', fixed: true, get: x => thing(x.item) || 'Пусто', pick: x => [['Снять', () => send({ op: 'equip', id: a.id, slot: x.id, item: '' })], '-',
    ...(x.type === 1 ? N.weapons.map(w => ['w' + w[0], w[1]]) : N.armors.filter(r => r[2] === x.type).map(r => ['a' + r[0], r[1]])).map(([item, name]) => [name, () => send({ op: 'equip', id: a.id, slot: x.id, item }), { on: item === x.item }])] }],
  a.slots.map((type, i) => ({ id: i, type, slot: N.etypes[type] || '№' + type, item: a.equips[i] })));
}
function rooms(list, bar) {
  const renpy = game.engine !== 'twine';
  sheetOf('rooms', `${bar}${renpy ? '' : cmdBtn('back', 'Шаг назад') + cmdBtn('forward', 'Шаг вперёд') + cmdBtn('refresh', 'Обновить страницу')}${search(renpy ? 'Найти сцену' : 'Найти место')}<span class="mist s n" id="count"></span>`);
  const show = list.filter(n => match(n)).map((name, i) => ({ id: name, name, i: list.indexOf(name) + 1 }));
  const go = async x => { if (!rooms.told && !await ask('Перейти?', 'Игра может не ждать вас там без нужных предметов и событий. Сначала сохранитесь.', 'Перейти')) return; rooms.told = true; send({ op: 'goto', id: x.name }); };
  grid($('#g'), 'rooms', [{ t: '№', w: '58px', num: true, k: 'i', cls: 'mist' }, { t: game.engine === 'godot' ? 'Файл сцены' : renpy ? 'Сцена в порядке автора' : 'Место в истории', k: 'name' }], show, { open: go, menu: x => [['Перейти сюда', () => go(x)]] });
  $('#count').textContent = `${num(show.length)}. Двойной щелчок переходит`;
}
