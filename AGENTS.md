# AGENTS.md: the working contract of OctopusBridge

[Русская версия](AGENTS.ru.md)

This file is the **single source of rules** for any agent (opencode, subagents,
future sessions). Read it in full before changing any code. If the Russian copy
differs, this file wins.

---

## 0. What this project is

**OctopusBridge** is a Windows program written in Rust and Tauri 2. It provides
translation and cheats for single-player games on Ren'Py, RPG Maker (2000 to MZ),
Wolf RPG, TyranoScript, Kirikiri, Godot 3/4, Unity (C# builds, 2020.2+; IL2CPP experimentally) and Twine.
Planned: older Unity versions.

- GPL-3.0 license, public GitHub repository: `DezFix/OctopusBridge`.
- The development branch is `main`. The branch `archive/octopus-8` is a frozen snapshot
  of an old rework. **Do not touch it.**
- The old Python version was removed in 8.0 and is available at the tag `7.36`. Do not bring it back.
- The project map and journal are in `PROJECTS.md`, the changes in `CHANGELOG.md`.

---

## 1. Hard bans (breaking them breaks the project)

1. **Honest and legal methods only.** On 2026-12-24 the owner lifted the old ban on
   working inside the game process: the result matters, not the way to it.
   What stays:
   - only single-player games. No bypassing of copy protection, anti-cheat or encryption
     that the author put there on purpose;
   - no viruses, miners, hidden network traffic or collection of data;
   - our own code goes into games, not other people's plugins (no BepInEx, no XUnity);
   - everything added to a game is removed completely with one button;
   - a hook loaded by the game itself is better than blind memory search:
     searching memory for values broke real games in 7.x.
2. **Do not read or print text from games** in a report, log or test. Diagnostics
   rely on numbers (`entries`, `candidates`, `objects`, `fonts`) and structural
   signs (asset names, `m_FontNames`, lengths). If a sample line is needed,
   make up a synthetic one.
3. **Safe edits**: what the game writes to files or the registry we edit safely
   (backup + check + rollback). Values of a running game are changed only through our hook
   inside it, by the author's own names. If a value cannot be reached, the UI must
   honestly say so instead of staying silent.
4. **Do not commit** without an explicit request from the owner.
5. **Do not break other engines.** A Twine fix must not break RPG Maker or Ren'Py:
   run the whole test set after every change (section 4).

---

## 2. Architecture boundaries

```
rpyc   : reads Ren'Py scripts. Depends on nothing.
core   : engines, translation, the bridge to the game. NO window and no Tauri, tested without games.
app    : the window, launching games, commands for the interface.
ui     : the interface: plain HTML, CSS and JS without a bundler.
core/hooks : scripts that work inside games.
```

- Dependencies only go down: `app` → `core` → `rpyc`.
- Files with game text are not rewritten: the translation lives in `ob_translation/`
  next to the game, and the game takes it through a hook and a bridge on `127.0.0.1`.
  The exceptions are Wolf RPG and RPG Maker 2000/2003: they cannot run scripts, so their files are translated
  with a backup and a full rollback. RPG Maker XP/VX/Ace has no network: its hook talks to the
  program through files in `ob_translation/live/`.
- The Ren'Py hook works on both Python 2 and Python 3. The RPG Maker hook is ES5.
- Honesty beats convenience: if something is missing, the interface says so directly.
  No stubs that report success.

---

## 3. Agent roles

### 3.1 opencode: lead developer (in charge of the project)
- Keeps the plan, makes architecture decisions, works through the owner's bug reports.
- **All research and edits go through subagents** (Task tool). An agent studies the
  code or data → opencode puts together a fix plan → the owner approves → an agent edits →
  opencode runs the tests and builds the exe.
- Answers the owner **in Russian**.
- Must keep `AGENTS.md`, `PROJECTS.md` and `CHANGELOG.md` in order.

### 3.2 Research subagent (`explore`)
- Read only. Edits nothing.
- Must return a report with exact `path:line` references, not general words.

### 3.3 Implementation subagent (`general`)
- Edits according to the approved plan.
- Must add or update a test for every fix and run `cargo test --workspace`.

### 3.4 Review subagent
- Checks someone else's diff for: broken layer boundaries, a missing test,
  honesty of messages to the user, false promises in the UI.

---

## 4. The required work cycle

1. **Reproduce** on a real object or on a made-up game.
2. **Understand the mechanism**: fix the cause, not the symptom.
3. **The test fails first.** A test must not need a real game.
4. **Minimal fix.** Do not rewrite what is next to it.
5. **Run everything** (below).
6. **Write it down in `CHANGELOG.md` and `PROJECTS.md`.**

```powershell
cargo test --workspace
node core/tests/hooks.mjs
node core/tests/ui.mjs
python core/tests/test_renpy_hook.py
python core/tests/test_godot_hook.py
# The Unity plugins (core/hooks/unity and core/hooks/il2cpp) are built and tested by cargo itself
ruby core/tests/test_rgss_hook.rb   # needs Ruby; CI always runs it

# Build, from the app folder -> target\release\octopusbridge.exe
cargo tauri build --no-bundle
```

---

## 5. Common mistakes

- **Do not translate names and keys the game looks things up by.** Ren'Py builds an
  image name from the hero's name, RPG Maker builds paths from strings. The translation
  is substituted while drawing, the game gets the original value.
- **The type of the original value is law** in cheats and saves: a `bool` must not
  become `0/1`.
- **If text extraction changed**, raise `SCAN` in `core/src/project.rs`,
  otherwise games that were already opened will not see the new lines.
- **The game author's settings** are restored by a cheat when it is turned off.

---

## 6. Code rules

- Comments and docstrings are **in Russian** and explain *why*, not *what*.
- Interface texts are short. A description does not repeat its heading.
- **The interface has two languages.** A label in the code is Russian, inside `` tx`…` ``;
  its English pair goes to `ui/lang.js`. Messages from Rust are added there too.
  `core/tests/ui.mjs` fails if a pair is missing.
- **The documentation has two languages.** English is the main one, the Russian copy lies
  next to it as `*.ru.md`. Both are updated together.
- No `TODO` or stubs in anything the user sees.
- Diagnostics: numbers and structural facts, **no game text**.
- Any write to game files: backup → atomic write → check by reading back.
