//! TyranoScript и TyranoBuilder, в том числе сборка AjinSyoujyo с папкой override.
//! Сценарии `.ks` не меняем: скрипт подменяет реплику перед показом.

use crate::asar::Asar;
use crate::detect::Game;
use crate::zip::Zip;
use crate::{files, mask, twine, Found, Res};
use serde_json::{json, Map, Value};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const HOOK: &str = concat!(include_str!("../hooks/window.js"), "\n", include_str!("../hooks/tyrano.js"));
const SHIM: &str = include_str!("../hooks/electron.js");
const JS: &str = "ob_octopus.js";
const SHIM_JS: &str = "ob_octopus_main.js";
const OPEN: &str = "\n;/*OctopusBridge*/";
const CLOSE: &str = "/*OctopusBridge end*/";
const TAG: &str = "<script src=\"ob_octopus.js\"></script><!--OctopusBridge-->";

macro_rules! rx {
    ($e:expr) => {{
        static R: OnceLock<regex::Regex> = OnceLock::new();
        R.get_or_init(|| regex::Regex::new($e).unwrap())
    }};
}

/// Словарь читается при каждом запуске, поэтому копия архива не устаревает.
const LOADER: &str = "<script>try{(function(){var p=require('path');(0,eval)(require('fs').readFileSync(p.join(p.dirname(process.execPath),'ob_translation','ob_octopus.js'),'utf8'))})()}catch(e){}</script>";

/// Как собрана игра: от этого зависит, куда подключать перевод.
pub enum Kind {
    /// Обычная папка со страницей.
    Folder(PathBuf),
    /// Electron: всё внутри app.asar.
    Asar,
    /// Electron: рядом с app.asar лежит своя папка app, она главнее.
    Patched,
    /// NW.js: архив package.nw или хвост самого exe.
    Zip(PathBuf),
}

pub struct Site {
    pub kind: Kind,
    /// Папки, где файлы ищутся раньше архива.
    dirs: Vec<PathBuf>,
    pub asar: Option<Asar>,
    pub zip: Option<Zip>,
    /// Путь к странице внутри архива.
    pub prefix: String,
}

fn scenario(names: impl Iterator<Item = String>) -> Option<String> {
    names.filter(|n| n.to_lowercase().ends_with(".ks")).find_map(|n| n.find("data/scenario/").map(|i| n[..i].to_string()))
}

/// Папка `app` самого автора. Нашу собственную за чужую не принимаем.
pub(crate) fn foreign(app: &Path) -> bool {
    app.join("package.json").is_file() && !app.join(SHIM_JS).is_file()
}

/// `exe`: файл, к которому мог быть приклеен архив.
pub fn find(root: &Path, exe: Option<&Path>) -> Option<Site> {
    let page = |d: &PathBuf| d.join("index.html").is_file() && d.join("data/scenario").is_dir() && d.join("tyrano").is_dir();
    let site = |kind, dirs| Site { kind, dirs, asar: None, zip: None, prefix: String::new() };
    let res = root.join("resources");
    for d in ["", "www", "app", "package.nw", "resources/app", "resources/app/www"] {
        let d = if d.is_empty() { root.to_path_buf() } else { root.join(d) };
        if page(&d) {
            return Some(site(Kind::Folder(d.clone()), vec![d]));
        }
    }
    if let Ok(a) = Asar::open(&res.join("app.asar")) {
        let prefix = scenario(a.index.keys().cloned())?;
        let app = res.join("app");
        let ajin = foreign(&app) || app.join("override").is_dir();
        let dirs = if ajin { vec![app.join("override"), app] } else { vec![] };
        return Some(Site { asar: Some(a), prefix, ..site(if ajin { Kind::Patched } else { Kind::Asar }, dirs) });
    }
    [root.join("package.nw"), root.join("app.nw")].iter().map(PathBuf::as_path).chain(exe).filter(|p| p.is_file()).find_map(|p| {
        let z = Zip::open(p)?;
        let prefix = scenario(z.index.keys().cloned())?;
        Some(Site { zip: Some(z), prefix, ..site(Kind::Zip(p.to_path_buf()), vec![]) })
    })
}

impl Site {
    pub fn label(&self) -> String {
        if matches!(self.kind, Kind::Patched) && self.dirs[0].is_dir() {
            return "AjinSyoujyo".into();
        }
        "TyranoScript".into()
    }

    /// Все файлы игры путями от страницы.
    fn names(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for d in &self.dirs {
            for top in ["data", "tyrano"] {
                for p in files::walk(&d.join(top)) {
                    if let Ok(r) = p.strip_prefix(d) {
                        out.insert(r.to_string_lossy().replace('\\', "/"));
                    }
                }
            }
        }
        let packed = self.asar.iter().flat_map(|a| a.index.keys()).chain(self.zip.iter().flat_map(|z| z.index.keys()));
        out.extend(packed.filter_map(|n| n.strip_prefix(&self.prefix)).map(String::from));
        out
    }

    fn read(&self, rel: &str) -> Res<Vec<u8>> {
        for d in &self.dirs {
            let p = d.join(rel);
            if p.is_file() {
                return std::fs::read(&p).map_err(|e| files::err("Не удалось прочитать", &p, e));
            }
        }
        let name = format!("{}{rel}", self.prefix);
        match (&self.asar, &self.zip) {
            (Some(a), _) => a.read(&name),
            (_, Some(z)) => z.read(&name),
            _ => Err("Файл не найден.".into()),
        }
    }

    pub fn title(&self) -> Option<String> {
        let t = text(&self.read("data/system/Config.tjs").ok()?);
        let c = rx!(r"(?m)^\s*;\s*System\.title\s*=\s*([^\r\n]+)").captures(&t)?;
        Some(c[1].trim().trim_matches('"').to_string()).filter(|s| !s.is_empty())
    }
}

/// Старые японские сценарии бывают в Shift-JIS.
pub fn text(d: &[u8]) -> String {
    let d = d.strip_prefix(b"\xef\xbb\xbf").unwrap_or(d);
    match std::str::from_utf8(d) {
        Ok(s) => s.into(),
        Err(_) => encoding_rs::SHIFT_JIS.decode(d).0.into_owned(),
    }
}

#[derive(Debug, Default, PartialEq)]
struct Tag {
    name: String,
    pm: Vec<(String, String)>,
}

/// Разбор сценария теми же правилами, что в самом движке: иначе куски
/// реплик здесь и в игре не совпадут.
fn parse(src: &str) -> Vec<Tag> {
    let mut out: Vec<Tag> = vec![];
    let (mut comment, mut script) = (false, false);
    let say = |s: &mut String, out: &mut Vec<Tag>| {
        if !s.is_empty() {
            out.push(Tag { name: "text".into(), pm: vec![("val".into(), std::mem::take(s))] });
        }
    };
    for line in src.split('\n') {
        let line = line.trim();
        if line.contains("endscript") {
            script = false;
        }
        if comment || line == "/*" {
            comment = line != "*/";
            continue;
        }
        if script {
            out.push(Tag { name: "code".into(), pm: vec![("val".into(), line.into())] });
            continue;
        }
        match line.chars().next() {
            None | Some(';') => {}
            Some('#') => {
                let name = line[1..].split(':').next().unwrap_or_default().trim();
                out.push(Tag { name: "#".into(), pm: vec![("name".into(), name.into())] });
            }
            Some('*') => out.push(Tag { name: "label".into(), pm: vec![] }),
            Some('@') => out.push(tag(&line[1..])),
            _ => {
                let c: Vec<char> = line.strip_prefix('_').unwrap_or(line).chars().collect();
                let (mut buf, mut i) = (String::new(), 0);
                while i < c.len() {
                    if script {
                        let rest: String = c[i..].iter().collect();
                        out.push(Tag { name: "code".into(), pm: vec![("val".into(), rest)] });
                        break;
                    }
                    if c[i] == '\\' {
                        buf.extend(c.get(i + 1));
                        i += 2;
                    } else if c[i] == '[' {
                        say(&mut buf, &mut out);
                        let (start, mut depth, mut q) = (i + 1, 0, None);
                        while i < c.len() {
                            match (q, c[i]) {
                                (Some(x), y) if x == y => q = None,
                                (Some(_), _) => {}
                                (None, x @ ('"' | '\'' | '`')) => q = Some(x),
                                (None, '[') => depth += 1,
                                (None, ']') => depth -= 1,
                                _ => {}
                            }
                            i += 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        let end = if depth == 0 { i - 1 } else { i };
                        let t = tag(&c[start.min(end)..end].iter().collect::<String>());
                        script = t.name == "iscript";
                        out.push(t);
                    } else {
                        buf.push(c[i]);
                        i += 1;
                    }
                }
                say(&mut buf, &mut out);
            }
        }
        script |= out.last().is_some_and(|t| t.name == "iscript");
    }
    out
}

fn tag(s: &str) -> Tag {
    let s = s.trim();
    let (name, rest) = s.split_once(char::is_whitespace).unwrap_or((s, ""));
    let pm = rx!(r#"([^\s=]+)\s*=\s*(?:"([^"]*)"|'([^']*)'|`([^`]*)`|(\S+))"#)
        .captures_iter(rest)
        .map(|c| (c[1].to_string(), c.get(2).or(c.get(3)).or(c.get(4)).or(c.get(5)).map_or("", |m| m.as_str()).trim().to_string()))
        .collect();
    Tag { name: name.into(), pm }
}

fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Как и в скрипте игры: в японском куски фразы склеиваются без пробела.
fn glue(a: String, b: &str) -> String {
    let tight = a.is_empty() || b.is_empty() || a.chars().last().is_some_and(mask::is_cjk) && b.chars().next().is_some_and(mask::is_cjk);
    if tight { a + b } else { format!("{a} {b}") }
}

fn lines(src: &str, place: &str, cast: &HashMap<String, String>, out: &mut Vec<Found>) {
    let list = parse(src);
    let mut add = |s: &str, place: &str, who: &str| {
        let s = norm(s);
        // `&f.name` и `%text` это значения, а не надписи
        if s.chars().any(char::is_alphabetic) && !s.starts_with(['&', '%']) {
            let skip = mask::looks_like_code(&s);
            out.push(Found::new(s, place).skip(skip).by(who));
        }
    };
    let mut code = String::new();
    let mut who = String::new();
    let mut html = None::<String>;
    let mut i = 0;
    while i < list.len() {
        let t = &list[i];
        let val = |t: &Tag| norm(t.pm.first().map_or("", |p| &p.1));
        i += 1;
        match t.name.as_str() {
            "code" => {
                code += &t.pm[0].1;
                code.push('\n');
            }
            "html" => html = Some(String::new()),
            "endhtml" => html.take().iter().for_each(|h| twine::pieces(h, false).iter().for_each(|s| add(s, place, ""))),
            "text" if html.is_some() => html.as_mut().unwrap().push_str(&(val(t) + "\n")),
            "text" => {
                let (mut s, mut k) = (val(t), i);
                while let Some(n) = list.get(k).filter(|n| matches!(n.name.as_str(), "text" | "r" | "ruby")) {
                    if n.name == "text" {
                        s = glue(s, &val(n));
                        i = k + 1;
                    }
                    k += 1;
                }
                add(&s, place, &who);
            }
            "#" => {
                let n = &t.pm[0].1;
                // Пустая решётка убирает имя: дальше говорит рассказчик
                who = norm(cast.get(n).unwrap_or(n));
                add(&who, "Имя", "");
            }
            "chara_new" => t.pm.iter().filter(|p| p.0 == "jname").for_each(|p| add(&p.1, "Имя", "")),
            name => {
                for (k, v) in &t.pm {
                    if matches!(k.as_str(), "text" | "title" | "label_ok" | "label_cancel" | "placeholder") && name != "ruby" {
                        add(v, &format!("{place}, меню"), "");
                    }
                }
            }
        }
    }
    twine::literals(&code, |s| twine::phrase(s, false, out, place));
}

pub fn extract(game: &Game) -> Res<Vec<Found>> {
    let site = find(&game.root, Some(&game.start)).ok_or("В игре не найдены сценарии TyranoScript.")?;
    let names = site.names();
    let ks: Vec<(String, String)> = names
        .iter()
        .filter(|n| n.to_lowercase().ends_with(".ks") && n.starts_with("data/"))
        .filter_map(|n| Some((n.clone(), text(&site.read(n).ok()?))))
        .collect();
    if ks.is_empty() {
        return Err("Не удалось прочитать сценарии игры.".into());
    }
    let mut cast = HashMap::new();
    for t in ks.iter().flat_map(|(_, t)| parse(t)).filter(|t| t.name == "chara_new") {
        let get = |k: &str| t.pm.iter().find(|p| p.0 == k).map(|p| p.1.clone());
        if let (Some(a), Some(b)) = (get("name"), get("jname")) {
            cast.insert(a, b);
        }
    }
    let mut out = vec![];
    for (n, t) in &ks {
        let place = n.rsplit('/').next().unwrap_or(n);
        lines(t, place, &cast, &mut out);
    }
    // Окна сохранения и меню самого движка
    for n in names.iter().filter(|n| n.starts_with("tyrano/html/") && n.ends_with(".html")) {
        let Ok(d) = site.read(n) else { continue };
        for s in twine::pieces(&text(&d), false) {
            if !s.contains(['{', '}']) {
                out.push(Found::new(s, "Меню движка"));
            }
        }
    }
    Ok(out)
}

/// Чем и с какими параметрами запускать.
pub fn launch(game: &Game) -> (PathBuf, Vec<PathBuf>) {
    let own = game.root.join(crate::project::DIR).join("package.nw");
    let copy = copy_path(&game.start);
    if copy.is_file() {
        (copy, vec![])
    } else if own.is_file() {
        (game.start.clone(), vec![own])
    } else {
        (game.start.clone(), vec![])
    }
}

pub const SHUT: &str = "Игра не вышла на связь. Похоже, автор запретил ей загружать файлы рядом с app.asar, и подключить перевод нельзя.";

/// Почему игра молчит: что именно делать, зависит от её сборки.
pub fn trouble(game: &Game) -> String {
    match find(&game.root, Some(&game.start)) {
        Some(Site { kind: Kind::Asar, .. }) => SHUT,
        _ => "Игра не вышла на связь. Возможно, она запускает другой exe: добавьте в программу его.",
    }
    .into()
}

/// Копия exe с приклеенной игрой: оригинал остаётся нетронутым.
fn copy_path(exe: &Path) -> PathBuf {
    exe.with_file_name(format!("{}_ob.exe", exe.file_stem().unwrap_or_default().to_string_lossy()))
}

pub fn installed(game: &Game) -> bool {
    beside(&game.root) || matches!(find(&game.root, None), Some(Site { kind: Kind::Folder(d), .. }) if d.join(JS).is_file())
}

fn cut(t: &mut Vec<u8>, a: &str, b: &str) {
    let find = |t: &[u8], s: &str| t.windows(s.len()).position(|w| w == s.as_bytes());
    if let (Some(x), Some(y)) = (find(t, a), find(t, b)) {
        if x < y {
            t.drain(x..y + b.len());
        }
    }
}

/// Вписать своё в файл игры или убрать. Остальное остаётся байт в байт.
fn edit(p: &Path, on: bool, f: impl Fn(&mut Vec<u8>) -> Res<()>) -> Res<()> {
    if !p.is_file() {
        return Ok(());
    }
    let was = std::fs::read(p).map_err(|e| files::err("Не удалось прочитать", p, e))?;
    let mut t = was.clone();
    cut(&mut t, OPEN, CLOSE);
    let page = t.windows(TAG.len()).position(|w| w == TAG.as_bytes());
    if let Some(i) = page {
        t.drain(i..i + TAG.len());
    }
    if on {
        if !files::backup_path(p).exists() {
            files::atomic_write(&files::backup_path(p), &t)?;
        }
        f(&mut t)?;
    }
    if t != was {
        files::atomic_write(p, &t)?;
    }
    if !on {
        files::drop_backup(p);
    }
    Ok(())
}

/// Место сразу после `<head>`: скрипт должен встать раньше движка.
fn after_head(t: &[u8]) -> usize {
    let low = t.to_ascii_lowercase();
    // `<head>` в HTML можно не писать. Перед doctype вставать нельзя: страница откроется в старом режиме
    let at = |tag: &str| {
        let i = low.windows(tag.len() + 1).position(|w| w.starts_with(tag.as_bytes()) && !w[tag.len()].is_ascii_alphanumeric())?;
        Some(i + low[i..].iter().position(|b| *b == b'>')? + 1)
    };
    at("<head").or_else(|| at("<html")).or_else(|| at("<!doctype")).unwrap_or(if low.starts_with(b"\xef\xbb\xbf") { 3 } else { 0 })
}

pub fn install(game: &Game, dict: &Map<String, Value>, link: Option<&str>, target: &str) -> Res<()> {
    let js = HOOK
        .replacen("__LINK__", &json!(link).to_string(), 1)
        .replacen("__LANG__", &json!(target).to_string(), 1)
        .replacen("__DICT__", &crate::rpgm::script_json(dict), 1);
    let site = find(&game.root, Some(&game.start)).ok_or("В игре не найдены сценарии TyranoScript.")?;
    let app = game.root.join("resources/app");
    match &site.kind {
        Kind::Folder(d) => {
            files::atomic_write(&d.join(JS), js.as_bytes())?;
            edit(&d.join("index.html"), true, |t| {
                let i = after_head(t);
                t.splice(i..i, TAG.bytes());
                Ok(())
            })
        }
        Kind::Asar => into_asar(game, site.asar.as_ref().unwrap(), &js),
        Kind::Patched => {
            let pkg: Value = files::read_text(&app.join("package.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            let main = pkg["main"].as_str().unwrap_or("index.js");
            if pkg["type"] == "module" || main.ends_with(".mjs") {
                return Err("Игра собрана новым способом, подключить к ней перевод программа пока не умеет.".into());
            }
            let main = twine::inside(&app, main).ok_or("Не найден главный скрипт игры.")?;
            files::atomic_write(&app.join(JS), js.as_bytes())?;
            files::atomic_write(&app.join(SHIM_JS.replace("main", "add")), shim(None).as_bytes())?;
            let up = "../".repeat(main.strip_prefix(app.canonicalize().unwrap_or_default()).map_or(0, |r| r.components().count() - 1));
            let add = format!("{OPEN}try{{require('./{up}ob_octopus_add.js')}}catch(e){{}}{CLOSE}");
            edit(&main, true, |t| {
                t.extend(add.bytes());
                Ok(())
            })
        }
        Kind::Zip(p) => into_zip(game, p, site.zip.as_ref().unwrap(), &site.prefix, &js),
    }
}

/// Рядом с `app.asar` кладём папку `app`: Electron берёт её первой, а она запускает игру из архива.
pub(crate) fn into_asar(game: &Game, a: &Asar, js: &str) -> Res<()> {
    let app = game.root.join("resources/app");
    let mut pkg: Value = serde_json::from_slice(&a.read("package.json")?).map_err(|_| "В архиве игры испорчен package.json.")?;
    let main = pkg["main"].as_str().unwrap_or("index.js").to_string();
    let module = pkg["type"] == "module" || main.ends_with(".mjs");
    let o = pkg.as_object_mut().ok_or("В архиве игры испорчен package.json.")?;
    o.remove("type");
    o.insert("main".into(), SHIM_JS.into());
    files::atomic_write(&app.join(JS), js.as_bytes())?;
    files::atomic_write(&app.join(SHIM_JS), shim(Some((&main, module))).as_bytes())?;
    // Последним: пока его нет, игра папку app не замечает
    files::atomic_write(&app.join("package.json"), pkg.to_string().as_bytes())
}

/// Делаем копию архива, где страница сама читает наш скрипт.
pub(crate) fn into_zip(game: &Game, p: &Path, z: &Zip, prefix: &str, js: &str) -> Res<()> {
    let dir = game.root.join(crate::project::DIR);
    files::atomic_write(&dir.join(JS), js.as_bytes())?;
    let glued = files::ext(p) == "exe";
    let to = if glued { copy_path(p) } else { dir.join("package.nw") };
    // Копию делаем один раз: словарь лежит рядом с ней отдельным файлом
    let mark = p.metadata().map(|m| format!("{} {:?}", m.len(), m.modified().ok())).unwrap_or_default();
    let note = dir.join("copy.txt");
    if to.is_file() && files::read_text(&note).is_ok_and(|t| t == mark) {
        return Ok(());
    }
    let page = format!("{}index.html", prefix);
    let mut t = z.read(&page)?;
    let i = after_head(&t);
    t.splice(i..i, LOADER.bytes());
    z.copy_with(&to, &page, &t)?;
    files::atomic_write(&note, mark.as_bytes())
}

pub(crate) fn beside(root: &Path) -> bool {
    root.join(crate::project::DIR).join(JS).is_file() || root.join("resources/app").join(JS).is_file()
}

/// Убрать свою папку `app`. Чужую не трогаем.
pub(crate) fn drop_shim(root: &Path) -> Res<()> {
    let app = root.join("resources/app");
    if app.join(SHIM_JS).is_file() {
        for n in ["package.json", SHIM_JS, JS] {
            files::remove(&app.join(n))?;
        }
        // Удалится, только если там не осталось ничего чужого
        let _ = std::fs::remove_dir(&app);
    }
    Ok(())
}

pub(crate) fn drop_copies(game: &Game) -> Res<()> {
    files::remove(&copy_path(&game.start))?;
    for n in [JS, "package.nw", "copy.txt"] {
        files::remove(&game.root.join(crate::project::DIR).join(n))?;
    }
    Ok(())
}

fn shim(main: Option<(&str, bool)>) -> String {
    let load = if main.is_some_and(|m| m.1) {
        "import('file:///' + encodeURI(path.join(real, main).replace(/\\\\/g, '/')));"
    } else {
        "require(path.join(real, main));"
    };
    SHIM.replacen("__MAIN__", &json!(main.map(|m| m.0)).to_string(), 1).replacen("__LOAD__", load, 1)
}

pub fn uninstall(game: &Game) -> Res<()> {
    let app = game.root.join("resources/app");
    match find(&game.root, None).map(|s| s.kind) {
        Some(Kind::Folder(d)) => {
            edit(&d.join("index.html"), false, |_| Ok(()))?;
            files::remove(&d.join(JS))?;
        }
        Some(Kind::Patched) => {
            let main = files::read_text(&app.join("package.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v["main"].as_str().map(String::from));
            if let Some(m) = main.and_then(|m| twine::inside(&app, &m)) {
                edit(&m, false, |_| Ok(()))?;
            }
            files::remove(&app.join("ob_octopus_add.js"))?;
            files::remove(&app.join(JS))?;
        }
        Some(Kind::Asar) => drop_shim(&game.root)?,
        _ => {}
    }
    drop_copies(game)
}
