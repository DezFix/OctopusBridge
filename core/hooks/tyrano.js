// OctopusBridge: перевод и читы для TyranoScript. Файл создаёт программа, правки будут потеряны.
// Старый стиль JS намеренно: многие игры идут на браузере 2015 года.
(function () {
  'use strict';
  if (window.__octopus) return;
  var LINK = __LINK__, LANG = __LANG__;
  var D = Object.create(null), W = Object.create(null), done = Object.create(null), seen = Object.create(null);
  var missed = [], rev = 0, want = '', frozen = {}, fails = 0, size = 0, late = 0, on = { skip: false, instant: false };
  var letter = /[A-Za-z\u00c0-\u052f\u3040-\u30ff\u3400-\u9fff\uac00-\ud7af]/, cjk = /[\u3040-\u30ff\u3400-\u9fff\uff00-\uffef]/;
  // Реплику движок ставит по букве в отдельные метки: её переводим раньше, до показа
  var SKIP = /^(SCRIPT|STYLE|NOSCRIPT|TEXTAREA|INPUT)$/, wide = !/^(ja|zh|ko)/.test(LANG);

  function key(s) { return s.replace(/\s+/g, ' ').replace(/^ | $/g, ''); }
  // «Day 5» подойдёт и к «Day 6», «Sleep» к «SLEEP». Точный перевод важнее.
  function guess(src, tr) {
    if (/[%<{]/.test(src)) return;
    var big = src.toUpperCase(), a = src.match(/\d+/g), b = tr.match(/\d+/g) || [], n = 0;
    if (big !== src) W[big] = tr.toUpperCase();
    if (!a || a.length !== b.length) return;
    for (var i = 0; i < a.length; i++) if (a.indexOf(a[i]) !== i || b.indexOf(a[i]) < 0) return;
    W[src.replace(/\d+/g, function () { return '%' + (++n); })] = tr.replace(/\d+/g, function (x) { return '%' + (a.indexOf(x) + 1); });
  }
  function learn(a, b) { D[a] = b; done[key(b)] = 1; size++; guess(a, b); }
  (function (d) { for (var k in d) if (Object.prototype.hasOwnProperty.call(d, k)) learn(k, d[k]); })(__DICT__);

  function find(s) {
    var k = key(s), t = D[k];
    if (t === undefined) t = W[k];
    if (t === undefined) {
      if (!/\d/.test(k)) return null;
      var n = [], p = k.replace(/\d+/g, function (x) { n.push(x); return '%' + n.length; });
      t = D[p];
      if (t === undefined) t = W[p];
      if (t === undefined) return null;
      t = t.replace(/%(\d+)/g, function (a, i) { return n[i - 1] === undefined ? a : n[i - 1]; });
    }
    return s.match(/^\s*/)[0] + t + s.match(/\s*$/)[0];
  }
  function miss(s) {
    if (!LINK) return;
    var i = 0, k = key(s).replace(/\d+/g, function () { return '%' + (++i); });
    // Одна буква это почти всегда кусок анимированной надписи
    if (k.length < 2 || seen[k] || done[key(s)] || !letter.test(k) || k.length > 4000) return;
    seen[k] = 1;
    missed.push(k);
  }
  function tr(s) {
    if (typeof s !== 'string' || !letter.test(s)) return s;
    var t = find(s);
    if (t === null) { miss(s); return s; }
    done[key(t)] = 1;
    return t;
  }

  // ── Надписи на странице: имена, кнопки, меню ──
  function hidden(e) {
    for (; e && e.nodeType === 1; e = e.parentNode) {
      if (SKIP.test(e.tagName) || /(^|\s)(message_inner|char)(\s|$)/.test(e.getAttribute('class') || '')) return true;
    }
    return false;
  }
  function text(n) {
    var s = n.data, r = n.__ob, src, t;
    // Игра написала сюда другое: мелкие буквы были нужны только прошлой надписи
    if (n.parentNode && n.parentNode.__obWas && find(r && r[1] === s ? r[0] : s) === null) undo(n.parentNode);
    if (!s || !letter.test(s) || hidden(n.parentNode)) return;
    src = r && r[1] === s ? r[0] : s;
    t = tr(src);
    if (t !== s) { n.__ob = [src, t]; n.data = t; }
    if (n.__ob && n.__ob[1] === n.data) later(n);
  }
  function walk(root) {
    if (root.nodeType === 3) return text(root);
    if (root.nodeType !== 1 || SKIP.test(root.tagName)) return;
    var w = document.createTreeWalker(root, 4, null, false), list = [], n;
    while ((n = w.nextNode())) list.push(n);
    list.forEach(text);
  }
  // ── Перевод длиннее оригинала: подгоняем надпись под её место ──
  var cyr = /[\u0400-\u052f]/, FACE = 'OctopusCyr', faces = Object.create(null), pen = null, queue = [], due = 0;
  // В японских шрифтах кириллица шириной с иероглиф, слова выходят вразрядку. Русским буквам даём
  // обычный шрифт, а цифры, латиница и иероглифы остаются авторскими
  // Ответ: 0 или высота строки авторского шрифта. У обычного она больше, и надпись выросла бы
  function stretched(font) {
    if (font in faces) return faces[font];
    if (!pen) pen = document.createElement('canvas').getContext('2d');
    pen.font = '100px ' + font;
    var r = pen.measureText('\u0433').width > 85 && pen.measureText('\u0442').width > 85;
    if (r) {
      var d = document.createElement('div');
      d.style.cssText = 'position:absolute;visibility:hidden;font-size:100px;line-height:normal;white-space:nowrap';
      d.style.fontFamily = font;
      d.textContent = '10';
      document.body.appendChild(d);
      r = d.offsetHeight / 100 || 1;
      document.body.removeChild(d);
      watch.takeRecords();
    } else r = 0;
    // Шрифт игры ещё грузится: сейчас измерен запасной, ответ не запоминаем
    if (!document.fonts || document.fonts.status === 'loaded') faces[font] = r;
    return r;
  }
  function face(e) {
    var c = getComputedStyle(e), f = c.fontFamily, line = f.indexOf(FACE) < 0 ? stretched(f) : 0;
    if (!line) return;
    if (c.lineHeight === 'normal') e.style.lineHeight = line;
    e.style.fontFamily = FACE + ', ' + f;
  }
  function later(n) {
    if (!wide) return;
    if (queue.length < 2000) queue.push([n, 0]);
    if (!due) due = setTimeout(settle, 0);
  }
  function boxOf(n) {
    var e = n.parentNode;
    while (e && e.nodeType === 1 && getComputedStyle(e).display === 'inline') e = e.parentNode;
    return e && e.nodeType === 1 && e !== document.body && e !== document.documentElement ? e : null;
  }
  function settle() {
    due = 0;
    var list = queue, seen = [], loading = document.fonts && document.fonts.status === 'loading';
    queue = [];
    list.forEach(function (q) {
      var n = q[0], b;
      if (!n.__ob || n.data !== n.__ob[1] || !document.documentElement.contains(n)) return;
      try {
        b = boxOf(n);
        if (!b || seen.indexOf(b) >= 0) return;
        // Кнопку покажут позже, а у скрытой размеров нет. Меню может ждать долго, поэтому следим реже
        if (!b.offsetWidth || loading && q[1] < 20) { q[1]++; queue.push(q); return; }
        seen.push(b);
        squeeze(b);
      } catch (e) {}
    });
    if (queue.length) due = setTimeout(settle, loading ? 100 : 300);
  }
  /** Вернуть размер, который был у автора. Если игра с тех пор поменяла его сама, не трогаем. */
  function undo(e) {
    var w = e.__obWas;
    if (!w) return;
    if (e.style.fontSize === w.set) { e.style.fontSize = w.size; e.style.letterSpacing = w.gap; e.style.lineHeight = w.line; }
    e.__obWas = null; w.box.__obFit = '';
  }
  function scrolls(e) {
    for (; e && e.nodeType === 1 && e !== document.body; e = e.parentNode) if (/auto|scroll/.test(getComputedStyle(e).overflowY)) return true;
    return false;
  }
  /** Сколько места справа: до соседней надписи или до края слоя. */
  function room(b, was) {
    var p = b.offsetParent, end = p && p.clientWidth || 1e9, kids = b.parentNode.children, right = b.offsetLeft + was;
    for (var i = 0; i < kids.length; i++) {
      var k = kids[i];
      if (k === b || !k.offsetWidth || k.offsetParent !== p || k.offsetLeft < right - 1) continue;
      if (k.offsetTop < b.offsetTop + b.offsetHeight && k.offsetTop + k.offsetHeight > b.offsetTop) end = Math.min(end, k.offsetLeft - 4);
    }
    return Math.max(was, end - b.offsetLeft);
  }
  function squeeze(b) {
    var w = document.createTreeWalker(b, 4, null, false), nodes = [], els = [], n, sum = '';
    while ((n = w.nextNode())) if (n.__ob && n.__ob[1] === n.data && boxOf(n) === b) {
      nodes.push(n); sum += n.__ob.join('|').replace(/\d/g, '0') + '|';
      if (els.indexOf(n.parentNode) < 0) els.push(n.parentNode);
    }
    // Счётчик тикает, а вид надписи тот же: второй раз не меряем
    if (!nodes.length || b.__obFit === sum) return;
    els.forEach(undo);
    b.__obFit = sum;
    var width, height, inner;
    function tall() { return Math.max(b.offsetHeight, b.scrollHeight); }
    // Место, которое автор отвёл надписи, показывает сам оригинал
    nodes.forEach(function (n) { n.data = n.__ob[0]; });
    try { width = b.offsetWidth; height = tall(); inner = b.scrollWidth; }
    finally { nodes.forEach(function (n) { n.data = n.__ob[1]; }); watch.takeRecords(); }
    if (cyr.test(sum)) els.forEach(face);
    // Список с прокруткой растёт сколько нужно, уменьшать в нём нечего
    if (scrolls(b)) return;
    var space = room(b, width);
    function fits() { return tall() <= height + 2 && b.scrollWidth <= Math.max(b.clientWidth, inner) + 1 && b.offsetWidth <= space + 1; }
    if (fits()) return;
    var base = els.map(function (e) { return parseFloat(getComputedStyle(e).fontSize); }), step, line;
    els.forEach(function (e) { e.__obWas = { box: b, size: e.style.fontSize, set: e.style.fontSize, gap: e.style.letterSpacing, line: e.style.lineHeight }; });
    els.forEach(function (e) { if (parseFloat(getComputedStyle(e).letterSpacing) > 0) e.style.letterSpacing = 'normal'; });
    // Мельче 60% делаем, только пока буквы на экране остаются читаемыми
    var zoom = b.getBoundingClientRect().width / b.offsetWidth || 1, small = Math.min.apply(null, base) * zoom / 100;
    for (var z = 95; z >= 40 && (z >= 60 || z * small >= 13) && !fits(); z -= 5) els.forEach(function (e, i) {
      e.style.fontSize = Math.round(base[i] * z / 10) / 10 + 'px';
      e.__obWas.set = e.style.fontSize;
    });
    // Одна строка стала ниже: ставим её посередине прежнего места, и кнопка не сплющится
    step = height - tall();
    if (els.length !== 1 || step < 2 || !fits()) return;
    line = els[0].style.lineHeight;
    els[0].style.lineHeight = (parseFloat(getComputedStyle(els[0]).lineHeight) || parseFloat(els[0].style.fontSize) * 1.2) + step + 'px';
    if (!fits()) els[0].style.lineHeight = line;
  }
  var watch = new MutationObserver(function (list) {
    list.forEach(function (m) {
      if (m.type === 'characterData') text(m.target);
      else for (var i = 0; i < m.addedNodes.length; i++) walk(m.addedNodes[i]);
    });
  });
  watch.observe(document, { childList: true, subtree: true, characterData: true });
  function style() {
    if (!wide || document.getElementById('ob_css') || !document.head) return;
    var c = document.createElement('style');
    c.id = 'ob_css';
    // Иначе строка рвётся посреди слова: в японском это обычно, в русском нет
    c.textContent = '.message_inner{word-break:normal!important;overflow-wrap:break-word}.message_inner .char{display:inline!important}'
      + ['normal', 'bold'].map(function (w) {
        var b = w === 'bold' ? ' Bold' : '';
        return '@font-face{font-family:' + FACE + ';font-weight:' + w + ';src:local("Segoe UI' + b + '"),local("Arial' + b + '");unicode-range:U+0020,U+0400-052F,U+2013-2014,U+2018-201E,U+2026,U+00AB,U+00BB,U+2116}';
      }).join('');
    document.head.appendChild(c);
  }

  // ── Реплики ──
  function engine() {
    return window.TYRANO && TYRANO.kag && (TYRANO.kag.ftag ? TYRANO.kag : TYRANO.kag.kag) || window.kag && kag.ftag && kag || null;
  }
  function glue(a, b) { return !a || !b ? a + b : a + (cjk.test(a.charAt(a.length - 1)) && cjk.test(b.charAt(0)) ? '' : ' ') + b; }
  /** Фраза разбита на куски переносами [r] и чтением [ruby]: собираем её целиком. */
  function phrase(ft, val) {
    var list = ft.array_tag || [], i = ft.current_order_index, res = { text: key(val), last: i };
    if (!list[i] || list[i].name !== 'text' || !list[i].pm || key(list[i].pm.val) !== key(val)) return res;
    for (var k = i + 1; k < list.length; k++) {
      var t = list[k];
      if (t.name === 'text') { res.text = glue(res.text, key(t.pm.val)); res.last = k; }
      else if (t.name !== 'r' && t.name !== 'ruby') break;
    }
    return res;
  }
  /** Перевод длиннее оригинала: не влез в окно, значит уменьшаем буквы. */
  function fit(kag) {
    try {
      var inner = kag.getMessageInnerLayer()[0], outer = kag.getMessageOuterLayer()[0], p = inner && inner.querySelector('p');
      if (!p || !outer || kag.stat.vertical === 'true') return;
      // Шрифт движок ставит меткам внутри реплики, буквы его наследуют
      if (cyr.test(p.textContent)) [p].concat([].slice.call(p.querySelectorAll('span'))).forEach(function (e) { if (e === p || e.style.fontFamily) face(e); });
      var room = Math.min(inner.clientHeight || 1e9, outer.clientHeight || 1e9), top = outer.getBoundingClientRect().height / (outer.offsetHeight || 1);
      if (room < 40 || room > 1e8) return;
      for (var z = 1; z >= 0.6 && p.getBoundingClientRect().height > room * top; z -= 0.1) p.style.zoom = z;
    } catch (e) {}
  }
  function hook() {
    var kag = engine(), tags = kag && kag.ftag && kag.ftag.master_tag;
    if (!tags || !tags.text) return false;
    var old = tags.text.start;
    tags.text.start = function (pm) {
      var me = this, ft = kag.ftag, args = arguments, stat = kag.stat;
      // Внутри [iscript] и [html] лежит код, а не реплика
      if (!pm || typeof pm.val !== 'string' || stat.is_script === true || stat.is_html === true || !letter.test(pm.val)) return old.apply(me, args);
      var ph = phrase(ft, pm.val), began = Date.now();
      function show(t) {
        if (t !== null) { pm.val = t; ft.current_order_index = ph.last; done[key(t)] = 1; }
        else { t = find(pm.val); if (t !== null) pm.val = t; }
        var r = old.apply(me, args);
        if (t !== null) fit(kag);
        return r;
      }
      var t = find(ph.text);
      if (t !== null) return show(t);
      if (find(pm.val) === null) miss(ph.text);
      if (!LINK || done[ph.text] || late > 1 || fails || !size || stat.is_skip) return show(null);
      // Незнакомую реплику не показываем сразу: перевод обычно приходит за секунду
      push();
      (function wait() {
        var t = find(ph.text);
        if (t !== null) { late = 0; return show(t); }
        if (Date.now() - began > 2500 || fails) { late++; return show(null); }
        setTimeout(wait, 60);
      })();
    };
    // Эти метки рисуют надпись по букве, со страницы её уже не собрать
    ['mtext', 'dialog'].forEach(function (n) {
      var tag = tags[n], start = tag && tag.start;
      if (start) tag.start = function (pm) { if (pm && pm.text) pm.text = tr(pm.text); return start.apply(this, arguments); };
    });
    return true;
  }
  var tries = setInterval(function () { style(); if (hook()) clearInterval(tries); }, 50);
  style();
  if (hook()) clearInterval(tries);
  // Игра открылась раньше нас: переводим то, что уже нарисовано
  if (document.documentElement) walk(document.documentElement);
  setInterval(function () { var s = document.title || '', t = tr(s); if (t !== s) document.title = t; }, 1000);

  function push() {}
  if (!LINK) { window.__octopus = {}; return; }

  // ── Читы ──
  function scopes() {
    var k = engine();
    if (!k || !k.stat) return null;
    var v = k.variable || {};
    return { f: k.stat.f || {}, sf: v.sf || {}, tf: v.tf || {} };
  }
  function flat(o, path, res, deep) {
    Object.keys(o).forEach(function (k) {
      var v = o[k], t = typeof v, p = path.concat(k);
      if (t === 'number' || t === 'boolean' || t === 'string' && v.length <= 200) res.push([p, v]);
      else if (v && t === 'object' && deep < 4 && res.length < 5000) flat(v, p, res, deep + 1);
    });
    return res;
  }
  function put(id, v) {
    var p = JSON.parse(id), o = scopes(), i;
    for (i = 0; o && i < p.length - 1; i++) o = o[p[i]];
    if (o && typeof o === 'object') o[p[i]] = v;
  }
  function labels(k) {
    var file = k.stat.current_scenario || '';
    return Object.keys(k.stat.map_label || {}).map(function (n) { return file + ' *' + n; });
  }
  function snapshot(w) {
    var k = engine(), o = scopes(), r = { ready: !!o };
    if (!o) return r;
    if (w === 'main') r.main = { skip: on.skip, instant: on.instant, scene: k.stat.current_scenario || '' };
    else if (w === 'rooms') r.rooms = labels(k);
    else if (w === 'vars' || w === 'flags') {
      r[w] = flat(o, [], [], 0).filter(function (x) { return (typeof x[1] === 'boolean') === (w === 'flags') && !/^system$/.test(x[0][1]); }).map(function (x) {
        var id = JSON.stringify(x[0]);
        return { id: id, name: x[0].join('.'), value: x[1], frozen: id in frozen };
      });
    }
    return r;
  }
  function run(c) {
    var k = engine();
    if (c.op === 'set') { put(c.id, c.value); if (c.id in frozen) frozen[c.id] = c.value; }
    else if (c.op === 'freeze') { if (c.on) frozen[c.id] = c.value; else delete frozen[c.id]; }
    else if (!k) return;
    else if (c.op === 'skip') { on.skip = !!c.value; if (k.setSkip) k.setSkip(on.skip); else k.stat.is_skip = on.skip; if (on.skip) k.ftag.nextOrder(); }
    else if (c.op === 'instant') { on.instant = !!c.value; k.stat.is_nowait = on.instant; }
    else if (c.op === 'goto') {
      var m = /^(.*?) \*(.*)$/.exec(c.id);
      if (!m) return;
      k.stat.is_strong_stop = false;
      k.ftag.startTag('jump', { storage: m[1], target: '*' + m[2] });
    }
  }
  setInterval(function () { for (var k in frozen) try { put(k, frozen[k]); } catch (e) {} }, 150);
  window.__octopus = { state: snapshot, run: run };

  var timer = 0, busy = false, last = '';
  push = function () { if (!busy) { clearTimeout(timer); poll(); } };
  function poll() {
    busy = true;
    var body = { rev: rev }, batch = missed.splice(0, 300);
    if (batch.length) body.missed = batch;
    if (want) try {
      var state = snapshot(want), s = want + JSON.stringify(state);
      if (s !== last) { body.state = state; last = s; }
    } catch (e) {}
    var x = new XMLHttpRequest();
    x.open('POST', LINK);
    x.timeout = 8000;
    x.onload = function () {
      try {
        var r = JSON.parse(x.responseText);
        fails = 0; rev = r.rev; want = r.want;
        r.tr.forEach(function (p) { learn(p[0], p[1]); });
        if (r.tr.length) { late = 0; if (document.documentElement) walk(document.documentElement); }
        r.cmds.forEach(function (c) { try { run(c); } catch (e) { console.error('OctopusBridge', e); } });
      } catch (e) { fails++; }
      busy = false;
      timer = setTimeout(poll, 300);
    };
    x.onerror = x.ontimeout = function () { missed = batch.concat(missed); last = ''; fails++; busy = false; timer = setTimeout(poll, fails > 10 ? 5000 : 500); };
    x.send(JSON.stringify(body));
  }
  poll();
})();
