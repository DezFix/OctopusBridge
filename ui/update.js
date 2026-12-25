'use strict';
/* Обновление программы: кнопка в шапке и окно с тем, что нового. */
const UP = { now: '', found: null, busy: false, stopped: false };
const upButton = () => UP.found && (shape !== 'settings' || inside()) ? `<button class="upd" data-a="update" title="${tx`Обновить до ${UP.found.version}`}">${ic('down')}${tx`Обновить`}</button>` : '';

// Заголовки в списке изменений английские в обоих языках
const UP_HEADS = { Added: ic('spark') + tx`Добавлено`, Changed: ic('swap') + tx`Изменено`, Fixed: ic('tools') + tx`Исправлено`, Removed: ic('trash') + tx`Убрано` };
/** Список изменений из Markdown. Сначала экранируем: текст пришёл из сети. */
function upNotes(s) {
  const line = t => esc(t).replace(/\[([^\]]+)\]\([^)]*\)/g, '$1').replace(/\*\*(.+?)\*\*/g, '<b>$1</b>').replace(/`([^`]+)`/g, '<code>$1</code>');
  let out = '', list = false;
  for (const l of s.split(/\r?\n/)) {
    const item = /^[-*] (.*)/.exec(l), h = /^(#{2,4}) (.*)/.exec(l);
    if (list && !item && l.trim()) { out += '</ul>'; list = false; }
    if (item) { if (!list) { out += '<ul>'; list = true; } out += `<li>${line(item[1]).replace(/^<b>/, '<b class="lead">')}</li>`; }
    else if (h) out += h[1].length === 2 ? `<h2>${line(h[2].replace(/[[\]]/g, ''))}</h2>` : `<h3>${UP_HEADS[h[2]] || line(h[2])}</h3>`;
    else if (l.trim()) out += `<p>${line(l)}</p>`;
  }
  return out + (list ? '</ul>' : '');
}

/** Тихая проверка при запуске: без сети программа работает как обычно. */
async function updateLook() {
  try { UP.found = await call('update_check', { russian: RU }); } catch { return false; }
  if (UP.found && capbar.args) capbar(...capbar.args);
  return true;
}
/** Проверка по кнопке: здесь молчать нельзя. */
async function updateCheck(b) {
  b.disabled = true;
  const r = await run('update_check', { russian: RU });
  b.disabled = false;
  if (r === undefined) return;
  UP.found = r;
  if (shape === 'settings' && $('#sets')) settings();
  if (r) updateAsk(); else toast(tx`У вас самая новая версия`);
}
async function updateAsk() {
  if (!UP.found || UP.busy || await run('update_ready') === undefined || !await leave()) return;
  const d = $('#up'), v = UP.found;
  d.innerHTML = `<div class="sea" id="up-w" style="--p:0"><div class="water"></div>${oct(100)}<div class="txt"><h1 id="up-t">${tx`Вышла версия ${esc(v.version)}`}</h1><p id="up-s">${tx`У вас ${UP.now}. Скачается ${upSize()} МБ, потом программа перезапустится.`}</p></div></div><div id="up-n" tabindex="0">${upNotes(v.notes)}</div><div class="df"><button class="go big" id="up-y">${ic('down')}${tx`Обновить`}</button><button class="quiet" id="up-no">${ic('wait')}${tx`Позже`}</button><span class="mist s" id="up-k" hidden>${tx`Переводы и настройки останутся на месте.`}</span></div>`;
  $('#up-y').onclick = updateGo;
  // Пока качается, Esc и «Отмена» останавливают загрузку, а окно закроет ответ программы
  const no = () => { if (UP.busy) { UP.stopped = true; call('update_stop'); } else d.close(); };
  $('#up-no').onclick = no;
  d.oncancel = e => { e.preventDefault(); no(); };
  if (!d.open) d.showModal();
  $('#up-y').focus();
}
const upSize = () => Math.max(1, Math.round(UP.found.size / 1048576));
function updateStep(p) {
  const w = $('#up-w');
  if (!UP.busy || !w) return;
  w.classList.add('busy'); w.style.setProperty('--p', p); w.querySelector('.oct').style.setProperty('--p', p);
  $('#up-s').textContent = tx`${p}%, ${Math.round(upSize() * p / 100)} из ${upSize()} МБ`;
  $('#up-t').textContent = p < 100 ? tx`Скачиваем обновление` : tx`Готово, перезапускаемся`;
  if (p >= 100) $('#up-no').hidden = true;
}
async function updateGo() {
  UP.busy = true; UP.stopped = false;
  $('#up-y').hidden = true; $('#up-k').hidden = false; $('#up-no').innerHTML = ic('stop') + tx`Отмена`;
  updateStep(0);
  let error = '';
  try { await call('update_install'); return; } catch (e) { error = String(e); }
  UP.busy = false;
  $('#up').close();
  if (UP.stopped) return toast(error);
  if (await ask(tx`Не удалось обновить`, `${told(error)} ${tx`Можно скачать новую версию вручную и заменить ею эту.`}`, tx`Открыть страницу релиза`)) window.__TAURI__.opener.openUrl(UP.found.page);
}
