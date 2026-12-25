'use strict';
/* Команды событий RPG Maker MV и MZ: названия, поля для правки, понятное описание. */
let N = {};
const NAMES0 = { switches: [], vars: [], etypes: [], items: [], weapons: [], armors: [], skills: [], states: [], actors: [], classes: [], troops: [], commons: [], anims: [], maps: [] };
/** Название по номеру: у переключателей это список, у остального пары. */
function called(kind, i) {
  const l = N[kind] || [], n = kind === 'switches' || kind === 'vars' ? l[i] : l.find(x => x[0] === i)?.[1];
  return n || NO + i;
}
const choices = kind => (kind === 'switches' || kind === 'vars' ? (N[kind] || []).map((n, i) => [i, n]).slice(1) : (N[kind] || [])).map(x => [x[0], `${x[0]}. ${x[1] || tx`без названия`}`]);

const ON = [[0, tx`включить`], [1, tx`выключить`]], PM = [[0, tx`прибавить`], [1, tx`отнять`]], CV = [[0, tx`число`], [1, tx`из переменной`]], WAIT = tx`Ждать окончания`, TILES = tx`Клетка`;
const FACE = [[0, tx`не менять`], [2, tx`вниз`], [4, tx`влево`], [6, tx`вправо`], [8, tx`вверх`]], ONE = [[0, tx`герой или весь отряд`], [1, tx`герой из переменной`]], WHO = [[-1, tx`Герой`], [0, tx`Это событие`]];
const F = {
  n: (t, p) => ({ t, p, k: 'n' }), s: (t, p) => ({ t, p, k: 's' }), b: (t, p) => ({ t, p, k: 'b' }), e: (t, p, list) => ({ t, p, k: 'e', list }), of: (t, p, kind) => ({ t, p, k: 'of', kind })
};
const amount = (t, p) => a => a[p - 1] ? [F.of(tx`${t} из переменной`, p, 'vars')] : [F.n(t, p)];
const both = (...f) => a => f.flatMap(x => typeof x === 'function' ? x(a) : [x]);
const sound = [F.s(tx`Файл`, '0.name'), F.n(tx`Громкость`, '0.volume'), F.n(tx`Высота`, '0.pitch'), F.n(tx`Панорама`, '0.pan')];
const target = [F.e(tx`Кому`, 0, ONE), a => a[0] ? [F.of(tx`Переменная`, 1, 'vars')] : [F.n(tx`Номер героя, 0 — весь отряд`, 1)]];
const COND = {
  0: [F.of(tx`Переключатель`, 1, 'switches'), F.e(tx`Равен`, 2, [[0, tx`включён`], [1, tx`выключен`]])],
  1: a => [F.of(tx`Переменная`, 1, 'vars'), F.e(tx`Сравнение`, 4, [[0, '='], [1, '≥'], [2, '≤'], [3, '>'], [4, '<'], [5, '≠']]), F.e(tx`С чем`, 2, CV), a[2] ? F.of(tx`Другая переменная`, 3, 'vars') : F.n(tx`Число`, 3)],
  2: [F.e(tx`Личный переключатель`, 1, ['A', 'B', 'C', 'D'].map(c => [c, c])), F.e(tx`Равен`, 2, [[0, tx`включён`], [1, tx`выключен`]])],
  3: [F.n(tx`Секунды`, 1), F.e(tx`Сравнение`, 2, [[0, '≥'], [1, '≤']])],
  4: [F.of(tx`Герой`, 1, 'actors'), F.e(tx`Условие`, 2, [[0, tx`в отряде`], [1, tx`имя`], [2, tx`класс`], [3, tx`навык`], [4, tx`оружие`], [5, tx`броня`], [6, tx`состояние`]]), F.s(tx`Имя или номер`, 3)],
  7: [F.n(tx`Денег`, 1), F.e(tx`Сравнение`, 2, [[0, '≥'], [1, '≤'], [2, '<']])],
  8: [F.of(tx`Предмет`, 1, 'items')], 9: [F.of(tx`Оружие`, 1, 'weapons'), F.b(tx`Считая надетое`, 2)], 10: [F.of(tx`Броня`, 1, 'armors'), F.b(tx`Считая надетое`, 2)],
  11: [F.s(tx`Кнопка`, 1)], 12: [F.s(tx`Скрипт`, 1)]
};
// код: [название, цвет, поля, начальные значения]
const CMD = {
  101: [tx`Реплика`, 'say', [F.s(tx`Портрет`, 0), F.n(tx`Номер портрета`, 1), F.e(tx`Фон`, 2, [[0, tx`окно`], [1, tx`затемнение`], [2, tx`прозрачный`]]), F.e(tx`Место`, 3, [[0, tx`сверху`], [1, tx`посередине`], [2, tx`снизу`]])], ['', 0, 0, 2, '']],
  102: [tx`Выбор`, 'say', [F.n(tx`Ответ при отмене, −1 — нельзя отменить`, 1), F.n(tx`Выбран сразу`, 2)], [[tx`Да`, tx`Нет`], 1, 0, 2, 0]],
  103: [tx`Ввод числа`, 'say', [F.of(tx`В переменную`, 0, 'vars'), F.n(tx`Цифр`, 1)], [1, 1]],
  104: [tx`Выбор предмета`, 'say', [F.of(tx`В переменную`, 0, 'vars'), F.n(tx`Вид предметов`, 1)], [1, 2]],
  105: [tx`Титры`, 'say', [F.n(tx`Скорость`, 0), F.b(tx`Нельзя ускорить`, 1)], [2, false]],
  108: [tx`Заметка автора`, 'other', [], ['']],
  111: [tx`Если`, 'flow', a => [F.e(tx`Что проверить`, 0, [[0, tx`переключатель`], [1, tx`переменная`], [2, tx`личный переключатель`], [3, tx`таймер`], [4, tx`герой`], [7, tx`деньги`], [8, tx`предмет`], [9, tx`оружие`], [10, tx`броня`], [11, tx`кнопка`], [12, tx`скрипт`]]), ...(typeof COND[a[0]] === 'function' ? COND[a[0]](a) : COND[a[0]] || [])], [0, 1, 0]],
  112: [tx`Повторять`, 'flow', [], []], 113: [tx`Прервать повтор`, 'flow', [], []], 115: [tx`Закончить событие`, 'flow', [], []],
  117: [tx`Общее событие`, 'flow', [F.of(tx`Событие`, 0, 'commons')], [1]], 118: [tx`Метка`, 'flow', [F.s(tx`Имя`, 0)], ['']], 119: [tx`Перейти к метке`, 'flow', [F.s(tx`Имя`, 0)], ['']],
  121: [tx`Переключатель`, 'data', [F.of(tx`С`, 0, 'switches'), F.of(tx`По`, 1, 'switches'), F.e(tx`Действие`, 2, ON)], [1, 1, 0]],
  122: [tx`Переменная`, 'data', a => [F.of(tx`С`, 0, 'vars'), F.of(tx`По`, 1, 'vars'), F.e(tx`Действие`, 2, [[0, '='], [1, '+'], [2, '−'], [3, '×'], [4, '÷'], [5, tx`остаток`]]), F.e(tx`Чем`, 3, [[0, tx`число`], [1, tx`переменная`], [2, tx`случайное`], [3, tx`данные игры`], [4, tx`скрипт`]]),
    ...(a[3] === 1 ? [F.of(tx`Переменная`, 4, 'vars')] : a[3] === 2 ? [F.n(tx`От`, 4), F.n(tx`До`, 5)] : a[3] === 3 ? [F.n(tx`Данные`, 4), F.n(tx`Номер`, 5), F.n(tx`Что именно`, 6)] : a[3] === 4 ? [F.s(tx`Скрипт`, 4)] : [F.n(tx`Число`, 4)])], [1, 1, 0, 0, 0]],
  123: [tx`Личный переключатель`, 'data', [F.e(tx`Какой`, 0, ['A', 'B', 'C', 'D'].map(c => [c, c])), F.e(tx`Действие`, 1, ON)], ['A', 0]],
  124: [tx`Таймер`, 'data', [F.e(tx`Действие`, 0, [[0, tx`запустить`], [1, tx`остановить`]]), F.n(tx`Секунды`, 1)], [0, 60]],
  125: [tx`Деньги`, 'data', both(F.e(tx`Действие`, 0, PM), F.e(tx`Сколько`, 1, CV), amount(tx`Сумма`, 2)), [0, 0, 100]],
  126: [tx`Предмет`, 'data', both(F.of(tx`Предмет`, 0, 'items'), F.e(tx`Действие`, 1, PM), F.e(tx`Сколько`, 2, CV), amount(tx`Количество`, 3)), [1, 0, 0, 1]],
  127: [tx`Оружие`, 'data', both(F.of(tx`Оружие`, 0, 'weapons'), F.e(tx`Действие`, 1, PM), F.e(tx`Сколько`, 2, CV), amount(tx`Количество`, 3), F.b(tx`Считая надетое`, 4)), [1, 0, 0, 1, false]],
  128: [tx`Броня`, 'data', both(F.of(tx`Броня`, 0, 'armors'), F.e(tx`Действие`, 1, PM), F.e(tx`Сколько`, 2, CV), amount(tx`Количество`, 3), F.b(tx`Считая надетое`, 4)), [1, 0, 0, 1, false]],
  129: [tx`Состав отряда`, 'data', [F.of(tx`Герой`, 0, 'actors'), F.e(tx`Действие`, 1, [[0, tx`добавить`], [1, tx`убрать`]]), F.b(tx`Начать с первого уровня`, 2)], [1, 0, false]],
  132: [tx`Музыка боя`, 'other', sound], 133: [tx`Музыка победы`, 'other', sound], 139: [tx`Музыка поражения`, 'other', sound], 140: [tx`Музыка транспорта`, 'other'], 138: [tx`Цвет окон`, 'other'],
  134: [tx`Доступ к сохранению`, 'data', [F.e(tx`Доступ`, 0, [[0, tx`запретить`], [1, tx`разрешить`]])], [1]], 135: [tx`Доступ к меню`, 'data', [F.e(tx`Доступ`, 0, [[0, tx`запретить`], [1, tx`разрешить`]])], [1]],
  136: [tx`Случайные бои`, 'data', [F.e(tx`Доступ`, 0, [[0, tx`выключить`], [1, tx`включить`]])], [0]], 137: [tx`Доступ к строю`, 'data', [F.e(tx`Доступ`, 0, [[0, tx`запретить`], [1, tx`разрешить`]])], [1]],
  201: [tx`Перенос героя`, 'move', a => [F.e(tx`Как задано место`, 0, [[0, tx`точно`], [1, tx`из переменных`]]), ...(a[0] ? [F.of(tx`Карта`, 1, 'vars'), F.of('X', 2, 'vars'), F.of('Y', 3, 'vars')] : [F.of(tx`Карта`, 1, 'maps'), F.n('X', 2), F.n('Y', 3)]), F.e(tx`Смотрит`, 4, FACE), F.e(tx`Затемнение`, 5, [[0, tx`чёрное`], [1, tx`белое`], [2, tx`нет`]])], [0, 1, 0, 0, 0, 0]],
  202: [tx`Место транспорта`, 'move'], 203: [tx`Переставить событие`, 'move', [F.n(tx`Событие, 0 — это`, 0), F.e(tx`Как`, 1, [[0, tx`точно`], [1, tx`из переменных`], [2, tx`обмен с событием`]]), F.n('X', 2), F.n('Y', 3), F.e(tx`Смотрит`, 4, FACE)], [0, 0, 0, 0, 0]],
  204: [tx`Сдвинуть карту`, 'move', [F.e(tx`Куда`, 0, FACE.slice(1)), F.n(tx`Клеток`, 1), F.n(tx`Скорость`, 2)], [2, 1, 4]], 205: [tx`Движение`, 'move', [F.n(tx`Кто: −1 герой, 0 это событие`, 0), F.b(tx`Повторять`, '1.repeat'), F.b(tx`Пропускать, если нельзя`, '1.skippable'), F.b(WAIT, '1.wait')]], 206: [tx`Сесть или сойти`, 'move', [], []],
  211: [tx`Видимость героя`, 'other', [F.e(tx`Герой`, 0, [[0, tx`невидим`], [1, tx`видим`]])], [1]], 216: [tx`Видимость спутников`, 'other', [F.e(tx`Спутники`, 0, [[0, tx`видны`], [1, tx`скрыты`]])], [0]], 217: [tx`Собрать спутников`, 'other', [], []],
  212: [tx`Анимация`, 'other', [F.n(tx`На ком: −1 герой, 0 это событие`, 0), F.of(tx`Анимация`, 1, 'anims'), F.b(WAIT, 2)], [-1, 1, false]], 213: [tx`Значок над головой`, 'other', [F.n(tx`Над кем: −1 герой, 0 это событие`, 0), F.n(tx`Значок`, 1), F.b(WAIT, 2)], [-1, 1, false]], 214: [tx`Стереть это событие`, 'data', [], []],
  221: [tx`Затемнить экран`, 'other', [], []], 222: [tx`Вернуть экран`, 'other', [], []], 223: [tx`Оттенок экрана`, 'other', [F.n(tx`Красный`, '0.0'), F.n(tx`Зелёный`, '0.1'), F.n(tx`Синий`, '0.2'), F.n(tx`Серый`, '0.3'), F.n(tx`Кадры`, 1), F.b(WAIT, 2)], [[0, 0, 0, 0], 60, true]],
  224: [tx`Вспышка`, 'other', [F.n(tx`Кадры`, 1), F.b(WAIT, 2)], [[255, 255, 255, 170], 60, true]], 225: [tx`Тряска`, 'other', [F.n(tx`Сила`, 0), F.n(tx`Скорость`, 1), F.n(tx`Кадры`, 2), F.b(WAIT, 3)], [5, 5, 60, true]], 230: [tx`Пауза`, 'other', [F.n(tx`Кадры, 60 в секунде`, 0)], [60]],
  231: [tx`Показать картинку`, 'other', [F.n(tx`Номер`, 0), F.s(tx`Файл`, 1), F.e(tx`Точка`, 2, [[0, tx`левый верхний угол`], [1, tx`центр`]]), F.n('X', 4), F.n('Y', 5), F.n(tx`Ширина, %`, 6), F.n(tx`Высота, %`, 7), F.n(tx`Непрозрачность, 0–255`, 8)], [1, '', 0, 0, 0, 0, 100, 100, 255, 0]],
  232: [tx`Сдвинуть картинку`, 'other', [F.n(tx`Номер`, 0), F.n('X', 4), F.n('Y', 5), F.n(tx`Ширина, %`, 6), F.n(tx`Высота, %`, 7), F.n(tx`Непрозрачность, 0–255`, 8), F.n(tx`Кадры`, 10), F.b(WAIT, 11)]], 233: [tx`Вращать картинку`, 'other', [F.n(tx`Номер`, 0), F.n(tx`Скорость`, 1)]], 234: [tx`Оттенок картинки`, 'other', [F.n(tx`Номер`, 0), F.n(tx`Кадры`, 2), F.b(WAIT, 3)]], 235: [tx`Убрать картинку`, 'other', [F.n(tx`Номер`, 0)], [1]],
  236: [tx`Погода`, 'other', [F.e(tx`Какая`, 0, [['none', tx`ясно`], ['rain', tx`дождь`], ['storm', tx`гроза`], ['snow', tx`снег`]]), F.n(tx`Сила`, 1), F.n(tx`Кадры`, 2), F.b(WAIT, 3)], ['rain', 5, 60, true]],
  241: [tx`Музыка`, 'other', sound, [{ name: '', volume: 90, pitch: 100, pan: 0 }]], 242: [tx`Заглушить музыку`, 'other', [F.n(tx`Секунды`, 0)], [2]], 243: [tx`Запомнить музыку`, 'other', [], []], 244: [tx`Вернуть музыку`, 'other', [], []], 245: [tx`Фоновый звук`, 'other', sound, [{ name: '', volume: 90, pitch: 100, pan: 0 }]], 246: [tx`Заглушить фоновый звук`, 'other', [F.n(tx`Секунды`, 0)], [2]],
  249: [tx`Мелодия`, 'other', sound], 250: [tx`Звук`, 'other', sound, [{ name: '', volume: 90, pitch: 100, pan: 0 }]], 251: [tx`Остановить звуки`, 'other', [], []], 261: [tx`Видео`, 'other', [F.s(tx`Файл`, 0)], ['']],
  281: [tx`Название карты`, 'other', [F.e(tx`Показ`, 0, [[0, tx`включить`], [1, tx`выключить`]])]], 282: [tx`Сменить набор тайлов`, 'other', [F.n(tx`Номер`, 0)]], 283: [tx`Фон боя`, 'other', [F.s(tx`Низ`, 0), F.s(tx`Верх`, 1)]], 284: [tx`Задний план`, 'other', [F.s(tx`Файл`, 0)]], 285: [tx`Узнать о клетке`, 'data'],
  301: [tx`Бой`, 'move', a => [F.e(tx`Кто`, 0, [[0, tx`точно`], [1, tx`из переменной`], [2, tx`как в случайном бою`]]), ...(a[0] === 2 ? [] : [F.of(tx`Враги`, 1, a[0] ? 'vars' : 'troops')]), F.b(tx`Можно сбежать`, 2), F.b(tx`Можно проиграть`, 3)], [0, 1, true, false]],
  302: [tx`Магазин`, 'move', [F.e(tx`Вид товара`, 0, [[0, tx`предмет`], [1, tx`оружие`], [2, tx`броня`]]), F.n(tx`Номер товара`, 1), F.e(tx`Цена`, 2, [[0, tx`обычная`], [1, tx`своя`]]), F.n(tx`Своя цена`, 3), F.b(tx`Только покупка`, 4)], [0, 1, 0, 0, false]],
  303: [tx`Ввод имени`, 'move', [F.of(tx`Герой`, 0, 'actors'), F.n(tx`Букв`, 1)], [1, 8]],
  311: ['HP', 'data', both(...target, F.e(tx`Действие`, 2, PM), F.e(tx`Сколько`, 3, CV), amount(tx`Значение`, 4), F.b(tx`Может погибнуть`, 5)), [0, 0, 0, 0, 100, false]], 312: ['MP', 'data', both(...target, F.e(tx`Действие`, 2, PM), F.e(tx`Сколько`, 3, CV), amount(tx`Значение`, 4)), [0, 0, 0, 0, 100]], 326: ['TP', 'data', both(...target, F.e(tx`Действие`, 2, PM), F.e(tx`Сколько`, 3, CV), amount(tx`Значение`, 4)), [0, 0, 0, 0, 10]],
  313: [tx`Состояние`, 'data', both(...target, F.e(tx`Действие`, 2, [[0, tx`наложить`], [1, tx`снять`]]), F.of(tx`Состояние`, 3, 'states')), [0, 0, 1, 1]], 314: [tx`Полное лечение`, 'data', both(...target), [0, 0]],
  315: [tx`Опыт`, 'data', both(...target, F.e(tx`Действие`, 2, PM), F.e(tx`Сколько`, 3, CV), amount(tx`Значение`, 4), F.b(tx`Сообщить`, 5)), [0, 0, 0, 0, 100, false]], 316: [tx`Уровень`, 'data', both(...target, F.e(tx`Действие`, 2, PM), F.e(tx`Сколько`, 3, CV), amount(tx`Значение`, 4), F.b(tx`Сообщить`, 5)), [0, 0, 0, 0, 1, false]],
  317: [tx`Характеристика`, 'data', both(...target, F.e(tx`Какая`, 2, [tx`Макс. HP`, tx`Макс. MP`, tx`Атака`, tx`Защита`, tx`Маг. атака`, tx`Маг. защита`, tx`Ловкость`, tx`Удача`].map((n, i) => [i, n])), F.e(tx`Действие`, 3, PM), F.e(tx`Сколько`, 4, CV), amount(tx`Значение`, 5)), [0, 1, 2, 0, 0, 10]],
  318: [tx`Навык`, 'data', both(...target, F.e(tx`Действие`, 2, [[0, tx`выучить`], [1, tx`забыть`]]), F.of(tx`Навык`, 3, 'skills')), [0, 1, 0, 1]], 319: [tx`Снаряжение`, 'data', [F.of(tx`Герой`, 0, 'actors'), F.n(tx`Место`, 1), F.n(tx`Номер вещи, 0 — снять`, 2)], [1, 1, 0]],
  320: [tx`Имя героя`, 'data', [F.of(tx`Герой`, 0, 'actors'), F.s(tx`Имя`, 1)], [1, '']], 321: [tx`Класс героя`, 'data', [F.of(tx`Герой`, 0, 'actors'), F.of(tx`Класс`, 1, 'classes'), F.b(tx`Сохранить опыт`, 2)], [1, 1, false]], 322: [tx`Внешность героя`, 'data', [F.of(tx`Герой`, 0, 'actors'), F.s(tx`Фигурка`, 1), F.n(tx`Номер`, 2), F.s(tx`Портрет`, 3), F.n(tx`Номер`, 4), F.s(tx`В бою`, 5)]], 323: [tx`Внешность транспорта`, 'other'], 324: [tx`Прозвище`, 'data', [F.of(tx`Герой`, 0, 'actors'), F.s(tx`Прозвище`, 1)]], 325: [tx`Описание героя`, 'data', [F.of(tx`Герой`, 0, 'actors'), F.s(tx`Описание`, 1)]],
  331: [tx`HP врага`, 'data'], 332: [tx`MP врага`, 'data'], 333: [tx`Состояние врага`, 'data'], 334: [tx`Лечение врага`, 'data'], 335: [tx`Появление врага`, 'data'], 336: [tx`Превращение врага`, 'data'], 337: [tx`Анимация на враге`, 'other'], 339: [tx`Приказ в бою`, 'data'], 340: [tx`Прервать бой`, 'move', [], []], 342: [tx`TP врага`, 'data'],
  351: [tx`Открыть меню`, 'move', [], []], 352: [tx`Открыть сохранение`, 'move', [], []], 353: [tx`Конец игры`, 'move', [], []], 354: [tx`В главное меню`, 'move', [], []], 355: [tx`Скрипт`, 'other', [], ['']], 356: [tx`Команда плагина`, 'other', [F.s(tx`Команда`, 0)], ['']], 357: [tx`Команда плагина`, 'other', [F.s(tx`Плагин`, 0), F.s(tx`Команда`, 1)]]
};
const ADD = [[tx`Разговор`, [101, 102, 103, 105, 108]], [tx`Ход события`, [111, 112, 113, 115, 117, 118, 119, 230]], [tx`Переключатели и переменные`, [121, 122, 123, 124]], [tx`Отряд и вещи`, [125, 126, 127, 128, 129, 311, 312, 313, 314, 315, 316, 317, 318, 321]],
  [tx`Перемещение и бой`, [201, 203, 206, 301, 302, 303]], [tx`Экран и звук`, [221, 222, 223, 224, 225, 231, 235, 236, 212, 213, 241, 245, 250, 261]], [tx`Доступ и экраны игры`, [134, 135, 136, 351, 352, 354, 214]], [tx`Скрипт`, [355, 356]]];

// Продолжение команды лежит отдельными строками: текст реплики, шаги маршрута
const TAIL = { 101: 401, 105: 405, 108: 408, 205: 505, 302: 605, 355: 655, 357: 657 }, LAST = { 102: 404, 111: 412, 112: 413, 301: 604 };
const cmd = (code, indent, parameters = []) => ({ code, indent, parameters });
/** Где кончается команда вместе с её ветками. */
function stop(list, i) {
  const c = list[i], tail = TAIL[c.code], last = LAST[c.code];
  let j = i + 1;
  if (tail) { while (list[j]?.code === tail) j++; return j; }
  if (!last || (c.code === 301 && (list[j]?.code !== 601 || list[j].indent !== c.indent))) return j;
  while (j < list.length && !(list[j].code === last && list[j].indent === c.indent)) j++;
  return Math.min(j + 1, list.length);
}
const tailText = (list, i) => list.slice(i + 1, stop(list, i)).map(c => c.parameters[0]).join('\n');
const fieldsOf = (code, p) => { const f = CMD[code]?.[2]; return !f ? null : typeof f === 'function' ? f(p) : f.flatMap(x => typeof x === 'function' ? x(p) : [x]); };
const at = (p, path) => String(path).split('.').reduce((o, k) => o?.[k], p);
function setAt(p, path, v) { const k = String(path).split('.'), l = k.pop(); let o = p; for (const x of k) o = o[x] ??= {}; o[l] = v; }
function show(f, v) {
  if (f.k === 'of') return called(f.kind, v);
  if (f.k === 'e') return f.list.find(x => x[0] === v)?.[1] ?? v;
  return v;
}
/** Команда одной строкой, как прочитал бы человек. */
function tell(list, i, tr) {
  const c = list[i], p = c.parameters, d = CMD[c.code];
  const range = kind => p[0] === p[1] ? tx`«${called(kind, p[0])}»` : `${p[0]}–${p[1]}`;
  switch (c.code) {
    case 0: return '◆';
    case 101: { const t = tailText(list, i); return `${p[4] ? tr(p[4]) + ': ' : ''}${tr(t) || tx`пустая реплика`}`; }
    case 102: return tx`Выбор: ${(p[0] || []).map(tr).join(' / ')}`;
    case 105: return tx`Титры: ${tr(tailText(list, i))}`;
    case 108: return '// ' + [p[0], ...list.slice(i + 1, stop(list, i)).map(x => x.parameters[0])].join('\n');
    case 111: { const [first, ...rest] = fieldsOf(111, p); return tx`Если ${show(first, p[0])} ${rest.map(f => f.k === 'b' ? '' : show(f, at(p, f.p))).join(' ')}`; }
    case 121: return tx`Переключатель ${range('switches')} ${p[2] ? tx`выключить` : tx`включить`}`;
    case 122: return tx`Переменная ${range('vars')} ${['=', '+', '−', '×', '÷', tx`остаток от`][p[2]]} ${p[3] === 1 ? tx`«${called('vars', p[4])}»` : p[3] === 2 ? tx`случайное от ${p[4]} до ${p[5]}` : p[3] === 3 ? tx`данные игры` : p[4]}`;
    case 201: return p[0] ? tx`Перенос героя: место из переменных` : tx`Перенос героя: ${called('maps', p[1])} (${p[2]}, ${p[3]})`;
    case 205: return tx`Движение: ${WHO.find(x => x[0] === p[0])?.[1] || tx`событие ${p[0]}`}, шагов ${Math.max(0, (p[1]?.list?.length || 1) - 1)}`;
    case 355: return tx`Скрипт: ${[p[0], ...list.slice(i + 1, stop(list, i)).map(x => x.parameters[0])].join('\n')}`;
    case 402: return tx`Ответ «${tr(p[1])}»`; case 403: return tx`Отмена`; case 411: return tx`Иначе`; case 404: case 412: case 604: return tx`Конец`; case 413: return tx`Повторить сначала`;
    case 601: return tx`Победа`; case 602: return tx`Побег`; case 603: return tx`Поражение`;
  }
  if (!d) return tx`Команда ${c.code}`;
  const f = fieldsOf(c.code, p) || [];
  return d[0] + (f.length ? ': ' + f.filter(x => x.k !== 'b' || at(p, x.p)).map(x => x.k === 'b' ? x.t.toLowerCase() : x.k === 'n' && x.t.length < 24 && f.length > 1 ? `${x.t.toLowerCase()} ${at(p, x.p)}` : show(x, at(p, x.p))).filter(x => x !== '' && x !== undefined).join(', ') : '');
}
const tint = code => CMD[code]?.[1] || ([402, 403, 411, 601, 602, 603].includes(code) ? 'flow' : 'end');

/** Окно с полями. fields(значения) зовём заново, когда выбор меняет состав полей. */
function form(title, vals, fields, yes = tx`Готово`) {
  const v = structuredClone(vals), box = $('#form-f'), dlg = $('#form');
  const draw = () => {
    box.innerHTML = fields(v).map((f, i) => {
      if (f.k === 'p') return `<p>${f.t}</p>`;
      const x = at(v, f.p), list = f.k === 'of' ? choices(f.kind) : f.list;
      if (f.k === 'b') return `<label class="chk"><input type="checkbox" data-i="${i}" ${x ? 'checked' : ''}>${f.t}</label>`;
      if (f.k === 'ta') return `<label class="f">${f.t}<textarea rows="${f.rows || 4}" data-i="${i}">${esc(x)}</textarea></label>`;
      if (list) return `<label class="f">${f.t}<select data-i="${i}">${list.some(o => o[0] === x) ? '' : `<option selected value="?">${esc(x ?? tx`не выбрано`)}</option>`}${list.map((o, k) => `<option value="${k}" ${o[0] === x ? 'selected' : ''}>${esc(o[1])}</option>`).join('')}</select></label>`;
      return `<label class="f">${f.t}<input ${f.k === 'n' ? 'type="number" step="any"' : ''} data-i="${i}" value="${esc(x)}"></label>`;
    }).join('') || `<p class="mist">${tx`У этой команды нет настроек.`}</p>`;
  };
  const read = el => {
    const f = fields(v)[+el.dataset.i], list = f.k === 'of' ? choices(f.kind) : f.list;
    if (f.k === 'b') setAt(v, f.p, el.checked);
    else if (list) { if (el.value !== '?') setAt(v, f.p, list[+el.value][0]); }
    else if (f.k === 'n') { if (el.value !== '' && Number.isFinite(+el.value)) setAt(v, f.p, +el.value); }
    else setAt(v, f.p, el.value);
  };
  $('#form-t').textContent = title; $('#form-y span').textContent = yes;
  draw();
  dlg.showModal();
  box.querySelector('input,select,textarea')?.focus();
  return new Promise(done => {
    const end = r => { dlg.onclose = null; dlg.close(); done(r); };
    box.onchange = e => { if (e.target.dataset.i === undefined) return; read(e.target); if (e.target.tagName === 'SELECT') draw(); };
    box.onkeydown = e => { if (e.key === 'Enter' && e.target.tagName === 'INPUT') { e.preventDefault(); $('#form-y').click(); } };
    $('#form-y').onclick = () => {
      box.querySelectorAll('[data-i]').forEach(read);
      // Пустое место в команде уронило бы игру, поэтому ставим разумное значение
      fields(v).filter(f => f.k !== 'p').forEach(f => { if (at(v, f.p) === undefined || at(v, f.p) === null) setAt(v, f.p, f.k === 'b' ? false : f.k === 'n' ? 0 : f.k === 's' || f.k === 'ta' ? '' : (f.k === 'of' ? choices(f.kind) : f.list)[0]?.[0] ?? 1); });
      end(v);
    };
    $('#form-n').onclick = () => end(null);
    dlg.onclose = () => done(null);
  });
}
