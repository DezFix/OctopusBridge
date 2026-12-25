//! Архивы Ren'Py `.rpa` (2.0 и 3.0). Индекс читает наша pickle-машина:
//! она не исполняет код, поэтому чужой архив безопасен.

use crate::{files::err, Res};
use ob_renpy_rpyc::pickle::{self, Node};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub struct Rpa {
    path: PathBuf,
    /// имя: смещение, длина, начало файла прямо в индексе
    pub index: BTreeMap<String, (u64, u64, Vec<u8>)>,
}

/// Архив узнаём и по содержимому: некоторые авторы дают ему своё расширение.
pub fn is(p: &Path) -> bool {
    let ext = crate::files::ext(p);
    if ext == "rpa" {
        return true;
    }
    // Обычные файлы игры не открываем: их бывают десятки тысяч
    const KNOWN: &[&str] = &["rpy", "rpyc", "rpym", "rpymc", "rpyb", "py", "pyc", "pyo", "png", "jpg", "jpeg", "webp", "avif", "gif", "svg", "ogg", "opus", "mp3", "wav", "flac", "webm", "mp4", "mkv", "avi", "ogv", "mpg", "ttf", "otf", "ttc", "txt", "json", "save"];
    let mut b = [0; 4];
    !KNOWN.contains(&ext.as_str()) && File::open(p).and_then(|mut f| f.read_exact(&mut b)).is_ok() && &b == b"RPA-"
}

impl Rpa {
    pub fn open(path: &Path) -> Res<Self> {
        let bad = |e: &str| err("Не удалось открыть архив", path, e);
        let mut f = File::open(path).map_err(|e| bad(&e.to_string()))?;
        let size = f.metadata().map_err(|e| bad(&e.to_string()))?.len();
        let mut head = vec![0u8; 64.min(size as usize)];
        f.read_exact(&mut head).map_err(|e| bad(&e.to_string()))?;
        let line = head.split(|&b| b == b'\n').next().unwrap_or_default();
        let line = String::from_utf8_lossy(line).trim().to_string();
        let parts: Vec<&str> = line.split_whitespace().collect();
        let hex = |s: &str| u64::from_str_radix(s, 16).map_err(|_| bad("непонятный заголовок"));
        let (offset, key) = match parts.as_slice() {
            ["RPA-3.0", o, keys @ ..] => {
                (hex(o)?, keys.iter().try_fold(0, |k, s| hex(s).map(|v| k ^ v))?)
            }
            ["RPA-2.0", o] => (hex(o)?, 0),
            _ => return Err(bad("неизвестный формат, возможно, архив защищён автором")),
        };
        if offset >= size {
            return Err(bad("индекс за пределами файла"));
        }
        f.seek(SeekFrom::Start(offset)).map_err(|e| bad(&e.to_string()))?;
        let mut raw = vec![];
        flate2::read::ZlibDecoder::new(f)
            .take(256 << 20)
            .read_to_end(&mut raw)
            .map_err(|e| bad(&e.to_string()))?;
        let v = pickle::loads(&raw).map_err(|e| bad(&e.to_string()))?;
        let n = |r: usize| v.store.nodes.get(r);
        let int = |r: usize| match n(r) {
            Some(Node::Int(pickle::IntVal::Small(i))) => Some(*i as u64 ^ key),
            _ => None,
        };
        let Some(Node::Dict(d)) = n(v.root) else { return Err(bad("индекс не словарь")) };
        let mut index = BTreeMap::new();
        for (k, list) in d.items.iter() {
            let Some(Node::Str(name)) = n(*k) else { continue };
            let Some(Node::List(l)) = n(*list) else { continue };
            let Some(Node::Tuple(t) | Node::List(t)) = l.first().and_then(|r| n(*r)) else { continue };
            let (Some(o), Some(len)) = (t.first().and_then(|r| int(*r)), t.get(1).and_then(|r| int(*r))) else { continue };
            let prefix = match t.get(2).and_then(|r| n(*r)) {
                Some(Node::Bytes(b)) => b.clone(),
                // Python 2 хранит байты строкой: каждый символ это байт
                Some(Node::Str(s)) => s.chars().map(|c| c as u8).collect(),
                _ => vec![],
            };
            if o.checked_add(len).is_some_and(|e| e <= size + prefix.len() as u64) {
                index.insert(name.replace('\\', "/"), (o, len, prefix));
            }
        }
        Ok(Rpa { path: path.to_path_buf(), index })
    }

    pub fn read(&self, name: &str) -> Res<Vec<u8>> {
        let (o, len, prefix) = self.index.get(name).ok_or("Файла нет в архиве")?;
        let io = |e: std::io::Error| err("Не удалось прочитать архив", &self.path, e);
        let mut f = File::open(&self.path).map_err(io)?;
        f.seek(SeekFrom::Start(*o)).map_err(io)?;
        let mut out = prefix.clone();
        f.take(len - (prefix.len() as u64).min(*len)).read_to_end(&mut out).map_err(io)?;
        Ok(out)
    }
}
