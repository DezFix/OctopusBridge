'use strict';
/* Перевод с экрана для игр, движок которых программа не знает. */
const SCR = { on: false, list: [], langs: [], win: null, lang: localStorage.getItem('screen-lang') || '', st: {}, t: 0 };

async function screenOpen() {
  if (!await leave()) return;
  clearTimeout(timer);
  LEX.on = CAST.on = DOC.on = false; SCR.on = true; id = null;
  shape = 'settings';
  capbar(tx`Перевод с экрана`, `<button class="go" data-scr="done">${tx`Готово`}</button>`);
  $('#foot').innerHTML = `<span>${tx`В игру ничего не попадает, её файлы не меняются`}</span>`;
  $('#main').innerHTML = `<div class="split"><div class="side pad" id="sp"></div><div class="pane grow"><div class="bar"><h2>${tx`Открытые окна`}</h2><span class="mist s">${tx`Запустите игру и выберите её окно`}</span><span class="grow"></span><button data-scr="again">${tx`Обновить список`}</button></div><div id="g"></div></div></div>`;
  SCR.langs = await run('ocr_langs') || [];
  if (!SCR.langs.some(l => l[0] === SCR.lang)) SCR.lang = (SCR.langs.find(l => l[0].startsWith('ja')) || SCR.langs.find(l => l[0].startsWith('en')) || SCR.langs[0] || [''])[0];
  screenList(); screenTick();
}
async function screenList() {
  SCR.list = await run('screen_windows') || [];
  if (!SCR.list.some(w => w.id === SCR.win)) SCR.win = null;
  if (!SCR.on || !$('#g')) return;
  grid($('#g'), 'screens', [{ t: tx`Окно`, k: 'title' }], SCR.list, { empty: tx`Окон не видно.`, select: w => { SCR.win = w.id; screenSide(); }, open: w => { SCR.win = w.id; screenGo(); } });
}
async function screenTick() {
  clearTimeout(SCR.t);
  if (!SCR.on) return;
  SCR.st = await call('screen_state').catch(() => ({}));
  screenSide();
  SCR.t = setTimeout(screenTick, 700);
}
function screenSide() {
  const el = $('#sp'), s = SCR.st;
  if (!SCR.on || !el) return;
  const paid = cfg.provider === 'deepl' || cfg.provider === 'ai' && !isLocal(cfg.ai_url);
  const html = `<h1>${s.on ? tx`Переводим` : tx`Перевод поверх игры`}</h1>
    <p>${s.on ? tx`Окно: ${esc(s.title)}. Вернитесь в игру: перевод виден только над ней.` : tx`Для игр, движок которых программа не знает. Она читает текст с картинки и показывает перевод сверху.`}</p>
    ${s.on ? `<p class="n">${s.shown ? tx`Надписей на экране: ${num(s.lines)}` : tx`Перевод спрятан`}</p>` : ''}${s.error ? `<p class="note s">${esc(told(s.error))}</p>` : ''}
    ${SCR.langs.length ? `<label class="f">${tx`Язык текста в игре`}<select data-scr-lang ${s.on ? 'disabled' : ''}>${options(SCR.langs.map(l => [esc(l[0]), esc(l[1])]), SCR.lang)}</select></label>` : `<p class="note s">${tx`Windows пока не умеет читать ни одного языка.`}</p>`}
    <div><button class="link" data-scr="lang">${tx`Добавить язык в Windows`}</button></div>
    <label class="f">${tx`Перевести на`}<select data-set="target" ${s.on ? 'disabled' : ''}>${options(LANGS, cfg.target)}</select></label><label class="f">${tx`Переводчик`}<select data-set="provider">${options(ENGINES, cfg.provider)}</select></label>
    ${paid ? `<p class="mist s">${tx`Этот переводчик платный или с лимитом, а новые надписи уходят ему всё время.`}</p>` : ''}
    ${s.on ? `<button class="big" data-scr="stop">${ic('stop')}${tx`Остановить`}</button>` : `<button class="go big" data-scr="go" ${SCR.win && SCR.lang ? '' : 'disabled'}>${ic('play')}${tx`Переводить это окно`}</button>`}
    <p class="mist s">${tx`F8 прячет и возвращает перевод. Игра должна быть в окне, а не на весь экран. Рукописные и очень мелкие буквы читаются плохо.`}</p>`;
  if (el._h !== html) { el._h = html; el.innerHTML = html; }
}
async function screenGo() {
  if (!SCR.win || !SCR.lang) return;
  if (await run('screen_start', { window: SCR.win, lang: SCR.lang }) !== undefined) toast(tx`Вернитесь в игру: перевод появится над ней`);
  screenTick();
}
document.addEventListener('click', e => {
  const d = e.target.closest('[data-scr]')?.dataset.scr;
  if (d === 'open') screenOpen();
  else if (d === 'done') { SCR.on = false; home(); }
  else if (d === 'again') screenList();
  else if (d === 'lang') run('ocr_setup');
  else if (d === 'go') screenGo();
  else if (d === 'stop') run('screen_stop').then(screenTick);
});
document.addEventListener('change', e => { if ('scrLang' in e.target.dataset) { SCR.lang = e.target.value; localStorage.setItem('screen-lang', SCR.lang); screenSide(); } });
