'use strict';
/* Автокликер и запись действий. Работают с окном игры, поэтому есть у всех движков. */
const TOOL = { of: null, at: 0, busy: false, s: null };
const TOOL_KEYS = [[1, tx`Левая кнопка мыши`], [2, tx`Правая кнопка мыши`], [13, 'Enter'], [32, tx`Пробел`], [90, 'Z'], [88, 'X']];
/** Как часто нажимать: пауза в миллисекундах и сколько это раз в секунду. */
const TOOL_PACE = [[1000, 1], [500, 2], [200, 5], [100, 10], [50, 20]];
const toolTime = ms => { const s = Math.floor(ms / 1000); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`; };
const toolName = r => r.name || tx`Запись ${r.n}`;
const toolPick = (name, list, v) => `<div class="chips">${list.map(([k, n]) => `<button data-tool="${name}" data-v="${k}" aria-pressed="${k === v}">${n}</button>`).join('')}</div>`;

async function toolsLoad() {
  const mine = id;
  TOOL.busy = true; TOOL.at = Date.now();
  try { const s = await call('tools', { id: mine }); if (id === mine) { TOOL.of = mine; TOOL.s = s; } } catch (e) { if (TOOL.of !== mine) toast(e); }
  TOOL.busy = false;
  if (id === mine && tab === 'tools' && inside()) draw();
}
const toolState = now => ({ click: tx`Автокликер нажимает, ${toolTime(now.ms)}`, record: tx`Идёт запись, ${toolTime(now.ms)}`, play: tx`Повтор ${now.round}, ${toolTime(now.ms)}` }[now.mode] || tx`Нажмите кнопку здесь или клавишу в игре. Вернётесь сюда, и всё остановится.`);
function toolsPage() {
  if (!TOOL.busy && Date.now() - TOOL.at > 350) toolsLoad();
  const s = TOOL.of === id && TOOL.s;
  if (!s) return paint('tools?' + id, '<div class="view"></div>');
  const c = s.cfg, e = s.now.error;
  const box = (k, i, name, keys, about, body) => `<section class="box" data-off="${!c[k]}"><label class="head">${ic(i)}<h2>${name}</h2>${keys.map(x => `<kbd>${x}</kbd>`).join('')}<input class="sw" type="checkbox" data-tool="${k}" aria-label="${name}" ${c[k] ? 'checked' : ''}></label>${c[k] ? `<p class="mist s">${about}</p>${body}` : ''}</section>`;
  const go = (what, i, name) => `<button class="go big" data-tool="go" data-v="${what}">${ic(i)}${name}</button>`;
  const rows = s.records.map(r => `<div data-pick="${r.n === s.pick}"><button class="go" data-tool="go" data-v="play" data-n="${r.n}" title="${tx`Повторить`}" aria-label="${tx`Повторить`}">${ic('play')}</button><input data-tool="name" data-n="${r.n}" maxlength="60" aria-label="${tx`Название записи`}" value="${esc(toolName(r))}">${r.n === s.pick ? '<kbd>F8</kbd>' : ''}<span class="mist s n">${toolTime(r.ms)}</span><button class="quiet" data-tool="drop" data-n="${r.n}" title="${tx`Удалить`}" aria-label="${tx`Удалить`}">${ic('trash')}</button></div>`).join('');
  // Каждый инструмент в своём боксе: новый просто встаёт рядом
  paint('tools' + JSON.stringify([id, c, s.pick, s.records, e]), `<div class="view"><div class="body" data-keep="tools"><p class="n toolhint" id="tool-now" role="status"></p>${e ? `<p class="note s toolhint">${esc(told(e))}</p>` : ''}<div class="boxes">
    ${box('click', 'bolt', tx`Автокликер`, ['F6'], tx`Сам нажимает кнопку, пока вы не остановите.`, `${go('click', 'play', tx`Начать`)}<label class="f">${tx`Что нажимать`}<select data-tool="key">${options(TOOL_KEYS, c.key)}</select></label><div class="f">${tx`Нажатий в секунду`}${toolPick('every', TOOL_PACE, c.every)}</div>`)}
    ${box('record', 'pen', tx`Запись и повтор`, ['F7', 'F8'], tx`Запоминает мышь и клавиши, потом повторяет.`, `${go('record', 'pen', tx`Записать`)}${rows ? `<div class="todo">${rows}</div><div class="f">${tx`Сколько раз повторить`}${toolPick('times', [[1, 1], [5, 5], [20, 20], [100, 100], [0, tx`Без конца`]], c.times)}</div><div class="f">${tx`Скорость повтора`}${toolPick('speed', [[0.5, '×0.5'], [1, '×1'], [2, '×2'], [4, '×4']], c.speed)}</div>` : `<p class="mist s">${tx`Записей пока нет.`}</p>`}`)}
  </div></div></div>`);
  const now = toolState(s.now), el = $('#tool-now');
  if (el && el.textContent !== now) el.textContent = now;
}
async function toolSet(k, v) {
  // Быстрые щелчки по разным кнопкам не должны затирать друг друга
  Object.assign(TOOL.s.cfg, { pick: TOOL.s.pick ?? 0, [k]: v });
  await run('tools_set', { id, cfg: TOOL.s.cfg });
  toolsLoad();
}
document.addEventListener('change', async e => {
  const t = e.target, k = t.dataset.tool;
  if (!k || TOOL.of !== id) return;
  if (k !== 'name') return toolSet(k, t.type === 'checkbox' ? t.checked : +t.value);
  await run('tools_record', { id, n: +t.dataset.n, name: t.value.trim() });
  toolsLoad();
});
document.addEventListener('click', async e => {
  const b = e.target.closest('button[data-tool]'), k = b?.dataset.tool, n = +b?.dataset.n || null;
  if (!k || TOOL.of !== id) return;
  if (k === 'go') { await run('tools_go', { id, what: b.dataset.v, n }); return toolsLoad(); }
  if (k !== 'drop') return toolSet(k, +b.dataset.v);
  const r = TOOL.s.records.find(x => x.n === n), mine = id;
  if (!r || !await ask(tx`Удалить «${toolName(r)}»?`, tx`Вернуть запись будет нельзя.`, tx`Удалить`)) return;
  await run('tools_record', { id: mine, n, name: null });
  toolsLoad();
});
