# PROJECTS.md: project map and development journal

[Русская версия](PROJECTS.ru.md)

This document answers two questions:
1. **Where things are**, so a new agent does not dig again.
2. **What was fixed and when**, so nobody repeats the path or rolls back
   deliberate decisions.

Rules and bans are in `AGENTS.md`. Release notes are in `CHANGELOG.md`.
History is in `git log`. The journal and code of the old Python version are at the tag `7.36`.

---

# Project map

Design of the first version (in Russian): `docs/superpowers/specs/2026-12-22-phoenix-design.md`.

| Where | What |
|---|---|
| `core/src/detect.rs` | the engine, by the folder layout |
| `core/src/{rpgm,renpy,godot,twine,rpa}.rs` | text extraction, install and rollback |
| `core/src/{rgss,marshal}.rs` | RPG Maker XP/VX/Ace: archives, Ruby data, the loader, the exchange through files |
| `core/src/{tyrano,asar,zip}.rs` | TyranoScript and the archives it comes in |
| `core/src/unity.rs`, `core/hooks/unity/`, `core/build.rs` | Unity: reading its files, our plugin in C#, building it |
| `core/src/{wolf,dxa}.rs` | Wolf RPG files and `.wolf` archives |
| `core/src/pack.rs` | one way to read any game archive |
| `core/src/{pck,gres,smaz}.rs` | the Godot archive, its binary resources and compressed strings, read only |
| `core/src/lang.rs` | languages the author put into the game |
| `core/src/font.rs` | letters of a language and your own font file |
| `rpyc/` | reading Ren'Py `.rpyc` scripts |
| `core/src/mask.rs` | protection of game codes, the general form of a line, the glossary |
| `core/src/translate.rs` | Google, Yandex, Bing, AI |
| `core/src/project.rs` | the file `ob_translation/<language>.json` |
| `core/src/bridge.rs` | the 127.0.0.1 bridge: new lines, translations, commands |
| `core/hooks/` | scripts that work inside games |
| `core/src/assets.rs` | game files: list, decryption, replacement, restore |
| `core/src/world.rs` | RPG Maker maps and events, writing an event |
| `core/src/guard.rs` | game check before launch: signs in the code of every engine, disguised programs |
| `app/src/sensors.rs` | the Windows log of camera and microphone use, only for this game's programs |
| `app/src/ocr.rs` | reading text from pictures with Windows |
| `ui/retouch.js`, `ui/pictures.js` | text on pictures: calculations over pixels, and the "before / after" view |
| `ui/words.js`, `core/src/words.rs`, `words.tsv` | the glossary screen and the ready-made menu words |
| `core/src/launch.rs` | starting a game: a window instead of full screen, a Latin path for Wolf RPG |
| `core/src/update.rs`, `app/src/update.rs`, `ui/update.js` | updating the program from GitHub releases |
| `app/src/` | the window, launching games, the Twine page |
| `ui/` | the interface without a bundler: `lang.js` two languages, `grid.js` table and menu, `cheats.js`, `map.js` and `tiles.js` the map, `events.js` and `commands.js` events, `files.js`, `app.js` the window |

Checks:
`cargo test --workspace`, `node core/tests/hooks.mjs`, `node core/tests/ui.mjs`, `python core/tests/test_renpy_hook.py`, `python core/tests/test_godot_hook.py`, `ruby core/tests/test_rgss_hook.rb` (needs Ruby, always runs in CI).
Live network: `cargo test --release --test net -- --ignored --nocapture`.
Build, from `app`: `cargo tauri build --no-bundle`, the result is `target/release/octopusbridge.exe`.
Release: set the version in `Cargo.toml`, write its section in `CHANGELOG.md`, push the tag `v<version>`. GitHub Actions tests, builds and publishes it. The updater looks for the file `OctopusBridge_v<version>.exe`: do not rename it.

# Journal

- **2026-12-22.** First version. Measured: 2000 lines through Google in 1.3 s. Checked on sample games with fake engines, not on real games yet.
- **2026-12-22, RPG Maker.** MV behaviour was compared with the open corescript 1.6. MZ has no open source, so the differences (`newLineX(textState)`, `isGameActive`) are covered by presence checks. `String.format` in the engine also builds file paths: names are substituted only into phrases.
- **2026-12-22, game dictionaries.** On a game with its own language plugin less than a quarter of the dialogue matched, now it is 20645 of 20645; 23 thousand lines instead of 152 thousand. Check without printing text: `cargo run --release --example count -- <game folder>`. `core/src/lang.rs` repeats the substitution, `Project::sync` cleans old translation files (`version` 2).
- **2026-12-22, interface and map.** From feedback: too much empty space, the map could only teleport, there were no game files. Map files change only by the button "Write to the game", with `.ob_backup` left next to them. Checked on made-up games with a fake engine (the whole window, about 40 checks), not on real games yet.
- **2026-12-22, author's languages and Ren'Py.** `lang::list`, `pick`, `swap`: the game's languages, the default choice and the language file swap in `XMLHttpRequest`. Ren'Py: dialogue is matched with `tl/<language>` by number (`Translate.identifier`, `extract_rpyc_ids` in `rpyc`), the hook replaces `change_language`. When the language changes, the translation waits in `<language>.from-<author's language>.json`. `Project.version` 3. Made-up `.rpyc` for tests: `python core/tests/make_rpyc.py`. Not checked on real Ren'Py games.
- **2026-12-22, Ren'Py 8.** `.rpyc` parsing was checked on an 8.3 game (147 of 147 scripts, 36837 lines): `cargo run --release --example scripts -- <game folder>` shows the reasons for refusals without text. The hook ran on the real 8.3 engine with a made-up game: dialogue, `extend`, menus, screens, author's language, cheats. Ren'Py 6 and 7 are not checked on a real engine.
- **2026-12-22, Ren'Py names and Twine.** `hook_names`: `prefix_suffix("who")` gives the game the original, `names` remembers the translation for `Text.set_text`; checked on the 8.3 engine. Twine: `literals` and `phrase` in `core/src/twine.rs`. On a copy of a real SugarCube 2.37.3 game there were 57 lines, now 1775; of 245 lines on screen 155 are known in advance, the rest is translated on the fly. Snowman, Chapbook and Harlowe are not checked on real games. `Project.version` 4.
- **2026-12-22, the old app is gone.** The author's decision: the Python app is removed entirely, "Phoenix" moved from `phoenix/` to the root and became the base of the project. Only the `.rpyc` reader is left from the old one (it was `rust/ob_renpy_rpyc`).
- **2026-12-22, Godot 3 and 4.** We connect through `override.cfg` next to the exe: the engine reads it itself and loads `ob_translation/ob_octopus.gd`. The `.pck` archive does not change. One source, `core/hooks/godot.gd`, serves both versions: lines marked `#3` and `#4` are extra for the other version and are cut out. Behaviour was compared with the open source of versions 3.2 to 4.8; the script logic is checked in `test_godot_hook.py` on fake nodes. If there is no connection in 25 seconds, the program reads the engine log and writes the reason, taking only the lines about its own script. The author later ran it on a real game on another PC: translation works.
- **2026-12-22, Ren'Py font.** If the game font lacks letters of the target language, the hook takes another one; you can choose your own file. Checked on the 8.3 engine.
- **2026-12-23, why so much was "found while playing".** The program looked up an exact match, but the game showed the same label with another number ("Day 5" in the file, "Day 6" on screen), in capitals, or with a link tag that looked like a path. Lines made only of codes and save dates were added as well. Now `mask::fold` brings a line to a general form, `Project::played` wakes the known line instead of adding a second one, and the hooks guess numbers and capitals themselves. More text is taken in advance: Ren'Py engine menus, labels in RPG Maker plugin code, assignments to `text` and calls like `add_item` in Godot scripts (also compiled `.gdc`), Twine templates, hints and the SugarCube dictionary. Single words from code are kept as service lines and translated only when the game shows them. Counted on the lines already recorded: Ren'Py 8.3 had 47, now 1; SugarCube had 40, now 28, most of them assembled by the game on the fly. RPG Maker and Godot are checked only on made-up games. `Project.version` 5.
- **2026-12-23, two languages.** `ui/lang.js`: Russian labels are the keys, English is the dictionary. The choice is kept in `localStorage`; "Auto" follows the Windows language. Line places and Rust errors stay Russian in files and are translated when shown.
- **2026-12-23, RPG Maker XP/VX/Ace, TyranoScript, Wolf RPG.** The author has no such games on this PC, so everything is checked on made-up ones built in `core/tests/engines.rs`; formats were compared with open sources (RGSS specification, TyranoScript, DXArchive, WolfTL). RGSS: scripts inside an encrypted archive win over loose ones, so the archive is edited in place and the change is journaled in `ob_translation/rgss.json` before writing. Old Ruby has no usable network, the hook and the program exchange `ask.json` and `answer.txt`. `rgss_hook.rb` must stay in Ruby 1.8 syntax and ASCII; its test runs in CI. TyranoScript: `tyrano.js` wraps the `text` tag; for asar a `resources/app` folder is placed next to the archive, for zip a translated copy is made and the original is not touched. Wolf: names of data and events are never translated, the game looks them up. Plain HTML games were dropped from the plans by the author's decision. `Project.version` 6.
- **2026-12-23, text on pictures.** The author chose a semi-automatic way without AI: `Windows.Media.Ocr` reads, the usual translators translate, the canvas in the window erases and draws. Editing always starts from the original (`Assets::original`), so a second edit does not spoil the picture. Erasing fills each point from the nearest untouched ones on four sides; the program says when the background is too busy. Checked in the real window on made-up pictures in English. Japanese is not checked: this PC has only English recognition.
- **2026-12-23, safety.** The author accepted the check before launch and the camera and microphone log, and dropped blocking the internet: it needs administrator rights. Both only read: the process of the game is not touched. Signs have two levels, and only the higher one asks before launch. Not checked on real games: false alarms are possible, collect them from the author.
- **2026-12-23, header and zoom.** Feedback: nobody guessed that the game name leads back to the list, so there is an "All games" button and icons. The zoom is the WebView one (`setZoom`), capped so that the page never gets smaller than 900 by 560 points: otherwise the header buttons would leave the window. The applied value is kept in `sessionStorage`, because changing the language reloads the page and the zoom stays.
- **2026-12-23, Wolf RPG start, window and mouse.** Version 2.x reads its path in the Japanese code page, so Cyrillic folders break it: `launch::alias` makes a directory junction in `ProgramData` (no administrator rights) and removes it after the game. `Game.ini`: `WindowModeFlag` 1 is a window, 0 is full screen; checked in the engine code, the old value waits in `ob_translation/window.txt`. Mouse: system variables 73 and 74 are set to 1 by two commands at the start of an "always parallel" common event. Other engines learn about the window from the variable `OCTOPUS_WINDOWED`, Godot from `--windowed`. The author chose to keep Windows text recognition for now; PaddleOCR models (about 35 MB) are the candidate for later.
- **2026-12-23, Wolf RPG page marks, CSV scenes, font.** Found on the author's game (version 2.23), numbers only. A string compared by command 112 that is also a separate ASCII line of a longer text is a page mark: it is never translated and always splits the text (`pieces` in `wolf.rs`). Command 251 loads CSV into a database; bit `0x1000` of its fourth argument means writing, such tables are skipped. Only text cells are rewritten, the header and the rest stay byte for byte. The width of the text window is learned from the column itself. Font: strings 3 to 6 of `Game.dat`; Yu Gothic UI was checked in the engine itself on an empty game with made-up text, and so was loading a translated CSV. `Project.version` 7. Not checked: walking through the real game with a full new translation.
- **2026-12-23, updates from GitHub.** The Tauri updater needs an installer and signing keys, and the program is a single exe, so `update.rs` does it itself. "Latest" on GitHub is the old 7.36, therefore the newest tag of the form `v8…` is chosen, alphas included. The file is checked against the `digest` from the GitHub API; a release without it is not offered. This protects from a broken download, not from a stolen GitHub account: there is no separate signature. The running exe is renamed to `.ob_old`, the new one takes its name, the old one is deleted by the new version at startup. Checked live: a build that called itself alpha.1 cancelled a download, then updated to the real alpha.2 and restarted.
- **2026-12-24, Unity.** The author lifted the ban on working inside the game process and asked for our own plugin instead of BepInEx and XUnity. Since 2020.2 the engine reads its library list from `ScriptingAssemblies.json` and start methods from `RuntimeInitializeOnLoads.json`; we add ourselves to both and put `OctopusBridge.dll` into `Managed`. `build.rs` compiles the plugin with the C# compiler of .NET Framework against `stubs.cs`, which holds only signatures, so no ready library is kept in the repository. The link goes through files, as in RPG Maker XP. Checked on a real game (2021.3.45): loading through the two lists works, 31 of 32 labels of the main menu were replaced. The first launch by the author stayed in English, its error was lost; since then a failure of one label does not stop the others and is shown on the Cheats tab. The author then confirmed that the game is translated. IL2CPP waits until somebody finds a game to test on. Cheats: health and food often sit in a class every character has, so fields named like `player` show who the player is; those values go first, then classes the game has one of, then the rest, lists last. A number is tied to an object for good, otherwise an edit could hit another character. In the game scene the health of the player was found and changed. Reading static fields for cheats can start a class of the game earlier than usual.
