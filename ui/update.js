'use strict';
/* Обновление программы: кнопка в шапке и окно с тем, что нового. */
const UP = { now: '', found: null, busy: false, stopped: false };
const upButton = () => UP.found && shape !== 'settings' ? `<button class="go" data-a="update" title="${tx`Обновить до ${UP.found.version}`}">${tx`Обновить`}</button>` : '';

// Заголовки в списке изменений английские в обоих языках
const UP_HEADS = { Added: tx`Добавлено`, Changed: tx`Изменено`, Fixed: tx`Исправления`, Removed: tx`Убрано` };
/** Список изменений из Markdown. Сначала экранируем: текст пришёл из сети. */
function upNotes(s) {
  const line = t => esc(t).replace(/\[([^\]]+)\]\([^)]*\)/g, '$1').replace(/\*\*(.+?)\*\*/g, '<b>$1</b>').replace(/`([^`]+)`/g, '<code>$1</code>');
  let out = '', list = false;
  for (const l of s.split(/\r?\n/)) {
    const item = /^[-*] (.*)/.exec(l), h = /^(#{2,4}) (.*)/.exec(l);
    if (list && !item && l.trim()) { out += '</ul>'; list = false; }
    if (item) { if (!list) { out += '<ul>'; list = true; } out += `<li>${line(item[1])}</li>`; }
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
  if (shape === 'settings' && !LEX.on && !CAST.on && !DOC.on && !SCR.on) settings();
  if (r) updateAsk(); else toast(tx`У вас самая новая версия`);
}
async function updateAsk() {
  if (!UP.found || UP.busy || await run('update_ready') === undefined || !await leave()) return;
  const d = $('#up'), v = UP.found;
  d.innerHTML = `<h2 id="up-t">${tx`Новая версия ${esc(v.version)}`}</h2><div id="up-n" tabindex="0">${upNotes(v.notes)}</div><p class="mist s" id="up-s">${tx`Скачается ${Math.max(1, Math.round(v.size / 1048576))} МБ, потом программа перезапустится.`}</p><div class="row"><button class="go" id="up-y">${tx`Обновить`}</button><button id="up-no">${tx`Позже`}</button></div>`;
  $('#up-y').onclick = updateGo;
  // Пока качается, Esc и «Отмена» останавливают загрузку, а окно закроет ответ программы
  const no = () => { if (UP.busy) { UP.stopped = true; call('update_stop'); } else d.close(); };
  $('#up-no').onclick = no;
  d.oncancel = e => { e.preventDefault(); no(); };
  if (!d.open) d.showModal();
  $('#up-y').focus();
}
function updateStep(p) {
  if (UP.busy && $('#up-s')) $('#up-s').innerHTML = `${tx`Скачано ${p}%`}${bar100(p)}`;
}
async function updateGo() {
  UP.busy = true; UP.stopped = false;
  $('#up-y').disabled = true; $('#up-no').textContent = tx`Отмена`;
  updateStep(0);
  let error = '';
  try { await call('update_install'); return; } catch (e) { error = String(e); }
  UP.busy = false;
  $('#up').close();
  if (UP.stopped) return toast(error);
  if (await ask(tx`Не удалось обновить`, `${told(error)} ${tx`Можно скачать новую версию вручную и заменить ею эту.`}`, tx`Открыть страницу релиза`)) window.__TAURI__.opener.openUrl(UP.found.page);
}
