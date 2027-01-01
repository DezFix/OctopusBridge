'use strict';
/* Тихая проверка игры: антивирус на этом компьютере и самые опасные признаки в коде.
   Проверяем один раз, пока программы игры те же. Говорим, только если что-то нашлось. */
const W = { g: null, r: null, wait: null, had: null };
const DANGER = { run: tx`скачивает файл и запускает программы`, load: tx`скачивает файл и запускает программы`, personal: tx`ищет чужие пароли или кошельки`, auto: tx`прописывает себя в автозапуск` };
const NOTE = { load: tx`скачивает данные и обращается к программам`, personal: tx`упоминает файлы паролей или кошельков`, auto: tx`упоминает автозапуск Windows` };
const AV = { 'Windows Defender': tx`Защитник Windows` };
const avName = r => r.by.map(x => AV[x] || x).join(', ');
/** Прошлый ответ для игры. Лежит у программы, а не в папке игры: иначе игра могла бы принести отметку с собой. */
function guardSaved(v) {
  try {
    const r = JSON.parse(localStorage.getItem('av-' + v));
    // До версии правил 2 тревога поднималась и на честные плагины: такие находки ждут новой проверки
    return r && { ...r, marks: r.rules ? r.marks : [] };
  } catch { return null; }
}
/** Файлы, про которые человек сказал «это не вирус». Держится на подписи файла: изменится файл, предупредим снова. */
const TRUST = 'guard-trust';
function trusted() { try { return JSON.parse(localStorage.getItem(TRUST)) || []; } catch { return []; } }
// Плагин с той же подписью узнаём в любой игре, находку антивируса только в этой
const trustKey = (r, x) => x.kind ? (x.stamp ? `${x.kind}|${x.stamp}` : `${x.kind}|${x.file}|${r.sign}`) : `${x.name}|${x.file}|${r.sign}`;
/** Находки, о которых предупреждаем: вирусы и код, где улики сошлись. */
const serious = r => [...r.found, ...r.marks.filter(m => m.level > 2)];
const unproven = r => { const t = trusted(); return serious(r).filter(x => !t.includes(trustKey(r, x))); };
/** bad: вирус или опасный код, doubt: антивирус только заподозрил, mine: человек ручается сам,
    ok: антивирус проверил и промолчал, none: проверить не удалось. */
function guardState(r) {
  if (!r) return '';
  const left = unproven(r);
  if (left.length) return left.some(x => x.sure !== false) ? 'bad' : 'doubt';
  return serious(r).length ? 'mine' : r.by.length ? 'ok' : 'none';
}
function guardTrust(r, on) {
  const keys = serious(r).map(x => trustKey(r, x)), rest = trusted().filter(k => !keys.includes(k));
  localStorage.setItem(TRUST, JSON.stringify((on ? [...rest, ...keys] : rest).slice(-500)));
}
function guardRun(again) {
  if (W.g !== id) Object.assign(W, { g: id, r: null, wait: null, had: null });
  if (again) W.r = W.wait = null;
  const mine = id, old = guardSaved(id), mark = {};
  if (W.wait) return W.wait;
  W.mark = mark;
  return W.wait = run('guard', { id, known: !again && old ? old.sign : '', rules: !again && old && old.rules || 0, again: !!again }).then(r => {
    // Антивирус эти файлы уже проверил, заново оценён только код
    if (r && !r.by) r = { ...old, ...r, at: old.at };
    // null: программы игры те же, что в прошлый раз
    const got = r === null ? old : r && { at: Date.now(), ...r };
    // Неудачную проверку не запоминаем: в следующий раз попробуем снова
    if (r && r.by.length) localStorage.setItem('av-' + mine, JSON.stringify(got));
    else if (r) localStorage.removeItem('av-' + mine);
    if (W.mark !== mark) return got;
    W.r = got || null;
    if (!got) W.wait = null;
    if (id === mine && st) { if (r && ['bad', 'doubt'].includes(guardState(got))) toast(guardText(got)); draw(); }
    return got;
  });
}
const when = t => new Date(t).toLocaleDateString(RU ? 'ru' : 'en', { dateStyle: 'medium' });
/** Что нашлось, одной строкой. */
function guardText(r) {
  const left = unproven(r), v = left.find(x => x.name && x.sure !== false) || left.find(x => x.name), code = left.filter(x => x.kind), m = code[0], more = left.length - code.length - 1;
  if (v) return (v.sure === false ? tx`Антивирус сомневается: ${v.name}. Это догадка, а не точное совпадение с известным вирусом.` : tx`Антивирус нашёл вирус: ${v.name}.`) + (v.file ? ' ' + tx`Файл: ${v.file}.` : '') + (more > 0 ? ' ' + tx`Ещё находок: ${num(more)}.` : '');
  return tx`Подозрительный код: игра ${[...new Set(code.map(x => DANGER[x.kind]))].join(', ')}.` + ' ' + tx`Файл: ${m.file}.` + (r.by.length ? ' ' + tx`Антивирус при этом ничего не нашёл.` : '');
}
/** Необычное, но не опасное: только для сведения. */
function guardNote(r) {
  const m = r.marks.find(x => x.level < 3);
  return m ? ' ' + tx`На заметку: в файле ${m.file} есть код, который ${NOTE[m.kind]}. Так бывает и у честных плагинов.` : '';
}
/** Отметка у игры. Подсказка честно говорит, на чём она держится. */
function guardFlag(r) {
  const s = guardState(r);
  if (s === 'ok') return `<span class="flag ok" title="${tx`Проверено ${when(r.at)}: ${avName(r)}. Вирусов не найдено. Совсем новый вирус антивирус может не узнать.`}">${ic('guard')}${tx`Безопасно`}</span>`;
  if (s === 'mine') return `<span class="flag mist" title="${tx`Вы отметили, что это не вирус. Если файл изменится, программа предупредит снова.`}">${ic('guard')}${tx`Вы доверяете`}</span>`;
  return s === 'bad' || s === 'doubt' ? `<span class="flag warn" title="${esc(guardText(r))}">${ic('alert')}${s === 'bad' ? tx`Опасно` : tx`Под вопросом`}</span>` : '';
}
/** Строка для «Обзора»: цвет, текст и что с этим можно сделать. */
function guardLine() {
  const r = W.g === id && W.r, s = guardState(r);
  if (!s) return null;
  const btn = (on, text) => `<button class="link" data-trust="${on}">${text}</button>`;
  if (s === 'bad' || s === 'doubt') return ['warn', esc(guardText(r)), btn(1, tx`Это не вирус`)];
  if (s === 'mine') return ['mist', tx`Вы отметили, что это не вирус. Если файл изменится, программа предупредит снова.`, btn(0, tx`Снова предупреждать`)];
  return s === 'none' ? ['mist', tx`Проверить игру на вирусы не вышло: антивирус не ответил` + esc(guardNote(r)), ''] : ['ok', tx`Безопасно: вирусов не найдено, проверено ${when(r.at)}` + '.' + esc(guardNote(r)), ''];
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
  const s = guardState(r);
  if (s !== 'bad' && s !== 'doubt') return true;
  const key = 'guard-' + id, sign = String(hash32(JSON.stringify([r.sign, r.found, r.marks.filter(m => m.level > 2).map(m => [m.kind, m.file, m.stamp])])));
  if (localStorage.getItem(key) === sign) return true;
  const virus = unproven(r).some(x => x.name && x.sure !== false);
  if (!await ask(virus ? tx`Запустить опасную игру?` : tx`Запустить эту игру?`, guardText(r) + ' ' + (virus ? tx`Лучше не запускать её. Изредка антивирус ошибается, но проверить это трудно.` : tx`Это может быть и ошибкой. Играйте, если доверяете тому, у кого взяли игру.`), tx`Всё равно играть`) || id !== mine) return false;
  localStorage.setItem(key, sign);
  return true;
}
const hash32 = s => { let h = 2166136261; for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619); return h >>> 0; };
document.addEventListener('click', async e => {
  const t = e.target.closest('[data-trust]'), r = W.r, mine = id;
  if (t && r && W.g === id) {
    const on = t.dataset.trust === '1';
    if (on && !await ask(tx`Точно не вирус?`, guardText(r) + ' ' + tx`Программа перестанет предупреждать об этом файле, пока он не изменится.`, tx`Это не вирус`) || id !== mine) return;
    guardTrust(r, on); draw();
  }
  if (e.target.closest('[data-avscan]')) { toast(tx`Проверяем игру на вирусы`); guardRun(true); draw(); }
});
