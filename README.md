<p align="center">
  <img src="ui/emblem.png" width="160" alt="OctopusBridge">
</p>

<h1 align="center">OctopusBridge</h1>

<p align="center"><b>Translation and cheats for single-player Ren'Py, RPG Maker, Godot and Twine games</b></p>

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
- **Leaves the game text alone.** The translation is stored in `ob_translation` next to the game, not written into its files.
- **Free translators, no keys.** Google, Yandex and Bing, switched automatically. Any OpenAI-compatible AI service is optional.
- **A table you can edit.** Original, translation, place and status, with editing right in the cell.
- **Cheats while the game runs.** Money, items, variables, switches, scenes, speed and more, depending on the engine.
- **Game files and maps.** View, export and replace images, sound and fonts. RPG Maker maps are drawn with their events, which you can edit.

![Map](docs/screenshots/map-en.png)

## Supported engines

| Engine | Tested on real games |
|---|---|
| RPG Maker MV / MZ | yes |
| Ren'Py | 8.3; versions 6 and 7 not yet |
| Godot 3 and 4 | one game so far |
| Twine | SugarCube; Harlowe, Chapbook and Snowman not yet |

**Planned, not supported yet:** Unity, Wolf RPG, TyranoScript, AjinSyoujyo and plain HTML games. For now they are only in the old version 7.36.

Not supported: RPG Maker XP, VX and Ace, games packed in `app.asar`, text drawn inside images.

## How to use

1. Download the exe from the [releases page](https://github.com/DezFix/OctopusBridge/releases). No installation needed. It is unsigned, so Windows may warn you: **More info**, then **Run anyway**.
2. Drop the game folder or its exe into the window.
3. Press **Translate the game**, then **Play**.

The program speaks the language of Windows. You can switch between English and Russian in **Settings**, **Interface language**.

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
