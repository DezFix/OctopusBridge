<p align="center">
  <img src="ui/emblem.png" width="160" alt="OctopusBridge">
</p>

<h1 align="center">OctopusBridge</h1>

<p align="center"><b>Translation and cheats for single-player Ren'Py, RPG Maker, Wolf RPG, TyranoScript, Godot, Unity and Twine games</b></p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0-blue.svg" alt="GPL-3.0"></a>
  <a href="https://github.com/DezFix/OctopusBridge/releases"><img src="https://img.shields.io/github/v/release/DezFix/OctopusBridge?include_prereleases&color=blue" alt="Release"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%2F11-blue" alt="Windows 10/11">
  <a href="https://ko-fi.com/dezfix"><img src="https://img.shields.io/badge/Ko--fi-support-FF5E5B?logo=ko-fi&logoColor=white" alt="Ko-fi"></a>
</p>

<p align="center"><a href="README.ru.md">Русская версия</a></p>

> **Version 8 is an early alpha**, rewritten from scratch in Rust. The interface is in English and Russian. The old Python version (7.36) is still available on the [releases page](https://github.com/DezFix/OctopusBridge/releases).

![Overview](docs/screenshots/overview-en.png)

## What it does

- **Translates the whole game before you play.** Text is collected from the game files and translated in parallel batches. Anything that appears only at run time is translated while you play.
- **Leaves the game text alone.** The translation is stored in `ob_translation` next to the game, not written into its files. Wolf RPG is the one exception, see below.
- **Free translators, no keys.** Google, Yandex and Bing, switched automatically. Any OpenAI-compatible AI service is optional.
- **A table you can edit.** Original, translation, place and status, with editing right in the cell.
- **Your own glossary.** Names stay the same everywhere; import and export as a file. Common menu items are translated right out of the box.
- **Cheats while the game runs.** Money, items, variables, switches, scenes, speed and more, depending on the engine.
- **Game files and maps.** View, export and replace images, sound and fonts. RPG Maker maps are drawn with their events, which you can edit.
- **Text on pictures, without AI.** The program finds pictures with text, translates it, erases the old lettering and draws the new one. You see "before" and "after" and confirm every picture.

![Map](docs/screenshots/map-en.png)

## Supported engines

| Engine | Tested on real games |
|---|---|
| RPG Maker MV / MZ | yes |
| Ren'Py | 8.3; versions 6 and 7 not yet |
| Godot 3 and 4 | one game so far |
| Twine | SugarCube; Harlowe, Chapbook and Snowman not yet |
| RPG Maker XP, VX and VX Ace | not yet |
| TyranoScript, TyranoBuilder, AjinSyoujyo | not yet |
| Wolf RPG Editor | one game so far, version 2.23 |
| Unity 2020.2 and newer, C# builds | one game so far, version 2021.3 |

"Not yet" means the engine works on made-up games in tests, and nobody has checked a real one.

**What to know about the new engines**

- **RPG Maker XP, VX, VX Ace:** live translation and cheats. There is no map tab for them. One small loader is added to the game scripts and removed on request.
- **TyranoScript:** live translation and cheats, also when the game is packed in `app.asar`, `package.nw` or its own exe. Recent Electron builds may forbid outside files, then the program says it could not connect.
- **Wolf RPG:** the translation is written into the game files, the originals are kept and come back with one button. There are no cheats and no live translation. The mouse can be turned on for messages and choices. Games protected by the author (Wolf RPG Pro) are not supported.
- **Unity:** live translation and cheats for games with a `Managed` folder. Our own plugin is added to the game and removed on request.

**Planned, not supported yet:** Unity games built with IL2CPP (`GameAssembly.dll`) and Unity older than 2020.2.

**Safety**

- Before launch the program reads the game's code and files and shows what the game can do: start other programs, download files, use the camera or microphone, go online, run hidden code. If something an ordinary game does not need is found, it asks before launch.
- While the game runs, the program watches the Windows log and tells you if the game turned on the camera or microphone. It cannot block them.
- This is not an antivirus. It knows typical signs and can miss well hidden code. What it could not read is counted separately. Files of the engine itself are not compared with the originals.

**Text on pictures**

- Reading is done by Windows itself. It knows the languages installed in Windows; others, such as Japanese, are added in its settings.
- Buttons, menus and signs on an even or smoothly changing background come out well. On a busy background a smudge may remain, and the program warns about it. Drawn logos and handwriting are often not recognized: drag a frame around them and type the translation.
- Works for `.png`, `.jpg`, `.webp` and `.bmp`. Pictures inside archives can be changed only in Ren'Py.

## How to use

1. Download the exe from the [releases page](https://github.com/DezFix/OctopusBridge/releases). No installation needed. It is unsigned, so Windows may warn you: **More info**, then **Run anyway**.
2. Drop the game folder or its exe into the window.
3. Press **Translate the game**, then **Play**.

The program speaks the language of Windows. You can switch between English and Russian in **Settings**, **Interface language**.

When a new version comes out, an **Update** button appears in the header: the program downloads it from this page's releases, checks it and restarts. To find out, it asks GitHub at startup; you can turn this off in **Settings**.

Keep a copy of your saves and only modify games you are allowed to.

## Build

You need Rust and WebView2 (already part of Windows 11).

```powershell
cargo install tauri-cli --version "^2"
cd app
cargo tauri build --no-bundle
```

The file appears in `target/release/octopusbridge.exe`.

## License

[GPL-3.0](LICENSE). Found a bug? [Open an issue](https://github.com/DezFix/OctopusBridge/issues). Want to help development? [Ko-fi](https://ko-fi.com/dezfix).
