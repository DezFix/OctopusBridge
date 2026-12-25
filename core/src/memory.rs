//! Память переводов: что уже перевели в одной игре, не переводим заново в другой.
//! Файл лежит на компьютере человека и никуда не отправляется.

use crate::{files, mask, Res};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Чей перевод. Больше значит надёжнее: хуже поверх лучшего не пишем.
pub const FREE: u8 = 0;
pub const AI: u8 = 1;
pub const HUMAN: u8 = 2;

pub struct Memory {
    path: PathBuf,
    map: HashMap<String, (String, u8)>,
    /// Новое, ещё не записанное на диск.
    fresh: String,
}

impl Memory {
    pub fn load(dir: &Path, target: &str) -> Memory {
        let path = dir.join(format!("{target}.jsonl"));
        let mut map: HashMap<String, (String, u8)> = HashMap::new();
        let mut lines = 0;
        for l in files::read_text(&path).unwrap_or_default().lines().filter(|l| !l.is_empty()) {
            lines += 1;
            // Обрыв питания портит последнюю строку, остальные целы
            let Ok(v) = serde_json::from_str::<Value>(l) else { continue };
            let (Some(s), Some(t), Some(r)) = (v["s"].as_str(), v["t"].as_str(), v["r"].as_u64()) else { continue };
            if map.get(s).is_none_or(|o| o.1 <= r as u8) {
                map.insert(s.into(), (t.into(), r as u8));
            }
        }
        let m = Memory { path, map, fresh: String::new() };
        if lines > m.map.len() * 2 + 1000 {
            let all: String = m.map.iter().map(|(s, (t, r))| row(s, t, *r)).collect();
            let _ = files::atomic_write(&m.path, all.as_bytes());
        }
        m
    }

    /// Готовый перевод не хуже `least`. Коды другого движка сюда не пройдут.
    pub fn get(&self, engine: &str, src: &str, least: u8) -> Option<String> {
        self.map.get(src).filter(|x| x.1 >= least && mask::same_codes(engine, src, &x.0)).map(|x| x.0.clone())
    }

    pub fn put(&mut self, src: &str, tr: &str, rank: u8) {
        if tr.trim().is_empty() || self.map.get(src).is_some_and(|o| o.1 > rank || o.0 == tr && o.1 == rank) {
            return;
        }
        self.fresh += &row(src, tr, rank);
        self.map.insert(src.into(), (tr.into(), rank));
    }

    pub fn flush(&mut self) -> Res<()> {
        if self.fresh.is_empty() {
            return Ok(());
        }
        let go = || -> std::io::Result<()> {
            std::fs::create_dir_all(self.path.parent().unwrap_or(Path::new(".")))?;
            std::fs::OpenOptions::new().create(true).append(true).open(&self.path)?.write_all(self.fresh.as_bytes())
        };
        go().map_err(|e| files::err("Не удалось записать память переводов", &self.path, e))?;
        self.fresh.clear();
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn clear(&mut self) -> Res<()> {
        self.map.clear();
        self.fresh.clear();
        files::remove(&self.path).map(|_| ())
    }
}

/// Перенос впереди: оборванная строка не склеится со следующей.
fn row(s: &str, t: &str, r: u8) -> String {
    format!("\n{}", json!({"s": s, "t": t, "r": r}))
}
