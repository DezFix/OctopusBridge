'use strict';
/* Словарь: общие слова, слова одной игры, найденные в ней имена, готовые слова меню. */
const LEX = { on: false, back: null, q: '', kind: 'own', ready: [], of: '', game: [], found: [], busy: false, g: null };
const LEXFILE = () => [{ name: tx`Словарь`, extensions: ['txt', 'tsv'] }];

/** Слова этой игры: свои и те, что нашлись в её тексте. */
async function lexLoad() {
  const mine = id, r = await run('terms', { id });
  if (r && id === mine) { LEX.g = id; LEX.game = r.own; LEX.found = r.found.map(x => ({ id: x.word, ...x, pick: false })); }
}
/** back: 'game' словарь игры внутри вкладки «Перевод», 'settings' общие слова поверх настроек. */
async function lexOpen(back, kind) {
  if (!await leave()) return;
  clearTimeout(timer);
  subOff();
  Object.assign(LEX, { on: true, back, q: '', kind: kind || (back === 'game' ? 'game' : 'own'), busy: false });
  const inGame = back === 'game';
  shape = 'settings';
  if (inGame) { tab = 'text'; await lexLoad(); }
  if (LEX.of !== cfg.target) { LEX.ready = await run('ready_words', { target: cfg.target }) || []; LEX.of = cfg.target; }
  if (!LEX.on || shape !== 'settings') return;
  $('#main').innerHTML = `<div class="view"><div class="subh">${inGame ? `<button class="quiet" data-lex="done">${ic('back')}${tx`К переводу`}</button>` : ''}<h1>${tx`Словарь`}</h1><span class="grow"></span><button class="quiet" data-lex="load" id="lexin">${ic('down')}${tx`Загрузить слова`}</button><button class="quiet" data-lex="save">${ic('share')}${tx`Сохранить в файл`}</button></div>
    <div class="bar">${pills('lexk', [...(inGame ? [['found', tx`Найденные в игре`, 'eye', 0], ['game', tx`Этой игры`, 'words', 0]] : []), ['own', tx`Для всех игр`, 'list', 0], ['ready', tx`Готовые слова меню`, 'check', 0]], LEX.kind)}<input id="lexq" type="search" aria-label="${tx`Найти слово`}" placeholder="${tx`Найти слово`}"></div>
    <div class="bar" id="lexbar" style="padding-top:0"></div><div id="g"></div></div>`;
  const about = tx`Словарь действует на строки, которые ещё не переведены`;
  if (inGame) { await tick(); hint(about); }
  else { capbar(tx`Общий словарь`, '', '', ['data-lex="done"', tx`Назад`]); $('#foot').innerHTML = `<span>${about}</span>`; }
  lexView();
}
/** Слова, которые сейчас правят: одной игры или общие. */
const lexMine = () => LEX.kind === 'game' ? LEX.game : cfg.glossary;
const FROM = { who: tx`Говорит в игре`, name: tx`Название в файлах`, text: tx`Часто в репликах` };
/** Найденные слова, которых ещё нет ни в одном словаре. */
const lexFound = () => { const have = new Set([...cfg.glossary, ...LEX.game].map(x => x[0])); return LEX.found.filter(x => !have.has(x.word)); };
const lexPicked = () => lexFound().filter(x => x.pick && x.tr.trim());
function lexView() {
  if (!LEX.on || shape !== 'settings' || !$('#lexin')) return;
  pillsCount('lexk', { found: lexFound().length, game: LEX.game.length, own: cfg.glossary.length, ready: LEX.ready.length });
  $('#lexin').hidden = ['found', 'ready'].includes(LEX.kind);
  if (LEX.kind === 'found') return lexFoundView();
  const own = LEX.kind !== 'ready', mine = new Map(cfg.glossary), q = LEX.q.toLowerCase();
  const all = own ? lexMine().map(([a, b], i) => ({ id: i, a, b })) : LEX.ready.map(([a, b], i) => ({ id: i, a, b: mine.get(a) ?? b, my: mine.has(a) }));
  const rows = all.filter(x => !q || x.a.toLowerCase().includes(q) || x.b.toLowerCase().includes(q));
  const bar = own ? `<input id="lexa" aria-label="${tx`Слово в игре`}" placeholder="${tx`Слово в игре`}"><input id="lexb" aria-label="${tx`Как переводить`}" placeholder="${tx`Как переводить`}"><button class="go" data-lex="add">${ic('plus')}${tx`Добавить`}</button><span class="mist s">${LEX.kind === 'game' ? tx`Действуют только в этой игре и важнее общих` : tx`Имена и названия, которые всегда переводятся одинаково`}</span>`
    : `<label class="chk"><input type="checkbox" data-set="ready_words" ${cfg.ready_words ? 'checked' : ''}>${tx`Использовать готовые слова`}</label><span class="mist s">${tx`Только когда вся строка это пункт меню. Исправленное здесь попадёт в ваши слова.`}</span>`;
  if ($('#lexbar')._h !== LEX.kind) { $('#lexbar')._h = LEX.kind; $('#lexbar').innerHTML = bar; }
  const last = own ? { t: '', w: '52px', html: x => `<button class="x" data-lexdel="${x.id}" aria-label="${tx`Удалить слово`}" title="${tx`Удалить слово`}">${ic('trash')}</button>` } : { t: '', w: '110px', get: x => x.my ? tx`Ваше слово` : '', cls: 'ok' };
  grid($('#g'), 'lex' + LEX.kind, [{ t: tx`Слово в игре`, k: 'a', ...own ? { set: (x, v) => lexEdit(x.id, v, x.b), keep: true } : {} }, { t: tx`Перевод`, k: 'b', keep: true, set: (x, v) => own ? lexEdit(x.id, x.a, v) : lexPut([[x.a, v]]) }, last], rows,
    { empty: q ? tx`Таких слов нет.` : own ? tx`Пока пусто. Добавьте первое слово или загрузите файл.` : tx`Готовые слова есть для русского, украинского и английского языков.` });
}
function lexFoundView() {
  const all = lexFound(), q = LEX.q.toLowerCase(), rows = all.filter(x => !q || x.word.toLowerCase().includes(q) || x.tr.toLowerCase().includes(q)), n = lexPicked().length;
  const key = 'found' + LEX.busy + n + all.some(x => !x.tr);
  if ($('#lexbar')._h !== key) { $('#lexbar')._h = key; $('#lexbar').innerHTML = `<button data-lex="offer" ${LEX.busy || !all.some(x => !x.tr) ? 'disabled' : ''}>${ic('text')}${LEX.busy ? tx`Переводим` : tx`Предложить перевод`}</button><button class="go" data-lex="take" ${n ? '' : 'disabled'}>${ic('plus')}${tx`Добавить отмеченные: ${num(n)}`}</button><span class="mist s">${tx`Проверьте перевод и отметьте имена: дальше они будут переводиться одинаково`}</span>`; }
  const set = (x, v) => { x.tr = v.trim(); x.pick = !!x.tr; lexView(); };
  grid($('#g'), 'lexfound', [{ t: '✓', w: '40px', check: true, get: x => x.pick, set: x => { if (!x.tr) return toast(tx`Сначала впишите перевод`); x.pick = !x.pick; lexView(); } }, { t: tx`Слово в игре`, k: 'word' }, { t: tx`Перевод`, k: 'tr', keep: true, set }, { t: tx`Строк`, w: '80px', num: true, k: 'n' }, { t: tx`Откуда`, w: '170px', get: x => FROM[x.kind], cls: 'mist' }], rows, { empty: q ? tx`Таких слов нет.` : tx`Новых имён и названий не нашлось.` });
}
async function lexOffer() {
  const list = lexFound().filter(x => !x.tr), mine = id;
  LEX.busy = true; lexView();
  const r = await run('phrases', { id, list: list.map(x => x.word) });
  LEX.busy = false;
  if (id !== mine) return;
  if (r) { list.forEach((x, i) => { if (!x.tr && r[0][i]) x.tr = r[0][i]; }); if (r[1]) toast(r[1]); }
  lexView();
}
async function lexSet(list) {
  if (LEX.kind === 'game' || LEX.kind === 'found') { if (await run('set_terms', { id, list }) !== undefined) LEX.game = list; } else await setting('glossary', list);
  lexView();
}
/** Слово, которое уже есть, меняет перевод, а не появляется второй раз. */
function lexMerge(old, list) {
  const m = new Map(old);
  let fresh = 0, changed = 0;
  for (const [a, b] of list) {
    if (!a.trim() || !b.trim()) continue;
    if (!m.has(a.trim())) fresh++; else if (m.get(a.trim()) !== b.trim()) changed++;
    m.set(a.trim(), b.trim());
  }
  return { list: [...m], fresh, changed };
}
async function lexPut(list) { const r = lexMerge(LEX.kind === 'game' || LEX.kind === 'found' ? LEX.game : cfg.glossary, list); await lexSet(r.list); return r; }
function lexEdit(i, a, b) {
  if (!a.trim() || !b.trim()) return toast(tx`Слово и перевод не могут быть пустыми`);
  return lexSet(lexMerge([], lexMine().map((p, k) => k === i ? [a, b] : p)).list);
}
const LEXDO = {
  done: () => { if (LEX.back === 'game' && id) return A.back(); shape = ''; settings('lx'); },
  add: async () => {
    const a = $('#lexa'), b = $('#lexb');
    if (!a.value.trim() || !b.value.trim()) return (a.value.trim() ? b : a).focus();
    await lexPut([[a.value, b.value]]);
    a.value = b.value = ''; a.focus();
  },
  offer: lexOffer,
  take: async () => { const r = await lexPut(lexPicked().map(x => [x.word, x.tr])); toast(tx`Новых слов: ${num(r.fresh)}, изменено: ${num(r.changed)}`); },
  load: async () => {
    const path = await window.__TAURI__.dialog.open({ title: tx`Загрузить слова из файла`, filters: LEXFILE() });
    const list = path && await run('words_load', { path });
    if (!list) return;
    const r = await lexPut(list);
    toast(tx`Новых слов: ${num(r.fresh)}, изменено: ${num(r.changed)}`);
  },
  save: async () => {
    const own = LEX.kind !== 'ready', list = LEX.kind === 'found' ? lexFound().map(x => [x.word, x.tr]).filter(x => x[1]) : own ? lexMine() : LEX.ready;
    if (!list.length) return toast(tx`Сохранять пока нечего`);
    const path = await window.__TAURI__.dialog.save({ title: tx`Сохранить слова в файл`, defaultPath: own ? 'octopus-words.txt' : `octopus-menu-${cfg.target}.txt`, filters: LEXFILE() });
    if (path && await run('words_save', { path, list }) !== undefined) toast(tx`Сохранено: ${path}`);
  }
};
document.addEventListener('click', e => {
  const b = e.target.closest('[data-lex],[data-lexk],[data-lexdel],[data-lexopen]'), d = b?.dataset;
  if (!d) return;
  if (d.lex) LEXDO[d.lex]();
  else if (d.lexopen) lexOpen(d.lexopen === 'found' ? 'game' : d.lexopen, d.lexopen === 'found' ? 'found' : '');
  else if (d.lexk) { LEX.kind = d.lexk; document.querySelectorAll('[data-lexk]').forEach(x => x.setAttribute('aria-pressed', x === b)); lexView(); }
  else lexSet(lexMine().filter((_, i) => i !== +d.lexdel));
});
document.addEventListener('input', e => { if (e.target.id === 'lexq') { LEX.q = e.target.value; lexView(); } });
document.addEventListener('keydown', e => { if (e.key === 'Enter' && ['lexa', 'lexb'].includes(e.target.id)) LEXDO.add(); });
