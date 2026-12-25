'use strict';
/* «Почему не работает?»: программа сама ищет причину и предлагает, что сделать. */
const DOC = { on: false, r: null, net: null };
const LEVEL = () => [tx`Хорошо`, tx`Может мешать`, tx`Мешает`];
const FIX = {
  scan: [tx`Поискать текст`, async () => { if (await run('scan', { id }) !== undefined) doctorRun(); }],
  translate: [tx`Перевести игру`, () => { A.back(); A.translate(); }],
  show: [tx`Вернуть перевод в игру`, async () => { await run('set_shown', { id, on: true }); doctorRun(); }],
  install: [tx`Записать перевод снова`, async () => { if (await run('reinstall', { id }) !== undefined) toast(tx`Перевод записан в игру`); doctorRun(); }],
  font: [tx`Заменять, если нет букв`, async () => { await run('set_font', { id, mode: '', file: null }); G.font = null; doctorRun(); }],
  play: [tx`Играть`, () => { A.back(); A.play(); }],
  broken: [tx`Показать строки`, () => { DOC.on = false; Object.assign(T, { f: 'new', q: '', place: '' }); shape = ''; tab = ''; openTab('text'); }],
  auto: [tx`Включить «Авто»`, async () => { await setting('provider', 'auto'); doctorRun(); }]
};
async function doctorOpen() {
  if (!await leave()) return;
  clearTimeout(timer);
  LEX.on = CAST.on = SCR.on = false; DOC.on = true;
  shape = 'settings';
  capbar(tx`Почему не работает?`, `<button class="go" data-doc="done">${tx`Готово`}</button>`);
  $('#foot').innerHTML = `<span>${tx`Проверка ничего не меняет в игре`}</span>`;
  $('#main').innerHTML = `<div class="view"><div class="pad" style="flex:none"><div class="row"><h1 id="dt"></h1><span class="grow"></span><button data-doc="copy" id="dc" disabled>${tx`Скопировать отчёт для ИИ`}</button><button data-doc="again">${tx`Проверить заново`}</button></div><p class="mist s">${tx`Если причина не нашлась, отдайте отчёт любому ИИ или автору программы. Текста игры, путей и ключей в нём нет.`}</p></div><div class="checks" id="dl"></div></div>`;
  doctorRun();
}
async function doctorRun() {
  const mine = id;
  DOC.r = DOC.net = null; doctorView();
  const r = await run('doctor', { id });
  if (!r || !DOC.on || id !== mine) return;
  DOC.r = r; doctorView();
  // Переводчик отвечает не сразу, остальное показываем без него
  let c;
  try { await call('check', { provider: cfg.provider }); c = { level: 0, text: tx`Переводчик отвечает.` }; } catch (e) { c = { level: 2, text: told(e), fix: cfg.provider === 'auto' ? null : 'auto' }; }
  if (DOC.on && id === mine && DOC.r === r) { DOC.net = c; doctorView(); }
}
const checks = () => DOC.r ? [...DOC.r.checks, ...(DOC.net ? [DOC.net] : [])].sort((a, b) => b.level - a.level) : [];
function doctorView() {
  if (!DOC.on || !$('#dl')) return;
  const list = checks(), top = Math.max(0, ...list.map(c => c.level));
  $('#dt').textContent = !DOC.r ? tx`Проверяем` : top > 1 ? tx`Причина нашлась` : !DOC.net ? tx`Проверяем переводчик` : top ? tx`Явных помех нет, но есть что проверить` : tx`Помех не нашлось`;
  $('#dc').disabled = !DOC.net;
  $('#dl').innerHTML = (DOC.r?.error ? `<p class="note">${esc(told(DOC.r.error))}</p>` : '') + list.map(c => `<div class="check l${c.level}"><b>${LEVEL()[c.level]}</b><span>${esc(told(c.text))}</span>${c.fix ? `<button data-fix="${c.fix}">${FIX[c.fix][0]}</button>` : ''}</div>`).join('');
}
function doctorReport() {
  const f = DOC.r.facts, s = f.stats;
  return [
    tx`Я пользуюсь программой OctopusBridge, она переводит игры. Перевод или связь с игрой не работает. Ниже то, что программа проверила сама. Объясни простыми словами, в чём может быть причина и что попробовать по шагам. Если данных мало, напиши, что ещё посмотреть.`, '',
    `OctopusBridge ${f.version}, Windows ${f.windows}`, tx`Движок: ${told(f.engine)}`,
    tx`Строк: ${s.total}, готово: ${s.done}, ждут: ${s.fresh}, без кодов: ${s.broken}, служебных: ${s.skipped}`,
    tx`Переводчик: ${f.provider}, язык перевода: ${f.target}`,
    tx`Кодировка Windows: ${f.codepage}, для игры выбрано: ${f.locale || 'auto'}`,
    f.ascii ? tx`В пути к игре только латинские буквы` : tx`В пути к игре есть нелатинские буквы`, '',
    ...checks().map(c => `- ${LEVEL()[c.level]}: ${told(c.text)}`), ...(DOC.r.error ? ['', tx`Последнее сообщение программы: ${told(DOC.r.error)}`] : [])
  ].join('\n');
}
document.addEventListener('click', e => {
  const b = e.target.closest('[data-doc],[data-fix]'), d = b?.dataset;
  if (!d) return;
  if (d.fix) { b.disabled = true; return FIX[d.fix][1](); }
  if (d.doc === 'open') doctorOpen();
  else if (d.doc === 'done') A.back();
  else if (d.doc === 'again') doctorRun();
  else { copy(doctorReport()); toast(tx`Отчёт скопирован. Вставьте его в чат с любым ИИ.`); }
});
