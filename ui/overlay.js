'use strict';
/* Перевод поверх игры, движок которой программа не знает. Надписи присылает screen.rs. */
/** Заплатка на месте старых букв: маленькая сетка цветов, браузер плавно растянет её сам. */
function patch(p, k) {
  const c = document.createElement('canvas'), g = c.getContext('2d');
  c.width = p.gw; c.height = p.gh;
  const d = g.createImageData(p.gw, p.gh);
  p.px.forEach((v, i) => d.data.set([...v, 255], i * 4));
  g.putImageData(d, 0, 0);
  Object.assign(c.style, { left: p.x / k + 'px', top: p.y / k + 'px', width: p.w / k + 'px', height: p.h / k + 'px' });
  return c;
}
/** list: место в точках экрана, перевод и заплатка с цветом букв. */
function show(list) {
  const k = devicePixelRatio, W = innerWidth, H = innerHeight;
  const texts = list.map(b => {
    const d = document.createElement('div'), [r, g, l] = b.patch.ink, dark = r * 0.3 + g * 0.59 + l * 0.11 < 128;
    d.textContent = b.text;
    // Перевод длиннее оригинала: даём ему место справа, но не за краем окна
    const x = b.x / k, w = Math.min(W - x, Math.max(b.w / k * 1.25, b.line / k * 6));
    Object.assign(d.style, { left: x + 'px', top: b.y / k + 'px', maxWidth: w + 'px', minHeight: b.h / k + 'px', color: `rgb(${b.patch.ink})`, fontSize: b.line / k * 0.9 + 'px' });
    // Своего фона у букв нет, поэтому вокруг них обводка: читается на любой картинке и ничего не закрывает
    d.style.setProperty('--halo', dark ? '#fff' : '#000');
    return d;
  });
  // Сначала все заплатки, потом все буквы: соседняя заплатка не должна закрыть чужой перевод
  document.body.replaceChildren(...list.map(b => patch(b.patch, k)), ...texts);
  // Не вошло по высоте: мельче, но так, чтобы ещё можно было прочитать
  list.forEach((b, i) => {
    const d = texts[i];
    for (let s = b.line / k * 0.9; d.offsetHeight > b.h / k * 1.15 + 4 && s > 11; s -= 1) d.style.fontSize = s + 'px';
    // У нижнего края окна поднимаем, иначе последняя строка уйдёт за него
    const over = d.offsetTop + d.offsetHeight - H;
    if (over > 0) d.style.top = Math.max(0, d.offsetTop - over) + 'px';
  });
}
