'use strict';
/* Персонажи и указания для ИИ. По ним он выбирает род, обращение и тон. */
const CAST = { on: false, list: [], q: '' };
const SEX = [['', tx`Не указан`], ['f', tx`Женский`], ['m', tx`Мужской`], ['n', tx`Другой`]];

async function castOpen() {
  if (!await leave()) return;
  clearTimeout(timer);
  const mine = id, r = await run('cast', { id });
  if (!r || id !== mine) return;
  subOff();
  Object.assign(CAST, { on: true, q: '', list: r.list.map(x => ({ id: x.name, ...x })) });
  shape = 'settings'; tab = 'text';
  $('#main').innerHTML = `<div class="view"><div class="subh"><button class="quiet" data-cast="done">${ic('back')}${tx`К переводу`}</button><h1>${tx`Персонажи`}</h1></div>
    ${cfg.provider === 'ai' ? '' : `<div class="tip" style="margin-top:8px"><span class="grow">${tx`Эти подсказки понимает только ИИ, а сейчас выбран другой переводчик.`}</span><button class="go" data-cast="ai">${ic('spark')}${tx`Переводить через ИИ`}</button></div>`}
    <div class="bar"><label class="f grow">${tx`Об игре: жанр, тон, на «ты» или на «вы»`}<textarea id="brief" rows="2" maxlength="2000">${esc(r.brief)}</textarea></label></div>
    <div class="bar"><input id="castq" type="search" aria-label="${tx`Найти персонажа`}" placeholder="${tx`Найти персонажа`}"><span class="mist s n" id="castn"></span></div><div id="g"></div></div>`;
  await tick();
  hint(tx`Сохраняется сразу и действует на строки, которые переводятся после этого`);
  castView();
}
function castView() {
  if (!CAST.on || shape !== 'settings' || !$('#castn')) return;
  const q = CAST.q.toLowerCase(), rows = CAST.list.filter(x => !q || x.name.toLowerCase().includes(q) || (x.tr || '').toLowerCase().includes(q));
  $('#castn').textContent = tx`Персонажей: ${num(CAST.list.length)}`;
  grid($('#g'), 'cast', [{ t: tx`Имя`, get: x => x.tr || x.name, html: x => `<b>${esc(x.tr || x.name)}</b>${x.tr && x.tr !== x.name ? `<span class="mist s">${esc(x.name)}</span>` : ''}` }, { t: tx`Реплик`, w: '80px', num: true, k: 'n' },
    { t: tx`Пол`, w: '120px', get: x => SEX.find(s => s[0] === x.sex)?.[1], pick: x => SEX.map(([k, n]) => [n, () => castSet(x, { sex: k }), { on: k === x.sex }]) },
    { t: tx`Характер и речь`, w: 'minmax(0,2fr)', k: 'note', keep: true, set: (x, v) => castSet(x, { note: v }) },
    { t: '', w: '52px', fixed: true, html: x => x.n ? `<button class="x" data-castagain="${esc(x.name)}" title="${tx`Перевести реплики заново`}" aria-label="${tx`Перевести реплики заново`}">${ic('again')}</button>` : '' }], rows,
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
document.addEventListener('click', async e => {
  const d = e.target.closest('[data-cast],[data-castagain]')?.dataset;
  if (!d) return;
  if (d.castagain) return castAgain(CAST.list.find(x => x.name === d.castagain));
  if (d.cast === 'done') return A.back();
  await setting('provider', 'ai');
  // Без модели или ключа ИИ не ответит: показываем, где их вписать
  if (!cfg.ai_model || !isLocal(cfg.ai_url) && !cfg.has_key) return settings('ai');
  toast(tx`Теперь переводит ИИ`); castOpen();
});
document.addEventListener('input', e => { if (e.target.id === 'castq') { CAST.q = e.target.value; castView(); } });
document.addEventListener('change', e => { if (e.target.id === 'brief') run('set_brief', { id, text: e.target.value }); });
