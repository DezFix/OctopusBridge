//! Игры со своим переключателем языка: рядом с данными лежат словари вида
//! `Translate-en-US.json`, и плагин подменяет реплики ещё до показа. Переводить
//! надо то, что игра покажет, а не то, что записано в картах.

use crate::files;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

macro_rules! rx {
    ($e:expr) => {{
        static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        R.get_or_init(|| regex::Regex::new($e).unwrap())
    }};
}

#[derive(Default)]
pub struct Lang {
    dict: HashMap<String, String>,
    /// Порядок файла: в нём обычно идёт сюжет.
    order: Vec<String>,
    used: HashSet<String>,
    /// Все файлы языков, и выбранный, и лишние: обычным данным они не чета.
    pub files: HashSet<PathBuf>,
}

/// («Translate», «en», «en-us») для `Translate-en-US`.
fn code(stem: &str) -> Option<(String, String, String)> {
    let c = rx!(r"(?i)^(.*?)(?:^|[-_.])((ja|jp|jpn|japanese|en|eng|english|zh|cn|tw|chs|cht|chinese|ko|kr|korean|ru|de|fr|es|pt|it)(?:[-_][a-z]{2,4})?)$").captures(stem)?;
    Some((c[1].to_lowercase(), c[3].to_lowercase(), c[2].to_lowercase().replace('_', "-")))
}

/// Язык, который есть в самой игре.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Own {
    pub code: String,
    /// Двухбуквенный код, чтобы сравнивать с языком перевода. Пустой, если непонятен.
    pub short: String,
    pub name: String,
    /// Его сейчас показывает игра.
    pub now: bool,
}

/// («en», «Английский») для `en`, `en-us`, `english`, `eng`.
pub fn known(code: &str) -> Option<(&'static str, String)> {
    let c = code.to_lowercase().replace('_', "-");
    let head = c.split('-').next().unwrap_or(&c);
    const T: &[(&str, &str, &[&str])] = &[
        ("en", "Английский", &["eng", "english"]), ("ru", "Русский", &["rus", "russian"]), ("ja", "Японский", &["jp", "jpn", "japanese"]),
        ("zh", "Китайский", &["cn", "tw", "chs", "cht", "sc", "tc", "chinese", "schinese", "tchinese"]), ("ko", "Корейский", &["kr", "kor", "korean"]),
        ("de", "Немецкий", &["german", "deutsch"]), ("fr", "Французский", &["french", "francais"]), ("es", "Испанский", &["spanish", "espanol", "latam"]),
        ("pt", "Португальский", &["portuguese", "brazilian", "ptbr"]), ("it", "Итальянский", &["italian", "italiano"]), ("pl", "Польский", &["polish"]),
        ("uk", "Украинский", &["ua", "ukrainian"]), ("tr", "Турецкий", &["turkish"]), ("vi", "Вьетнамский", &["vietnamese"]), ("id", "Индонезийский", &["indonesian"]),
        ("ar", "Арабский", &["arabic"]), ("hi", "Хинди", &["hindi"]), ("sv", "Шведский", &["swedish"]), ("nl", "Нидерландский", &["dutch"]),
        ("cs", "Чешский", &["czech"]), ("hu", "Венгерский", &["hungarian"]), ("th", "Тайский", &["thai"]),
    ];
    let (short, name, _) = T.iter().find(|(s, _, more)| *s == head || more.contains(&head))?;
    let kind = match c.as_str() {
        "zh-cn" | "cn" | "chs" | "sc" | "schinese" | "zh-hans" => ", упрощённый",
        "zh-tw" | "tw" | "cht" | "tc" | "tchinese" | "zh-hant" | "zh-hk" => ", традиционный",
        "pt-br" | "ptbr" => ", бразильский",
        _ => "",
    };
    Some((short, format!("{name}{kind}")))
}

/// С какого языка переводить, пока человек не выбрал сам: готовый перевод автора,
/// потом английский (его машина переводит лучше всего), потом тот, что в игре.
pub fn pick(list: &[Own], target: &str) -> Option<String> {
    let at = |s: &str| list.iter().find(|o| o.short == s);
    at(target).or_else(|| at("en")).or_else(|| list.iter().find(|o| o.now)).or(list.first()).map(|o| o.code.clone())
}

type Sets = BTreeMap<(PathBuf, String), Vec<(String, String, PathBuf)>>;

pub fn list(base: &Path) -> Vec<Own> {
    let chosen = chosen(base);
    let mut out: Vec<Own> = vec![];
    for (short, full, _) in sets(base).into_values().flatten() {
        if out.iter().all(|o| o.code != full) {
            let (s, name) = known(&full).unwrap_or(("", full.clone()));
            out.push(Own { now: chosen.contains(&full) || chosen.contains(&short), code: full, short: s.into(), name });
        }
    }
    out
}

/// Чем подменить файл языка при загрузке: игра просит любой, получает выбранный.
pub fn swap(base: &Path, from: &str) -> BTreeMap<String, String> {
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut out = BTreeMap::new();
    for list in sets(base).into_values() {
        if let Some((.., best)) = list.iter().find(|x| x.1 == from) {
            list.iter().for_each(|x| {
                out.insert(name(&x.2).to_lowercase(), name(best));
            });
        }
    }
    out
}

/// Наборы файлов, которые отличаются только языком.
fn sets(base: &Path) -> Sets {
    let mut all = Sets::new();
    for p in files::walk(&base.join("data")) {
        if files::ext(&p) != "json" {
            continue;
        }
        if let Some((name, short, full)) = code(&p.file_stem().unwrap_or_default().to_string_lossy()) {
            all.entry((p.parent().unwrap_or(base).into(), name)).or_default().push((short, full, p));
        }
    }
    all.retain(|_, l| l.len() > 1);
    all
}

impl Lang {
    pub fn load(base: &Path, from: Option<&str>) -> Self {
        let chosen = chosen(base);
        let mut l = Lang::default();
        for list in sets(base).into_values() {
            let best = list
                .iter()
                .find(|x| from == Some(x.1.as_str()))
                .or_else(|| list.iter().find(|(s, f, _)| chosen.contains(f) || chosen.contains(s)))
                .or_else(|| list.iter().find(|(s, ..)| s.starts_with("en")))
                .unwrap_or(&list[0]);
            if let Some(v) = files::read_text(&best.2).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
                l.collect("", &v);
            }
            l.files.extend(list.into_iter().map(|x| x.2));
        }
        l
    }

    fn collect(&mut self, key: &str, v: &Value) {
        match v {
            Value::String(s) => {
                if self.dict.insert(key.into(), s.clone()).is_none() {
                    self.order.push(key.into());
                }
            }
            Value::Object(o) => o.iter().for_each(|(k, v)| self.collect(k, v)),
            Value::Array(a) => a.iter().enumerate().for_each(|(i, v)| self.collect(&format!("{key}#{i}"), v)),
            _ => {}
        }
    }

    fn exact(&mut self, s: &str) -> Option<String> {
        for k in [s.to_string(), s.replace(['\r', '\n'], "").trim().to_string(), format!("<namePop:{s}>")] {
            if let Some(v) = self.dict.get(&k) {
                let v = v.clone();
                self.used.insert(k);
                return Some(v.strip_prefix("<namePop:").and_then(|x| x.strip_suffix('>')).map(|x| x.trim_end().to_string()).unwrap_or(v));
            }
        }
        None
    }

    /// Что игра покажет вместо этой строки.
    pub fn shown(&mut self, s: &str) -> Option<String> {
        if self.dict.is_empty() || s.trim().is_empty() {
            return None;
        }
        if let Some(v) = self.exact(s) {
            return Some(v);
        }
        // Коды в начале строки такие плагины отрывают и возвращают обратно
        let head = rx!(r"^(?:(?:\\[A-Za-z]+(?:\[[^\]]+\])?|\\[{}$.|!><^])\s*)+").find(s)?.end();
        let v = self.exact(&s[head..])?;
        Some(if v.contains(&s[..head]) { v } else { format!("{}{v}", &s[..head]) })
    }

    /// Заготовка, с которой делали словари: те же ключи, но игра её не показывает.
    pub fn draft(&self, v: &Value) -> bool {
        let Some(o) = v.as_object() else { return false };
        !self.dict.is_empty() && self.dict.keys().filter(|k| o.contains_key(*k)).count() * 2 > self.dict.len()
    }

    /// Строки словаря, которых не нашлось ни в картах, ни в меню.
    pub fn rest(&self) -> impl Iterator<Item = &str> {
        self.order.iter().filter(|k| !self.used.contains(*k)).map(|k| self.dict[k].as_str())
    }
}

/// Значения из настроек самой игры: среди них выбранный человеком язык.
fn chosen(base: &Path) -> HashSet<String> {
    let save = base.join("save");
    let mv = || {
        let t = files::read_text(&save.join("config.rpgsave")).ok()?;
        serde_json::from_str(&lz_base64(t.trim())?).ok()
    };
    let mz = || {
        // MZ пишет сжатые байты как текст: каждый байт отдельным знаком
        let t = files::read_text(&save.join("config.rmmzsave")).ok()?;
        let bytes: Vec<u8> = t.chars().map(|c| c as u32 as u8).collect();
        serde_json::from_reader(flate2::read::ZlibDecoder::new(&bytes[..])).ok()
    };
    let v: Value = mv().or_else(mz).unwrap_or_default();
    v.as_object().into_iter().flatten().filter_map(|(_, v)| v.as_str()).map(|s| s.to_lowercase().replace('_', "-")).collect()
}

/// `LZString.decompressFromBase64`: так MV хранит сохранения и настройки.
pub fn lz_base64(s: &str) -> Option<String> {
    const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bits: Vec<bool> = s
        .bytes()
        .take_while(|b| *b != b'=')
        .map(|b| ABC.iter().position(|a| *a == b))
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .flat_map(|v| (0..6).rev().map(move |i| v >> i & 1 == 1))
        .collect();
    let mut pos = 0;
    let mut read = |n: u32| -> Option<u32> {
        let mut r = 0;
        for i in 0..n {
            r |= (*bits.get(pos)? as u32) << i;
            pos += 1;
        }
        Some(r)
    };
    let mut dict: Vec<Vec<u16>> = vec![vec![]; 3];
    let first = match read(2)? {
        0 => read(8)?,
        1 => read(16)?,
        _ => return Some(String::new()),
    };
    let mut w = vec![first as u16];
    dict.push(w.clone());
    let mut out = w.clone();
    let (mut size, mut left) = (3u32, 4u32);
    loop {
        let mut c = read(size)? as usize;
        if c == 2 {
            return Some(String::from_utf16_lossy(&out));
        }
        if c < 2 {
            let ch = read(if c == 0 { 8 } else { 16 })?;
            dict.push(vec![ch as u16]);
            c = dict.len() - 1;
            left -= 1;
            if left == 0 {
                left = 1 << size;
                size += 1;
            }
        }
        let entry = match dict.get(c) {
            Some(e) => e.clone(),
            None if c == dict.len() => [&w[..], &w[..1]].concat(),
            None => return None,
        };
        out.extend(&entry);
        w.push(entry[0]);
        dict.push(w);
        w = entry;
        left -= 1;
        if left == 0 {
            left = 1 << size;
            size += 1;
        }
    }
}
