'use strict';
/* Файлы сохранений: деньги, вещи, переменные. Для игр, где читы на ходу не подключаются. */
const S = { of: null, list: [], cur: null, time: 0, fields: null, group: 'main', q: '', error: '' };
const SGROUP = { main: tx`Герои и деньги`, items: tx`Предметы`, vars: tx`Переменные`, flags: tx`Переключатели` };

/* Автосохранения: копии делает сама игра, пока человек играет. */
const COPY = { tab: 'own' };
const copyPills = () => pills('copytab', [['own', tx`Из игры`, 'saves'], ['auto', tx`Автосохранения`, 'wait']], COPY.tab);
async function copiesView() {
  const mine = id, list = await run('copies', { id });
  if (!list || id !== mine || tab !== 'saves' || COPY.tab !== 'auto' || shape === 'settings') return;
  paint('copies' + st.connected + st.auto + st.error, `<div class="view"><div class="bar">${copyPills()}<label class="chk"><input type="checkbox" data-auto ${st.auto ? 'checked' : ''}>${tx`Сохранять автоматически, пока я играю`}</label><span class="grow"></span><button data-cmd='{"op":"keep"}' ${st.connected ? '' : 'disabled'}>${ic('plus')}${tx`Сделать копию сейчас`}</button></div>
    ${st.error ? `<p class="note s pad" style="flex:none">${esc(told(st.error))}</p>` : ''}<div id="g"></div><p class="mist s pad" style="flex:none">${tx`Раз в пять минут и на новой карте, когда герой ходит сам. Хранятся последние 20 копий. Самая свежая видна в игре, в конце списка загрузки.`}</p></div>`);
  grid($('#g'), 'copies', [{ t: tx`Время`, w: '200px', k: 'id', html: x => `<span>${when(+x.id)}</span>` }, { t: tx`Место`, k: 'place' }, { t: tx`Уровень`, w: '100px', num: true, k: 'level' }, { t: tx`Деньги`, w: '120px', num: true, k: 'gold' }], list, {
    empty: st.auto ? tx`Копий пока нет. Первая появится, когда герой пройдёт несколько шагов.` : tx`Копий пока нет. Поставьте галочку сверху, и они появятся во время игры.`,
    open: copyBack, menu: x => [[tx`Вернуться сюда`, () => copyBack(x), { off: !st.connected }]]
  });
}
async function copyBack(x) {
  if (!st.connected) return toast(tx`Сначала запустите игру.`);
  if (await ask(tx`Вернуться к этой копии?`, tx`Всё, что было в игре после неё и не сохранено, пропадёт.`, tx`Вернуться`) && await run('copy_back', { id, copy: x.id }) !== undefined) toast(tx`Игра загружает копию`);
}
document.addEventListener('change', async e => {
  if (!('auto' in e.target.dataset)) return;
  const on = e.target.checked;
  if (await run('set_auto', { id, on }) !== undefined) toast(on ? tx`Автосохранения включены` : tx`Автосохранения выключены`);
  tick();
});

async function slotsView() {
  if (game.engine === 'rpgmaker' && COPY.tab === 'auto') return copiesView();
  if (S.of !== id) Object.assign(S, { of: id, list: [], cur: null, time: 0, fields: null, group: 'main', q: '', error: '' });
  if (paint('slots', `<div class="split"><div class="pane" ${wide('slots', 340)}><div class="bar">${game.engine === 'rpgmaker' ? copyPills() : `<h2>${tx`Сохранения`}</h2>`}</div><div id="sl"></div></div>${grip(1)}<div class="pane grow"><div class="bar" id="sb"></div><div id="g"></div><p class="mist s pad" style="flex:none">${tx`Правка записывается в файл. Чтобы увидеть её, загрузите это сохранение в игре. Перед первой правкой программа делает копию.`}</p></div></div>`)) S.bar = '';
  const mine = id, list = await run('slots', { id });
  if (!list || id !== mine || tab !== 'saves' || shape !== 'slots') return;
  S.list = list;
  if (!list.some(x => x.id === S.cur)) { S.cur = list[0]?.id || null; S.time = 0; }
  slotsList();
  const now = list.find(x => x.id === S.cur);
  // Игра сохранилась заново: показываем новое
  if (now && now.time !== S.time) await slotLoad(now);
  slotFields();
}
function slotsList() {
  grid($('#sl'), 'slots', [{ t: tx`Файл`, get: x => x.id.split('/').pop() }, { t: tx`Время`, w: '180px', k: 'time', html: x => `<span>${when(x.time)}</span>` }], S.list, {
    empty: tx`Сохранений не нашлось. Сохранитесь в игре, и файл появится здесь.`, cls: x => x.changed ? 'hot' : '',
    select: async x => { if (x.id === S.cur) return; S.cur = x.id; S.q = ''; S.bar = ''; await slotLoad(x); slotFields(); }, menu: x => [[tx`Вернуть, как записала игра`, () => slotBack(x), { off: !x.changed }]]
  });
  const g = $('#sl')._g, n = g.rows.findIndex(x => x.id === S.cur);
  if (n >= 0 && g.cur !== n) { g.cur = n; gridLines($('#sl')); }
}
async function slotLoad(x) {
  const mine = id;
  try { const v = await call('slot', { id, slot: x.id }); if (id !== mine || S.cur !== x.id) return; S.fields = v; S.error = ''; } catch (e) { S.fields = []; S.error = told(e); }
  S.time = x.time;
  if (!S.fields.some(f => f.group === S.group)) S.group = S.fields[0]?.group || 'main';
}
function slotFields() {
  if (tab !== 'saves' || shape !== 'slots') return;
  const all = S.fields || [], have = Object.entries(SGROUP).filter(([k]) => all.some(f => f.group === k)), now = S.list.find(x => x.id === S.cur);
  const bar = have.length ? `${pills('sg', have.map(([k, n]) => [k, n, { main: 'coins', items: 'bag', vars: 'hash', flags: 'toggle' }[k]]), S.group)}<input id="slq" type="search" aria-label="${tx`Найти`}" placeholder="${tx`Найти`}" value="${esc(S.q)}"><span class="grow"></span><button data-slot="back" ${now?.changed ? '' : 'disabled'}>${ic('undo')}${tx`Вернуть, как записала игра`}</button>` : '';
  const key = [S.group, S.cur, !!now?.changed, have.length].join();
  if (S.bar !== key) { S.bar = key; $('#sb').innerHTML = bar; }
  const q = S.q.toLowerCase(), rows = all.filter(f => f.group === S.group && (!q || told(f.name).toLowerCase().includes(q)));
  const flag = S.group === 'flags';
  grid($('#g'), 'slot' + S.group, [{ t: tx`Что это`, w: 'minmax(0,2fr)', get: x => slotName(x.name) }, flag ? { t: tx`Включён`, w: '110px', check: true, get: x => x.value === true, set: slotSet } : { t: tx`Значение`, w: '180px', get: x => x.value, keep: true, set: slotSet }], rows, { empty: S.error ? esc(S.error) : q ? tx`Такого в этом сохранении нет.` : S.cur ? tx`Читаем сохранение.` : tx`Выберите сохранение.` });
}
const slotName = s => { const i = s.lastIndexOf(', '); return i > 0 ? s.slice(0, i + 2) + told(s.slice(i + 2)) : told(s); };
async function slotSet(x, v) {
  if (typeof x.value === 'number') {
    v = Number(String(v).replace(',', '.'));
    if (!Number.isFinite(v)) return toast(tx`Сюда нужно число`);
  }
  if (v === x.value) return;
  const slot = S.cur;
  if (await run('slot_set', { id, slot, what: x.id, old: x.value, new: v }) === undefined) { S.time = 0; return slotsView(); }
  x.value = v;
  const list = await run('slots', { id });
  if (list && S.cur === slot) { S.list = list; S.time = list.find(l => l.id === slot)?.time || 0; slotsList(); slotFields(); }
}
async function slotBack(x) {
  if (!await ask(tx`Вернуть сохранение, как его записала игра?`, tx`Все ваши правки в этом файле пропадут.`, tx`Вернуть`)) return;
  if (await run('slot_restore', { id, slot: x.id }) !== undefined) toast(tx`Сохранение возвращено`);
  S.time = 0; slotsView();
}
document.addEventListener('click', e => {
  const b = e.target.closest('[data-sg],[data-slot],[data-copytab]');
  if (!b) return;
  if (b.dataset.copytab) { COPY.tab = b.dataset.copytab; shape = ''; return draw(); }
  if (b.dataset.slot) return slotBack(S.list.find(x => x.id === S.cur));
  S.group = b.dataset.sg; S.q = ''; slotFields();
});
document.addEventListener('input', e => { if (e.target.id === 'slq') { S.q = e.target.value; slotFields(); } });
