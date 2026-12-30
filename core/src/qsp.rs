//! QSP: игры `.qsp` и `.gam`. Файл игры не меняем: её открывает официальный движок
//! QSP в нашем окне, а перевод подставляется при показе (`hooks/qsp.js`).
//!
//! Устройство файла сверено с `game.c` и `coding.c` движка: строки через перевод строки,
//! каждый знак сдвинут на 5. Пароль в файле нужен только редактору, движок его не спрашивает.

use crate::detect::Game;
use crate::{files, mask, Found, Res};
use regex::Regex;
use std::collections::HashSet;
use std::path::Path;
use std::sync::OnceLock;

macro_rules! rx {
    ($e:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($e).unwrap())
    }};
}

const HEAD: &str = "QSPGAME";
const BROKEN: &str = "Файл игры QSP не читается: он повреждён или сделан другой программой.";

#[derive(Debug, Clone, PartialEq)]
pub struct Act {
    pub image: String,
    pub name: String,
    pub code: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Loc {
    pub name: String,
    pub text: String,
    pub code: String,
    pub acts: Vec<Act>,
}

pub fn is_game(p: &Path) -> bool {
    matches!(files::ext(p).as_str(), "qsp" | "gam")
}

// ── Файл игры ──

/// Строки файла: как записаны и расшифрованные.
fn lines(d: &[u8]) -> (Vec<String>, Vec<String>) {
    let split = |s: String| s.split("\r\n").map(String::from).collect::<Vec<_>>();
    if d.get(1) == Some(&0) {
        let raw: Vec<u16> = d.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        let text = String::from_utf16_lossy(&raw);
        // Сдвиг делаем до сборки пар: иначе редкие знаки испортятся
        let mut plain = vec![];
        let mut row = vec![];
        let mut i = 0;
        while i < raw.len() {
            if raw[i] == 13 && raw.get(i + 1) == Some(&10) {
                plain.push(String::from_utf16_lossy(&row));
                row.clear();
                i += 2;
                continue;
            }
            row.push(match raw[i] {
                0 => 0,
                0xfffb => 5,
                c => c.wrapping_add(5),
            });
            i += 1;
        }
        plain.push(String::from_utf16_lossy(&row));
        return (split(text), plain);
    }
    // Старые игры хранят по байту на букву, в кодировке русской Windows
    let read = |b: &[u8]| encoding_rs::WINDOWS_1251.decode_without_bom_handling(b).0.into_owned();
    let (mut raw, mut plain, mut at) = (vec![], vec![], 0);
    loop {
        let end = d[at..].windows(2).position(|w| w == b"\r\n").map_or(d.len(), |i| at + i);
        raw.push(read(&d[at..end]));
        let open: Vec<u8> = d[at..end].iter().map(|c| if *c == 251 { 5 } else if *c == 0 { 0 } else { c.wrapping_add(5) }).collect();
        plain.push(read(&open));
        if end == d.len() {
            return (raw, plain);
        }
        at = end + 2;
    }
}

pub fn parse(d: &[u8]) -> Res<Vec<Loc>> {
    let (raw, open) = lines(d);
    let new = raw.first().is_some_and(|s| s == HEAD);
    let count = if new { open.get(3) } else { raw.first() };
    let count: usize = count.and_then(|s| s.trim().parse().ok()).filter(|n| *n > 0).ok_or(BROKEN)?;
    let mut rest = open.into_iter().skip(if new { 4 } else { 30 });
    let mut next = || rest.next().ok_or_else(|| BROKEN.to_string());
    let mut out = vec![];
    for _ in 0..count {
        let (name, text, code) = (next()?, next()?, next()?);
        // В старом виде мест под действия всегда двадцать
        let n: usize = if new { next()?.trim().parse().map_err(|_| BROKEN)? } else { 20 };
        let mut acts = vec![];
        for _ in 0..n {
            acts.push(Act { image: if new { next()? } else { String::new() }, name: next()?, code: next()? });
        }
        // Движок показывает действия до первого пустого
        let used = acts.iter().position(|a| a.name.is_empty()).unwrap_or(acts.len());
        acts.truncate(used);
        out.push(Loc { name, text, code, acts });
    }
    Ok(out)
}

/// Собрать файл в новом виде.
pub fn write(locs: &[Loc]) -> Vec<u8> {
    let mut out: Vec<u16> = vec![];
    let mut row = |s: &str, shift: bool| {
        out.extend(s.encode_utf16().map(|c| match c {
            5 if shift => 0xfffb,
            0 => 0,
            c if shift => c.wrapping_sub(5),
            c => c,
        }));
        out.extend([13, 10]);
    };
    row(HEAD, false);
    row("OctopusBridge", false);
    row("No", true);
    row(&locs.len().to_string(), true);
    for l in locs {
        for s in [&l.name, &l.text, &l.code, &l.acts.len().to_string()] {
            row(s, true);
        }
        for s in l.acts.iter().flat_map(|a| [&a.image, &a.name, &a.code]) {
            row(s, true);
        }
    }
    out.iter().flat_map(|c| c.to_le_bytes()).collect()
}

/// Игра для движка. Он новее многих игр, и часть старых команд в нём записывается иначе.
/// Сам файл остаётся прежним, меняется только то, что уходит в окно.
/// `old` собран по всей игре вместе с её частями.
pub fn modern(d: &[u8], old: &Old) -> Res<Vec<u8>> {
    let mut locs = parse(d)?;
    for l in &mut locs {
        l.text = old.adapt(&l.text);
        l.code = renew(&old.adapt(&l.code));
        for a in &mut l.acts {
            a.name = old.adapt(&a.name);
            a.code = renew(&old.adapt(&a.code));
        }
    }
    Ok(write(&locs))
}

/// Хвост имени, под которым живёт строковая половина пары. Его же прячет `qsp.js`.
const TWIN: &str = "__ob";

/// Что в игре рассчитано на прежний движок.
#[derive(Debug, Default)]
pub struct Old {
    /// Имена, под которыми живут сразу строка и число.
    pub twins: HashSet<String>,
    /// Незаданное число игра ждёт нулём, а не пустым местом.
    pub zero: bool,
}

/// Прежний движок держал `$week` и `week` отдельно: в одной название дня, в другой его номер.
/// В новом это одна переменная. Находим имена, которым игра присваивает и то, и другое.
pub fn old(locs: &[Loc]) -> Old {
    let (mut text, mut plain, mut one) = (HashSet::new(), HashSet::new(), HashSet::new());
    let mut todo: Vec<String> = locs.iter().flat_map(|l| std::iter::once(&l.code).chain(l.acts.iter().map(|a| &a.code))).cloned().collect();
    while let Some(code) = todo.pop() {
        let c: Vec<char> = code.chars().collect();
        let t: Vec<Tok> = tokens(&c).into_iter().map(|t| t.0).collect();
        let mut start = true;
        for i in 0..t.len() {
            let now = std::mem::replace(&mut start, false);
            match &t[i] {
                Tok::Line | Tok::Sym('&' | ':') => start = true,
                Tok::Code(s) => todo.push(s.clone()),
                // Ссылка тоже меняет переменные
                Tok::Str(s) => todo.extend(rx!(r#"(?i)exec:([^"]*)"#).captures_iter(s).map(|m| m[1].to_string())),
                Tok::Word(w) if matches!(upper(w).as_str(), "SET" | "LET" | "ELSE") => start = true,
                Tok::Word(w) if now => {
                    // Номер в скобках пропускаем и смотрим, присваивание ли это
                    let (mut j, mut deep) = (i + 1, 0);
                    while let Some(x) = t.get(j) {
                        match x {
                            Tok::Sym('[') => deep += 1,
                            Tok::Sym(']') => deep -= 1,
                            _ if deep == 0 => break,
                            _ => {}
                        }
                        j += 1;
                    }
                    if matches!(t.get(j), Some(Tok::Sym('+' | '-' | '*' | '/'))) {
                        j += 1;
                    }
                    if t.get(j) != Some(&Tok::Sym('=')) {
                        continue;
                    }
                    if w.starts_with('$') {
                        text.insert(upper(w));
                    } else {
                        // Прежний движок строку сюда не положил бы: игра написана для нового
                        if matches!(t.get(j + 1), Some(Tok::Str(s)) if s.trim().parse::<i64>().is_err()) {
                            one.insert(upper(w));
                        }
                        plain.insert(upper(w));
                    }
                }
                _ => {}
            }
        }
    }
    // Эти имена читает или заполняет сам движок
    text.retain(|w| plain.contains(w) && !one.contains(w) && !system(w) && !matches!(w.as_str(), "ARGS" | "RESULT" | "USEHTML" | "BCOLOR" | "FCOLOR" | "LCOLOR" | "FSIZE"));
    Old { zero: !text.is_empty() || one.is_empty() && !plain.is_empty(), twins: text }
}

impl Old {
    fn adapt(&self, s: &str) -> String {
        let s = part_ways(s, &self.twins);
        if !self.zero || !s.contains("<<") {
            return s;
        }
        // Длина бывает и у строки, и у числа, поэтому проверка верна для любого значения
        rx!(r"<<\s*([^\W\d]\w*(?:\[(?:[^\[\]<>]|<<[^<>]*>>)*\])?)\s*>>").replace_all(&s, |m: &regex::Captures| match &m[1] {
            n if n.eq_ignore_ascii_case("rnd") => m[0].to_string(),
            n => format!("<<iif(len({n}),{n},0)>>"),
        }).into_owned()
    }
}

fn part_ways(s: &str, pairs: &HashSet<String>) -> String {
    if pairs.is_empty() || !s.contains('$') && !s.to_ascii_lowercase().contains("killvar") {
        return s.to_string();
    }
    let has = |w: &str| pairs.contains(&w.to_uppercase());
    // Имя без $ стирало обе половины
    let s = rx!(r#"(?i)\bkillvar\s+(['"])([^\W\d]\w*)['"](\s*,\s*[\w\[\]+-]+)?"#).replace_all(s, |m: &regex::Captures| {
        let (q, w) = (&m[1], &m[2]);
        if has(w) { format!("{} & killvar {q}${w}{q}{}", &m[0], m.get(3).map_or("", |x| x.as_str())) } else { m[0].to_string() }
    });
    // Имена бывают и в строках: `<<$week>>`, `exec:`, `arrsize('$week')`
    rx!(r"\$([^\W\d][\w.]*)").replace_all(&s, |m: &regex::Captures| if has(&m[1]) { format!("{}{TWIN}", &m[0]) } else { m[0].to_string() }).into_owned()
}

// ── Код ──

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Word(String),
    /// Содержимое кавычек, двойная кавычка внутри уже одна.
    Str(String),
    /// Код в фигурных скобках.
    Code(String),
    Sym(char),
    Line,
}

/// Части кода и место каждой. Замечания автора пропускаем.
fn tokens(c: &[char]) -> Vec<(Tok, usize, usize)> {
    let mut out: Vec<(Tok, usize, usize)> = vec![];
    let mut i = 0;
    // Конец строки в кавычках: удвоенная кавычка её не закрывает
    let quoted = |mut i: usize| {
        let (q, mut s) = (c[i], String::new());
        i += 1;
        while i < c.len() {
            if c[i] == q {
                if c.get(i + 1) != Some(&q) {
                    return (s, i + 1);
                }
                i += 1;
            }
            s.push(c[i]);
            i += 1;
        }
        (s, i)
    };
    let braces = |mut i: usize| {
        let (from, mut deep) = (i + 1, 0);
        while i < c.len() {
            match c[i] {
                '\'' | '"' => {
                    i = quoted(i).1;
                    continue;
                }
                '{' => deep += 1,
                '}' => {
                    deep -= 1;
                    if deep == 0 {
                        return (c[from..i].iter().collect::<String>(), i + 1);
                    }
                }
                _ => {}
            }
            i += 1;
        }
        (c[from.min(c.len())..].iter().collect(), c.len())
    };
    while i < c.len() {
        let from = i;
        let first = out.last().is_none_or(|t| matches!(t.0, Tok::Line | Tok::Sym('&' | ':')));
        let t = match c[i] {
            '\n' => {
                i += 1;
                // Пробел и подчёркивание в конце строки: команда продолжается дальше
                if out.last().is_some_and(|t| t.0 == Tok::Word("_".into())) {
                    out.pop();
                    continue;
                }
                Tok::Line
            }
            x if x.is_whitespace() => {
                i += 1;
                continue;
            }
            '!' if first => {
                // Замечание тянется до конца строки, а кавычки в нём могут занять и следующие
                while i < c.len() && c[i] != '\n' {
                    i = match c[i] {
                        '\'' | '"' => quoted(i).1,
                        '{' => braces(i).1,
                        _ => i + 1,
                    };
                }
                continue;
            }
            '\'' | '"' => {
                let (s, e) = quoted(i);
                i = e;
                Tok::Str(s)
            }
            '{' => {
                let (s, e) = braces(i);
                i = e;
                Tok::Code(s)
            }
            x if "&()[]}=!<>+-/*\\,:;^@?".contains(x) => {
                i += 1;
                Tok::Sym(x)
            }
            _ => {
                while i < c.len() && !c[i].is_whitespace() && !"&'\"()[]{}=!<>+-/*\\,:;^@?".contains(c[i]) {
                    i += 1;
                }
                Tok::Word(c[from..i].iter().collect())
            }
        };
        out.push((t, from, i));
    }
    out
}

fn upper(w: &str) -> String {
    w.trim_start_matches(['$', '#', '%']).to_uppercase()
}

/// В старом QSP место начала поиска стояло первым: `instr(1, $где, $что)`. Теперь оно последнее.
fn swap(code: &str) -> String {
    let c: Vec<char> = code.chars().collect();
    let t = tokens(&c);
    let text = |a: usize, b: usize| c[a..b].iter().collect::<String>();
    let (mut out, mut at, mut i) = (String::new(), 0, 0);
    while i < t.len() {
        let call = matches!(&t[i].0, Tok::Word(w) if matches!(upper(w).as_str(), "INSTR" | "ARRPOS" | "ARRCOMP")) && matches!(t.get(i + 1), Some((Tok::Sym('('), ..)));
        i += 1;
        if !call {
            continue;
        }
        let (mut deep, mut cuts, mut j) = (0, vec![t[i].2], i);
        while j < t.len() {
            match t[j].0 {
                Tok::Sym('(' | '[') => deep += 1,
                Tok::Sym(')' | ']') => deep -= 1,
                Tok::Sym(',') if deep == 1 => cuts.push(t[j].2),
                _ => {}
            }
            if deep == 0 {
                break;
            }
            j += 1;
        }
        if j == t.len() || cuts.len() != 3 {
            continue;
        }
        let args = [text(cuts[0], cuts[1] - 1), text(cuts[1], cuts[2] - 1), text(cuts[2], t[j].1)].map(|a| a.trim().to_string());
        let line = |a: &str| a.starts_with(['\'', '"', '$']);
        let number = !args[0].is_empty() && args[0].chars().all(|c| c.is_ascii_digit());
        if number || !line(&args[0]) && line(&args[2]) {
            out += &text(at, cuts[0]);
            out += &format!("{}, {}, {}", swap(&args[1]), swap(&args[2]), swap(&args[0]));
            at = t[j].1;
            i = j;
        }
    }
    out + &text(at, c.len())
}

/// Код, записанный так, как его поймёт новый движок. В фигурных скобках такой же код.
fn renew(code: &str) -> String {
    let c: Vec<char> = code.chars().collect();
    let (mut out, mut at) = (String::new(), 0);
    for (t, from, to) in tokens(&c) {
        if let (Tok::Code(s), Some('}')) = (t, c.get(to - 1)) {
            out.extend(&c[at..=from]);
            out += &renew(&s);
            at = to - 1;
        }
    }
    out.extend(&c[at..]);
    mend(&swap(&out))
}

/// Все ли блоки закрыты словом `end`, если читать код, как новый движок:
/// пока открыта скобка, команда продолжается и на следующих строках.
fn whole(t: &[(Tok, usize, usize)]) -> bool {
    let (mut deep, mut round, mut square, mut row): (usize, usize, usize, Vec<&Tok>) = (0, 0, 0, vec![]);
    let mut colon = None;
    for tok in t.iter().map(|t| &t.0).chain([&Tok::Line]) {
        match tok {
            Tok::Sym('(') => round += 1,
            Tok::Sym(')') => round = round.saturating_sub(1),
            Tok::Sym('[') => square += 1,
            Tok::Sym(']') => square = square.saturating_sub(1),
            Tok::Sym(':') if round + square == 0 && colon.is_none() => colon = Some(row.len()),
            Tok::Line if round + square == 0 => {
                if let Some(Tok::Word(w)) = row.first() {
                    match upper(w).as_str() {
                        // Блок это строка, которая кончается двоеточием
                        "IF" | "ACT" | "LOOP" if colon == Some(row.len() - 1) => deep += 1,
                        "END" => deep = deep.saturating_sub(1),
                        _ => {}
                    }
                }
                row.clear();
                colon = None;
                continue;
            }
            _ => {}
        }
        row.push(tok);
    }
    deep == 0 && row.is_empty()
}

/// Старый код, который новый движок делит на блоки иначе. Трогаем его, лишь когда иначе
/// блоки не сходятся и правка это исправляет: новые игры так писать вправе.
fn mend(code: &str) -> String {
    let good = |s: &String| whole(&tokens(&s.chars().collect::<Vec<_>>()));
    let code = code.to_string();
    if good(&code) {
        return code;
    }
    let noted = note(&code);
    let closed = close(&noted);
    [noted, close(&code), closed].into_iter().find(good).unwrap_or(code)
}

/// `if x: ! замечание` прежний движок считал законченной командой, а новый ждёт за ней блок.
/// Знак & после двоеточия говорит ему то же самое.
fn note(code: &str) -> String {
    let c: Vec<char> = code.chars().collect();
    let (mut out, mut at, mut start) = (String::new(), 0, true);
    let mut block = false;
    for (tok, _, to) in tokens(&c) {
        if start {
            block = matches!(&tok, Tok::Word(w) if matches!(upper(w).as_str(), "IF" | "ACT" | "LOOP"));
        }
        start = tok == Tok::Line;
        if block && tok == Tok::Sym(':') && c[to..].iter().find(|c| !matches!(c, ' ' | '\t')) == Some(&'!') {
            out.extend(&c[at..to]);
            out.push('&');
            at = to;
        }
    }
    out.extend(&c[at..]);
    out
}

/// Прежний движок кончал команду вместе со строкой, и о забытой скобке узнавал, только дойдя
/// до неё. Новый ищет её дальше и теряет `end`. Закрываем в конце строки.
fn close(code: &str) -> String {
    let c: Vec<char> = code.chars().collect();
    let t = tokens(&c);
    let (mut out, mut at, mut open) = (String::new(), 0, vec![]);
    for (i, (tok, ..)) in t.iter().enumerate() {
        match tok {
            Tok::Sym('(') => open.push(')'),
            Tok::Sym('[') => open.push(']'),
            Tok::Sym(')' | ']') => drop(open.pop()),
            _ => {}
        }
        if open.is_empty() || !matches!(t.get(i + 1).map(|t| &t.0), None | Some(Tok::Line)) {
            continue;
        }
        // Двоеточие или & в конце строки к скобке не относятся
        let last = if i > 0 && matches!(tok, Tok::Sym(':' | '&')) { i - 1 } else { i };
        out.extend(&c[at..t[last].2]);
        out.extend(open.drain(..).rev());
        at = t[last].2;
    }
    out.extend(&c[at..]);
    out
}

/// Имена переменных, какие встречаются в коде: сам движок их списка не отдаёт.
pub fn names(locs: &[Loc], old: &Old) -> Vec<String> {
    let (mut seen, mut out) = (HashSet::new(), vec![]);
    let mut add = |w: &str| {
        let w = w.trim_start_matches(['$', '#', '%']);
        if w.starts_with(|c: char| c.is_alphabetic() || c == '_') && w != "_" && seen.insert(w.to_uppercase()) {
            out.push(w.to_string());
        }
    };
    let mut todo: Vec<String> = locs.iter().flat_map(|l| std::iter::once(&l.code).chain(l.acts.iter().map(|a| &a.code))).cloned().collect();
    while let Some(code) = todo.pop() {
        let c: Vec<char> = code.chars().collect();
        for (t, ..) in tokens(&c) {
            match t {
                Tok::Word(w) => add(&w),
                Tok::Code(s) => todo.push(s),
                // Код бывает и в строках: ссылки `exec:` и команда dynamic
                Tok::Str(s) => rx!(r"([\w$.]+)\s*(?:\[[^\]]*\])?\s*[-+*/]?=").captures_iter(&s).for_each(|m| add(&m[1])),
                _ => {}
            }
        }
    }
    let more: Vec<_> = out.iter().filter(|w| old.twins.contains(&w.to_uppercase())).map(|w| format!("{w}{TWIN}")).collect();
    out.extend(more);
    out.sort_by_key(|w| w.to_lowercase());
    out
}

// ── Текст ──

/// Строка по частям, какими её увидит страница: без тегов, по строчкам, вместо `<<значений>>` номера.
pub fn pieces(s: &str) -> Vec<String> {
    let s = rx!(r"(?s)<<.*?>>").replace_all(s, "\u{1}");
    let s = rx!(r"(?s)</?[A-Za-z!][^<>]*>").replace_all(&s, "\n");
    let mut out = vec![];
    for p in s.lines() {
        let mut p = mask::unescape(p).split_whitespace().collect::<Vec<_>>().join(" ");
        if p.contains('\u{1}') {
            let mut n = 0;
            p = rx!(r"\x01|\d+").replace_all(&p, |_: &regex::Captures| {
                n += 1;
                format!("%{n}")
            }).into_owned();
        }
        if p.chars().any(char::is_alphabetic) {
            out.push(p);
        }
    }
    out
}

/// Строка для самой игры, а не для человека: имя места, файла или переменной.
fn service(who: &str, arg: usize) -> bool {
    match who {
        "PLAY" | "VIEW" | "INCLIB" | "FREELIB" | "ADDQST" | "KILLQST" | "OPENQST" | "OPENGAME" | "SAVEGAME" | "CLOSE" | "KILLVAR" | "JUMP" | "ISPLAY" | "ARRSIZE" | "EXEC" | "SETVAR" | "INSVAR" | "COPYARR" | "MOVEARR"
        | "SORTARR" | "UNPACKARR" | "SCANSTR" | "INSTR" | "REPLACE" | "STRCOMP" | "STRFIND" | "STRPOS" | "ISNUM" | "VAL" | "QSPVER" | "LOC" | "[" => true,
        "GT" | "GOTO" | "GS" | "GOSUB" | "XGT" | "XGOTO" | "FUNC" | "DESC" | "MENU" | "ARRPOS" | "ARRCOMP" | "ARRITEM" | "GETVAR" => arg == 0,
        "ACT" | "ADDOBJ" => arg > 0,
        _ => false,
    }
}

/// Переменные, которые читает сам движок: в них имена мест и файлов.
fn system(var: &str) -> bool {
    matches!(var, "COUNTER" | "USERCOM" | "BACKIMAGE" | "FNAME" | "STYLESHEET" | "ONNEWLOC" | "ONACTSEL" | "ONOBJSEL" | "ONOBJADD" | "ONOBJDEL" | "ONGLOAD" | "ONGSAVE")
}

fn code(src: &str, place: &str, out: &mut Vec<Found>) {
    let c: Vec<char> = src.chars().collect();
    let t = tokens(&c);
    // Команда или переменная в начале строки и открытые скобки: чьи они и какой по счёту аргумент
    let (mut head, mut arg, mut open): (Option<String>, usize, Vec<(String, usize)>) = (None, 0, vec![]);
    let mut set = false;
    for (i, (tok, ..)) in t.iter().enumerate() {
        let prev = i.checked_sub(1).map(|i| &t[i].0);
        match tok {
            Tok::Line | Tok::Sym('&' | ':') if open.is_empty() => (head, arg, set) = (None, 0, false),
            Tok::Word(w) if head.is_none() => {
                let w = upper(w);
                head = match (w.as_str(), t.get(i + 1).map(|t| &t.0)) {
                    ("ELSE" | "SET" | "LET" | "LOCAL" | "ADD" | "DEL" | "MOD", _) => None,
                    ("OBJ", _) => Some(if matches!(prev, Some(Tok::Word(p)) if upper(p) == "ADD") { "ADDOBJ" } else { "DELOBJ" }.into()),
                    _ => Some(w),
                }
            }
            Tok::Sym('=') if open.is_empty() && !matches!(head.as_deref(), Some("IF" | "ELSEIF" | "LOOP")) => set = true,
            Tok::Sym('[') => open.push(("[".into(), 0)),
            Tok::Sym('(') => {
                let own = match prev {
                    Some(Tok::Word(w)) => (upper(w), 0),
                    _ => open.last().cloned().unwrap_or((head.clone().unwrap_or_default(), arg)),
                };
                open.push(own);
            }
            Tok::Sym(')' | ']') => drop(open.pop()),
            Tok::Sym(',') => *open.last_mut().map_or(&mut arg, |o| &mut o.1) += 1,
            Tok::Code(s) => code(s, place, out),
            Tok::Str(s) => {
                let (who, n) = match (prev, open.last()) {
                    // Функция без скобок: obj 'Ключ'
                    (Some(Tok::Word(w)), _) => (upper(w), 0),
                    (_, Some((w, n))) => (w.clone(), *n),
                    _ => (head.clone().unwrap_or_default(), arg),
                };
                if matches!(who.as_str(), "DYNAMIC" | "DYNEVAL") && n == 0 {
                    code(s, place, out);
                    continue;
                }
                let test = |t: Option<&Tok>| matches!(t, Some(Tok::Sym('=' | '<' | '>' | '!')));
                let compared = test(t.get(i + 1).map(|t| &t.0)) || test(prev) && (!set || !open.is_empty());
                let skip = compared || service(&who, n) || set && open.is_empty() && head.as_deref().is_some_and(system);
                let place = if who == "ACT" { format!("{place}, выбор") } else { place.to_string() };
                out.extend(pieces(s).into_iter().map(|p| Found::new(p.clone(), place.clone()).skip(skip || mask::looks_like_code(&p))));
            }
            _ => {}
        }
    }
}

/// Игра вместе с частями, которые она подключает по ходу. Рядом могут лежать и чужие
/// игры, поэтому берём только файлы, названные в её собственном коде.
pub fn load(game: &Game) -> Res<Vec<Loc>> {
    let mut all = parse(&std::fs::read(&game.start).map_err(|e| files::err("Не удалось прочитать", &game.start, e))?)?;
    let (mut from, mut seen) = (0, HashSet::from([game.start.canonicalize().unwrap_or_default()]));
    while from < all.len() {
        let mut next = vec![];
        for s in all[from..].iter().flat_map(|l| std::iter::once(&l.code).chain(l.acts.iter().map(|a| &a.code))) {
            for m in rx!(r#"(?i)['"]([^'"\n]+\.(?:qsp|gam))['"]"#).captures_iter(s) {
                let p = crate::twine::inside(&game.root, &m[1].replace('\\', "/"));
                next.extend(p.filter(|p| seen.insert(p.clone())));
            }
        }
        from = all.len();
        all.extend(next.iter().filter_map(|p| parse(&std::fs::read(p).ok()?).ok()).flatten());
    }
    Ok(all)
}

pub fn extract(game: &Game) -> Res<Vec<Found>> {
    let mut out = vec![];
    for l in &load(game)? {
        out.extend(pieces(&l.text).into_iter().map(|p| Found::new(p, l.name.clone())));
        for a in &l.acts {
            out.extend(pieces(&a.name).into_iter().map(|p| Found::new(p, format!("{}, выбор", l.name))));
        }
        code(&l.code, &l.name, &mut out);
        l.acts.iter().for_each(|a| code(&a.code, &l.name, &mut out));
    }
    Ok(out)
}

// ── Окно ──

/// Страница игры. Ей можно брать только то, что отдаёт программа: ни чужого кода, ни интернета.
pub const RULES: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; media-src 'self' data:; font-src 'self' data:; connect-src 'self'; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'";

/// Наши файлы и движок по адресу внутри `/__ob/`.
pub fn part(name: &str) -> Option<(&'static str, &'static [u8])> {
    let js = "text/javascript; charset=utf-8";
    Some(match name {
        "" => ("text/html; charset=utf-8", include_bytes!("../hooks/qsp.html")),
        "qsp.js" => (js, include_bytes!("../hooks/qsp.js")),
        "wasm-engine.modern.js" => (js, include_bytes!("../vendor/qsp/wasm-engine.modern.js")),
        "qsp-api-BaudLGE0.js" => (js, include_bytes!("../vendor/qsp/qsp-api-BaudLGE0.js")),
        "qsp-engine.wasm" => ("application/wasm", include_bytes!("../vendor/qsp/qsp-engine.wasm")),
        _ => return None,
    })
}
