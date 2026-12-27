'use strict';
/* Перевод поверх игры, движок которой программа не знает. Надписи присылает screen.rs. */
/** Закрываем только точки старых букв, остальное прозрачно: видна сама игра. */
function patch(p, k) {
  const c = document.createElement('canvas'), g = c.getContext('2d');
  c.width = p.w; c.height = p.h;
  const d = g.createImageData(p.w, p.h), px = atob(p.px);
  let at = 0, from = 0;
  p.runs.forEach((n, i) => {
    if (i % 2) for (let j = 0; j < n; j++, from += 3) d.data.set([px.charCodeAt(from), px.charCodeAt(from + 1), px.charCodeAt(from + 2), 255], (at + j) * 4);
    at += n;
  });
  g.putImageData(d, 0, 0);
  Object.assign(c.style, { left: p.x / k + 'px', top: p.y / k + 'px', width: p.w / k + 'px', height: p.h / k + 'px' });
  return c;
}
/** Докуда можно писать влево и вправо: пока фон тот же и нет соседней надписи. */
function room(b, list, W) {
  const row = list.filter(o => o !== b && o.y < b.y + b.h && o.y + o.h > b.y), pad = b.size * 0.3;
  return [
    Math.max(0, Math.min(b.x - pad, b.room[0], ...row.filter(o => o.x < b.x).map(o => b.x - o.x - o.w)) - pad),
    Math.max(0, Math.min(W - b.x - b.w, b.room[1], ...row.filter(o => o.x > b.x).map(o => o.x - b.x - b.w)) - pad),
  ];
}
/** list: место в точках экрана, кегль, перевод и чем закрыть оригинал. */
function show(list) {
  const k = devicePixelRatio, W = innerWidth * k, H = innerHeight;
  const texts = list.map(b => {
    const d = document.createElement('div'), [r, g, l] = b.patch.ink;
    d.textContent = b.text;
    d.style.color = `rgb(${b.patch.ink})`;
    // Обводка нужна только там, где буквы слились бы с картинкой
    if (b.patch.halo) {
      d.className = 'halo';
      d.style.setProperty('--halo', r * 0.3 + g * 0.59 + l * 0.11 < 128 ? '#fff' : '#000');
    }
    return d;
  });
  // Сначала все заплатки, потом все буквы: соседняя заплатка не должна закрыть чужой перевод
  document.body.replaceChildren(...list.flatMap(b => b.patch.erase.map(p => patch(p, k))), ...texts);
  list.forEach((b, i) => {
    const d = texts[i], st = d.style, one = b.rows === 1, size = b.size / k, [L, R] = room(b, list, W).map(v => v / k), bw = b.w / k;
    // Поровну места с обеих сторон бывает у кнопки: пишем по её середине. Столбик меню и всё остальное держим по левому краю
    const mid = one && !list.some(o => o !== b && Math.abs(o.x - b.x) < b.size * 0.4) && Math.min(L, R) > Math.max(L, R) * 0.55 && Math.max(L, R) < bw * 2;
    const w = bw + (mid ? Math.min(L, R) * 2 : R), high = b.h / k * 1.15 + 4, least = Math.min(size, Math.max(11, size * 0.6));
    let s = size;
    const set = v => { s = v; st.fontSize = s + 'px'; };
    set(size);
    // Одна строка остаётся одной: не вошла, значит мельче, и только потом перенос
    st.whiteSpace = one ? 'nowrap' : 'pre-wrap';
    if (!one) st.maxWidth = Math.min(w, bw * 1.15) + 'px';
    while ((one ? d.offsetWidth > w : d.offsetHeight > high) && s > least) set(Math.max(least, s - 0.5));
    if (one && d.offsetWidth > w * 1.25 && /\s|[\u3000-\u9fff]/.test(b.text)) {
      st.whiteSpace = 'pre-wrap';
      st.maxWidth = w * 1.25 + 'px';
    }
    const left = b.x / k + (mid ? (bw - d.offsetWidth) / 2 : 0);
    st.left = Math.max(0, Math.min(left, W / k - d.offsetWidth)) + 'px';
    // Середина заглавных букв чуть ниже середины строки шрифта
    const top = (b.y + b.h / 2) / k - d.offsetHeight / 2 - s * 0.054;
    st.top = Math.max(0, Math.min(top, H - d.offsetHeight)) + 'px';
  });
}
