# Guide

**English** · [Русский](GUIDE.ru.md)

What works in each engine, how the program checks games and how to translate text on pictures.

## Engines

| Engine | Translation | Cheats | What to know |
|---|---|---|---|
| RPG Maker MV, MZ | Before launch and live | Yes | There is a map with events you can edit |
| Ren'Py, Godot, Twine | Before launch and live | Yes | |
| RPG Maker XP, VX, VX Ace | Before launch and live | Yes | No map. A small loader is added to the game scripts |
| TyranoScript | Before launch and live | Yes | Also works when the game is packed in `app.asar`, `package.nw` or its own exe |
| Wolf RPG | Before launch only | No | The translation is written into the game files |
| RPG Maker 2000, 2003 | Before launch only | No | The translation is written into the game files |
| QSP | Before launch and live | Yes | The game opens in the window of the program |
| Kirikiri | Before launch only | No | The translation is a separate archive next to the game |
| Unreal Engine 4, 5 | Before launch only | No | Experimental. The translation is a separate archive next to the game |
| Unity | Before launch and live | Yes | Our own plugin is added to the game. IL2CPP builds experimentally |

Everything the program adds to a game can be removed from the same window.

**Ren'Py and RPG Maker MV/MZ with closed files.** No real game has been checked yet. If some files cannot be read, start the game from the program: it collects their text itself, and the lines appear in the table marked "Collected by the game". They are not translated on their own, press translate for that. The game files are not changed.

**RPG Maker MV/MZ in one archive.** Works when the game is packed in `app.asar`, `package.nw` or its own exe. Code and data are copied to `ob_translation/unpacked`, the archive stays as it was. Events cannot be edited in such games. Not checked on real games yet.

**TyranoScript.** New Electron builds may forbid outside files. Then the program says that it could not connect.

**Wolf RPG.** The original files are kept and come back with one button. The mouse can be turned on for messages and choices. Games protected by the author (Wolf RPG Pro) are not supported.

**RPG Maker 2000 and 2003.** No real game has been checked yet. The original files are kept and come back with one button. A message that does not fit into four lines continues in the next window, long item descriptions may be cut off. The game takes letters from the Windows language; the program sets the right one for the game itself, see [Symbols instead of letters](#symbols-instead-of-letters).

**Kirikiri.** No real game has been checked yet. Files of the game are not changed: translated scripts go into `patch.xp3` or the next free number, and the game takes them first. Menus of the engine and text inside its code are not translated. Names that the game may use to find a voice or a portrait are shown among service lines. Encrypted scripts, scripts compiled into `.scn`, and games that do not load extra archives are not supported, and the program says so.

**Unreal Engine 4 and 5.** No real game has been checked yet. The program reads the game's own translation files (`.locres`) from its `.pak` archives and puts one archive of ours, `OctopusBridge_999_P.pak`, next to them. Files of the game are not changed.

- The translation replaces one language of the game. When started from the program, the game gets this language itself. If you start it in another way, choose the same language in its settings.
- Text that the author wrote right in scenes and code is not found.
- Archives that are encrypted, signed or compressed with Oodle, and games with anti-cheat are not supported. The program says so.
- Word forms such as `{N}|plural(one=…,other=…)` stay as they are.

**QSP.** One real game has been checked so far. Give the program a `.qsp` or `.gam` file or a folder with it. The window runs the official engine of a new version, and some old games were written for the earlier one:

- `a` and `$a` are one variable now. The program separates them if the game sets both, but a name put together while the game runs may be missed.
- New command words, for example `local` and `loop`, can no longer be names of variables.
- An error in the game code stops only the current action. The window shows its place and line, and you can go on.

Borders between the panels of the game can be dragged. To move a panel, press **View** at the top and drag it by its title strip.

Saves of other QSP players do not fit: the game keeps its own ones in the window. The game cannot start programs or go to the internet.

**Unity.** Ordinary builds from 2018 to 2020.1 are connected experimentally and only if they are 64-bit; older ones do not work yet. Games built with IL2CPP have a `GameAssembly.dll` file. Their support is experimental: no real game has been checked yet. Our plugin lies next to the game as `version.dll`, the game loads it itself, and one button removes it. 32-bit games, games with anti-cheat and games with a mod loader under the same name are not connected.

## Symbols instead of letters

Old games expect Windows in their own language. On the Overview tab choose **Windows language for this game**, for Wolf RPG, RPG Maker 2000 to VX Ace and Kirikiri. **Auto** picks it for RPG Maker 2000/2003 and Japanese Kirikiri games.

- Only the game is affected. Windows, its settings and other programs stay as they are.
- The window title may still show question marks. If the game starts another program, that one gets the usual language.
- If Windows does not allow this, the game starts as usual and the program tells you. This is so in the newest versions: Windows 11 24H2 (build 26100) and later.

## If something does not work

Press **Why doesn't it work?** on the Overview tab. The program checks the folder, the text, the translation, the connection and the translator, and offers a button where it can fix the problem. The report for AI has no game text, paths or keys.

## Finding a variable again

In **Cheats**, press the flag to the left of a variable or switch. It stays on top of the list, also after a restart. The list next to the search shows only the flagged ones. A search hides flagged lines that do not match. In Unity and Godot some values exist only in their own scene: the program shows how many flagged ones are missing now.

## Auto battle

In RPG Maker MV, MZ and VX Ace, tick **Auto battle** on the **Cheats** tab, section "Battle". The party picks attacks and skills by itself, the battle runs 8 times faster, and its messages turn by themselves. Talks in the middle of a battle are not skipped. The actions are picked by the engine of the game, so the party can lose: to be sure, turn on **The party takes no damage**. Plugins with their own battle system may ignore auto battle.

## Auto clicker and recorded actions

Start the game and open the **Tools** tab in the top right corner. Every tool has its own box. Press **Start** or **Record**: the game comes to the front by itself. Come back to the program and everything stops. Every recording has its own button to play it back.

The same without leaving the game:

| Key in the game | What it does |
|---|---|
| F6 | starts and stops the auto clicker |
| F7 | starts and finishes recording |
| F8 | plays the last chosen recording and stops it |

Every box has its own switch. A tool that is off does not work and leaves its keys to the game: F6 for the auto clicker, F7 and F8 for recording and playback. A quiet sound marks the start and the end.

The auto clicker presses a mouse button, Enter, Space, Z or X. The mouse clicks where the pointer is. The number is presses per second: 1 is the slowest, 20 the fastest. A recording remembers the way of the pointer, clicks and keys, up to 10 minutes. If the game misses presses at high speed, make it slower.

Everything works only while the game window is in front. Nothing you do in other programs gets into a recording. If the game stops responding, the presses stop. Recordings are kept on this computer in the data folder of the program, not in the game.

Not recorded: the mouse wheel, Alt, Win and the keys F6, F7, F8. In games where the mouse turns the camera, the turn may not repeat. Random events in the game do not repeat either: a recording presses the same places at the same time and does not look at the screen.

## Saves

The **Saves** tab opens save files of RPG Maker 2000 to MZ: money, items, hero values, variables and switches. The first edit makes a backup, and **Restore the game's version** brings it back. To see an edit, load that save in the game. Encrypted saves are not opened.

**Autosaves (RPG Maker MV and MZ).** Tick the box in **Saves → Autosaves**. The program makes a copy every five minutes and on a new map, but only when the hero can walk and has moved, so a stuck scene does not get into the copies. The newest copy is visible in the game: the last place, "Autosave", in the load list. To go back to an older one, double-click it in the program while the game runs. If the save menu comes from a plugin, that place may be missing; then take all copies from the program.

## Games with an unknown engine

On the start screen press **Translate from the screen**, start the game in a window and choose it in the list. Choose the language of the game: the first time the program downloads it from Hugging Face (13 to 22 MB) and then reads without the internet. Pictures are not sent anywhere, only the text that was read goes to the translator. The translation appears over the game, **F8** hides it. Nothing is added to the game. Handwritten and very small letters are read poorly, vertical Japanese lines and Arabic are not read. On a weak computer the translation comes with a delay.

## Translation quality

- **Characters.** On the Translation tab open **Tools → Characters**. The program lists who speaks and how much, when the game files show it. Set the gender, describe the manner of speech and tell about the game itself. Only the AI translator uses this. A right click on a character translates their lines again.
- **Translation memory.** Finished lines are remembered for all games in this language, on this computer only. A free translation never replaces an AI one, and your corrections come first. Turn it off or clear it in **Settings**.
- **Suspicious lines.** This filter on the Translation tab shows translations that look wrong: not translated, characters left, repeats, extra text, too long or too short. It is a guess, so check them. **Translate again** redoes them all; if the new answer is worse, the old one stays. Lines you corrected are never touched.
- **Glossary of the game.** Open **Tools → Glossary** on the Translation tab. **Found in the game** lists names and terms: suggest a translation, correct it and select the ones to keep. They apply to lines translated later. Free translators do not change the form of such words.
- **Replace.** Works on the lines shown in the table, so filter them first. The last replacement can be undone.
- **Share.** Also in **Tools**. Saves the translation to a file for another person, or to an Excel or CSV table: the original in the first column, the translation in the second. There are no game files inside, but there is the game's text. Before loading someone else's file the program shows what will change; your corrections stay unless you allow replacing them.
- **Paid translators.** For AI and DeepL the program shows the approximate price or number of characters first. It is an estimate: reasoning models use several times more.

## Safety

- **The program checks the game for viruses by itself** when you open it for the first time. The check is done by the antivirus already on your computer: Windows Defender, and ClamAV too if it is installed. The program does not send files anywhere or delete them.
- **If all is clean**, the program stays silent and the game gets a **Safe** mark. There is no second check until the programs of the game change (exe, dll and similar files). You can check again on the Overview tab.
- **If a virus is found**, the program names it and the file and asks before launch. It also asks if several signs meet in the code: it looks for browser passwords or wallets and goes online, adds itself to Windows startup, or downloads a program and starts it.
- **In doubt** means the antivirus did not recognize a virus but only suspects one. With games this is often a mistake.
- **Notes.** If the code is unusual but there is little evidence, the program says so on the Overview tab. The **Safe** mark stays and there is no question before launch.
- **False alarm?** Press **Not a virus** on the Overview tab. The program remembers the file itself and does not warn about the same plugin in other games either. If the file changes, it warns again. A finding of the antivirus is remembered for this game only.
- **If the antivirus did not answer**, there is no mark, and the program says so.
- **While the game runs**, the program tells you if the game turned on the camera or microphone. It cannot block them.
- **The mark is not a guarantee.** An antivirus may miss a very new virus.

## Text on pictures

Open **Tools → Picture translation** on the Translation tab.

1. The program finds pictures with lettering and translates it.
2. It erases the old lettering and draws the new one.
3. You compare "before" and "after" and confirm each picture.

- The program reads the text by itself. Choose the language on the pictures and download it with the button, once.
- Buttons, menus and signs on an even background come out well. If the background is too busy, the program warns you.
- Drawn logos and handwriting are often not recognized. Drag a frame around them and type the translation.
- Formats: `.png`, `.jpg`, `.webp` and `.bmp`. Pictures inside archives can be changed only in Ren'Py.

## Updates

When a new version comes out, an **Update** button appears in the header. The program downloads the file from GitHub, checks it and restarts. It never updates by itself. The check at startup can be turned off in **Settings**.
