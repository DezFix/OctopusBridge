// Скрипты внутри игры на поддельном движке. Запуск: node tests/hooks.mjs
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const src = readFileSync(new URL('../hooks/rpgmaker.js', import.meta.url), 'utf8');
function game(dict, link, packed) {
  const sent = [], timers = [];
  let reply = { tr: [], rev: 0, cmds: [], want: 'main' };
  const w = { document: { title: '' }, console, JSON, Math, Object, setInterval: f => timers.push(f), setTimeout: f => timers.push(f), drawn: [] };
  w.window = w;
  if (packed) w.__obWait = 1;
  w.XMLHttpRequest = class {
    open() {}
    send(b) { sent.push(JSON.parse(b)); this.responseText = JSON.stringify(reply); this.onload(); }
  };
  vm.createContext(w);
  vm.runInContext(`
    function Scene_Map() {}
    function Game_Message() { this.t = []; this.c = []; }
    Game_Message.prototype.allText = function () { return this.t.join('\\n'); };
    Game_Message.prototype.choices = function () { return this.c; };
    Game_Message.prototype.faceName = function () { return ''; };
    function Game_Map() {} Game_Map.prototype.displayName = function () { return 'Village'; };
    function Game_Actor() {} Game_Actor.prototype.name = function () { return 'Harold'; };
    function Bitmap() {} Bitmap.prototype.drawText = function (s) { drawn.push(s); };
    Bitmap.prototype.measureTextWidth = function (s) { return s.length * 10; };
    function Window_Base() { this.contents = new Bitmap(); this.contents.width = 212; }
    Window_Base.prototype.drawText = function (s) { this.contents.drawText(s); };
    Window_Base.prototype.textWidth = function (s) { return s.length * 10; };
    Window_Base.prototype.convertEscapeCharacters = function (s) { return s.replace(/\\\\/g, '\\x1b'); };
    Window_Base.prototype.drawTextEx = function (s) { this.last = s; };
    Window_Base.prototype.resetFontSettings = function () {};
    function Window_Help() { Window_Base.call(this); } Window_Help.prototype = Object.create(Window_Base.prototype);
    function Scene_Boot() {} Scene_Boot.prototype.start = function () {};
    function Game_Player() {} Game_Player.prototype.isThrough = function () { return false; };
    var SceneManager = { n: 0, updateInputData: function () {}, updateScene: function () { this.n++; }, isSceneChanging: function () { return false; }, _scene: { _messageWindow: new Window_Base() } };
    var $dataItems = [null, { id: 1, name: 'Potion', description: 'Heals 50 HP.' }];
    var $dataSystem = { currencyUnit: 'Gold', gameTitle: 'T', elements: [], skillTypes: [], weaponTypes: [], armorTypes: [], equipTypes: [],
      terms: { basic: ['Level'], commands: ['Fight'], params: [], messages: { x: 'Took %1 damage!' } }, variables: ['', 'Coins'], switches: ['', 'Door'] };
    var vars = [0, 7], sw = [false, true];
    var $gameVariables = { value: function (i) { return vars[i]; }, setValue: function (i, v) { vars[i] = v; } };
    var $gameSwitches = { value: function (i) { return sw[i]; }, setValue: function (i, v) { sw[i] = v; } };
    var $gameParty = { _gold: 10, n: 2, gold: function () { return this._gold; }, maxGold: function () { return 99999; }, inBattle: function () { return false; },
      members: function () { return []; }, numItems: function () { return this.n; }, gainItem: function (x, k) { this.n += k; } };
  `, w);
  vm.runInContext(src.replace('__LINK__', () => JSON.stringify(link)).replace('__LANG__', '"ru"').replace('__SWAP__', '{}').replace('__DICT__', () => JSON.stringify(dict)), w);
  return { w, sent, js: s => vm.runInContext(s, w), tick(r) { reply = { ...reply, ...r }; const t = timers.splice(0); t.forEach(f => f()); } };
}

{
  const g = game({
    'Welcome to the\nvillage.': 'Добро пожаловать в нашу деревню', Yes: 'Да', Potion: 'Зелье', 'Heals 50 HP.': 'Лечит 50 ОЗ.',
    'Took %1 damage!': 'Урон: %1!', 'Day %1': 'День %1', Fight: 'Бой', Level: 'Ур.'
  }, 'http://x');
  assert.equal(g.js(`var m = new Game_Message(); m.t = ['Welcome to the', 'village.']; m.allText()`), 'Добро пожаловать в\nнашу деревню');
  assert.equal(g.js(`m.c = ['Yes', 'No']; m.choices().join()`), 'Да,No');
  g.js(`new Window_Base().drawText('  Yes '); new Window_Base().drawText('Day 15'); new Bitmap().drawText('Plugin text')`);
  assert.deepEqual([...g.w.drawn], ['  Да ', 'День 15', 'Plugin text']);
  g.js('new Scene_Boot().start()');
  assert.equal(g.js('$dataItems[1].name + $dataSystem.terms.messages.x + $dataSystem.terms.basic[0]'), 'ЗельеУрон: %1!Ур.');
  g.tick({ want: 'main', tr: [['Plugin text', 'Текст плагина'], ['Gold', 'Золото']], rev: 2, cmds: [{ op: 'set', id: 'gold', value: 500 }, { op: 'freeze', id: 'v1', on: true, value: 3 }, { op: 'speed', value: 4 }, { op: 'item', id: 'i1', value: 9 }] });
  const missed = g.sent.flatMap(x => x.missed || []);
  assert.ok(missed.includes('No') && missed.includes('Plugin text') && missed.includes('Gold'));
  assert.ok(!missed.some(x => /[а-я]/i.test(x)), 'перевод не уходит на перевод');
  assert.equal(g.js('$gameParty._gold + "," + $gameParty.n + "," + $dataSystem.currencyUnit'), '500,9,Золото');
  g.js('vars[1] = 1'); g.tick({ want: 'vars', tr: [], cmds: [] });
  assert.equal(g.js('SceneManager.updateScene(); SceneManager.n'), 4);
  g.tick({});
  assert.deepEqual(JSON.parse(g.js('JSON.stringify(__octopus.state("flags").flags)')), [{ id: 's1', name: 'Door', value: true, frozen: false }]);
}
{
  const g = game({ Yes: 'Да' }, null);
  assert.equal(g.sent.length, 0, 'без программы игра никуда не обращается');
  assert.equal(g.js('typeof __octopus'), 'undefined');
}

// ── Различия MV и MZ ──
function engine(kind, dict) {
  const xhr = [], ticks = [], w = { console, JSON, Math, Object, ticks, clearTimeout() {}, clearInterval() {}, setInterval(f) { ticks.push(f); }, setTimeout() {}, drawn: [], files: {} };
  w.window = w;
  w.document = { title: 'Game', fonts: { check: () => true }, createElement: () => ({ getContext: () => ({ font: '', measureText(s) { return { width: s.length * (/Wide/.test(this.font) ? 100 : 55) }; } }) }) };
  w.XMLHttpRequest = class {
    open(m, u) { this.u = u; }
    send(b) { if (b) { this.b = JSON.parse(b); xhr.push(this); } else { this.responseText = w.files[this.u]; this.onload(); } }
  };
  vm.createContext(w);
  vm.runInContext(`
    var MZ = ${kind === 'mz'};
    String.prototype.format = function () { var a = arguments; return this.replace(/%([0-9]+)/g, function (s, n) { return a[Number(n) - 1]; }); };
    function Bitmap(w, h) { this.width = w || 816; this.height = h || 72; this.fontFace = 'Plain'; this.fontSize = 28; this.textColor = '#fff'; }
    Bitmap.prototype.drawText = function (s) { drawn.push(s); this.drew = this.fontSize; };
    Bitmap.prototype.measureTextWidth = function (s) { return s.length * this.fontSize / 2; };
    Bitmap.prototype._makeFontNameText = function () { return this.fontSize + 'px ' + this.fontFace; };
    function Window_Base() { this.contents = new Bitmap(); this.visible = true; }
    Window_Base.prototype.resetFontSettings = function () { this.contents.fontSize = MZ ? 26 : 28; };
    Window_Base.prototype.convertEscapeCharacters = function (s) { return s.replace(/\\\\/g, '\\x1b').replace(/\\x1bV\\[(\\d+)\\]/gi, function (m, i) { return $gameVariables.value(+i); }); };
    Window_Base.prototype.drawText = function (s) { this.contents.drawText(s); };
    Window_Base.prototype.textWidth = function (s) { return this.contents.measureTextWidth(s); };
    Window_Base.prototype.drawTextEx = function (s) { this.resetFontSettings(); this.size = this.contents.fontSize; this.last = this.convertEscapeCharacters(s); };
    function sub(n) { n.prototype = Object.create(Window_Base.prototype); }
    function Window_Help() { Window_Base.call(this); } sub(Window_Help);
    function Window_Message() { Window_Base.call(this); this.contents.height = 144; } sub(Window_Message);
    Window_Message.prototype.newLineX = MZ
      ? function (state) { return $gameMessage.faceName() ? 144 + 20 : state.rtl ? 0 : 4; }
      : function () { return $gameMessage.faceName() ? 168 : 0; };
    Window_Message.prototype.isTriggered = function () { return false; };
    Window_Message.prototype.updateWait = function () { return false; };
    Window_Message.prototype.canStart = function () { return $gameMessage.t.length > 0; };
    function Window_BattleLog() {} sub(Window_BattleLog); Window_BattleLog.prototype.isFastForward = function () { return false; };
    function Game_BattlerBase() {} Game_BattlerBase.prototype.isAutoBattle = function () { return false; };
    function Game_Message() { this.t = []; this.f = ''; }
    Game_Message.prototype.allText = function () { return this.t.join('\\n'); };
    Game_Message.prototype.faceName = function () { return this.f; };
    Game_Message.prototype.scrollMode = function () { return false; };
    if (MZ) Game_Message.prototype.speakerName = function () { return 'Old man'; };
    function Game_Map() {} Game_Map.prototype.displayName = function () { return ''; };
    Object.assign(Game_Map.prototype, { mapId: function () { return 1; }, width: function () { return 2; }, height: function () { return 1; }, isPassable: function () { return true; }, events: function () { return [ev]; }, event: function (i) { return i === 1 ? ev : null; }, canvasToMapX: function (x) { return x; }, canvasToMapY: function (y) { return y; } });
    var ev = { x: 1, y: 0, _pageIndex: 0, _erased: false, eventId: function () { return 1; }, erase: function () { this._erased = true; }, locate: function (x, y) { this.x = x; this.y = y; } };
    function Game_Actor() {} Game_Actor.prototype.name = function () { return 'Rin'; }; Game_Actor.prototype.makeAutoBattleActions = function () {};
    function Game_Player() {} Game_Player.prototype.isThrough = function () { return false; };
    function Scene_Boot() {} Scene_Boot.prototype.start = function () {};
    function Scene_Base() {} Scene_Base.prototype.initialize = Scene_Base.prototype.start = function () {}; function Scene_MenuBase() {} Scene_MenuBase.prototype = Object.create(Scene_Base.prototype);
    function kid(n) { n.prototype = Object.create(Scene_MenuBase.prototype); } function Scene_Map() {} function Scene_Menu() {} function Scene_Shop() {} function Scene_Gallery() {} [Scene_Menu, Scene_Shop, Scene_Gallery].forEach(kid);
    var goods = null, Input = { isPressed: function () { return true; } }, TouchInput = { x: 5, y: 6, isTriggered: function () { return true; } };
    Scene_Map.prototype.processMapTouch = function () { log.push('walk'); };
    function Game_Action() {} Game_Action.prototype.subject = function () { return { isActor: function () { return true; } }; }; Game_Action.prototype.itemCri = function () { return 0.1; }; Game_Action.prototype.itemEva = function () { return 0.5; };
    function Game_Troop() {} Game_Troop.prototype.goldTotal = function () { return 10; };
    var log = [], presses = 1, moves = 0;
    var SceneManager = { _scene: new Scene_Map(), isSceneChanging: function () { return false; }, updateInputData: function () { presses = 0; }, n: 0, updateScene: function () { this.n++; moves += presses; }, push: function (s) { log.push(s.name); }, prepareNextScene: function (g) { goods = g; } };
    if (MZ) SceneManager.isGameActive = function () { return false; };
    SceneManager._scene._messageWindow = new Window_Message();
    SceneManager._scene.endCommandSelection = function () { log.push('end'); };
    var BattleManager = { _phase: 'input', startTurn: function () { this._phase = 'turn'; }, processAbort: function () { log.push('abort'); } };
    var $dataItems = [null, { id: 1, name: 'Fire', description: 'Heals.' }], $dataActors = [null, { id: 1, name: 'Rin' }, { id: 2, name: 'Thor' }];
    var $dataCommonEvents = [null, { id: 1, name: 'Gallery', list: [1, 2] }, { id: 2, name: '', list: [1, 2] }], $dataMapInfos = [null, { id: 1, name: 'Village' }, { id: 2, name: 'Cave' }];
    var $dataTilesets = [null, { flags: [16, 0, 15] }];
    var $dataSystem = { currencyUnit: 'G', gameTitle: 'Village', elements: [], skillTypes: [], weaponTypes: [], armorTypes: [], equipTypes: [], terms: { basic: [], commands: [], params: [], messages: {} }, variables: ['', 'Secret'], switches: [''] };
    var vars = [0, 'Red key'], sets = 0, fight = false;
    var $gameVariables = { value: function (i) { return vars[i]; }, setValue: function (i, v) { sets++; vars[i] = v; } }, $gameSwitches = { value: function () { return false; } };
    var $gameSelfSwitches = { _data: {}, setValue: function (k, v) { this._data[k] = v; } }, $gameActors = { actor: function (i) { return i === 1 ? hero : null; } };
    var hero = { sk: [], learnSkill: function (i) { this.sk.push(i); }, forgetSkill: function () { this.sk.pop(); }, forceChangeEquip: function (s, i) { this.eq = [s, i && i.name]; }, refresh: function () {} };
    var $gameMap = new Game_Map(); $gameMap._interpreter = { l: null, isRunning: function () { return !!this.l; }, setup: function (l, e) { this.l = l; this.e = e; } };
    var $gamePlayer = { x: 0, y: 0, _direction: 2, _characterName: 'Hero', _characterIndex: 3, locate: function (x, y) { log.push('at' + x + y); }, requestMapReload: function () { log.push('fresh'); }, reserveTransfer: function (m, x, y) { log.push([m, x, y].join()); } }, $gameTemp = { reserveCommonEvent: function (i) { log.push('common' + i); } };
    var foe = { deathStateId: function () { return 1; }, addNewState: function () { log.push('dead'); }, performCollapse: function () {} }, $gameTroop = { aliveMembers: function () { return [foe]; } };
    var $gameParty = { gold: function () { return 1; }, inBattle: function () { return fight; }, members: function () { return [{ actorId: function () { return 1; }, name: function () { return 'Rin'; }, param: function () { return 1; } }]; }, addActor: function (i) { log.push('join' + i); }, numItems: function () { return 0; } };
    var $gameMessage = new Game_Message(), PIXI = { Text: function (s) { this._text = s; } };
    Object.defineProperty(PIXI.Text.prototype, 'text', { get: function () { return this._text; }, set: function (v) { this._text = v; } });
    PIXI.Text.prototype.updateText = function () { this.shown = this._text; };
  `, w);
  vm.runInContext(src.replace('__LINK__', '"x"').replace('__LANG__', '"ru"').replace('__SWAP__', '{}').replace('__DICT__', () => JSON.stringify(dict)), w);
  const js = s => vm.runInContext(s, w);
  const answer = r => { const x = xhr.at(-1); x.responseText = JSON.stringify({ tr: [], rev: 0, cmds: [], want: '', ...r }); x.onload(); };
  js('new Scene_Boot().start()');
  return { w, js, answer, sent: xhr };
}

for (const kind of ['mv', 'mz']) {
  const g = engine(kind, {
    'Long story': 'слово '.repeat(40).trim(), 'First part': 'Первая часть', 'Second\npart': 'Вторая часть', 'Red key': 'Красный ключ', Village: 'Деревня', Cave: 'Пещера', Secret: 'Тайна',
    Fire: 'Огонь', '%1 used %2!': '%1: %2!', 'Old man': 'Старик', 'Help me': 'описание '.repeat(30).trim(), Title: 'Титры', 'Heals.': 'лечит '.repeat(30).trim(), 'Long answer': 'ответ '.repeat(14).trim(), 'Huge answer': 'ответ '.repeat(24).trim(), Shout: '\\{' + 'крик '.repeat(40).trim(), Solid: '字'.repeat(150), Label: 'надпись '.repeat(8).trim(), Gallery: 'Галерея', Thor: 'Тор', "It's\\C[1]you": "Это \\C[1]ты"
  });
  const { js } = g, plain = s => JSON.parse(js(`JSON.stringify(${s})`));
  // Перенос учитывает портрет, и ни одна строка не вылезает за окно
  const size = kind === 'mz' ? 13 : 14, longest = s => Math.max(...s.split('\n').map(l => l.length)) * size;
  const wide = js(`$gameMessage.t = ['Long story']; $gameMessage.allText()`), face = js(`$gameMessage.f = 'Actor1'; $gameMessage.allText()`);
  assert.ok(longest(wide) <= 816 && longest(wide) > 600 && longest(face) <= 816 - (kind === 'mz' ? 164 : 168), kind);
  assert.equal(js(`$gameMessage.f = ''; $gameMessage.t = ['First part', 'Second', 'part']; $gameMessage.allText()`), 'Первая часть\nВторая часть', 'склеенные реплики');
  assert.equal(js(`$gameMessage.t = ['First part', 'Unknown words']; $gameMessage.allText()`), 'First part\nUnknown words', 'половину не переводим');
  assert.equal(js(`var h = new Window_Help(); h.drawTextEx('Help me', 0, 0); h.size < 28 && h.last.split('\\n').length`) > 1, true, 'описание уменьшилось');
  assert.equal(js(`h.drawTextEx('Ok', 0, 0); h.size`), kind === 'mz' ? 26 : 28, 'размер вернулся');
  // Описания в таблицах уже переведены, окно получает готовый перевод и всё равно его переносит
  assert.equal(js(`$dataItems[1].description`), 'лечит '.repeat(30).trim());
  js(`h.drawTextEx($dataItems[1].description, 0, 0)`);
  assert.ok(js(`h.last.split('\\n').every(function (l) { return l.length * h.size / 2 <= 816; })`), 'описание из таблицы влезло в ширину');
  assert.ok(js(`h.last.split('\\n').length * (h.size + 8) <= 74`), 'и в высоту');
  // Длинный ответ в одну строку уменьшается, а размер букв окна потом прежний
  js(`var cw = new Window_Base(); cw.drawTextEx('Long answer', 0, 0)`);
  assert.ok(js(`cw.last.indexOf('\\n') < 0 && cw.last.length * cw.size / 2 <= 816`), 'ответ влез');
  assert.equal(js(`cw.contents.fontSize`), kind === 'mz' ? 26 : 28);
  js(`cw.drawTextEx('Huge answer', 0, 0)`);
  assert.ok(js(`cw.last.split('\\n').every(function (l) { return l.length * cw.size / 2 <= 816; })`), 'совсем длинный перенёсся');
  // Так MV меряет ширину текста: за нижним краем, уменьшать нельзя
  js(`cw.drawTextEx('Long answer', 0, 72)`);
  assert.equal(js(`cw.size`), kind === 'mz' ? 26 : 28, 'замер без уменьшения');
  // Крупные буквы и язык без пробелов
  assert.ok(js(`$gameMessage.t = ['Shout']; $gameMessage.allText()`).split('\n').every(l => l.replace('\\{', '').length * (size + 6) <= 816), 'крупные буквы');
  const solid = js(`$gameMessage.t = ['Solid']; $gameMessage.allText()`);
  assert.ok(longest(solid) <= 816 && solid.replace(/\n/g, '') === '字'.repeat(150), 'без пробелов');
  // Плагин YEP переносит сам: лишние переносы он вырезал бы вместе с пробелом
  assert.equal(js(`$gameMessage.t = ['<WordWrap>Long story']; $gameMessage.allText()`), '<WordWrap>' + 'слово '.repeat(40).trim());
  // Надпись в узком месте: буквы меньше, а не сплющены
  js(`var bm = new Bitmap(); bm.drawText('Label', 0, 0, 500, 36, 'left')`);
  assert.ok(js(`bm.drew`) < 28 && js(`bm.fontSize`) === 28, 'надпись уменьшилась');
  assert.equal(js(`bm.drawText('Label', 0, 0, 1000, 36, 'left'); bm.drew`), 28);
  assert.equal(js(`h.drawTextEx('Got \\\\V[1]', 0, 0); h.last`), 'Got Красный ключ');
  assert.equal(js(`'%1 used %2!'.format('Rin', 'Fire')`), 'Rin: Огонь!');
  assert.equal(js(`'img/%1.png'.format('Fire') + '%1_big'.format('Fire')`), 'img/Fire.pngFire_big', 'пути к файлам не тронуты');
  assert.equal(js(`$dataSystem.gameTitle`), 'Village', 'по названию MV ищет сохранения');
  assert.equal(js(`var b = new Bitmap(); b.fontFace = 'WideFont'; b._makeFontNameText()`), '28px "Segoe UI", WideFont');
  assert.equal(js(`new Bitmap()._makeFontNameText()`), '28px Plain');
  assert.equal(js(`var p = new PIXI.Text('Title'); p.updateText(); p.shown`), 'Титры');
  // Цвет по краям не мешает узнать фразу
  assert.equal(js(`$gameMessage.t = ['\\\\C[2]First part\\\\C[0]']; $gameMessage.allText()`), '\\C[2]Первая часть\\C[0]');
  assert.equal(js(`document.title = 'Village'; ticks.forEach(function (f) { f(); }); document.title`), 'Деревня');
  // Незнакомая реплика ждёт перевода, знакомая нет
  js(`Date.now = function () { return clock; }; var clock = 1000, m = new Window_Message(); $gameMessage.t = ['First part']`);
  assert.equal(js(`m.updateWait()`), false);
  assert.equal(js(`$gameMessage.t = ['Brand new words']; m.updateWait()`), true);
  g.answer({ rev: 1, tr: [['Brand new words', 'Новые слова']] });
  assert.equal(js(`m.updateWait() + $gameMessage.allText()`), 'falseНовые слова');
  // Перевод не пришёл: показываем оригинал, а после второй неудачи не ждём совсем
  assert.equal(js(`var r = []; ['Lost one', 'Lost two', 'Lost three'].forEach(function (s) { $gameMessage.t = [s]; r.push(m.updateWait()); clock += 3000; r.push(m.updateWait(), m.updateWait()); }); r.join()`), 'true,false,false,true,false,false,false,false,false');
  // Ускорение не повторяет нажатия
  g.answer({ cmds: [{ op: 'speed', value: 8 }, { op: 'mode', id: 'background', value: true }, { op: 'mode', id: 'skip', value: true }] });
  assert.equal(js(`SceneManager.updateScene(); moves`), 1);
  assert.equal(js(`new Window_Message().isTriggered()`), true);
  assert.equal(js(`typeof SceneManager.isGameActive === 'function' ? SceneManager.isGameActive() : 'нет'`), kind === 'mz' ? true : 'нет');
  // Команды сцены
  js(`__octopus.run({ op: 'scene', id: 'Scene_Menu' }); __octopus.run({ op: 'scene', id: 'Game_Map' }); __octopus.run({ op: 'common', id: 1 }); __octopus.run({ op: 'teleport', map: 2, x: 3, y: 4 }); __octopus.run({ op: 'join', id: 2 })`);
  js(`var sceneMap = SceneManager._scene; SceneManager._scene = {}; __octopus.run({ op: 'scene', id: 'Scene_Menu' }); __octopus.run({ op: 'list', list: [1] })`);
  assert.deepEqual(plain('[log, $gameMap._interpreter.l]'), [['Scene_Menu', 'common1', '2,3,4', 'join2'], null], 'вне карты экраны и сцены не открываем');
  js(`log = []; fight = true; SceneManager._scene = { endCommandSelection: function () { log.push('end'); } }; __octopus.run({ op: 'win' }); __octopus.run({ op: 'escape' })`);
  assert.deepEqual(plain('[log, BattleManager._phase]'), [['dead', 'end', 'abort'], 'turn']);
  // Карта: где герой, какая страница у события, личные переключатели
  js(`fight = false; SceneManager._scene = sceneMap; log = []`);
  assert.deepEqual(plain(`__octopus.state('map').live`), { id: 1, x: 0, y: 0, dir: 2, sprite: ['Hero', 3], on: true, busy: false, events: [[1, 1, 0, 0, 0]], self: [] });
  js(`[{ op: 'self', map: 1, event: 1, id: 'A', value: true }, { op: 'self', map: 12, event: 1, id: 'B', value: true }, { op: 'watch', ids: ['v1', 'p1', 'p2', 'i1'] }, { op: 'locate', id: 1, x: 4, y: 5 }, { op: 'erase', id: 1 }, { op: 'erase', id: 9 },
    { op: 'list', list: [7], event: 1 }, { op: 'list', list: [8] }, { op: 'reload' }].forEach(__octopus.run)`);
  assert.deepEqual(plain(`(function (s) { return [s.live.events, s.live.self, s.live.busy, s.watch, $gameMap._interpreter.l, log]; })(__octopus.state('events'))`),
    [[[1, 4, 5, 0, 1]], ['1,A'], true, { v1: 'Red key', p1: true, p2: false, i1: 0 }, [7], ['fresh', '1,0,0']], 'идущую сцену второй не перебиваем');
  js(`__octopus.run({ op: 'look', map: 12 })`);
  assert.deepEqual(plain(`__octopus.state('map').live.self`), ['1,B']);
  // Экраны из плагинов и магазин, где всё бесплатно
  js(`__octopus.run({ op: 'scene', id: 'Scene_Shop' })`);
  assert.deepEqual(plain(`[goods, __octopus.state('main').main.screens]`), [[[0, 1, 1, 0]], ['Scene_Gallery']]);
  // Герой: навыки и вещи по одной
  js(`[{ op: 'skill', id: 1, skill: 5, value: true }, { op: 'skill', id: 1, skill: 6, value: true }, { op: 'skill', id: 1, skill: 6, value: false }, { op: 'equip', id: 1, slot: 1, item: 'i1' }, { op: 'skill', id: 99, skill: 1, value: true }].forEach(__octopus.run)`);
  assert.deepEqual(plain(`[hero.sk, hero.eq]`), [[5], [1, 'Огонь']]);
  // Новые режимы: выключены, значит игра считает сама
  const modes = () => plain(`[new Game_Action().itemCri(), new Game_Action().itemEva(), new Game_Troop().goldTotal()]`);
  assert.deepEqual(modes(), [0.1, 0.5, 10]);
  js(`log = []; new Scene_Map().processMapTouch(); ['crit', 'clicktp'].forEach(function (i) { __octopus.run({ op: 'mode', id: i, value: true }); }); __octopus.run({ op: 'mode', id: 'gold', value: 5 }); new Scene_Map().processMapTouch()`);
  assert.deepEqual([modes(), plain('log')], [[1, 0, 50], ['walk', 'at56']]);
  assert.deepEqual(plain(`[__octopus.state('party').others, __octopus.state('vars').vars[0].name]`), [[[2, 'Тор']], 'Тайна']);

  // Автобой: команды выбирает движок, сцена ускорена, а разговор посреди боя человек читает сам
  js(`function Scene_Battle() {} Scene_Battle.prototype.endCommandSelection = function () { log.push('end'); };
    var talk = false, runs = 0, wasTroop = window.$gameTroop, wasScene = SceneManager._scene, wasPhase = BattleManager._phase, wasMake = $gameParty.makeActions;
    $gameTroop = Object.assign(Object.create(wasTroop || {}), { isEventRunning: function () { return talk; } });
    $gameParty.makeActions = function () { log.push('make'); };
    log = []; fight = true; SceneManager._scene = new Scene_Battle(); BattleManager._phase = 'input';
    SceneManager._scene._enemyWindow = { active: true, deactivate: function () { this.active = false; log.push('off'); }, hide: function () {} };
    __octopus.run({ op: 'mode', id: 'skip', value: false }); __octopus.run({ op: 'speed', value: 1 });`);
  const pace = () => js(`var n0 = SceneManager.n; SceneManager.updateScene(); SceneManager.n - n0`), hero = `(function () { var a = new Game_Actor(); a.isActor = function () { return true; }; return a; })()`;
  const auto = () => [pace(), js(`new Window_Message().isTriggered() && new Window_BattleLog().isFastForward()`), js(`Game_BattlerBase.prototype.isAutoBattle.call(${hero})`), js(`Game_BattlerBase.prototype.isAutoBattle.call({})`)];
  assert.deepEqual(auto(), [1, false, false, false]);
  js(`__octopus.run({ op: 'mode', id: 'autobattle', value: true })`);
  assert.deepEqual(plain('[log, BattleManager._phase]'), [['make', 'off', 'end'], 'turn'], 'включили посреди выбора: ход начался');
  assert.deepEqual(auto(), [8, true, true, false], 'враги решают сами, как раньше');
  js('talk = true'); assert.deepEqual(auto().slice(0, 2), [1, false], 'разговор не пролистываем');
  // Полезного действия нет: герой бьёт, а не стоит
  assert.deepEqual(plain(`(function () { var a = ${hero}, hit = []; a.numActions = function () { return 2; }; a.action = function (i) { return { item: function () { return i ? {} : null; }, setAttack: function () { hit.push(i); } }; }; a.makeAutoBattleActions(); return hit; })()`), [0]);
  js(`talk = false; SceneManager._scene = wasScene`); assert.equal(pace(), 1, 'на карте скорость обычная');
  js(`__octopus.run({ op: 'mode', id: 'autobattle', value: false }); fight = false; $gameTroop = wasTroop; BattleManager._phase = wasPhase; $gameParty.makeActions = wasMake; log = []`);

  // Автосохранение: только по просьбе и только когда герой ходит сам
  js(`var busy = false, can = true, walked = 1, log = [], ip = $gameMap._interpreter;
    $gameMessage.isBusy = function () { return busy; }; $gameMessage.clear = function () { busy = false; };
    $gameMap.isEventRunning = function () { return ip.isRunning(); }; ip.l = null; ip._eventId = 0; ip.clear = function () { this.l = null; this._eventId = 0; };
    Object.assign($gamePlayer, { x: 3, y: 4, canMove: function () { return can && !busy && !ip.isRunning() && !this._moveRouteForcing; }, isMoveRouteForcing: function () { return !!this._moveRouteForcing; } });
    $gameParty.steps = function () { return walked; };
    var made = { system: { v: 1 } }, loaded = null, $gameSystem = { _saveCount: 4, onBeforeSave: function () { this._saveCount++; }, onAfterLoad: function () { log.push('after'); }, versionId: function () { return 7; } };
    $dataSystem.versionId = 7;
    var JsonEx = { stringify: JSON.stringify, parse: JSON.parse }, DataManager = { makeSaveContents: function () { return made; }, createGameObjects: function () { log.push('new'); }, extractSaveContents: function (c) { loaded = c; } };
    SceneManager._scene = sceneMap; SceneManager.clearStack = function () {}; SceneManager.goto = function (S) { log.push('goto'); this.next = S; };`);
  const beat = () => js(`ticks.forEach(function (f) { f(); })`), got = () => { g.answer({}); js('ask()'); return g.sent.at(-1).b.copy; };
  js(`var ask = __octopus.poll; clock += 1e7`); beat();
  assert.equal(got(), undefined, 'без галочки копий нет');
  js(`ip.l = [1]; ip._eventId = 1; __octopus.run({ op: 'auto', value: true })`); beat();
  assert.equal(got(), undefined, 'во время сцены не сохраняем');
  js('ip.clear(); SceneManager._scene = {}'); beat();
  assert.equal(got(), undefined, 'в меню не сохраняем');
  js('SceneManager._scene = sceneMap'); beat();
  const first = got();
  assert.deepEqual([JSON.parse(first.data), first.map, first.gold, js('$gameSystem._saveCount')], [{ system: { v: 1 } }, 1, 1, 4]);
  g.sent.at(-1).onerror(); js('ask()');
  assert.equal(g.sent.at(-1).b.copy?.data, first.data, 'связь пропала: копия не потерялась');
  clockUp(); beat(); assert.equal(got(), undefined, 'герой не сделал ни шага: копия была бы такой же');
  js('walked = 9'); beat(); assert.ok(got(), 'прошло время и герой ходил');
  js('walked = 10; clock += 60001'); beat(); assert.equal(got(), undefined, 'ещё рано');
  js('$gameMap.mapId = function () { return 2; }'); beat(); assert.equal(got()?.map, 2, 'новая карта: не ждём пять минут');
  // Игра с необычным сохранением не падает, а говорит об этом
  g.answer({});
  js(`walked = 11; clock += 1e7; DataManager.makeSaveContents = function () { throw new Error('x'); }`); beat();
  assert.deepEqual(got(), { failed: true });
  js(`DataManager.makeSaveContents = function () { return made; }`);

  // Весь текст игры: карты читает сама игра, поэтому её шифрование нам не мешает
  js(`var asked = [], $dataMapInfos = [null, { id: 1 }, { id: 2 }, null, { id: 12 }], $dataTroops = [null, { pages: [{ list: [{ code: 401, parameters: ['Battle cry'] }] }] }], wasMap = window.$dataMap, wasCommon = $dataCommonEvents;
    $dataCommonEvents = [null, { list: [{ code: 101, parameters: ['', 0, 0, 2, '\\\\C[1]Rin\\\\C[0]'] }, { code: 401, parameters: ['Line one'] }, { code: 401, parameters: ['line two'] }, { code: 102, parameters: [['Agree', 'Refuse']] }, { code: 356, parameters: ['Quake 5'] }] }];
    DataManager._mapLoader = 'loader'; DataManager._errors = [];
    DataManager.checkError = function () { if (this._errors.length || this._errorUrl) throw new Error('игра упала'); };
    DataManager.loadDataFile = function (name, src) {
      asked.push([src, this._mapLoader]);
      if (src === 'Map002.json') { this._errors.push({ name: name, src: src }); this._errorUrl = 'data/' + src; return; }
      window[name] = { displayName: 'Harbour', events: [null, { pages: [{ list: [{ code: 401, parameters: ['From ' + src] }, { code: 401, parameters: ['...'] }] }] }] };
    };
    __octopus.run({ op: 'tell' }); __octopus.run({ op: 'tell' })`);
  const heard = [];
  for (let i = 0; i < 400; i++) { beat(); js('DataManager.checkError(); clock += 50'); }
  g.answer({}); js('ask()');
  const lost = g.sent.at(-1).b.told; g.sent.at(-1).onerror(); js('ask()');
  assert.deepEqual(g.sent.at(-1).b.told, lost, 'связь пропала: текст не потерялся');
  heard.push(...lost);
  const all = heard.map(x => x[0]);
  for (const s of ['Line one\nline two', 'Agree', 'Refuse', 'Battle cry', 'Harbour', 'From Map001.json\n...', 'From Map012.json\n...']) assert.ok(all.includes(s), s);
  assert.equal(new Set(all).size, all.length, 'без повторов');
  assert.ok(!all.some(s => /[а-я]/i.test(s) || /Quake/.test(s)), 'переводы и команды не присылаем');
  assert.ok(heard.find(x => x[0] === 'Line one\nline two')[1].includes('Rin'));
  assert.deepEqual([plain('asked'), js('DataManager._mapLoader'), js('window.$dataMap === wasMap')], [[['Map001.json', null], ['Map002.json', null], ['Map012.json', null]], 'loader', true]);
  js('$dataCommonEvents = wasCommon; delete DataManager.loadDataFile');
  g.answer({}); js('ask()'); assert.equal(g.sent.at(-1).b.told, undefined, 'второй раз то же самое не шлём');

  // Возврат копии идёт через пустую сцену: старая карта не должна увидеть новые данные
  js(`log = []; __octopus.run({ op: 'back', data: '{"a":1}' })`);
  assert.deepEqual([plain('log'), js('loaded')], [['goto'], null]);
  js('new SceneManager.next().start()');
  assert.deepEqual([plain('log'), plain('loaded'), js('SceneManager.next === Scene_Map')], [['goto', 'new', 'after', 'goto'], { a: 1 }, true]);
  js(`log = []; __octopus.run({ op: 'back', data: '{"a":' })`);
  assert.deepEqual(plain('log'), [], 'испорченная копия игру не трогает');
  function clockUp() { js('clock += 1e7'); }
}
// Последнее автосохранение видно в меню загрузки самой игры, а её сохранения не тронуты
{
  const head = JSON.stringify({ place: 'Маяк', gold: 5, level: 2 }) + '\n';
  const run = (files, { link = null, plugin = false } = {}) => {
    const ran = [], drawn = [], log = [];
    const fs = { existsSync: d => d === '/g/ob_translation/autosaves', readdirSync: () => Object.keys(files), readFileSync: p => files[p.split('/').pop()] };
    const path = { dirname: p => p.split('/').slice(0, -1).join('/') || '/', join: (...a) => a.join('/') };
    const w = { document: { title: '', body: { appendChild: e => ran.push(e.textContent) }, createElement: () => ({ style: {} }) }, console, setInterval() {}, setTimeout() {}, drawn, log, require: n => ({ fs, path })[n], process: { mainModule: { filename: '/g/www/index.html' } } };
    w.window = w;
    w.XMLHttpRequest = class { open() {} send(b) { w.body = JSON.parse(b); w.req = this; } };
    vm.createContext(w);
    vm.runInContext(`
      function Scene_Map() {} function Scene_Boot() {} Scene_Boot.prototype.start = function () {};
      function Scene_Base() {} Scene_Base.prototype = { initialize: function () {}, start: function () {}, fadeOutAll: function () { log.push('fade'); } };
      function Game_Message() {} Game_Message.prototype = { allText: function () { return ''; }, choices: function () { return []; }, faceName: function () { return ''; } };
      function Game_Map() {} Game_Map.prototype.displayName = function () { return ''; };
      function Game_Actor() {} Game_Actor.prototype.name = function () { return ''; };
      function Game_Player() {} Game_Player.prototype.isThrough = function () { return false; };
      function Bitmap() {} Bitmap.prototype = { drawText: function (s) { drawn.push(s); }, measureTextWidth: function (s) { return s.length; } };
      function Window_Base() { this.contents = new Bitmap(); this.contents.width = 500; }
      Window_Base.prototype = { drawText: function (s) { this.contents.drawText(s); }, textWidth: function (s) { return s.length; }, convertEscapeCharacters: function (s) { return s; }, drawTextEx: function () {}, resetFontSettings: function () {}, resetTextColor: function () {}, changePaintOpacity: function () {}, lineHeight: function () { return 36; } };
      function Window_Help() {} Window_Help.prototype = Object.create(Window_Base.prototype);
      var DataManager = { maxSavefiles: function () { return 20; }, isThisGameFile: function () { return false; }, loadGame: function (n) { log.push('own' + n); return true; }, createGameObjects: function () {}, extractSaveContents: function (c) { log.push(c); } };
      function Window_SavefileList(mode) { Window_Base.call(this); this._mode = mode; this.i = 0; }
      Window_SavefileList.prototype = Object.create(Window_Base.prototype);
      Window_SavefileList.prototype.maxItems = function () { return ${plugin ? '9' : 'DataManager.maxSavefiles()'}; };
      Window_SavefileList.prototype.drawItem = function (i) { DataManager.isThisGameFile(i + 1); drawn.push('own' + (i + 1)); };
      Window_SavefileList.prototype.index = function () { return this.i; };
      Window_SavefileList.prototype.activate = function () { log.push('active'); };
      Window_SavefileList.prototype.itemRectForText = function () { return { x: 0, y: 0, width: 400, height: 100 }; };
      function Scene_Load() { this._listWindow = new Window_SavefileList('load'); } Scene_Load.prototype = Object.create(Scene_Base.prototype);
      Scene_Load.prototype.onSavefileOk = function () { DataManager.loadGame(this._listWindow.index() + 1); };
      function Window_TitleCommand() {} Window_TitleCommand.prototype.isContinueEnabled = function () { return false; };
      var SoundManager = { playLoad: function () { log.push('load'); }, playBuzzer: function () { log.push('buzz'); } };
      var SceneManager = { updateScene: function () {}, isSceneChanging: function () {}, clearStack: function () {}, goto: function () { log.push('goto'); } };
      var JsonEx = { parse: JSON.parse, stringify: JSON.stringify };
    `, w);
    vm.runInContext(src.replace('__LINK__', () => JSON.stringify(link)).replace('__LANG__', '"ru"').replace('__SWAP__', '{}').replace('__DICT__', '{}'), w);
    return { js: s => vm.runInContext(s, w), drawn, log, ran, w };
  };
  const files = { '1700000000000.save': head + '{"old":1}', '1700000300000.save': head + '{"new":1}', 'x.txt': '' }, g = run(files);
  assert.deepEqual([g.js(`new Window_SavefileList('load').maxItems()`), g.js(`new Window_SavefileList('save').maxItems()`), g.js('new Window_TitleCommand().isContinueEnabled()')], [21, 20, true], 'сохраниться поверх копии нельзя');
  g.js(`var s = new Scene_Load(), l = s._listWindow; l.maxItems(); l.drawItem(19); l.drawItem(20)`);
  assert.equal(g.drawn[0], 'own20');
  assert.ok(g.drawn[1] === 'Автосохранение' && /^\d\d\.\d\d \d\d:\d\d$/.test(g.drawn[2]) && g.drawn[3] === 'Маяк', g.drawn.join());
  g.js('l.i = 3; s.onSavefileOk(); l.i = 20; s.onSavefileOk()');
  assert.deepEqual(g.log, ['own4', 'load', 'fade', 'goto'], 'свои места грузит сама игра');
  // Испорченная копия: игра остаётся в меню
  const bad = run({ '1700000300000.save': head + '{"new":' });
  bad.js(`var s = new Scene_Load(); s._listWindow.maxItems(); s._listWindow.i = 20; s.onSavefileOk()`);
  assert.deepEqual(bad.log, ['buzz', 'active']);
  // «Сохранено» говорим, только когда копия появилась на диске
  for (const [written, want] of [[true, ['Сохранено']], [false, []]]) {
    const own = { ...files }, k = run(own, { link: 'http://x' }), answer = () => { k.w.req.responseText = JSON.stringify({ tr: [], rev: 0, cmds: [], want: '' }); k.w.req.onload(); };
    k.js(`var $gameMap = { mapId: function () { return 1; }, displayName: function () { return ''; } }, $dataMapInfos = [], $gameSystem = { _saveCount: 0, onBeforeSave: function () {} }, $gameParty = { inBattle: function () { return false; }, gold: function () { return 1; }, members: function () { return []; } };
      DataManager.makeSaveContents = function () { return { a: 1 }; }; SceneManager._scene = new Scene_Map();`);
    answer(); k.js(`__octopus.run({ op: 'keep' }); __octopus.poll()`);
    assert.ok(k.w.body.copy.data);
    if (written) own['1700000900000.save'] = head + '{"a":1}';
    answer();
    assert.deepEqual(k.ran, want);
  }
  // Копий нет или меню сделал плагин: всё как было
  assert.deepEqual([run({}).js(`[new Window_SavefileList('load').maxItems(), new Window_TitleCommand().isContinueEnabled()].join()`), run(files, { plugin: true }).js(`new Window_SavefileList('load').maxItems()`)], ['20,false', 9]);
}
new vm.Script(readFileSync(new URL('../hooks/twine.js', import.meta.url), 'utf8').replace('__LINK__', 'null').replace('__DICT__', '{}'));
// Несколько языков автора: файл подменяется при загрузке, остальные адреса не тронуты
{
  const got = [], w = { window: null, JSON, Object, Array, Math, setInterval() {}, setTimeout() {}, console };
  w.window = w;
  w.XMLHttpRequest = function () {}; w.XMLHttpRequest.prototype.open = function (m, u, a) { got.push([m, u, a]); };
  vm.createContext(w);
  // Движка тут нет, но подмена обязана встать до всего остального
  try { vm.runInContext(readFileSync(new URL('../hooks/rpgmaker.js', import.meta.url), 'utf8').replace('__LINK__', 'null').replace('__LANG__', '"ru"').replace('__SWAP__', '{"translate-ja-jp.json":"Translate-en-US.json"}').replace('__DICT__', '{}'), w); } catch (e) { assert.equal(e.name, 'ReferenceError'); }
  const x = new w.XMLHttpRequest();
  x.open('GET', 'data/Translate-ja-JP.json'); x.open('GET', 'data/Map001.json?v=1', true); x.open('GET', 'data/Translate-JA-jp.json?a=1');
  assert.deepEqual(got.map(g => g[1]), ['data/Translate-en-US.json', 'data/Map001.json?v=1', 'data/Translate-en-US.json?a=1']);
  assert.equal(got[1][2], true);
}
{
  // QSP: настоящий движок, выдуманная игра. Читы не меняют тип значения и не ломаются на кавычках
  // Это модули, а рядом с ними нет package.json: node надёжно узнаёт их только по .mjs
  const dir = mkdtempSync(join(tmpdir(), 'ob-qsp-')), text = p => readFileSync(new URL(p, import.meta.url), 'utf8');
  const take = async (p, name) => { writeFileSync(join(dir, name), text(p).replaceAll('./qsp-api-BaudLGE0.js', './api.mjs')); return import(pathToFileURL(join(dir, name))); };
  writeFileSync(join(dir, 'api.mjs'), text('../vendor/qsp/qsp-api-BaudLGE0.js'));
  globalThis.window = {};
  const qsp = await take('../hooks/qsp.js', 'qsp.mjs');
  delete globalThis.window;
  const { initQspEngine } = await take('../vendor/qsp/wasm-engine.modern.js', 'engine.mjs');
  rmSync(dir, { recursive: true });
  const wasm = readFileSync(new URL('../vendor/qsp/qsp-engine.wasm', import.meta.url));
  const api = await initQspEngine(new Uint8Array(wasm).buffer, { seed: 1 }), errors = [];
  api.on('error', e => errors.push(e.errorCode));
  const enc = s => [...s].map(c => String.fromCharCode(c.charCodeAt(0) - 5)).join('');
  const open = code => { const l = ['QSPGAME', 'made', enc('No'), enc('1'), enc('start'), '', enc(code), enc('0')].join('\r\n') + '\r\n'; return new Uint8Array(Buffer.from(l, 'utf16le')).buffer; };
  await api.openGame(open("coins = 5 & $who = 'Anna' & w['key'] = 3 & list[2] = 7"));
  await api.restartGame();
  const names = ['coins', 'who', 'w', 'list', 'nothing'], value = n => qsp.rows(api, names).find(r => r.name === n)?.value;
  assert.deepEqual([value('coins'), value('$who'), value("w['key']"), value('list[2]')], [5, 'Anna', 3, 7]);
  const id = n => qsp.rows(api, names).find(r => r.name === n).id;
  for (const [n, v] of [['coins', 99], ['$who', "O'Neil <<coins>>"], ["w['key']", 8], ['list[2]', 1]]) {
    await api.execCode(qsp.assign(id(n), v));
    assert.equal(value(n), v);
  }
  assert.deepEqual(errors, []);
  // Окошки: переставленное стоит рядом с соседом, ни одно не теряется, испорченная запись не мешает
  const look = l => l.map(c => c.panes.map(p => p[0]).join('+')).join(' | ');
  assert.equal(look(qsp.usual()), 'main+acts | view+stats+objs');
  let l = qsp.move(qsp.usual(), 'acts', 'stats', 'top');
  assert.equal(look(l), 'main | view+acts+stats+objs');
  l = qsp.move(l, 'main', 'objs', 'right');
  assert.equal(look(l), 'view+acts+stats+objs | main');
  assert.equal(look(qsp.move(l, 'objs', 'main', 'left')), 'view+acts+stats | objs | main');
  assert.equal(qsp.move(l, 'main', 'main', 'left'), l);
  assert.equal(look(qsp.layout(JSON.stringify(l))), look(l));
  for (const bad of [null, '', '{}', '[]', '[{"size":1,"panes":[["main",1]]}]', JSON.stringify(l).replace('objs', 'main'), JSON.stringify(l).replace(/"size":\d+/, '"size":0')]) assert.equal(look(qsp.layout(bad)), look(qsp.usual()));
  assert.equal(qsp.color(0x3c1e14), '#141e3c');
  assert.equal(qsp.file('.\\img\\Pic.png'), 'img/Pic.png');
}
{
  // В окне QSP вместо числа в строке бывает и слово, у Twine правило прежнее
  const run = own => {
    const box = { console, JSON, Math, Object, setInterval() {}, setTimeout() {}, NodeFilter: {}, document: { title: '' }, said: [], alert: s => box.said.push(s) };
    box.window = box; box.MutationObserver = class { observe() {} };
    if (own) box.obGame = {};
    vm.createContext(box);
    vm.runInContext(readFileSync(new URL('../hooks/twine.js', import.meta.url), 'utf8').replace('__LINK__', 'null').replace('__DICT__', () => JSON.stringify({ '%1 lies here (%2).': 'Здесь лежит %1 (%2).', '%1 and %2': '%1 и %2', Key: 'Ключ', 'Wind blows.': 'Дует ветер.', 'It rains.': 'Идёт дождь.' })), box);
    box.alert('Key lies here (3).'); box.alert('Key lies there.'); box.alert('Tom and Jerry left'); box.alert('Wind blows.It rains. Wind blows.');
    return box.said;
  };
  assert.deepEqual([...run(true)], ['Здесь лежит Ключ (3).', 'Key lies there.', 'Tom and Jerry left', 'Дует ветер.Идёт дождь. Дует ветер.']);
  assert.deepEqual([...run(false)], ['Key lies here (3).', 'Key lies there.', 'Tom and Jerry left', 'Wind blows.It rains. Wind blows.']);
}
{
  // Другое число и заглавные буквы: перевод тот же, программу не спрашиваем
  const g = game({ 'Day 5': 'День 5', Sleep: 'Сон', 'Room 2 of 2': 'Комната 2 из 2' }, 'http://x');
  g.js(`var b = new Bitmap(); ['Day 5', 'Day 6', 'SLEEP', 'Room 3 of 4'].forEach(function (s) { b.drawText(s); })`);
  assert.deepEqual([...g.w.drawn], ['День 5', 'День 6', 'СОН', 'Room 3 of 4']);
  g.tick(); g.tick();
  assert.deepEqual(g.sent.flatMap(x => x.missed || []), ['Room %1 of %2']);
}
{
  // TyranoScript: фраза разбита переносом, перевод показывается один раз и целиком
  const sent = [], timers = [];
  let reply = { tr: [], rev: 0, cmds: [], want: '' };
  const w = { console, JSON, Math, Object, Date, setInterval: f => timers.push(f), setTimeout: f => timers.push(f), clearTimeout() {}, clearInterval(i) { timers[i - 1] = () => {}; },
    document: { title: 'Rain Tale', documentElement: null, head: null, getElementById: () => null }, MutationObserver: class { observe() {} } };
  w.window = w;
  w.XMLHttpRequest = class { open() {} send(b) { sent.push(JSON.parse(b)); this.responseText = JSON.stringify(reply); reply = { ...reply, tr: [], cmds: [] }; this.onload(); } };
  vm.createContext(w);
  vm.runInContext(`var shown = [], jumps = [];
    var TYRANO = { kag: { stat: { f: { hp: 5, met: false, bag: { key: 'red' } }, current_scenario: 'first.ks', map_label: { start: {}, gate: {} } }, variable: { sf: {}, tf: {} }, setSkip: function (v) { this.stat.is_skip = v; },
      ftag: { array_tag: [], current_order_index: 0, nextOrder: function () {}, startTag: function (n, p) { jumps.push([n, p.storage, p.target]); },
        master_tag: { text: { start: function (pm) { shown.push(pm.val); } } } } } };
    function say(list) { var f = TYRANO.kag.ftag; f.array_tag = list.map(function (x) { return x === '[r]' ? { name: 'r', pm: {} } : { name: 'text', pm: { val: x } }; }); f.current_order_index = 0; f.master_tag.text.start({ val: list[0] }); return f.current_order_index; }`, w);
  const src = readFileSync(new URL('../hooks/tyrano.js', import.meta.url), 'utf8');
  vm.runInContext(src.replace('__LINK__', '"http://x"').replace('__LANG__', '"ru"').replace('__DICT__', () => JSON.stringify({ 'The rain began to fall.': 'Пошёл дождь.', 'Day 5': 'День 5' })), w);
  const js = s => vm.runInContext(s, w), plain = s => JSON.parse(js(`JSON.stringify(${s})`)), tick = () => timers.slice().forEach(f => f());
  assert.equal(js(`say(['The rain began', '[r]', 'to fall.'])`), 2, 'остаток фразы второй раз не показываем');
  js(`say(['Day 6'])`);
  assert.deepEqual(plain('shown'), ['Пошёл дождь.', 'День 6']);
  // Код внутри [iscript] приходит той же меткой, его не трогаем
  js(`TYRANO.kag.stat.is_script = true; say(['Day 7']); TYRANO.kag.stat.is_script = false`);
  assert.equal(js('shown[2]'), 'Day 7');
  // Незнакомая реплика ждёт перевод и показывается сразу по-русски
  js(`say(['A new line'])`);
  assert.equal(js('shown.length'), 3);
  assert.ok(sent.some(b => (b.missed || []).includes('A new line')));
  reply = { ...reply, rev: 1, want: 'vars', tr: [['A new line', 'Новая строка']] };
  js('__octopus.run({ op: "none" })'); tick(); tick();
  assert.equal(js('shown[3]'), 'Новая строка');
  assert.deepEqual(plain(`__octopus.state('vars').vars.map(function (x) { return [x.name, x.value]; })`), [['f.hp', 5], ['f.bag.key', 'red']]);
  js(`__octopus.run({ op: 'set', id: '["f","bag","key"]', value: 'blue' }); __octopus.run({ op: 'freeze', id: '["f","hp"]', on: true, value: 99 }); __octopus.run({ op: 'skip', value: true });`);
  tick();
  assert.deepEqual(plain('[TYRANO.kag.stat.f.bag.key, TYRANO.kag.stat.f.hp, TYRANO.kag.stat.is_skip]'), ['blue', 99, true]);
  js(`__octopus.run({ op: 'goto', id: __octopus.state('rooms').rooms[1] })`);
  assert.deepEqual(plain('jumps'), [['jump', 'first.ks', '*gate']]);
}
{
  // Перевод в кнопке TyranoScript: буквы не вразрядку, размер подогнан под место оригинала, чужой текст снова крупный
  const timers = [], font = { wide: true };
  class El {
    constructor(w, text) { Object.assign(this, { nodeType: 1, tagName: 'DIV', w, style: { fontSize: '30px', fontFamily: 'JP', letterSpacing: '', lineHeight: '' }, children: [], offsetLeft: 0, offsetTop: 0 }); this.kids = []; if (text) this.put(text); }
    put(data) { this.kids = [{ nodeType: 3, data, parentNode: this }]; return this.kids[0]; }
    getAttribute() { return ''; }
    get fs() { return parseFloat(this.style.fontSize); }
    get lines() { const s = this.kids.map(k => k.data).join(''), cell = [...s].reduce((n, c) => n + (/[\u3040-\u9fff]/.test(c) || !/OctopusCyr/.test(this.style.fontFamily) && font.wide ? 1 : 0.5), 0); return Math.ceil(cell * this.fs / this.w); }
    get lh() { const l = this.style.lineHeight; return /px/.test(l) ? parseFloat(l) : this.fs * (+l || 1); }
    get offsetHeight() { return this.hide ? 0 : this.lines * this.lh; } get scrollHeight() { return this.offsetHeight; }
    get offsetWidth() { return this.hide ? 0 : this.w; } get clientWidth() { return this.w; } get scrollWidth() { return this.w; }
    getBoundingClientRect() { return { width: this.w }; }
  }
  const body = { nodeType: 1, tagName: 'BODY', children: [], getAttribute: () => '', appendChild() {}, removeChild() {} }, root = { nodeType: 1, tagName: 'HTML', getAttribute: () => '', contains: () => true };
  const w = { console, setInterval() {}, clearInterval() {}, setTimeout: f => timers.push(f), MutationObserver: class { constructor(f) { w.saw = f; } observe() {} takeRecords() {} },
    getComputedStyle: e => ({ display: 'block', overflowY: 'visible', fontFamily: e.style?.fontFamily, fontSize: e.style?.fontSize, letterSpacing: 'normal', lineHeight: e.style?.lineHeight ? e.lh + 'px' : 'normal' }) };
  const walker = e => { const l = (e.kids || []).slice(); return { nextNode: () => l.shift() }; };
  w.window = w;
  w.document = { title: '', body, head: null, documentElement: root, getElementById: () => null, createTreeWalker: walker,
    createElement: n => n === 'canvas' ? { getContext: () => ({ measureText: () => ({ width: font.wide ? 100 : 50 }) }) } : { style: {}, offsetHeight: 100 } };
  vm.createContext(w);
  vm.runInContext(readFileSync(new URL('../hooks/tyrano.js', import.meta.url), 'utf8').replace('__LINK__', 'null').replace('__LANG__', '"ru"').replace('__DICT__', JSON.stringify({ 薬局: 'Аптека', 翌日へ: 'На следующий день' })), w);
  const add = e => { e.parentNode = body; w.saw([{ type: 'childList', addedNodes: [e] }]); }, settle = () => timers.splice(0).forEach(f => f());
  const short = new El(200, '薬局'), long = new El(200, '翌日へ'), late = new El(200, '翌日へ');
  late.hide = true;
  [short, long, late].forEach(add); settle();
  assert.deepEqual([short.kids[0].data, short.style.fontSize, short.style.fontFamily], ['Аптека', '30px', 'OctopusCyr, JP'], 'влезло: размер авторский');
  assert.ok(long.kids[0].data === 'На следующий день' && long.fs < 30 && long.fs >= 18 && long.offsetHeight === 30, 'одна строка на месте одной: ' + long.style.fontSize);
  assert.equal(late.style.fontSize, '30px');
  late.hide = false; settle();
  assert.equal(late.style.fontSize, long.style.fontSize, 'кнопку показали позже');
  // Игра написала в ту же кнопку другое, потом снова прежнее
  const write = s => { const n = long.put(s); w.saw([{ type: 'childList', addedNodes: [n] }]); settle(); };
  write('12'); assert.deepEqual([long.style.fontSize, long.style.lineHeight], ['30px', 1]);
  write('翌日へ'); assert.equal(long.style.fontSize, late.style.fontSize);
}
new vm.Script(readFileSync(new URL('../hooks/electron.js', import.meta.url), 'utf8').replace('__MAIN__', '"main.js"').replace('__LOAD__', ''));
// Игра в окне: сама при запуске на весь экран не уходит, а по нажатию человека может
{
  const win = readFileSync(new URL('../hooks/window.js', import.meta.url), 'utf8');
  const start = env => {
    const calls = [], on = {};
    const w = { Promise, addEventListener: (n, f) => { on[n] = f; }, process: { env }, Element: function () {}, nw: { Window: { get: () => gui } } };
    const gui = { isFullscreen: true, isKioskMode: false, enterFullscreen: () => calls.push('enter'), leaveFullscreen: () => calls.push('leave'), leaveKioskMode: () => calls.push('kiosk') };
    w.window = w; w.Element.prototype.requestFullscreen = () => calls.push('request');
    vm.createContext(w); vm.runInContext(win, w);
    return { calls, on, go() { new w.Element().requestFullscreen(); w.nw.Window.get().enterFullscreen(); } };
  };
  const g = start({ OCTOPUS_WINDOWED: '1' });
  g.go(); assert.deepEqual(g.calls, ['leave']);
  g.on.keydown(); g.go(); assert.deepEqual(g.calls, ['leave', 'request', 'enter']);
  const off = start({}); off.go(); assert.deepEqual(off.calls, ['request', 'enter']);
  // Обычный браузер без process: молчим
  const bare = { addEventListener() { throw new Error('лишнее'); } }; bare.window = bare; vm.createContext(bare); vm.runInContext(win, bare);
}
// Игра в одном архиве: движок загружается позже нас
{
  const wait = readFileSync(new URL('../hooks/packed.js', import.meta.url), 'utf8');
  for (const late of [false, true]) {
    const timers = new Set(), w = { ran: 0 };
    w.window = w;
    w.setInterval = f => (timers.add(f), f);
    w.clearInterval = f => timers.delete(f);
    vm.createContext(w);
    const js = wait.replace('__PLAY__', () => 'window.ran++;'), step = () => [...timers].forEach(f => f());
    vm.runInContext(js, w); vm.runInContext(js, w);
    assert.equal(timers.size, 1);
    step(); assert.equal(w.ran, 0);
    vm.runInContext('function Scene_Boot() {} var SceneManager = { _scene: null, _nextScene: null };', w);
    step(); assert.equal(w.ran, 0);
    vm.runInContext(late ? 'SceneManager._scene = {}' : 'SceneManager._nextScene = new Scene_Boot()', w);
    step(); step(); assert.deepEqual([w.ran, timers.size], [1, 0]);
  }
  // Первая сцена уже прошла: базу переводим сразу, а в обычной игре ждём её начала
  for (const packed of [false, true]) {
    const g = game({ Potion: 'Зелье' }, null, packed);
    assert.equal(g.js('$dataItems[1].name'), packed ? 'Зелье' : 'Potion');
  }
}
console.log('hooks ok');
