// OctopusBridge: перевод и читы. Файл создаёт программа, правки будут потеряны.
// Старый стиль JS намеренно: игры MV идут на браузере 2015 года.
(function () {
  'use strict';
  if (window.__octopus) return;
  var LINK = __LINK__, LANG = __LANG__, SWAP = __SWAP__;
  var D = Object.create(null), W = Object.create(null), done = Object.create(null), seen = Object.create(null);
  var missed = [], rev = 0, out = {}, want = '', frozen = {}, speed = 1, noclip = false, fields = [], booted = false;
  var size = 0;
  // Автор вложил в игру несколько языков: какой бы файл игра ни попросила,
  // отдаём тот, с которого сделан перевод. Настройки игры при этом не меняем.
  if (Object.keys(SWAP).length) {
    var open = XMLHttpRequest.prototype.open;
    XMLHttpRequest.prototype.open = function (m, url) {
      var a = Array.prototype.slice.call(arguments);
      if (typeof url === 'string') {
        a[1] = url.replace(/[^\/\\?#]+(?=$|[?#])/, function (n) {
          var k = n;
          try { k = decodeURIComponent(n); } catch (e) { }
          k = k.toLowerCase();
          return Object.prototype.hasOwnProperty.call(SWAP, k) ? SWAP[k] : n;
        });
      }
      return open.apply(this, a);
    };
  }
  var letter = /[A-Za-z\u00c0-\u052f\u3040-\u30ff\u3400-\u9fff\uac00-\ud7af]/;

  var edge = /^((?:\\(?:[A-Za-z]+(?:\[[^\]]*\])?|[^A-Za-z\s])\s*)*)([\s\S]*?)((?:\s*\\(?:[A-Za-z]+(?:\[[^\]]*\])?|[^A-Za-z\s]))*)$/;
  function key(s) { return s.replace(/\r/g, '').replace(/^\s+|\s+$/g, ''); }
  // Заодно запоминаем общий вид: «Day 5» подойдёт и к «Day 6», «Sleep» к «SLEEP».
  // Точный перевод важнее, поэтому такие догадки лежат отдельно.
  function guess(src, tr) {
    if (/[\\%<{]/.test(src)) return;
    var big = src.toUpperCase(), a = src.match(/\d+/g), b = tr.match(/\d+/g) || [];
    if (big !== src) W[big] = tr.toUpperCase();
    if (!a || a.length !== b.length) return;
    for (var i = 0; i < a.length; i++) if (a.indexOf(a[i]) !== i || b.indexOf(a[i]) < 0) return;
    var n = 0;
    W[src.replace(/\d+/g, function () { return '%' + (++n); })] = tr.replace(/\d+/g, function (x) { return '%' + (a.indexOf(x) + 1); });
  }
  function learn(src, tr) { D[src] = tr; done[key(tr)] = 1; size++; guess(src, tr); }
  (function (d) { for (var k in d) if (Object.prototype.hasOwnProperty.call(d, k)) learn(k, d[k]); })(__DICT__);

  // Перевод строки или null. Пробелы по краям сохраняем: ими ровняют меню.
  function find(s) {
    var k = key(s), t = D[k], m;
    if (t === undefined) t = W[k];
    // Коды по краям не мешают узнать фразу: \C[2]Привет\C[0]
    if (t === undefined && k.indexOf('\\') >= 0 && (m = edge.exec(k)) && (m[1] || m[3])) {
      t = D[m[2]];
      if (t !== undefined) t = m[1] + t + m[3];
    }
    if (t === undefined) {
      if (s.indexOf('\\') >= 0 || !/\d/.test(k)) return null;
      // «Урон 15» и «Урон 16» это одна строка «Урон %1»
      var n = [], p = k.replace(/\d+/g, function (x) { n.push(x); return '%' + n.length; });
      t = D[p];
      if (t === undefined) t = W[p];
      if (t === undefined) return null;
      t = t.replace(/%(\d+)/g, function (a, i) { return n[i - 1] === undefined ? a : n[i - 1]; });
    }
    return s.match(/^\s*/)[0] + t + s.match(/\s*$/)[0];
  }
  function tr(s, quiet) {
    if (typeof s !== 'string' || !s) return s;
    var t = find(s);
    if (t !== null) { done[key(t)] = 1; return t; }
    if (!quiet) miss(s);
    return s;
  }
  function miss(s) {
    if (!LINK) return;
    var k = key(s);
    if (k.indexOf('\\') < 0) { var i = 0; k = k.replace(/\d+/g, function () { return '%' + (++i); }); }
    if (seen[k] || done[key(s)] || !letter.test(k) || k.length > 4000) return;
    seen[k] = 1;
    missed.push(k);
  }
  function wrap(obj, name, make) {
    if (obj && typeof obj[name] === 'function') obj[name] = make(obj[name]);
  }

  // Плагины иногда склеивают несколько реплик или дописывают строки:
  // целиком такого текста в словаре нет, ищем самые длинные известные куски.
  function parts(s) {
    var lines = s.split('\n'), res = [], i = 0, hit = false;
    if (lines.length < 2 || lines.length > 40) return null;
    while (i < lines.length) {
      for (var j = lines.length; j > i; j--) {
        var t = find(lines.slice(i, j).join('\n'));
        if (t !== null) break;
      }
      if (j > i) { res.push(t); hit = true; i = j; }
      else { if (letter.test(lines[i]) && !done[key(lines[i])]) return null; res.push(lines[i++]); }
    }
    return hit ? res.join('\n') : null;
  }

  // Переносы: перевод почти всегда длиннее оригинала.
  var inside = 0;
  // Меряем по кускам: \{ и \} меняют размер букв посреди реплики. Последний размер
  // остаётся в холсте, с него начинается следующая строка.
  function measure(w, s) {
    var c = w.contents, sum = 0, re = /\x1b(?:([{}])|(FS|[A-Za-z]+)(?:\[([^\]]*)\]|<[^>]*>)?|[^A-Za-z{}])/gi, at = 0, m;
    s = w.convertEscapeCharacters(s);
    while ((m = re.exec(s))) {
      if (m.index > at) sum += c.measureTextWidth(s.slice(at, m.index));
      at = re.lastIndex;
      if (m[1] === '{' && c.fontSize <= 96) c.fontSize += 12;
      else if (m[1] === '}' && c.fontSize >= 24) c.fontSize -= 12;
      else if (/^FS$/i.test(m[2]) && +m[3] > 0) c.fontSize = +m[3];
      else if (/^[IV]$/i.test(m[2])) sum += 36;
    }
    return at < s.length ? sum + c.measureTextWidth(s.slice(at)) : sum;
  }
  var atom = /\\[A-Za-z]+(?:\[[^\]]*\]|<[^>]*>)?|\\[^A-Za-z]|[\ud800-\udbff][\udc00-\udfff]|[\s\S]/g;
  // Меряем обычным шрифтом окна, затем возвращаем то, что было
  function measured(w, scale, f) {
    var c = w.contents, face = c.fontFace, size = c.fontSize, color = c.textColor, before = w.__obScale;
    inside++;
    try {
      w.__obScale = 0;
      w.resetFontSettings();
      if (scale) c.fontSize = Math.floor(c.fontSize * scale);
      return f(c);
    } finally {
      inside--;
      w.__obScale = before;
      c.fontFace = face; c.fontSize = size; c.textColor = color;
    }
  }
  // Плагин YEP с этой меткой переносит сам, а наши переносы вырезал бы вместе с пробелом
  var selfWrap = /<wordwrap>/gi;
  function fold(w, s, width, scale) {
    if (!w || !w.contents || width < 100 || s.search(selfWrap) >= 0) return s;
    return measured(w, scale, function (c) {
      var from = c.fontSize;
      function fits(x) { c.fontSize = from; return measure(w, x) <= width; }
      return s.split('\n').map(function (line) {
        var out = [], cur = '';
        function push(x) { c.fontSize = from; measure(w, x); from = c.fontSize; out.push(x); }
        line.split(' ').forEach(function (word) {
          var next = cur ? cur + ' ' + word : word;
          if (fits(next)) { cur = next; return; }
          if (cur) push(cur);
          cur = word;
          if (fits(cur)) return;
          // Слово длиннее строки или язык без пробелов: режем по буквам, код остаётся целым
          cur = '';
          word.match(atom).forEach(function (x) {
            if (cur && !fits(cur + x)) { push(cur); cur = x; } else cur += x;
          });
        });
        push(cur);
        return out.join('\n');
      }).join('\n');
    });
  }
  function widest(w, s, scale) {
    return measured(w, scale, function () { return Math.max.apply(null, s.split('\n').map(function (l) { return measure(w, l); })); });
  }
  // Перевод внутри окна: переносим, а если не хватает места, уменьшаем буквы.
  function fitBox(w, src, t, x, y, room) {
    var c = w.contents, help = typeof Window_Help === 'function' && w instanceof Window_Help, many = help || src.indexOf('\n') >= 0;
    var width = c.width - (x || 0), steps = [1, 0.85, 0.7, 0.6], k, f, high, size;
    // За нижним краем MV только меряет ширину, там всё должно остаться как есть
    if (!(width > 0) || y >= c.height || t.search(selfWrap) >= 0) return [t, 1];
    if (room > 0 && room < width) width = room;
    size = measured(w, 0, function (c) { return c.fontSize; }) || 28;
    high = Math.max(c.height - (y || 0), help ? 0 : src.split('\n').length * (size + 8)) + 2;
    for (k = 0; k < steps.length; k++) {
      // Одна строка чаще всего стоит в списке: перенос залез бы на соседнюю
      if (!many) { f = t; if (widest(w, t, steps[k]) <= width + 1) return [t, steps[k]]; continue; }
      f = fold(w, t, width - 8, steps[k]);
      if (f.split('\n').length * (size * steps[k] + 8) <= high) return [f, steps[k]];
    }
    return [many ? f : fold(w, t, width, 0.6), 0.6];
  }

  // Японские шрифты часто рисуют кириллицу шириной с иероглиф: «П р и в е т».
  // Такой шрифт для нашего текста заменяем системным.
  var wide = {}, probe = null;
  function tooWide(face) {
    if (!/^(ru|uk|be|kk|bg|sr)$/.test(LANG) || !booted || !face) return false;
    if (wide[face] !== undefined) return wide[face];
    try {
      probe = probe || document.createElement('canvas').getContext('2d');
      if (document.fonts && document.fonts.check && !document.fonts.check('20px ' + face)) return false;
      probe.font = '100px ' + face;
      wide[face] = probe.measureText('ииии').width > 330;
    } catch (e) { wide[face] = false; }
    return wide[face];
  }
  wrap(Bitmap.prototype, '_makeFontNameText', function (old) {
    return function () {
      var s = old.call(this);
      return tooWide(this.fontFace) ? s.replace(this.fontFace, '"Segoe UI", ' + this.fontFace) : s;
    };
  });
  function names(s) {
    return s.replace(/(\\n[a-z]?<)([^<>\\]+)(>)/gi, function (a, b, n, c) { return b + tr(n) + c; });
  }

  function textLeft(w) {
    // MV: 0 или 168 с портретом. MZ: ширина портрета и отступы, нужен textState
    try { return w.newLineX ? w.newLineX({ rtl: false }) : 0; } catch (e) { return $gameMessage.faceName() ? 168 : 0; }
  }
  var rawText = Game_Message.prototype.allText;
  wrap(Game_Message.prototype, 'allText', function (old) {
    return function () {
      var s = old.call(this), bare = s.replace(selfWrap, ''), t = find(bare);
      if (t === null) t = parts(bare);
      if (t === null && done[key(bare)]) t = bare;
      if (t !== null && bare !== s) { done[key(t)] = 1; return '<WordWrap>' + names(t); }
      if (t === null) { tr(s); return names(s); }
      done[key(t)] = 1;
      t = names(t);
      try {
        var scene = SceneManager._scene, w = scene && scene._messageWindow, roll = this.scrollMode && this.scrollMode();
        if (roll && scene._scrollTextWindow) t = fold(scene._scrollTextWindow, t, scene._scrollTextWindow.contents.width - 24);
        else if (w) t = fold(w, t, w.contents.width - textLeft(w) - 8);
      } catch (e) {}
      return t;
    };
  });
  wrap(Game_Message.prototype, 'choices', function (old) {
    return function () { return old.call(this).map(function (s) { return tr(s); }); };
  });
  wrap(Game_Message.prototype, 'speakerName', function (old) { return function () { return tr(old.call(this)); }; });
  wrap(Game_Map.prototype, 'displayName', function (old) { return function () { return tr(old.call(this)); }; });
  ['name', 'nickname', 'profile'].forEach(function (n) {
    wrap(Game_Actor.prototype, n, function (old) { return function () { return tr(old.call(this)); }; });
  });

  wrap(Window_Base.prototype, 'drawText', function (old) {
    return function (s) { var a = [].slice.call(arguments); a[0] = tr(s); return old.apply(this, a); };
  });
  wrap(Window_Base.prototype, 'textWidth', function (old) { return function (s) { return old.call(this, tr(s, true)); }; });
  wrap(Window_Base.prototype, 'drawTextEx', function (old) {
    return function (s, x, y, room) {
      var a = [].slice.call(arguments), scale = this.__obScale, fit = null, normal;
      this.__obScale = 0;
      if (typeof s === 'string' && s) {
        var t = find(s);
        if (t === null) t = parts(s);
        // Описания в таблицах и имена уже переведены: место им нужно так же
        if (t === null && done[key(s)]) t = s;
        if (t === null) tr(s);
        else {
          done[key(t)] = 1;
          try { fit = fitBox(this, s, t, x, y, room); } catch (e) {}
          a[0] = fit ? fit[0] : t;
          if (fit && fit[1] < 1) {
            normal = measured(this, 0, function (c) { return c.fontSize; });
            this.__obScale = fit[1];
          }
        }
      }
      try { return old.apply(this, a); } finally {
        this.__obScale = scale;
        if (normal) this.contents.fontSize = normal;
      }
    };
  });
  wrap(Window_Base.prototype, 'resetFontSettings', function (old) {
    return function () {
      old.apply(this, arguments);
      if (this.__obScale && this.__obScale < 1) this.contents.fontSize = Math.floor(this.contents.fontSize * this.__obScale);
    };
  });
  // Строка внутри переменной: \V[5] со словом, а не числом
  wrap(Window_Base.prototype, 'convertEscapeCharacters', function (old) {
    return function (s) {
      if (typeof s === 'string' && window.$gameVariables) {
        s = s.replace(/\\V\[(\d+)\]/gi, function (m, i) {
          var v = $gameVariables.value(+i);
          return typeof v === 'string' && v ? tr(v) : m;
        });
      }
      return old.call(this, s);
    };
  });
  // Сообщения боя собираются из шаблона и имён
  wrap(String.prototype, 'format', function (old) {
    return function () {
      var self = String(this), t = find(self), hit = t !== null;
      // Этим же способом игра собирает пути к файлам: там имена трогать нельзя
      var phrase = hit || (/[\s\u3000-\u9fff]/.test(self) && !/\/|\.\w{2,4}$/.test(self));
      var a = [].map.call(arguments, function (x) {
        var y = phrase && typeof x === 'string' ? find(x) : null;
        if (y !== null) hit = true;
        return y === null ? x : y;
      });
      var res = old.apply(hit && t !== null ? t : self, a);
      if (hit) done[key(res)] = 1;
      return res;
    };
  });
  wrap(Window_Base.prototype, 'textSizeEx', function (old) { return function (s) { return old.call(this, tr(s, true)); }; });

  // Нижний уровень: надписи плагинов мимо окон. Посимвольный вывод не ловим.
  ['flushTextState', 'processNormalCharacter', 'processCharacter'].forEach(function (n) {
    wrap(Window_Base.prototype, n, function (old) {
      return function () { inside++; try { return old.apply(this, arguments); } finally { inside--; } };
    });
  });
  wrap(Bitmap.prototype, 'drawText', function (old) {
    return function (s) {
      var a = [].slice.call(arguments), size = this.fontSize, t, room;
      if (inside) return old.apply(this, a);
      t = a[0] = tr(s);
      if (typeof t !== 'string' || t.length < 2 || !done[key(t)]) return old.apply(this, a);
      room = a[3] > 0 ? a[3] : Infinity;
      if (!a[5] || a[5] === 'left') room = Math.min(room, this.width - (a[1] || 0));
      try {
        // Холст сплющивает длинную строку так, что её не прочесть. Сначала уменьшаем буквы
        if (room > 20 && isFinite(room)) {
          inside++;
          try {
            while (this.fontSize > Math.max(10, size * 0.6) && this.measureTextWidth(t) * 0.85 > room) this.fontSize--;
            if (!(a[3] > 0 && a[3] <= room) && this.measureTextWidth(t) > room) a[3] = room;
          } finally { inside--; }
        }
        return old.apply(this, a);
      } finally { if (this.fontSize !== size) this.fontSize = size; }
    };
  });
  wrap(Bitmap.prototype, 'measureTextWidth', function (old) {
    return function (s) { return old.call(this, inside ? s : tr(s, true)); };
  });
  // Надписи PIXI: их рисуют плагины меню и титров
  if (window.PIXI && PIXI.Text) {
    wrap(PIXI.Text.prototype, 'updateText', function (old) {
      return function () {
        if (this.__obText !== this._text || this.__obRev !== rev) {
          var t = tr(this._text);
          if (t !== this._text) this.text = t;
          this.__obText = t; this.__obRev = rev;
        }
        return old.apply(this, arguments);
      };
    });
  }

  // Таблицы меняем только в памяти и после загрузки плагинов: их заметки уже разобраны.
  var tables = {
    $dataClasses: ['name'], $dataEnemies: ['name'], $dataItems: ['name', 'description'],
    $dataWeapons: ['name', 'description'], $dataArmors: ['name', 'description'],
    $dataSkills: ['name', 'description', 'message1', 'message2'],
    $dataStates: ['name', 'message1', 'message2', 'message3', 'message4']
  };
  function track(o, f) { if (o && typeof o[f] === 'string' && o[f]) fields.push([o, f, o[f]]); }
  function apply() {
    fields.forEach(function (x) {
      var t = find(x[2]);
      if (t !== null) { x[0][x[1]] = t; done[key(t)] = 1; } else miss(x[2]);
    });
  }
  function boot() {
    if (booted) return;
    booted = true;
    for (var n in tables) (window[n] || []).forEach(function (o) { tables[n].forEach(function (f) { track(o, f); }); });
    var s = window.$dataSystem;
    if (s) {
      track(s, 'currencyUnit');
      // Название игры в данных не трогаем: MV узнаёт по нему свои сохранения
      [s.elements, s.skillTypes, s.weaponTypes, s.armorTypes, s.equipTypes, s.terms.basic, s.terms.commands, s.terms.params]
        .forEach(function (a) { (a || []).forEach(function (x, i) { track(a, i); }); });
      for (var m in s.terms.messages) track(s.terms.messages, m);
    }
    apply();
    // Плагины меняют заголовок окна когда угодно, поэтому следим за ним
    setInterval(function () { var s = document.title || '', x = tr(s); if (x !== s) document.title = x; }, 500);
  }
  // Перевод пришёл, когда окно уже нарисовано: просим открытые окна обновиться
  function redraw() {
    var scene = window.SceneManager && SceneManager._scene, layer = scene && scene._windowLayer;
    ((layer && layer.children) || []).forEach(function (w) {
      if (!w || !w.visible || typeof w.refresh !== 'function') return;
      if ((typeof Window_Message === 'function' && w instanceof Window_Message) || (typeof Window_BattleLog === 'function' && w instanceof Window_BattleLog)) return;
      try { w.refresh(); } catch (e) {}
    });
  }
  wrap(Scene_Boot.prototype, 'start', function (old) {
    return function () { try { boot(); } catch (e) { console.error('OctopusBridge', e); } return old.apply(this, arguments); };
  });
  // Игра в архиве могла запуститься раньше нас: свой первый шаг она уже прошла
  if (window.__obWait && SceneManager._scene && (!(SceneManager._scene instanceof Scene_Boot) || SceneManager._scene._started)) try { boot(); } catch (e) { console.error('OctopusBridge', e); }

  // ── Последнее автосохранение в меню загрузки. Работает и без программы: копия лежит на диске ──
  // Файлы сохранений игры не трогаем: место в списке рисуем сами, а данные берём из ob_translation
  var autoAt = 0, autoLast = null;
  function autoDir() {
    if (typeof require !== 'function' || typeof process === 'undefined' || !process.mainModule) return null;
    var path = require('path'), here = path.dirname(process.mainModule.filename), fs = require('fs');
    // У MV страница игры лежит в папке www, у MZ прямо в корне
    var both = [here, path.dirname(here)].map(function (d) { return path.join(d, 'ob_translation', 'autosaves'); });
    return both.filter(function (d) { return fs.existsSync(d); })[0] || null;
  }
  // Список спрашивают каждый кадр, поэтому на диск смотрим не чаще раза в секунду
  function autoLatest(now) {
    if (!now && Date.now() - autoAt < 1000) return autoLast;
    autoAt = Date.now();
    try {
      var d = autoDir(), fs = d && require('fs');
      var n = d ? fs.readdirSync(d).filter(function (f) { return /^\d{13}\.save$/.test(f); }).sort().pop() : null;
      if (!n) autoLast = null;
      else if (!autoLast || autoLast.name !== n) {
        var all = fs.readFileSync(require('path').join(d, n), 'utf8'), cut = all.indexOf('\n');
        var about = JSON.parse(all.slice(0, cut));
        autoLast = { name: n, time: new Date(+n.slice(0, 13)), place: String(about.place || ''), data: all.slice(cut + 1) };
      }
    } catch (e) { autoLast = null; }
    return autoLast;
  }
  function own(ru, uk, en) { var t = LANG === 'ru' ? ru : LANG === 'uk' ? uk : tr(en); done[key(t)] = 1; return t; }
  function two(n) { return (n < 10 ? '0' : '') + n; }
  (function () {
    if (typeof Window_SavefileList !== 'function' || typeof Scene_Load !== 'function') return;
    var list = Window_SavefileList.prototype, load = Scene_Load.prototype;
    // Меню сохранений из плагина устроено иначе: туда не лезем, копия доступна из программы
    if (!/maxSavefiles/.test(list.maxItems) || !/isThisGameFile|savefileInfo/i.test(list.drawItem) || !/loadGame|executeLoad/.test(load.onSavefileOk)) return;
    function extra(w, i) { return w._mode === 'load' && i === w._obOwn && !!autoLatest(); }
    wrap(list, 'maxItems', function (old) {
      return function () { var n = this._obOwn = old.apply(this, arguments); return n + (this._mode === 'load' && autoLatest() ? 1 : 0); };
    });
    wrap(list, 'drawItem', function (old) {
      return function (i) {
        if (!extra(this, i)) return old.apply(this, arguments);
        var a = autoLatest(), t = a.time, r = this.itemRectWithPadding ? this.itemRectWithPadding(i) : this.itemRectForText(i), h = this.lineHeight();
        this.resetTextColor(); this.changePaintOpacity(true);
        this.drawText(own('Автосохранение', 'Автозбереження', 'Autosave'), r.x, r.y, r.width * 0.6);
        this.drawText(two(t.getDate()) + '.' + two(t.getMonth() + 1) + ' ' + two(t.getHours()) + ':' + two(t.getMinutes()), r.x, r.y, r.width, 'right');
        if (a.place && r.height >= h * 2) { done[key(a.place)] = 1; this.drawText(a.place, r.x, r.y + h, r.width); }
      };
    });
    wrap(load, 'onSavefileOk', function (old) {
      return function () {
        var w = this._listWindow, a = autoLatest();
        if (!w || !extra(w, w.index())) return old.apply(this, arguments);
        var ok = true;
        try { JsonEx.parse(a.data); } catch (e) { ok = false; }
        if (!ok) { SoundManager.playBuzzer(); w.activate(); return; }
        SoundManager.playLoad(); this.fadeOutAll();
        back(a.data);
      };
    });
    // Своих сохранений ещё нет, а копия есть: «Продолжить» не должно быть серым
    if (typeof Window_TitleCommand === 'function') wrap(Window_TitleCommand.prototype, 'isContinueEnabled', function (old) {
      return function () { return old.apply(this, arguments) || !!autoLatest(); };
    });
  })();
  // «Сохранено» в углу: только когда новая копия и правда появилась на диске
  function autoSaid(was) {
    var a = autoLatest(true);
    if (!a || a.name === was || !document.body || !document.createElement) return;
    var e = document.createElement('div');
    e.textContent = own('Сохранено', 'Збережено', 'Saved');
    e.style.cssText = 'position:fixed;right:16px;bottom:12px;z-index:9999;padding:4px 12px;border-radius:6px;background:rgba(0,0,0,.6);color:#fff;font:16px sans-serif;pointer-events:none';
    document.body.appendChild(e);
    setTimeout(function () { if (e.parentNode) e.parentNode.removeChild(e); }, 2000);
  }

  if (!LINK) return;

  // ── Читы: только когда игру запустила программа ──
  window.__octopus = { state: snapshot, run: run, poll: poll };
  wrap(SceneManager, 'updateScene', function (old) {
    return function () {
      old.call(this);
      for (var i = 1; i < (autoNow() ? 8 : speed) && !this.isSceneChanging(); i++) {
        // Иначе одно нажатие сработает столько раз, во сколько ускорена игра
        if (this.updateInputData) this.updateInputData();
        old.call(this);
      }
    };
  });
  // Включаемые режимы. Пока режим выключен, игра считает всё сама.
  var on = { god: false, mighty: false, freeskills: false, peace: false, instant: false, skip: false, anywhere: false, background: false, crit: false, drops: false, statue: false, timer: false, clicktp: false, autobattle: false, exp: 1, gold: 1, run: 0 };
  function actor(b) { return !!(b && b.isActor && b.isActor()); }
  if (typeof Game_Battler === 'function') {
    wrap(Game_Battler.prototype, 'gainHp', function (old) {
      return function (v) {
        if (v < 0 && on.god && actor(this)) v = 0;
        if (v < 0 && on.mighty && !actor(this)) v = -this.hp;
        return old.call(this, v);
      };
    });
  }
  // ── Автобой: выбирать действия за героя движок умеет сам, просим его делать это за весь отряд ──
  // Разговоры и сцены посреди боя идут как обычно: их человек хочет прочитать
  function autoNow() {
    return on.autobattle && typeof Scene_Battle === 'function' && SceneManager._scene instanceof Scene_Battle && !(window.$gameTroop && $gameTroop.isEventRunning());
  }
  // Ход начинается без выбора команд: закрываем окна, которые его ждали
  function startTurn() {
    var s = SceneManager._scene;
    BattleManager.startTurn();
    if (!s) return;
    ['_skillWindow', '_itemWindow', '_actorWindow', '_enemyWindow'].forEach(function (n) { if (s[n] && s[n].active) { s[n].deactivate(); s[n].hide(); } });
    if (s.endCommandSelection) s.endCommandSelection();
  }
  // Включили посреди выбора команд. В бою по шкале времени MZ справится без нас
  function autoStart() {
    if (!autoNow() || BattleManager._phase !== 'input' || BattleManager.isTpb && BattleManager.isTpb()) return;
    $gameParty.makeActions();
    startTurn();
  }
  if (typeof Window_BattleLog === 'function') wrap(Window_BattleLog.prototype, 'isFastForward', function (old) { return function () { return autoNow() || old.call(this); }; });
  wrap(Game_Actor.prototype, 'makeAutoBattleActions', function (old) {
    return function () {
      old.apply(this, arguments);
      // Ничего полезного не нашлось: движок пропустил бы ход, и бой мог не кончиться
      if (on.autobattle) for (var i = 0; i < this.numActions(); i++) { var a = this.action(i); if (a && !a.item()) a.setAttack(); }
    };
  });
  if (typeof Game_BattlerBase === 'function') {
    wrap(Game_BattlerBase.prototype, 'isAutoBattle', function (old) {
      return function () { return on.autobattle && actor(this) || old.apply(this, arguments); };
    });
    wrap(Game_BattlerBase.prototype, 'paySkillCost', function (old) {
      return function () { if (!(on.freeskills && actor(this))) return old.apply(this, arguments); };
    });
    wrap(Game_BattlerBase.prototype, 'canPaySkillCost', function (old) {
      return function () { return (on.freeskills && actor(this)) || old.apply(this, arguments); };
    });
  }
  if (typeof Game_Action === 'function') {
    ['itemCri', 'itemHit', 'itemEva'].forEach(function (n) {
      wrap(Game_Action.prototype, n, function (old) {
        return function () { return on.crit && actor(this.subject()) ? (n === 'itemEva' ? 0 : 1) : old.apply(this, arguments); };
      });
    });
  }
  if (typeof Game_Troop === 'function') wrap(Game_Troop.prototype, 'goldTotal', function (old) { return function () { return old.call(this) * on.gold; }; });
  if (typeof Game_Enemy === 'function') wrap(Game_Enemy.prototype, 'dropItemRate', function (old) { return function () { return on.drops ? 1e9 : old.call(this); }; });
  if (typeof Game_Timer === 'function') wrap(Game_Timer.prototype, 'update', function (old) { return function () { if (!on.timer) return old.apply(this, arguments); }; });
  if (typeof Game_Event === 'function') wrap(Game_Event.prototype, 'updateSelfMovement', function (old) { return function () { if (!on.statue) return old.call(this); }; });
  wrap(Scene_Map.prototype, 'processMapTouch', function (old) {
    return function () {
      if (on.clicktp && TouchInput.isTriggered() && Input.isPressed('control')) $gamePlayer.locate($gameMap.canvasToMapX(TouchInput.x), $gameMap.canvasToMapY(TouchInput.y));
      else old.call(this);
    };
  });
  wrap(Game_Actor.prototype, 'finalExpRate', function (old) { return function () { return old.call(this) * on.exp; }; });
  wrap(Game_Player.prototype, 'canEncounter', function (old) { return function () { return !on.peace && old.call(this); }; });
  if (typeof Game_CharacterBase === 'function') {
    wrap(Game_CharacterBase.prototype, 'realMoveSpeed', function (old) {
      return function () { return old.call(this) + (this === window.$gamePlayer ? on.run : 0); };
    });
  }
  // MZ замирает, когда окно не в фокусе. В MV такой проверки нет.
  wrap(SceneManager, 'isGameActive', function (old) { return function () { return on.background || old.call(this); }; });
  if (typeof Game_System === 'function') {
    ['isSaveEnabled', 'isMenuEnabled', 'isFormationEnabled'].forEach(function (n) {
      wrap(Game_System.prototype, n, function (old) { return function () { return on.anywhere || old.call(this); }; });
    });
  }
  if (typeof Window_Message === 'function') {
    wrap(Window_Message.prototype, 'isTriggered', function (old) { return function () { return on.skip || autoNow() || old.call(this); }; });
    wrap(Window_Message.prototype, 'updateShowFast', function (old) {
      return function () { old.call(this); if (on.instant) this._showFast = true; };
    });
  }
  wrap(Game_Player.prototype, 'isThrough', function (old) { return function () { return noclip || old.call(this); }; });

  function bags() { return [['i', window.$dataItems], ['w', window.$dataWeapons], ['a', window.$dataArmors]]; }
  function item(id) {
    var t = { i: window.$dataItems, w: window.$dataWeapons, a: window.$dataArmors }[id.charAt(0)];
    return t && t[+id.slice(1)];
  }
  // Названия переменных и предметов показываем переведёнными
  function nm(s, i) { var t = s && find(s); return t || s || ''; }
  // Свои экраны игры: галереи, журналы, магазины из плагинов
  function screens() {
    if (typeof Scene_MenuBase !== 'function') return [];
    var own = /^Scene_(Menu|MenuBase|ItemBase|Item|Skill|Equip|Status|Options|File|Save|Load|GameEnd|Shop|Name|Debug)$/;
    return Object.keys(window).filter(function (n) {
      return /^Scene_/.test(n) && !own.test(n) && typeof window[n] === 'function' && window[n].prototype instanceof Scene_MenuBase;
    });
  }
  var watch = [], look = 0;
  function get(id) {
    var n = +id.slice(1), x;
    if (id === 'gold') return $gameParty.gold();
    if (id.charAt(0) === 'v') return $gameVariables.value(n);
    if (id.charAt(0) === 's') return !!$gameSwitches.value(n);
    if (id.charAt(0) === 'p') return $gameParty.members().some(function (a) { return a.actorId() === n; });
    return (x = item(id)) ? $gameParty.numItems(x) : 0;
  }
  function onMap() { return SceneManager._scene instanceof Scene_Map && !SceneManager.isSceneChanging() && !$gameParty.inBattle(); }
  function snapshot(w) {
    if (!window.$gameParty || !window.$gameVariables) return { ready: false };
    var r = { ready: true };
    function held(id) { return id in frozen; }
    if (w === 'vars') r.vars = $dataSystem.variables.map(function (n, i) {
      var v = $gameVariables.value(i);
      return i && (n || v) && (typeof v === 'number' || typeof v === 'string') ? { id: 'v' + i, name: nm(n), value: v, frozen: held('v' + i) } : null;
    }).filter(Boolean);
    if (w === 'flags') r.flags = $dataSystem.switches.map(function (n, i) {
      return i && (n || $gameSwitches.value(i)) ? { id: 's' + i, name: nm(n), value: !!$gameSwitches.value(i), frozen: held('s' + i) } : null;
    }).filter(Boolean);
    if (w === 'main') r.main = { gold: $gameParty.gold(), goldFrozen: held('gold'), speed: speed, noclip: noclip, on: on, battle: $gameParty.inBattle(),
      map: onMap(), focus: typeof SceneManager.isGameActive === 'function', screens: screens() };
    if (w === 'items') {
      r.items = [];
      bags().forEach(function (b) {
        (b[1] || []).forEach(function (x) { if (x && x.name) r.items.push({ id: b[0] + x.id, name: nm(x.name), about: nm(x.description), price: x.price || 0, value: $gameParty.numItems(x), frozen: held(b[0] + x.id) }); });
      });
    }
    if (w === 'party') {
      r.party = $gameParty.members().map(function (a) {
        return { id: a.actorId(), name: a.name(), level: a.level, hp: a.hp, mhp: a.mhp, mp: a.mp, mmp: a.mmp, tp: a.tp, cls: a._classId, params: [0, 1, 2, 3, 4, 5, 6, 7].map(function (p) { return a.param(p); }),
          skills: (a._skills || []).slice(), states: (a._states || []).slice(), slots: a.equipSlots ? a.equipSlots() : [],
          equips: a.equips ? a.equips().map(function (e, i) { return e ? (window.$dataWeapons && $dataWeapons[e.id] === e ? 'w' : 'a') + e.id : ''; }) : [] };
      });
      r.others = $dataActors.filter(function (a) { return a && a.name && $gameParty.members().every(function (b) { return b.actorId() !== a.id; }); })
        .map(function (a) { return [a.id, nm(a.name)]; });
    }
    if ((w === 'map' || w === 'events') && window.$gameMap && $gameMap.mapId()) {
      var id = $gameMap.mapId(), at = (look || id) + ',', self = ($gameSelfSwitches && $gameSelfSwitches._data) || {};
      r.live = { id: id, x: $gamePlayer.x, y: $gamePlayer.y, dir: $gamePlayer._direction, sprite: [$gamePlayer._characterName, $gamePlayer._characterIndex], on: onMap(),
        busy: !!($gameMap._interpreter && $gameMap._interpreter.isRunning()),
        events: $gameMap.events().map(function (e) { return [e.eventId(), e.x, e.y, e._pageIndex, e._erased ? 1 : 0]; }),
        self: Object.keys(self).filter(function (k) { return self[k] && k.indexOf(at) === 0; }).map(function (k) { return k.slice(at.length); }) };
      r.watch = {};
      watch.forEach(function (k) { r.watch[k] = get(k); });
    }
    return r;
  }
  function put(id, v) {
    if (id === 'gold') $gameParty._gold = Math.max(0, Math.min(+v || 0, $gameParty.maxGold()));
    // Повторная запись того же значения заставила бы игру пересчитывать карту
    else if (id.charAt(0) === 'v') { if ($gameVariables.value(+id.slice(1)) !== v) $gameVariables.setValue(+id.slice(1), v); }
    else if (id.charAt(0) === 's') { if (!!$gameSwitches.value(+id.slice(1)) !== !!v) $gameSwitches.setValue(+id.slice(1), !!v); }
    else { var x = item(id); if (x && $gameParty.numItems(x) !== (v | 0)) $gameParty.gainItem(x, (v | 0) - $gameParty.numItems(x)); }
  }
  function run(c) {
    var x;
    if (c.op === 'speed') speed = Math.max(1, Math.min(8, c.value | 0));
    else if (c.op === 'noclip') noclip = !!c.value;
    else if (c.op === 'auto') auto = !!c.value;
    else if (c.op === 'tell') tell();
    if (!window.$gameParty) return;
    if (c.op === 'back') return back(c.data);
    if (c.op === 'set' || c.op === 'item') { put(c.id, c.value); if (c.id in frozen) frozen[c.id] = c.value; }
    else if (c.op === 'freeze') { if (c.on) frozen[c.id] = c.value; else delete frozen[c.id]; }
    else if (c.op === 'watch') watch = c.ids;
    else if (c.op === 'look') look = c.map | 0;
    else if (c.op === 'heal') $gameParty.members().forEach(function (a) { if (!c.id || a.actorId() === c.id) a.recoverAll(); });
    else if (c.op === 'clean') $gameParty.members().forEach(function (a) { a.clearStates(); a.refresh(); });
    else if (c.op === 'mode') { if (c.id in on) on[c.id] = c.value; if (c.id === 'autobattle') autoStart(); }
    else if (c.op === 'all') { var g = c.id; bags().forEach(function (b) { if (b[0] === g) (b[1] || []).forEach(function (o) { if (o && o.name) $gameParty.gainItem(o, (c.value | 0) - $gameParty.numItems(o)); }); }); }
    else if (c.op === 'join') $gameParty.addActor(c.id);
    else if (c.op === 'leave') { if ($gameParty.members().length > 1) $gameParty.removeActor(c.id); }
    else if (c.op === 'self') $gameSelfSwitches.setValue([c.map, c.event, c.id], !!c.value);
    else if (who[c.op]) { if ((x = $gameActors.actor(c.id))) who[c.op](x, c); }
    else if ($gameParty.inBattle()) battle(c.op);
    // Остальное безопасно только на карте: в меню и на заставке игра упадёт
    else if (!onMap()) return;
    else if (place[c.op]) place[c.op](c);
  }
  // ── Весь текст игры. Нужен, когда файлы снаружи не читаются: сама игра их открывать умеет ──
  var told = [], telling = false, NAME = '$obTold';
  function tell() {
    if (telling) return;
    telling = true;
    var been = Object.create(null), maps = null, src = '', since = 0, failed = false;
    function say(s, by) {
      if (typeof s !== 'string') return;
      s = key(s);
      if (!letter.test(s) || been[s]) return;
      been[s] = 1;
      told.push([s, typeof by === 'string' ? by : '']);
    }
    function commands(list) {
      list = list || [];
      for (var i = 0, by = ''; i < list.length; i++) {
        var c = list[i], p = c.parameters || [];
        if (c.code === 401 || c.code === 405) {
          var lines = [p[0]];
          while (list[i + 1] && list[i + 1].code === c.code) lines.push(list[++i].parameters[0]);
          say(lines.join('\n'), by);
          continue;
        }
        by = '';
        if (c.code === 101) { by = p[4]; say(by); }
        else if (c.code === 102) (p[0] || []).forEach(function (s) { say(s); });
        else if (c.code === 320 || c.code === 324 || c.code === 325) say(p[1]);
      }
    }
    function pad(n) { n = String(n); while (n.length < 3) n = '0' + n; return n; }
    function pages(o) { ((o && o.pages) || []).forEach(function (p) { commands(p.list); }); }
    // Игра падает, если файл не открылся. Нашу неудачу она видеть не должна
    if (typeof DataManager.checkError === 'function') wrap(DataManager, 'checkError', function (old) {
      return function () {
        if (src) {
          if (this._errorUrl && this._errorUrl.indexOf(src) >= 0) { this._errorUrl = null; failed = true; }
          if (Array.isArray(this._errors)) {
            var rest = this._errors.filter(function (e) { return e.name !== NAME; });
            if (rest.length < this._errors.length) { this._errors = rest; failed = true; }
          }
        }
        return old.apply(this, arguments);
      };
    });
    function step() {
      if (!booted) return;
      if (!maps) {
        // В таблицах уже наш перевод, а оригинал запомнен в fields
        fields.forEach(function (x) { say(x[2]); });
        (window.$dataActors || []).forEach(function (a) { if (a) { say(a.name); say(a.nickname); say(a.profile); } });
        (window.$dataCommonEvents || []).forEach(function (e) { if (e) commands(e.list); });
        (window.$dataTroops || []).forEach(pages);
        maps = (window.$dataMapInfos || []).filter(function (m) { return m; }).map(function (m) { return m.id; });
      }
      if (src) {
        var m = window[NAME];
        if (!m && !failed && Date.now() - since < 5000) return;
        if (m) { say(m.displayName); (m.events || []).forEach(pages); }
        window[NAME] = null;
        src = '';
        return;
      }
      if (!maps.length) { clearInterval(timer); return; }
      src = 'Map' + pad(maps.shift()) + '.json';
      since = Date.now();
      failed = false;
      window[NAME] = null;
      // Этот загрузчик при ошибке перечитывает карту, на которой стоит герой
      var own = DataManager._mapLoader;
      DataManager._mapLoader = null;
      try { DataManager.loadDataFile(NAME, src); } catch (e) { failed = true; }
      DataManager._mapLoader = own;
    }
    // Одна карта за раз: игра в это время идёт
    var timer = setInterval(function () { try { step(); } catch (e) { src = ''; } }, 60);
  }
  // ── Автосохранения: копии уходят программе, места игрока в игре не занимают ──
  var auto = false, copy = null, copyAt = 0, copyMap = 0, copySteps = -1;
  function steps() { return $gameParty.steps ? $gameParty.steps() : 0; }
  function keep() {
    copyAt = Date.now(); copyMap = $gameMap.mapId(); copySteps = steps();
    var n = $gameSystem._saveCount;
    try {
      $gameSystem.onBeforeSave();
      var data = JsonEx.stringify(DataManager.makeSaveContents());
      // Мост больше не примет, а повторять отправку без конца нельзя
      copy = data.length > 1e7 ? { failed: true } : { data: data, map: copyMap, place: tr($gameMap.displayName(), true) || nm((($dataMapInfos || [])[copyMap] || {}).name), gold: $gameParty.gold(), level: ($gameParty.members()[0] || {}).level || 0 };
    } catch (e) { copy = { failed: true }; }
    // Число сохранений игра показывает игроку: наши копии в него не входят
    $gameSystem._saveCount = n;
  }
  setInterval(function () {
    if (!auto || copy || !window.$gameParty || !window.$gameMap || !$gameMap.mapId()) return;
    var t = Date.now() - copyAt;
    // Герой должен ходить сам: копия зависшей сцены никому не нужна
    if (!onMap() || !$gamePlayer.canMove() || steps() === copySteps) return;
    if (t > 300000 || t > 60000 && $gameMap.mapId() !== copyMap) keep();
  }, 1000);
  function back(text) {
    var data;
    try { data = JsonEx.parse(text); } catch (e) { return; }
    // Прежняя карта рисуется ещё несколько кадров и с чужими данными упала бы: меняем их в пустой сцене
    function Back() { this.initialize.apply(this, arguments); }
    Back.prototype = Object.create(Scene_Base.prototype);
    Back.prototype.constructor = Back;
    Back.prototype.start = function () {
      Scene_Base.prototype.start.call(this);
      DataManager.createGameObjects();
      DataManager.extractSaveContents(data);
      // Игру обновили: движок в этом случае перечитывает карту, делаем то же
      if ($gameSystem.versionId() !== $dataSystem.versionId) {
        $gamePlayer.reserveTransfer($gameMap.mapId(), $gamePlayer.x, $gamePlayer.y);
        $gamePlayer.requestMapReload();
      }
      $gameSystem.onAfterLoad();
      copyAt = Date.now(); copyMap = $gameMap.mapId(); copySteps = steps();
      SceneManager.goto(Scene_Map);
    };
    SceneManager.clearStack();
    SceneManager.goto(Back);
  }

  // Один герой отряда
  var who = {
    level: function (a, c) { a.changeLevel(Math.max(1, Math.min(c.value | 0, a.maxLevel())), false); },
    param: function (a, c) { a.addParam(c.param | 0, (c.value | 0) - a.param(c.param | 0)); },
    hp: function (a, c) { a.setHp(c.value | 0); },
    mp: function (a, c) { a.setMp(c.value | 0); },
    tp: function (a, c) { a.setTp(c.value | 0); },
    skills: function (a) { a.currentClass().learnings.forEach(function (l) { a.learnSkill(l.skillId); }); },
    skill: function (a, c) { if (c.value) a.learnSkill(c.skill); else a.forgetSkill(c.skill); },
    state: function (a, c) { if (c.value) a.addState(c.state); else a.removeState(c.state); },
    cls: function (a, c) { if ($dataClasses[c.value]) a.changeClass(c.value | 0, true); },
    equip: function (a, c) { a.forceChangeEquip(c.slot | 0, c.item ? item(c.item) : null); a.refresh(); }
  };
  // Мир: только когда герой стоит на карте
  var place = {
    common: function (c) { $gameTemp.reserveCommonEvent(c.id); },
    teleport: function (c) { $gamePlayer.reserveTransfer(c.map || $gameMap.mapId(), c.x, c.y, 2, 0); },
    // Перечитать карту с диска: так игра увидит правку событий
    reload: function () { if ($gamePlayer.requestMapReload) $gamePlayer.requestMapReload(); $gamePlayer.reserveTransfer($gameMap.mapId(), $gamePlayer.x, $gamePlayer.y, $gamePlayer._direction, 2); },
    // Команды присылает программа, поэтому сцену можно запустить с любой карты
    list: function (c) { var i = $gameMap._interpreter; if (!i.isRunning()) i.setup(c.list, c.event || 0); },
    locate: function (c) { var e = $gameMap.event(c.id); if (e) e.locate(c.x, c.y); },
    erase: function (c) { var e = $gameMap.event(c.id); if (e) e.erase(); },
    commons: function (c) { $dataCommonEvents[c.id] = c.event; },
    title: function () { SceneManager.goto(Scene_Title); },
    keep: keep,
    scene: function (c) {
      var S = window[c.id];
      if (typeof S !== 'function' || !(S.prototype instanceof Scene_Base)) return;
      if (c.id === 'Scene_Skill' || c.id === 'Scene_Equip' || c.id === 'Scene_Status') $gameParty.setMenuActor($gameParty.members()[0]);
      SceneManager.push(S);
      if (c.id === 'Scene_Name') SceneManager.prepareNextScene(c.actor || $gameParty.members()[0].actorId(), 12);
      if (c.id === 'Scene_Shop') {
        var goods = [];
        bags().forEach(function (b, k) { (b[1] || []).forEach(function (o) { if (o && o.name) goods.push([k, o.id, 1, 0]); }); });
        SceneManager.prepareNextScene(goods, false);
      }
    }
  };
  function battle(op) {
    if (op === 'escape') return BattleManager.processAbort();
    if (op !== 'win') return;
    $gameTroop.aliveMembers().forEach(function (e) { e.addNewState(e.deathStateId()); e.performCollapse && e.performCollapse(); });
    // Во время выбора команд игра победу не проверяет: начинаем ход, и она её увидит
    if (BattleManager._phase === 'input') startTurn();
  }
  setInterval(function () { if (window.$gameParty) for (var k in frozen) try { put(k, frozen[k]); } catch (e) {} }, 100);

  // Незнакомую реплику не показываем сразу: перевод обычно приходит за секунду.
  // Дважды не дождались: больше не задерживаем, пока переводчик не оживёт.
  var hold = null, holdAt = 0, late = 0, timer = 0, sent = false;
  function known(s) {
    return !letter.test(s) || !!done[key(s)] || find(s) !== null || parts(s) !== null || (LANG === 'ru' && /[а-яё]/i.test(s));
  }
  if (typeof Window_Message === 'function') {
    wrap(Window_Message.prototype, 'updateWait', function (old) {
      return function () {
        if (old.call(this)) return true;
        if (this._textState || late > 1 || fails || !size || !this.canStart || !this.canStart()) return false;
        var s = rawText.call($gameMessage);
        if (known(s)) { hold = null; return false; }
        if (hold !== s) { hold = s; holdAt = Date.now(); miss(s); if (!sent) { clearTimeout(timer); poll(); } }
        if (Date.now() - holdAt < 2500) return true;
        // Время вышло: эту реплику показываем как есть
        if (holdAt) { holdAt = 0; late++; }
        return false;
      };
    });
  }

  var fails = 0, last = '';
  function poll() {
    sent = true;
    var body = { rev: rev }, batch = missed.splice(0, 300);
    if (batch.length) body.missed = batch;
    var part = told.splice(0, 1000);
    if (part.length) body.told = part;
    var mine = copy, was = mine && (autoLatest(true) || {}).name;
    if (mine) body.copy = mine;
    // Большой список шлём, только когда в нём что-то изменилось
    if (want) try {
      var state = snapshot(want), text = want + JSON.stringify(state);
      if (text !== last) { body.state = state; last = text; }
    } catch (e) {}
    var x = new XMLHttpRequest();
    x.open('POST', LINK);
    x.timeout = 8000;
    x.onload = function () {
      try {
        var r = JSON.parse(x.responseText);
        fails = 0; rev = r.rev; want = r.want;
        if (copy === mine) copy = null;
        if (mine && !mine.failed) try { autoSaid(was); } catch (e) {}
        r.tr.forEach(function (p) { learn(p[0], p[1]); });
        if (r.tr.length) late = 0;
        if (r.tr.length && booted) { apply(); redraw(); }
        r.cmds.forEach(function (c) { try { run(c); } catch (e) { console.error('OctopusBridge', e); } });
      } catch (e) { fails++; }
      sent = false;
      timer = setTimeout(poll, hold !== null && holdAt ? 80 : 300);
    };
    x.onerror = x.ontimeout = function () { missed = batch.concat(missed); told = part.concat(told); last = ''; fails++; sent = false; timer = setTimeout(poll, fails > 10 ? 5000 : 500); };
    x.send(JSON.stringify(body));
  }
  poll();
})();
