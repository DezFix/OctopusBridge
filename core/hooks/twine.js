// OctopusBridge: перевод страницы и читы для Twine.
(() => {
  'use strict';
  if (window.__octopus) return;
  const LINK = __LINK__;
  const D = new Map(), W = new Map(), done = new Set(), seen = new Set(), nodes = new WeakMap(), frozen = new Map();
  // Паузы игры можно сократить, свои таймеры берём настоящие
  const later = window.setTimeout.bind(window), mode = { fast: false, links: false, save: false, history: false };
  window.setTimeout = (f, ms, ...a) => later(f, mode.fast ? Math.min(ms || 0, 30) : ms, ...a);
  let missed = [], rev = 0, want = '', send = null;
  const letter = /\p{L}/u, SKIP = '#init-screen,script,style,noscript,textarea,tw-storydata,tw-passagedata,#store-area,#storeArea,[data-octopus]';
  const key = s => s.replace(/\s+/g, ' ').trim();
  // Заодно запоминаем общий вид: «Day 5» подойдёт и к «Day 6», «Sleep» к «SLEEP».
  // Точный перевод важнее, поэтому такие догадки лежат отдельно.
  function guess(src, tr) {
    if (/[%<{]/.test(src)) return;
    const big = src.toUpperCase(), a = src.match(/\d+/g), b = tr.match(/\d+/g) || [];
    if (big !== src) W.set(big, tr.toUpperCase());
    if (!a || a.length !== b.length || new Set(a).size !== a.length || !a.every(x => b.includes(x))) return;
    let n = 0;
    W.set(src.replace(/\d+/g, () => '%' + ++n), tr.replace(/\d+/g, x => '%' + (a.indexOf(x) + 1)));
  }
  // В своём окне для QSP вместо %1 бывает и слово: «Ключ лежит здесь», «Анна лежит здесь».
  // Короткие образцы вроде «%1 and %2» подошли бы к любой фразе, поэтому их не берём
  const forms = [];
  function form(a, b) {
    if (!window.obGame || !/%\d/.test(a) || a.replace(/%\d+/g, '').replace(/[^\p{L}]/gu, '').length < 8) return;
    forms.push([new RegExp('^' + a.replace(/[.*+?^${}()|[\]\\]/g, '\\$&').replace(/%\d+/g, '([^.!?…]{1,40}?)') + '$'), b]);
  }
  function loose(k) {
    for (const [rx, b] of forms) {
      const m = rx.exec(k);
      if (m) return b.replace(/%(\d+)/g, (x, i) => m[i] === undefined ? x : D.get(m[i]) ?? m[i]);
    }
    // Игра печатает фразы одну за другой в ту же строку: собираем перевод из готовых частей
    for (let i = Math.min(k.length - 2, 600); i > 2; i--) {
      if (/[\p{L}\d]/u.test(k[i - 1]) && /[\p{L}\d]/u.test(k[i])) continue;
      const a = D.get(k.slice(0, i).trim()), b = a === undefined ? null : find(k.slice(i));
      if (b !== null) return a + (k[i - 1] === ' ' ? ' ' : '') + b;
    }
    return null;
  }
  const learn = (a, b) => { D.set(a, b); done.add(key(b)); guess(a, b); form(a, b); };
  for (const [a, b] of Object.entries(__DICT__)) learn(a, b);

  function find(s) {
    const k = key(s);
    let t = D.get(k) ?? W.get(k) ?? (window.obGame && !done.has(k) ? loose(k) : null) ?? undefined;
    if (t === undefined) {
      if (!/\d/.test(k)) return null;
      const n = [];
      const p = k.replace(/\d+/g, x => '%' + n.push(x));
      t = D.get(p) ?? W.get(p);
      if (t === undefined) return null;
      t = t.replace(/%(\d+)/g, (a, i) => n[i - 1] ?? a);
    }
    return s.match(/^\s*/)[0] + t + s.match(/\s*$/)[0];
  }
  function miss(s) {
    if (!LINK) return;
    let i = 0;
    const k = key(s).replace(/\d+/g, () => '%' + ++i);
    if (seen.has(k) || done.has(key(s)) || !letter.test(k) || k.length > 4000) return;
    seen.add(k);
    missed.push(k);
  }
  // Печать по буквам: пока строка растёт, переводить её рано
  const raw = new WeakMap(), growing = new Map();
  function typed(n) {
    const was = raw.get(n), r = nodes.get(n);
    if (r && n.data !== r.out && n.data.startsWith(r.out)) n.data = r.src + n.data.slice(r.out.length);
    const more = was !== undefined && n.data.length > was.length && n.data.startsWith(was);
    if (!more && !growing.has(n)) return text(n);
    raw.set(n, n.data);
    clearTimeout(growing.get(n));
    growing.set(n, later(() => { growing.delete(n); if (n.isConnected) text(n); }, 250));
  }
  function text(n) {
    if (!n.data || !letter.test(n.data) || n.parentElement?.closest(SKIP)) return;
    const o = n.parentElement;
    // Без value форма читает сам текст пункта: сохраняем игре исходный
    if (o?.tagName === 'OPTION' && !o.hasAttribute('value')) o.setAttribute('value', o.text);
    const r = nodes.get(n), src = r && r.out === n.data ? r.src : n.data, t = find(src);
    raw.set(n, n.data);
    if (t === null) return miss(src);
    if (t !== n.data) { nodes.set(n, { src, out: t }); done.add(key(t)); n.data = t; }
  }
  // Системные окошки: сообщение, вопрос, ввод
  for (const k of ['alert', 'confirm', 'prompt']) {
    const old = window[k];
    if (old) window[k] = (s, ...a) => { const v = String(s ?? ''), t = find(v); if (t === null) miss(v); return old.call(window, t ?? v, ...a); };
  }
  const attrs = new WeakMap();
  function element(e) {
    for (const a of ['title', 'placeholder', 'alt', 'aria-label', ...(e.tagName === 'INPUT' && /button|submit/.test(e.type) ? ['value'] : [])]) {
      const v = e.getAttribute(a);
      if (!v || !letter.test(v)) continue;
      const m = attrs.get(e) || {}, src = m[a] && m[a][1] === v ? m[a][0] : v, t = find(src);
      if (t === null) miss(src);
      else if (t !== v) { m[a] = [src, t]; attrs.set(e, m); done.add(key(t)); e.setAttribute(a, t); }
    }
  }
  function walk(root) {
    if (root.nodeType === 3) return text(root);
    if (root.nodeType !== 1 || root.matches(SKIP)) return;
    element(root);
    const w = document.createTreeWalker(root, 5, { acceptNode: n => n.nodeType === 1 && n.matches(SKIP) ? 2 : 1 });
    for (let n; (n = w.nextNode());) n.nodeType === 3 ? text(n) : element(n);
  }
  new MutationObserver(list => {
    for (const m of list) m.type === 'characterData' ? typed(m.target) : m.addedNodes.forEach(walk);
  }).observe(document, { childList: true, subtree: true, characterData: true });

  if (!LINK) return;

  // ── Читы ──
  const plain = o => o && typeof o === 'object' && !Array.isArray(o) ? o : null;
  // Chapbook хранит значения за функциями get и set, остальные форматы обычным объектом
  const book = () => { const s = window.engine?.state; return typeof s?.get === 'function' && typeof s.set === 'function' && typeof s.varNames === 'function' ? s : null; };
  function vars() {
    const s = book();
    if (s) return Object.fromEntries(s.varNames().map(k => [k, s.get(k)]));
    return window.SugarCube?.State?.variables || window.state?.active?.variables || plain(window.story?.state) || null;
  }
  function flat(o, path, res, deep) {
    for (const k of Object.keys(o)) {
      const v = o[k], p = [...path, k];
      if (['number', 'string', 'boolean'].includes(typeof v)) {
        if (typeof v !== 'string' || v.length <= 200) res.push([p, v]);
      } else if (v && typeof v === 'object' && deep < 4 && (Array.isArray(v) || Object.getPrototypeOf(v) === Object.prototype) && res.length < 5000) flat(v, p, res, deep + 1);
    }
    return res;
  }
  function put(id, v) {
    if (window.obGame) return window.obGame.put?.(id, v);
    const p = JSON.parse(id);
    if (book()) return book().set(p.join('.'), v);
    let o = vars();
    for (const k of p.slice(0, -1)) o = o?.[k];
    if (o) o[p.at(-1)] = v;
  }
  const rooms = new Set();
  document.addEventListener('DOMContentLoaded', () => document.querySelectorAll('tw-passagedata').forEach(p => rooms.add(p.getAttribute('name'))));
  function snapshot(w) {
    if (window.obGame) return window.obGame.state?.(w, mode, frozen) || { ready: false };
    if (w === 'main') return { ready: true, main: { ...mode, sugar: !!window.SugarCube, vars: !!vars(), rooms: !!jump() } };
    if (w === 'rooms') return { ready: true, rooms: jump() ? [...rooms] : [], unsupported: document.readyState === 'complete' && !jump() };
    if (w === 'saves') return { ready: true, storage: Object.keys(localStorage).length };
    const o = vars();
    if (!o) return { ready: false, unsupported: document.readyState === 'complete' && !window.SugarCube && !window.state && !book() && !window.story };
    const all = flat(o, [], [], 0);
    const row = ([p, v]) => { const id = JSON.stringify(p); return { id, name: '$' + p.join('.'), value: v, frozen: frozen.has(id) }; };
    return { ready: true, [w]: all.filter(([, v]) => (typeof v === 'boolean') === (w === 'flags')).map(row) };
  }
  const E = () => window.SugarCube?.Engine;
  function jump() {
    if (E()) return n => E().play(n);
    if (typeof window.story?.show === 'function') return n => window.story.show(n);
    return book() && typeof window.go === 'function' ? n => window.go(n) : null;
  }
  const kept = {}, css = document.createElement('style');
  css.dataset.octopus = '';
  /** Настройку автора запоминаем и возвращаем, когда чит выключен. */
  function config(o, k, on, v) {
    const at = 'c' + k;
    if (on) { if (!(at in kept)) kept[at] = o[k]; o[k] = v; }
    else if (at in kept) { o[k] = kept[at]; delete kept[at]; }
  }
  function toggle(k, on) {
    const C = window.SugarCube?.Config;
    if (k === 'save') config(C.saves, 'isAllowed', on, () => true);
    if (k === 'history') config(C.history, 'maxStates', on, 200);
    mode[k] = on;
    css.textContent = (mode.fast ? '*,*::before,*::after{transition-duration:0s!important;transition-delay:0s!important;animation-duration:0s!important;animation-delay:0s!important}' : '')
      + (mode.links ? 'a[data-passage]::after,tw-link[data-passage]::after,button[data-passage]::after{content:" [" attr(data-passage) "]";opacity:.6;font-size:.8em}' : '');
    if (!css.isConnected) document.head?.append(css);
  }
  function run(c) {
    if (c.op === 'set') { put(c.id, c.value); if (frozen.has(c.id)) frozen.set(c.id, c.value); }
    else if (c.op === 'freeze') c.on ? frozen.set(c.id, c.value) : frozen.delete(c.id);
    else if (c.op === 'back') E() ? E().backward() : history.back();
    else if (c.op === 'forward') E() ? E().forward() : history.forward();
    else if (c.op === 'goto') window.obGame ? window.obGame.goto?.(c.id) : jump()?.(c.id);
    else if (c.op in mode) toggle(c.op, !!c.value);
    else if (c.op === 'refresh') E()?.show();
    else if (c.op === 'dump') send = { dump: { id: c.id, data: { ...localStorage } } };
    else if (c.op === 'restore') { localStorage.clear(); for (const [k, v] of Object.entries(c.data)) localStorage.setItem(k, v); location.reload(); }
  }
  setInterval(() => { for (const [k, v] of frozen) try { put(k, v); } catch {} }, 150);
  window.__octopus = { snapshot, run };

  async function poll() {
    const batch = missed.splice(0, 300), extra = send;
    let wait = 300;
    send = null;
    try {
      let state;
      if (want) try { state = snapshot(want); } catch {}
      const r = await (await fetch(LINK, { method: 'POST', body: JSON.stringify({ rev, missed: batch, state: { ...state, ...extra } }) })).json();
      rev = r.rev; want = r.want;
      for (const [a, b] of r.tr) learn(a, b);
      if (r.tr.length && document.documentElement) walk(document.documentElement);
      for (const c of r.cmds) try { run(c); } catch (e) { console.error('OctopusBridge', e); }
    } catch { missed = batch.concat(missed); send = send || extra; wait = 1500; }
    later(poll, wait);
  }
  poll();
})();
