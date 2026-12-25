'use strict';
/* Перевод картинок: найти надписи, показать «было» и «станет», записать в игру по кнопке. */
const P = { dir: '', g: null, list: [], cur: null, row: null, langs: null, lang: localStorage.getItem('ocr') || '', scan: null, gen: 0, pick: null };
const FACES = [['Segoe UI', tx`Обычный`], ['bold Segoe UI', tx`Жирный`], ['bold Bahnschrift Condensed, Arial Narrow', tx`Узкий`], ['Georgia', tx`С засечками`], ['Segoe Print', tx`Рукописный`], ['Consolas', tx`Машинопись`]];
const PSTATE = { new: tx`Проверьте`, saved: tx`В игре`, skip: tx`Пропущена` };
const canDraw = f => f.kind === 'image' && canSwap(f) && /\.(png|jpe?g|webp|bmp)$/i.test(f.name);
const canvas = (w, h) => Object.assign(document.createElement('canvas'), { width: w, height: h });
const pixels = c => c.getContext('2d', { willReadFrequently: true });
/** Картинка уходит телом запроса: текстом она была бы втрое больше. */
const post = (name, body, head) => window.__TAURI__.core.invoke(name, body, { headers: Object.fromEntries(Object.entries(head).map(([k, v]) => ['x-' + k, encodeURIComponent(v || '')])) });

function picReset() { Object.assign(P, { dir: '', g: id, list: [], cur: null, row: null, scan: null, gen: P.gen + 1 }); }
async function picLangs() {
  P.langs = await run('ocr_langs') || [];
  if (!P.langs.some(l => l[0] === P.lang)) P.lang = P.langs[0]?.[0] || '';
}
async function picOpen(f) {
  if (P.g !== id) { const { dir } = P; picReset(); P.dir = dir; }
  if (tab !== 'pics') { await openTab('pics'); if (tab !== 'pics') return; }
  if (!P.langs) await picLangs();
  if (f) { let p = P.list.find(x => x.id === f.id); if (!p) P.list.unshift(p = { id: f.id, f, blocks: null, state: 'new' }); picShow(p); }
  draw();
}
const picLive = () => tab === 'pics' && P.g === id && shape !== 'settings' && !!X.list;
/** Картинки выбранной папки, до которых ещё не дошли. */
const picLeft = () => (X.list || []).filter(f => canDraw(f) && !f.changed && (!P.dir || f.dir === P.dir || f.dir.startsWith(P.dir + '/')) && !P.list.some(p => p.id === f.id));
function picDirs() {
  const all = new Set();
  for (const f of X.list) if (canDraw(f)) { let d = f.dir; while (d && !all.has(d)) { all.add(d); d = folder(d); } }
  return [['', tx`Все папки`], ...[...all].sort((a, b) => a.localeCompare(b)).map(d => [esc(d), esc(d)])];
}
function picsView() {
  if (P.g !== id) picReset();
  if (X.list && P.langs) return picView();
  paint('picsw', `<p class="empty">${tx`Читаем список файлов.`}</p>`);
  if (picsView.wait) return;
  picsView.wait = true;
  Promise.all([X.list || loadFiles(), P.langs || picLangs()]).finally(() => { picsView.wait = false; if (tab === 'pics' && X.list && P.langs) draw(); });
}
/** Исходная картинка, даже если в игре уже стоит переведённая. */
function picLoad(f) {
  return new Promise((ok, no) => {
    const i = new Image();
    i.crossOrigin = 'anonymous';
    i.onload = () => { const c = canvas(i.naturalWidth, i.naturalHeight); pixels(c).drawImage(i, 0, 0); ok(c); };
    i.onerror = () => no(tx`Не получилось открыть файл: он повреждён или в незнакомом формате.`);
    i.src = fileUrl(f) + '&orig=1';
  });
}
/** Распознать кусок картинки. Мелкое увеличиваем, под прозрачное кладём непохожий цвет. */
async function picRead(src, x = 0, y = 0, w = src.width, h = src.height) {
  const k = Math.min(4, Math.max(Math.min(1, 4000 / Math.max(w, h)), 48 / Math.min(w, h), Math.min(3, 1800 / Math.max(w, h)))), pad = 16;
  const c = canvas(Math.round(w * k) + pad * 2, Math.round(h * k) + pad * 2), g = pixels(c), small = canvas(32, 32), s = pixels(small);
  s.drawImage(src, x, y, w, h, 0, 0, 32, 32);
  let sum = 0, all = 0;
  const d = s.getImageData(0, 0, 32, 32).data;
  for (let i = 0; i < d.length; i += 4) { sum += (d[i] * 0.3 + d[i + 1] * 0.59 + d[i + 2] * 0.11) * d[i + 3]; all += d[i + 3]; }
  g.fillStyle = all && sum / all > 128 ? '#000' : '#fff';
  g.fillRect(0, 0, c.width, c.height);
  g.imageSmoothingQuality = 'high';
  g.drawImage(src, x, y, w, h, pad, pad, w * k, h * k);
  const blob = await new Promise(r => c.toBlob(r, 'image/png'));
  const lines = await post('ocr', new Uint8Array(await blob.arrayBuffer()), { lang: P.lang });
  return lines.map(l => l.map(([t, a, b, e, f]) => [t, (a - pad) / k + x, (b - pad) / k + y, e / k, f / k]));
}
let picId = 0;
const asBlock = b => ({ ...b, id: ++picId, src: b.text, tr: '', on: true, scale: 100, fg: '', edge: null, align: '' });
function picBlocks(p) { p.blocks = toBlocks(p.lines, p.alone).filter(b => texty(b.text, cfg.target)).map(asBlock); }
/** Перевести всё, у чего перевода ещё нет: одной пачкой, а не по картинке. */
async function picTranslate(list) {
  const left = list.flatMap(p => p.blocks || []).filter(b => b.src && !b.tr);
  if (!left.length) return;
  const texts = [...new Set(left.map(b => b.src))], r = await run('phrases', { id, list: texts });
  if (!r) return;
  const m = new Map(texts.map((t, i) => [t, r[0][i]]));
  for (const b of left) if (!b.tr) { b.tr = m.get(b.src) || ''; if (!b.tr || b.tr === b.src) b.on = false; }
  if (r[1]) toast(r[1]);
}
async function picScan() {
  const list = picLeft(), gen = ++P.gen, job = P.scan = { n: 0, all: list.length, bad: 0 };
  let next = 0, told = '';
  const work = async () => {
    while (next < list.length && P.gen === gen) {
      const f = list[next++];
      try {
        const src = await picLoad(f);
        if (src.width >= 24 && src.height >= 12) {
          const p = { id: f.id, f, lines: await picRead(src), state: 'new' };
          picBlocks(p);
          if (P.gen === gen && p.blocks.length) P.list.push(p);
        }
      } catch (e) { job.bad++; told = String(e); }
      job.n++;
      if (P.gen === gen && picLive()) picView();
    }
  };
  draw();
  // Две за раз: распознавание само занимает несколько ядер, а игру может запустить и слабый ПК
  await Promise.all([work(), work()]);
  if (P.g !== id) return;
  await picTranslate(P.list);
  if (P.scan === job) P.scan = null;
  if (told && job.bad === job.all) toast(told); else if (job.bad) toast(tx`Не прочитано картинок: ${num(job.bad)}`);
  if (P.cur) picDraw(P.cur); else if (P.list.length) picShow(P.list[0]);
  if (picLive()) draw();
}
async function picShow(p) {
  P.cur = p; P.row = p.blocks?.[0]?.id ?? null;
  if (picLive()) { shape = ''; draw(); }
  try {
    p.src ||= await picLoad(p.f);
    if (!p.blocks) { p.lines = P.lang ? await picRead(p.src) : []; picBlocks(p); P.row = p.blocks[0]?.id ?? null; }
  } catch (e) { p.blocks ||= []; toast(e); }
  // Исходные точки больших картинок держим только у открытой
  for (const x of P.list) if (x !== p) x.src = x.out = null;
  await picTranslate([p]);
  picDraw(p);
}
function picFont(p, size) { const [, bold, name] = /^(bold )?(.*)$/.exec(p.face || 'bold Segoe UI'); return `${bold ? 700 : 400} ${size}px ${name.split(', ').map(n => `"${n}"`).join()}, sans-serif`; }
/** Собрать картинку с переводом из исходной. */
function picMake(p) {
  const { width: W, height: H } = p.src, out = canvas(W, H), g = pixels(out), d = pixels(p.src).getImageData(0, 0, W, H), on = p.blocks.filter(b => b.on && b.tr.trim());
  p.hard = p.tight = false;
  for (const b of on) { b.auto = erase(d.data, W, H, b, b.lh); p.hard ||= b.auto.hard; }
  for (const b of on) b.place = room(d.data, W, H, b, b.lh, p.blocks.filter(o => o !== b));
  g.putImageData(d, 0, 0);
  const measure = (s, size) => { g.font = picFont(p, size); return g.measureText(s).width; };
  g.lineJoin = 'round'; g.textBaseline = 'alphabetic';
  for (const b of on) {
    const r = b.place, align = b.align || r.align, em = b.em * b.scale / 100, t = fitText(b.tr, r.w, r.h, em, measure);
    b.tight = !t.ok; p.tight ||= b.tight;
    const step = t.size * 1.16, x = align === 'center' ? r.x + r.w / 2 : r.x, edge = b.edge ?? b.auto.edge;
    g.font = picFont(p, t.size); g.textAlign = align;
    t.lines.forEach((l, i) => {
      const y = r.y + r.h / 2 + (i - (t.lines.length - 1) / 2) * step + t.size * 0.35;
      if (edge) { g.strokeStyle = edge; g.lineWidth = Math.max(2, t.size * 0.16); g.strokeText(l, x, y); }
      g.fillStyle = b.fg || b.auto.fg; g.fillText(l, x, y);
    });
  }
  return out;
}
function picDraw(p) {
  if (P.cur !== p || !p.src || !p.blocks) return;
  p.out = picMake(p);
  if (picLive()) picView();
}
async function picBytes(p) {
  const e = p.f.name.split('.').pop().toLowerCase(), c = p.out;
  if (e === 'bmp') return toBmp(pixels(c).getImageData(0, 0, c.width, c.height).data, c.width, c.height);
  const type = { jpg: 'image/jpeg', jpeg: 'image/jpeg', webp: 'image/webp' }[e] || 'image/png';
  return new Uint8Array(await (await new Promise(r => c.toBlob(r, type, 0.95))).arrayBuffer());
}
function picNext() { const n = P.list.findIndex(p => p.state === 'new' && p !== P.cur); if (n >= 0) picShow(P.list[n]); else draw(); }
async function picSave() {
  const p = P.cur;
  if (!p?.out) return;
  try { await post('picture_save', await picBytes(p), { id, path: p.f.path, pack: p.f.pack }); } catch (e) { return toast(e); }
  p.state = 'saved';
  await loadFiles(true); M.img.clear();
  // Файл из архива теперь лежит в папке, дальше работаем с ним
  p.f = X.list.find(f => f.path === p.f.path) || p.f; p.id = p.f.id;
  toast(tx`Картинка записана. Игра покажет её после перезапуска`);
  picNext();
}
function picView() {
  if (P.g !== id) picReset();
  const p = P.cur, ready = p?.out && p.blocks, scan = P.scan, todo = picLeft().length;
  if (paint('pics' + (p ? p.id : ''), `<div class="view"><div class="bar"><label class="chk">${tx`Папка`}<select data-pdir>${options(picDirs(), esc(P.dir))}</select></label><label class="chk">${tx`Язык на картинках`}<select data-plang>${options(P.langs || [], P.lang)}</select></label><button data-p="lang">${ic('plus')}${tx`Добавить язык`}</button><span id="pscan" class="row"></span><span class="mist s" id="pnote"></span></div>
    <div class="split"><div class="pane" ${wide('pics', 280)}><div id="gp"></div></div>${grip(1)}<div class="pane grow" id="pmain">${p ? `<div class="two"><figure><figcaption>${tx`Было`}</figcaption><div class="shot"><canvas id="pa"></canvas></div></figure><figure><figcaption>${tx`Станет`}</figcaption><div class="shot"><canvas id="pb"></canvas></div></figure></div>
      <div class="bar" id="ptool"></div><div id="g" style="flex:0 0 170px"></div><div class="bar"><button class="go" data-p="save">${ic('check')}${tx`Записать в игру`}</button><button data-p="skip">${ic('foot')}${tx`Пропустить`}</button><button data-p="back">${ic('undo')}${tx`Вернуть исходную`}</button><span class="mist s" id="psay"></span></div>`
    : `<p class="empty" id="pempty"></p>`}</div></div></div>`)) { P.drawn = P.tool = null; }
  const line = scan ? `<button data-p="stop">${ic('stop')}${tx`Остановить`}</button><span class="s n">${tx`Просмотрено ${num(scan.n)} из ${num(scan.all)}, с текстом: ${num(P.list.length)}`}</span>` : `<button class="${P.list.length ? '' : 'go'}" data-p="scan" ${todo && P.lang ? '' : 'disabled'}>${ic('eye')}${tx`Найти текст на картинках: ${num(todo)}`}</button>`;
  if ($('#pscan')._h !== line) $('#pscan').innerHTML = $('#pscan')._h = line;
  $('#pnote').textContent = P.langs && !P.langs.length ? tx`Windows пока не умеет читать картинки ни на одном языке.` : '';
  grid($('#gp'), 'pics', [{ t: tx`Картинка`, w: 'minmax(0,1fr)', get: x => x.f.name }, { t: '', w: '88px', get: x => PSTATE[x.state], cls: x => x.state === 'new' ? 'no' : x.state === 'saved' ? 'ok' : 'mist' }], P.list, { select: x => { if (x !== P.cur) picShow(x); }, empty: tx`Здесь появятся картинки, на которых есть текст.` });
  if (!p) { $('#pempty').textContent = tx`Программа найдёт картинки с надписями и переведёт их. Чтобы искать быстрее, выберите вверху нужную папку. Каждую картинку вы проверяете сами: без вашей кнопки в игру ничего не записывается.`; return; }
  if (!ready) return;
  const a = $('#pa'), b = $('#pb'), row = p.blocks.find(x => x.id === P.row);
  if (P.drawn !== p.out || P.drawnRow !== P.row) {
    P.drawn = p.out; P.drawnRow = P.row;
    for (const [c, from] of [[a, p.src], [b, p.out]]) { c.width = from.width; c.height = from.height; pixels(c).drawImage(from, 0, 0); }
    if (row) { const g = pixels(a), k = Math.max(1, p.src.width / 500); g.lineWidth = k * 2; g.strokeStyle = '#26e0e0'; g.setLineDash([k * 5, k * 3]); g.strokeRect(row.x - k * 3, row.y - k * 3, row.w + k * 6, row.h + k * 6); }
  }
  const set = k => (x, v) => { x[k] = v; if (k === 'tr') x.on = !!v.trim(); if (p.state === 'saved') p.state = 'new'; picDraw(p); };
  grid($('#g'), 'pblocks', [{ t: tx`Менять`, w: '80px', k: 'on', check: true, set: set('on') }, { t: tx`На картинке`, k: 'src', cls: 'mist' }, { t: tx`Перевод`, k: 'tr', set: set('tr'), area: true, keep: true }, { t: '', w: '150px', get: x => !x.on ? '' : x.auto?.hard ? tx`Сложный фон` : x.tight ? tx`Не влезает` : '', cls: 'no' }], p.blocks,
    { select: x => { P.row = x.id; picView(); }, menu: x => [[tx`Убрать надпись из списка`, () => { p.blocks = p.blocks.filter(o => o !== x); picDraw(p); }]], empty: tx`Текст не найден. Обведите надпись мышью на картинке «Станет».` });
  const tool = `<label class="chk">${tx`Шрифт`}<select data-pface>${options(FACES, p.face || 'bold Segoe UI')}</select></label><label class="chk"><input type="checkbox" data-palone ${p.alone ? 'checked' : ''}>${tx`Каждая строка отдельно`}</label>` + (row?.auto ? `<label class="chk">${tx`Буквы`}<input type="color" data-pfg value="${row.fg || row.auto.fg}"></label><label class="chk"><input type="checkbox" data-pedge ${(row.edge ?? row.auto.edge) ? 'checked' : ''}>${tx`Обводка`}</label>${(row.edge ?? row.auto.edge) ? `<input type="color" data-pedgec aria-label="${tx`Цвет обводки`}" value="${row.edge ?? row.auto.edge}">` : ''}<label class="chk">${tx`Размер`}<input type="range" min="50" max="200" step="5" data-pscale value="${row.scale}"></label><select data-palign aria-label="${tx`Выравнивание`}">${options([['left', tx`Слева`], ['center', tx`По центру`]], row.align || row.place.align)}</select>` : '');
  if (P.tool !== tool) { P.tool = tool; $('#ptool').innerHTML = tool; }
  $('#pmain [data-p=save]').disabled = !p.blocks.some(x => x.on && x.tr.trim());
  $('#pmain [data-p=back]').disabled = !p.f.changed;
  $('#psay').textContent = p.hard ? tx`Фон под надписью неровный: посмотрите, не осталось ли пятна.` : p.tight ? tx`Перевод длинный: сократите его или уменьшите размер.` : tx`Пропущенную надпись можно обвести мышью на картинке «Станет».`;
}
/** Рамка мышью: добавляет надпись, которую Windows не заметила. */
async function picAdd(p, x, y, w, h) {
  let text = '', lines = 1, lh = h, em = h * 0.85;
  try { const got = toBlocks(await picRead(p.src, x, y, w, h)); if (got.length) { text = got.map(b => b.text).join(' '); lines = got.reduce((s, b) => s + b.lines, 0); lh = got[0].lh; em = got[0].em; } } catch { /* Прочитать не вышло: человек впишет сам */ }
  const b = asBlock({ text, x, y, w, h, lh, em, lines, left: [x], mid: [x + w / 2] });
  p.blocks.push(b); P.row = b.id;
  if (text) { await picTranslate([p]); b.on = !!b.tr; }
  picDraw(p);
  const host = $('#g'), g = host?._g;
  if (!g) return;
  g.col = 2; gridSelect(host, g.rows.findIndex(r => r.id === b.id), 2);
  if (!b.tr) gridAct(host);
}
const picAt = (c, e) => { const r = c.getBoundingClientRect(); return [Math.max(0, Math.min(c.width, (e.clientX - r.left) * c.width / r.width)), Math.max(0, Math.min(c.height, (e.clientY - r.top) * c.height / r.height))]; };
document.addEventListener('pointerdown', e => {
  if (!['pa', 'pb'].includes(e.target.id) || e.button || !P.cur?.out) return;
  const c = e.target, p = P.cur, [x, y] = picAt(c, e), box = document.createElement('div');
  box.className = 'lasso'; document.body.append(box);
  c.setPointerCapture(e.pointerId);
  c.onpointermove = m => Object.assign(box.style, { left: Math.min(e.clientX, m.clientX) + 'px', top: Math.min(e.clientY, m.clientY) + 'px', width: Math.abs(m.clientX - e.clientX) + 'px', height: Math.abs(m.clientY - e.clientY) + 'px' });
  c.onpointercancel = () => { c.onpointermove = c.onpointerup = null; box.remove(); };
  c.onpointerup = u => {
    c.onpointercancel();
    const [a, b] = picAt(c, u), w = Math.abs(a - x), h = Math.abs(b - y);
    if (w >= 6 && h >= 6 && c.id === 'pb') return picAdd(p, Math.min(a, x), Math.min(b, y), w, h);
    const hit = p.blocks.find(o => x >= o.x && x <= o.x + o.w && y >= o.y && y <= o.y + o.h);
    if (hit) { P.row = hit.id; const g = $('#g'); gridSelect(g, g._g.rows.findIndex(r => r.id === hit.id)); }
  };
});
const PICS = {
  lang: async () => { if (await ask(tx`Добавить язык для чтения картинок?`, tx`Откроются параметры Windows. Нажмите «Добавить язык», найдите нужный, например японский, и отметьте распознавание текста. Потом вернитесь сюда: язык появится в списке.`, tx`Открыть параметры`)) { P.langs = null; run('ocr_setup'); } },
  scan: picScan,
  stop: () => { P.gen++; P.scan = null; draw(); },
  save: picSave,
  skip: () => { P.cur.state = 'skip'; picNext(); },
  back: async () => { const p = P.cur; if (await run('file_restore', { id, path: p.f.path }) === undefined) return; await loadFiles(true); M.img.clear(); p.f = X.list.find(f => f.path === p.f.path) || p.f; p.id = p.f.id; p.state = 'new'; toast(tx`Исходный файл возвращён`); draw(); }
};
document.addEventListener('click', e => { const b = e.target.closest('[data-p]'); if (b) PICS[b.dataset.p](); });
window.addEventListener('focus', async () => { if (tab === 'pics' && id && !P.langs) { await picLangs(); if (shape !== 'settings') { shape = ''; draw(); } } });
document.addEventListener('change', async e => {
  const t = e.target, d = t.dataset, p = P.cur, row = p?.blocks?.find(x => x.id === P.row);
  if ('pdir' in d) { P.dir = t.value; return draw(); }
  if ('plang' in d) {
    P.lang = t.value; localStorage.setItem('ocr', P.lang);
    // Непроверенное, прочитанное не на том языке, искать придётся заново
    P.list = P.list.filter(x => x.state !== 'new'); if (p?.state === 'new') { P.cur = null; P.row = null; }
    return p?.state === 'new' && P.list.length === 0 && !P.scan ? picOpen(p.f) : draw();
  }
  if (!p) return;
  if ('pface' in d) p.face = t.value;
  else if ('palone' in d) { p.alone = t.checked; picBlocks(p); P.row = p.blocks[0]?.id ?? null; await picTranslate([p]); }
  else if (!row) return;
  else if ('pfg' in d) row.fg = t.value;
  else if ('pedge' in d) row.edge = t.checked ? row.auto.edge || (parseInt((row.fg || row.auto.fg).slice(1, 3), 16) > 128 ? '#000000' : '#ffffff') : '';
  else if ('pedgec' in d) row.edge = t.value;
  else if ('pscale' in d) row.scale = +t.value;
  else if ('palign' in d) row.align = t.value;
  else return;
  if (p.state === 'saved') p.state = 'new';
  picDraw(p);
});
