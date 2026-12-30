//! Twine: SugarCube, Harlowe, Chapbook, Snowman. Файл игры не меняем:
//! скрипт добавляется в страницу, когда её открывает наше окно.

use crate::detect::Game;
use crate::{files, mask, Found, Res};
use regex::Regex;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const HOOK: &str = include_str!("../hooks/twine.js");

macro_rules! rx {
    ($e:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($e).unwrap())
    }};
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let q = Regex::new(&format!(r#"(?is)\s{name}\s*=\s*(?:"([^"]*)"|'([^']*)')"#)).ok()?;
    let c = q.captures(tag)?;
    Some(mask::unescape(c.get(1).or(c.get(2))?.as_str()))
}

fn story(html: &str) -> Option<&str> {
    rx!(r"(?is)<tw-storydata\b[^>]*>").find(html).map(|m| m.as_str())
}

pub fn format(html: &str) -> Option<String> {
    if let Some(tag) = story(html) {
        let f = attr(tag, "format").unwrap_or_default();
        return Some(if f.is_empty() { "Twine".into() } else { format!("Twine, {f}") });
    }
    rx!(r#"(?i)<div\s[^>]*id\s*=\s*["']?store-?area"#).is_match(html).then(|| "Twine 1".into())
}

pub fn title(html: &str) -> Option<String> {
    story(html).and_then(|t| attr(t, "name")).filter(|s| !s.trim().is_empty())
}

pub fn extract(game: &Game) -> Res<Vec<Found>> {
    let html = files::read_text(&game.start)?;
    let harlowe = game.label.to_lowercase().contains("harlowe");
    let mut out = vec![];
    let passage = rx!(r"(?is)<tw-passagedata\b([^>]*)>(.*?)</tw-passagedata>");
    let old = rx!(r#"(?is)<div\b([^>]*\btiddler\s*=[^>]*)>(.*?)</div>"#);
    let two = story(&html).is_some();
    for c in if two { passage } else { old }.captures_iter(&html) {
        let head = format!(" {}", &c[1]);
        let name = attr(&head, if two { "name" } else { "tiddler" }).unwrap_or_default();
        let tags = attr(&head, "tags").unwrap_or_default().to_lowercase();
        let special = matches!(name.as_str(), "StoryInit" | "StoryData" | "StorySettings" | "StoryIncludes" | "PassageReady" | "StoryScript");
        if special || tags.split_whitespace().any(|t| matches!(t, "stylesheet" | "annotation" | "twine.private")) {
            continue;
        }
        let mut text = mask::unescape(&c[2]);
        if !two {
            text = text.replace("\\n", "\n").replace("\\t", "\t").replace("\\s", "\\");
        }
        if tags.split_whitespace().any(|t| t == "script") {
            // Код автора: берём только целые фразы, их показывают сообщения и окна
            literals(&text, |s| phrase(s, false, &mut out, &name));
            continue;
        }
        for s in pieces(&text, harlowe) {
            let skip = mask::looks_like_code(&s);
            out.push(Found::new(s, name.clone()).skip(skip));
        }
        phrases(&text, harlowe, &mut out, &name);
    }
    // Общий скрипт истории: у многих игр половина текста именно там
    // Кнопки и окна самого SugarCube: их названия лежат в его коде одним списком
    if let Some(i) = html.find("l10nStrings={").or(html.find("l10nStrings = {")) {
        let at = i + html[i..].find('{').unwrap_or(0);
        let list = &html[at..at + close(&html[at..], "{", "}")];
        literals(list, |s| {
            if !s.contains('{') && s.chars().any(char::is_alphabetic) && s.starts_with(|c: char| c.is_uppercase()) {
                out.push(Found::new(norm(s), "Меню движка"));
            }
        });
    }
    for c in rx!(r#"(?is)<script\b[^>]*(?:twine-user-script|twine-javascript)[^>]*>(.*?)</script>"#).captures_iter(&html) {
        literals(&c[1], |s| phrase(s, false, &mut out, "Скрипт игры"));
    }
    if out.is_empty() {
        return Err("В файле не найден текст истории.".into());
    }
    Ok(out)
}

/// Фразы в кавычках внутри макросов: `<<set $task to "Find the key">>`.
/// На экран они попадают через переменные, в самом тексте их не видно.
fn phrases(text: &str, harlowe: bool, out: &mut Vec<Found>, place: &str) {
    let (open, shut) = if harlowe { ("(", ")") } else { ("<<", ">>") };
    let mut i = 0;
    while let Some(at) = text[i..].find(open) {
        i += at;
        let end = i + close(&text[i..], open, shut);
        literals(&text[i..end], |s| phrase(s, harlowe, out, place));
        i = end;
    }
}

/// Строка из кода похожа на то, что увидит игрок: фраза или кусок страницы.
pub(crate) fn phrase(s: &str, harlowe: bool, out: &mut Vec<Found>, place: &str) {
    let page = rx!(r"(?s)<[A-Za-z/][^<>]*>").is_match(s);
    for src in pieces(s, harlowe) {
        let first = src.chars().find(|c| c.is_alphabetic());
        let words = src.split_whitespace().filter(|w| w.chars().any(char::is_alphabetic)).count();
        let seen = first.is_some_and(|c| c.is_uppercase() || !c.is_ascii()) || words > 3;
        // Числа с экрана приходят как %1, %2 по порядку: в шаблоне нумеруем так же
        let hole = rx!(r"%\d+").is_match(&src);
        let mut n = 0;
        let src = rx!(r"%\d+").replace_all(&src, |_: &regex::Captures| { n += 1; format!("%{n}") }).into_owned();
        let code = src.contains(['{', '}', '\\']) || src.contains("://") || src.contains("=>") || src.contains("==") || src.ends_with(';');
        if (seen || hole && words > 1) && !code && (words > 1 || page || hole) {
            let skip = mask::looks_like_code(&src);
            out.push(Found::new(src, place).skip(skip));
        } else if words == 1 && !code && mask::looks_like_word(&src) {
            // Одно слово может быть и ключом: не переводим, пока игра его не покажет
            out.push(Found::new(src, place).skip(true));
        }
    }
}

/// Все строки кода: в кавычках и в обратных кавычках. Комментарии и `${...}` пропускаем.
pub(crate) fn literals(code: &str, mut f: impl FnMut(&str)) {
    let c: Vec<char> = code.chars().collect();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '/' if c.get(i + 1) == Some(&'/') && (i == 0 || c[i - 1] != ':') => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
            }
            '/' if c.get(i + 1) == Some(&'*') => {
                i += 2;
                while i < c.len() && !(c[i] == '*' && c.get(i + 1) == Some(&'/')) {
                    i += 1;
                }
                i += 2;
            }
            // Кавычка внутри выражения `/["']/` строку не открывает
            '/' if c[..i].iter().rev().find(|x| !matches!(x, ' ' | '\t')).is_none_or(|x| "(,=:[!&|?{};+\n".contains(*x)) => i = pattern(&c, i),
            // Апостроф внутри слова строку не открывает
            q @ ('"' | '\'' | '`') if q != '\'' || i == 0 || !c[i - 1].is_alphanumeric() => i = literal(&c, i + 1, q, &mut f),
            _ => i += 1,
        }
    }
}

/// Конец регулярного выражения. Не закрылось на этой строке: это был просто знак.
fn pattern(c: &[char], start: usize) -> usize {
    let (mut i, mut set) = (start + 1, false);
    while i < c.len() && c[i] != '\n' {
        match c[i] {
            '\\' => i += 1,
            '[' => set = true,
            ']' => set = false,
            '/' if !set => return i + 1,
            _ => {}
        }
        i += 1;
    }
    start + 1
}

/// Одна строка с места `i`, возвращает место после неё.
fn literal(c: &[char], mut i: usize, q: char, f: &mut impl FnMut(&str)) -> usize {
    let mut buf = String::new();
    // Весь шаблон целиком: `Day ${n}` на экране станет «Day 5»
    let (mut whole, mut holes) = (String::new(), 0);
    while i < c.len() && c[i] != q {
        if q != '`' && c[i] == '\n' {
            // Незакрытая кавычка: это не строка, а знак в тексте или выражении
            return i;
        }
        if c[i] == '\\' {
            match c.get(i + 1) {
                Some('n' | 'r') => buf.push('\n'),
                Some('t') => buf.push(' '),
                Some('u') if i + 5 < c.len() => {
                    let hex: String = c[i + 2..i + 6].iter().collect();
                    buf.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                    i += 4;
                }
                Some('\n') | None => {}
                Some(x) => buf.push(*x),
            }
            i += 2;
        } else if q == '`' && c[i] == '$' && c.get(i + 1) == Some(&'{') {
            holes += 1;
            whole += &format!("{buf}%{holes}");
            f(&std::mem::take(&mut buf));
            // Внутри подстановки бывают свои строки: `${on ? "Yes, please" : ""}`
            let (mut depth, start) = (1, i + 2);
            i = start;
            while i < c.len() && depth > 0 {
                match c[i] {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    x @ ('"' | '\'' | '`') => {
                        i = literal(c, i + 1, x, f);
                        continue;
                    }
                    _ => {}
                }
                i += 1;
            }
        } else {
            buf.push(c[i]);
            i += 1;
        }
    }
    f(&buf);
    if holes > 0 {
        f(&(whole + &buf));
    }
    i + 1
}

/// Одинаковый вид строки здесь и в скрипте страницы.
fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Конец макроса с учётом кавычек и вложенности.
fn close(s: &str, open: &str, shut: &str) -> usize {
    let (mut i, mut depth, mut quote) = (0, 0, None);
    while i < s.len() {
        let c = s[i..].chars().next().unwrap();
        if let Some(q) = quote {
            if c == '\\' {
                i += 1;
                i += s[i..].chars().next().map_or(0, char::len_utf8);
                continue;
            }
            if c == q {
                quote = None;
            }
        } else if s[i..].starts_with(open) {
            depth += 1;
            i += open.len();
            continue;
        } else if s[i..].starts_with(shut) {
            depth -= 1;
            i += shut.len();
            if depth == 0 {
                return i;
            }
            continue;
        } else if c == '"' || (c == '\'' && !s[..i].ends_with(char::is_alphanumeric)) {
            quote = Some(c);
        }
        i += c.len_utf8();
    }
    s.len()
}

/// Делим текст так же, как это делает движок, когда строит страницу:
/// каждый кусок станет отдельным текстовым узлом.
pub fn pieces(text: &str, harlowe: bool) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut buf = String::new();
    let flush = |buf: &mut String, out: &mut Vec<String>| {
        let s = norm(buf);
        if mask::worth_translating("", &s) || s.chars().filter(|c| c.is_alphabetic()).count() > 1 {
            out.push(s);
        }
        buf.clear();
    };
    let quoted = rx!(r#""((?:[^"\\]|\\.)*)"|'((?:[^'\\]|\\.)*)'"#);
    let var = rx!(r"^[$_][A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*|\[[^\]\n]*\])*");
    let markup = rx!(r"^(?:''|//|__|==|~~|\^\^|\*\*|\{\{\{|\}\}\}|@@(?:[^@;\n]*;)?)");
    let mut i = 0;
    while i < text.len() {
        let s = &text[i..];
        let c = s.chars().next().unwrap();
        let line = i == 0 || text[..i].ends_with('\n');
        let mut take = 0;
        if s.starts_with("<<") {
            take = close(s, "<<", ">>");
            let m = &s[..take];
            // Надписи кнопок и ссылок лежат внутри макроса
            if rx!(r"^<<(link|button|linkappend|linkprepend|linkreplace|cycle|option|print|=|-|textbox|dialog|click|back|return|actions)\b?").is_match(m) {
                flush(&mut buf, &mut out);
                if let Some(l) = m.find("[[") {
                    link(&m[l..], &mut out);
                } else if let Some(q) = quoted.captures(m) {
                    buf.push_str(q.get(1).or(q.get(2)).map_or("", |x| x.as_str()));
                }
            }
        } else if s.starts_with("[[") {
            flush(&mut buf, &mut out);
            take = s.find("]]").map_or(2, |e| e + 2);
            link(&s[..take], &mut out);
        } else if s.starts_with("[img[") || s.starts_with("[<img[") {
            take = s.find("]]").map_or(1, |e| e + 2);
        } else if s.starts_with("<!--") {
            take = s.find("-->").map_or(s.len(), |e| e + 3);
        } else if s.starts_with("/*") {
            take = s.find("*/").map_or(2, |e| e + 2);
        } else if s.starts_with("/%") {
            take = s.find("%/").map_or(2, |e| e + 2);
        } else if let Some(m) = rx!(r"(?is)^<(script|style)\b.*?</(?:script|style)\s*>").find(s) {
            take = m.end();
        } else if let Some(m) = rx!(r#"(?s)^</?[A-Za-z@][^<>]*(?:"[^"]*"[^<>]*|'[^']*'[^<>]*)*>"#).find(s) {
            take = m.end();
            // Подсказки при наведении и подписи полей
            for c in rx!(r#"(?i)\s(?:title|alt|placeholder|aria-label)\s*=\s*(?:"([^"<$]+)"|'([^'<$]+)')"#).captures_iter(m.as_str()) {
                let t = norm(c.get(1).or(c.get(2)).map_or("", |x| x.as_str()));
                if t.chars().filter(|c| c.is_alphabetic()).count() > 1 && !t.contains("%1") {
                    out.push(t);
                }
            }
        } else if harlowe && rx!(r"^\([A-Za-z][\w-]*:").is_match(s) {
            take = close(s, "(", ")");
            let m = &s[..take];
            if rx!(r"^\((link|link-[a-z-]+|print|cycling-link|seq-link|text|alert|confirm|prompt|dialog)[a-z-]*:").is_match(m) {
                flush(&mut buf, &mut out);
                let all = m.starts_with("(cycling") || m.starts_with("(seq");
                for q in quoted.captures_iter(m).take(if all { 99 } else { 1 }) {
                    buf.push_str(q.get(1).or(q.get(2)).map_or("", |x| x.as_str()));
                    flush(&mut buf, &mut out);
                }
            }
        } else if let Some(m) = var.find(s) {
            take = m.end();
        } else if let Some(m) = markup.find(s) {
            take = m.end();
        } else if line {
            take = rx!(r"^(?:!{1,6}|#{1,6} |[*#]+ ?|>+ ?|-{4,}\n?|\|)").find(s).map_or(0, |m| m.end());
        } else if harlowe && (c == '[' || c == ']' || c == '{' || c == '}' || c == '*') {
            take = 1;
        }
        if take > 0 {
            flush(&mut buf, &mut out);
            i += take;
        } else {
            if c == '\n' {
                flush(&mut buf, &mut out);
            } else {
                buf.push(c);
            }
            i += c.len_utf8();
        }
    }
    flush(&mut buf, &mut out);
    out
}

/// `[[надпись|куда]]`, `[[надпись->куда]]`, `[[куда<-надпись]]`, `[[куда]]`
fn link(s: &str, out: &mut Vec<String>) {
    let s = s.trim_start_matches('[');
    let s = s.split(']').next().unwrap_or_default();
    let label = if let Some((a, _)) = s.split_once('|') {
        a
    } else if let Some((a, _)) = s.rsplit_once("->") {
        a
    } else if let Some((_, b)) = s.split_once("<-") {
        b
    } else {
        s
    };
    let label = norm(label);
    if label.chars().filter(|c| c.is_alphabetic()).count() > 1 && !label.starts_with(['$', '_']) {
        out.push(label);
    }
}

/// Скрипт перевода и связи с программой. Он же работает в окне для QSP.
pub fn script(dict: &serde_json::Map<String, Value>, link: Option<&str>) -> String {
    HOOK.replacen("__LINK__", &serde_json::to_string(&link).unwrap(), 1).replacen("__DICT__", &crate::rpgm::script_json(dict), 1)
}

/// Страница игры с нашим скриптом. `link`: адрес моста или ничего.
pub fn inject(html: &str, dict: &serde_json::Map<String, Value>, link: Option<&str>) -> String {
    let js = script(dict, link);
    let tag = format!("<script data-octopus>{js}</script>");
    let at = rx!(r"(?i)<head\b[^>]*>").find(html).or(rx!(r"(?i)<html\b[^>]*>").find(html)).map_or(0, |m| m.end());
    format!("{}{tag}{}", &html[..at], &html[at..])
}

/// Отдельная переведённая копия: работает в любом браузере и на телефоне.
pub fn export(game: &Game, dict: &serde_json::Map<String, Value>, target: &str) -> Res<PathBuf> {
    let html = files::read_text(&game.start)?;
    let stem = game.start.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let p = game.root.join(format!("{stem}_{target}.html"));
    files::atomic_write(&p, inject(&html, dict, None).as_bytes())?;
    Ok(p)
}

/// Файл внутри папки игры. Адрес со страницы не должен выводить наружу.
pub fn inside(root: &Path, rel: &str) -> Option<PathBuf> {
    let root = root.canonicalize().ok()?;
    let p = root.join(rel.trim_start_matches('/')).canonicalize().ok()?;
    (p.starts_with(&root) && p.is_file()).then_some(p)
}
