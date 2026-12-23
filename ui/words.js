'use strict';
/* Мой словарь: свои слова, готовые слова меню, импорт и экспорт. */
const LEX = { on: false, back: null, q: '', kind: 'own', ready: [], of: '' };
const LEXFILE = () => [{ name: tx`Словарь`, extensions: ['txt', 'tsv'] }];

async function lexOpen(back) {
  if (!await leave()) return;
  clearTimeout(timer);
  Object.assign(LEX, { on: true, back, q: '', kind: 'own' });
  shape = 'settings';
  if (LEX.of !== cfg.target) { LEX.ready = await run('ready_words', { target: cfg.target }) || []; LEX.of = cfg.target; }
  capbar(tx`Мой словарь`, `<button class="go" data-lex="done">${tx`Готово`}</button>`);
  $('#foot').innerHTML = `<span>${tx`Словарь действует на строки, которые ещё не переведены`}</span>`;
  $('#main').innerHTML = `<div class="view"><div class="bar">${chips('lexk', [['own', tx`Мои слова`], ['ready', tx`Готовые слова меню`]], LEX.kind)}<input id="lexq" type="search" aria-label="${tx`Найти слово`}" placeholder="${tx`Найти слово`}"><span class="mist s n" id="lexn"></span><span class="grow"></span><button data-lex="load">${tx`Импорт`}</button><button data-lex="save">${tx`Экспорт`}</button></div>
    <div class="bar" id="lexbar"></div><div class="pane grow"><div id="g"></div></div></div>`;
  lexView();
}
const lexOwn = () => cfg.glossary.map(([a, b], i) => ({ id: i, a, b }));
function lexView() {
  if (!LEX.on || shape !== 'settings') return;
  const own = LEX.kind === 'own', mine = new Map(cfg.glossary), q = LEX.q.toLowerCase();
  const all = own ? lexOwn() : LEX.ready.map(([a, b], i) => ({ id: i, a, b: mine.get(a) ?? b, my: mine.has(a) }));
  const rows = all.filter(x => !q || x.a.toLowerCase().includes(q) || x.b.toLowerCase().includes(q));
  const bar = own ? `<input id="lexa" aria-label="${tx`Слово в игре`}" placeholder="${tx`Слово в игре`}"><input id="lexb" aria-label="${tx`Как переводить`}" placeholder="${tx`Как переводить`}"><button class="go" data-lex="add">${tx`Добавить`}</button><span class="mist s">${tx`Имена и названия, которые всегда переводятся одинаково`}</span>`
    : `<label class="chk"><input type="checkbox" data-set="ready_words" ${cfg.ready_words ? 'checked' : ''}>${tx`Использовать готовые слова`}</label><span class="mist s">${tx`Только когда вся строка это пункт меню. Исправленное здесь попадёт в ваши слова.`}</span>`;
  if ($('#lexbar')._h !== LEX.kind) { $('#lexbar')._h = LEX.kind; $('#lexbar').innerHTML = bar; }
  $('#lexn').textContent = tx`Слов: ${num(all.length)}`;
  const last = own ? { t: '', w: '44px', html: x => `<button class="link" data-lexdel="${x.id}" aria-label="${tx`Удалить слово`}" title="${tx`Удалить слово`}">✕</button>` } : { t: '', w: '110px', get: x => x.my ? tx`Ваше слово` : '', cls: 'ok' };
  grid($('#g'), 'lex' + LEX.kind, [{ t: tx`Слово в игре`, k: 'a', ...own ? { set: (x, v) => lexEdit(x.id, v, x.b), keep: true } : {} }, { t: tx`Перевод`, k: 'b', keep: true, set: (x, v) => own ? lexEdit(x.id, x.a, v) : lexPut([[x.a, v]]) }, last], rows,
    { empty: q ? tx`Таких слов нет.` : own ? tx`Пока пусто. Добавьте первое слово или загрузите файл.` : tx`Готовые слова есть для русского, украинского и английского языков.` });
}
async function lexSet(list) { await setting('glossary', list); lexView(); }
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
async function lexPut(list) { const r = lexMerge(cfg.glossary, list); await lexSet(r.list); return r; }
function lexEdit(i, a, b) {
  if (!a.trim() || !b.trim()) return toast(tx`Слово и перевод не могут быть пустыми`);
  return lexSet(lexMerge([], cfg.glossary.map((p, k) => k === i ? [a, b] : p)).list);
}
const LEXDO = {
  done: () => { LEX.on = false; if (LEX.back === 'game' && id) A.back(); else settings(); },
  add: async () => {
    const a = $('#lexa'), b = $('#lexb');
    if (!a.value.trim() || !b.value.trim()) return (a.value.trim() ? b : a).focus();
    await lexPut([[a.value, b.value]]);
    a.value = b.value = ''; a.focus();
  },
  load: async () => {
    const path = await window.__TAURI__.dialog.open({ title: tx`Загрузить слова из файла`, filters: LEXFILE() });
    const list = path && await run('words_load', { path });
    if (!list) return;
    const r = await lexPut(list);
    toast(tx`Новых слов: ${num(r.fresh)}, изменено: ${num(r.changed)}`);
  },
  save: async () => {
    const own = LEX.kind === 'own', list = own ? cfg.glossary : LEX.ready;
    if (!list.length) return toast(tx`Сохранять пока нечего`);
    const path = await window.__TAURI__.dialog.save({ title: tx`Сохранить слова в файл`, defaultPath: own ? 'octopus-words.txt' : `octopus-menu-${cfg.target}.txt`, filters: LEXFILE() });
    if (path && await run('words_save', { path, list }) !== undefined) toast(tx`Сохранено: ${path}`);
  }
};
document.addEventListener('click', e => {
  const b = e.target.closest('[data-lex],[data-lexk],[data-lexdel],[data-lexopen]'), d = b?.dataset;
  if (!d) return;
  if (d.lex) LEXDO[d.lex]();
  else if (d.lexopen) lexOpen(d.lexopen);
  else if (d.lexk) { LEX.kind = d.lexk; document.querySelectorAll('[data-lexk]').forEach(x => x.setAttribute('aria-pressed', x === b)); lexView(); }
  else lexSet(cfg.glossary.filter((_, i) => i !== +d.lexdel));
});
document.addEventListener('input', e => { if (e.target.id === 'lexq') { LEX.q = e.target.value; lexView(); } });
document.addEventListener('keydown', e => { if (e.key === 'Enter' && ['lexa', 'lexb'].includes(e.target.id)) LEXDO.add(); });
