// Интерфейс на двух языках: у каждой русской надписи есть английская. Запуск: node core/tests/ui.mjs
import { readFileSync, readdirSync } from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const root = new URL('../../', import.meta.url), read = p => readFileSync(new URL(p, root), 'utf8').replace(/\r\n/g, '\n');
const RU = /[а-яё]/i;

function load(ui, language) {
  const w = { localStorage: { getItem: () => ui }, navigator: { language }, document: { documentElement: {}, querySelectorAll: () => [] } };
  vm.createContext(w);
  vm.runInContext(read('ui/lang.js') + ';Object.assign(globalThis, { RU, LOCALE, EN, TOLD, tx, told, placed });', w);
  return w;
}

/** Надписи tx`…` из кода и русский текст, который остался без tx. */
function labels(s) {
  const keys = [], bare = [];
  const str = i => { const q = s[i], from = i++; while (s[i] !== q) i += s[i] === '\\' ? 2 : 1; if (RU.test(s.slice(from, i))) bare.push(s.slice(from + 1, i)); return i + 1; };
  const tpl = (i, tag) => {
    let key = '', n = 0;
    while (s[i] !== '`') {
      if (s[i] === '\\') { key += s[i + 1] === 'n' ? '\n' : s[i + 1]; i += 2; }
      else if (s[i] === '$' && s[i + 1] === '{') { key += `{${n++}}`; i = code(i + 2) + 1; }
      else key += s[i++];
    }
    if (tag) keys.push(key); else if (RU.test(key)) bare.push(key);
    return i + 1;
  };
  function code(i) {
    let prev = '\n';
    for (let depth = 0; i < s.length;) {
      const c = s[i];
      if (c === '/' && s[i + 1] === '/') { i = s.indexOf('\n', i); if (i < 0) return s.length; continue; }
      if (c === '/' && s[i + 1] === '*') { i = s.indexOf('*/', i) + 2; continue; }
      if (c === '/' && '(,=:[!&|?{};>\n'.includes(prev)) { let set = false; for (i++; s[i] !== '/' || set; i++) { if (s[i] === '\\') i++; else if (s[i] === '[') set = true; else if (s[i] === ']') set = false; } i++; prev = '/'; continue; }
      if (c === "'" || c === '"') { i = str(i); prev = 'x'; continue; }
      if (c === '`') { i = tpl(i + 1, s.slice(i - 2, i) === 'tx'); prev = 'x'; continue; }
      if (c === '{') depth++;
      if (c === '}' && !depth--) return i;
      if (!/\s/.test(c) || c === '\n') prev = c;
      i++;
    }
    return i;
  }
  code(0);
  return { keys, bare };
}

const en = load('en', 'ru-RU'), ru = load('ru', 'en-US'), used = new Set();
const holes = s => (s.match(/\{\d\}/g) || []).sort().join();

for (const f of readdirSync(new URL('ui/', root)).filter(f => f.endsWith('.js') && f !== 'lang.js')) {
  const { keys, bare } = labels(read('ui/' + f));
  // 'новое' это пометка в коде, «Русский» в списке языков пишется одинаково везде
  assert.deepEqual(bare.filter(x => !['новое', 'Русский'].includes(x)), [], `${f}: надпись без tx`);
  for (const k of keys) {
    used.add(k);
    assert.ok(en.EN.has(k), `${f}: нет перевода для «${k}»`);
  }
}
for (const [, t] of read('ui/index.html').matchAll(/ data-t>([^<]+)</g)) { used.add(t); assert.ok(en.EN.has(t), t); }
assert.ok(!RU.test(read('ui/index.html').replace(/ data-t>[^<]+</g, '')), 'index.html: надпись без data-t');
for (const [name, dict] of [['EN', en.EN], ['TOLD', en.TOLD]])
  for (const [k, t] of dict) {
    assert.ok(t && k, `${name}: пустая строка «${k}»`);
    assert.equal(holes(k), holes(t), `${name}: места для чисел в «${k}»`);
    assert.ok(!RU.test(t.replace('Анна', '')), `${name}: «${t}» не по-английски`);
  }

// Всё, что говорит программа: русские строки из Rust, кроме проверок и пояснений
// Разбираем по-настоящему: счёт кавычек сбивали пояснения, символы и сырые строки
const strings = src => [...src.matchAll(/\/\/.*|\/\*[^]*?\*\/|b?'(?:\\(?:u\{\w+\}|x\w\w|.)|[^\\'])'|\br(#*)"([^]*?)"\1|"((?:[^"\\]|\\[^])*)"/gu)].map(m => m[2] ?? m[3]).filter(Boolean);
const quiet = [/^.$/, /^Жя/, /xX/, /^подождать$/, /^Не удалось запустить программу$/, /^вот перевод$/];
for (const dir of ['core/src/', 'app/src/'])
  for (const f of readdirSync(new URL(dir, root)).filter(f => f.endsWith('.rs'))) {
    for (const raw of strings(read(dir + f).split(/#\[cfg\(test\)\]\r?\nmod /)[0])) {
      if (!RU.test(raw) || quiet.some(r => r.test(raw))) continue;
      const t = raw.replace(/\\"/g, '"').replace(/\{[^}]*\}/g, 'X');
      // Дополнения через запятую приходят вместе с названием
      const say = t.startsWith(', ') ? 'X' + t : t;
      const out = /, (?:выбор|меню)$/.test(say) ? en.placed(say) : en.told(say);
      assert.ok(!RU.test(out), `${dir}${f}: нет перевода для «${raw}»`);
    }
  }

const lost = [...en.EN.keys()].filter(k => !used.has(k));
const langs = ['Итальянский', 'Вьетнамский', 'Индонезийский', 'Арабский', 'Хинди', 'Шведский', 'Нидерландский', 'Чешский', 'Венгерский', 'Тайский', '{0}, бразильский', '{0}, упрощённый', '{0}, традиционный', 'Интерфейс'];
assert.deepEqual(lost.filter(k => !langs.includes(k)), [], 'лишнее в словаре');

const n = 3;
assert.equal(en.tx`Строк: ${n}`, 'Lines: 3');
assert.equal(ru.tx`Строк: ${n}`, 'Строк: 3');
assert.equal(en.tx`Работает: The door is open, ${'$1 {0}'}`, 'It works: The door is open, $1 {0}');
assert.equal(en.told('Не удалось прочитать архив C:\\My Games\\a, b\\x.rpa: непонятный заголовок'), 'Could not read the archive C:\\My Games\\a, b\\x.rpa: unreadable header');
assert.equal(en.told('Яндекс просит подождать: слишком много запросов.'), 'Yandex asks to wait: too many requests.');
assert.equal(en.told('Китайский, упрощённый'), 'Chinese, simplified');
assert.equal(ru.told('Нет доступа'), 'Нет доступа');
assert.equal(en.placed('Карта 012, выбор, Глава Меню.rpy'), 'Map 012, choice, Глава Меню.rpy');
// «Авто» смотрит на язык Windows
assert.deepEqual([load(null, 'ru').RU, load('auto', 'uk-UA').RU, load('auto', 'en-US').RU, load(null, 'de-DE').RU], [true, true, false, false]);
assert.deepEqual([load(null, 'en-US').LOCALE, load(null, 'de-DE').LOCALE, load('ru', 'en-US').LOCALE], ['en-US', 'en-GB', 'ru-RU']);
// Файлы интерфейса делят одну область имён: два одинаковых имени ломают окно целиком
new vm.Script([...read('ui/index.html').matchAll(/<script src="([^"]+)"/g)].map(m => read('ui/' + m[1])).join('\n'));
// Масштаб: не крупнее, чем помещается, а «по размеру окна» растёт вместе с окном
{
  const zoomFor = vm.runInNewContext(`(${/function zoomFor[^]*?\n}/.exec(read('ui/app.js'))[0]})`);
  assert.deepEqual([zoomFor('100', 1280, 800), zoomFor('125', 1280, 800), zoomFor('200', 1280, 800), zoomFor('200', 900, 560), zoomFor('80', 900, 560), zoomFor('200', 2560, 1440)], [100, 125, 142, 100, 80, 200]);
  assert.deepEqual([zoomFor('auto', 1280, 800), zoomFor('auto', 1920, 1040), zoomFor('auto', 2560, 1400), zoomFor('auto', 900, 560), zoomFor('мусор', 1280, 800)], [100, 130, 175, 100, 100]);
}
// Длинное название не должно выталкивать кнопки из шапки и рвать строку в списке игр
{
  assert.match(read('ui/style.css'), /\.r>\*>:is\(span,b\)\{[^}]*text-overflow:ellipsis;white-space:nowrap/);
  const shortName = vm.runInNewContext(`(${/function shortName[^]*?\n}/.exec(read('ui/app.js'))[0]})`);
  assert.deepEqual([shortName('Игра'), shortName('я'.repeat(40)), shortName('я'.repeat(41)), shortName('я'.repeat(38) + ' конец')], ['Игра', 'я'.repeat(40), 'я'.repeat(39) + '…', 'я'.repeat(38) + '…']);
  assert.equal(shortName('🐙'.repeat(41)), '🐙'.repeat(39) + '…');
}
// Что нового в обновлении: разметка видна, а чужой HTML из сети остаётся текстом
{
  const upNotes = vm.runInNewContext(`const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;'), UP_HEADS = { Added: 'Новое' }; (${/function upNotes[^]*?\n}/.exec(read('ui/update.js'))[0]})`);
  assert.equal(upNotes('## [8.1.0] - d\n\n### Added\n- **A.** `b`\n\n- [c](http://x) **d**.\nend <img src=x>'), '<h2>8.1.0 - d</h2><h3>Новое</h3><ul><li><b class="lead">A.</b> <code>b</code></li><li>c <b>d</b>.</li></ul><p>end &lt;img src=x></p>');
}
// Перевод картинок есть в «Инструментах», а где движок его не умеет, пункт говорит об этом сам
{
  const app = read('ui/app.js'), tabs = /const TABS = [^;]+;/.exec(app)[0], fn = /function toolsMenu[^]*?\n}/.exec(app)[0];
  const item = engine => {
    let got;
    const opened = [], box = { game: { engine }, menu: (x, y, list) => { got = list; }, tx: s => s[0], lexOpen() {}, castOpen() {}, shareAsk() {}, picOpen: (...a) => opened.push(a) };
    vm.runInNewContext(`${tabs} (${fn})`, box)({ getBoundingClientRect: () => ({ right: 0, bottom: 0 }) });
    const m = got.find(x => x[0] === 'Перевод картинок');
    assert.ok(m, 'в «Инструментах» нет перевода картинок');
    m[1]();
    return [!!m[2].off, opened.length === 1 && !opened[0].length, m[2].about];
  };
  const have = item('rpgmaker'), none = item('unity');
  assert.deepEqual([have.slice(0, 2), none[0]], [[false, true], true]);
  assert.notEqual(have[2], none[2]);
  // Своей вкладки у картинок нет: полоса вкладок, меню и Ctrl+цифра берут один и тот же список, а подсвечен «Перевод»
  const bar = vm.runInNewContext(`${tabs} ${/const barTabs = [^\n]+/.exec(app)?.[0] ?? ''} Object.keys(TABS).map(barTabs)`);
  assert.ok(bar.every(t => t.includes('text') && !t.includes('pics')), 'вкладка картинок снова на панели');
  // Без цвета надпись движка в списке игр не видна, без вкладок игра не откроется
  const engines = [...read('core/src/detect.rs').matchAll(/Engine::\w+ => "(\w+)"/g)].map(m => m[1]);
  const hues = vm.runInNewContext(`${/const HUES = [^;]+;/.exec(app)[0]} HUES`), known = vm.runInNewContext(`${tabs} TABS`);
  assert.ok(engines.length > 10);
  for (const e of engines) { assert.match(hues[e] ?? '', /^#[0-9a-f]{6}$/, `нет цвета: ${e}`); assert.ok(known[e], `нет вкладок: ${e}`); }
  assert.equal(app.match(/TABS\[game\.engine\]/g).length, 1, 'список вкладок взят мимо barTabs');
  assert.match(app, /aria-selected="\$\{t === \(tab === 'pics' \? 'text' : tab\)\}"/);
  assert.match(read('ui/pictures.js'), /data-tab="text"/, 'из картинок нет пути назад');
}
// Отмеченные флажком строки стоят сверху при любой сортировке, а выделение остаётся на своей строке
{
  const w = { SORT: {} };
  vm.createContext(w);
  vm.runInContext(['const cellOf[^\\n]+', 'function gridOrder[^]*?\\n}'].map(x => RegExp(x).exec(read('ui/grid.js'))[0]).join('\n') + ';globalThis.gridOrder = gridOrder;', w);
  const raw = [3, 1, 2, 4].map(v => ({ id: 'v' + v, value: v, pin: v === 2 || v === 4 })), g = { key: 'k', cols: [{ k: 'value' }], raw, opt: { top: x => x.pin }, cur: null }, order = s => { w.SORT.k = s; w.gridOrder(g); return g.rows.map(x => x.value).join(''); };
  assert.equal(order(null), '2431');
  g.cur = 3;
  assert.deepEqual([order([0, 1]), g.cur, order([0, -1])], ['2413', 2, '4231']);
}
// Тихая проверка: один раз, отметка только после настоящего ответа антивируса, вопрос только об опасном
{
  const store = {}, calls = [], asked = [], said = [];
  let answer, yes = true;
  const w = { localStorage: { getItem: k => store[k] ?? (k === 'ui' ? 'ru' : null), setItem: (k, v) => { store[k] = v; }, removeItem: k => { delete store[k]; } }, navigator: { language: 'ru' }, document: { documentElement: {}, querySelectorAll: () => [], addEventListener() {} },
    setTimeout: (f, ms, ...a) => setTimeout(f, ms / 100, ...a), clearTimeout, num: String, esc: s => s.replace(/</g, '&lt;'), ic: () => '', id: 'a', st: {}, draw() {}, toast: t => said.push(t), ask: async (...a) => { asked.push(a); return yes; }, run: async (n, a) => { calls.push(a); return typeof answer === 'function' ? answer() : answer; } };
  vm.createContext(w);
  vm.runInContext(read('ui/lang.js') + read('ui/guard.js') + ';Object.assign(globalThis, { guardRun, guardOk, guardLine, guardFlag, guardSaved, guardState, guardTrust, W, DANGER, NOTE });', w);
  const open = (v, a) => { w.id = v; w.W.g = null; answer = a; asked.length = said.length = 0; return w.guardRun(); };
  const res = (o = {}) => ({ sign: 's1', rules: 2, by: ['Windows Defender'], found: [], marks: [], ...o });
  await open('a', res());
  assert.ok(await w.guardOk() && !asked.length && !said.length, 'о чистой игре молчим');
  assert.ok(w.guardFlag(w.guardSaved('a')).includes('Безопасно') && w.guardFlag(w.guardSaved('a')).includes('Защитник Windows'));
  // Второй раз программа отвечает «файлы те же», отметка остаётся прежней
  await open('a', null);
  assert.deepEqual([calls.at(-1).known, w.guardLine()[0]], ['s1', 'ok']);
  await w.guardRun(true);
  assert.deepEqual([calls.at(-1).known, calls.at(-1).again], ['', true], 'кнопка проверяет по-настоящему');
  // Никто не ответил: отметки нет, запомнить нечего
  await open('b', res({ by: [] }));
  assert.deepEqual([w.guardLine()[0], w.guardSaved('b'), w.guardFlag(w.W.r)], ['mist', null, '']);
  // Вирус: говорим сразу, спрашиваем перед запуском, согласие помним до смены находок
  const virus = { found: [{ name: 'Trojan:Win32/Test', file: '<b>.exe' }] };
  await open('c', res(virus));
  assert.ok(said[0].includes('Trojan:Win32/Test') && w.guardLine()[0] === 'warn' && w.guardLine()[1].includes('&lt;b>') && w.guardFlag(w.W.r).includes('Опасно'));
  yes = false; assert.equal(await w.guardOk(), false);
  yes = true; assert.equal(await w.guardOk(), true);
  asked.length = 0; assert.ok(await w.guardOk() && !asked.length);
  await open('c', res({ ...virus, sign: 's2' })); await w.guardOk(); assert.equal(asked.length, 1);
  // Опасный код спрашивает, даже если антивирус промолчал, и у каждого вида есть объяснение
  await open('d', res({ marks: [{ kind: 'personal', level: 3, file: 'a.js', stamp: 'x' }] })); await w.guardOk();
  assert.ok(asked[0][1].includes('пароли') && !w.guardFlag(w.W.r).includes('Безопасно'));
  assert.deepEqual(Object.keys(w.DANGER).sort(), ['auto', 'load', 'personal', 'run']);
  // «Это не вирус» помнит сам файл: тот же плагин в другой игре не пугает, изменённый пугает снова
  w.guardTrust(w.W.r, true);
  assert.ok(w.guardFlag(w.W.r).includes('доверяете') && !w.guardFlag(w.W.r).includes('Безопасно') && w.guardLine()[2].includes('data-trust="0"'));
  const plug = stamp => res({ marks: [{ kind: 'personal', level: 3, file: 'b.js', stamp }] });
  await open('f', plug('x')); assert.ok(await w.guardOk() && !asked.length && !said.length);
  await open('f', plug('y')); assert.equal(w.guardState(w.W.r), 'bad');
  await open('f', plug('x')); w.guardTrust(w.W.r, false); assert.equal(w.guardState(w.W.r), 'bad');
  // Необычный, но не опасный код: отметка остаётся, вопроса нет, заметка видна
  await open('g', res({ marks: [{ kind: 'load', level: 2, file: 'c.js', stamp: 'z' }] }));
  assert.ok(await w.guardOk() && !asked.length && !said.length && w.guardFlag(w.W.r).includes('Безопасно') && w.guardLine()[1].includes('c.js'));
  assert.deepEqual(Object.keys(w.NOTE).sort(), ['auto', 'load', 'personal']);
  // Догадка антивируса: спрашиваем, но вирусом не называем
  await open('h', res({ found: [{ name: 'Trojan:Win32/Wacatac.B!ml', file: 'x.dll', sure: false }] }));
  assert.ok(w.guardFlag(w.W.r).includes('Под вопросом') && said[0].includes('сомневается'));
  await w.guardOk(); assert.equal(asked[0][0], 'Запустить эту игру?');
  // Ответ по прежним правилам: старая тревога снята, антивирус второй раз не гоняем
  store['av-i'] = JSON.stringify({ sign: 's1', by: ['ClamAV'], found: [], marks: [{ kind: 'run', level: 3, file: 'a.js' }], at: 5 });
  assert.ok(w.guardFlag(w.guardSaved('i')).includes('Безопасно'));
  await open('i', { sign: 's1', rules: 2, marks: [] });
  assert.deepEqual([calls.at(-1).known, calls.at(-1).rules, w.W.r.by[0], w.W.r.at, w.guardSaved('i').rules], ['s1', 0, 'ClamAV', 5, 2]);
  // Долгая проверка не держит человека
  open('e', () => new Promise(() => {})); assert.ok(await w.guardOk() && asked[0][0].includes('не дожидаясь'));
  const app = read('ui/app.js');
  assert.ok(!/guardView|'guard'\]/.test(app), 'вкладка «Безопасность» вернулась');
}
// Надписи на картинках: расчёты над точками, окно для них не нужно
{
  const w = {}; vm.createContext(w);
  vm.runInContext(read('ui/retouch.js') + ';Object.assign(globalThis, { texty, toBlocks, erase, room, fitText, toBmp });', w);
  const { texty, toBlocks, erase, room, fitText, toBmp } = w, W = 200, H = 80, plain = v => JSON.parse(JSON.stringify(v));
  assert.deepEqual(['New Game', 'はい', 'xx', '|||', '12 34', 'Привет мир', 'brrr'].map(s => texty(s, 'ru')), [true, true, false, false, false, false, false]);
  assert.equal(texty('Привет мир', 'en'), true);
  const word = (t, x, y, w = 40, h = 14) => [t, x, y, w, h];
  // Две колонки в одной строке, фраза на две строки, далёкая надпись
  const b = toBlocks([[word('Start', 10, 10), word('game', 54, 10), word('Load', 150, 10)], [word('right', 10, 28), word('now', 54, 28)], [word('Exit', 10, 70)]]);
  assert.deepEqual(plain(b.map(x => [x.text, x.lines])), [['Start game right now', 2], ['Load', 1], ['Exit', 1]]);
  assert.equal(toBlocks([[word('はい', 0, 0), word('そう', 42, 0)]])[0].text, 'はいそう');
  const em = toBlocks([[word('Game', 0, 0, 40, 20)], [word('Settings', 0, 60, 40, 26)]]).map(b => b.em);
  assert.ok(Math.abs(em[0] - em[1]) < 1, 'один шрифт, один размер');
  assert.equal(toBlocks([[word('One', 0, 0)], [word('Two', 0, 16)]], true).length, 2);
  // bg(x, y) рисует фон, поверх него «буквы»: полоски в рамке 60..140 на 30..50
  const box = { x: 60, y: 30, w: 80, h: 20, lines: 1, left: [60], mid: [100] };
  const make = (bg, ink, edge) => {
    const px = new Uint8ClampedArray(W * H * 4), clean = new Uint8ClampedArray(W * H * 4);
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
      const inside = x >= 60 && x < 140 && y >= 30 && y < 50, k = (x - 60) % 10, c = bg(x, y), i = (y * W + x) * 4;
      clean.set(c, i); px.set(inside && k < 5 ? (edge && (k < 1 || k > 3 || y === 30 || y === 49) ? edge : ink) : c, i);
    }
    return { px, clean };
  };
  const worst = ({ px, clean }) => px.reduce((m, v, i) => Math.max(m, Math.abs(v - clean[i])), 0);
  const button = (x, y) => x >= 30 && x < 170 && y >= 15 && y < 65 ? [40, 60, 120, 255] : [200, 190, 180, 255];
  const flat = make(button, [250, 240, 200, 255]), r = erase(flat.px, W, H, box, 20);
  assert.deepEqual([worst(flat), r.fg, r.edge, r.hard], [0, '#faf0c8', '', false], 'ровная кнопка');
  // Перевод растёт до края кнопки, но не дальше
  const p = room(flat.px, W, H, box, 20);
  assert.ok(p.x > 30 && p.x < 45 && p.x + p.w < 170 && p.x + p.w > 155 && p.align === 'center', JSON.stringify(p));
  assert.equal(room(flat.px, W, H, { ...box, x: 40, w: 40 }, 20).align, 'left');
  const near = room(flat.px, W, H, box, 20, [{ x: 145, y: 30, w: 10, h: 20 }]);
  assert.ok(near.x + near.w <= 145, 'соседнюю надпись не задеваем');
  const grad = make((x, y) => [x, 80 + y, 120, 255], [255, 255, 255, 255]);
  const gr = erase(grad.px, W, H, box, 20);
  assert.deepEqual([gr.fg, gr.edge, gr.hard], ['#ffffff', '', false]);
  const mild = make((x, y) => [20 + (x >> 1), 35 + (y >> 1), 110, 255], [250, 250, 250, 255]), ml = erase(mild.px, W, H, { ...box, x: 40, w: 120 }, 20);
  assert.deepEqual([ml.fg, ml.edge, ml.hard], ['#fafafa', '', false], 'слабый переход это не ровный фон');
  // Тонкие буквы: размытый край это смесь буквы и фона, а не обводка
  const blur = make(() => [30, 50, 110, 255], [250, 250, 250, 255], [140, 150, 180, 255]), bl = erase(blur.px, W, H, box, 20);
  assert.deepEqual([bl.fg, bl.edge], ['#fafafa', ''], 'размытый край не обводка');
  // Крутой переход: фон внутри рамки не принимаем за буквы
  const steep = make((x, y) => [20 + x, 30 + y * 2, 110, 255], [250, 250, 250, 255]), st = erase(steep.px, W, H, { ...box, x: 40, w: 120, y: 15, h: 50 }, 20);
  assert.deepEqual([st.fg, st.edge, st.hard], ['#fafafa', '', false]);
  assert.ok(worst(grad) <= 6, `переход цвета: ${worst(grad)}`);
  const glass = make(() => [0, 0, 0, 0], [255, 255, 255, 255], [20, 20, 20, 255]), g = erase(glass.px, W, H, box, 20);
  assert.deepEqual([worst(glass), g.fg, g.edge], [0, '#ffffff', '#141414'], 'прозрачный фон и обводка');
  const busy = make((x, y) => { const v = (x * 7919 + y * 104729) % 251; return [v, 255 - v, v, 255]; }, [255, 0, 0, 255]);
  assert.equal(erase(busy.px, W, H, box, 20).hard, true, 'о пёстром фоне говорим честно');
  // Надпись во всю картинку и у самого края не роняет расчёт
  erase(busy.px, W, H, { x: -5, y: -5, w: 300, h: 200 }, 20); room(busy.px, W, H, { x: 0, y: 0, w: 200, h: 80, lines: 1, left: [0], mid: [100] }, 20);
  const m = (s, z) => s.length * z / 2, f = fitText('Начать новую игру', 60, 40, 20, m);
  assert.ok(f.ok && f.lines.length > 1 && f.lines.join(' ') === 'Начать новую игру' && f.lines.every(l => m(l, f.size) <= 60));
  assert.equal(fitText('Да', 60, 20, 20, m).size, 20);
  assert.equal(fitText('Оченьдлинноеслововоткакое', 30, 20, 20, m).ok, false);
  const bmp = toBmp(new Uint8ClampedArray([1, 2, 3, 255, 4, 5, 6, 255]), 1, 2);
  assert.deepEqual([bmp.length, ...bmp.slice(54)], [62, 6, 5, 4, 0, 3, 2, 1, 0]);
}
// Одна строка, которую переводчик не осилил, не должна прятать кнопку «Играть»
const playable = vm.runInNewContext(`(${read('ui/app.js').match(/const playable = (.*);\n/)[1]})`);
for (const [s, want] of [[[24549, 24548, 0, 1], true], [[100, 100, 0, 0], true], [[100, 40, 60, 0], false], [[100, 0, 100, 0], false], [[0, 0, 0, 0], false], [[5, 0, 0, 0], true]])
  assert.equal(playable({ total: s[0], done: s[1], fresh: s[2], broken: s[3] }), want, s.join());
console.log('ui ok');
