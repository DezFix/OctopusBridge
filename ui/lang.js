'use strict';
/* Язык программы. Надписи в коде русские, английские лежат в словаре ниже: «русский | английский».
   {0}, {1} это места для чисел и названий, в переводе их можно менять местами.
   Полноту словаря проверяет core/tests/ui.mjs. Текст игр через словарь не проходит. */
const UI = localStorage.getItem('ui') || 'auto';
const RU = UI === 'auto' ? /^(ru|be|kk|uk)\b/i.test(navigator.language) : UI === 'ru';
const LOCALE = RU ? 'ru-RU' : /^en\b/i.test(navigator.language) ? navigator.language : 'en-GB';
const NO = RU ? '№' : '#';
const EN = new Map(`
Русский | Russian
Украинский | Ukrainian
Белорусский | Belarusian
Казахский | Kazakh
Английский | English
Немецкий | German
Испанский | Spanish
Португальский | Portuguese
Французский | French
Польский | Polish
Турецкий | Turkish
Японский | Japanese
Китайский | Chinese
Корейский | Korean
Итальянский | Italian
Вьетнамский | Vietnamese
Индонезийский | Indonesian
{0}, упрощённый | {0}, simplified
{0}, традиционный | {0}, traditional
Определить сам | Detect automatically
Авто: быстро, бесплатно | Auto: fast and free
ИИ: точнее, медленнее | AI: more accurate, slower
Только Google | Google only
Только Яндекс | Yandex only
Только Bing | Bing only
Обзор | Overview
Перевод | Translation
Читы | Cheats
Карта | Map
Файлы | Files
Сохранения | Saves
Ждёт | Waiting
Готово | Done
Исправлено | Edited
Пропущено | Skipped
Коды потеряны | Codes lost
Готово {0}% | {0}% done
Все игры | All games
Свернуть | Minimize
Развернуть | Maximize
Закрыть | Close
Игра на связи | Game connected
Игра запускается | Game is starting
Игра не запущена | Game is not running
Играть | Play
Настройки | Settings
Переведено {0} из {1} ({2}%) | {0} of {1} translated ({2}%)
Переводит {0} | Translating with {0}
Переводим | Translating
Остановить | Stop
Перевод убран из игры | Translation is removed from the game
Добавить папку игры | Add a game folder
Добавить exe или html | Add an exe or html file
Остановить перевод | Stop translating
Перевести игру | Translate the game
Открыть папку игры | Open the game folder
Игру можно бросить прямо в это окно | You can drop a game right into this window
Перетащите сюда игру | Drop a game here
Папку или exe. Ren'Py, RPG Maker MV и MZ, Godot, Twine: движок определится сам. | A folder or an exe. Ren'Py, RPG Maker MV and MZ, Godot, Twine: the engine is detected for you.
Выбрать папку игры | Choose a game folder
Выбрать exe или html | Choose an exe or html file
Мои игры | My games
Убрать «{0}» из списка? | Remove “{0}” from the list?
Файлы игры и перевод останутся на месте. | The game files and the translation stay where they are.
Убрать из списка | Remove from the list
Игра | Game
Движок | Engine
Файлы не найдены | Files not found
Нет | None
Открыть | Open
Пока пусто. Добавьте первую игру, и она появится здесь. | Nothing here yet. Add your first game and it will appear here.
Открыть папку | Open the folder
Заменять, если нет букв | Replace if letters are missing
Всегда заменять | Always replace
Не менять | Keep the original
Шрифт для перевода | Font for the translation
Шрифт | Font
Шрифт выбран. Игра покажет его при следующем запуске | Font selected. The game will use it the next time it starts
Язык выбран. Переводы с других языков сохранены | Language selected. Translations from other languages are kept
Язык игры, с которого переводим | Game language to translate from
Этот перевод уже сделал автор игры, и программа включит его. Переведём только то, что он пропустил. | The author already made this translation, so it will be turned on. Only what the author missed gets translated.
Автор вложил несколько языков. Игра будет показывать выбранный, остальные не трогаем. | The author included several languages. The game will show the one you choose, the others stay untouched.
Перевести на | Translate to
Переводчик | Translator
Шрифт в игре | Font in the game
Свой файл | Your own file
Выбрать другой файл… | Choose another file…
Выбрать свой файл… | Choose your own file…
Выбрать сервис и модель ИИ | Choose an AI service and model
Продолжить перевод | Continue translating
Поискать новый текст | Look for new text
Сохранить отдельной игрой | Save as a separate game
Вернуть перевод в игру | Put the translation back
Убрать перевод из игры | Remove the translation
Папка игры | Game folder
Где в игре текст | Where the text is
Двойной щелчок открывает строки этого места | Double-click to open the lines from that place
Служебные строки: {0} | Service lines: {0}
Переводим: {0}% | Translating: {0}%
Игра переведена | The game is translated
Переведено {0}% | {0}% translated
Ещё не переведена | Not translated yet
Ищем текст | Looking for text
{0} из {1} строк. Уже можно играть: перевод появляется по ходу. | {0} of {1} lines. You can already play: the translation appears as you go.
{0} строк. Чего не было в файлах, переведётся по ходу игры. | Lines: {0}. Anything missing from the files is translated as you play.
{0} из {1} строк готово. | {0} of {1} lines are ready.
Место | Place
Строк | Lines
Показать строки | Show the lines
Текста нет. | There is no text.
Ищем текст в файлах игры. | Looking for text in the game files.
Без места | No place
Оригинал | Original
Статус | Status
Поиск по строкам | Search the lines
Найти в оригинале и переводе | Find in the original and the translation
Все | All
Без перевода | Untranslated
Готовые | Translated
Исправленные | Edited
Служебные | Service
Показать строки всей игры | Show lines from the whole game
Таких строк нет. | No such lines.
Строк: {0} | Lines: {0}
Перевести заново | Translate again
Вставить оригинал | Insert the original
Очистить перевод | Clear the translation
Копировать оригинал | Copy the original
Копировать перевод | Copy the translation
Только это место | Only this place
Строка переведена заново | The line was translated again
В переводе не хватает кодов из оригинала | The translation is missing codes from the original
Не хватает кодов игры, поэтому в игру строка не попадёт. Верните их из оригинала. | Some game codes are missing, so the game will not get this line. Bring them back from the original.
Выберите строку. Второй щелчок или Enter открывает правку, Enter ещё раз сохраняет и переходит ниже. | Select a line. Click it again or press Enter to edit, press Enter once more to save and go to the next one.
Сделать копию | Make a backup
Копия хранит все сохранения игры и лежит в её папке. | A backup holds all the game's saves and stays in its folder.
Сначала запустите игру. | Start the game first.
Вернуть эту копию? | Restore this backup?
Нынешние сохранения игры будут заменены. Игра перезагрузится. | The game's current saves will be replaced. The game will reload.
Вернуть копию | Restore the backup
Копия возвращена | Backup restored
Копия | Backup
Копий пока нет. | No backups yet.
Вернуть | Restore
Настройки сохраняются сразу | Settings are saved right away
С какого языка | From
На какой язык | To
«Авто» перебирает Google, Яндекс и Bing: если один просит подождать, переводит следующий. | Auto goes through Google, Yandex and Bing: if one asks to wait, the next one takes over.
Проверить переводчик | Test the translator
ИИ | AI
Сейчас переводит не ИИ. | AI is not translating right now.
Переводить через ИИ | Translate with AI
Через интернет, нужен ключ | Online, a key is required
На своём компьютере, бесплатно | On your computer, free
Адрес | Address
Ключ не нужен. Запустите {0} и загрузите модель. | No key needed. Start {0} and load a model.
программу | the program
Скачать {0} | Download {0}
Ключ | Key
Сохранён. Вставьте новый, чтобы заменить | Saved. Paste a new one to replace it
Вставьте ключ | Paste the key
Сохранить ключ | Save the key
Получить ключ | Get a key
Удалить ключ | Delete the key
Ключ лежит в хранилище паролей Windows, у каждого сервиса свой. | The key is kept in Windows Credential Manager, one per service.
Модель | Model
Выберите модель | Choose a model
Название модели | Model name
Обновить список моделей | Refresh the model list
Показать модели | Show models
Свой словарь | Your glossary
Имена и слова, которые всегда переводятся одинаково. По одному на строку: Anna = Анна | Names and words that are always translated the same way. One per line: Anna = Анна
Словарь | Glossary
Программа | Program
Язык программы | Interface language
Авто, как в Windows | Auto, same as Windows
Бесплатная, с открытым кодом, лицензия GPL-3.0. | Free and open source, GPL-3.0 license.
Код на GitHub | Code on GitHub
Поддержать на Ko-fi | Support on Ko-fi
Файл игры | Game file
Останавливаем. Готовое сохранено. | Stopping. Finished lines are saved.
Убрать перевод из игры? | Remove the translation from the game?
Игра снова будет на своём языке. Сам перевод останется в папке игры, его можно вернуть. | The game goes back to its own language. The translation stays in the game folder and can be put back.
Убрать перевод | Remove the translation
Перевод снова в игре | The translation is back in the game
Сохранено: {0} | Saved: {0}
Открыть галерею и все сцены? | Unlock the gallery and all scenes?
Игра запомнит их просмотренными навсегда, это не отменить. | The game will remember them as seen forever. This cannot be undone.
Готово. Откройте галерею в игре | Done. Open the gallery in the game
Все герои уже в отряде | Every hero is already in the party
Выдать вещей: {0}? | Give items: {0}?
Каждой станет 99 штук, снаряжения по одной. | You get 99 of each, and one of each piece of equipment.
Выдать | Give
Щёлкните по пустой клетке карты, событие появится на ней | Click an empty tile on the map and the event will appear there
Работает: The door is open, {0} | It works: The door is open, {0}
Ключ сохранён | Key saved
Ключ удалён | Key deleted
Основное | Main
Отряд | Party
Предметы | Items
Переменные | Variables
Переключатели | Switches
Сцены | Scenes
Места | Places
Макс. HP | Max HP
Макс. MP | Max MP
Атака | Attack
Защита | Defense
Маг. атака | M. attack
Маг. защита | M. defense
Ловкость | Agility
Удача | Luck
Меню | Menu
Навыки | Skills
Снаряжение | Equipment
Состояние | State
Сохранить | Save
Загрузить | Load
Магазин: всё даром | Shop: everything is free
Сменить имя героя | Rename the hero
Отладка автора | Author's debug screen
Выход | Quit
Экраны этой игры | This game's screens
Ждём игру | Waiting for the game
Игра запускается. Как только она загрузится, здесь всё появится. | The game is starting. Everything will appear here once it loads.
Что показать | What to show
Читы работают в запущенной игре | Cheats work while the game is running
Запустите игру отсюда. Значения появятся в таблицах, менять их можно прямо во время игры. | Start the game from here. Its values will appear in tables, and you can change them as you play.
Эта игра сделана на формате Twine, который не показывает свои значения. Перевод в ней работает, а читы нет. | This game uses a Twine format that does not expose its values. Translation works, cheats do not.
Начните или загрузите игру, и значения появятся. | Start or load a game and the values will appear.
Читаем значения из игры. | Reading values from the game.
Чтение | Reading
Без пауз и анимаций | No pauses or animations
Показывать, куда ведёт ссылка | Show where a link leads
Шаг назад | Step back
Шаг вперёд | Step forward
Правила игры | Game rules
Сохраняться где угодно | Save anywhere
Помнить 200 шагов назад | Remember 200 steps back
Сохранения и шаги назад меняются только в играх на SugarCube. | Saves and steps back can only be changed in SugarCube games.
Значения эта игра не показывает: таблицы переменных будут пустыми. | This game does not expose its values: the variable tables will be empty.
Переходить по местам в этой игре нельзя. | You cannot jump between places in this game.
Пропускать и непрочитанный текст | Skip unread text too
Показывать текст сразу целиком | Show text all at once
Без переходов и вспышек | No transitions or flashes
Листать реплики автоматически | Advance dialogue automatically
Разрешить отмотку назад | Allow rollback
Пропуск включается в самой игре клавишей Tab или Ctrl. | Skipping is turned on in the game with Tab or Ctrl.
Выбор и доступ | Choices and access
Показывать закрытые варианты выбора | Show locked choices
Консоль движка, Shift+O в игре | Engine console, Shift+O in the game
Открыть галерею и все сцены | Unlock the gallery and all scenes
Помечает все сцены и картинки просмотренными. Если галерея открывается по своим отметкам автора, ищите их в переключателях: persistent. | Marks every scene and picture as seen. If the gallery uses the author's own flags, look for them under switches: persistent.
Экраны автора | Author's screens
Скрыть их | Hide them
Своих экранов в игре нет. | The game has no screens of its own.
Время | Time
Скорость игры: ×{0} | Game speed: ×{0}
Остановить игру | Pause the game
Скорость ускоряет и печать текста, и анимации. | Speed affects both text typing and animations.
Сцена | Scene
Не загружена | Not loaded
Начать сцену заново | Restart the scene
Скрытые панели | Hidden panels
Автор прячет здесь окна, меню и экраны отладки. Не каждая панель покажет что-то полезное. | This is where the author hides windows, menus and debug screens. Not every panel shows something useful.
Сейчас в игре скрытых панелей нет. | There are no hidden panels in the game right now.
Скрыть открытые | Hide the open ones
Движок Godot {0}. Надписей на экране и рядом: {1}, из них переведено: {2}. В словаре строк: {3}. | Godot {0} engine. Labels on and near the screen: {1}, translated: {2}. Lines in the dictionary: {3}.
Деньги и опыт | Money and experience
Деньги | Money
Заморозить | Freeze
Деньги за бой: ×{0} | Money per battle: ×{0}
Опыт за бой: ×{0} | Experience per battle: ×{0}
Враги роняют всё, что могут | Enemies drop everything they can
Бой | Battle
Отряд не получает урон | The party takes no damage
Враги падают с одного удара | Enemies fall in one hit
Всегда попадание и критический удар | Always hit, always critical
Навыки ничего не тратят | Skills cost nothing
Победить | Win
Сбежать | Escape
Вылечить отряд | Heal the party
Снять состояния | Clear states
Мир | World
Ходить сквозь стены | Walk through walls
Ctrl+щелчок в игре переносит героя | Ctrl+click in the game teleports the hero
Без случайных боёв | No random battles
Персонажи стоят на месте | Characters stay still
Остановить таймер | Stop the timer
Меню и сохранение всегда доступны | Menu and saving always available
Обновить карту | Reload the map
Скорость и текст | Speed and text
Скорость ходьбы: +{0} | Walking speed: +{0}
Листать диалоги автоматически | Advance dialogue automatically
Не останавливать игру в фоне | Keep running in the background
Экраны игры | Game screens
Открываются, когда герой стоит на карте. | They open while the hero is on a map.
В главное меню игры | To the title screen
Добавил автор игры: галереи, журналы, справочники | Added by the author: galleries, journals, guides
Название или номер | Name or number
Название, номер или значение | Name, number or value
Недавно менялись | Recently changed
С названием | Named
Замороженные | Frozen
Включённые | On
Включён | On
Значение | Value
Здесь должно быть число | This has to be a number
Название | Name
без названия | unnamed
Разморозить | Unfreeze
Выключить | Turn off
Включить | Turn on
Обнулить | Set to zero
Прибавить 100 | Add 100
Удвоить | Double
Копировать название | Copy the name
{0} из {1} | {0} of {1}
Предмет | Item
Оружие | Weapon
Броня | Armor
Название или описание | Name or description
Есть у отряда | In the party's bag
Выдать всё из списка | Give everything listed
Вид | Type
Описание | Description
Цена | Price
Количество | Amount
Добавить 1 | Add 1
Добавить 10 | Add 10
Сделать 99 | Set to 99
Убрать все | Remove all
Заморозить количество | Freeze the amount
Вылечить всех | Heal everyone
Позвать в отряд | Add to the party
Найти навык | Find a skill
Все навыки класса | All class skills
Состояния | States
Имя | Name
Класс | Class
Уровень | Level
В отряде никого нет. | The party is empty.
Вылечить | Heal
Самый высокий уровень | Maximum level
Убрать из отряда | Remove from the party
Ниже: {0} | Below: {0}
Знает | Knows
Навык | Skill
Есть | Has it
Надето | Equipped
Пусто | Empty
Снять | Take off
Обновить страницу | Refresh the page
Найти сцену | Find a scene
Найти место | Find a place
Перейти? | Go there?
Игра может не ждать вас там без нужных предметов и событий. Сначала сохранитесь. | The game may not expect you there without the right items and events. Save first.
Перейти | Go
Файл сцены | Scene file
Сцена в порядке автора | Scene, in the author's order
Место в истории | Place in the story
Перейти сюда | Go here
{0}. Двойной щелчок переходит | {0}. Double-click to go
Картинка | Picture
Звук | Sound
Видео | Video
Текст | Text
Другое | Other
{0} Б | {0} B
{0} КБ | {0} KB
{0} МБ | {0} MB
Читаем список файлов. | Reading the file list.
Найти файл | Find a file
Вид файлов | File type
Все виды | All types
Картинки | Pictures
Шрифты | Fonts
Заменённые | Replaced
Список | List
Плитка | Tiles
Сохранить всё из списка | Save everything listed
Обновить | Refresh
Все файлы | All files
Папка | Folder
Файлов | Files
Сохранить папку на диск | Save the folder to disk
Таких файлов нет. | No such files.
Показана первая тысяча. Выберите папку или уточните поиск. | Showing the first thousand. Choose a folder or narrow the search.
Файл | File
Размер | Size
Заменён | Replaced
Выберите файл, и он откроется здесь. Правая кнопка показывает, что с ним можно сделать. | Select a file and it will open here. Right-click to see what you can do with it.
Съешь ещё этих мягких булок | The quick brown fox jumps over the lazy dog
Показать такой файл нельзя, но можно сохранить. | This file cannot be shown, but it can be saved.
корень | root
. В архиве {0} | . In the archive {0}
Заменён вами | Replaced by you
Сохранить как | Save as
Заменить | Replace
Вернуть исходный | Restore the original
Показать в папке | Show in folder
Не получилось открыть файл: он повреждён или в незнакомом формате. | The file could not be opened: it is damaged or in an unknown format.
Сохранить файл | Save the file
Сохранено | Saved
Чем заменить {0} | Replacement for {0}
Файл заменён. Игра покажет его после перезапуска | File replaced. The game will show it after a restart
Исходный файл возвращён | The original file is back
Куда сохранить файлов: {0} | Where to save files: {0}
Сохраняем {0} | Saving {0}
Сохранено файлов: {0} | Files saved: {0}
Заменить своим | Replace with your own
Копировать имя | Copy the name
Ничего не нашлось. | Nothing found.
Ширина панели | Panel width
Потяните, чтобы изменить ширину. Двойной щелчок вернёт как было | Drag to change the width. Double-click to reset it
Найти | Find
Изменить | Edit
Копировать | Copy
Вырезать | Cut
Вставить | Paste
Выделить всё | Select all
Открываем карты. | Opening the maps.
Список карт в файлах игры не нашёлся. | The game files have no map list.
Найти карту | Find a map
Мельче | Zoom out
Вся карта | Whole map
Крупнее | Zoom in
События | Events
Стены | Walls
Сетка | Grid
За героем | Follow the hero
Перенести героя сюда | Move the hero here
Не открылись картинки: {0} | Pictures that did not open: {0}
На этой карте негде стоять | There is nowhere to stand on this map
События карты | Map events
Новое событие | New event
Щелчок открывает событие. На карте: двойной щелчок переносит героя, правая кнопка показывает действия. | Click to open an event. On the map: double-click moves the hero, right-click shows actions.
Переход | Exit
Запуск | Trigger
Стр. | Pages
На этой карте нет событий. | This map has no events.
Выберите карту. | Choose a map.
Щелчок | Click
Запустить сцену | Run the scene
Страница {0}{1} | Page {0}{1}
 (работает сейчас) |  (active now)
Перенести героя к нему | Move the hero to it
Подвинуть в игре | Move it in the game
Щёлкните по клетке, куда поставить событие | Click the tile where the event should go
Стереть до перезахода на карту | Erase until the map is re-entered
Личные переключатели | Self switches
: включён | : on
: выключен | : off
Копировать событие | Copy the event
Событие скопировано. Вставьте его правой кнопкой на пустой клетке | Event copied. Right-click an empty tile to paste it
Удалить из игры | Delete from the game
Клетка {0}, {1} | Tile {0}, {1}
Двойной щелчок | Double-click
Вставить событие | Paste the event
Обновить карту в игре | Reload the map in the game
Добавьте команды и нажмите «Записать в игру» | Add commands and press “Write to the game”
Удалить событие «{0}»? | Delete the event “{0}”?
Оно исчезнет из файла карты. Исходный файл сохранится, его можно вернуть. | It will be gone from the map file. The original file is kept and can be restored.
Удалить | Delete
Событие удалено | Event deleted
, переход | , exit
: не пройти | : blocked
Чтобы перенести героя, запустите игру и выйдите на карту | To move the hero, start the game and get onto a map
Кнопка действия | Action button
Герой коснулся | Hero touches it
Событие коснулось | Event touches the hero
Само, останавливает игру | By itself, stops the game
Само, в фоне | By itself, in the background
Под героем | Below the hero
Наравне с героем | Level with the hero
Над героем | Above the hero
Стоит | Stays still
Случайно | Randomly
Идёт к герою | Walks to the hero
Свой маршрут | Own route
Только по вызову | Only when called
Бросить правку события? | Discard the event changes?
Изменения ещё не записаны в игру и пропадут. | The changes are not written to the game yet and will be lost.
Бросить | Discard
Переключатель | Switch
вкл | on
выкл | off
И ещё один | And one more
Переменная ≥ | Variable ≥
Личный | Self switch
Есть предмет | Has the item
Герой в отряде | Hero in the party
да | yes
нет | no
Сейчас: {0} | Now: {0}
Высота | Height
Движение | Movement
Все события карты | All map events
Ещё действия | More actions
Показать открытую страницу в игре прямо сейчас | Play the open page in the game right now
Запустить | Run
К нему | Go to it
Стереть | Erase
Личные переключатели события | The event's self switches
В игре уже идёт сцена, дождитесь её конца. | A scene is already playing, wait for it to end.
Вернитесь в игре на карту, чтобы запускать сцены. | Go back to the map in the game to run scenes.
Запустите игру, чтобы показать сцену. Править можно и так. | Start the game to play the scene. You can edit without it.
Работает сейчас | Active now
Страница {0} | Page {0}
Новая страница | New page
Сделать так, чтобы игра показала эту страницу | Make the game use this page
Выполнить условия | Meet the conditions
Сквозь него можно пройти | Can be walked through
Команды события | Event commands
Добавить | Add
Выше | Up
Ниже | Down
Отменить | Undo
Записать в игру | Write to the game
Вернуть исходную карту | Restore the original map
Вернуть исходные события | Restore the original events
Команда {0} | Command {0}
Кто говорит | Speaker
Ответы, каждый с новой строки | Answers, one per line
Скрипт | Script
Параметры команды, запись JSON | Command parameters, JSON
Параметры записаны с ошибкой, команда не изменена | The parameters have a mistake, the command was not changed
Нужен хотя бы один ответ | At least one answer is needed
Это часть другой команды, меняйте её саму | This is part of another command, edit that one
Число ответов здесь менять нельзя: за каждым стоит своя ветка | The number of answers cannot be changed here: each one has its own branch
Добавить перед ней | Add before it
Запустить сцену отсюда | Run the scene from here
Событие записано в игру. Исходный файл сохранён рядом. | The event is written to the game. The original file is saved next to it.
Условия выполнены | Conditions met
Вернуть карту, какой она была? | Restore the map as it was?
Вернуть общие события? | Restore the common events?
Все ваши правки событий в этом файле пропадут. | All your event changes in this file will be lost.
Переименовать | Rename
Название события | Event name
Место на карте | Position on the map
Такой клетки на карте нет | There is no such tile on the map
Скопировать страницу | Duplicate the page
Удалить страницу | Delete the page
Удалить событие | Delete the event
включить | turn on
выключить | turn off
прибавить | add
отнять | subtract
число | number
из переменной | from a variable
Ждать окончания | Wait until it ends
Клетка | Tile
не менять | keep
вниз | down
влево | left
вправо | right
вверх | up
герой или весь отряд | a hero or the whole party
герой из переменной | a hero from a variable
Герой | Hero
Это событие | This event
{0} из переменной | {0} from a variable
Громкость | Volume
Панорама | Pan
Кому | Who
Переменная | Variable
Номер героя, 0 — весь отряд | Hero number, 0 for the whole party
Равен | Is
включён | on
выключен | off
Сравнение | Comparison
С чем | With
Другая переменная | Another variable
Число | Number
Личный переключатель | Self switch
Секунды | Seconds
Условие | Condition
в отряде | in the party
имя | name
класс | class
навык | skill
оружие | weapon
броня | armor
состояние | state
Имя или номер | Name or number
Денег | Money
Считая надетое | Count equipped ones
Кнопка | Button
Реплика | Dialogue
Портрет | Portrait
Номер портрета | Portrait number
Фон | Background
окно | window
затемнение | dim
прозрачный | transparent
сверху | top
посередине | middle
снизу | bottom
Выбор | Choice
Ответ при отмене, −1 — нельзя отменить | Answer on cancel, −1 if it cannot be cancelled
Выбран сразу | Selected at first
Да | Yes
Ввод числа | Number input
В переменную | Into variable
Цифр | Digits
Выбор предмета | Item choice
Вид предметов | Item type
Титры | Scrolling text
Скорость | Speed
Нельзя ускорить | Cannot be sped up
Заметка автора | Author's note
Если | If
Что проверить | What to check
переключатель | switch
переменная | variable
личный переключатель | self switch
таймер | timer
герой | hero
деньги | money
предмет | item
кнопка | button
скрипт | script
Повторять | Loop
Прервать повтор | Break the loop
Закончить событие | Exit the event
Общее событие | Common event
Событие | Event
Метка | Label
Перейти к метке | Go to label
С | From
По | To
Действие | Action
остаток | remainder
Чем | With
случайное | random
данные игры | game data
От | From
До | To
Данные | Data
Номер | Number
Что именно | What exactly
Какой | Which
Таймер | Timer
запустить | start
остановить | stop
Сколько | How many
Сумма | Sum
Состав отряда | Party members
добавить | add
убрать | remove
Начать с первого уровня | Start from level one
Музыка боя | Battle music
Музыка победы | Victory music
Музыка поражения | Defeat music
Музыка транспорта | Vehicle music
Цвет окон | Window color
Доступ к сохранению | Save access
Доступ | Access
запретить | forbid
разрешить | allow
Доступ к меню | Menu access
Случайные бои | Random battles
Доступ к строю | Formation access
Перенос героя | Move the hero
Как задано место | Position is set
точно | exactly
из переменных | from variables
Смотрит | Facing
Затемнение | Fade
чёрное | black
белое | white
Место транспорта | Vehicle position
Переставить событие | Move the event
Событие, 0 — это | Event, 0 for this one
Как | How
обмен с событием | swap with an event
Сдвинуть карту | Scroll the map
Куда | Direction
Клеток | Tiles
Кто: −1 герой, 0 это событие | Who: −1 hero, 0 this event
Пропускать, если нельзя | Skip if blocked
Сесть или сойти | Get on or off
Видимость героя | Hero visibility
невидим | invisible
видим | visible
Видимость спутников | Follower visibility
Спутники | Followers
видны | visible
скрыты | hidden
Собрать спутников | Gather followers
Анимация | Animation
На ком: −1 герой, 0 это событие | On whom: −1 hero, 0 this event
Значок над головой | Balloon icon
Над кем: −1 герой, 0 это событие | Above whom: −1 hero, 0 this event
Значок | Icon
Стереть это событие | Erase this event
Затемнить экран | Fade out the screen
Вернуть экран | Fade in the screen
Оттенок экрана | Screen tint
Красный | Red
Зелёный | Green
Синий | Blue
Серый | Gray
Кадры | Frames
Вспышка | Flash
Тряска | Shake
Сила | Strength
Пауза | Wait
Кадры, 60 в секунде | Frames, 60 per second
Показать картинку | Show a picture
Точка | Origin
левый верхний угол | top left corner
центр | center
Ширина, % | Width, %
Высота, % | Height, %
Непрозрачность, 0–255 | Opacity, 0–255
Сдвинуть картинку | Move the picture
Вращать картинку | Rotate the picture
Оттенок картинки | Picture tint
Убрать картинку | Erase the picture
Погода | Weather
Какая | Which
ясно | clear
дождь | rain
гроза | storm
снег | snow
Музыка | Music
Заглушить музыку | Fade out the music
Запомнить музыку | Save the music
Вернуть музыку | Resume the music
Фоновый звук | Background sound
Заглушить фоновый звук | Fade out the background sound
Мелодия | Jingle
Остановить звуки | Stop sounds
Название карты | Map name
Показ | Display
Сменить набор тайлов | Change the tileset
Фон боя | Battle background
Низ | Bottom
Верх | Top
Задний план | Parallax
Узнать о клетке | Get tile info
Кто | Who
как в случайном бою | as in a random battle
Враги | Enemies
Можно сбежать | Can escape
Можно проиграть | Can lose
Магазин | Shop
Вид товара | Goods type
Номер товара | Goods number
обычная | standard
своя | custom
Своя цена | Custom price
Только покупка | Purchase only
Ввод имени | Name input
Букв | Letters
Может погибнуть | Can be knocked out
наложить | add
снять | remove
Полное лечение | Full recovery
Опыт | Experience
Сообщить | Show a message
Характеристика | Stat
выучить | learn
забыть | forget
Номер вещи, 0 — снять | Item number, 0 to take off
Имя героя | Hero's name
Класс героя | Hero's class
Сохранить опыт | Keep the experience
Внешность героя | Hero's look
Фигурка | Sprite
В бою | In battle
Внешность транспорта | Vehicle look
Прозвище | Nickname
Описание героя | Hero's profile
HP врага | Enemy HP
MP врага | Enemy MP
Состояние врага | Enemy state
Лечение врага | Enemy recovery
Появление врага | Enemy appears
Превращение врага | Enemy transforms
Анимация на враге | Animation on an enemy
Приказ в бою | Force an action
Прервать бой | Abort the battle
TP врага | Enemy TP
Открыть меню | Open the menu
Открыть сохранение | Open the save screen
Конец игры | Game over
В главное меню | To the title screen
Команда плагина | Plugin command
Команда | Command
Плагин | Plugin
Разговор | Talking
Ход события | Event flow
Переключатели и переменные | Switches and variables
Отряд и вещи | Party and items
Перемещение и бой | Movement and battle
Экран и звук | Screen and sound
Доступ и экраны игры | Access and game screens
пустая реплика | empty line
Выбор: {0} | Choice: {0}
Титры: {0} | Scrolling text: {0}
Если {0} {1} | If {0} {1}
Переключатель {0} {1} | Switch {0}: {1}
«{0}» | “{0}”
Переменная {0} {1} {2} | Variable {0} {1} {2}
остаток от | mod
случайное от {0} до {1} | random from {0} to {1}
Перенос героя: место из переменных | Move the hero: position from variables
Перенос героя: {0} ({1}, {2}) | Move the hero: {0} ({1}, {2})
Движение: {0}, шагов {1} | Movement: {0}, steps {1}
событие {0} | event {0}
Скрипт: {0} | Script: {0}
Ответ «{0}» | Answer “{0}”
Отмена | Cancel
Иначе | Else
Конец | End
Повторить сначала | Repeat
Победа | Victory
Побег | Escape
Поражение | Defeat
не выбрано | not selected
У этой команды нет настроек. | This command has no settings.
`.split('\n').slice(1, -1).map(l => l.split(' | ')));

/* Что приходит из программы: места строк в файле перевода и сообщения об ошибках. */
const TOLD = new Map(`
Найдено в игре | Found while playing
Меню движка | Engine menu
Скрипт игры | Game script
Код | Code
Экран | Screen
Интерфейс | Interface
Плагины | Plugins
Данные плагинов | Plugin data
Словарь игры | Game terms
Название игры | Game title
Для читов | For cheats
Карта {0} | Map {0}
выбор | choice
Язык автора | Author's language
Перевод автора | Author's translation
{0}, архив зашифрован автором | {0}, archive encrypted by the author
Google, второй адрес | Google, second address
Яндекс | Yandex
Закройте игру и дождитесь конца перевода, чтобы сменить язык. | Close the game and wait for the translation to finish before changing the language.
Сначала закройте игру и остановите перевод. | Close the game and stop the translation first.
Игры нет в списке. | The game is not in the list.
Игра перемещена или удалена. Добавьте её заново. | The game was moved or deleted. Add it again.
Программа закрывается. | The program is closing.
Сначала закройте игру. | Close the game first.
Такого языка в игре нет. | The game does not have this language.
Сначала остановите перевод. | Stop the translation first.
Это не шрифт TTF или OTF. | This is not a TTF or OTF font.
В этом шрифте нет части букв языка перевода. Вместо них в игре будут пустые квадраты. | This font is missing some letters of the target language. The game will show empty boxes instead.
Нет такой строки | There is no such line
Карты есть только в играх на RPG Maker. | Only RPG Maker games have maps.
Игра уже запущена. | The game is already running.
Игра не запустилась: {0} | The game did not start: {0}
Окно игры не открылось: {0} | The game window did not open: {0}
Игра не на связи. | The game is not connected.
Такой копии нет. | There is no such backup.
Копия повреждена. | The backup is damaged.
Переводчик не ответил. | The translator did not answer.
Нет доступа | Access denied
Это не игра на Twine: в файле нет её истории. | This is not a Twine game: the file has no story in it.
Папка не найдена: {0} | Folder not found: {0}
Движок не определён. Поддерживаются Ren'Py, RPG Maker MV и MZ, Godot, Twine. | Engine not recognized. Ren'Py, RPG Maker MV and MZ, Godot and Twine are supported.
В папке игры Ren'Py нет exe. | The Ren'Py game folder has no exe.
В папке игры RPG Maker нет exe. | The RPG Maker game folder has no exe.
Файлы игры упакованы в один архив. Такие игры пока не поддерживаются. | The game files are packed into one archive. Such games are not supported yet.
Это старый RPG Maker (XP, VX или VX Ace). Поддерживаются MV и MZ. | This is an old RPG Maker (XP, VX or VX Ace). MV and MZ are supported.
Архив игры .pck не найден. | The game's .pck archive was not found.
Это Godot {0}. Поддерживаются Godot 3 и 4. | This is Godot {0}. Godot 3 and 4 are supported.
Скрипт не заработал в этой игре. Пришлите это сообщение автору программы: {0} | The script did not work in this game. Send this message to the program's author: {0}
Сжатый файл повреждён. | The compressed file is damaged.
Это не ресурс Godot. | This is not a Godot resource.
Ресурс не разобрать: он повреждён или сделан незнакомой версией Godot. | The resource cannot be read: it is damaged or made by an unknown Godot version.
Файла нет в архиве. | The file is not in the archive.
Файла нет в архиве | The file is not in the archive
Автор зашифровал этот файл. | The author encrypted this file.
это не архив Godot | this is not a Godot archive
незнакомая версия архива | unknown archive version
список файлов повреждён | the file list is damaged
непонятный заголовок | unreadable header
неизвестный формат, возможно, архив защищён автором | unknown format, the author may have protected the archive
индекс за пределами файла | the index is outside the file
индекс не словарь | the index is not a dictionary
файл записался с ошибкой | the file was written with an error
Файл перевода повреждён | The translation file is damaged:
Файл повреждён | The file is damaged:
Шрифт не читается | The font cannot be read:
Не удалось создать папку | Could not create the folder
Не удалось записать | Could not write
Не удалось прочитать копию | Could not read the backup
Не удалось прочитать архив | Could not read the archive
Не удалось прочитать | Could not read
Не удалось удалить | Could not delete
Не удалось открыть архив | Could not open the archive
В игре нет папки data. | The game has no data folder.
Не удалось прочитать данные игры: возможно, они зашифрованы. | The game data could not be read: it may be encrypted.
В js/plugins.js нет списка плагинов, файл не тронут. | js/plugins.js has no plugin list, the file was left untouched.
В файле не найден текст истории. | The file has no story text.
Событие собрано неверно, файл игры не изменён. | The event is put together incorrectly, the game file was not changed.
В файле нет списка событий. | The file has no event list.
Нет события с таким номером. | There is no event with this number.
{0} просит подождать: слишком много запросов. | {0} asks to wait: too many requests.
{0} отказал в доступе. Проверьте ключ. | {0} denied access. Check the key.
{0} ответил ошибкой {1}. | {0} answered with error {1}.
Нет связи с {0}: {1}. | No connection to {0}: {1}.
{0}: вернул не то число строк. | {0} returned the wrong number of lines.
{0} вернул не то число строк. | {0} returned the wrong number of lines.
{0} прислал непонятный ответ. | {0} sent an unreadable answer.
Переводчики просят подождать, попробуйте через минуту. | The translators ask to wait, try again in a minute.
У сервиса нет ни одной модели. | The service has no models.
`.split('\n').slice(1, -1).map(l => l.split(' | ')));

const fill = (s, v) => s.replace(/\{(\d)\}/g, (_, n) => v[n]);
/** Надпись интерфейса: tx`Строк: ${n}`. Языки, которых в словаре нет, видят русскую. */
function tx(s, ...v) {
  if (RU) return s.reduce((a, x, i) => a + v[i - 1] + x);
  const key = s.reduce((a, x, i) => a + `{${i - 1}}` + x);
  return fill(EN.get(key) ?? key, v);
}
const FORMS = RU ? [] : [...EN, ...TOLD].filter(([k]) => /\{0\}/.test(k) && /[а-яё]/i.test(k)).map(([k, t]) => [RegExp('^' + k.replace(/[.*+?^$()|[\]\\]/g, '\\$&').replace(/\{\d\}/g, '([^]+?)') + '$'), t]);
/** Сообщение или название, которое прислала программа. */
function told(m) {
  const s = String(m ?? '');
  if (RU || !/[а-яё]/i.test(s)) return s;
  const one = TOLD.get(s) ?? EN.get(s);
  if (one) return one.replace(/:$/, '');
  // Ошибка с файлом: что случилось, путь и причина
  const at = /^([^\\/:]+?) ((?:[A-Za-z]:|[\\/])[^]*?)(?:: ([^:]*))?$/.exec(s);
  if (at && TOLD.has(at[1])) return `${TOLD.get(at[1])} ${at[2]}${at[3] ? ': ' + told(at[3]) : ''}`;
  for (const [r, t] of FORMS) { const f = r.exec(s); if (f) return fill(t, f.slice(1).map(told)); }
  return s;
}
/** Место строки: «Карта 012, выбор, Имя». Имена файлов и глав остаются как есть. */
const placed = s => RU || !s ? s : s.split(', ').map(p => TOLD.get(p) ?? EN.get(p) ?? p.replace(/^Карта (?=\d)/, 'Map ')).join(', ');

document.documentElement.lang = RU ? 'ru' : 'en';
if (!RU) document.querySelectorAll('[data-t]').forEach(e => { e.textContent = EN.get(e.textContent) ?? e.textContent; });
