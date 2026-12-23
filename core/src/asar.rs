//! Архив Electron `app.asar`: оглавление в JSON, за ним файлы подряд. Только чтение.

use crate::{files::err, Res};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub struct Asar {
    path: PathBuf,
    base: u64,
    /// имя: место от начала данных и длина. Без места файл лежит рядом, в `app.asar.unpacked`.
    pub index: BTreeMap<String, (Option<u64>, u64)>,
}

impl Asar {
    pub fn open(path: &Path) -> Res<Self> {
        let bad = |e: &str| err("Не удалось открыть архив", path, e);
        let mut f = File::open(path).map_err(|e| bad(&e.to_string()))?;
        let total = f.metadata().map_err(|e| bad(&e.to_string()))?.len();
        let mut h = [0u8; 16];
        f.read_exact(&mut h).map_err(|e| bad(&e.to_string()))?;
        let n = |i: usize| u32::from_le_bytes(h[i..i + 4].try_into().unwrap()) as u64;
        let (size, len) = (n(4), n(12));
        if n(0) != 4 || len > size || 8 + size > total {
            return Err(bad("непонятный заголовок"));
        }
        let mut json = vec![0; len as usize];
        f.read_exact(&mut json).map_err(|e| bad(&e.to_string()))?;
        let v: Value = serde_json::from_slice(&json).map_err(|_| bad("оглавление испорчено"))?;
        let mut index = BTreeMap::new();
        let mut stack = vec![(String::new(), &v)];
        while let Some((at, node)) = stack.pop() {
            for (name, x) in node["files"].as_object().into_iter().flatten() {
                let p = if at.is_empty() { name.clone() } else { format!("{at}/{name}") };
                if x["files"].is_object() {
                    stack.push((p, x));
                } else if let Some(size) = x["size"].as_u64() {
                    let off = x["offset"].as_str().and_then(|s| s.parse().ok());
                    index.insert(p, (off, size));
                }
            }
        }
        Ok(Asar { path: path.to_path_buf(), base: 8 + size, index })
    }

    pub fn read(&self, name: &str) -> Res<Vec<u8>> {
        let io = |e: std::io::Error| err("Не удалось прочитать архив", &self.path, e);
        let (off, len) = self.index.get(name).ok_or("Файла нет в архиве")?;
        let Some(off) = off else {
            let mut dir = self.path.as_os_str().to_os_string();
            dir.push(".unpacked");
            return std::fs::read(Path::new(&dir).join(name)).map_err(io);
        };
        let mut f = File::open(&self.path).map_err(io)?;
        f.seek(SeekFrom::Start(self.base + off)).map_err(io)?;
        let mut out = vec![];
        f.take(*len).read_to_end(&mut out).map_err(io)?;
        Ok(out)
    }
}
