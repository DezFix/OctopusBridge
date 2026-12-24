//! Языки, которые автор хранит по-своему: папка или файл на каждый язык,
//! таблица с колонками, JSON с ключами `en`, `ja`. Движок о них не знает, поэтому
//! сводим одинаковые строки разных языков вместе сами.

use crate::lang::known;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Одна строка игры на разных языках.
type Row = BTreeMap<String, String>;

#[derive(Default)]
pub struct Tongues {
    rows: Vec<(String, Row)>,
    /// Файлы, разобранные целиком: искать в них текст ещё раз не нужно.
    pub whole: HashSet<String>,
    /// Заготовки автора: тот же файл без языка. Игра их обычно не показывает.
    pub drafts: HashSet<String>,
    /// JSON, из которых языки уже вынуты: остаток разбирают как обычно.
    pub rest: HashMap<String, Value>,
}

/// Язык, если слово целиком его называет: `en`, `pt-BR`, `zh_Hans`, `english`.
fn tongue(s: &str) -> Option<String> {
    let c = s.trim().to_lowercase().replace('_', "-");
    let mut it = c.split('-');
    let (head, tail) = (it.next()?, it.next());
    let region = |t: &str| (2..=4).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphabetic());
    if it.next().is_some() || tail.is_some_and(|t| !region(t)) {
        return None;
    }
    let (short, _) = known(&c)?;
    Some(match (short, tail) {
        ("zh", _) if matches!(c.as_str(), "zh-tw" | "tw" | "cht" | "tc" | "tchinese" | "zh-hant" | "zh-hk") => "zh-tw".into(),
        ("zh", _) => "zh".into(),
        // Бразильский и европейский португальский автор иногда вкладывает оба
        ("pt" | "es", Some(t)) => format!("{short}-{t}"),
        _ if head == "ptbr" => "pt-br".into(),
        _ => short.into(),
    })
}

/// («dialog», «en») для `dialog_en`, («», «en») для `en`.
fn tailed(s: &str) -> Option<(String, String)> {
    if let Some(t) = tongue(s) {
        return Some((String::new(), t));
    }
    s.char_indices().filter(|(_, c)| matches!(c, '_' | '-' | '.' | ' ')).find_map(|(i, _)| Some((s[..i].to_lowercase(), tongue(&s[i + 1..])?)))
}

/// Путь без языка и сам язык: `tl/en/a.json` и `tl/ja/a.json` дают один путь.
fn place(path: &str) -> Option<(String, String)> {
    let (dir, file) = path.rsplit_once('/').unwrap_or(("", path));
    let (stem, ext) = file.rsplit_once('.')?;
    if let Some((head, t)) = tailed(stem) {
        return Some((format!("{dir}/{head}*.{ext}"), t));
    }
    let mut parts: Vec<&str> = dir.split('/').collect();
    let i = parts.iter().rposition(|p| tongue(p).is_some())?;
    let t = tongue(parts[i])?;
    parts[i] = "*";
    Some((format!("{}/{file}", parts.join("/")), t))
}

fn ext(p: &str) -> &str {
    p.rsplit('.').next().unwrap_or("")
}

fn flat(v: &Value, key: &str, out: &mut Vec<(String, String)>) {
    match v {
        Value::String(s) => out.push((key.into(), s.clone())),
        Value::Array(a) => a.iter().enumerate().for_each(|(i, v)| flat(v, &format!("{key}/{i}"), out)),
        Value::Object(o) => o.iter().for_each(|(k, v)| flat(v, &format!("{key}/{k}"), out)),
        _ => {}
    }
}

/// Таблица с переносами строк внутри кавычек.
pub fn table(t: &str, sep: char) -> Vec<Vec<String>> {
    let (mut out, mut row, mut cell, mut quoted) = (vec![], vec![], String::new(), false);
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                it.next();
                cell.push('"');
            }
            '"' if quoted || cell.is_empty() => quoted = !quoted,
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                out.push(std::mem::take(&mut row));
            }
            c if c == sep && !quoted => row.push(std::mem::take(&mut cell)),
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        out.push(row);
    }
    out
}

fn separator(path: &str, t: &str) -> char {
    let head = t.lines().next().unwrap_or("");
    if ext(path) == "tsv" || head.contains('\t') {
        '\t'
    } else if head.matches(';').count() > head.matches(',').count() {
        ';'
    } else {
        ','
    }
}

/// Строки файла с ключами, по которым их можно найти в файле другого языка.
fn keyed(path: &str, t: &str) -> Option<Vec<(String, String)>> {
    let mut out = vec![];
    match ext(path) {
        "json" => flat(&serde_json::from_str(t).ok()?, "", &mut out),
        "csv" | "tsv" => {
            for r in table(t, separator(path, t)) {
                let Some((k, cells)) = r.split_first() else { continue };
                cells.iter().enumerate().for_each(|(i, c)| out.push((format!("{k}/{i}"), c.clone())));
            }
        }
        _ => return None,
    }
    Some(out)
}

impl Tongues {
    /// `files`: путь и содержимое `json`, `csv` и `tsv`.
    pub fn find(files: &[(String, String)]) -> Self {
        let mut out = Tongues::default();
        let mut groups: BTreeMap<String, Vec<(String, usize)>> = BTreeMap::new();
        for (i, (p, _)) in files.iter().enumerate() {
            if let Some((k, t)) = place(p) {
                groups.entry(k).or_default().push((t, i));
            }
        }
        // Файл есть только на одном языке, но рядом такая же папка с другими
        let roots: HashSet<String> = groups.iter().filter(|(_, l)| l.iter().any(|x| x.0 != l[0].0)).filter_map(|(k, _)| Some(k.split_once("/*/")?.0.to_string())).collect();
        groups.retain(|k, l| l.iter().any(|x| x.0 != l[0].0) || k.split_once("/*/").is_some_and(|x| roots.contains(x.0)));
        let mut tails = HashSet::new();
        for (k, list) in &groups {
            let mut rows: BTreeMap<String, Row> = BTreeMap::new();
            let mut order = vec![];
            for (t, i) in list {
                let Some(got) = keyed(&files[*i].0, &files[*i].1) else { continue };
                out.whole.insert(files[*i].0.clone());
                for (key, s) in got {
                    let row = rows.entry(key.clone()).or_insert_with(|| {
                        order.push(key);
                        Row::new()
                    });
                    row.entry(t.clone()).or_insert(s);
                }
            }
            let name = k.split_once("/*/").map_or(k.as_str(), |x| x.1).to_string();
            out.rows.extend(order.into_iter().filter_map(|key| Some((name.clone(), rows.remove(&key)?))));
            if name.contains('/') {
                tails.insert(name);
            }
        }
        for (p, t) in files.iter().filter(|(p, _)| !out.whole.contains(p)).collect::<Vec<_>>() {
            if p.match_indices('/').any(|(i, _)| tails.contains(&p[i + 1..])) {
                out.drafts.insert(p.clone());
            }
            if ext(p) == "json" {
                let Ok(mut v) = serde_json::from_str::<Value>(t) else { continue };
                let was = out.rows.len();
                out.inside(&mut v, p);
                if out.rows.len() > was {
                    out.rest.insert(p.clone(), v);
                }
            } else if out.columns(p, t) {
                out.whole.insert(p.clone());
            }
        }
        out
    }

    /// Таблица, где у каждого языка своя колонка: `id,en,ja` или `name_en,name_ja`.
    fn columns(&mut self, p: &str, t: &str) -> bool {
        let list = table(t.trim_start_matches('\u{feff}'), separator(p, t));
        let Some(head) = list.first() else { return false };
        let mut groups: BTreeMap<String, Vec<(usize, String)>> = BTreeMap::new();
        for (i, h) in head.iter().enumerate() {
            // Колонка `id` это номер строки, а не индонезийский
            if i == 0 && h.eq_ignore_ascii_case("id") {
                continue;
            }
            if let Some((name, t)) = tailed(h.trim()) {
                groups.entry(name).or_default().push((i, t));
            }
        }
        groups.retain(|_, l| l.len() > 1 && l.iter().any(|x| x.1 != l[0].1));
        for r in &list[1..] {
            for g in groups.values() {
                let mut row = Row::new();
                g.iter().filter_map(|(i, t)| Some((t, r.get(*i)?))).for_each(|(t, s)| {
                    row.entry(t.clone()).or_insert(s.clone());
                });
                self.rows.push((p.into(), row));
            }
        }
        !groups.is_empty()
    }

    /// Языки внутри одного JSON: `{"en": …, "ja": …}` на любой глубине.
    fn inside(&mut self, v: &mut Value, p: &str) {
        match v {
            Value::Array(a) => a.iter_mut().for_each(|v| self.inside(v, p)),
            Value::Object(o) => {
                let ours: Vec<(String, String)> = o.iter().filter(|(_, v)| v.is_string() || v.is_object() || v.is_array()).filter_map(|(k, _)| Some((k.clone(), tongue(k)?))).collect();
                // «id» и «it» вместе с другими полями это не языки
                let real = ours.iter().filter(|x| !matches!(x.0.as_str(), "id" | "it")).map(|x| &x.1).collect::<HashSet<_>>().len();
                if real > 1 {
                    let mut rows: BTreeMap<String, Row> = BTreeMap::new();
                    let mut order = vec![];
                    for (k, t) in ours {
                        let mut got = vec![];
                        flat(&o[&k], "", &mut got);
                        o.remove(&k);
                        for (key, s) in got {
                            let row = rows.entry(key.clone()).or_insert_with(|| {
                                order.push(key);
                                Row::new()
                            });
                            row.entry(t.clone()).or_insert(s);
                        }
                    }
                    self.rows.extend(order.into_iter().filter_map(|k| Some((p.to_string(), rows.remove(&k)?))));
                }
                o.values_mut().for_each(|v| self.inside(v, p));
            }
            _ => {}
        }
    }

    pub fn codes(&self) -> Vec<String> {
        let mut n: BTreeMap<&str, usize> = BTreeMap::new();
        self.rows.iter().flat_map(|r| r.1.iter()).filter(|(_, s)| s.chars().any(char::is_alphabetic)).for_each(|(t, _)| *n.entry(t).or_default() += 1);
        // Пара случайных совпадений в именах файлов ещё не язык игры
        let most = n.values().copied().max().unwrap_or(0);
        n.into_iter().filter(|(_, k)| k * 20 >= most).map(|(t, _)| t.to_string()).collect()
    }

    /// Место и строка на выбранном языке.
    pub fn texts<'a>(&'a self, from: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
        self.rows.iter().filter_map(move |(p, r)| Some((p.as_str(), r.get(from)?.as_str())))
    }

    /// Строка на языке `now`, на котором включена игра, и она же на выбранном.
    pub fn same(&self, now: &str, from: &str) -> BTreeMap<&str, &str> {
        let own: HashSet<&str> = self.texts(from).map(|x| x.1).collect();
        let mut out = BTreeMap::new();
        for (_, r) in self.rows.iter().filter(|_| now != from) {
            if let (Some(s), Some(to)) = (r.get(now), r.get(from).filter(|s| !s.trim().is_empty())) {
                if !own.contains(s.as_str()) && s.chars().any(char::is_alphabetic) {
                    out.entry(s.as_str()).or_insert(to.as_str());
                }
            }
        }
        out
    }

    /// На каком языке игра показала эти строки. Короткому слову одному не верим:
    /// «Menu» пишется одинаково на половине языков.
    pub fn heard(&self, list: &[String]) -> Option<String> {
        let mut at: HashMap<&str, HashSet<&str>> = list.iter().map(|s| (s.trim(), HashSet::new())).collect();
        for (t, s) in self.rows.iter().flat_map(|r| &r.1) {
            if let Some(x) = at.get_mut(s.trim()) {
                x.insert(t);
            }
        }
        let mut score: BTreeMap<&str, usize> = BTreeMap::new();
        for (s, l) in at.iter().filter(|x| x.1.len() == 1) {
            let sure = s.contains(' ') || s.chars().any(crate::mask::is_cjk);
            l.iter().for_each(|t| *score.entry(t).or_default() += if sure { 2 } else { 1 });
        }
        score.into_iter().filter(|x| x.1 > 1).max_by_key(|x| x.1).map(|x| x.0.to_string())
    }
}

/// Код из `known` и этих файлов может быть записан по-разному: `en_US` и `en`.
pub fn plain(code: &str) -> String {
    tongue(code).unwrap_or_else(|| code.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(l: &[(&str, &str)]) -> Tongues {
        Tongues::find(&l.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>())
    }
    fn texts<'a>(t: &'a Tongues, c: &'a str) -> Vec<&'a str> {
        t.texts(c).map(|x| x.1).collect()
    }

    #[test]
    fn folders() {
        let t = find(&[
            ("json/tl/en/talk/a.json", r#"{"1":{"text":"Hello"},"2":{"text":"Bye"}}"#),
            ("json/tl/pt-br/talk/a.json", r#"{"2":{"text":"Tchau"},"1":{"text":"Oi"}}"#),
            ("json/tl/zh-tw/talk/a.json", r#"{"1":{"text":"你好"}}"#),
            ("json/tl/en/only.json", r#"{"x":"New line"}"#),
            ("json/master/talk/a.json", r#"{"1":{"text":"Hello draft"}}"#),
            ("json/other.json", r#"{"x":"Free text"}"#),
        ]);
        assert_eq!(t.codes(), ["en", "pt-br", "zh-tw"]);
        assert_eq!(texts(&t, "en"), ["New line", "Hello", "Bye"]);
        assert_eq!(t.same("pt-br", "en"), BTreeMap::from([("Oi", "Hello"), ("Tchau", "Bye")]));
        assert!(t.same("en", "en").is_empty());
        let heard = |s: &str| t.heard(&[s.to_string()]);
        assert_eq!((heard("你好").as_deref(), heard("Oi"), heard("nothing at all")), (Some("zh-tw"), None, None));
        assert_eq!(t.heard(&["Oi".into(), "Tchau".into()]).as_deref(), Some("pt-br"));
        assert!(t.drafts.contains("json/master/talk/a.json") && t.drafts.len() == 1);
        assert!(t.whole.contains("json/tl/en/only.json") && !t.whole.contains("json/other.json"));
    }

    #[test]
    fn files_and_tables() {
        let t = find(&[("text_en.json", r#"{"a":["One","Two"]}"#), ("text_ru.json", r#"{"a":["Раз","Два"]}"#), ("loc.csv", "id,English,Japanese\nk1,\"Yes, sir\",はい\nk2,No,いいえ\n"), ("item.csv", "id;name_en;name_de;cost\n1;Sword;Schwert;5\n")]);
        assert_eq!(t.codes(), ["de", "en", "ja", "ru"]);
        let mut got = texts(&t, "en");
        got.sort();
        assert_eq!(got, ["No", "One", "Sword", "Two", "Yes, sir"]);
        assert_eq!((t.same("ja", "en")["はい"], t.same("en", "ru")["One"]), ("Yes, sir", "Раз"));
    }

    #[test]
    fn inside_json() {
        let t = find(&[("ui.json", r#"{"title":{"en":"Start","fr":"Commencer"},"note":"Plain words"}"#), ("all.json", r#"{"en":{"a":"Go"},"ko":{"a":"가자"}}"#)]);
        assert_eq!(t.codes(), ["en", "fr", "ko"]);
        assert_eq!(t.rest["ui.json"]["note"], "Plain words");
        assert!(t.rest["ui.json"]["title"].as_object().unwrap().is_empty());
    }

    #[test]
    fn not_languages() {
        let t = find(&[("a.json", r#"{"id":"hero","it":"thing","name":"Bob"}"#), ("map_01.json", r#"{"x":"A b"}"#), ("map_02.json", r#"{"x":"C d"}"#), ("t.csv", "id,name,cost\n1,Sword,5\n"), ("no-go.json", "[]"), ("en/a.json", r#"{"x":"Alone"}"#)]);
        assert!(t.codes().is_empty() && t.whole.is_empty() && t.rest.is_empty() && t.drafts.is_empty());
        assert_eq!((tongue("en_US").as_deref(), tongue("zh_CN").as_deref(), tongue("item"), tongue("en-old-2")), (Some("en"), Some("zh"), None, None));
    }
}
