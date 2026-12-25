//! Словарь. Правила те же, что у плагина для обычных сборок Unity.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Bound;
use std::path::Path;

#[derive(Default)]
pub struct Words {
    dict: BTreeMap<String, String>,
    done: HashSet<String>,
    seen: HashSet<String>,
    conf: HashMap<String, String>,
    pub missed: Vec<String>,
    /// Растёт с каждым новым переводом: надписи на экране пора проверить заново.
    pub rev: u64,
    pub on: bool,
}

pub fn lines(p: &Path) -> std::io::Result<Vec<Vec<String>>> {
    Ok(std::fs::read_to_string(p)?.split('\n').filter(|l| !l.is_empty()).map(|l| l.split('\t').map(unescape).collect()).collect())
}

fn unescape(s: &str) -> String {
    let (mut out, mut it) = (String::with_capacity(s.len()), s.chars());
    while let Some(c) = it.next() {
        out.push(match c {
            '\\' => match it.next() {
                Some('n') => '\n',
                Some('t') => '\t',
                Some('r') => '\r',
                Some(c) => c,
                None => '\\',
            },
            c => c,
        });
    }
    out
}

fn space(c: char) -> bool {
    matches!(c, ' ' | '\n' | '\r' | '\t')
}

pub fn key(s: &str) -> String {
    s.split(space).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// «День 5» и «День 6» это одна надпись: числа выносим.
fn numbers(s: &str) -> (String, Vec<String>) {
    let (mut out, mut n) = (String::new(), Vec::<String>::new());
    let mut inside = false;
    for c in s.chars() {
        if c.is_ascii_digit() {
            if !inside {
                n.push(String::new());
                out += &format!("%{}", n.len());
            }
            n.last_mut().unwrap().push(c);
        } else {
            out.push(c);
        }
        inside = c.is_ascii_digit();
    }
    (out, n)
}

fn back(t: &str, n: &[String]) -> String {
    let mut t = t.to_string();
    for i in (1..=n.len()).rev() {
        t = t.replace(&format!("%{i}"), &format!("\u{1}{i}\u{1}"));
    }
    for i in (1..=n.len()).rev() {
        t = t.replace(&format!("\u{1}{i}\u{1}"), &n[i - 1]);
    }
    t
}

pub fn letters(s: &str) -> bool {
    s.chars().any(char::is_alphabetic)
}

impl Words {
    pub fn load(dir: &Path) -> Result<Words, String> {
        let mut w = Words::default();
        for a in lines(&dir.join("dict.txt")).map_err(|_| "NoWords")? {
            match a.as_slice() {
                [k, a, b, ..] if k == "T" => w.learn(a, b),
                [k, a, b, ..] if k == "S" => drop(w.conf.insert(a.clone(), b.clone())),
                _ => {}
            }
        }
        Ok(w)
    }

    pub fn conf(&self, k: &str) -> &str {
        self.conf.get(k).map_or("", |s| s)
    }

    pub fn count(&self) -> usize {
        self.dict.len()
    }

    pub fn learn(&mut self, a: &str, b: &str) {
        self.dict.insert(a.into(), b.into());
        self.done.insert(key(b));
        self.rev += 1;
    }

    pub fn find(&self, s: &str) -> Option<String> {
        let k = key(s);
        if k.is_empty() {
            return None;
        }
        let t = match self.dict.get(&k) {
            Some(t) => t.clone(),
            None => {
                let (p, n) = numbers(&k);
                back(self.dict.get(&p).filter(|_| !n.is_empty())?, &n)
            }
        };
        // Пробелы по краям автор ставит ради отступов
        let (a, b) = (s.len() - s.trim_start_matches(space).len(), s.trim_end_matches(space).len());
        Some(format!("{}{t}{}", &s[..a], &s[b..]))
    }

    /// Игра печатает реплику по букве: показываем такую же часть перевода.
    pub fn part(&self, s: &str) -> Option<String> {
        let k = key(s);
        let n = k.chars().count();
        if n < 2 {
            return None;
        }
        let mut it = self.dict.range::<str, _>((Bound::Included(k.as_str()), Bound::Unbounded)).take_while(|x| x.0.starts_with(&k));
        let (src, t) = it.next()?;
        // Начало подходит к нескольким разным репликам: гадать не станем
        if n < 8 && it.next().is_some_and(|x| !x.0.starts_with(src.as_str())) {
            return None;
        }
        let full = t.chars().count();
        let len = full.min((full * n).div_ceil(src.chars().count()));
        let cut: String = t.chars().take(len).collect();
        // Тег разметки не должен оборваться посередине
        match cut.rfind('<') {
            Some(i) if !cut[i..].contains('>') && t[i..].contains('>') => Some(cut[..i].into()),
            _ => Some(cut),
        }
    }

    pub fn miss(&mut self, s: &str) {
        if !self.on || !letters(s) {
            return;
        }
        let k = key(s);
        if self.done.contains(&k) {
            return;
        }
        let k = numbers(&k).0;
        if k.chars().count() <= 4000 && self.seen.insert(k.clone()) {
            self.missed.push(k);
        }
    }
}
