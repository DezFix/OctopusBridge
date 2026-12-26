'use strict';
/* Перевод с экрана для игр, движок которых программа не знает. */
const SCR = { on: false, list: [], win: null, lang: localStorage.getItem('screen-lang') || '', st: {}, t: 0 };

/** Языки, которые программа читает с картинки. list: [код, сколько байт ещё скачать]. */
const EYE = { list: null, get: '', p: 0 };
const EYES = { ja: tx`Японский`, en: tx`Английский`, 'zh-CN': tx`${tx`Китайский`}, упрощённый`, 'zh-TW': tx`${tx`Китайский`}, традиционный`, ko: tx`Корейский`, ru: tx`Русский`, uk: tx`Украинский`, be: tx`Белорусский`, bg: tx`Болгарский`, de: tx`Немецкий`, fr: tx`Французский`, es: tx`Испанский`, pt: tx`Португальский`, it: tx`Итальянский`, pl: tx`Польский`, tr: tx`Турецкий`, cs: tx`Чешский`, hu: tx`Венгерский`, ro: tx`Румынский`, id: tx`Индонезийский`, th: tx`Тайский`, hi: tx`Хинди` };
async function eyeLoad() { EYE.list = await run('ocr_langs') || []; }
const eyeLeft = l => EYE.list?.find(x => x[0] === l)?.[1] ?? 0;
/** Язык, выбранный раньше. Прежние версии помнили язык Windows, например en-US. */
const eyePick = l => { const has = c => EYE.list?.some(x => x[0] === c), short = l.split('-')[0]; return has(l) ? l : has(short) ? short : 'ja'; };
const eyeOptions = l => options((EYE.list || []).map(([c, n]) => [c, EYES[c] + (n ? ' · ' + kb(n) : '')]), l);
/** Кнопка загрузки языка. Готовому языку она не нужна. */
const eyeButton = l => EYE.get ? `<button data-eye="stop">${ic('stop')}${tx`Скачано ${EYE.p}%. Отменить`}</button>` : eyeLeft(l) ? `<button class="go" data-eye="${l}">${ic('down')}${tx`Скачать язык: ${kb(eyeLeft(l))}`}</button>` : '';
function eyeDraw() { if (SCR.on) screenSide(); else if (picLive()) draw(); }
async function eyeGet(l) {
  EYE.get = l; EYE.p = 0; eyeDraw();
  let error = '';
  try { await call('ocr_get', { lang: l }); } catch (e) { error = String(e); }
  EYE.get = '';
  await eyeLoad(); eyeDraw();
  // Картинку открыли раньше, чем скачали язык: читаем её сейчас
  if (!error && P.cur && !P.cur.lines) { P.cur.blocks = null; picShow(P.cur); }
  toast(error || tx`Язык скачан, интернет для чтения больше не нужен`);
}
document.addEventListener('click', e => {
  const d = e.target.closest('[data-eye]')?.dataset.eye;
  if (d === 'stop') run('ocr_stop'); else if (d) eyeGet(d);
});

async function screenOpen() {
  if (!await leave()) return;
  clearTimeout(timer);
  subOff(); SCR.on = true; id = null;
  shape = 'settings';
  capbar(tx`Перевод с экрана`, '', '', ['data-scr="done"', tx`Назад`]);
  $('#foot').innerHTML = `<span>${tx`В игру ничего не попадает, её файлы не меняются`}</span>`;
  $('#main').innerHTML = `<div class="split"><div class="side pad" id="sp"></div><div class="pane grow"><div class="bar"><h2>${tx`Открытые окна`}</h2><span class="mist s">${tx`Запустите игру и выберите её окно`}</span><span class="grow"></span><button data-scr="again">${ic('again')}${tx`Обновить список`}</button></div><div id="g"></div></div></div>`;
  await eyeLoad(); SCR.lang = eyePick(SCR.lang);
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
    <label class="f">${tx`Язык текста в игре`}<select data-scr-lang ${s.on || EYE.get ? 'disabled' : ''}>${eyeOptions(SCR.lang)}</select></label>${s.on ? '' : eyeButton(SCR.lang)}
    <label class="f">${tx`Перевести на`}<select data-set="target" ${s.on ? 'disabled' : ''}>${options(LANGS, cfg.target)}</select></label><label class="f">${tx`Переводчик`}<select data-set="provider">${options(ENGINES, cfg.provider)}</select></label>
    ${paid ? `<p class="mist s">${tx`Этот переводчик платный или с лимитом, а новые надписи уходят ему всё время.`}</p>` : ''}
    ${s.on ? `<button class="big" data-scr="stop">${ic('stop')}${tx`Остановить`}</button>` : `<button class="go big" data-scr="go" ${SCR.win && !EYE.get && !eyeLeft(SCR.lang) ? '' : 'disabled'}>${ic('play')}${tx`Переводить это окно`}</button>`}
    <p class="mist s">${tx`F8 прячет и возвращает перевод. Игра должна быть в окне, а не на весь экран. Рукописные и очень мелкие буквы читаются плохо.`}</p>`;
  if (el._h !== html) { el._h = html; el.innerHTML = html; }
}
async function screenGo() {
  if (!SCR.win) return;
  if (eyeLeft(SCR.lang)) return toast(tx`Сначала скачайте язык: кнопка слева`);
  if (await run('screen_start', { window: SCR.win, lang: SCR.lang }) !== undefined) toast(tx`Вернитесь в игру: перевод появится над ней`);
  screenTick();
}
document.addEventListener('click', e => {
  const d = e.target.closest('[data-scr]')?.dataset.scr;
  if (d === 'open') screenOpen();
  else if (d === 'done') { SCR.on = false; home(); }
  else if (d === 'again') screenList();
  else if (d === 'go') screenGo();
  else if (d === 'stop') run('screen_stop').then(screenTick);
});
document.addEventListener('change', e => { if ('scrLang' in e.target.dataset) { SCR.lang = e.target.value; localStorage.setItem('screen-lang', SCR.lang); screenSide(); } });
