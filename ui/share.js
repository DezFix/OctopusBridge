'use strict';
/* Таблица перевода: замена, обмен файлами. Здесь же вопрос о цене перед платным переводом. */
const R = { on: false, what: '', to: '', case: false, word: false, t: 0 };
const look = () => ({ query: T.q, filter: T.f, place: T.place });

/* ── Замена ── */
function replaceBar() {
  const b = $('#rep');
  if (!b) return;
  b.hidden = !R.on;
  if (!R.on) { b.innerHTML = ''; return; }
  if (!b.innerHTML) {
    b.innerHTML = `<input id="ra" aria-label="${tx`Что заменить в переводе`}" placeholder="${tx`Что заменить в переводе`}" value="${esc(R.what)}"><input id="rb" aria-label="${tx`На что`}" placeholder="${tx`На что`}" value="${esc(R.to)}"><label class="chk"><input type="checkbox" id="rc" ${R.case ? 'checked' : ''}>${tx`С учётом регистра`}</label><label class="chk"><input type="checkbox" id="rw" ${R.word ? 'checked' : ''}>${tx`Только целые слова`}</label><button class="go" data-rep="go" id="rg" disabled></button><button data-rep="undo" id="ru">${tx`Отменить замену`}</button><span class="mist s" id="rn"></span>`;
    $('#ra').focus();
    replaceCount();
  }
  $('#ru').hidden = !st.undo;
}
async function replaceCount() {
  if (!$('#rg')) return;
  const mine = ++R.t, r = R.what ? await run('replace', { id, look: look(), what: R.what, to: R.to, case: R.case, word: R.word, dry: true }) : [0, 0];
  if (mine !== R.t || !r || !$('#rg')) return;
  $('#rg').textContent = tx`Заменить: ${num(r[0])}`;
  $('#rg').disabled = !r[0] || !!st.busy;
  $('#rn').textContent = r[1] ? tx`Не тронем, иначе пропадут коды игры: ${num(r[1])}` : R.what ? tx`Меняются строки, которые показаны в таблице` : '';
}
async function replaceGo() {
  const r = await run('replace', { id, look: look(), what: R.what, to: R.to, case: R.case, word: R.word, dry: false });
  if (!r) return;
  toast(tx`Заменено строк: ${num(r[0])}`);
  reload(true); await tick(); replaceCount();
}
async function replaceUndo() {
  const n = await run('replace_undo', { id });
  if (n === undefined) return;
  toast(tx`Возвращено строк: ${num(n)}`);
  reload(true); await tick(); replaceCount();
}
document.addEventListener('click', e => {
  const b = e.target.closest('[data-rep]'), d = b?.dataset.rep;
  if (d === 'bar') { R.on = !R.on; b.setAttribute('aria-pressed', R.on); replaceBar(); }
  else if (d === 'go') replaceGo();
  else if (d === 'undo') replaceUndo();
  else if (d === 'share') { const r = b.getBoundingClientRect(); menu(r.left, r.bottom, [[tx`Сохранить перевод в файл`, shareSave], [tx`Загрузить перевод из файла`, shareLoad, { off: st.busy }]]); }
});
document.addEventListener('input', e => {
  const k = { ra: 'what', rb: 'to', rc: 'case', rw: 'word' }[e.target.id];
  if (!k) return;
  R[k] = e.target.type === 'checkbox' ? e.target.checked : e.target.value;
  clearTimeout(replaceBar.t); replaceBar.t = setTimeout(replaceCount, 200);
});
document.addEventListener('keydown', e => { if (e.key === 'Enter' && ['ra', 'rb'].includes(e.target.id) && !$('#rg').disabled) replaceGo(); });

/* ── Обмен ── */
const SHARE = () => [{ name: tx`Файл OctopusBridge`, extensions: ['json'] }, { name: tx`Таблица Excel`, extensions: ['xlsx'] }, { name: tx`Таблица CSV`, extensions: ['csv'] }];
async function shareSave() {
  const name = game.name.replace(/[\\/:*?"<>|]/g, ' ').trim() || 'game';
  const path = await window.__TAURI__.dialog.save({ title: tx`Сохранить перевод в файл`, defaultPath: `${name}.${cfg.target}.json`, filters: SHARE() });
  const n = path && await run('share_save', { id, path });
  if (n) toast(tx`Сохранено строк: ${num(n)}. Файлов игры внутри нет.`);
}
async function shareLoad() {
  const path = await window.__TAURI__.dialog.open({ title: tx`Загрузить перевод из файла`, filters: [{ name: tx`Перевод или таблица`, extensions: ['json', 'xlsx', 'csv', 'tsv'] }] });
  const p = path && await run('share_load', { id, path, own: false, dry: true });
  if (!p) return;
  const lines = [p.fresh && tx`Новых переводов: ${num(p.fresh)}`, p.changed && tx`Заменят машинный перевод: ${num(p.changed)}`, p.unknown && tx`Нет в этой игре: ${num(p.unknown)}`, p.broken && tx`Без кодов игры, пропустим: ${num(p.broken)}`].filter(Boolean);
  if (!p.fresh && !p.changed && !p.own) return ask(tx`Загружать нечего`, lines.length ? lines.join('. ') + '.' : tx`Всё из этого файла в игре уже есть.`, tx`Понятно`);
  const r = await form(tx`Загрузить перевод?`, { own: false }, () => [...(lines.length ? [{ k: 'p', t: lines.join('. ') + '.' }] : []), ...(p.own ? [F.b(tx`Заменить и мои правки: ${num(p.own)}`, 'own')] : [])], tx`Загрузить`);
  if (!r) return;
  const done = await run('share_load', { id, path, own: !!r.own, dry: false });
  if (done) toast(tx`Загружено строк: ${num(done.fresh + done.changed + (r.own ? done.own : 0))}`);
  reload(true); tick();
}

/* ── Цена ── */
const money = v => v < 0.01 ? tx`меньше цента` : v.toLocaleString(LOCALE, { style: 'currency', currency: 'USD' });
/** Спросить перед платным переводом. Мелочь и бесплатное не спрашиваем. */
async function payOk(again = false, who = null) {
  if (cfg.provider !== 'ai' && cfg.provider !== 'deepl' || cfg.provider === 'ai' && isLocal(cfg.ai_url)) return true;
  const mine = id, r = await run('cost', { id, again, who });
  if (!r || id !== mine) return false;
  const c = r.cost;
  if (c.lines < 30) return true;
  if (cfg.provider === 'deepl') {
    const left = r.usage && r.usage[1] - r.usage[0];
    return ask(tx`Перевести через DeepL?`, tx`Уйдёт знаков: ${num(c.chars)}, строк: ${num(c.lines)}.` + (r.usage ? ' ' + (left < c.chars ? tx`В этом месяце осталось только ${num(left)}: на всё не хватит.` : tx`В этом месяце осталось ${num(left)}.`) : ''), tx`Перевести`);
  }
  const sum = r.price && (c.input * r.price[0] + c.output * r.price[1]) / 1e6;
  return ask(sum !== null ? sum ? tx`Перевести примерно за ${money(sum)}?` : tx`Перевести? Эта модель бесплатная` : tx`Перевести через ИИ?`,
    tx`Строк: ${num(c.lines)}, токенов примерно ${num(c.input)} туда и ${num(c.output)} обратно.` + ' ' + (sum !== null ? tx`Это оценка: модели, которые рассуждают, тратят в несколько раз больше.` : tx`Цену модели можно вписать в настройках, тогда программа посчитает сумму.`), tx`Перевести`);
}
