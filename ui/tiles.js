'use strict';
/* Рисование карты RPG Maker настоящими тайлами. Геометрия повторяет движок (Tilemap):
   автотайл собирается из четырёх четвертинок, поэтому края воды и стен сходятся. */
const FORM = s => { const out = []; for (let i = 0; i < s.length; i += 8) out.push([0, 2, 4, 6].map(k => [+s[i + k], +s[i + k + 1]])); return out; };
const FLOOR = FORM('241423132014231324302313203023132414233120142331243023312030233124142113201421132430211320302113241421312014213124302131203021310414031304300313041403310430033122122313221223312212211322122131243423332434213320342333203421332414251520142515243025152030251504340333221225150212031302120331223223332232213324342535203425350414051504300515023203330212051504340535223225350232053500100111');
const WALL = FORM('22122111021201112010211100100111223221310232013120302131003001312212231302120313201023130010031322322333023203332030233300300333');
const FALL = FORM('20102111001001112030213100300131');

/** Куски тайла: [лист, x, y, ширина, высота, куда x, куда y] в половинках тайла. */
function parts(t, flags) {
  if (t <= 0 || t >= 8192) return [];
  if (t < 1536) { const n = t % 256; return [[5 + (t >> 8), ((n >> 7) * 8 + n % 8) * 2, ((n >> 3) % 16) * 2, 2, 2, 0, 0]]; }
  if (t < 2048) { const n = t - 1536; return [[4, n % 8 * 2, (n >> 3) * 2, 2, 2, 0, 0]]; }
  const kind = Math.floor((t - 2048) / 48), shape = (t - 2048) % 48, tx = kind % 8, ty = kind >> 3;
  let set = 0, bx, by, form = FLOOR, table = false;
  if (t < 2816) {
    if (kind < 2) { bx = 0; by = kind * 3; } else if (kind < 4) { bx = 6; by = (kind - 2) * 3; }
    else { bx = (tx >> 2) * 8; by = ty * 6 + (tx >> 1) % 2 * 3; if (kind % 2) { bx += 6; form = FALL; } }
  } else if (t < 4352) { set = 1; bx = tx * 2; by = (ty - 2) * 3; table = (flags[t] & 0x80) !== 0; }
  else if (t < 5888) { set = 2; bx = tx * 2; by = (ty - 6) * 2; form = WALL; }
  else { set = 3; bx = tx * 2; by = Math.floor((ty - 10) * 2.5 + (ty % 2 ? 0.5 : 0)); if (ty % 2) form = WALL; }
  const out = [];
  form[shape % form.length].forEach(([qx, qy], i) => {
    const sx = bx * 2 + qx, sy = by * 2 + qy, dx = i % 2, dy = i >> 1;
    if (table && (qy === 1 || qy === 5)) {
      out.push([set, bx * 2 + (qy === 1 ? (4 - qx) % 4 : qx), by * 2 + 3, 1, 1, dx, dy], [set, sx, sy, 1, 0.5, dx, dy + 0.5]);
    } else out.push([set, sx, sy, 1, 1, dx, dy]);
  });
  return out;
}
function tile(c, sheets, t, x, y, z, src, flags) {
  for (const [s, sx, sy, w, h, dx, dy] of parts(t, flags)) {
    const img = sheets[s], q = src / 2;
    // Край листа: автор мог взять картинку меньше положенного
    if (img && sx * q < img.width && sy * q < img.height) c.drawImage(img, sx * q, sy * q, w * q, h * q, x + dx * z / 2, y + dy * z / 2, w * z / 2, h * z / 2);
  }
}
/** Два слоя карты: под героем и над ним. Большую карту рисуем мельче, чтобы хватило памяти. */
function bake(m, sheets, back) {
  const { width: W, height: H, data } = m.map, flags = m.flags || [], src = m.tile;
  const z = Math.max(4, Math.min(src, Math.floor(Math.sqrt(2.4e7 / (W * H)) / 2) * 2)), low = document.createElement('canvas'), high = document.createElement('canvas');
  low.width = high.width = W * z; low.height = high.height = H * z;
  const a = low.getContext('2d'), b = high.getContext('2d'), at = (x, y, l) => data[(l * H + y) * W + x] || 0;
  if (back) a.drawImage(back, 0, 0, back.width * z / src, back.height * z / src);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    for (let l = 0; l < 4; l++) { const t = at(x, y, l); if (t) tile(flags[t] & 0x10 ? b : a, sheets, t, x * z, y * z, z, src, flags); if (l === 1) shade(x, y); }
  }
  function shade(x, y) {
    const s = at(x, y, 4) & 15;
    if (!s) return;
    a.fillStyle = 'rgba(0,0,0,.5)';
    for (let i = 0; i < 4; i++) if (s & (1 << i)) a.fillRect((x + (i % 2) / 2) * z, (y + (i >> 1) / 2) * z, z / 2, z / 2);
  }
  return { low, high, z };
}
/** Можно ли пройти клетку хоть в одну сторону: так же решает сама игра. */
function passable(m, x, y) {
  const { width: W, height: H, data } = m.map;
  return [1, 2, 4, 8].some(bit => {
    for (let l = 3; l >= 0; l--) { const f = (m.flags || [])[data[(l * H + y) * W + x] || 0]; if (f & 0x10) continue; return !(f & bit); }
    return false;
  });
}
const DIR = { 2: 0, 4: 1, 6: 2, 8: 3 };
/** Персонаж стоит ногами на клетке, высокий выступает вверх. */
function sprite(c, img, name, index, dir, pattern, x, y, z, src) {
  const big = /^[!$]*\$/.test(name), w = img.width / (big ? 3 : 12), h = img.height / (big ? 4 : 8), k = z / src;
  const col = (big ? 0 : index % 4 * 3) + (pattern ?? 1) % 3, row = (big ? 0 : (index >> 2) * 4) + (DIR[dir] || 0), up = /^\$?!/.test(name) ? 0 : 6 * k;
  c.drawImage(img, col * w, row * h, w, h, x + z / 2 - w * k / 2, y + z - h * k - up, w * k, h * k);
}
