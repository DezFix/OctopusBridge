//! Ren'Py: извлечение из `.rpyc`, `.rpy` и архивов, установка одного файла.
//! Показ текста перехватываем в `translate_string`: через неё идёт всё.

use crate::detect::Game;
use crate::lang::{known, Own};
use crate::rpa::{self, Rpa};
use crate::{files, mask, Found, Res};

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

const HOOK: &str = include_str!("../hooks/renpy.rpy");
const MODULE: &str = include_str!("../hooks/renpy_hook.py");
const FILE: &str = "ob_octopus.rpy";
const MODULE_FILE: &str = "ob_octopus_hook.py";
const FONT: &str = "ob_octopus_font.";

/// имя без расширения: (скомпилированный, исходник)
type Scripts = HashMap<String, (Option<Vec<u8>>, Option<Vec<u8>>)>;

/// Папка языка в `tl/`: («english», остаток пути).
fn tl(rel: &str) -> Option<(&str, &str)> {
    let r = rel.get(..3).filter(|h| h.eq_ignore_ascii_case("tl/")).map(|_| &rel[3..])?;
    r.split_once('/')
}

fn script(n: &str) -> bool {
    [".rpyc", ".rpymc", ".rpy", ".rpym"].iter().any(|e| n.ends_with(e))
}

/// Языки из папки `tl/`. Первым идёт язык самой игры, его название Ren'Py не хранит.
pub fn langs(game: &Game) -> Vec<Own> {
    let dir = game.root.join("game");
    let mut names = BTreeSet::new();
    let mut add = |rel: &str| {
        if let Some((l, _)) = tl(rel).filter(|_| script(rel)) {
            // None это правки языка игры, piglatin учебный пример движка
            if l != "None" && l != "piglatin" && !l.starts_with('_') {
                names.insert(l.to_string());
            }
        }
    };
    for p in files::walk(&dir) {
        if rpa::is(&p) {
            Rpa::open(&p).iter().flat_map(|a| a.index.keys()).for_each(|n| add(n));
        } else {
            add(&p.strip_prefix(&dir).unwrap_or(&p).to_string_lossy().replace('\\', "/"));
        }
    }
    if names.is_empty() {
        return vec![];
    }
    let own = Own { code: String::new(), short: String::new(), name: "Язык автора".into(), now: true };
    let more = names.into_iter().map(|n| {
        let (short, name) = known(&n).unwrap_or(("", n.clone()));
        Own { code: n, short: short.into(), name, now: false }
    });
    [own].into_iter().chain(more).collect()
}

/// Скрипты игры, готовый перевод автора и сколько не открылось архивов и файлов в них.
fn collect(dir: &Path, from: Option<&str>) -> Res<(Scripts, Scripts, usize, usize)> {
    let mut scripts = Scripts::new();
    let mut ready = Scripts::new();
    let (mut locked, mut broken) = (0, 0);
    let mut put = |rel: &str, data: Vec<u8>| {
        let low = rel.to_lowercase();
        if low.starts_with("ob_octopus") {
            return;
        }
        // tl это готовые переводы автора, нужен из них только выбранный
        let (rel, scripts) = match tl(rel) {
            Some((l, r)) if Some(l) == from => (r, &mut ready),
            Some(_) => return,
            None => (rel, &mut scripts),
        };
        if let Some(s) = rel.strip_suffix(".rpyc").or(rel.strip_suffix(".rpymc")) {
            scripts.entry(s.into()).or_default().0 = Some(data);
        } else if let Some(s) = rel.strip_suffix(".rpy").or(rel.strip_suffix(".rpym")) {
            scripts.entry(s.into()).or_default().1 = Some(data);
        }
    };
    let all = files::walk(dir);
    for p in all.iter().filter(|p| rpa::is(p)) {
        match Rpa::open(p) {
            Ok(a) => {
                for n in a.index.keys().filter(|n| script(n)) {
                    // Один испорченный файл не должен отнимать весь остальной текст
                    match a.read(n) {
                        Ok(d) => put(n, d),
                        Err(_) => broken += 1,
                    }
                }
            }
            Err(_) => locked += 1,
        }
    }
    // Файл в папке важнее того же файла в архиве, так делает и сам Ren'Py
    for p in &all {
        let rel = p.strip_prefix(dir).unwrap_or(p).to_string_lossy().replace('\\', "/");
        if script(&rel) {
            put(&rel, std::fs::read(p).map_err(|e| files::err("Не удалось прочитать", p, e))?);
        }
    }
    Ok((scripts, ready, locked, broken))
}

/// Архивы и скрипты, из которых текст не достать.
pub fn gaps(game: &Game) -> usize {
    let Ok((scripts, _, locked, broken)) = collect(&game.root.join("game"), None) else { return 1 };
    let bad = |(rpyc, rpy): &(Option<Vec<u8>>, Option<Vec<u8>>)| rpy.is_none() && rpyc.as_ref().is_some_and(|d| ob_renpy_rpyc::extract_rpyc_ids(d).is_err());
    locked + broken + scripts.values().filter(|s| bad(s)).count()
}

pub fn extract(game: &Game, from: Option<&str>) -> Res<Vec<Found>> {
    let from = from.filter(|f| !f.is_empty());
    let (scripts, ready, locked, broken) = collect(&game.root.join("game"), from)?;
    let mut own = Ready::new(&ready);
    let mut names: Vec<_> = scripts.keys().cloned().collect();
    names.sort();
    let mut out = vec![];
    let mut failed = broken;
    let mut parsed: Vec<_> = names.iter().map(|n| scripts[n].0.as_ref().and_then(|d| ob_renpy_rpyc::extract_rpyc_ids(d).ok())).collect();
    // Герои часто описаны в одном файле, а говорят в других
    let mut cast: HashMap<String, String> = HashMap::new();
    // Первая строка в `Character(...)` это имя, дальше идут цвет и картинка
    parsed.iter().flatten().flatten().filter_map(hero).for_each(|(v, n)| {
        cast.entry(v).or_insert(n);
    });
    for (n, got) in names.into_iter().zip(parsed.iter_mut().map(Option::take)) {
        let rpy = &scripts[&n].1;
        if let Some(list) = got {
            // Имя говорящего записано сразу после его реплики
            let who: Vec<String> = (0..list.len())
                .map(|i| list.get(i + 1).filter(|e| list[i].kind == "dialogue" && e.kind == "speaker" && e.label == list[i].label))
                .map(|e| e.map_or(String::new(), |e| literal(&e.text).or_else(|| cast.get(e.text.split_whitespace().next()?).cloned()).unwrap_or_default()))
                .collect();
            for (mut e, who) in list.into_iter().zip(who) {
                if e.kind == "speaker" {
                    // Говорящий записан кодом: `e` это переменная, `"Eileen"` уже имя
                    let Some(name) = literal(&e.text) else { continue };
                    e.text = name;
                }
                let hint = e.kind.strip_prefix("python:").unwrap_or_default();
                let (place, sure) = match e.kind.as_str() {
                    // Правка языка игры: показывается новая строка, а не старая
                    "new" => ("Интерфейс", true),
                    _ if named(hint, &e.text) => ("Имя", true),
                    _ if marked(hint, &e.text) => ("Интерфейс", true),
                    "dialogue" => ("Реплика", true),
                    "speaker" => ("Имя", true),
                    "choice" | "menu" => ("Выбор", true),
                    "screen" => ("Экран", true),
                    "translated_string" => ("Интерфейс", true),
                    _ => ("Код", false),
                };
                let from = out.len();
                own.push(&mut out, &e, place, sure);
                let who = mask::name("renpy", own.strings.get(&who).unwrap_or(&who));
                out[from..].iter_mut().for_each(|f| f.who.clone_from(&who));
            }
        } else if let Some(d) = rpy {
            let mut list = vec![];
            source(&String::from_utf8_lossy(d), &mut list);
            // Номеров реплик в исходнике нет: если у автора есть готовые, берём их ниже
            out.extend(list.into_iter().filter(|f| own.said.is_empty() || f.place != "Реплика").map(|f| own.other(f)));
        } else {
            failed += 1;
        }
    }
    own.rest(&mut out);
    if !out.is_empty() {
        engine(&game.root, &own, &mut out);
    }
    if out.is_empty() {
        return Err(if locked > 0 {
            "Архивы игры защищены, текст из них не прочитать. Запустите игру: строки будут переводиться по ходу.".into()
        } else if failed > 0 {
            "Не удалось разобрать скрипты игры. Запустите игру: строки будут переводиться по ходу.".into()
        } else {
            "В игре не найден текст.".into()
        });
    }
    Ok(out)
}

/// Надписи самого движка: вопросы о выходе и перезаписи, дни недели у сохранений.
/// Окна разработчика и озвучку для незрячих не берём: игрок их не видит.
fn engine(root: &Path, own: &Ready, out: &mut Vec<Found>) {
    const FILES: &[&str] = &["00action_file", "00action_other", "00gallery", "00gamepad", "00gui", "00keymap", "00layout", "00library"];
    let mark = regex::Regex::new(r#"\b_\(\s*u?(?:"((?:[^"\\]|\\.)*)"|'((?:[^'\\]|\\.)*)')\s*\)"#).unwrap();
    let dir = root.join("renpy/common");
    for name in FILES {
        let mut list = vec![];
        if let Ok(t) = files::read_text(&dir.join(format!("{name}.rpy"))) {
            for c in t.lines().filter(|l| !l.trim_start().starts_with('#')).flat_map(|l| mark.captures_iter(l)) {
                list.push(ob_renpy_rpyc::text::decode_rpy_literal(c.get(1).or(c.get(2)).map_or("", |m| m.as_str())));
            }
        } else if let Some(all) = std::fs::read(dir.join(format!("{name}.rpyc"))).ok().and_then(|d| ob_renpy_rpyc::extract_rpyc_ids(&d).ok()) {
            list.extend(all.into_iter().filter(|e| marked(e.kind.strip_prefix("python:").unwrap_or_default(), &e.text)).map(|e| e.text));
        }
        for s in list {
            // Шаблон даты вида «%A, %B %d» переводчик только испортит
            if !s.contains("{#file_time}") && !s.contains("%A") && !s.contains("%b") {
                push(out, own.strings.get(&s).unwrap_or(&s), "Меню движка", true);
            }
        }
    }
}

/// Готовый перевод автора, с которого переводим дальше.
struct Ready {
    /// Номер реплики: её строки на выбранном языке. Флаг: уже взяты.
    said: BTreeMap<String, (Vec<String>, bool)>,
    /// Интерфейс: было, стало.
    strings: HashMap<String, String>,
}

impl Ready {
    fn new(ready: &Scripts) -> Self {
        let mut o = Ready { said: BTreeMap::new(), strings: HashMap::new() };
        let mut names: Vec<_> = ready.keys().collect();
        names.sort();
        for n in names {
            let (rpyc, rpy) = &ready[n];
            if let Some(list) = rpyc.as_ref().and_then(|d| ob_renpy_rpyc::extract_rpyc_ids(d).ok()) {
                for e in list {
                    match e.kind.as_str() {
                        "new" => drop(o.strings.insert(e.label, e.text)),
                        "dialogue" if !e.label.is_empty() => o.said.entry(e.label).or_default().0.push(e.text),
                        _ => {}
                    }
                }
            } else if let Some(d) = rpy {
                o.source(&String::from_utf8_lossy(d));
            }
        }
        o
    }

    /// Запасной разбор `translate english start_a1b2:` из исходника.
    fn source(&mut self, t: &str) {
        let head = regex::Regex::new(r"^translate\s+\w+\s+(\w+)\s*:").unwrap();
        let text = regex::Regex::new(r#""((?:[^"\\]|\\.)*)""#).unwrap();
        let (mut id, mut old) = (String::new(), None);
        for line in t.lines() {
            if let Some(c) = head.captures(line) {
                id = c[1].to_string();
                continue;
            }
            let s = line.trim();
            let Some(v) = text.captures(s).map(|c| ob_renpy_rpyc::text::decode_rpy_literal(&c[1])).filter(|_| !s.starts_with('#') && !id.is_empty()) else { continue };
            if id != "strings" {
                if !matches!(id.as_str(), "python" | "style") && !s.starts_with("voice") {
                    self.said.entry(id.clone()).or_default().0.push(v);
                }
            } else if s.starts_with("old") {
                old = Some(v);
            } else if let Some(o) = old.take().filter(|_| s.starts_with("new")) {
                self.strings.insert(o, v);
            }
        }
    }

    /// Строка, которую игра покажет на выбранном языке.
    fn push(&mut self, out: &mut Vec<Found>, e: &ob_renpy_rpyc::Entry, place: &str, sure: bool) {
        if e.kind == "dialogue" {
            if let Some((list, used)) = self.said.get_mut(&e.label) {
                if !std::mem::replace(used, true) {
                    list.iter().for_each(|s| push(out, s, place, sure));
                }
                return;
            }
        }
        push(out, self.strings.get(&e.text).unwrap_or(&e.text), place, sure);
    }

    fn other(&self, f: Found) -> Found {
        match self.strings.get(&f.src) {
            Some(s) => Found { src: s.clone(), ..f },
            None => f,
        }
    }

    /// Что есть в готовом переводе, но не нашлось в самих скриптах.
    fn rest(&self, out: &mut Vec<Found>) {
        self.said.values().filter(|x| !x.1).flat_map(|x| &x.0).for_each(|s| push(out, s, "Реплика", true));
        let have: HashSet<String> = out.iter().map(|f| f.src.clone()).collect();
        let mut more: Vec<_> = self.strings.values().filter(|s| !have.contains(*s)).collect();
        more.sort();
        more.iter().for_each(|s| push(out, s, "Интерфейс", true));
    }
}

/// Строка в кавычках. `None`: это код.
fn literal(s: &str) -> Option<String> {
    let s = s.trim();
    ['"', '\''].iter().find_map(|q| s.strip_prefix(*q)?.strip_suffix(*q)).map(ob_renpy_rpyc::text::decode_rpy_literal)
}

/// `define e = Character("Eileen")`: чьё имя стоит за переменной.
/// У `l = Character("Lucy")` из блока python вместо строки кода известна только переменная.
fn hero(e: &ob_renpy_rpyc::Entry) -> Option<(String, String)> {
    let hint = e.kind.strip_prefix("python:")?;
    let plain = !hint.is_empty() && hint.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.');
    let var = if plain { hint } else { e.label.as_str() };
    let name = e.text.trim();
    let good = (plain || named(hint, name)) && !var.is_empty() && !name.is_empty() && name.chars().count() < 40 && !name.contains(['/', '\\', '#']);
    good.then(|| (var.trim_start_matches("store.").to_string(), name.to_string()))
}

/// `Character("Eileen")`: имя видно в игре, хотя и записано в коде.
fn named(line: &str, s: &str) -> bool {
    let first = s.trim().chars().next();
    line.contains("Character(") && first.is_some_and(|c| c.is_uppercase() || !c.is_ascii()) && !s.contains(['/', '\\', '#'])
}

/// Автор сам пометил строку знаком перевода: `_("Saved")`.
fn marked(line: &str, s: &str) -> bool {
    [("_(\"", '"'), ("_('", '\'')].iter().any(|(a, q)| line.contains(&format!("{a}{s}{q}")))
}

fn push(out: &mut Vec<Found>, s: &str, place: &str, sure: bool) {
    if !mask::mask("renpy", s).is_empty() {
        // Одно слово из кода обычно ключ. С большой буквы это чаще надпись,
        // а игра всё равно получает исходное слово: перевод виден только на экране
        let key = !sure && !s.contains(char::is_whitespace) && s.is_ascii() && !mask::looks_like_word(s);
        out.push(Found::new(s, place).skip(key || mask::looks_like_code(s)));
    }
}

/// Запасной разбор исходника, если рядом нет `.rpyc`.
fn source(t: &str, out: &mut Vec<Found>) {
    let lit = regex::Regex::new(r#""((?:[^"\\]|\\.)*)"|'((?:[^'\\]|\\.)*)'"#).unwrap();
    let say = regex::Regex::new(r#"^(?:[A-Za-z_][\w.]*(?:\s+[a-z_]\w*)*\s+)?["']"#).unwrap();
    let ui = regex::Regex::new(r#"^(?:text|textbutton|label|tooltip|title)\s+["']|\b_{1,2}\(\s*["']|Character\(\s*["']"#).unwrap();
    const WORDS: &[&str] = &["define", "default", "image", "scene", "show", "play", "queue", "stop", "voice", "jump", "call", "style", "add", "at", "with", "if", "elif", "return", "python", "init", "use", "key", "imagebutton", "action", "hide", "window"];
    for line in t.lines().map(str::trim) {
        let word = line.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or_default();
        if line.starts_with(['#', '$']) && !ui.is_match(line) {
            continue;
        }
        let is_say = say.is_match(line) && !WORDS.contains(&word);
        if matches!(word, "define" | "default") && !ui.is_match(line) {
            // Значение видно на экране через `[quest]`; одно слово обычно ключ
            for c in lit.captures_iter(line) {
                let v = ob_renpy_rpyc::text::decode_rpy_literal(c.get(1).or(c.get(2)).map_or("", |m| m.as_str()));
                if v.trim().contains(' ') {
                    push(out, &v, "Код", false);
                }
            }
            continue;
        }
        if !is_say && !ui.is_match(line) {
            continue;
        }
        let s = lit.captures(if is_say { line } else { &line[ui.find(line).map_or(0, |m| m.start())..] });
        if let Some(c) = s {
            let raw = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
            let place = if !is_say { "Экран" } else if line.ends_with(':') { "Выбор" } else { "Реплика" };
            push(out, &ob_renpy_rpyc::text::decode_rpy_literal(raw), place, true);
        }
    }
}

/// Два файла: модуль с кодом и строка, которая его подключает.
pub fn install(root: &Path, link: Option<(u16, &str)>, target: &str, from: Option<&str>, font: Option<&str>) -> Res<()> {
    // Свой шрифт человека лежит рядом с переводом, а игре нужна копия в её папке
    let own = font.filter(|f| !matches!(*f, "always" | "off")).map(|f| root.join(crate::project::DIR).join(f)).filter(|p| p.is_file());
    let name = own.as_ref().map(|p| format!("{FONT}{}", files::ext(p)));
    let font = name.as_deref().or(font.filter(|f| matches!(*f, "always" | "off"))).unwrap_or("");
    let from = from.map_or("None".into(), |f| serde_json::to_string(f).unwrap());
    let link = link.map_or("None".into(), |(p, t)| format!("({p}, \"{t}\")"));
    let py = MODULE.replacen("__LINK__", &link, 1).replacen("__LANG__", &format!("\"{target}\""), 1).replacen("__FROM__", &from, 1)
        .replacen("__FONT__", &format!("\"{font}\""), 1)
        .replacen("__LETTERS__", &format!("u\"{}\"", crate::font::letters(target)), 1);
    uninstall(root)?;
    if let (Some(p), Some(n)) = (own, &name) {
        let d = std::fs::read(&p).map_err(|e| files::err("Шрифт не читается", &p, e))?;
        files::atomic_write(&root.join("game").join(n), &d)?;
    }
    files::atomic_write(&root.join("game").join(MODULE_FILE), py.as_bytes())?;
    files::atomic_write(&root.join("game").join(FILE), HOOK.as_bytes())
}

/// Удаляем и то, что игра собрала из наших файлов сама.
pub fn uninstall(root: &Path) -> Res<()> {
    let game = root.join("game");
    for f in [FILE, "ob_octopus.rpyc", MODULE_FILE, "ob_octopus_hook.pyc", "ob_octopus_hook.pyo", "ob_octopus_font.ttf", "ob_octopus_font.otf", "ob_octopus_font.ttc"] {
        files::remove(&game.join(f))?;
    }
    for p in files::walk(&game.join("__pycache__")) {
        if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("ob_octopus_hook.")) {
            files::remove(&p)?;
        }
    }
    Ok(())
}

/// Дубли из разных файлов не нужны: словарь один на игру.
pub fn unique(v: Vec<Found>) -> Vec<Found> {
    let mut seen = HashSet::new();
    v.into_iter().filter(|f| seen.insert(f.src.clone())).collect()
}

