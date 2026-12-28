'use strict';
/* Автокликер и запись действий. Работают с окном игры, поэтому есть у всех движков. */
const TOOL = { of: null, at: 0, busy: false, s: null };
const TOOL_KEYS = [[1, tx`Левая кнопка мыши`], [2, tx`Правая кнопка мыши`], [13, 'Enter'], [32, tx`Пробел`], [90, 'Z'], [88, 'X']];
const toolTime = ms => { const s = Math.floor(ms / 1000); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`; };
const toolName = r => r.name || tx`Запись ${r.n}`;
const toolsOpen = () => tab === 'tools' && inside();

async function toolsLoad() {
  const mine = id;
  TOOL.busy = true; TOOL.at = Date.now();
  try { const s = await call('tools', { id: mine }); if (id === mine) { TOOL.of = mine; TOOL.s = s; } } catch (e) { if (TOOL.of !== mine) toast(e); }
  TOOL.busy = false;
  if (id === mine && toolsOpen()) draw();
}
function toolState({ on, now }) {
  if (!on) return tx`Выключено, клавиши не работают`;
  return { click: tx`Автокликер щёлкает, ${toolTime(now.ms)}`, record: tx`Идёт запись, ${toolTime(now.ms)}`, play: tx`Повтор ${now.round}, ${toolTime(now.ms)}` }[now.mode] || tx`Включено. Вернитесь в игру и нажмите клавишу`;
}
function toolsPage() {
  if (!TOOL.busy && Date.now() - TOOL.at > 350) toolsLoad();
  const s = TOOL.of === id && TOOL.s;
  if (!s) return paint('tools?' + id, '<div class="view"></div>');
  const c = s.cfg, r = s.records.find(x => x.n === s.pick), e = s.now.error;
  paint('tools' + JSON.stringify([id, s.on, c, s.pick, s.records, e]), `<div class="view"><div class="body" data-keep="tools"><div class="cheat">
    <section class="wide">${tog('data-tool="on"', 'bolt', tx`Включить автокликер и запись`, s.on)}<p class="s n" id="tool-now" role="status"></p>${e ? `<p class="note s">${esc(told(e))}</p>` : ''}
      <p class="mist s">${tx`Работают, только пока впереди окно игры. Переключились на другое окно, и всё остановилось. Начало и конец слышно по звуку.`}</p></section>
    <section><h2>${tx`Автокликер`}</h2><p class="s">${tx`F6 в игре: начать и остановить`}</p>
      <label class="f">${tx`Что нажимать`}<select data-tool="key">${TOOL_KEYS.map(([k, n]) => `<option value="${k}" ${k === c.key ? 'selected' : ''}>${n}</option>`).join('')}</select></label>
      <label class="f">${tx`Пауза между нажатиями, мс`}<input type="number" min="20" max="3600000" step="10" data-tool="every" value="${c.every}"></label>
      <p class="mist s">${tx`Мышь щёлкает там, где стоит указатель. 1000 мс это одна секунда.`}</p></section>
    <section><h2>${tx`Запись действий`}</h2><p class="s">${tx`F7 в игре: начать и закончить запись`}<br>${tx`F9 в игре: повторить и остановить`}</p>
      ${r ? `<label class="f">${tx`Что повторять`}<select data-tool="pick">${s.records.map(x => `<option value="${x.n}" ${x === r ? 'selected' : ''}>${esc(toolName(x))} · ${toolTime(x.ms)}</option>`).join('')}</select></label>
      <div class="row"><input data-tool="name" class="grow" style="width:auto" maxlength="60" aria-label="${tx`Название записи`}" value="${esc(toolName(r))}"><button data-tool="drop">${ic('trash')}${tx`Удалить`}</button></div>` : `<p class="mist s">${tx`Записей пока нет.`}</p>`}</section>
    <section><h2>${tx`Повтор`}</h2><label class="f">${tx`Сколько раз повторить, 0 без конца`}<input type="number" min="0" max="100000" data-tool="times" value="${c.times}"></label>
      <label class="f">${tx`Скорость повтора: ×${c.speed}`}<input type="range" min="0.25" max="4" step="0.25" data-tool="speed" value="${c.speed}"></label>
      <p class="mist s">${tx`Записываются движения мыши, её кнопки и клавиши, кроме Alt и Win. Колесо не записывается. Одна запись не длиннее 10 минут.`}</p></section></div></div></div>`);
  const now = toolState(s), el = $('#tool-now');
  if (el && el.textContent !== now) el.textContent = now;
}
document.addEventListener('change', async e => {
  const k = e.target.dataset.tool, t = e.target, s = TOOL.s;
  if (!k || !s || TOOL.of !== id) return;
  if (k === 'on') await run('tools_on', { id, on: t.checked });
  else if (k === 'name') await run('tools_record', { id, n: s.pick, name: t.value.trim() || tx`Запись ${s.pick}` });
  else {
    const v = Math.max(+t.min || 0, +t.value || 0);
    await run('tools_set', { id, cfg: { ...s.cfg, pick: s.pick ?? 0, [k]: k === 'speed' ? v : Math.round(v) } });
  }
  // Программа могла поправить значение: показываем то, что она приняла
  shape = '';
  toolsLoad();
});
document.addEventListener('click', async e => {
  if (e.target.closest('button')?.dataset.tool !== 'drop') return;
  const r = TOOL.s.records.find(x => x.n === TOOL.s.pick), mine = id;
  if (!r || !await ask(tx`Удалить «${toolName(r)}»?`, tx`Вернуть запись будет нельзя.`, tx`Удалить`)) return;
  await run('tools_record', { id: mine, n: r.n, name: null });
  toolsLoad();
});
