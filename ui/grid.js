'use strict';
/* Общая таблица: выделение, правка в ячейке, сортировка, меню строки. Рисует только видимое:
   в игре бывает и сто тысяч строк. Второй частью: меню правой кнопки. */
const $ = s => document.querySelector(s);
const esc = s => String(s ?? '').replace(/[&<>"']/g, c => '&#' + c.charCodeAt(0) + ';');
const num = n => Number(n || 0).toLocaleString(LOCALE);
const RH = 32, RHEAD = 30, SORT = {};

/** cols: {t, w, k|get, html, num, check, set, pick}; rows: массив или {total, at(n)}. */
function grid(host, key, cols, rows, opt = {}) {
  let g = host._g;
  if (!g || g.key !== key) {
    g = host._g = { key, cur: null, col: Math.max(0, cols.findIndex(c => c.set)), edit: false };
    host.className = 'grid';
    host.tabIndex = 0;
    host.setAttribute('role', 'grid');
    host.style.setProperty('--cols', cols.map(c => c.w || 'minmax(0,1fr)').join(' '));
    host.style.setProperty('--w', opt.w || '100%');
    host.innerHTML = '<div class="r h"></div><div class="rows"></div>';
    host.scrollTop = 0;
    host.onscroll = () => { host._g.opt.more?.(); gridLines(host); };
  }
  g.cols = cols; g.opt = opt; g.raw = rows;
  gridOrder(g);
  gridLines(host);
}
const cellOf = (c, x) => c.get ? c.get(x) : x[c.k];
function gridOrder(g) {
  if (!Array.isArray(g.raw)) { g.rows = null; g.total = g.raw.total; return; }
  const id = g.rows && g.cur !== null ? g.rows[g.cur]?.id : undefined, s = SORT[g.key];
  g.rows = g.raw;
  if (s && g.cols[s[0]]) {
    const c = g.cols[s[0]];
    g.rows = [...g.raw].sort((a, b) => {
      const x = cellOf(c, a), y = cellOf(c, b);
      return s[1] * (typeof x === 'number' && typeof y === 'number' ? x - y : String(x ?? '').localeCompare(String(y ?? ''), 'ru', { numeric: true }));
    });
  }
  // Отмеченное человеком стоит сверху при любой сортировке
  if (g.opt.top) g.rows = [...g.rows.filter(g.opt.top), ...g.rows.filter(x => !g.opt.top(x))];
  g.total = g.rows.length;
  if (id !== undefined) { const n = g.rows.findIndex(x => x.id === id); g.cur = n < 0 ? null : n; }
  else if (g.cur >= g.total) g.cur = null;
}
const gridRow = (g, n) => g.rows ? g.rows[n] : g.raw.at(n);
function gridLines(host) {
  const g = host._g;
  if (!g || g.edit) return;
  const s = SORT[g.key];
  const head = g.cols.map((c, i) => `<div class="${c.num ? 'num' : c.check ? 'mid' : ''}">${g.rows && c.t && !c.fixed ? `<button data-sort="${i}" class="${s?.[0] === i ? 'on' : ''}" tabindex="-1">${c.t}${s?.[0] === i ? (s[1] > 0 ? ' ▲' : ' ▼') : ''}</button>` : c.t || ''}</div>`).join('');
  if (g.head !== head) { g.head = head; host.firstChild.innerHTML = head; }
  const first = Math.max(0, Math.floor(host.scrollTop / RH) - 6), last = Math.min(g.total, first + Math.ceil(host.clientHeight / RH) + 14);
  let h = '';
  for (let n = first; n < last; n++) {
    const x = gridRow(g, n);
    h += `<div class="r ${n === g.cur ? 'cur' : ''} ${x && g.opt.cls?.(x) || ''}" role="row" data-n="${n}" style="top:${n * RH}px">${g.cols.map((c, i) => {
      if (!x) return '<div></div>';
      const v = cellOf(c, x), at = n === g.cur && i === g.col ? ' at' : '';
      if (c.icon) return `<div class="mid${at}" data-c="${i}"><span class="mark ${v ? 'on' : ''}" role="checkbox" aria-checked="${!!v}" aria-label="${esc(c.name)}" title="${esc(c.name)}">${ic(c.icon)}</span></div>`;
      if (c.check) return `<div class="mid${at}" data-c="${i}"><input type="checkbox" tabindex="-1" aria-label="${esc(c.t)}" ${v ? 'checked' : ''}></div>`;
      return `<div class="${c.num ? 'num ' : ''}${c.cls ? (typeof c.cls === 'function' ? c.cls(x) : c.cls) : ''} ${c.set || c.pick ? 'e' : ''}${at}" data-c="${i}">${c.html ? c.html(x, n) : `<span>${esc(v)}</span>`}</div>`;
    }).join('')}</div>`;
  }
  const body = host.children[1];
  body.style.height = g.total * RH + 'px';
  h = h || (g.opt.wait ? '' : `<p class="empty">${g.opt.empty || tx`Ничего не нашлось.`}</p>`);
  if (g.last !== h) { g.last = h; body.innerHTML = h; }
}
function gridSelect(host, n, col) {
  const g = host._g;
  if (!g.total) return;
  g.cur = Math.max(0, Math.min(g.total - 1, n));
  if (col !== undefined) g.col = col;
  const top = g.cur * RH;
  if (top < host.scrollTop) host.scrollTop = top;
  else if (top + RH + RHEAD > host.scrollTop + host.clientHeight) host.scrollTop = top + RH + RHEAD - host.clientHeight;
  gridLines(host);
  g.opt.select?.(gridRow(g, g.cur));
}
function gridAct(host, text) {
  const g = host._g, c = g.cols[g.col], x = gridRow(g, g.cur);
  if (!x || !c) return;
  if (c.check) { if (c.set) { const v = !cellOf(c, x); c.set(x, v); if (c.k) x[c.k] = v; gridLines(host); } return; }
  if (c.pick) {
    const at = host.querySelector(`.r[data-n="${g.cur}"] [data-c="${g.col}"]`)?.getBoundingClientRect();
    return at && menu(at.left, at.bottom, c.pick(x), true);
  }
  if (c.set && (!c.can || c.can(x))) gridEdit(host, c, x, text);
}
function gridEdit(host, c, x, text) {
  const g = host._g, cell = host.querySelector(`.r[data-n="${g.cur}"] [data-c="${g.col}"]`);
  if (!cell || g.edit) return;
  g.edit = true;
  const old = String(c.raw ? c.raw(x) : cellOf(c, x) ?? ''), a = document.createElement(c.area ? 'textarea' : 'input');
  a.className = 'edit';
  a.value = text ?? old;
  a.setAttribute('aria-label', c.t);
  Object.assign(a.style, { left: cell.offsetLeft + 'px', width: cell.offsetWidth + 'px', top: 0 });
  cell.parentElement.style.zIndex = 4;
  cell.parentElement.append(a);
  const grow = () => { if (c.area) { a.style.height = 'auto'; a.style.height = Math.min(200, a.scrollHeight + 4) + 'px'; } };
  a.oninput = grow; grow(); a.focus();
  if (text === undefined && !c.area) a.select(); else a.setSelectionRange(a.value.length, a.value.length);
  const n = g.cur;
  let over = false;
  const end = async (save, move) => {
    if (over) return;
    over = true;
    const v = c.num ? Number(a.value.replace(',', '.')) : a.value;
    if (save && a.value !== old && !(c.num && (a.value.trim() === '' || !Number.isFinite(v)))) { await c.set(x, v); if (c.k && !c.keep) x[c.k] = v; }
    g.edit = false;
    if (!host.isConnected) return;
    g.last = '';
    if (move !== undefined) { gridSelect(host, n + move); host.focus({ preventScroll: true }); } else gridLines(host);
  };
  a.onblur = () => end(true);
  a.onkeydown = e => {
    e.stopPropagation();
    if (e.key === 'Escape') end(false, 0);
    else if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); end(true, 1); }
    else if (e.key === 'Tab') { e.preventDefault(); end(true, e.shiftKey ? -1 : 1); }
  };
}
document.addEventListener('click', e => {
  const host = e.target.closest('.grid');
  if (!host?._g || e.target.closest('.edit')) return;
  const g = host._g, sort = e.target.closest('[data-sort]');
  if (sort) {
    const i = +sort.dataset.sort, s = SORT[g.key];
    SORT[g.key] = !s || s[0] !== i ? [i, 1] : s[1] > 0 ? [i, -1] : null;
    gridOrder(g);
    return gridLines(host);
  }
  const r = e.target.closest('.rows .r');
  if (!r || g.edit) return;
  const cell = e.target.closest('[data-c]'), i = cell ? +cell.dataset.c : g.col, c = g.cols[i], again = g.cur === +r.dataset.n && g.col === i;
  if (e.target.closest('button')) return gridSelect(host, +r.dataset.n);
  if (e.target.type === 'checkbox') e.preventDefault();
  host.focus({ preventScroll: true });
  gridSelect(host, +r.dataset.n, i);
  // Галочка и список срабатывают сразу, для текста нужен второй щелчок
  if (c?.check || c?.pick || (c?.set && (again || g.opt.fast))) setTimeout(() => gridAct(host));
});
document.addEventListener('dblclick', e => {
  const host = e.target.closest('.grid'), g = host?._g;
  if (!g || g.edit || !e.target.closest('.rows .r') || e.target.closest('button')) return;
  const c = g.cols[g.col], x = gridRow(g, g.cur);
  if (x && !c?.check && !c?.pick && !c?.set) g.opt.open?.(x);
});
document.addEventListener('keydown', e => {
  const host = e.target, g = host._g;
  if (!g || g.edit) return;
  const page = Math.floor(host.clientHeight / RH) - 2, cur = g.cur ?? -1;
  const go = { ArrowDown: cur + 1, ArrowUp: cur - 1, PageDown: cur + page, PageUp: cur - page, Home: 0, End: g.total - 1 }[e.key];
  const c = g.cols[g.col], x = g.cur !== null && gridRow(g, g.cur);
  if (go !== undefined) { e.preventDefault(); gridSelect(host, go); }
  else if (!x) return;
  else if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') { e.preventDefault(); g.col = Math.max(0, Math.min(g.cols.length - 1, g.col + (e.key === 'ArrowRight' ? 1 : -1))); gridLines(host); }
  else if (e.key === 'Enter' || e.key === 'F2' || (e.key === ' ' && c.check)) { e.preventDefault(); if (c.set || c.pick) gridAct(host); else g.opt.open?.(x); }
  else if (e.ctrlKey && e.code === 'KeyC') copy(cellOf(c, x));
  else if (e.key === 'Delete' && c.area) { e.preventDefault(); gridAct(host, ''); }
  else if (e.key === 'ContextMenu') { e.preventDefault(); const r = host.querySelector('.cur')?.getBoundingClientRect(); if (r) rowMenu(host, r.left + 40, r.bottom); }
  else if (e.key.length === 1 && c.set && !c.check && !e.ctrlKey && !e.altKey && !e.metaKey) { e.preventDefault(); gridAct(host, e.key); }
});
// Не поместилось в ячейку: полный текст виден при наведении
document.addEventListener('mouseover', e => {
  const c = e.target.closest?.('.grid .rows .r>*');
  if (c && !c.title && [c, ...c.children].some(x => x.scrollWidth > x.clientWidth + 1 && x.clientWidth)) c.title = c.textContent;
});

/* ── Ширина панелей ── */
/** Панель, которую можно тянуть за край. Ширина запоминается. */
const wide = (key, w) => `data-wide="${key}" data-w="${w}" style="width:${+localStorage.getItem('w-' + key) || w}px"`;
/** side: с какой стороны от ручки стоит панель, 1 слева, -1 справа. */
const grip = side => `<div class="grip" role="separator" tabindex="0" aria-orientation="vertical" aria-label="${tx`Ширина панели`}" title="${tx`Потяните, чтобы изменить ширину. Двойной щелчок вернёт как было`}" data-side="${side}"></div>`;
const gripPane = g => g.dataset.side > 0 ? g.previousElementSibling : g.nextElementSibling;
function gripTo(g, w) {
  const p = gripPane(g), rest = [...p.parentElement.children].reduce((s, x) => s + (x.dataset.wide && x !== p ? x.offsetWidth : 0), 0);
  w = Math.round(Math.max(140, Math.min(w, p.parentElement.clientWidth - rest - 240)));
  p.style.width = w + 'px';
  localStorage.setItem('w-' + p.dataset.wide, w);
  p.parentElement.querySelectorAll('.grid').forEach(gridLines);
}
document.addEventListener('pointerdown', e => {
  const g = e.target.closest?.('.grip');
  if (!g || e.button) return;
  e.preventDefault(); g.setPointerCapture(e.pointerId);
  const x = e.clientX, w = gripPane(g).offsetWidth;
  g.onpointermove = m => gripTo(g, w + (m.clientX - x) * g.dataset.side);
  g.onpointerup = g.onpointercancel = () => { g.onpointermove = null; };
});
document.addEventListener('dblclick', e => { const g = e.target.closest?.('.grip'); if (g) gripTo(g, +gripPane(g).dataset.w); });
document.addEventListener('keydown', e => {
  if (!e.target.classList?.contains('grip') || !['ArrowLeft', 'ArrowRight'].includes(e.key)) return;
  e.preventDefault(); gripTo(e.target, gripPane(e.target).offsetWidth + (e.key === 'ArrowRight' ? 20 : -20) * e.target.dataset.side);
});
function copy(v) { navigator.clipboard.writeText(String(v ?? '')); }

/* ── Меню правой кнопки ── */
/** items: '-' черта, строка — подпись, [название, действие, {off, on, key, ic, about}]. */
let menuFrom = null;
function menu(x, y, items, search) {
  const el = $('#menu');
  if (el.hidden) menuFrom = document.activeElement;
  menu.items = items;
  el.innerHTML = (search && items.length > 15 ? `<input type="search" placeholder="${tx`Найти`}" aria-label="${tx`Найти`}">` : '') + items.map((m, i) => m === '-' ? '<hr>' : typeof m === 'string' ? `<p>${esc(m)}</p>`
    : `<button role="menuitem" data-m="${i}" class="${m[2]?.on ? 'sel' : ''}" ${m[2]?.off ? 'disabled' : ''}>${m[2]?.ic ? ic(m[2].ic) : ''}<span>${esc(m[0])}${m[2]?.about ? `<small>${esc(m[2].about)}</small>` : ''}</span>${m[2]?.key ? `<i>${m[2].key}</i>` : Array.isArray(m[1]) ? '<i>›</i>' : ''}</button>`).join('');
  el.hidden = false;
  el.style.left = Math.max(4, Math.min(x, innerWidth - el.offsetWidth - 4)) + 'px';
  el.style.top = Math.max(4, Math.min(y, innerHeight - el.offsetHeight - 4)) + 'px';
  menu.at = [x, y];
  (el.querySelector('input') || el.querySelector('button:not(:disabled)'))?.focus();
}
function menuClose(back) {
  if ($('#menu').hidden) return;
  $('#menu').hidden = true;
  if (back) menuFrom?.focus?.({ preventScroll: true });
}
function menuPick(i) {
  const m = menu.items[i];
  if (Array.isArray(m[1])) return menu(...menu.at, m[1], true);
  menuClose(true);
  m[1]();
}
document.addEventListener('pointerdown', e => { if (!e.target.closest('#menu')) menuClose(); }, true);
addEventListener('blur', () => menuClose());
document.addEventListener('DOMContentLoaded', () => {
  const el = $('#menu');
  el.onclick = e => { const b = e.target.closest('[data-m]'); if (b) { e.stopPropagation(); menuPick(+b.dataset.m); } };
  el.oninput = e => { const q = e.target.value.toLowerCase(); el.querySelectorAll('[data-m]').forEach(b => { b.style.display = b.textContent.toLowerCase().includes(q) ? '' : 'none'; }); };
  el.onkeydown = e => {
    e.stopPropagation();
    const all = [...el.querySelectorAll('button:not(:disabled)')].filter(b => b.style.display !== 'none'), i = all.indexOf(document.activeElement);
    if (e.key === 'Escape' || e.key === 'Tab') { e.preventDefault(); menuClose(true); }
    else if (e.key === 'ArrowDown') { e.preventDefault(); all[(i + 1) % all.length]?.focus(); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); all[(i - 1 + all.length) % all.length]?.focus(); }
    else if (e.key === 'Enter' && i < 0) { e.preventDefault(); all[0]?.click(); }
  };
});
function rowMenu(host, x, y) {
  const g = host._g, row = gridRow(g, g.cur), c = g.cols[g.col];
  if (!row) return;
  const own = g.opt.menu?.(row) || [], edit = c.set && !c.check && (!c.can || c.can(row)) ? [[tx`Изменить`, () => gridAct(host), { key: 'Enter' }]] : [];
  menu(x, y, [...edit, ...own, ...(edit.length || own.length ? ['-'] : []), [tx`Копировать`, () => copy(cellOf(c, row)), { key: 'Ctrl+C' }]]);
}
/** Меню поля ввода: то же, что люди ждут от любой программы. */
function fieldMenu(el, x, y) {
  const some = el.selectionStart !== el.selectionEnd, put = t => { el.focus(); document.execCommand('insertText', false, t); };
  menu(x, y, [[tx`Вырезать`, () => { el.focus(); document.execCommand('cut'); }, { off: !some, key: 'Ctrl+X' }], [tx`Копировать`, () => { el.focus(); document.execCommand('copy'); }, { off: !some, key: 'Ctrl+C' }],
    [tx`Вставить`, async () => put(await call('paste')), { key: 'Ctrl+V' }], '-', [tx`Выделить всё`, () => { el.focus(); el.select(); }, { key: 'Ctrl+A' }]]);
}
document.addEventListener('contextmenu', e => {
  e.preventDefault();
  const t = e.target, x = e.clientX, y = e.clientY;
  if (t.closest('#menu')) return;
  if (t.matches('input:not([type=checkbox]):not([type=range]),textarea')) return fieldMenu(t, x, y);
  const host = t.closest('.grid'), r = t.closest('.rows .r');
  if (host?._g && r) {
    if (host._g.edit) return;
    host.focus({ preventScroll: true });
    gridSelect(host, +r.dataset.n, t.closest('[data-c]') ? +t.closest('[data-c]').dataset.c : undefined);
    return rowMenu(host, x, y);
  }
  const text = String(getSelection());
  if (text) return menu(x, y, [[tx`Копировать`, () => copy(text), { key: 'Ctrl+C' }]]);
  const own = t.closest('[data-menu]');
  const items = own && MENUS[own.dataset.menu]?.(e, own);
  if (items !== undefined && items !== null) return items.length && menu(x, y, items);
  menu(x, y, appMenu());
});
const MENUS = {};
