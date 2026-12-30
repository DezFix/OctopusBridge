// OctopusBridge: окно для игр QSP. Игру ведёт официальный движок, здесь только показ,
// звук, сохранения и читы. Перевод и связь с программой делает twine.js.
const LANG = (window.obGame ||= {}).lang || 'en';
const say = (ru, en) => LANG === 'ru' ? ru : en;
const $ = s => document.querySelector(s);
const MAIN = 1, STATS = 2, ACTS = 4, OBJS = 8, INPUT = 16;

/** Строка для кода QSP. Знаки << внутри строки движок принял бы за вставку. */
export const text = s => `'${String(s).replace(/'/g, "''").replace(/<</g, "<'+'<")}'`;
/** Цвета QSP записаны наоборот: синий, зелёный, красный. */
export const color = n => '#' + [n & 255, n >> 8 & 255, n >> 16 & 255].map(x => x.toString(16).padStart(2, '0')).join('');
export const file = p => String(p).replace(/\\/g, '/').replace(/^(\.?\/)+/, '');
const url = p => '/' + file(p).split('/').map(encodeURIComponent).join('/');
const pack = b => { const a = new Uint8Array(b); let s = ''; for (let i = 0; i < a.length; i += 32768) s += String.fromCharCode(...a.subarray(i, i + 32768)); return btoa(s); };
const unpack = s => Uint8Array.from(atob(s), c => c.charCodeAt(0)).buffer;

/** Значения игры: движок отдаёт их только по имени, поэтому имена приходят из файла. */
export function rows(api, names) {
  const out = [], size = n => { try { return api.readVariableSize(n); } catch { return 0; } };
  // Одиночные значения вперёд: в большой игре длинные списки заняли бы всё место
  const all = names.map(n => [n, size(n)]).filter(x => x[1]);
  for (const [name, n] of [...all.filter(x => x[1] === 1), ...all.filter(x => x[1] > 1)]) {
    for (let i = 0; i < Math.min(n, 100) && out.length < 5000; i++) {
      const { value, key } = api.readVariableItem(name, i);
      if (typeof value !== 'number' && typeof value !== 'string' || value.length > 200) continue;
      const by = typeof key === 'string' ? key : i, type = typeof value === 'string' ? '$' : '';
      out.push({ id: JSON.stringify([name, by]), name: type + name.replace(/__ob$/, '') + (by === 0 && n === 1 ? '' : typeof by === 'string' ? `['${by}']` : `[${by}]`), value });
    }
  }
  return out;
}
/** Команда, которая меняет значение и не меняет его тип. */
export function assign(id, v) {
  const [name, by] = JSON.parse(id), at = typeof by === 'string' ? text(by) : by;
  return typeof v === 'string' ? `$${name}[${at}] = ${text(v)}` : `${name}[${at}] = ${Math.trunc(v)}`;
}

// ── Расположение окошек: столбцы слева направо, в каждом окошки сверху вниз ──
export const PANES = ['main', 'acts', 'view', 'stats', 'objs'];
export const usual = () => [{ size: 70, panes: [['main', 65], ['acts', 35]] }, { size: 30, panes: [['view', 40], ['stats', 30], ['objs', 30]] }];
/** Сохранённое расположение годится, только если каждое окошко в нём ровно одно. */
export function layout(s) {
  try {
    const l = JSON.parse(s), size = x => Number.isFinite(x) && x > 0;
    const all = l.flatMap(c => size(c.size) && c.panes.every(p => size(p[1])) ? c.panes.map(p => p[0]) : [null]);
    if (all.length === PANES.length && PANES.every(p => all.includes(p))) return l;
  } catch {}
  return usual();
}
/** Поставить окошко рядом с другим: место оно делит с соседом пополам. */
export function move(l, name, to, side) {
  if (name === to) return l;
  l = l.map(c => ({ ...c, panes: c.panes.filter(p => p[0] !== name) })).filter(c => c.panes.length);
  const c = l.find(c => c.panes.some(p => p[0] === to)), i = c.panes.findIndex(p => p[0] === to);
  if (side === 'left' || side === 'right') {
    c.size /= 2;
    l.splice(l.indexOf(c) + (side === 'right'), 0, { size: c.size, panes: [[name, 100]] });
  } else {
    const half = c.panes[i][1] / 2;
    c.panes[i] = [to, half];
    c.panes.splice(i + (side === 'bottom'), 0, [name, half]);
  }
  return l;
}
function desk() {
  const box = $('#desk'), found = Object.fromEntries(PANES.map(n => [n, box.querySelector(`[data-pane="${n}"]`)])), pane = n => found[n], hidden = new Set(['view']);
  const names = { main: say('Текст', 'Text'), acts: say('Действия', 'Actions'), view: say('Картинка', 'Picture'), stats: say('Состояние', 'Status'), objs: say('Предметы', 'Items') };
  let now = layout(localStorage.getItem('view'));
  const keep = () => { try { localStorage.setItem('view', JSON.stringify(now)); } catch {} };
  /** Граница между соседями a и b. Меняем только их доли, остальные стоят на месте. */
  function gap(wide, a, b, get, put) {
    const g = document.createElement('div');
    g.className = 'gap';
    g.onpointerdown = e => {
      const at = wide ? 'clientX' : 'clientY', px = x => x.getBoundingClientRect()[wide ? 'width' : 'height'];
      const from = e[at], left = px(a), sum = left + px(b), share = get(0) + get(1);
      g.setPointerCapture(e.pointerId);
      g.classList.add('on');
      g.onpointermove = m => {
        const x = Math.min(Math.max(left + m[at] - from, Math.min(60, sum / 2)), sum - Math.min(60, sum / 2)) / sum * share;
        put(0, x); put(1, share - x);
        flex(a, x); flex(b, share - x);
      };
      g.onlostpointercapture = () => { g.onpointermove = null; g.classList.remove('on'); keep(); };
    };
    return g;
  }
  // Если сумма долей меньше единицы, браузер оставит пустое место, поэтому берём их с запасом
  const flex = (x, n) => { x.style.flex = `${n * 1000} 1 0`; return x; };
  function draw() {
    const all = PANES.map(pane), was = all.map(p => p.lastElementChild.scrollTop), cols = [];
    for (const c of now) {
      const shown = c.panes.filter(p => !hidden.has(p[0]));
      if (!shown.length) continue;
      const col = flex(document.createElement('div'), c.size);
      col.className = 'col';
      shown.forEach((p, i) => {
        if (i) { const q = [shown[i - 1], p]; col.append(gap(false, pane(q[0][0]), pane(p[0]), k => q[k][1], (k, v) => { q[k][1] = v; })); }
        col.append(flex(all[PANES.indexOf(p[0])], p[1]));
      });
      if (cols.length) { const q = [cols.at(-1), { col, c }]; cols.push({ gap: gap(true, q[0].col, col, k => q[k].c.size, (k, v) => { q[k].c.size = v; }) }); }
      cols.push({ col, c });
    }
    // Спрятанные окошки остаются в документе: движок пишет в них и дальше
    all.forEach((p, i) => { p.hidden = hidden.has(PANES[i]); if (p.hidden) box.after(p); });
    box.replaceChildren(...cols.map(x => x.col || x.gap));
    all.forEach((p, i) => { p.lastElementChild.scrollTop = was[i]; });
  }
  const mark = document.createElement('div');
  for (const n of PANES) {
    const p = pane(n), g = p.firstElementChild;
    g.textContent = names[n];
    g.onpointerdown = e => {
      let to = null, side = '';
      e.preventDefault();
      g.setPointerCapture(e.pointerId);
      p.classList.add('held');
      g.onpointermove = m => {
        const t = document.elementFromPoint(m.clientX, m.clientY)?.closest('.pane');
        mark.remove();
        to = t && t !== p ? t.dataset.pane : null;
        if (!to) return;
        // Ближайший край окошка под мышью и есть место, куда встанет перетаскиваемое
        const r = t.getBoundingClientRect(), x = (m.clientX - r.left) / r.width, y = (m.clientY - r.top) / r.height;
        side = Object.entries({ left: x, right: 1 - x, top: y, bottom: 1 - y }).sort((a, b) => a[1] - b[1])[0][0];
        mark.className = 'drop ' + side;
        t.prepend(mark);
      };
      const end = ok => { g.onpointermove = g.onpointerup = g.onlostpointercapture = null; mark.remove(); p.classList.remove('held'); if (ok && to) { now = move(now, n, to, side); keep(); draw(); } };
      g.onpointerup = () => end(true);
      g.onlostpointercapture = () => end(false);
    };
  }
  draw();
  return {
    show(n, on) { if (on !== hidden.has(n)) return; on ? hidden.delete(n) : hidden.add(n); draw(); },
    edit(on) { box.classList.toggle('moving', on); $('#reset').hidden = !on; },
    reset() { now = usual(); localStorage.removeItem('view'); draw(); }
  };
}

export async function start(open, names, wasm) {
  const ask = $('#ask'), panes = desk(), shut = { acts: false, input: false }, sounds = new Map();
  let api, busy = false, timer = 0, errors = 0, html = false, drawn = false, acts = [], objs = [], main = '', stats = '';
  api = await open(wasm);
  const read = n => { try { return api.readVariable(n); } catch { return undefined; } };
  const note = s => { $('#note').textContent = s; };

  // Движок делает одно дело за раз. Короткое дело нажатие переждёт, в долгой паузе игры пропадёт
  async function act(f) {
    for (let n = 0; busy && n < 20; n++) await new Promise(r => setTimeout(r, 20));
    if (busy) return false;
    busy = true;
    try { await f(); } catch (e) { fail(e.message); } finally { busy = false; look(); }
    return true;
  }
  function fail(s) { errors++; note(say(`Ошибка в игре: ${s}`, `Error in the game: ${s}`)); }

  /** Разметка игры без всего, что могло бы запустить код или увести со страницы. */
  function put(box, s) {
    const lines = s.replace(/\r\n?/g, '\n');
    if (!html) return box.replaceChildren(...lines.split('\n').flatMap((x, i) => i ? [document.createElement('br'), x] : [x]));
    const page = new DOMParser().parseFromString(lines.replace(/\n(?![^<>]*>)/g, '<br>'), 'text/html');
    page.querySelectorAll('script,iframe,object,embed,meta,base,link,form').forEach(x => x.remove());
    box.replaceChildren(...page.body.childNodes);
  }
  function list(box, items, press) {
    box.replaceChildren(...items.map((x, i) => {
      const b = document.createElement('button');
      put(b, x.title || x.name);
      if (x.image) { const p = document.createElement('img'); p.src = url(x.image); p.alt = ''; b.prepend(p); }
      b.onclick = () => press(i);
      return b;
    }));
  }
  const drawMain = fresh => { put($('#main'), main); $('#main').scrollTop = fresh ? 0 : 1e9; };
  const drawActs = () => list($('#acts'), acts, i => { const l = acts; act(async () => { if (l !== acts) return; await api.selectAction(i); await api.execSelectedAction(); }); });
  const drawObjs = () => { list($('#objs'), objs, i => { const l = objs; act(() => l === objs && api.selectObject(i)); }); };
  /** Цвета, шрифт и разметку игра задаёт обычными переменными. */
  function look() {
    const now = !!read('usehtml');
    if (now !== drawn) { html = drawn = now; drawMain(true); put($('#stats'), stats); drawActs(); drawObjs(); }
    const css = document.documentElement.style, set = (k, v) => v ? css.setProperty(k, v) : css.removeProperty(k);
    // Автор часто задаёт один фон. Тогда текст и ссылки подбираем такие, чтобы их было видно
    const shade = n => { const v = read(n); return typeof v === 'number' && v ? color(v) : ''; }, paper = shade('bcolor');
    const dark = paper && [1, 3, 5].reduce((s, i, n) => s + parseInt(paper.slice(i, i + 2), 16) * [.3, .59, .11][n], 0) < 128;
    set('--back', paper);
    // Полосы прокрутки в цвет страницы
    css.colorScheme = dark ? 'dark' : 'light';
    set('--text', shade('fcolor') || (dark ? '#ececec' : ''));
    set('--link', shade('lcolor') || (dark ? '#8ab8ff' : ''));
    const size = read('fsize'), font = read('$fname'), back = read('$backimage');
    set('--size', size > 5 && size < 73 ? Math.round(size * 4 / 3) + 'px' : '');
    set('--font', font ? `"${String(font).replace(/["\\;{}]/g, '')}",sans-serif` : '');
    document.body.style.backgroundImage = back ? `url("${url(back)}")` : '';
  }
  /** Окошко поверх игры. buttons: пары «надпись, ответ». Надписи игры переводятся, наши нет. */
  function dialog(body, buttons, own, field) {
    return new Promise(done => {
      const top = document.createElement('div'), row = document.createElement('div'), input = document.createElement('input');
      if (own) top.dataset.octopus = '';
      own ? top.textContent = body : put(top, body);
      row.className = 'row';
      // Событие close приходит с опозданием, а игра уже ждёт ответа: отвечаем сами
      const end = v => { ask.close(); done(v); };
      row.append(...buttons.map(([name, v, ours]) => {
        const b = document.createElement('button');
        if (ours) { b.dataset.octopus = ''; b.textContent = name; } else put(b, name);
        b.onclick = () => end(field ? input.value : v);
        return b;
      }));
      input.onkeydown = e => { if (e.key === 'Enter') end(input.value); };
      ask.replaceChildren(top, ...(field ? [input] : []), row);
      ask.oncancel = e => { e.preventDefault(); end(null); };
      ask.showModal();
      (field ? input : row.lastChild)?.focus();
    });
  }
  const ok = [say('Дальше', 'Continue'), true, true], no = [say('Отмена', 'Cancel'), null, true];

  // ── Сохранения. Лежат в памяти окна, она у каждой игры своя ──
  const KEY = 'save:', slot = k => { try { return JSON.parse(localStorage.getItem(KEY + k)); } catch { return null; } };
  const when = k => { const s = slot(k); return s ? new Date(s.time).toLocaleString() : say('пусто', 'empty'); };
  async function choose(title, full) {
    const names = Array.from({ length: 10 }, (_, i) => String(i + 1)).filter(k => !full || slot(k));
    return dialog(names.length ? title : say('Сохранений пока нет.', 'No saves yet.'), [...names.map(k => [`${k}. ${when(k)}`, k, true]), no], true);
  }
  async function save(k) {
    k ||= await choose(say('Куда сохранить?', 'Where to save?'));
    if (!k) return;
    const d = await api.saveGame();
    if (!d) return note(say('Сейчас игра сохраниться не может.', 'The game cannot be saved now.'));
    try { localStorage.setItem(KEY + k, JSON.stringify({ time: Date.now(), data: pack(d) })); note(say('Сохранено.', 'Saved.')); }
    catch { note(say('Не сохранено: место для сохранений кончилось.', 'Not saved: no room left for saves.')); }
  }
  async function load(k) {
    k ||= await choose(say('Что загрузить?', 'What to load?'), true);
    const s = k && slot(k);
    if (!s) return k && note(say('Такого сохранения нет.', 'There is no such save.'));
    await api.loadSave(unpack(s.data));
    note('');
  }
  async function part(path, into) {
    try {
      const r = await fetch('/__ob/part/' + file(path).split('/').map(encodeURIComponent).join('/'));
      if (!r.ok) throw new Error(say('нет файла игры', 'a game file is missing'));
      await into(await r.arrayBuffer());
    } catch (e) { fail(e.message); }
  }

  // ── Что просит движок ──
  const on = (k, f) => api.on(k, f);
  on('main_changed', (t, fresh) => { html = !!read('usehtml'); main = t; drawMain(fresh); });
  on('stats_changed', t => { html = !!read('usehtml'); stats = t; put($('#stats'), t); });
  on('actions_changed', l => { html = !!read('usehtml'); acts = l; drawActs(); });
  on('objects_changed', l => { html = !!read('usehtml'); objs = l; drawObjs(); });
  on('user_input', t => { $('#input').value = t; });
  on('panel_visibility', (type, shown) => {
    for (const [n, name] of [[MAIN, 'main'], [STATS, 'stats'], [OBJS, 'objs']]) if (type & n) panes.show(name, !!shown);
    // Действия и строка ввода живут в одном окошке
    for (const [n, name] of [[ACTS, 'acts'], [INPUT, 'input']]) if (type & n) { shut[name] = !shown; $('#' + name).hidden = !shown; }
    panes.show('acts', !(shut.acts && shut.input));
  });
  on('view', p => { const v = $('#view'); panes.show('view', !!p); v.replaceChildren(); if (p) { const i = document.createElement('img'); i.src = url(p); i.alt = ''; v.append(i); } });
  on('error', e => fail(`${e.description} ${e.location}, ${e.line}`));
  // Игра начата заново: прежние картинка и звук к ней не относятся
  on('init_game', () => { panes.show('view', false); sounds.forEach(a => a.pause()); sounds.clear(); note(''); });
  on('msg', async (t, done) => { await dialog(t, [ok]); done(); });
  on('input', async (t, done) => done(await dialog(t, [ok], false, true) ?? ''));
  on('menu', async (items, done) => done(await dialog('', [...items.map((x, i) => [x.name, i]).filter(x => x[0] !== '-'), no]) ?? -1));
  on('wait', (ms, done) => setTimeout(done, ms));
  on('timer', ms => { clearInterval(timer); timer = setInterval(() => { if (!busy && !ask.open) act(() => api.execCounter()); }, Math.max(ms, 20)); });
  on('version', (type, done) => done(type === 'platform' ? 'Windows' : 'OctopusBridge'));
  on('open_game', async (p, done) => { await part(p, d => api.openGame(d)); done(); });
  on('include_game', async (p, done) => { await part(p, d => api.includeGame(d)); done(); });
  on('remove_game', (p, done) => done());
  // Имя сохранения придумал автор. Без имени спрашиваем человека
  on('save_game', async (p, done) => { await save(p && file(p)); done(); });
  on('load_save', async (p, done) => { await load(p && file(p)); done(); });
  const key = p => file(p).toLowerCase();
  on('is_play', (p, done) => { const a = sounds.get(key(p)); done(!!a && !a.paused && !a.ended); });
  on('play_file', (p, volume, done) => {
    let a = sounds.get(key(p));
    if (!a || a.ended) { a = new Audio(url(p)); sounds.set(key(p), a); a.play().catch(() => {}); }
    a.volume = Math.min(Math.max(volume, 0), 100) / 100;
    done();
  });
  on('close_file', (p, done) => { for (const [k, a] of sounds) if (!p || k === key(p)) { a.pause(); sounds.delete(k); } done(); });

  // ── Мышь и клавиши ──
  document.addEventListener('click', e => {
    const a = e.target.closest?.('a[href]'), to = a?.getAttribute('href') || '';
    if (!a || /^https?:/i.test(to)) return;
    if (to.startsWith('#')) return;
    e.preventDefault();
    if (/^\s*exec:/i.test(to)) act(() => api.execCode(to.replace(/^\s*exec:/i, '')));
  });
  $('#input').onkeydown = e => {
    if (e.key !== 'Enter') return;
    const v = e.target.value;
    act(async () => { await api.updateUserInput(v); const loc = read('$usercom'); if (loc) await api.execLoc(loc); });
  };
  document.addEventListener('keydown', e => {
    if (ask.open || /INPUT|TEXTAREA|SELECT/.test(e.target.tagName) || e.ctrlKey || e.altKey) return;
    if (/^Digit[1-9]$/.test(e.code)) $('#acts').children[+e.code[5] - 1]?.click();
  });
  for (const [q, name, f] of [['#save', say('Сохранить', 'Save'), save], ['#load', say('Загрузить', 'Load'), load],
    ['#again', say('Начать заново', 'Restart'), async () => { if (await dialog(say('Начать игру заново? Несохранённое пропадёт.', 'Restart the game? Unsaved progress will be lost.'), [[say('Начать', 'Restart'), true, true], no], true)) await api.restartGame(); }]]) {
    $(q).textContent = name;
    $(q).onclick = () => act(() => f());
  }

  let moving = false;
  const turn = on => { moving = on; panes.edit(on); $('#look').textContent = on ? say('Готово', 'Done') : say('Вид', 'View'); note(on ? say('Тяните окошко за полоску с названием. Границы можно двигать всегда.', 'Drag a panel by its title strip. Borders can be moved at any time.') : ''); };
  turn(false);
  $('#look').onclick = () => turn(!moving);
  $('#reset').textContent = say('Вернуть как было', 'Reset');
  $('#reset').onclick = () => panes.reset();

  // ── Для программы ──
  const jobs = [];
  const work = () => { if (jobs.length && !busy && !ask.open) act(async () => { while (jobs.length) await api.execCode(jobs.shift()); }); };
  setInterval(work, 50);
  Object.assign(window.obGame, {
    state(what, mode, frozen) {
      if (what === 'main') return { ready: true, main: { fast: mode.fast, place: api.getCurrentLocation(), errors } };
      if (what === 'rooms') return { ready: true, rooms: api.getLocationsList() };
      if (what === 'vars') return { ready: true, vars: rows(api, names).map(r => ({ ...r, frozen: frozen.has(r.id) })) };
      return { ready: true, storage: localStorage.length };
    },
    put(id, v) {
      const [name, by] = JSON.parse(id);
      let was;
      try { was = typeof by === 'string' ? api.readVariableByKey(name, by) : api.readVariableByIndex(name, by); } catch { return; }
      const code = assign(id, v);
      // Замороженное сверяется постоянно, а трогать игру без нужды незачем
      if (was !== v && !jobs.includes(code)) jobs.push(code);
    },
    goto(name) { jobs.push(`gt ${text(name)}`); }
  });
  await act(async () => { await part('', d => api.openGame(d)); await api.restartGame(); });
  return api;
}

if (window.obGame.names) {
  const { initQspEngine } = await import('/__ob/wasm-engine.modern.js');
  const wasm = await (await fetch('/__ob/qsp-engine.wasm')).arrayBuffer();
  start(initQspEngine, window.obGame.names, wasm).catch(e => { $('#note').textContent = String(e.message || e); });
}
