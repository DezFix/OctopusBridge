//! Защита управляющих кодов игры: переводчику они достаются метками `<x0/>`.

use regex::{Captures, Regex};
use std::sync::OnceLock;

fn re(cell: &'static OnceLock<Regex>, s: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(s).expect("regex"))
}

/// Коды RPG Maker 2000/2003: `\\C[2]`, `\\!`, значок `$A`, подстановки `%S` в боевых фразах.
pub(crate) const RM2K: &str = r"\n|\\[A-Za-z]\[[^\]]*\]|\\[A-Za-z]|\\[^A-Za-z\s]|\$[A-Za-z]|%[SOUV]|\b(?:HP|MP|SP|EXP)\b";

fn codes(engine: &str) -> &'static Regex {
    static RENPY: OnceLock<Regex> = OnceLock::new();
    static RPGM: OnceLock<Regex> = OnceLock::new();
    static GODOT: OnceLock<Regex> = OnceLock::new();
    static TWINE: OnceLock<Regex> = OnceLock::new();
    static WOLF: OnceLock<Regex> = OnceLock::new();
    static UNITY: OnceLock<Regex> = OnceLock::new();
    static OLD: OnceLock<Regex> = OnceLock::new();
    static KAG: OnceLock<Regex> = OnceLock::new();
    static UE: OnceLock<Regex> = OnceLock::new();
    match engine {
        // [[ и {{ это обычные скобки, [имя!t] подстановка, {b} тег, %(имя)s старый формат
        "renpy" => re(&RENPY, r"\[\[|\{\{|\[[^\[\]\n]+(?:\[[^\[\]\n]*\][^\[\]\n]*)*\]|\{[^{}\n]*\}|%\([A-Za-z_]\w*\)[sdf]|%%|\\?\n"),
        "rpgmaker" | "rgss" => re(&RPGM, r"\n|\\[A-Za-z]+\[[^\]]*\]|\\[A-Za-z]+<[^>]*>|\\[A-Za-z]+|\\[^A-Za-z\s]|%\d+|</?[A-Za-z][^<>]{0,40}>|\b(?:HP|MP|TP|SP|EXP)\b"),
        // `@1` в начале реплики это портрет, внутри скобок бывает ещё один код
        "wolf" => re(&WOLF, r"^@-?\d+\s*?\n|\n|\\[A-Za-z]+\[(?:[^\[\]]|\[[^\]]*\])*\]|\\[A-Za-z]|\\[^A-Za-z\s]|<[CRL]>|%\d+|\b(?:HP|MP|SP|EXP)\b"),
        // [b] и [url=...] разметка, %s и {name} подстановка
        "godot" => re(&GODOT, r"%%|%[+0-]*\d*(?:\.\d+)?[sdfcxXov]|\{[^{}\n]*\}|\[/?[A-Za-z_][^\[\]\n]*\]|\n"),
        // <b> и <color=#fff> разметка, {0} и {name} подстановка
        "unity" => re(&UNITY, r"\n|</?[A-Za-z#][^<>\n]{0,80}>|\{[^{}\n]{0,40}\}|%\d+"),
        // {Имя} подстановка, за ней бывает выбор формы |plural(one=…,other=…); </> закрывает любой стиль
        "unreal" => re(&UE, r"\n|\{[^{}\n]{0,80}\}(?:\|[a-z]+\([^()\n]*\))?|</?[A-Za-z][^<>\n]{0,160}>|</>|%(?:\d+|\.\d+f|[sdfiu]\b)"),
        "rm2k" => re(&OLD, RM2K),
        // [[ это обычная скобка, остальное в скобках теги
        "kirikiri" => re(&KAG, r#"\[\[|\[(?:"[^"]*"|[^\]"\n])*\]|\n"#),
        _ => re(&TWINE, r"%\d+"),
    }
}

fn token() -> &'static Regex {
    static T: OnceLock<Regex> = OnceLock::new();
    re(&T, r"(\s*)<\s*/?\s*[xXхХ]\s*(\d+)\s*/?\s*>(?:\s*</\s*[xXхХ]\s*\d+\s*>)?(\s*)")
}

/// Подготовленная строка: что отправить и как собрать обратно.
#[derive(Debug, Clone)]
pub struct Masked {
    pub text: String,
    head: String,
    tail: String,
    /// Код и что стояло в оригинале до и после него.
    codes: Vec<(String, Option<char>, Option<char>)>,
}

impl Masked {
    /// Нет букв: переводить нечего.
    pub fn is_empty(&self) -> bool {
        !token().replace_all(&self.text, "").chars().any(char::is_alphabetic)
    }
}

impl Masked {
    /// Слова из словаря прячем так же, как коды: на их место сразу встанет
    /// нужный перевод. Падежи при этом не меняются, зато имя всегда одно.
    pub fn terms(&mut self, glossary: &[(String, String)]) {
        for (a, b) in glossary {
            let a = escape(a.trim());
            if a.is_empty() || !self.text.contains(&a) {
                continue;
            }
            let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() && !is_cjk(c));
            let (mut out, mut pos) = (String::new(), 0);
            while let Some(k) = self.text[pos..].find(&a) {
                let (st, en) = (pos + k, pos + k + a.len());
                let (before, after) = (self.text[..st].chars().last(), self.text[en..].chars().next());
                out.push_str(&self.text[pos..st]);
                // «Ann» внутри «Anna» или внутри метки не трогаем
                let whole = !(word(before) && word(a.chars().next())) && !(word(after) && word(a.chars().last()));
                if whole && !self.text[..st].ends_with("<") {
                    out.push_str(&format!("<x{}/>", self.codes.len()));
                    self.codes.push((b.trim().to_string(), before, after));
                } else {
                    out.push_str(&a);
                }
                pos = en;
            }
            out.push_str(&self.text[pos..]);
            self.text = out;
        }
    }
}

/// Строка без кодов: только то, что читает игрок.
pub fn strip(engine: &str, s: &str) -> String {
    codes(engine).replace_all(s, "").into_owned()
}

pub fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30ff | 0x3400..=0x9fff | 0xff00..=0xffef)
}

/// Реплика RPG Maker разбита на строки по ширине окна. Для перевода нужна
/// целая фраза, а переносы игра расставит заново.
fn join_lines(s: &str) -> String {
    let mut out = String::new();
    for (i, line) in s.split('\n').enumerate() {
        let line = line.trim();
        // Имя на отдельной строке: «【Гарольд】» или «Гарольд:». Приклеить его
        // к реплике значит испортить и имя, и перевод.
        if i == 1 && speaker(&out) {
            out.push('\n');
            out.push_str(line);
            continue;
        }
        if let (Some(a), Some(b)) = (out.chars().last(), line.chars().next()) {
            if !(is_cjk(a) && is_cjk(b)) {
                out.push(' ');
            }
        }
        out.push_str(line);
    }
    out
}

fn speaker(line: &str) -> bool {
    static N: OnceLock<Regex> = OnceLock::new();
    let clean = codes("rpgmaker").replace_all(line, "");
    re(&N, r"^\s*(?:@-?\d+|【[^】]+】|≪[^≫]+≫|《[^》]+》|〈[^〉]+〉|＜[^＞]+＞|\[[^\]]+\]|[^:：.!?。！？]{1,24}[:：])\s*$").is_match(&clean)
}

/// Имя без кодов и скобок. Пусто, если в нём одни коды.
pub fn name(engine: &str, s: &str) -> String {
    let s = strip(engine, s);
    let edge = |c: char| c.is_whitespace() || "【】≪≫《》〈〉＜＞[]:：「」".contains(c);
    s.trim_matches(edge).to_string()
}

/// Кто говорит, если имя записано в самой реплике: `\\n<Имя>` или первой строкой.
pub fn who(engine: &str, s: &str) -> Option<String> {
    static B: OnceLock<Regex> = OnceLock::new();
    if engine == "rpgmaker" {
        if let Some(c) = re(&B, r"(?i)\\n[a-z]?<([^<>\\]+)>").captures(s) {
            return Some(c[1].trim().to_string());
        }
    }
    let s = s.trim_start();
    let s = if engine == "wolf" && s.starts_with('@') { s.split_once('\n')?.1 } else { s };
    let (first, rest) = s.split_once('\n')?;
    if rest.trim().is_empty() || !speaker(first) {
        return None;
    }
    Some(name(if engine == "wolf" { "wolf" } else { "rpgmaker" }, first)).filter(|n| n.chars().any(char::is_alphabetic) && n.chars().count() < 40)
}

/// Подсказка чтения над иероглифами `\r[слово,чтение]` в переводе не нужна.
fn ruby(s: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"\\r\[([^,\[\]]*),[^\[\]]*\]").replace_all(s, "$1").into_owned()
}

pub fn mask(engine: &str, src: &str) -> Masked {
    let (joined, clean);
    let src = if engine == "wolf" {
        clean = ruby(src);
        &clean
    } else {
        src
    };
    let s = if matches!(engine, "rpgmaker" | "rgss" | "wolf" | "rm2k") && src.contains('\n') {
        joined = join_lines(src);
        &joined
    } else {
        src
    };
    let rx = codes(engine);
    // Коды и пробелы по краям переводчики теряют чаще всего: туда их не отдаём.
    let (mut a, mut b) = (0, s.len());
    let spans: Vec<_> = rx.find_iter(s).map(|m| (m.start(), m.end())).collect();
    let skip_ws = |i: usize| i + s[i..].len() - s[i..].trim_start().len();
    a = skip_ws(a);
    for &(x, y) in &spans {
        if x != a {
            break;
        }
        a = skip_ws(y);
    }
    if a < b {
        b = a + s[a..].trim_end().len();
        for &(x, y) in spans.iter().rev() {
            if y != b || x < a {
                break;
            }
            b = a + s[a..x].trim_end().len();
        }
    }
    let b = b.max(a);
    let body = &s[a..b];
    let mut list = vec![];
    let mut text = String::new();
    let mut pos = 0;
    let found: Vec<_> = rx.find_iter(body).collect();
    let mut i = 0;
    while i < found.len() {
        let (st, mut en) = (found[i].start(), found[i].end());
        // Коды подряд отдаём одной меткой: меньше шансов, что их перепутают.
        while i + 1 < found.len() && found[i + 1].start() == en {
            i += 1;
            en = found[i].end();
        }
        text.push_str(&escape(&body[pos..st]));
        text.push_str(&format!("<x{}/>", list.len()));
        let before = body[..st].chars().last();
        let after = body[en..].chars().next();
        list.push((body[st..en].to_string(), before, after));
        pos = en;
        i += 1;
    }
    text.push_str(&escape(&body[pos..]));
    Masked { text, head: s[..a].into(), tail: s[b..].into(), codes: list }
}

/// Собрать перевод обратно. `None`: переводчик потерял или размножил код.
pub fn unmask(m: &Masked, translated: &str) -> Option<String> {
    let mut seen = vec![0usize; m.codes.len()];
    let mut bad = false;
    let translated = unescape(translated);
    let out = token().replace_all(&translated, |c: &Captures| {
        let i: usize = c[2].parse().unwrap_or(usize::MAX);
        let Some((code, before, after)) = m.codes.get(i) else {
            bad = true;
            return String::new();
        };
        seen[i] += 1;
        // Пробелы вокруг метки берём из оригинала: переводчик их двигает.
        // В японском пробелов нет, а в переводе между словами они нужны.
        let glue = |orig: Option<char>, got: &str| {
            let space = code != "\n" && orig.is_some_and(|c| c.is_whitespace() || (is_cjk(c) && !got.is_empty()));
            if space { " " } else { "" }
        };
        format!("{}{}{}", glue(*before, &c[1]), code, glue(*after, &c[3]))
    });
    if bad || seen.iter().any(|&n| n != 1) {
        return None;
    }
    Some(format!("{}{}{}", m.head, out.trim(), m.tail))
}

/// Те же коды в тех же количествах. Порядок может меняться: так требует грамматика.
pub fn same_codes(engine: &str, a: &str, b: &str) -> bool {
    let (a, b) = if engine == "wolf" { (ruby(a), ruby(b)) } else { (a.into(), b.into()) };
    let list = |s: &str| {
        let mut v: Vec<String> = codes(engine)
            .find_iter(s)
            .map(|m| m.as_str().to_string())
            .filter(|c| !c.ends_with('\n'))
            // HP прячем только от переводчика, человек волен написать «ОЗ»
            .filter(|c| !c.bytes().all(|b| b.is_ascii_uppercase()))
            .collect();
        v.sort();
        v
    };
    list(&a) == list(&b)
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn unescape(s: &str) -> String {
    static E: OnceLock<Regex> = OnceLock::new();
    re(&E, r"&(#x?[0-9A-Fa-f]+|[A-Za-z]+);")
        .replace_all(s, |c: &Captures| {
            let n = &c[1];
            let ch = match n {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some('\u{a0}'),
                "hellip" => Some('…'),
                "mdash" => Some('—'),
                "ndash" => Some('–'),
                _ => n
                    .strip_prefix("#x")
                    .or(n.strip_prefix("#X"))
                    .and_then(|h| u32::from_str_radix(h, 16).ok())
                    .or_else(|| n.strip_prefix('#').and_then(|d| d.parse().ok()))
                    .and_then(char::from_u32),
            };
            ch.map(String::from).unwrap_or_else(|| c[0].to_string())
        })
        .into_owned()
}

/// Строка уже на языке перевода или вообще без букв: ловить её незачем.
pub fn worth_translating(target: &str, s: &str) -> bool {
    let letters: Vec<char> = s.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.is_empty() || (letters.len() < 2 && !letters.iter().any(|c| is_cjk(*c))) {
        return false;
    }
    if matches!(target, "ru" | "uk") {
        let cyr = letters.iter().filter(|c| matches!(**c as u32, 0x400..=0x52f)).count();
        return cyr * 2 < letters.len();
    }
    true
}

/// Обычное слово: «Sleep», «SLEEP». Не «maxHp» и не «quest_1».
pub fn looks_like_word(s: &str) -> bool {
    let s = s.trim().trim_end_matches(['!', '?', '.', ':', '…']);
    s.chars().count() > 2 && s.chars().all(char::is_alphabetic) && s.starts_with(char::is_uppercase) && (s.chars().skip(1).all(char::is_lowercase) || s.chars().all(char::is_uppercase))
}

/// Общий вид строки: пробелы одинаковые, числа и их места одинаковы.
/// «Day 5» из файлов и «Day %1» с экрана это одна надпись.
pub fn fold(engine: &str, s: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    static G: OnceLock<Regex> = OnceLock::new();
    static T: OnceLock<Regex> = OnceLock::new();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let rx = match engine {
        // Числа внутри тегов и подстановок к тексту не относятся
        "renpy" => re(&R, r"\{\d+\}|\{[^{}]*\}|\[[^\[\]]*\]|\d+(?:[.,:]\d+)*"),
        "godot" => re(&G, r"%[+0-]*\d*(?:\.\d+)?[sdfcxXov]|\{[^{}]*\}|\[[^\[\]]*\]|\d+(?:[.,:]\d+)*"),
        // В кодах RPG Maker число меняет смысл: \C[2]
        "rpgmaker" | "rgss" | "wolf" | "rm2k" if s.contains('\\') => return s,
        _ => re(&T, r"%\d+|\d+"),
    };
    rx.replace_all(&s, |c: &Captures| {
        let x = &c[0];
        let keep = x.starts_with('[') || (engine == "renpy" && x.starts_with('{') && !x[1..].starts_with(|c: char| c.is_ascii_digit()));
        if keep { x.to_string() } else { "#".into() }
    })
    .into_owned()
}

/// Путь к файлу, адрес или ключ вида `quest_flag_1`.
pub fn looks_like_code(s: &str) -> bool {
    // Жалоба Ren'Py на картинку: внутри имя файла. Дату сохранения он собирает сам
    if s.starts_with("Couldn't find file") || s.starts_with("{#file_time}") {
        return true;
    }
    static F: OnceLock<Regex> = OnceLock::new();
    re(&F, r"(?i)^(\S*\.(png|jpe?g|webp|gif|bmp|ogg|mp3|wav|opus|m4a|mp4|webm|ogv|mkv|ttf|otf|midi?|wma|avi|mps|dat|ini|wolf|ks|tjs|json|js|css|html?|rpyc?|txt)|\S+://\S*|#[0-9a-f]{3,8}|[a-z0-9]+(_[a-z0-9]+)+|[\w./\\-]*[/\\][\w./\\-]*)$")
        .is_match(s.trim())
}
