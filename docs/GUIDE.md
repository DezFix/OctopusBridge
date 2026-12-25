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
| Unity | Before launch and live | Yes | Our own plugin is added to the game. IL2CPP builds experimentally |

Everything the program adds to a game can be removed from the same window.

**TyranoScript.** New Electron builds may forbid outside files. Then the program says that it could not connect.

**Wolf RPG.** The original files are kept and come back with one button. The mouse can be turned on for messages and choices. Games protected by the author (Wolf RPG Pro) are not supported.

**Unity.** Ordinary builds older than 2020.2 do not work yet. Games built with IL2CPP have a `GameAssembly.dll` file. Their support is experimental: no real game has been checked yet. Our plugin lies next to the game as `version.dll`, the game loads it itself, and one button removes it. 32-bit games, games with anti-cheat and games with a mod loader under the same name are not connected.

## Safety

- **Before launch** the program reads the code and files of the game and shows what it can do: start other programs, download files, use the camera or microphone, go online, run hidden code. If it finds something an ordinary game does not need, it asks you first.
- **While the game runs** the program watches the Windows log and tells you if the game turned on the camera or microphone. It cannot block them.
- **Not sure?** Press **Copy a report for AI** on the Safety tab and paste it into a chat with any AI. It holds the question, the findings and the code around them.
- **This is not an antivirus.** The check knows typical signs. What it could not read is counted separately, and files of the engine itself are not compared with the originals.

## Text on pictures

1. The program finds pictures with lettering and translates it.
2. It erases the old lettering and draws the new one.
3. You compare "before" and "after" and confirm each picture.

- Text is read by Windows itself, in the languages installed in it. Others, such as Japanese, are added in the Windows settings.
- Buttons, menus and signs on an even background come out well. If the background is too busy, the program warns you.
- Drawn logos and handwriting are often not recognized. Drag a frame around them and type the translation.
- Formats: `.png`, `.jpg`, `.webp` and `.bmp`. Pictures inside archives can be changed only in Ren'Py.

## Updates

When a new version comes out, an **Update** button appears in the header. The program downloads the file from GitHub, checks it and restarts. It never updates by itself. The check at startup can be turned off in **Settings**.
