'use strict';
/* Файлы игры: картинки, звук, видео, шрифты. Зашифрованные открываются сами. */
const X = { list: null, byName: null, rev: 1, dir: '', q: '', kind: '', tiles: false, cur: null, fit: true, wait: null };
const KINDS = { image: tx`Картинка`, audio: tx`Звук`, video: tx`Видео`, font: tx`Шрифт`, text: tx`Текст`, other: tx`Другое` };
const kb = n => n < 1024 ? tx`${n} Б` : n < 1048576 ? tx`${num(Math.round(n / 1024))} КБ` : tx`${(n / 1048576).toLocaleString(LOCALE, { minimumFractionDigits: 1, maximumFractionDigits: 1 })} МБ`;
const base = p => p.slice(p.lastIndexOf('/') + 1), folder = p => p.includes('/') ? p.slice(0, p.lastIndexOf('/')) : '';
const ENC = { rpgmvp: 'png', rpgmvo: 'ogg', rpgmvm: 'm4a' };
function realName(p) { const m = /^(.*)\.([^.]+)$/.exec(base(p)); return m ? `${m[1]}.${ENC[m[2].toLowerCase()] || m[2].replace(/_$/, '')}` : base(p); }
function loadFiles(again) {
  if (again) X.wait = null;
  return X.wait ||= (async () => {
    const g = id, list = await run('files', { id }) || [];
    if (g !== id) return;
    X.rev++;
    X.list = list.map(f => ({ ...f, id: (f.pack || '') + '|' + f.path, dir: folder(f.path), name: realName(f.path) }));
    // Рядом с листом тайлов автор держит .txt с тем же именем: картам нужны только картинки
    X.byName = new Map(X.list.filter(f => f.kind === 'image').map(f => [f.path.replace(/\.[^.]+$/, '').toLowerCase(), f]));
    if (X.cur) X.cur = X.list.find(f => f.path === X.cur.path) || null;
  })();
}
function filesView() {
  if (!X.list) { paint('filesw', `<p class="empty">${tx`Читаем список файлов.`}</p>`); loadFiles().then(() => { if (tab === 'files' && X.list) draw(); }); return; }
  if (paint('files', `<div class="view"><div class="bar"><input id="xq" type="search" aria-label="${tx`Найти файл`}" placeholder="${tx`Найти файл`}"><select data-xkind aria-label="${tx`Вид файлов`}">${options([['', tx`Все виды`], ['image', tx`Картинки`], ['audio', tx`Звук`], ['video', tx`Видео`], ['gif', 'GIF'], ['font', tx`Шрифты`], ['text', tx`Текст`], ['changed', tx`Заменённые`]], X.kind)}</select>
      <div class="chips"><button data-tiles="" aria-pressed="${!X.tiles}">${ic('list')}${tx`Список`}</button><button data-tiles="1" aria-pressed="${X.tiles}">${ic('games')}${tx`Плитка`}</button></div><span class="mist s n" id="count"></span><span class="grow"></span>${game.engine === 'godot' ? '' : `<button data-xpics>${ic('pics')}${tx`Перевести картинки`}</button>`}<button data-xsave>${ic('saves')}${tx`Сохранить всё из списка`}</button><button data-xnew>${ic('again')}${tx`Обновить список`}</button></div>
    <div class="split"><div class="pane" ${wide('dirs', 230)}><div id="gd"></div></div>${grip(1)}<div class="pane grow" id="mid"></div>${grip(-1)}<div class="pane" id="xview" ${wide('xview', 420)}></div></div></div>`)) { $('#xq').value = X.q; X.shown = ''; }
  const dirs = new Map([['', 0]]);
  for (const f of X.list) { dirs.set('', dirs.get('') + 1); let d = f.dir; while (d) { dirs.set(d, (dirs.get(d) || 0) + 1); d = folder(d); } }
  const tree = [...dirs].sort((a, b) => a[0].localeCompare(b[0])).map(([d, n]) => ({ id: d || '/', d, n, deep: d ? d.split('/').length : 0, name: d ? base(d) : tx`Все файлы` }));
  grid($('#gd'), 'dirs', [{ t: tx`Папка`, k: 'name', fixed: true, html: x => `<span style="padding-left:${x.deep * 12}px">${x.d === X.dir ? '<b class="ok">' : '<b style="font-weight:400">'}${esc(x.name)}</b></span>` }, { t: tx`Файлов`, w: '70px', num: true, k: 'n', cls: 'mist', fixed: true }], tree, { select: x => { X.dir = x.d; $('#mid').scrollTop = 0; draw(); }, menu: x => [[tx`Сохранить папку на диск`, () => saveFiles(X.list.filter(f => !x.d || f.path.startsWith(x.d + '/')))]] });
  const q = X.q.trim().toLowerCase();
  const show = X.show = X.list.filter(f => (!X.dir || f.dir === X.dir || f.dir.startsWith(X.dir + '/')) && (!X.kind || (X.kind === 'changed' ? f.changed : X.kind === 'gif' ? /\.gif$/i.test(f.name) : f.kind === X.kind)) && (!q || f.path.toLowerCase().includes(q)));
  $('#count').textContent = tx`${num(show.length)} из ${num(X.list.length)}`;
  const mid = $('#mid');
  if (X.tiles) {
    // Картинки грузятся по мере прокрутки, но больше тысячи плиток окно рисует медленно
    const key = 't' + X.rev + show.length + X.dir + X.kind + q;
    if (mid._k !== key) { mid._k = key; mid.innerHTML = `<div class="tiles" data-menu="tile">${show.slice(0, 1000).map((f, i) => `<button data-x="${i}" title="${esc(f.path)}">${f.kind === 'image' || isOgv(f) ? `<img loading="lazy" decoding="async" src="${fileUrl(f)}${isOgv(f) ? '&frame=0&tile=1' : ''}" alt="">` : `<span class="mist" style="align-self:center">${KINDS[f.kind]}</span>`}<span>${esc(f.name)}</span></button>`).join('') || `<p class="empty">${tx`Таких файлов нет.`}</p>`}</div>${show.length > 1000 ? `<p class="mist s" style="padding:4px 8px">${tx`Показана первая тысяча. Выберите папку или уточните поиск.`}</p>` : ''}`; }
  } else {
    if (mid._k !== 'l') { mid._k = 'l'; mid.innerHTML = '<div id="g"></div>'; }
    grid($('#g'), 'files', [{ t: tx`Файл`, w: 'minmax(0,2fr)', k: 'name' }, { t: tx`Папка`, w: 'minmax(0,1.2fr)', k: 'dir', cls: 'mist' }, { t: tx`Вид`, w: '104px', get: x => KINDS[x.kind], cls: 'mist' }, { t: tx`Размер`, w: '84px', num: true, k: 'size', html: x => `<span>${kb(x.size)}</span>` }, { t: '', w: '88px', get: x => x.changed ? tx`Заменён` : '', cls: 'ok' }], show, { select: pickFile, open: f => f.kind === 'audio' ? $('#xview audio')?.play() : f.kind === 'video' && FILE.open(f), menu: fileMenu, empty: tx`Таких файлов нет.` });
  }
  preview();
}
/** Окно Windows не играет Theora, поэтому кадры таких роликов присылает программа. */
const isOgv = f => /\.ogv$/i.test(f.name);
const clock = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
async function movie(f, key, bad) {
  const m = await run('movie', { id, path: f.path, pack: f.pack || null }), shot = $('#shot');
  if (X.shown !== key || !shot) return;
  if (!m) return bad();
  const u = fileUrl(f), len = m.frames / m.fps;
  shot.innerHTML = `<div class="movie"><canvas width="${m.w}" height="${m.h}"></canvas><div class="row"><button data-play></button><input type="range" min="0" max="${m.frames - 1}" value="0" aria-label="${tx`Место в ролике`}"><span class="mist s n"></span></div></div>`;
  $('#dims').textContent = `. ${m.w}×${m.h}`;
  const c = shot.querySelector('canvas'), pen = c.getContext('2d'), bar = shot.querySelector('input'), btn = shot.querySelector('[data-play]'), time = shot.querySelector('span');
  const sound = m.sound ? new Audio(`${u}&sound=1`) : null, img = new Image();
  // Немой ролик это почти всегда зацикленная сцена: играем её сразу, как GIF
  let on = !sound, at = 0, was = performance.now(), shown = -1, busy = false;
  const label = () => { btn.innerHTML = on ? ic('stop') + tx`Пауза` : ic('play') + tx`Смотреть`; };
  const seek = s => { at = s; if (sound) sound.currentTime = s; };
  const paint = async n => {
    busy = true; img.src = `${u}&frame=${n}`;
    try { await img.decode(); pen.drawImage(img, 0, 0); shown = n; } catch { shown = n; }
    busy = false;
  };
  btn.onclick = () => { on = !on; if (sound) on ? sound.play().catch(() => {}) : sound.pause(); label(); };
  bar.oninput = () => seek(bar.value / m.fps);
  label();
  const step = now => {
    if (!c.isConnected) { sound?.pause(); return; }
    // Время ведёт звук: так картинка от него не отстаёт
    if (on) at = sound && !sound.ended && !sound.paused ? sound.currentTime : at + (now - was) / 1000;
    was = now;
    if (at >= len) { seek(0); if (on) sound?.play().catch(() => {}); }
    const n = Math.min(m.frames - 1, Math.floor(at * m.fps));
    if (!busy && n !== shown) { paint(n); bar.value = n; time.textContent = `${clock(at)} / ${clock(len)}`; }
    requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}
/** Менять файл внутри архива программа умеет только у Ren'Py: там он ложится рядом. */
const canSwap = f => (!f.pack || game.engine === 'renpy') && ['image', 'audio', 'video', 'font'].includes(f.kind);
function pickFile(f) { X.cur = f; document.querySelectorAll('.tiles .cur').forEach(x => x.classList.remove('cur')); preview(); }
async function preview() {
  const f = X.cur, box = $('#xview'), key = f ? f.id + X.rev + X.fit : 'none';
  if (!box || X.shown === key) return;
  X.shown = key;
  if (!f) { box.innerHTML = `<p class="empty">${tx`Выберите файл, и он откроется здесь. Правая кнопка показывает, что с ним можно сделать.`}</p>`; return; }
  const u = fileUrl(f), media = canSwap(f);
  const view = { image: `<img class="${X.fit ? 'fit' : ''}" src="${u}" alt="${esc(f.name)}" data-fit>`, audio: `<audio controls src="${u}"></audio>`, video: isOgv(f) ? `<p class="mist">${tx`Открываем видео.`}</p>` : `<video controls src="${u}"></video>`, font: `<div style="font:28px/1.5 obfont;text-align:center;padding:16px"><style>@font-face{font-family:obfont;src:url("${u}")}</style>${tx`Съешь ещё этих мягких булок`}<br>The quick brown fox<br>0123456789</div>` }[f.kind];
  box.innerHTML = `<div class="shot" id="shot">${view || (f.kind === 'text' ? '<pre></pre>' : `<p class="mist">${tx`Показать такой файл нельзя, но можно сохранить.`}</p>`)}</div>
    <div class="pad"><h2 style="overflow-wrap:anywhere;user-select:text">${esc(f.name)}</h2><p class="mist s" style="overflow-wrap:anywhere">${esc(f.dir || tx`корень`)}. ${kb(f.size)}<span id="dims"></span>${f.pack ? tx`. В архиве ${esc(f.pack)}` : ''}${f.changed ? `. <span class="ok">${tx`Заменён вами`}</span>` : ''}</p>
      <div class="row"><button data-f="save">${ic('saves')}${tx`Сохранить как`}</button>${f.kind === 'video' ? `<button data-f="open">${ic('play')}${tx`Открыть в плеере`}</button>` : ''}${canDraw(f) ? `<button data-f="pics">${ic('text')}${tx`Перевести текст`}</button>` : ''}${media ? `<button data-f="swap">${ic('swap')}${tx`Заменить`}</button>` : ''}${f.changed && media ? `<button data-f="back">${ic('undo')}${tx`Вернуть исходный`}</button>` : ''}<button data-f="show">${ic('files')}${tx`Показать в папке`}</button></div></div>`;
  const img = box.querySelector('img'), bad = () => { if (X.shown === key) $('#shot').innerHTML = `<p class="mist">${f.kind === 'video' ? tx`Программа не умеет показывать такое видео. Нажмите «Открыть в плеере».` : tx`Не получилось открыть файл: он повреждён или в незнакомом формате.`}</p>`; };
  if (img) { img.onload = () => { if ($('#dims')) $('#dims').textContent = `. ${img.naturalWidth}×${img.naturalHeight}`; }; img.onerror = bad; }
  const av = box.querySelector('audio,video');
  if (av) av.onerror = bad;
  if (isOgv(f)) movie(f, key, bad);
  if (f.kind === 'text') { const t = await run('file_text', { id, path: f.path, pack: f.pack || null }); if (X.shown === key && t !== undefined) box.querySelector('pre').textContent = t; }
}
const FILE = {
  open: f => run('file_open', { id, path: f.path, pack: f.pack || null }),
  pics: f => picOpen(f),
  save: async f => { const to = await window.__TAURI__.dialog.save({ title: tx`Сохранить файл`, defaultPath: f.name }); if (to && await run('files_save', { id, items: [[f.path, f.pack || null]], to }) !== undefined) toast(tx`Сохранено`); },
  swap: async f => {
    const from = await window.__TAURI__.dialog.open({ title: tx`Чем заменить ${f.name}`, filters: [{ name: KINDS[f.kind], extensions: [f.name.split('.').pop()] }] });
    if (!from || await run('file_replace', { id, path: f.path, pack: f.pack || null, from }) === undefined) return;
    await again(); toast(tx`Файл заменён. Игра покажет его после перезапуска`);
  },
  back: async f => { if (await run('file_restore', { id, path: f.path }) !== undefined) { await again(); toast(tx`Исходный файл возвращён`); } },
  show: f => run('file_show', { id, path: f.path, pack: f.pack || null })
};
async function again() { const p = X.cur?.path; await loadFiles(true); X.cur = X.list.find(f => f.path === p) || null; M.img.clear(); if (tab === 'files') draw(); }
async function saveFiles(list) {
  if (!list.length) return;
  const to = await window.__TAURI__.dialog.open({ directory: true, title: tx`Куда сохранить файлов: ${num(list.length)}` });
  if (!to) return;
  hint(tx`Сохраняем ${num(list.length)}`);
  const n = await run('files_save', { id, items: list.map(f => [f.path, f.pack || null]), to });
  hint('');
  if (n) toast(tx`Сохранено файлов: ${num(n)}`);
}
const fileMenu = f => { const media = canSwap(f); return [...(f.kind === 'video' ? [[tx`Открыть в плеере`, () => FILE.open(f)]] : []), [tx`Сохранить как`, () => FILE.save(f)], [tx`Перевести текст на картинке`, () => picOpen(f), { off: !canDraw(f) }], [tx`Заменить своим`, () => FILE.swap(f), { off: !media }], [tx`Вернуть исходный`, () => FILE.back(f), { off: !(f.changed && media) }], '-', [tx`Показать в папке`, () => FILE.show(f)], [tx`Копировать имя`, () => copy(f.path)]]; };
MENUS.tile = e => { const b = e.target.closest('[data-x]'); if (!b) return []; const f = X.show[+b.dataset.x]; pickFile(f); b.classList.add('cur'); return fileMenu(f); };
document.addEventListener('click', e => {
  const b = e.target.closest('[data-x],[data-f],[data-xsave],[data-xpics],[data-xnew],[data-tiles],[data-fit]');
  if (!b) return;
  const d = b.dataset;
  if (d.x) { pickFile(X.show[+d.x]); b.classList.add('cur'); }
  else if (d.f) FILE[d.f]?.(X.cur); // так же помечены фильтры на вкладке «Перевод»
  else if ('xsave' in d) saveFiles(X.show);
  else if ('xpics' in d) { P.dir = X.dir; picOpen(); }
  else if ('xnew' in d) again();
  else if ('tiles' in d) { X.tiles = !!d.tiles; shape = ''; draw(); }
  else if ('fit' in d) { X.fit = !X.fit; preview(); }
});
document.addEventListener('input', e => { if (e.target.id === 'xq') { X.q = e.target.value; draw(); } });
document.addEventListener('change', e => { if ('xkind' in e.target.dataset) { X.kind = e.target.value; draw(); } });
