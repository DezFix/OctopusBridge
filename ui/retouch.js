'use strict';
/* Надписи на картинках: собрать слова во фразы, стереть старую надпись, вписать новую.
   Только расчёты над точками, без окна: так их проверяет core/tests/ui.mjs. */
const CJK = /[぀-ヿ㐀-鿿가-힯＀-￯]/;

/** Похоже ли на надпись: распознавание находит «буквы» и в траве, и в узорах. */
function texty(s, target) {
  const letters = s.match(/\p{L}/gu) || [], cyr = letters.filter(c => /[Ѐ-ԯ]/.test(c)).length;
  if (['ru', 'uk', 'be', 'bg'].includes(target) && cyr * 2 >= letters.length) return false;
  if (letters.filter(c => CJK.test(c)).length > 1) return true;
  return letters.length * 2 > s.replace(/\s/g, '').length && /\p{L}{3}/u.test(s) && /[aeiouyà-üа-яё]/i.test(s);
}

/** Размер шрифта по высоте строки: у «Game» нет хвостов вниз, у «Settings» есть, а шрифт один. */
function emOf(s, h) {
  if (CJK.test(s)) return h * 1.05;
  const up = /[A-ZА-ЯЁ0-9bdfhiklt?!ёйбф]/.test(s), down = /[gjpqyQрудфцщ,;]/.test(s);
  return h / ((up ? 0.72 : 0.53) + (down ? 0.2 : 0));
}

/** Строки распознавания [[слово, x, y, w, h]] превращаем во фразы. alone: каждая строка сама по себе. */
function toBlocks(lines, alone) {
  const parts = [];
  for (const words of lines) {
    if (!words.length) continue;
    const h = Math.max(...words.map(w => w[4]));
    let cur = null;
    for (const [t, x, y, w, wh] of words) {
      // Большой просвет в строке это соседние кнопки, а не одна фраза
      if (!cur || x - (cur.x + cur.w) > h * 1.6) parts.push(cur = { text: '', x, y, w, h: wh, lh: h, lines: 1, left: [x], mid: [] });
      const bottom = Math.max(cur.y + cur.h, y + wh);
      cur.text += (cur.text && !(CJK.test(cur.text.at(-1)) && CJK.test(t[0])) ? ' ' : '') + t;
      cur.y = Math.min(cur.y, y); cur.h = bottom - cur.y; cur.w = x + w - cur.x;
    }
  }
  parts.forEach(p => { p.lh = p.h; p.em = emOf(p.text, p.h); p.mid = [p.x + p.w / 2]; });
  if (alone) return parts;
  const out = [];
  for (const p of parts.sort((a, b) => a.y - b.y || a.x - b.x)) {
    const up = out.find(b => {
      const gap = p.y - (b.y + b.h), size = Math.max(p.lh, b.lh), same = Math.max(p.em, b.em) / Math.min(p.em, b.em) < 1.35;
      const near = Math.abs(p.x - b.left.at(-1)) < size || Math.abs(p.x + p.w / 2 - b.mid.at(-1)) < size * 0.6;
      return same && near && gap > -size * 0.4 && gap < size * 0.7;
    });
    if (!up) { out.push(p); continue; }
    const r = Math.max(up.x + up.w, p.x + p.w), b = p.y + p.h;
    up.text += (CJK.test(up.text.at(-1)) && CJK.test(p.text[0]) ? '' : ' ') + p.text;
    up.x = Math.min(up.x, p.x); up.w = r - up.x; up.h = b - up.y;
    up.em = (up.em * up.lines + p.em) / (up.lines + 1); up.lh = (up.lh * up.lines + p.lh) / (up.lines + 1); up.lines++;
    up.left.push(p.x); up.mid.push(p.x + p.w / 2);
  }
  return out;
}

const dot = (px, i) => { const a = px[i + 3] / 255; return [px[i] * a, px[i + 1] * a, px[i + 2] * a, px[i + 3]]; };
const far = (a, b) => Math.max(Math.abs(a[0] - b[0]), Math.abs(a[1] - b[1]), Math.abs(a[2] - b[2]), Math.abs(a[3] - b[3]));
/** Самый частый цвет и его доля. Цвета приходят уже умноженными на прозрачность. */
function common(list) {
  const bins = new Map();
  for (const c of list) { const k = c.map(v => v >> 4).join(); const b = bins.get(k) || [0, 0, 0, 0, 0]; b[4]++; for (let i = 0; i < 4; i++) b[i] += c[i]; bins.set(k, b); }
  const top = [...bins.values()].sort((a, b) => b[4] - a[4])[0];
  if (!top) return null;
  const c = top.slice(0, 4).map(v => v / top[4]);
  return { c, part: list.filter(x => far(x, c) < 36).length / list.length };
}
const css = c => '#' + [0, 1, 2].map(i => Math.round(Math.min(255, c[3] ? c[i] * 255 / c[3] : 0)).toString(16).padStart(2, '0')).join('');
const light = c => { const k = c[3] ? 255 / c[3] : 0; return (c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11) * k; };

/** Стереть надпись. Меняет px, возвращает её цвета и честный ответ, ровный ли был фон. */
function erase(px, W, H, box, lh) {
  const pad = Math.max(2, Math.round(lh * 0.15));
  const x0 = Math.max(0, Math.floor(box.x - pad)), y0 = Math.max(0, Math.floor(box.y - pad)), x1 = Math.min(W, Math.ceil(box.x + box.w + pad)), y1 = Math.min(H, Math.ceil(box.y + box.h + pad));
  const w = x1 - x0, h = y1 - y0;
  if (w < 2 || h < 2) return { fg: '#ffffff', edge: '', hard: true, bg: [0, 0, 0, 0] };
  const src = [];
  for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) src.push(dot(px, (y * W + x) * 4));
  const ring = [];
  for (let x = 0; x < w; x++) ring.push(src[x], src[(h - 1) * w + x]);
  for (let y = 0; y < h; y++) ring.push(src[y * w], src[y * w + w - 1]);
  const top = common(src), side = common(ring), flat = far(top.c, side.c) < 40 && side.part > 0.85;
  // Фон меняется по картинке: ждём в каждой точке то, что видно по краям рамки
  const guess = (x, y) => {
    if (flat) return top.c;
    const l = src[y * w], r = src[y * w + w - 1], t = src[x], b = src[(h - 1) * w + x], kx = x / (w - 1), ky = y / (h - 1), k = h / (w + h);
    // Короткая сторона надёжнее: от края до края там меньше случайного
    return [0, 1, 2, 3].map(i => (l[i] + (r[i] - l[i]) * kx) * k + (t[i] + (b[i] - t[i]) * ky) * (1 - k));
  };
  const ink = new Uint8Array(w * h), found = [];
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (far(src[y * w + x], guess(x, y)) > 34) { ink[y * w + x] = 1; found.push(y * w + x); }
  // Цвет букв и обводки: обводка та, что касается фона
  let fg = null, edge = '';
  if (found.length) {
    const a = common(found.map(i => src[i])), rest = found.filter(i => far(src[i], a.c) > 90), b = rest.length > found.length * 0.2 ? common(rest.map(i => src[i])) : null;
    const open = c => { let n = 0, all = 0; for (const i of found) if (far(src[i], c) < 36) { all++; const x = i % w, y = i / w | 0; if (!x || !y || x === w - 1 || y === h - 1 || !ink[i - 1] || !ink[i + 1] || !ink[i - w] || !ink[i + w]) n++; } return all ? n / all : 1; };
    fg = a.c;
    if (b && b.part > 0.4) { if (open(a.c) > open(b.c)) { fg = b.c; edge = css(a.c); } else if (open(b.c) > open(a.c) + 0.15) edge = css(b.c); }
    if (edge) {
      const e = fg === a.c ? b.c : a.c, d = fg.map((v, i) => v - side.c[i]), len = d.reduce((s, v) => s + v * v, 0) || 1;
      const t = Math.max(0, Math.min(1, d.reduce((s, v, i) => s + v * (e[i] - side.c[i]), 0) / len));
      // Смесь буквы и фона это размытый край, а цвет фона это его пёстрый кусок. Обводка от них отличается
      if (far(e, side.c) < 60 || far(e, side.c.map((v, i) => v + d[i] * t)) < 40) edge = '';
    }
  }
  // Края букв размыты: захватываем немного вокруг
  const grow = 1 + Math.round(lh * 0.04), mask = new Uint8Array(w * h);
  for (const i of found) { const cx = i % w, cy = i / w | 0; for (let y = Math.max(0, cy - grow); y <= Math.min(h - 1, cy + grow); y++) for (let x = Math.max(0, cx - grow); x <= Math.min(w - 1, cx + grow); x++) mask[y * w + x] = 1; }
  // Насколько пёстрый фон вокруг букв
  let noise = 0, pairs = 0;
  for (let y = 0; y < h; y++) for (let x = 1; x < w; x++) { const i = y * w + x; if (!mask[i] && !mask[i - 1]) { noise += far(src[i], src[i - 1]); pairs++; } }
  const covered = mask.reduce((a, b) => a + b, 0) / mask.length, hard = pairs < w * h * 0.05 || noise / pairs > 9 || covered > 0.93 || !found.length;
  // Каждую стёртую точку складываем из ближайших уцелевших по четырём сторонам
  const near = new Array(w * h);
  const sweep = (from, to, step, lines, idx) => { for (let l = 0; l < lines; l++) { let last = -1, d = 0; for (let k = from; k !== to; k += step) { const i = idx(l, k); if (!mask[i]) { last = i; d = 0; } else if (last >= 0) (near[i] ||= []).push([last, ++d]); } } };
  sweep(0, w, 1, h, (l, k) => l * w + k); sweep(w - 1, -1, -1, h, (l, k) => l * w + k);
  sweep(0, h, 1, w, (l, k) => k * w + l); sweep(h - 1, -1, -1, w, (l, k) => k * w + l);
  for (let i = 0; i < mask.length; i++) {
    if (!mask[i]) continue;
    let c = top.c;
    if (near[i]) { let sum = 0; c = [0, 0, 0, 0]; for (const [q, d] of near[i]) { const k = 1 / (d * d); sum += k; for (let j = 0; j < 4; j++) c[j] += src[q][j] * k; } c = c.map(v => v / sum); }
    const o = ((y0 + (i / w | 0)) * W + x0 + i % w) * 4, k = c[3] ? 255 / c[3] : 0;
    for (let j = 0; j < 3; j++) px[o + j] = Math.round(Math.min(255, c[j] * k));
    px[o + 3] = Math.round(c[3]);
  }
  if (!fg) fg = light(side.c) > 128 ? [0, 0, 0, 255] : [255, 255, 255, 255];
  // На прозрачном фоне буквы без обводки пропали бы на чём угодно, но так было и у автора
  return { fg: css(fg), edge, hard, bg: side.c };
}

/** Сколько ровного места вокруг надписи. Перевод обычно длиннее, а выйти за край кнопки нельзя. */
function room(px, W, H, box, lh, others = []) {
  const x0 = Math.max(0, Math.floor(box.x)), x1 = Math.min(W - 1, Math.ceil(box.x + box.w)), y0 = Math.max(0, Math.floor(box.y)), y1 = Math.min(H - 1, Math.ceil(box.y + box.h));
  const hit = (x, y, w, h) => others.some(o => x < o.x + o.w && o.x < x + w && y < o.y + o.h && o.y < y + h);
  const go = (dx, dy, cap) => {
    let n = 0, was = null;
    for (; n < cap; n++) {
      const x = dx < 0 ? x0 - n - 1 : x1 + n + 1, y = dy < 0 ? y0 - n - 1 : y1 + n + 1, line = [];
      if (dx ? x < 0 || x >= W || hit(x, y0, 1, y1 - y0) : y < 0 || y >= H || hit(x0, y, x1 - x0, 1)) break;
      if (dx) for (let k = y0; k <= y1; k++) line.push(dot(px, (k * W + x) * 4)); else for (let k = x0; k <= x1; k++) line.push(dot(px, (y * W + k) * 4));
      if (was && line.filter((c, i) => far(c, was[i]) > 26).length > line.length * 0.04) break;
      // Плавный переход сравниваем с соседом, а не с началом
      was = line;
    }
    // Отступ от края кнопки, но не меньше, чем было у автора
    return n >= cap ? n : Math.max(0, n - Math.round(lh * 0.35));
  };
  const capX = Math.round(Math.max(box.w * 0.8, lh * 5)), capY = Math.round(lh * 0.6);
  const l = go(-1, 0, capX), r = go(1, 0, capX), t = go(0, -1, capY), b = go(0, 1, capY), v = Math.min(t, b);
  const middle = Math.abs(box.x + box.w / 2 - W / 2) < Math.max(W * 0.03, lh * 0.5), even = l < capX && r < capX && Math.abs(l - r) <= Math.max(l, r) * 0.3 + lh * 0.5;
  const spread = a => Math.max(...a) - Math.min(...a);
  const center = box.lines > 1 ? spread(box.mid) < spread(box.left) : middle || even;
  if (!center) return { x: x0, y: y0 - v, w: x1 - x0 + r, h: y1 - y0 + 2 * v, align: 'left' };
  const k = Math.min(l, r);
  return { x: x0 - k, y: y0 - v, w: x1 - x0 + 2 * k, h: y1 - y0 + 2 * v, align: 'center' };
}

/** Разложить текст по строкам. measure(слова, размер) отдаёт ширину. */
function fitText(text, w, h, max, measure) {
  const min = Math.min(max, Math.max(7, max * 0.45));
  for (let size = max; ; size = Math.max(min, size * 0.95)) {
    const lines = []; let ok = true;
    for (const part of text.split('\n')) {
      let cur = '';
      for (const word of part.trim().split(/\s+/)) {
        const next = cur ? cur + ' ' + word : word;
        if (cur && measure(next, size) > w) { lines.push(cur); cur = word; } else cur = next;
        if (measure(cur, size) > w) ok = false;
      }
      lines.push(cur);
    }
    if (ok && (lines.length === 1 ? size <= h * 1.25 : lines.length * size * 1.16 <= h * 1.12)) return { size, lines, ok: true };
    if (size <= min) return { size, lines, ok: false };
  }
}

/** Картинка .bmp: браузер такие не пишет, а в играх на RPG Maker XP и Wolf RPG они бывают. */
function toBmp(px, W, H) {
  const row = (W * 3 + 3) & ~3, d = new Uint8Array(54 + row * H), v = new DataView(d.buffer);
  d.set([66, 77]); v.setUint32(2, d.length, true); v.setUint32(10, 54, true); v.setUint32(14, 40, true); v.setInt32(18, W, true); v.setInt32(22, H, true); v.setUint16(26, 1, true); v.setUint16(28, 24, true); v.setUint32(34, row * H, true);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) { const s = (y * W + x) * 4, o = 54 + (H - 1 - y) * row + x * 3; d[o] = px[s + 2]; d[o + 1] = px[s + 1]; d[o + 2] = px[s]; }
  return d;
}
