'use strict';
/* Персонажи и указания для ИИ. По ним он выбирает род, обращение и тон. */
const CAST = { on: false, list: [], q: '' };
const SEX = [['', tx`Не указан`], ['f', tx`Женский`], ['m', tx`Мужской`], ['n', tx`Другой`]];

async function castOpen() {
  if (!await leave()) return;
  clearTimeout(timer);
  const mine = id, r = await run('cast', { id });
  if (!r || id !== mine) return;
  Object.assign(CAST, { on: true, q: '', list: r.list.map(x => ({ id: x.name, ...x })) });
  shape = 'settings';
  capbar(tx`Персонажи`, `<button class="go" data-cast="done">${tx`Готово`}</button>`);
  $('#foot').innerHTML = `<span>${tx`Сохраняется сразу и действует на строки, которые переводятся после этого`}</span>`;
  $('#main').innerHTML = `<div class="view">${cfg.provider === 'ai' ? '' : `<p class="note s">${tx`Сейчас переводит не ИИ, а обычным переводчикам передать это нельзя.`} <button class="link s" data-cast="ai">${tx`Выбрать сервис и модель ИИ`}</button></p>`}
    <div class="bar"><label class="f grow">${tx`Об игре: жанр, тон, на «ты» или на «вы»`}<textarea id="brief" rows="3" maxlength="2000">${esc(r.brief)}</textarea></label></div>
    <div class="bar"><input id="castq" type="search" aria-label="${tx`Найти персонажа`}" placeholder="${tx`Найти персонажа`}"><span class="mist s n" id="castn"></span></div><div class="pane grow"><div id="g"></div></div></div>`;
  castView();
}
function castView() {
  if (!CAST.on || shape !== 'settings' || !$('#castn')) return;
  const q = CAST.q.toLowerCase(), rows = CAST.list.filter(x => !q || x.name.toLowerCase().includes(q) || (x.tr || '').toLowerCase().includes(q));
  $('#castn').textContent = tx`Персонажей: ${num(CAST.list.length)}`;
  grid($('#g'), 'cast', [{ t: tx`Имя`, k: 'name' }, { t: tx`Перевод`, k: 'tr', cls: 'mist' }, { t: tx`Реплик`, w: '80px', num: true, k: 'n' },
    { t: tx`Пол`, w: '120px', get: x => SEX.find(s => s[0] === x.sex)?.[1], pick: x => SEX.map(([k, n]) => [n, () => castSet(x, { sex: k }), { on: k === x.sex }]) },
    { t: tx`Характер и речь`, w: 'minmax(0,2fr)', k: 'note', keep: true, set: (x, v) => castSet(x, { note: v }) }], rows,
  { empty: q ? tx`Таких персонажей нет.` : tx`В файлах этой игры не видно, кто говорит. Опишите героев в поле выше.`, menu: x => [[tx`Перевести реплики заново`, () => castAgain(x), { off: !x.n }]] });
}
async function castSet(x, v) {
  const to = { ...x, ...v };
  if (await run('set_person', { id, person: { name: x.name, sex: to.sex, note: to.note.trim() } }) === undefined) return;
  Object.assign(x, v);
  castView();
}
async function castAgain(x) {
  if (!await payOk(true, x.name)) return;
  const n = await run('translate_again', { id, who: x.name });
  if (n !== undefined) toast(n ? tx`Переводим заново: ${num(n)}` : tx`Машинного перевода у этих реплик нет`);
}
document.addEventListener('click', e => {
  const d = e.target.closest('[data-cast]')?.dataset;
  if (!d) return;
  if (d.cast === 'open') return castOpen();
  CAST.on = false;
  if (d.cast === 'ai') settings(); else A.back();
});
document.addEventListener('input', e => { if (e.target.id === 'castq') { CAST.q = e.target.value; castView(); } });
document.addEventListener('change', e => { if (e.target.id === 'brief') run('set_brief', { id, text: e.target.value }); });
