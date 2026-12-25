//! Связь с программой через файлы: кладём вопрос, рядом появляется ответ.

use crate::cheats::Cheats;
use crate::engine::Engine;
use crate::screen::Screen;
use crate::words::{lines, Words};
use std::collections::HashMap;
use std::path::PathBuf;

pub struct Link {
    pub on: bool,
    dir: PathBuf,
    waiting: bool,
    next: f64,
    heavy: f64,
    rev: i64,
    want: String,
    last: String,
}

pub fn json(b: &mut String, s: &str) {
    b.push('"');
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                b.push('\\');
                b.push(c);
            }
            c if c < ' ' => *b += &format!("\\u{:04x}", c as u32),
            c => b.push(c),
        }
    }
    b.push('"');
}

impl Link {
    pub fn new(dir: PathBuf, on: bool) -> Self {
        Link { on, dir, waiting: false, next: 0., heavy: 0., rev: 0, want: String::new(), last: String::new() }
    }

    pub fn step(&mut self, now: f64, e: &mut Engine, w: &mut Words, c: &mut Cheats, s: &Screen) {
        if now < self.next {
            return;
        }
        self.next = now + 0.2;
        let ask = self.dir.join("ask.json");
        if self.waiting {
            // Программа убирает вопрос, когда ответ уже лежит рядом
            if ask.exists() {
                return;
            }
            let answer = self.dir.join("answer.txt");
            let list = match lines(&answer) {
                Ok(l) => l,
                // Файл занят программой или антивирусом: прочитаем в следующий раз
                Err(_) if answer.exists() => return,
                Err(_) => vec![],
            };
            self.waiting = false;
            self.answer(list, e, w, c);
        }
        let mut b = format!("{{\"rev\":{}", self.rev);
        let n = w.missed.len().min(300);
        if n > 0 {
            b += ",\"missed\":[";
            for (i, m) in w.missed[..n].iter().enumerate() {
                if i > 0 {
                    b.push(',');
                }
                json(&mut b, m);
            }
            b.push(']');
        }
        let mut fresh = None;
        if !self.want.is_empty() && now >= self.heavy {
            // Обход всех значений недешёвый, чаще раза в секунду он тормозил бы игру
            self.heavy = now + 1.;
            let t = c.state(&self.want, now, e, w, s);
            if t != self.last {
                b += ",\"state\":";
                b += &t;
                fresh = Some(t);
            }
        }
        b.push('}');
        let tmp = self.dir.join("ask.json.tmp");
        if std::fs::write(&tmp, b).and_then(|_| std::fs::rename(&tmp, &ask)).is_err() {
            return;
        }
        self.waiting = true;
        if let Some(f) = fresh {
            self.last = f;
        }
        w.missed.drain(..n);
    }

    fn answer(&mut self, list: Vec<Vec<String>>, e: &mut Engine, w: &mut Words, c: &mut Cheats) {
        for a in list {
            match a[0].as_str() {
                "R" if a.len() > 1 => self.rev = a[1].parse().unwrap_or(self.rev),
                "W" => {
                    let want = a.get(1).cloned().unwrap_or_default();
                    if want != self.want {
                        self.want = want;
                        self.last.clear();
                        self.heavy = 0.;
                    }
                }
                "T" if a.len() > 2 => w.learn(&a[1], &a[2]),
                "C" if a.len() > 1 => {
                    let args: HashMap<&str, &str> = a[2..].iter().filter_map(|x| x.split_once('=')).collect();
                    c.run(&a[1], &args, e);
                }
                _ => {}
            }
        }
    }
}
