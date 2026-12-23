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
const quiet = [/^Жя/, /xX/, /^подождать$/, /^Не удалось запустить программу$/];
for (const dir of ['core/src/', 'app/src/'])
  for (const f of readdirSync(new URL(dir, root)).filter(f => f.endsWith('.rs'))) {
    const s = read(dir + f).split(/#\[cfg\(test\)\]\nmod /)[0].split('\n').filter(l => !/^\s*\/\//.test(l)).join('\n');
    for (const [, raw] of s.matchAll(/"((?:[^"\\]|\\.)*)"/g)) {
      if (!RU.test(raw) || quiet.some(r => r.test(raw))) continue;
      const t = raw.replace(/\\"/g, '"').replace(/\{[^}]*\}/g, 'X');
      // Дополнения через запятую приходят вместе с названием
      const say = t.startsWith(', ') ? 'X' + t : t;
      const out = say.includes(', выбор') ? en.placed(say) : en.told(say);
      assert.ok(!RU.test(out), `${dir}${f}: нет перевода для «${raw}»`);
    }
  }

const lost = [...en.EN.keys()].filter(k => !used.has(k));
const langs = ['Итальянский', 'Вьетнамский', 'Индонезийский', '{0}, упрощённый', '{0}, традиционный', 'Интерфейс'];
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
console.log('ui ok');
