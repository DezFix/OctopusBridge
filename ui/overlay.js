'use strict';
/* Перевод поверх игры, движок которой программа не знает. Надписи присылает screen.rs. */
/** list: место в точках экрана, цвет фона и перевод. */
function show(list) {
  const k = devicePixelRatio, W = innerWidth;
  document.body.replaceChildren(...list.map(b => {
    const d = document.createElement('div'), light = b.bg[0] * 0.3 + b.bg[1] * 0.59 + b.bg[2] * 0.11 > 140;
    d.textContent = b.text;
    // Перевод длиннее оригинала: даём ему место справа, но не за краем окна
    const x = b.x / k, w = Math.min(W - x, Math.max(b.w / k * 1.25, b.line / k * 6));
    Object.assign(d.style, { left: x + 'px', top: b.y / k + 'px', maxWidth: w + 'px', minWidth: Math.min(w, b.w / k) + 'px', minHeight: b.h / k + 'px', background: `rgb(${b.bg})`, color: light ? '#111' : '#fff', fontSize: b.line / k * 0.86 + 'px' });
    return d;
  }));
  // Не вошло по высоте: мельче, но так, чтобы ещё можно было прочитать
  list.forEach((b, i) => {
    const d = document.body.children[i];
    for (let s = b.line / k * 0.86; d.offsetHeight > b.h / k * 1.15 + 2 && s > 11; s -= 1) d.style.fontSize = s + 'px';
  });
}
