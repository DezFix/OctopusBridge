<div align="center">

<img src="ui/emblem.png" width="120" alt="OctopusBridge logo">

# OctopusBridge

**Translation and cheats for single-player games on eight engines**

[![Release](https://img.shields.io/github/v/release/DezFix/OctopusBridge?include_prereleases&label=release&color=blue)](https://github.com/DezFix/OctopusBridge/releases)
[![License](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE)
![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-blue)

**English** · [Русский](README.ru.md)

[Download](https://github.com/DezFix/OctopusBridge/releases) · [Website](https://dezfix.github.io/octopusbridge/) · [What's new](CHANGELOG.md) · [Report a bug](https://github.com/DezFix/OctopusBridge/issues)

</div>

OctopusBridge translates games made with Ren'Py, RPG Maker, Wolf RPG, TyranoScript, Kirikiri, Godot, Unity, Unreal, Twine and QSP. It works for free and without keys, and the translation can be corrected by hand. While the game runs, you can change money, items and other values.

> **Version 8** is rewritten from scratch in Rust. The old Python version (7.36) is still on the [releases page](https://github.com/DezFix/OctopusBridge/releases).

![Overview of a game](docs/screenshots/overview-en.png)

## Features

- **Translation before you play.** Text is collected from the game files. What appears only at run time is translated while you play.
- **Game text is not rewritten.** The translation is stored in the `ob_translation` folder next to the game. The exceptions are Wolf RPG and RPG Maker 2000/2003: there the originals are kept and come back with one button.
- **Free translators.** Google, Yandex and Bing are switched automatically. DeepL or any OpenAI-compatible service can be connected with your own key, and the price is shown first.
- **AI that knows the characters.** Tell it who is who, how they speak and what the game is about.
- **Translation memory.** A line translated in one game is not translated again in another.
- **Suspicious lines.** The program finds untranslated, repeated and broken translations and redoes them.
- **Table and glossary.** Correct any line, replace in all of them, and keep names the same everywhere. The program finds names itself.
- **Sharing.** Give the translation to others as one file, or edit it in Excel.
- **Cheats.** Money, items, variables, scenes, speed and more, depending on the engine.
- **Auto clicker and recorded actions.** Repeat clicks and moves in any game.
- **Save editor.** For RPG Maker 2000 to MZ.
- **Japanese games without symbols.** An old game gets Windows in its own language, and the rest of the computer is not affected.
- **Screen translation.** For games whose engine the program does not know.
- **Why doesn't it work?** The program looks for the cause and offers a fix.
- **Files and maps.** View and replace pictures, sound and fonts, edit events on RPG Maker maps.
- **Text on pictures.** The program finds lettering, erases it and draws the translation. You confirm every picture.
- **Virus check.** The antivirus of your computer checks a new game once, and a clean game gets a mark.

![Map of a game](docs/screenshots/map-en.png)

## Supported engines

| Engine | Tested on real games |
|---|---|
| RPG Maker MV, MZ | Yes |
| Ren'Py | 8.3. Versions 6 and 7 not yet |
| Godot 3, 4 | Two games so far |
| Twine | SugarCube. Harlowe, Chapbook and Snowman not yet |
| RPG Maker XP, VX, VX Ace | Not yet |
| TyranoScript, TyranoBuilder, AjinSyoujyo | Not yet |
| RPG Maker 2000, 2003 | Not yet |
| Kirikiri (KAG scripts) | Not yet |
| Unreal Engine 4, 5 | Not yet, experimental |
| QSP | One game so far |
| Wolf RPG Editor | One game so far, version 2.23 |
| Unity 2020.2 and newer, C# builds | One game so far, version 2021.3 |
| Unity 2018 to 2020.1, 64-bit C# builds | Experimental, made-up games only |
| Unity IL2CPP, 64-bit | Not yet, experimental |

"Not yet" means that the engine works in tests on made-up games. What works in each engine is described in the [guide](docs/GUIDE.md#engines).

## Install

| File | Who it is for |
|---|---|
| `OctopusBridge_v….exe` | Everyone on Windows 10 and 11. No installation needed |

Download it from [Releases](https://github.com/DezFix/OctopusBridge/releases). The file is not signed, so Windows may show a warning: press **More info**, then **Run anyway**.

## Quick start

1. Drop the game folder or its exe into the window.
2. Press **Translate the game**.
3. Press **Play**.

The program opens in the language of Windows. You can change it in **Settings → Interface language**.

## Limitations

- **Keep a copy of your saves** and change only games you are allowed to change.
- **Experimental:** Unity games built with IL2CPP (64-bit). Written from the documentation and checked only on a made-up game.
- **Not supported:** Unity older than 2018 and 32-bit builds older than 2020.2 (IL2CPP is separate), Wolf RPG Pro, Kirikiri games whose author encrypted the scripts, and Unreal games with encrypted, signed or Oodle archives.
- **The virus check is not a guarantee.** An antivirus may miss a very new virus.
- **Lettering on a busy background** may leave a smudge.

## Privacy

Game text is sent to the translator you use. At startup the program asks GitHub about a new version, this can be turned off in **Settings**.

## Documentation

| Document | What it covers |
|---|---|
| [Guide](docs/GUIDE.md) | Engines, safety, text on pictures, updates |
| [Changelog](CHANGELOG.md) | What changed in each version |
| [Project map](PROJECTS.md) | Where things are in the code, checks and release |

## Build

You need Rust and WebView2, which is already part of Windows 11.

```powershell
cargo install tauri-cli --version "^2"
cd app
cargo tauri build --no-bundle
```

The result is `target/release/octopusbridge.exe`.

## Support

OctopusBridge is free. If you find it useful, you can support it on [Ko-fi](https://ko-fi.com/dezfix).

## License

[GPL-3.0](LICENSE). Text on the screen is read by the [PP-OCRv5](https://github.com/PaddlePaddle/PaddleOCR) networks, Apache-2.0: the program downloads them separately.

The QSP engine inside the program is unchanged: [the engine](https://github.com/QSPFoundation/qsp) (MPL 2.0) and [its web build](https://github.com/QSPFoundation/qsp-wasm-engine) (MIT). Licenses are in `core/vendor/qsp`.
