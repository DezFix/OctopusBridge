//! Имена и названия, которые стоит переводить одинаково. Ищем в самом тексте игры:
//! кто говорит, как названы предметы, какие слова с большой буквы повторяются.

use crate::mask;
use crate::project::{Project, Status};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Term {
    pub word: String,
    /// В скольких строках встречается.
    pub n: usize,
    /// Откуда слово: `who` говорящий, `name` название из файлов игры, `text` из реплик.
    pub kind: &'static str,
    /// Как его уже перевели, если это отдельная строка.
    pub tr: String,
}

/// Места, где движок хранит названия, а не речь.
const NAMED: [&str; 11] = ["Персонажи", "Герои", "Имя", "Предметы", "Оружие", "Броня", "Навыки", "Враги", "Классы", "Состояния", "Название карты"];
/// Слова, которые в английском пишут с большой буквы и без имени.
const COMMON: &str = " i i'm i'll i've i'd ok okay mr mrs ms miss sir lord lady mom dad mother father god monday tuesday wednesday thursday friday saturday sunday january february march april may june july august september october november december english japanese hp mp sp tp exp ";
const LIMIT: usize = 500;

/// Слово внутри текста целиком, а не куском другого.
fn hits(texts: &[(String, HashSet<String>)], word: &str) -> usize {
    let one = word.chars().all(|c| c.is_alphanumeric() && !mask::is_cjk(c));
    texts.iter().filter(|(t, w)| if one { w.contains(word) } else { t.contains(word) }).count()
}

fn split(t: &str) -> impl Iterator<Item = &str> {
    t.split(|c: char| !c.is_alphanumeric() && c != '\'').map(|w| w.trim_matches('\'')).map(|w| w.strip_suffix("'s").unwrap_or(w)).filter(|w| !w.is_empty())
}

pub fn find(p: &Project) -> Vec<Term> {
    let lines: Vec<_> = p.entries.iter().filter(|e| e.status != Status::Skip).collect();
    let texts: Vec<(String, HashSet<String>)> = lines.iter().map(|e| {
        let t = mask::strip(&p.engine, &e.src);
        let w = split(&t).map(String::from).collect();
        (t, w)
    }).collect();
    let mut seen: HashMap<String, &'static str> = HashMap::new();
    let mut order: Vec<String> = vec![];
    let mut add = |w: &str, kind: &'static str| {
        let w = w.trim();
        let n = w.chars().count();
        let east = w.chars().any(mask::is_cjk);
        if n < 2 || n > 40 || !w.chars().any(char::is_alphabetic) || w.contains('\n') || !east && n < 3 || mask::looks_like_code(w) || crate::words::find("ru", w).is_some() {
            return;
        }
        if !seen.contains_key(w) {
            seen.insert(w.into(), kind);
            order.push(w.into());
        }
    };
    for e in &lines {
        add(&mask::name(&p.engine, &e.who), "who");
    }
    for (e, t) in lines.iter().zip(&texts) {
        let place = e.place.split(", ").next().unwrap_or_default();
        // Описание предмета лежит там же, где название, но это уже предложение
        if NAMED.contains(&place) && t.0.split_whitespace().count() <= 4 && !t.0.trim_end().ends_with(['.', '!', '?', '。', '！', '？']) {
            add(&t.0, "name");
        }
    }
    // Слово, которое бывает и с маленькой буквы, это не имя
    let small: HashSet<&str> = texts.iter().flat_map(|t| t.1.iter()).filter(|w| w.starts_with(char::is_lowercase)).map(String::as_str).collect();
    let mut count: HashMap<String, usize> = HashMap::new();
    for (t, _) in &texts {
        let mut here = HashSet::new();
        for w in capitals(t, &small).into_iter().chain(katakana(t)) {
            here.insert(w);
        }
        here.into_iter().for_each(|w| *count.entry(w).or_default() += 1);
    }
    let mut often: Vec<_> = count.into_iter().filter(|x| x.1 >= 3).collect();
    often.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    often.truncate(LIMIT);
    often.iter().for_each(|x| add(&x.0, "text"));
    let mut out: Vec<Term> = order.into_iter().map(|w| {
        let tr = p.find(&w).map(|i| &p.entries[i]).filter(|e| e.live()).map(|e| e.tr.clone()).unwrap_or_default();
        Term { n: hits(&texts, &w), kind: seen[&w], tr, word: w }
    }).filter(|t| t.kind == "who" || t.n > 1).collect();
    out.sort_by(|a, b| b.n.cmp(&a.n));
    out.truncate(LIMIT);
    out
}

/// «Quiet Town» и «Harold» внутри предложения. В начале предложения с большой буквы
/// стоит любое слово, поэтому такие не считаем.
fn capitals(t: &str, small: &HashSet<&str>) -> Vec<String> {
    let big = |w: &str| {
        let low = w.to_lowercase();
        let mut c = w.chars();
        c.next().is_some_and(|c| c.is_uppercase()) && c.all(|c| c.is_lowercase() || c == '\'') && w.chars().count() > 2 && !small.contains(low.as_str()) && !COMMON.contains(&format!(" {low} "))
    };
    let mut out = vec![];
    let mut run: Vec<&str> = vec![];
    let mut start = true;
    for raw in t.split_whitespace() {
        let w = raw.trim_matches(|c: char| !c.is_alphanumeric());
        let w = w.strip_suffix("'s").or(w.strip_suffix("’s")).unwrap_or(w);
        if big(w) && !start {
            run.push(w);
        } else if !run.is_empty() {
            out.push(run.join(" "));
            run.clear();
        }
        let end = raw.ends_with(|c: char| !c.is_alphanumeric());
        if end && !run.is_empty() {
            out.push(run.join(" "));
            run.clear();
        }
        start = raw.trim_end_matches(['"', '”', '»', ')', '\'']).ends_with(['.', '!', '?', '…', ':']) || raw.trim_end().ends_with('-');
    }
    if !run.is_empty() {
        out.push(run.join(" "));
    }
    out
}

/// Имена и заимствования в японском пишут катаканой.
fn katakana(t: &str) -> Vec<String> {
    let kata = |c: char| matches!(c as u32, 0x30a1..=0x30fa | 0x30fc);
    t.split(|c| !kata(c)).filter(|w| w.chars().count() >= 3 && w.chars().any(|c| c != 'ー' && c != w.chars().next().unwrap())).map(String::from).collect()
}
