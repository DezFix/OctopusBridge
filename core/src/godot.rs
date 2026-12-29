//! Godot 3 и 4. Архив игры только читаем. Скрипт подключает файл `override.cfg`
//! рядом с exe: это штатный способ движка поменять настройки готовой игры.

use crate::detect::Game;
use crate::gres::{self, Part, Var};
use crate::pck::{self, Pck};
use crate::tongues::{self, Tongues};
use crate::{files, lang, mask, project, Found, Res};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

const HOOK: &str = include_str!("../hooks/godot.gd");
const SCRIPT: &str = "ob_octopus.gd";
const SAME: &str = "same.json";
const CONFIG: &str = "override.cfg";
const LOG: &str = "godot.log";
const BEGIN: &str = "; OctopusBridge begin";
const END: &str = "; OctopusBridge end";

macro_rules! rx {
    ($e:expr) => {{
        static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        R.get_or_init(|| regex::Regex::new($e).unwrap())
    }};
}

/// Где у игры архив: рядом с exe или внутри него.
pub fn find_pack(exe: &Path) -> Option<PathBuf> {
    let same = exe.with_extension("pck");
    if same.is_file() && pck::is(&same) {
        return Some(same);
    }
    if pck::is(exe) {
        return Some(exe.into());
    }
    let mut all: Vec<_> = std::fs::read_dir(exe.parent()?).ok()?.flatten().map(|e| e.path()).filter(|p| files::ext(p) == "pck" && pck::is(p)).collect();
    all.sort();
    (all.len() == 1).then(|| all.remove(0))
}

pub fn open(game: &Game) -> Res<Pck> {
    Pck::open(&find_pack(&game.start).ok_or("Архив игры .pck не найден.")?)
}

/// Настройки игры: название, язык, запреты автора.
fn settings(p: &Pck) -> BTreeMap<String, Var> {
    let mut out = BTreeMap::new();
    if let Ok(d) = p.read("project.binary") {
        let Some(d) = d.strip_prefix(b"ECFG") else { return out };
        let mut b = gres::Bin::new(d);
        for _ in 0..b.u32().unwrap_or(0) {
            let Some(name) = b.str() else { break };
            let Some(d) = b.u32().and_then(|n| b.take(n as usize)) else { break };
            if let Some(v) = gres::encoded(&mut gres::Bin::new(d)) {
                out.insert(name, v);
            }
        }
    } else if let Ok(d) = p.read("project.godot") {
        let mut section = String::new();
        for line in String::from_utf8_lossy(&d).lines() {
            if let Some(s) = line.strip_prefix('[').and_then(|s| s.split(']').next()) {
                section = s.into();
            } else if let Some((k, v)) = line.split_once('=') {
                let v = if v == "true" { Var::Bool(true) } else { Var::Str(v.trim().trim_matches('"').into()) };
                out.insert(format!("{section}/{k}"), v);
            }
        }
    }
    out
}

/// («Godot 4.2», название) или понятная причина, почему игра не подойдёт.
pub fn about(exe: &Path) -> Option<Res<(String, Option<String>)>> {
    let p = match Pck::open(&find_pack(exe)?) {
        Ok(p) => p,
        Err(e) => return Some(Err(e)),
    };
    let (a, b, _) = p.version;
    if a < 3 {
        return Some(Err(format!("Это Godot {a}.{b}. Поддерживаются Godot 3 и 4.")));
    }
    let set = settings(&p);
    if set.get("application/config/disable_project_settings_override") == Some(&Var::Bool(true)) {
        return Some(Err("Автор запретил этой игре читать настройки со стороны. Подключить к ней перевод нельзя.".into()));
    }
    let name = set.get("application/config/name").and_then(Var::text).map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    Some(Ok((format!("Godot {a}.{b}{}", if p.locked { ", архив зашифрован автором" } else { "" }), name)))
}

/// Настоящее имя файла и то, под которым он известен автору. Картинку `hero.png`
/// Godot хранит как `.godot/imported/hero.png-<код>.ctex`.
pub fn names(p: &Pck) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut hidden = HashSet::new();
    for name in p.index.keys() {
        let Some(nice) = name.strip_suffix(".remap").or(name.strip_suffix(".import")) else { continue };
        hidden.insert(name.clone());
        let Ok(d) = p.read(name) else { continue };
        let t = String::from_utf8_lossy(&d);
        // У картинки бывает несколько видов: для видеокарт и обычный
        for c in rx!(r#"(?m)^path(?:\.\w+)?\s*=\s*"res://([^"]+)""#).captures_iter(&t) {
            if p.index.contains_key(&c[1]) {
                // GIF движок не знает, плагины делают из него свой ресурс. Исходный файл показать проще
                let real = if nice.ends_with(".gif") && p.index.contains_key(nice) { nice } else { &c[1] };
                out.insert(nice.to_string(), real.to_string());
                hidden.insert(c[1].to_string());
                break;
            }
        }
    }
    for name in p.index.keys().filter(|n| !hidden.contains(*n)) {
        out.entry(name.clone()).or_insert(name.clone());
    }
    out
}

/// Перевод автора каждого языка, который знает сам движок. Порядок файлов сохраняем.
fn translations(p: &Pck) -> Vec<(String, Vec<String>)> {
    let set = settings(p);
    // Перевод бывает и обычным ресурсом .res: такие видно только по настройкам игры
    let listed: HashSet<&str> = match set.get("internationalization/locale/translations") {
        Some(Var::List(l)) => l.iter().filter_map(Var::text).map(|s| s.trim_start_matches("res://")).collect(),
        _ => HashSet::new(),
    };
    let names = names(p);
    let extra = names.iter().filter(|(n, real)| listed.contains(n.as_str()) && !real.ends_with(".translation")).map(|x| x.1);
    let mut out = vec![];
    let mut keys = vec![];
    for n in p.index.keys().filter(|n| n.ends_with(".translation")).chain(extra) {
        let Ok(d) = p.read(n) else { continue };
        if matches!(files::ext(Path::new(n)).as_str(), "po" | "mo") {
            continue;
        }
        out.extend(gres::parse(&d).ok().and_then(|v| gres::translation(&v)));
    }
    for n in p.index.keys().filter(|n| n.ends_with(".po") || n.ends_with(".mo")) {
        let Ok(d) = p.read(n) else { continue };
        let list = if n.ends_with(".mo") { mo(&d).unwrap_or_default() } else { po(&String::from_utf8_lossy(&d)) };
        let head = list.iter().find(|x| x.0.is_empty()).map_or("", |x| x.1.as_str());
        let stem = Path::new(n).file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let code = rx!(r"(?mi)^Language:[ \t]*([\w@-]+)").captures(head).map_or(stem, |c| c[1].to_string());
        keys.extend(list.iter().filter(|x| !x.0.is_empty()).map(|x| x.0.clone()));
        out.push((code, list.into_iter().filter(|x| !x.0.is_empty() && !x.1.is_empty()).map(|x| x.1).collect()));
    }
    // В `.po` ключом часто служит сама фраза автора: это ещё один язык, просто без файла
    let own = set.get("internationalization/locale/fallback").and_then(Var::text).unwrap_or("en").to_string();
    let phrases = keys.iter().filter(|k| k.trim().contains(' ') || k.chars().any(mask::is_cjk)).count();
    if phrases * 3 > keys.len() && out.iter().all(|t| t.0 != own) {
        let mut seen = HashSet::new();
        keys.retain(|k| seen.insert(k.clone()));
        out.push((own, keys));
    }
    out.retain(|t| !t.1.is_empty());
    out
}

/// Пары «ключ, перевод» из gettext. Первая, с пустым ключом, это заголовок файла.
fn po(t: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    // 0: строка нам не нужна, 1: ключ, 2: перевод
    let mut to = 0;
    for line in t.lines().map(|l| l.trim_start_matches('\u{feff}').trim()) {
        let text = match line.split_once('"') {
            Some((_, s)) if !line.starts_with('#') => s.strip_suffix('"').unwrap_or(s),
            _ => continue,
        };
        if line.starts_with("msgid_plural") || line.starts_with("msgctxt") {
            to = 0;
        } else if line.starts_with("msgid") {
            out.push(Default::default());
            to = 1;
        } else if line.starts_with("msgstr") {
            to = 2;
            // Формы множественного числа это отдельные надписи с тем же ключом
            if let Some(k) = out.last().filter(|x| !x.1.is_empty()).map(|x| x.0.clone()) {
                out.push((k, String::new()));
            }
        }
        let Some(last) = out.last_mut() else { continue };
        let mut it = text.chars();
        let mut s = String::new();
        while let Some(c) = it.next() {
            match (c, c == '\\') {
                (_, false) => s.push(c),
                _ => match it.next() {
                    Some('n') => s.push('\n'),
                    Some('t') => s.push('\t'),
                    Some('r') | None => {}
                    Some(e) => s.push(e),
                },
            }
        }
        match to {
            1 => last.0 += &s,
            2 => last.1 += &s,
            _ => {}
        }
    }
    out
}

/// То же, но собранное: `.mo`.
fn mo(d: &[u8]) -> Option<Vec<(String, String)>> {
    let big = d.starts_with(&[0x95, 0x04, 0x12, 0xde]);
    if !big && !d.starts_with(&[0xde, 0x12, 0x04, 0x95]) {
        return None;
    }
    let n = |i: usize| -> Option<usize> {
        let b: [u8; 4] = d.get(i..i.checked_add(4)?)?.try_into().ok()?;
        Some(if big { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) } as usize)
    };
    let text = |i: usize| -> Option<String> {
        let (len, at) = (n(i)?, n(i + 4)?);
        Some(String::from_utf8_lossy(d.get(at..at.checked_add(len)?)?).into_owned())
    };
    let (count, a, b) = (n(8)?, n(12)?, n(16)?);
    let mut out = vec![];
    for i in 0..count.min(d.len() / 16) {
        let (k, v) = (text(a + i * 8)?, text(b + i * 8)?);
        // Перед ключом бывает пояснение, после него множественное число
        let k = k.rsplit('\u{4}').next().unwrap_or("").split('\0').next().unwrap_or("").to_string();
        out.extend(v.split('\0').map(|v| (k.clone(), v.to_string())));
    }
    Some(out)
}

fn text(p: &Pck, real: &str) -> Res<String> {
    p.read(real).map(|d| String::from_utf8_lossy(d.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&d)).into_owned())
}

/// Языки, которые игра держит в своих файлах, а движок о них не знает.
pub fn tongues(p: &Pck) -> Tongues {
    let docs: Vec<_> = names(p)
        .into_iter()
        .filter(|(n, real)| !n.starts_with("addons/") && matches!(files::ext(Path::new(real)).as_str(), "json" | "csv" | "tsv"))
        .filter_map(|(n, real)| Some((n, text(p, &real).ok()?)))
        .collect();
    Tongues::find(&docs)
}

pub fn langs(game: &Game) -> Vec<lang::Own> {
    let Ok(p) = open(game) else { return vec![] };
    let now = settings(&p).get("internationalization/locale/fallback").and_then(Var::text).unwrap_or("en").to_string();
    let mut out: Vec<lang::Own> = vec![];
    let ours: Vec<String> = translations(&p).into_iter().map(|t| t.0).collect();
    let more: Vec<String> = tongues(&p).codes().into_iter().filter(|c| ours.iter().all(|o| tongues::plain(o) != *c)).collect();
    for code in ours.into_iter().chain(more) {
        if out.iter().all(|o| o.code != code) {
            let (short, name) = lang::known(&code).unwrap_or(("", code.clone()));
            out.push(lang::Own { now: code == now, short: short.into(), name, code });
        }
    }
    out
}

/// Файлы с текстом, которые автор зашифровал. Закрытый целиком архив считаем одним.
pub fn gaps(game: &Game) -> usize {
    let Ok(p) = open(game) else { return 0 };
    let text = |n: &str| matches!(files::ext(Path::new(n)).as_str(), "scn" | "res" | "tscn" | "tres" | "gd" | "gdc" | "json" | "csv" | "tsv" | "txt" | "po" | "mo" | "translation");
    p.locked as usize + p.index.iter().filter(|(n, e)| e.locked && text(n)).count()
}

pub fn extract(game: &Game, from: Option<&str>) -> Res<Vec<Found>> {
    let p = open(game)?;
    let mut out = vec![];
    if p.locked {
        // Внутрь не заглянуть, но сама игра текст покажет: переведём его по ходу
        return Ok(out);
    }
    for (code, list) in translations(&p) {
        if from.is_none_or(|f| f == code) {
            for s in list {
                push(&mut out, &s, "Перевод автора", true);
            }
        }
    }
    let own = tongues(&p);
    let codes = own.codes();
    let base = from.map(tongues::plain).filter(|f| codes.contains(f)).or_else(|| codes.iter().find(|c| *c == "en").or(codes.first()).cloned());
    for (place, s) in base.iter().flat_map(|b| own.texts(b)) {
        push(&mut out, s, place, true);
    }
    for (nice, real) in names(&p) {
        let ext = files::ext(Path::new(&real));
        let place = nice.as_str();
        if own.whole.contains(place) {
            continue;
        }
        // Заметки о лицензиях и описание плагинов игроку не показывают
        if place.starts_with("addons/") && matches!(ext.as_str(), "txt" | "md" | "cfg" | "json") {
            continue;
        }
        let read = || p.read(&real);
        let text = || text(&p, &real);
        let before = out.len();
        // Один испорченный файл не должен отменить всю игру
        match ext.as_str() {
            "scn" | "res" => read().and_then(|d| gres::parse(&d)).map(|v| binary(&v, place, &mut out)).unwrap_or(()),
            "tscn" | "tres" => text().map(|t| scene(&t, place, &mut out)).unwrap_or(()),
            "gd" => text().map(|t| code(&t, place, &mut out)).unwrap_or(()),
            "gdc" => read().map(|d| gres::script(&d).into_iter().flatten().for_each(|(s, to)| if shows(&to) { push(&mut out, &s, place, true) } else { speech(&s, place, &mut out) })).unwrap_or(()),
            "json" => {
                if let Some(v) = own.rest.get(place).cloned().or_else(|| serde_json::from_str::<Value>(&text().ok()?).ok()) {
                    json(&v, "", place, &mut out);
                }
            }
            "csv" | "tsv" => text().map(|t| cells(&t, if ext == "tsv" { '\t' } else { ',' }, place, &mut out)).unwrap_or(()),
            "txt" | "dialogue" | "dtl" | "yarn" | "ink" | "story" => text().map(|t| lines(&t, place, &mut out)).unwrap_or(()),
            _ => {}
        }
        if own.drafts.contains(place) {
            // Заготовка переводов: если игра её всё же покажет, переведём на ходу
            out[before..].iter_mut().for_each(|f| f.skip = true);
        }
    }
    Ok(out)
}

fn push(out: &mut Vec<Found>, s: &str, place: &str, sure: bool) {
    if mask::mask("godot", s).is_empty() || s.len() > 8000 {
        return;
    }
    let key = !sure && !s.trim().contains(char::is_whitespace) && s.is_ascii();
    out.push(Found::new(s, place).skip(key || mask::looks_like_code(s) || s.starts_with("res://") || s.starts_with("uid://")));
}

/// Свойства, которые движок рисует на экране.
fn drawn(prop: &str) -> bool {
    matches!(prop.rsplit('/').next().unwrap_or(prop), "text" | "bbcode_text" | "hint_tooltip" | "tooltip_text" | "placeholder_text" | "dialog_text" | "ok_button_text" | "cancel_button_text" | "ok_text" | "cancel_text" | "window_title" | "tab_title")
}

/// Свойства, под которыми авторы хранят текст в своих данных.
fn telling(key: &str) -> bool {
    drawn(key) || rx!(r"(?i)^(?:display|full|short|item|char(?:acter)?|quest|skill)?_?(?:name|title|desc|description|text|line|lines|dialogue?s?|message|label|caption|question|answers?|choices?|options?|hint|tooltip|subtitle|speaker|summary|content|response|responses|prompt)s?(?:_text)?$").is_match(key)
}

/// Похоже ли на то, что читает игрок: фраза, а не ключ и не кусок кода.
fn speech(s: &str, place: &str, out: &mut Vec<Found>) {
    let words = s.split_whitespace().filter(|w| w.chars().any(char::is_alphabetic)).count();
    let clean = mask::strip("godot", s);
    let first = clean.chars().find(|c| c.is_alphabetic());
    let wide = clean.chars().any(mask::is_cjk);
    let good = wide || words > 1 && first.is_some_and(|c| c.is_uppercase() || !c.is_ascii()) || words > 3;
    let code = s.contains("://") || s.contains("==") || s.contains("=>") || s.contains("();") || s.trim_end().ends_with(['{', ';']);
    if good && !code {
        push(out, s, place, true);
    } else if mask::looks_like_word(s) {
        // Одно слово бывает и ключом: переведём, только если игра его покажет
        out.push(Found::new(s, place).skip(true));
    }
}

/// Куда скрипт кладёт строку: свойство или функция, которые выводят её на экран.
fn shows(name: &str) -> bool {
    drawn(name) || matches!(name, "set_text" | "add_text" | "append_text" | "append_bbcode" | "set_bbcode" | "add_item" | "set_item_text" | "add_button" | "set_tab_title" | "set_tooltip_text" | "set_placeholder" | "tr")
}

fn binary(parts: &[Part], place: &str, out: &mut Vec<Found>) {
    for p in parts {
        if p.kind.ends_with("Translation") {
            continue;
        }
        if let Some(b) = p.get("_bundled").filter(|_| p.kind == "PackedScene") {
            bundle(b, place, out);
            continue;
        }
        for (k, v) in &p.props {
            if !k.starts_with("resource_") && !k.starts_with("metadata/") && k != "script" {
                value(k, v, place, out);
            }
        }
    }
}

/// Сцена хранит узлы числами: номер имени свойства и номер значения.
fn bundle(b: &Var, place: &str, out: &mut Vec<Found>) {
    let (Some(Var::List(names)), Some(Var::List(vals)), Some(Var::Ints(nodes))) = (b.field("names"), b.field("variants"), b.field("nodes")) else { return };
    let mut it = nodes.iter().copied();
    let mut next = || it.next();
    while next().is_some() {
        // Родитель прочитан, дальше владелец, вид, имя, вложенная сцена
        let (Some(_), Some(_), Some(_), Some(_), Some(n)) = (next(), next(), next(), next(), next()) else { return };
        for _ in 0..n.max(0) {
            let (Some(k), Some(v)) = (next(), next()) else { return };
            let name = names.get((k & 0x3fff_ffff) as usize).and_then(|v| v.text()).unwrap_or("");
            if let Some(v) = vals.get(v as usize) {
                value(name, v, place, out);
            }
        }
        for _ in 0..next().unwrap_or(0).max(0) {
            next();
        }
    }
}

fn value(key: &str, v: &Var, place: &str, out: &mut Vec<Found>) {
    match v {
        Var::Str(s) if drawn(key) || telling(key) => push(out, s, place, drawn(key) || !s.is_ascii() || s.starts_with(|c: char| c.is_uppercase())),
        Var::Str(s) => speech(s, place, out),
        Var::List(l) => l.iter().for_each(|v| value(if key == "items" { "text" } else { key }, v, place, out)),
        Var::Dict(d) => d.iter().for_each(|(k, v)| value(k.text().unwrap_or(key), v, place, out)),
        _ => {}
    }
}

/// Сцена или данные в виде текста: `text = "..."`, `"title": "..."`.
fn scene(t: &str, place: &str, out: &mut Vec<Found>) {
    if t.starts_with("[gd_resource type=\"Translation\"") {
        return;
    }
    let mut key = String::new();
    let mut held: Option<String> = None;
    literals(t, ';', |s, before, after| {
        // Заголовки в квадратных скобках: пути, имена узлов, сигналы
        let line = before.rsplit('\n').next().unwrap_or("");
        if line.starts_with('[') && !line.contains('=') || rx!(r"^\[(?:node|gd_\w+|ext_resource|sub_resource|connection|resource|editable)\b").is_match(line) {
            return;
        }
        if after.trim_start().starts_with(':') {
            held = Some(s.to_string());
            return;
        }
        if let Some(c) = rx!(r"^([\w/]+)\s*=").captures(line) {
            key = c[1].to_string();
        }
        if before.ends_with('&') || before.ends_with('^') || before.ends_with("NodePath(") || before.ends_with("NodePath( ") {
            return;
        }
        let k = if before.trim_end().ends_with(':') { held.clone().unwrap_or(key.clone()) } else { key.clone() };
        value(&k, &Var::Str(s.into()), place, out);
    });
}

/// Скрипт автора: берём только фразы. Одиночные слова там обычно ключи,
/// а если такое слово появится на экране, программа переведёт его по ходу игры.
fn code(t: &str, place: &str, out: &mut Vec<Found>) {
    literals(t, '#', |s, before, _| {
        if before.ends_with(['$', '%', '&', '^']) && !before.ends_with("% ") {
            return;
        }
        let line = before.rsplit('\n').next().unwrap_or("");
        if rx!(r"\b(?:print\w*|push_error|push_warning|printerr|assert|get_node\w*|has_node|load|preload|connect|emit_signal|has_method|call\w*|is_action\w*)\s*\([^()]*$").is_match(line) {
            return;
        }
        let to = rx!(r"(\w+)\s*(?:=|\+=|\()\s*$").captures(line).map_or("", |c| c.get(1).unwrap().as_str());
        if shows(to) {
            return push(out, s, place, true);
        }
        speech(s, place, out);
    });
}

/// Все строки в кавычках: сама строка, текст до неё и после.
fn literals(t: &str, comment: char, mut f: impl FnMut(&str, &str, &str)) {
    let mut i = 0;
    while let Some(c) = t[i..].chars().next() {
        if c == comment {
            i += t[i..].find('\n').unwrap_or(t.len() - i);
            continue;
        }
        if c != '"' && !(c == '\'' && comment == '#') {
            i += c.len_utf8();
            continue;
        }
        let triple = t[i..].starts_with("\"\"\"") || t[i..].starts_with("'''");
        let quote = if triple { &t[i..i + 3] } else { &t[i..i + 1] };
        let start = i;
        i += quote.len();
        let mut s = String::new();
        while i < t.len() && !t[i..].starts_with(quote) {
            let c = t[i..].chars().next().unwrap();
            i += c.len_utf8();
            if c != '\\' {
                s.push(c);
                continue;
            }
            let Some(e) = t[i..].chars().next() else { break };
            i += e.len_utf8();
            match e {
                'n' => s.push('\n'),
                't' => s.push('\t'),
                'r' | '\n' => {}
                'u' => {
                    let hex = t.get(i..i + 4).and_then(|h| u32::from_str_radix(h, 16).ok());
                    if let Some(h) = hex {
                        s.extend(char::from_u32(h));
                        i += 4;
                    }
                }
                e => s.push(e),
            }
        }
        i = (i + quote.len()).min(t.len());
        f(&s, &t[..start], t.get(i..).unwrap_or(""));
    }
}

fn json(v: &Value, key: &str, place: &str, out: &mut Vec<Found>) {
    match v {
        // Ink отмечает текст крышкой: «^Hello»
        Value::String(s) if s.starts_with('^') => push(out, s[1..].trim(), place, true),
        Value::String(s) => value(key, &Var::Str(s.clone()), place, out),
        Value::Array(l) => l.iter().for_each(|v| json(v, key, place, out)),
        Value::Object(m) => m.iter().for_each(|(k, v)| json(v, k, place, out)),
        _ => {}
    }
}

fn cells(t: &str, sep: char, place: &str, out: &mut Vec<Found>) {
    let (mut cell, mut quoted) = (String::new(), false);
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                it.next();
                cell.push('"');
            }
            '"' => quoted = !quoted,
            c if !quoted && (c == sep || c == '\n' || c == '\r') => speech(&std::mem::take(&mut cell), place, out),
            c => cell.push(c),
        }
    }
    speech(&cell, place, out);
}

/// Сценарии диалогов: «Имя: реплика», «- ответ».
fn lines(t: &str, place: &str, out: &mut Vec<Found>) {
    for line in t.lines().map(str::trim) {
        if line.starts_with(['~', '#', '[', '<', '@', '$']) || line.starts_with("=>") || line.starts_with("//") || line.starts_with("==") || rx!(r"^(?:if|elif|else|set|do|import|while|match|using|title|tags)\b.*").is_match(line) {
            continue;
        }
        let line = line.trim_start_matches(['-', '*', '+', '%']).trim();
        let line = line.split("=>").next().unwrap_or(line).split("->").next().unwrap_or(line).trim();
        let line = rx!(r"\s*\[(?:if|ID|next|do|set)\b[^\]]*\]\s*$").replace(line, "");
        let (who, text) = rx!(r"^([\p{L}\d_ .'()-]{1,30}):\s+(.+)$").captures(&line).map_or((String::new(), line.to_string()), |c| (c[1].trim().to_string(), c[2].to_string()));
        if text.contains(char::is_whitespace) || !text.is_ascii() {
            let from = out.len();
            push(out, &text, place, true);
            out[from..].iter_mut().for_each(|f| f.who.clone_from(&who));
        }
    }
}

// ── Подключение к игре ──

fn quoted(s: &str) -> String {
    // Строки JSON понимает и GDScript
    serde_json::to_string(s).unwrap()
}

fn path_text(p: &Path) -> String {
    p.to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "/")
}

/// Оставить в скрипте строки нужной версии движка.
pub fn script(major: u32, set: &[(&str, String)]) -> String {
    let (mine, other) = if major < 4 { ("  #3", "  #4") } else { ("  #4", "  #3") };
    let mut t: String = HOOK.lines().filter(|l| !l.ends_with(other)).map(|l| format!("{}\n", l.strip_suffix(mine).unwrap_or(l))).collect();
    for (k, v) in set {
        t = t.replacen(&format!("__{k}__"), v, 1);
    }
    t
}

/// `lang`: пусто, если перевод убран из игры, но нужны читы.
/// `same`: строки языка, на котором включена игра, и что показать вместо них.
pub fn install(game: &Game, link: Option<&str>, lang: &str, from: Option<&str>, font: Option<&str>, same: &[(String, String)]) -> Res<()> {
    let p = open(game)?;
    // Язык из файлов автора движку незнаком: переключать его на такой нельзя
    let from = from.filter(|f| translations(&p).iter().any(|t| t.0 == *f));
    let root = &game.root;
    let dir = root.join(project::DIR);
    let scenes: Vec<String> = names(&p).into_keys().filter(|n| matches!(files::ext(Path::new(n)).as_str(), "tscn" | "scn") && !n.starts_with(".godot/") && !n.starts_with(".import/") && !n.starts_with("addons/")).map(|n| format!("res://{n}")).collect();
    let own = font.filter(|f| !matches!(*f, "always" | "off")).map(|f| dir.join(f)).filter(|p| p.is_file());
    let file = if lang.is_empty() { String::new() } else { path_text(&project::path(root, lang)) };
    let more = dir.join(SAME);
    if same.is_empty() || lang.is_empty() {
        files::remove(&more)?;
    } else {
        files::atomic_write(&more, &serde_json::to_vec(same).map_err(|e| e.to_string())?)?;
    }
    let set = [
        ("SAME", quoted(&if more.is_file() { path_text(&more) } else { String::new() })),
        ("LINK", quoted(link.unwrap_or(""))),
        ("FILE", quoted(&file)),
        ("LANG", quoted(lang)),
        ("FROM", quoted(from.filter(|_| !lang.is_empty()).unwrap_or(""))),
        ("FONT", quoted(font.filter(|f| matches!(*f, "always" | "off")).unwrap_or(""))),
        ("OWN", quoted(&own.map(|p| path_text(&p)).unwrap_or_default())),
        ("LETTERS", quoted(crate::font::letters(lang))),
        ("SCENES", serde_json::to_string(&scenes).unwrap()),
    ];
    let to = dir.join(SCRIPT);
    files::atomic_write(&to, script(p.version.0, &set).as_bytes())?;
    let cfg = root.join(CONFIG);
    let old = if cfg.is_file() { files::read_text(&cfg)? } else { String::new() };
    let base = clean(&old);
    if !base.is_empty() && base == old {
        // Файл самого автора: сохраняем его копию до первой правки
        files::backup_once(&cfg)?;
    }
    let mut t = base;
    if !t.is_empty() && !t.ends_with('\n') {
        t.push('\n');
    }
    t += &format!("{BEGIN}\n[autoload]\n\nOctopusBridge={}\n", quoted(&path_text(&to)));
    if link.is_some() {
        // Журнал движка: по нему видно, почему скрипт не заработал
        let _ = files::remove(&dir.join(LOG));
        let section = if p.version.0 < 4 { "logging" } else { "debug" };
        t += &format!("\n[{section}]\n\nfile_logging/enable_file_logging=true\nfile_logging/enable_file_logging.pc=true\nfile_logging/log_path={}\n", quoted(&path_text(&dir.join(LOG))));
    }
    t += &format!("{END}\n");
    files::atomic_write(&cfg, t.as_bytes())
}

/// `override.cfg` без наших строк. Некоторые игры пишут сюда свои настройки
/// и пересохраняют файл целиком, поэтому ищем и отдельные строки.
fn clean(t: &str) -> String {
    let nl = if t.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out: Vec<&str> = vec![];
    let (mut ours, mut cut) = (false, false);
    for line in t.lines() {
        if line.trim() == BEGIN {
            ours = true;
        }
        let mine = ours || line.starts_with("OctopusBridge=") || line.starts_with("file_logging/log_path=") && line.contains(project::DIR);
        cut |= mine;
        if !mine {
            out.push(line);
        }
        if line.trim() == END {
            ours = false;
        }
    }
    if !cut {
        return t.into();
    }
    // Пустой раздел после нас не нужен
    while let Some(i) = (0..out.len()).find(|&i| out[i].trim() == "[autoload]" && out[i + 1..].iter().find(|l| !l.trim().is_empty()).is_none_or(|l| l.starts_with('['))) {
        out.remove(i);
    }
    while out.last().is_some_and(|l| l.trim().is_empty()) {
        out.pop();
    }
    if out.iter().all(|l| l.trim().is_empty()) { String::new() } else { out.join(nl) + nl }
}

pub fn uninstall(root: &Path) -> Res<()> {
    let cfg = root.join(CONFIG);
    if cfg.is_file() {
        let old = files::read_text(&cfg)?;
        let new = clean(&old);
        if new.is_empty() && !old.trim().is_empty() {
            files::remove(&cfg)?;
        } else if new != old {
            // Перевод строки в конце мы могли добавить сами: сверяем с копией автора
            let bak = files::read_backup(&cfg).ok().filter(|b| String::from_utf8_lossy(b).trim_end() == new.trim_end());
            files::atomic_write(&cfg, bak.as_deref().unwrap_or(new.as_bytes()))?;
        }
        files::drop_backup(&cfg);
    }
    files::remove(&root.join(project::DIR).join(SCRIPT))?;
    files::remove(&root.join(project::DIR).join(LOG))?;
    files::remove(&root.join(project::DIR).join(SAME))?;
    Ok(())
}

pub fn installed(root: &Path) -> bool {
    root.join(project::DIR).join(SCRIPT).is_file()
}

/// Игра идёт, а скрипт не вышел на связь. Объясняем, что пошло не так.
/// Из журнала берём только строки о нашем скрипте: остальное может быть текстом игры.
pub fn trouble(root: &Path) -> String {
    let Ok(t) = files::read_text(&root.join(project::DIR).join(LOG)) else {
        return "Игра не прочитала override.cfg, поэтому перевод и читы не подключились. Так бывает, если игра запускает другой exe: добавьте в программу его.".into();
    };
    let all: Vec<&str> = t.lines().map(str::trim).collect();
    let mut found: Vec<&str> = vec![];
    for (i, l) in all.iter().enumerate() {
        if l.contains(SCRIPT) {
            // Сама ошибка строкой выше, а место в файле под ней
            for k in [i.saturating_sub(1), i] {
                let x = all[k];
                if (x.contains("ERROR") || x.contains(SCRIPT)) && !found.contains(&x) && found.len() < 4 {
                    found.push(x);
                }
            }
        }
    }
    if !found.is_empty() {
        let text: String = found.join(" | ").replace(&path_text(root), "").chars().take(600).collect();
        return format!("Скрипт не заработал в этой игре. Пришлите это сообщение автору программы: {text}");
    }
    if t.contains("ob_octopus: started") {
        return "Скрипт в игре работает, но не может связаться с программой. Проверьте, не мешает ли антивирус или брандмауэр.".into();
    }
    "Игра запустилась, но не подключила скрипт перевода. Пришлите это сообщение автору программы и укажите версию Godot из списка игр.".into()
}
