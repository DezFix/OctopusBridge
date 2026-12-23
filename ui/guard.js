'use strict';
/* Вкладка «Безопасность»: что умеет код игры и пользовалась ли она камерой и микрофоном. */
const W = { g: null, r: null, wait: null, sens: '', had: null };
const DANGER = {
  run: tx`Запускает другие программы`, load: tx`Может скачивать файлы на диск`, camera: tx`Обращается к камере, микрофону или экрану`, hidden: tx`Запускает спрятанный код`,
  personal: tx`Ищет чужие пароли или кошельки`, auto: tx`Прописывает себя в автозапуск`, fake: tx`Программа под видом другого файла`, script: tx`Командный файл Windows рядом с игрой`,
  net: tx`Выходит в интернет`, open: tx`Открывает ссылки или файлы`, exe: tx`Ещё одна программа рядом с игрой`, dll: tx`Незнакомая библиотека`, system: tx`Обращается к Windows напрямую`, tangled: tx`Код запутан автором`, wipe: tx`Удаляет файлы и папки`
};
const SENSOR = { camera: tx`Камера`, mic: tx`Микрофон` };
const bad = r => r.marks.filter(m => m.level > 1);
/** Проверить игру. Второй раз берём готовый ответ, если не просили заново. */
function guardRun(again) {
  if (W.g !== id) Object.assign(W, { g: id, r: null, wait: null, had: null });
  if (again) W.r = W.wait = null;
  const mine = id;
  return W.wait ||= run('guard', { id, again: !!again }).then(r => { if (W.g === mine) { W.r = r || null; if (!r) W.wait = null; if (id === mine && st) draw(); } return r; });
}
const when = t => new Date(t).toLocaleString(RU ? 'ru' : 'en', { dateStyle: 'medium', timeStyle: 'short' });
/** Одна строка для «Обзора». */
function guardLine() {
  const r = W.g === id && W.r;
  if (!r) return '';
  const n = bad(r).length;
  return `<div><button class="link ${n ? 'warn' : ''}" data-tab="guard">${n ? tx`Проверка игры: обратите внимание, ${num(n)}` : r.unread ? tx`Проверка игры: часть файлов не прочиталась` : tx`Проверка игры: опасного не найдено`}</button></div>`;
}
/** Игра включила камеру или микрофон, пока мы смотрим. */
function sensorsWatch() {
  const list = st.sensors || [], now = new Map(list.map(s => [s.what + '|' + s.exe, s.start]));
  if (W.had && W.g === id) for (const s of list) if (s.start > (W.had.get(s.what + '|' + s.exe) || 0)) toast(s.what === 'camera' ? tx`Игра включила камеру!` : tx`Игра включила микрофон!`);
  W.had = now;
}
/** Спросить перед запуском, если нашлось важное. Согласие помним, пока находки те же. */
async function guardOk() {
  if (!W.r) toast(tx`Проверяем игру перед запуском`);
  const mine = id, r = await guardRun();
  if (id !== mine) return false;
  const list = r ? bad(r) : [], key = 'guard-' + id, sign = JSON.stringify(list.map(m => [m.kind, m.file, m.code]));
  if (!list.length || localStorage.getItem(key) === String(hash32(sign))) return true;
  const kinds = [...new Set(list.map(m => DANGER[m.kind]))];
  if (!await ask(tx`Запустить игру?`, tx`Проверка нашла то, что обычной игре не нужно: ${kinds.join('; ')}. Подробности на вкладке «Безопасность».`, tx`Всё равно играть`)) { if (id === mine) openTab('guard'); return false; }
  localStorage.setItem(key, hash32(sign));
  return true;
}
const hash32 = s => { let h = 2166136261; for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619); return h >>> 0; };
function guardView() {
  paint('guard', `<div class="view"><div class="bar"><h2 id="wt"></h2><span class="mist s n" id="wn"></span><span class="grow"></span><button data-w="again">${tx`Проверить заново`}</button></div>
    <div class="bar" id="ws"></div><div id="g" style="flex:1;min-height:0"></div><p class="s pad" id="wf" style="margin:0;min-height:20px"></p>
    <p class="mist s pad" style="margin:0">${tx`Проверка ищет в файлах игры известные признаки и ничего не меняет. Хорошо спрятанный код она может не заметить и антивирус не заменяет.`}</p></div>`);
  guardRun();
  const r = W.r, n = r ? bad(r).length : 0, sens = st.sensors;
  $('#wt').textContent = !r ? tx`Проверяем файлы игры` : n ? tx`Обратите внимание: ${num(n)}` : r.unread ? tx`Проверено не всё` : tx`Опасного не найдено`;
  $('#wt').className = n ? 'warn' : '';
  $('#wn').textContent = !r ? '' : (game.engine === 'wolf' ? tx`Скриптов у Wolf RPG нет, проверены только файлы: ${num(r.files)}` : tx`Файлов с кодом: ${num(r.scripts)}, всего файлов: ${num(r.files || 1)}`) + (r.unread ? '. ' + tx`Не прочитано: ${num(r.unread)}` : '');
  const s = game.engine === 'twine' ? `<span class="mist">${tx`Камера и микрофон: игра идёт в окне программы, отдельного журнала для неё нет.`}</span>` : !sens ? `<span class="mist">${tx`Камера и микрофон: Windows не ведёт журнал обращений.`}</span>` : !sens.length ? `<span>${tx`Камера и микрофон: игра ими не пользовалась.`}</span>` : sens.map(x => `<span class="warn">${SENSOR[x.what]}: ${x.stop ? esc(when(x.start)) : tx`включено сейчас`}</span><span class="mist s">${esc(x.exe)}</span>`).join('') + `<button data-w="${sens[0].what}">${tx`Открыть настройки доступа`}</button>`;
  if (W.sens !== s || !$('#ws').innerHTML) $('#ws').innerHTML = W.sens = s;
  grid($('#g'), 'guard', [{ t: tx`Что умеет игра`, w: 'minmax(0,1.1fr)', get: x => DANGER[x.kind], cls: x => x.level > 1 ? 'no' : '' }, { t: tx`Файл`, w: 'minmax(0,1fr)', k: 'file' }, { t: tx`Строка`, w: '80px', num: true, get: x => x.line || '', cls: 'mist' }, { t: tx`Раз`, w: '60px', num: true, k: 'count', cls: 'mist' }, { t: tx`Код`, w: 'minmax(0,1.4fr)', k: 'code', cls: 'mist' }], r ? r.marks : [], {
    wait: !r, empty: tx`Ничего подозрительного не нашлось.`, select: x => { $('#wf').textContent = GUIDE[x.kind] || ''; }, menu: x => [[tx`Копировать имя файла`, () => copy(x.file)], [tx`Копировать код`, () => copy(x.code), { off: !x.code }]]
  });
}
/** Что значит находка и что с ней делать. */
const GUIDE = {
  run: tx`Так запускают и лаунчер, и вирус. Посмотрите в столбце «Код», что именно запускается.`,
  load: tx`В одном файле есть и выход в интернет, и запись на диск. Бывает у игр с обновлениями.`,
  camera: tx`Обычной игре это не нужно. Если она про камеру или запись, всё в порядке.`,
  hidden: tx`Код распаковывается уже во время игры, и увидеть его заранее нельзя.`,
  personal: tx`В коде записан путь к паролям браузера или кошелькам. Такую игру лучше не запускать.`,
  auto: tx`Игра может запускаться вместе с Windows. Обычной игре это не нужно.`,
  fake: tx`Внутри файла программа для Windows, а имя у него другое. Проверьте его антивирусом.`,
  script: tx`Командные файлы сами не запускаются. Не открывайте их, если не знаете зачем.`,
  net: tx`Часто это таблица рекордов, проверка обновлений или статистика.`,
  open: tx`Обычно это кнопка «Сайт автора» или «Discord».`,
  exe: tx`Часто это настройки игры или второй способ запуска. Сама она не запустится.`,
  dll: tx`Программа не знает этой библиотеки. Часто это плагин движка.`,
  system: tx`Через такие вызовы игра может делать всё, что и обычная программа. Часто так меняют окно.`,
  tangled: tx`Авторы платных плагинов часто прячут код от копирования. Прочитать его проверка не может.`,
  wipe: tx`Обычно игра так чистит свои временные файлы.`
};
document.addEventListener('click', e => {
  const w = e.target.closest('[data-w]:not([data-wide])')?.dataset.w;
  if (w === 'again') { guardRun(true); draw(); } else if (w) run('sensor_setup', { what: w });
});
