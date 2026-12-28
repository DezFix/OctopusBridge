'use strict';
/* Тихая проверка игры: антивирус на этом компьютере и самые опасные признаки в коде.
   Проверяем один раз, пока программы игры те же. Говорим, только если что-то нашлось. */
const W = { g: null, r: null, wait: null, had: null };
const DANGER = { run: tx`скачивает файл и запускает программы`, load: tx`скачивает файл и запускает программы`, personal: tx`ищет чужие пароли или кошельки`, auto: tx`прописывает себя в автозапуск` };
const AV = { 'Windows Defender': tx`Защитник Windows` };
const avName = r => r.by.map(x => AV[x] || x).join(', ');
/** Прошлый ответ для игры. Лежит у программы, а не в папке игры: иначе игра могла бы принести отметку с собой. */
function guardSaved(v) { try { return JSON.parse(localStorage.getItem('av-' + v)); } catch { return null; } }
/** bad: что-то нашлось, ok: антивирус проверил и промолчал, none: проверить не удалось. */
const guardState = r => !r ? '' : r.found.length || r.marks.length ? 'bad' : r.by.length ? 'ok' : 'none';
function guardRun(again) {
  if (W.g !== id) Object.assign(W, { g: id, r: null, wait: null, had: null });
  if (again) W.r = W.wait = null;
  const mine = id, old = guardSaved(id), mark = {};
  if (W.wait) return W.wait;
  W.mark = mark;
  return W.wait = run('guard', { id, known: !again && old ? old.sign : '', again: !!again }).then(r => {
    // null: программы игры те же, что в прошлый раз
    const got = r === null ? old : r && { ...r, at: Date.now() };
    // Неудачную проверку не запоминаем: в следующий раз попробуем снова
    if (r && r.by.length) localStorage.setItem('av-' + mine, JSON.stringify(got));
    else if (r) localStorage.removeItem('av-' + mine);
    if (W.mark !== mark) return got;
    W.r = got || null;
    if (!got) W.wait = null;
    if (id === mine && st) { if (r && guardState(got) === 'bad') toast(guardText(got)); draw(); }
    return got;
  });
}
const when = t => new Date(t).toLocaleDateString(RU ? 'ru' : 'en', { dateStyle: 'medium' });
/** Что нашлось, одной строкой. */
function guardText(r) {
  const v = r.found[0], m = r.marks[0], more = r.found.length - 1;
  if (v) return tx`Антивирус нашёл вирус: ${v.name}.` + (v.file ? ' ' + tx`Файл: ${v.file}.` : '') + (more > 0 ? ' ' + tx`Ещё находок: ${num(more)}.` : '');
  return tx`Похоже на вирус: игра ${[...new Set(r.marks.map(x => DANGER[x.kind]))].join(', ')}.` + ' ' + tx`Файл: ${m.file}.`;
}
/** Отметка у игры. Подсказка честно говорит, на чём она держится. */
function guardFlag(r) {
  const s = guardState(r);
  if (s === 'ok') return `<span class="flag ok" title="${tx`Проверено ${when(r.at)}: ${avName(r)}. Вирусов не найдено. Совсем новый вирус антивирус может не узнать.`}">${ic('guard')}${tx`Безопасно`}</span>`;
  return s === 'bad' ? `<span class="flag warn" title="${esc(guardText(r))}">${ic('alert')}${tx`Опасно`}</span>` : '';
}
/** Строка для «Обзора»: цвет и текст. */
function guardLine() {
  const r = W.g === id && W.r, s = guardState(r);
  if (!s) return null;
  if (s === 'bad') return ['warn', esc(guardText(r))];
  return s === 'none' ? ['mist', tx`Проверить игру на вирусы не вышло: антивирус не ответил`] : ['ok', tx`Безопасно: вирусов не найдено, проверено ${when(r.at)}`];
}
/** Игра включила камеру или микрофон, пока мы смотрим. */
function sensorsWatch() {
  const list = st.sensors || [], now = new Map(list.map(s => [s.what + '|' + s.exe, s.start]));
  if (W.had && W.g === id) for (const s of list) if (s.start > (W.had.get(s.what + '|' + s.exe) || 0)) toast(s.what === 'camera' ? tx`Игра включила камеру!` : tx`Игра включила микрофон!`);
  W.had = now;
}
/** Спросить перед запуском, если что-то нашлось. Согласие помним, пока находки те же. */
async function guardOk() {
  const mine = id, wait = guardRun();
  // Готовый ответ приходит сразу, а первая проверка большой игры идёт минуты: держать человека незачем
  let late = !W.r;
  if (late) {
    const slow = setTimeout(() => toast(tx`Проверяем игру на вирусы`), 500);
    late = await Promise.race([wait.then(() => false), new Promise(ok => setTimeout(ok, 6000, true))]);
    clearTimeout(slow);
  }
  if (id !== mine) return false;
  if (late) {
    if (!await ask(tx`Играть, не дожидаясь проверки?`, tx`Игра ещё проверяется на вирусы. Это бывает один раз, у большой игры занимает несколько минут.`, tx`Играть сразу`) || id !== mine) return false;
  }
  const r = W.r;
  if (guardState(r) !== 'bad') return true;
  const key = 'guard-' + id, sign = String(hash32(JSON.stringify([r.sign, r.found, r.marks.map(m => [m.kind, m.file, m.stamp])])));
  if (localStorage.getItem(key) === sign) return true;
  if (!await ask(tx`Запустить опасную игру?`, guardText(r) + ' ' + tx`Лучше не запускать её. Изредка антивирус ошибается, но проверить это трудно.`, tx`Всё равно играть`) || id !== mine) return false;
  localStorage.setItem(key, sign);
  return true;
}
const hash32 = s => { let h = 2166136261; for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619); return h >>> 0; };
document.addEventListener('click', e => { if (e.target.closest('[data-avscan]')) { toast(tx`Проверяем игру на вирусы`); guardRun(true); draw(); } });
