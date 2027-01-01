# Changelog

[Русская версия](CHANGELOG.ru.md)

All notable changes to the project. Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versioning: `X.Y`, where `X` is the update number (new features) and `Y` is fixes for that update.

## [8.8.0] - 2027-01-01

### Changed
- **Fewer false virus alarms.** Honest plugins that check for updates, write saves and open the author's site no longer look like a virus. The alarm needs several signs in one file, otherwise it is a calm note. Old alarms about plugins are checked again by themselves.
- A guess of the antivirus is shown as **In doubt**, not as a found virus.

### Added
- **Not a virus** button: the program remembers the file and stops warning about it until it changes, in other games too.

### Fixed
- **Unreal:** archives of new games (version 12, Unreal 5.8) are recognized. If the author encrypted them, the program says so instead of "unknown format".

## [8.7.0] - 2027-01-01

### Added
- **Unreal Engine 4 and 5, experimentally.** The program translates games that keep their text in Unreal translation files. The translation is one separate archive next to the game and is removed with one button. Checked only on made-up games. Not supported: encrypted, signed and Oodle archives, text inside scenes and code, cheats.

### Fixed
- **List of games:** the "QSP" label in the engine column can be seen now.

## [8.6.0] - 2026-12-30

### Added
- **QSP: panels of the game can be moved.** Drag the borders to change the size. Press **View** and drag a panel by its title to put it in another place. **Reset** brings the usual look back. Every game remembers its own layout.

## [8.5.2] - 2026-12-30

### Fixed
- **QSP: old games start and run.** Checked on the first real game: before, it stopped at once with "Token [end] not found!". The earlier engine read some things differently, and the program now takes that into account when it opens a game. The game file is not changed.
  - A condition with only a comment after the colon no longer waits for `end`.
  - A text and a number under one name (`$week` and `week`) are two variables again.
  - A number that was never set is shown inside a text as 0, not as an empty place.
- **QSP cheats:** in large games single values come first, long lists no longer push them out of the table.

## [8.5.1] - 2026-12-30

### Fixed
- **QSP: "Token [end] not found!" in old games.** If the author forgot a closing bracket, the new engine looked for it in the next lines and lost the end of the block. The program now closes the bracket at the end of its line, as the earlier engine did. The game file is not changed.

## [8.5.0] - 2026-12-30

### Added
- **QSP games (`.qsp` and `.gam`).** They open in the window of the program, no separate player is needed. Translation before launch and live, variables, moving to any place, ten save slots and copies of saves. The game file is not changed. Checked only on made-up games.
- The window runs the official QSP engine 5.9.6. It is newer than many games, so some old commands behave differently there: the program fixes the old order of `instr`, `arrpos` and `arrcomp` by itself, the rest is described in the guide.
- The QSP engine inside the program is unchanged: [the engine](https://github.com/QSPFoundation/qsp) (MPL 2.0) and [its web build](https://github.com/QSPFoundation/qsp-wasm-engine) (MIT). Licenses are in `core/vendor/qsp`.

## [8.4.0] - 2026-12-29

### Added
- **Ren'Py and RPG Maker MV/MZ: text from files the program cannot read.** If the author packed or encrypted the files in an unusual way, start the game from the program: the game reads its own files and hands the text over. The lines appear in the table while you play and wait for you to press translate. Not checked on real games yet.
- **"Why doesn't it work?" says how many files with text could not be read** in Ren'Py, RPG Maker MV/MZ and Godot. Before, the program skipped them silently if the other files had text.
- **RPG Maker MV/MZ packed in one archive** (`app.asar`, `package.nw` or the exe itself): translation, cheats, pictures and sound. The author's archive is not changed. Events on the map can be viewed but not edited. Not checked on real games yet.
- **Unity 2018 to 2020.1, ordinary 64-bit builds, experimental.** Our `version.dll` next to the game asks it to load the same plugin that newer games use. One button removes everything. Not checked on real games yet.

## [8.3.2] - 2026-12-28

### Changed
- **Every tool has its own box.** The auto clicker is in one, recording and playback in the other, each with its own switch. A tool that is off does not take its keys in the game. The sound setting is gone: the sound is always quiet.

### Fixed
- **The auto clicker with the smallest pause is no longer slow in the game.** A pause of 1 or 2 ms set in 8.3.0 became 20 ms. The presses were shorter than a frame and the game missed most of them. The pause is now at least 50 ms, which is 20 presses per second.

## [8.3.1] - 2026-12-28

### Changed
- **The Tools tab is simpler.** There is no switch to turn on first. Press a button and the game comes to the front by itself, come back and everything stops. Every recording has its own playback button. Playback in the game is now on F8 instead of F9, which many games use for quick load.

### Fixed
- **The loud beep is gone.** A quiet short sound took its place, and it can be turned off.
- **Presses stop when the game stops responding.** If the game window is not found, the program says so.

## [8.3.0] - 2026-12-28

### Added
- **Auto clicker and recorded actions for all engines.** A new **Tools** tab in the top right corner. F6 in the game starts the auto clicker, F7 records the mouse and keys, F9 plays the recording back as many times as you set. They work only while the game window is in front, and nothing is added to the game.

## [8.2.1] - 2026-12-28

### Fixed
- **TyranoScript: the translation fits its buttons.** Japanese fonts draw Russian letters as wide as hieroglyphs, so words came out spaced and ran over the edges. Now such letters use an ordinary font, and a caption that is still too long gets smaller until it takes the place of the original. Digits and Japanese text keep the font of the author.

## [8.2.0] - 2026-12-28

### Added
- **Auto battle for RPG Maker MV, MZ and VX Ace.** A tick box in **Cheats**, section "Battle": the party picks attacks and skills by itself, and the battle runs 8 times faster. Talks in the middle of a battle are not skipped. The party can still lose, so turn on "The party takes no damage" too if you want to be sure.
- **RPG Maker MV and MZ: the autosave is visible in the game itself.** The Load list ends with an "Autosave" place that holds the newest copy. It does not take any of your places, and you cannot save over it. When a copy is made, "Saved" appears in the corner of the game for two seconds. If the save menu comes from a plugin, the copy is available from the program, as before.

### Changed
- **The virus check runs by itself and only once.** When you open a game for the first time, Windows Defender checks it, and ClamAV too if it is installed. A clean game gets a "Safe" mark and the program stays silent. It tells you about a virus at once and asks before launch. The check repeats only if the programs of the game change.

### Removed
- **The Safety tab and its report for AI are gone.** Small findings that honest games have too no longer bother you.

## [8.1.1] - 2026-12-27

### Changed
- **The translation over the game looks cleaner.** Only the letters are erased, not the whole place around them, so buttons, ribbons and the picture stay whole, without blurred spots. The size of the translation comes from the letters of the original, items of one menu are written alike. On a button the translation tries to fit inside it, and the outline appears only where the text cannot be read without it. **Not checked on a running game yet.**

### Fixed
- **The translation over the game does not cover icons and tick boxes.** A tick box, an arrow or a floppy icon next to the text stays visible.
- **The translation over the game: less rubbish.** A word found only in part is read whole. Text that the translator returned unchanged and a menu dimmed under an open window are not drawn. When the screen changes, the old translation goes away at once.

## [8.1.0] - 2026-12-26

### Added
- **Its own text reading for the translation over the game.** The program no longer needs the Windows text recognition: it reads Japanese, Chinese, Korean, English, Russian and 16 more languages by itself, on your computer. A language is downloaded with a button, from 13 to 22 MB, and after that reading works without the internet. Thai, Hindi and Bulgarian are **not checked yet**. The same reading is used for text on pictures. **Not checked on real games yet.**
- **Autosaves for RPG Maker MV and MZ.** Tick the box in **Saves → Autosaves**, and while you play the program keeps a copy every five minutes and on a new map. The last 20 are kept next to the translation, the saves inside the game do not change. Any copy can be loaded with one click. **Not checked on real games yet.**

### Changed
- **The translation over the game covers less.** Instead of a solid plate the old letters are erased by continuing the picture around them, and the translation keeps the colour of the letters and gets an outline. On a moving background the text no longer jumps.
- **The Pictures tab is gone from the top bar.** Picture translation opens from **Tools** on the Translation tab, and from the Files tab as before.

## [8.0.1] - 2026-12-26

### Fixed
- **RPG Maker MV, MZ and VX Ace: the translation stays inside the window.** Descriptions of items and skills, long answers, labels of plugins, lines with big letters and languages without spaces are now wrapped to the width of the window, and the letters get smaller when there is not enough room. In VX Ace scrolling titles are wrapped too. In XP and VX a long word no longer runs past the edge. **Not checked on real games yet.**
- **RPG Maker MV with the YEP Message Core plugin:** lines with the word wrap of the plugin find their translation, and words in them do not stick together.

## [8.0.0] - 2026-12-25

### Added
- **Findings of the Safety tab can be marked as checked.** If you or an AI have looked into them, press **All checked, safe** or mark them one by one: the program no longer asks before launch. The mark belongs to the exact file; if the file changes, the question comes back.
- **Flags for variables and switches in cheats.** A flagged line stays on top of the list with any sorting, and flags are remembered for every game.
- **Characters and instructions for AI.** The Translation tab has a new screen: who speaks in the game, their gender and manner of speech, and notes about the game itself. The AI gets only what concerns the lines it translates now. The speaker is known in Ren'Py, RPG Maker, TyranoScript, Kirikiri, Godot dialogue files and wherever the name is the first line of a message.
- **Translation memory.** The same line is not translated twice, even in another game. Your corrections work everywhere. The memory stays on your computer; it can be turned off or cleared in Settings.
- **Suspicious translations.** A filter finds untranslated lines, leftover characters, repeats, extra text and odd length. One button translates them again, starting with another service. If the new answer is worse, the old one stays.
- **RPG Maker 2000 and 2003.** Translation before launch, with a full rollback. **Checked only on made-up games.**
- **Kirikiri (KAG scripts).** Translation before launch as a separate archive, the files of the game are not changed. Encrypted games are refused. **Checked only on made-up games.**
- **Windows language for one game.** Old games show symbols instead of letters when Windows is not in their language. The Overview tab of Wolf RPG, RPG Maker 2000 to VX Ace and Kirikiri games now has a choice of language. Only the game sees it, Windows and other programs stay as they are. **Not checked on real games yet. Does not work on the newest Windows (build 26100, that is Windows 11 24H2, and later):** the program says so, and the game starts as usual.
- **Replace in the whole table.** Changes the translation in the lines shown by the search and filter, counts them first and can be undone. Lines that would lose game codes are left alone.
- **Price before a paid translation.** For AI the program shows the approximate number of tokens and the sum, for DeepL the characters and what is left of the limit. OpenRouter reports prices itself, for other services you enter them.
- **Sharing a translation.** One file without game files, or a table for Excel and CSV. Before loading you see what will change, and your own edits are replaced only if you allow it.
- **DeepL** with your own key, free or paid. **Not checked with the real service yet.**
- **Glossary of a game.** The program finds names and terms in the game, suggests a translation, and you select what to keep. These words work only in this game.
- **Save editor** for RPG Maker 2000 to MZ: money, items, hero values, variables and switches. A backup is made before the first edit. **Not checked on real games yet.**
- **"Why doesn't it work?"** The program looks for the cause itself, offers a button to fix it and makes a report for AI without game text and paths.
- **Screen translation** for games whose engine the program does not know. Windows reads the text of the chosen window, the translation is shown over it. Nothing gets into the game.

### Fixed
- Another 26 messages were shown in Russian in the English interface, and the test did not notice it.
- Some messages about Ren'Py games were shown in Russian in the English interface.

### Changed
- **A new look.** Every button has an icon, tabs are grouped by meaning, and the translation is shown as water rising around the octopus. The start screen offers the last game, the Overview tab lists what is worth doing.
- **Translation tab.** Filters show how many lines they hold. The whole line is edited in the panel below the table: Enter saves and goes to the next one. Glossary, characters, picture translation and sharing are in **Tools**.
- **Settings are one page:** scroll it or choose a section on the side.
- **Cheats, Main.** Switches are grouped by meaning. In RPG Maker MV and MZ there are two tabs below them: the game's own screens and the ones its author added.
- **The update window** has a new look and shows the progress of the download.
- **AI gets only the glossary words that occur in the lines,** not the whole glossary: requests are shorter.
- **The Safety tab explains itself.** On top is a plain answer: nothing dangerous, worth a closer look or looks dangerous, and what to do next. Every finding shows when it is ordinary, when to be careful and the code around it.
- **A report for AI.** One button copies the question, all findings and their code; paste it into a chat with any AI and ask if it is safe to play. The report holds pieces of the game's code, but no paths from your computer.
- **Godot: compiled scripts are read as real code** (Godot 3.1 and newer, 4.3 and newer), with line numbers and what exactly is started or opened. Before, only names such as `OS.create_process` were visible.
- A connection that stays inside the computer is no longer called going online. Code that both downloads and starts programs is now marked as dangerous.

## [8.0.0-beta.1] - 2026-12-25

### Added
- **Unity IL2CPP, a trial version.** Live translation and cheats for 64-bit games that have a `GameAssembly.dll` file. **It is written from the documentation and checked only on a made-up game**, so it may not work in some real ones; the program then says so. The plugin is our own: the game loads it itself, the game's files are not changed, and one button removes it. Text is read from scenes, assets, bundles and the game code. Cheats: speed, pause, scenes, numbers, text and switches by the author's names; dictionaries (`Dictionary`) are not shown yet. Games with anti-cheat are not connected.

### Fixed
- **The "Play" button did not appear because of a single line.** The big button on the Overview tab waited until every line was translated. Now it changes to "Play" when no more than about 1% is left, and the rest is translated with a separate button.
- **Read-only games, all engines.** Games from discs and old archives are often marked read-only, and Windows refused to change their files. The program now lifts the mark for the moment of writing and puts it back.
- **RPG Maker MV and MZ: more unusual builds.** The translation connects when `plugins.js` is left in the folder but not used, when there is no plugin list in it, when the page is not called `index.html`, and in MZ games without `plugins.js`.
- **Ren'Py:** one damaged file in an archive no longer stops the search for text, and archives with an extension of the author's own are found.
- **TyranoScript:** games whose page has no `<head>` are connected too.
- **Twine:** a game is found when its page lies in the folder of the application, such as `resources/app`.
- **RPG Maker MV/MZ and Ren'Py:** if the game does not answer within 25 seconds after launch, the program says so. Before, it stayed silent.

## [8.0.0-alpha.5.1] - 2026-12-24

### Fixed
- **RPG Maker MV: games without `js/plugins.js`.** Some authors glue all plugins into one file, and the program answered that there was nowhere to connect the translation. Now it connects through the page of the game, `index.html`, and restores it completely when removed.

## [8.0.0-alpha.5] - 2026-12-24

### Added
- **Godot: choosing the author's language in more games.** The choice on the Overview tab used to appear only for games with Godot's own `.translation` files. Now the program also finds languages in gettext files (`.po`, `.mo`), in folders and files per language (`tl/en/…`, `text_ja.json`), in tables with a column per language and inside JSON. Only the chosen language is translated instead of all of them mixed together. If the game itself is set to another language, the program recognises its lines and shows the translation in their place.
- **Files: `.ogv` video.** Windows no longer plays this format, and Godot and RPG Maker VX Ace games keep their clips in it. The program decodes the frames itself: play, pause, seek, sound, a picture in the tile view. Every clip has an "Open in a player" button.
- **Files: a GIF filter,** and for Godot also pictures, sound and video that lie next to the game and not in its archive. Those can be replaced.
- Seven more languages are shown by name: Arabic, Hindi, Swedish, Dutch, Czech, Hungarian, Thai.

## [8.0.0-alpha.4] - 2026-12-24

### Added
- **Unity, first version.** Live translation and cheats for games whose code is in the `Managed` folder, Unity 2020.2 and newer. The plugin is our own, without BepInEx or XUnity; the game loads it itself, and it is removed completely with one button. Text is read from scenes, assets, bundles, loose files and the game code. Cheats: speed, pause, restarting and switching scenes, numbers, text and switches from the game code. Values are signed with the name of their owner, the player comes first and has a filter of its own, lists and tables are included. Games built with IL2CPP (`GameAssembly.dll`) and older Unity versions are not supported yet, the program says so. **Checked on one real game so far (Unity 2021.3).** If the plugin hits an error, the Cheats tab shows it.
- **Remove deleted games.** If games from the list are no longer on the disk, "My games" shows a button that removes them all at once. Games on a disconnected drive stay.

## [8.0.0-alpha.3.1] - 2026-12-23

### Fixed
- **A long game name pushed the window buttons onto a second line.** The name in the header is cut to 40 characters; hover over it to see it in full. In the list of games it stays on one line too.

## [8.0.0-alpha.3] - 2026-12-23

### Added
- **The program updates itself.** At startup it looks for a new version on GitHub and shows an "Update" button in the header with the list of changes. The download is checked by size and checksum, the exe is replaced in place under the same name, and the program restarts. It never updates by itself or while a game or a translation is running. The startup check can be turned off in Settings. This version still has to be downloaded by hand: older ones cannot update themselves.
- **Window zoom.** The magnifier in the header: 80% to 200% or "Fit the window". Ctrl with plus, minus and 0 or with the mouse wheel does the same. The choice is remembered.
- **Games open in a window.** One checkbox for Wolf RPG, RPG Maker MV/MZ, Ren'Py, Godot and TyranoScript, on by default. The setting of the game comes back after you quit, and full screen still works from inside the game.
- **Mouse in Wolf RPG.** The engine can advance text and pick answers with the mouse, but authors rarely turn it on. A checkbox on the Overview tab does it. Walking and home-made menus still need the keyboard. Wolf RPG 3.5 is not supported.
- **Pictures tab.** Translating pictures moved out of Files into its own tab, with a choice of folder.
- **My glossary** is a separate screen with a table, search, import and export.
- **Ready-made menu words.** "New Game", "Continue", "Save" and about 80 more menu items are translated correctly without a translator: from English, Japanese and Chinese into Russian, Ukrainian and English. Your own words come first.

### Fixed
- **Wolf RPG: text did not appear although the game went on.** Many games cut long texts into pages with a service line such as `END` and look for it while reading. The program translated that line too, and the game never found the end of the page. Such lines now stay as they are.
- **Wolf RPG: scenes in CSV tables** (`Data/.../*.csv` that the game loads itself) were not found and stayed untranslated. They are now translated like the rest of the text. The program finds the new lines itself when you open the game; they still need translating.
- **Wolf RPG: stretched Cyrillic.** In Japanese fonts a Russian letter is as wide as a hieroglyph. With a Cyrillic translation such a font is replaced with Yu Gothic UI, which comes with Windows 10 and 11; the author's font returns together with the original files.
- **Wolf RPG games in a folder with Russian letters** stopped with "Cannot locate basic info data". The program now starts them through a short Latin path; the game stays where it is.
- Wolf RPG: old copies made by the editor (`AutoBackup`) are no longer read or translated.

## [8.0.0-alpha.2] - 2026-12-23

### Added
- **Safety tab.** Checks the game's code and files before launch and shows what the game can do, with the file, line and code. If something an ordinary game does not need is found, the program asks before launch. While the game runs, it tells you if the game turned on the camera or microphone. No administrator rights are needed.
- **Text on pictures.** "Translate pictures" on the Files tab reads the listed pictures with the text recognition built into Windows, translates them and shows "before" and "after". The colour, outline and size of the letters are taken from the original and can be changed; missed text can be framed with the mouse. Nothing is written without your button, and the original comes back with one button.
- **RPG Maker XP, VX and VX Ace.** Text comes from the data files and the game scripts, also inside `.rgssad`, `.rgss2a` and `.rgss3a`. The translation is shown while the game draws, long lines are wrapped to the window, Japanese fonts with wide Cyrillic are replaced. Cheats: money, party, items, variables and switches with freezing, no damage, one-hit kills, walking through walls, no random battles, speed. The archive is not repacked: a few bytes change and return to what they were.
- **TyranoScript, TyranoBuilder and AjinSyoujyo.** Plain folders, `app.asar`, `package.nw` and games glued to the exe. Dialogue split by line breaks is translated as a whole. Cheats: variables, switches, jumping to labels, auto-advance, instant text.
- **Wolf RPG Editor.** Loose files and `.wolf` archives of versions 5, 6 and 8, with the 3.5 format. The engine runs no scripts, so the translation is written into the game files; the originals are kept and come back with one button.
- **If the translation did not connect**, the program now explains it for RPG Maker XP/VX/Ace and TyranoScript too.

The new engines are checked only on made-up games so far.

### Changed
- **An "All games" button in the header.** It was not clear that the game's name takes you back to the list. Tabs and main buttons have icons now.
- **Plain HTML games are no longer planned.** Each one is written in its own way, and there is no approach that would fit them all.

## [8.0.0-alpha.1] - 2026-12-23

### Added
- **The interface in English and Russian.** Settings offer "Auto, same as Windows", "Русский" and "English".
- **Documentation in English**, with a Russian copy next to it: `*.ru.md`.
- **More text is translated in advance.** Ren'Py: the engine's own menus, labels with links. RPG Maker: labels in the code of enabled plugins. Godot: everything a script writes to labels and lists, compiled `.gdc` included. Twine: templates such as `Day ${n}`, hints, SugarCube buttons.
- **A new program from scratch (Rust, Tauri 2), code name "Phoenix".** Ren'Py, RPG Maker MV/MZ, Godot and Twine. Text is taken from the files in advance, the rest is translated while you play, files with game text are not rewritten. The translation lies next to the game exe in `ob_translation/<language>.json`. Google translates parallel batches, Bing is the fallback, AI is optional. Tabs on top, the translation as a table with editing in the cell, extended cheats, a map with teleport, a separate window for Twine with its own saves.
- **Godot 3 and 4.** Text is taken from the `.pck` archive, including one embedded in the exe: scenes, scripts, dialogue, tables and the author's translations. Game files do not change, only `override.cfg` appears next to the exe, and the author's own file is restored. Cheats: speed, pause, variables with freezing, jumping between scenes, the author's hidden panels. Pictures, sound and fonts can be viewed and saved. If the translation did not connect in the game, the program says why.
- **Font replacement for Ren'Py and Godot.** If the game font lacks the needed letters, another one is used. In the overview you can always replace it, leave it alone or choose your own file.
- **A dense interface.** Its own title bar, a right-click menu instead of the browser one, a status bar. Cheats, translations, games and files share one table: sorting, editing in the cell, keyboard.
- **RPG Maker map and events.** The map is drawn from the game files, encrypted ones included. Events, walls and the hero are visible. You can open an event, run any of its pages, meet its conditions, move, erase, edit, create, copy and delete it. The original file is kept and restored with one button.
- **Author's language choice.** If the game already has several languages, you choose the one to translate from; a ready target language is offered first, then English. The game shows the chosen language by itself. Translations from other languages are kept. RPG Maker: `*-en-US.json` dictionaries, Ren'Py: the `tl/` folder, also inside `.rpa`.
- **More Ren'Py cheats.** Locked choices, the console, auto-advance, marking all scenes and pictures as seen, the author's screens, `persistent` data.
- **Game files tab.** Pictures, sound, video, fonts and text, including `.rpgmvp`, `.png_` and `.rpa` archives: view, save, replace and restore.
- **More cheats.** Skills, equipment and states of heroes, frozen values, the "Recently changed" filter, multipliers, screens from game plugins, jumping between Ren'Py scenes.
- **The "Auto" translator** goes through Google (two addresses), Yandex and Bing; a service that refused takes a rest, a long translation waits by itself. Ready AI options, in the cloud and on your computer; the model list comes from the service, every service has its own key.
- **A new emblem** and an icon made from it.
- **RPG Maker MV and MZ.** Labels from plugin settings, MV and MZ plugin commands, event scripts and the game's own data files are extracted in advance. Builds in `package.nw/` and `resources/app/` are understood. New cheats: common events, party members, skills, dialogue auto-advance, menu and saving at any moment, teleport to any map.
- **Twine: more text and cheats.** Text is also taken from the story script, variable values and widgets. New cheats: save anywhere, remember 200 steps back, no pauses or animations, show where a link leads. Message boxes are translated, letter-by-letter typing waits for the end of the line, choice lists give the game the original value.

### Changed
- **"Found while playing" is much shorter.** The same label with another number or in capitals no longer counts as new and is shown with the ready translation right away. Lines made only of codes and save dates stay out of the translation. In games you already opened the extra lines go away by themselves, lines you edited stay.
- **Tabs are under the game title**, and there is no separate "Events" tab: events open from the map.

### Fixed
- **Ren'Py: "Couldn't find file".** The game built an image name from the translated hero name. Now it gets the real name, and the translation is substituted while drawing. File names are not translated.
- **Ren'Py: the game scripts could not be read.** Large scripts were considered cut off, and `defaultdict`, `RevertableList`, `__builtin__` and the game's own classes dropped the whole file. On a Ren'Py 8.3 game 147 of 147 scripts are read.
- **Long names in tables** are shown in full on hover, the map list is wider, panel widths on the map and in files can be changed with the mouse and are remembered.
- **Dark maps.** A `.txt` with the same name lay next to the tile sheet, and the program took it instead of the picture. If a sheet still does not open, the map says so.
- **Ren'Py.** Speaker codes (`e`) no longer get into the translation, names from `Character(...)` and `_()` strings are not treated as service lines, a line in the character's quotes finds its translation.
- **RPG Maker: dialogue in games with their own language choice.** The game replaces lines from its dictionaries before showing them, so the program translates what will be shown (the language comes from the game settings) and skips drafts and extra languages. An unknown line waits up to 2.5 s for its translation. The game title is translated in the game window and in the program.
- **RPG Maker.** Speeding up the game no longer repeats key presses. The game title in the data does not change (in browser mode MV recognizes saves by it). `plugins.js` is not rewritten: our part is added at the end and removed byte for byte. A name on its own line is not glued to the dialogue. Fonts with Cyrillic as wide as a hieroglyph are replaced with a system one. Long descriptions shrink to fit the window.

### Removed
- **The old Python app.** Versions up to 7.36 stay in the releases and in the git history. Unity, Wolf RPG, TyranoScript and AjinSyoujyo are not supported in this release yet, but they are planned.

## 7.36 and earlier

Notes for the old Python version are in Russian: [CHANGELOG.ru.md](CHANGELOG.ru.md).
