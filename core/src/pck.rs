//! Архив Godot `.pck`: отдельный файл или приклеенный к exe. Версии 1 (Godot 3),
//! 2 (4.0–4.4) и 3–4 (4.5 и новее). Только чтение: архив автора мы не меняем.

use crate::{files::err, Res};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const MAGIC: u32 = 0x4350_4447;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entry {
    pub at: u64,
    pub size: u64,
    pub locked: bool,
}

pub struct Pck {
    path: PathBuf,
    /// Версия движка: (4, 2, 1).
    pub version: (u32, u32, u32),
    /// Автор зашифровал список файлов: внутрь не заглянуть.
    pub locked: bool,
    /// Имена без `res://`.
    pub index: BTreeMap<String, Entry>,
}

fn u32le(r: &mut impl Read) -> std::io::Result<u32> {
    let mut b = [0; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn u64le(r: &mut impl Read) -> std::io::Result<u64> {
    let mut b = [0; 8];
    r.read_exact(&mut b)?;
    Ok(u64::from_le_bytes(b))
}

/// Где начинается архив: в начале файла, в конце exe или в разделе `pck` у exe.
fn find(f: &mut (impl Read + Seek), size: u64) -> std::io::Result<Option<u64>> {
    let mut magic = |at: u64| -> std::io::Result<bool> {
        f.seek(SeekFrom::Start(at))?;
        Ok(at + 4 <= size && u32le(f)? == MAGIC)
    };
    if size < 24 || magic(0)? {
        return Ok((size >= 24).then_some(0));
    }
    if magic(size - 4)? {
        f.seek(SeekFrom::Start(size - 12))?;
        let len = u64le(f)?;
        if let Some(at) = (size - 12).checked_sub(len) {
            f.seek(SeekFrom::Start(at))?;
            if u32le(f)? == MAGIC {
                return Ok(Some(at));
            }
        }
    }
    // Подписанный exe: после архива дописана подпись, ищем по заголовку файла
    f.seek(SeekFrom::Start(0x3c))?;
    let pe = u32le(f)? as u64;
    if pe + 24 > size {
        return Ok(None);
    }
    f.seek(SeekFrom::Start(pe))?;
    if u32le(f)? != 0x4550 {
        return Ok(None);
    }
    let mut head = [0u8; 20];
    f.read_exact(&mut head)?;
    let count = u16::from_le_bytes([head[2], head[3]]) as u64;
    let opt = u16::from_le_bytes([head[16], head[17]]) as u64;
    for i in 0..count {
        f.seek(SeekFrom::Start(pe + 24 + opt + i * 40))?;
        let mut sec = [0u8; 40];
        if f.read_exact(&mut sec).is_err() {
            break;
        }
        if &sec[..4] == b"pck\0" {
            let at = u32::from_le_bytes(sec[20..24].try_into().unwrap()) as u64;
            for k in 0..8 {
                f.seek(SeekFrom::Start(at + k))?;
                if u32le(f).is_ok_and(|m| m == MAGIC) {
                    return Ok(Some(at + k));
                }
            }
        }
    }
    Ok(None)
}

/// Есть ли в файле архив Godot.
pub fn is(path: &Path) -> bool {
    let Ok(mut f) = File::open(path) else { return false };
    let size = f.metadata().map_or(0, |m| m.len());
    matches!(find(&mut f, size), Ok(Some(_)))
}

impl Pck {
    pub fn open(path: &Path) -> Res<Self> {
        let mut p = Pck { path: path.into(), version: (0, 0, 0), locked: false, index: BTreeMap::new() };
        p.read_index().map_err(|e| err("Не удалось прочитать архив", path, e))?;
        Ok(p)
    }

    fn read_index(&mut self) -> std::io::Result<()> {
        let bad = |s: &str| std::io::Error::other(s.to_string());
        let mut f = BufReader::new(File::open(&self.path)?);
        let size = f.get_ref().metadata()?.len();
        let start = find(&mut f, size)?.ok_or_else(|| bad("это не архив Godot"))?;
        f.seek(SeekFrom::Start(start + 4))?;
        let format = u32le(&mut f)?;
        self.version = (u32le(&mut f)?, u32le(&mut f)?, u32le(&mut f)?);
        if !(1..=4).contains(&format) {
            return Err(bad("незнакомая версия архива"));
        }
        let mut base = 0;
        if format > 1 {
            let flags = u32le(&mut f)?;
            self.locked = flags & 1 != 0;
            base = u64le(&mut f)?;
            if format > 2 || flags & 2 != 0 {
                base = base.wrapping_add(start);
            }
        }
        if format > 2 {
            let at = u64le(&mut f)?.wrapping_add(start);
            f.seek(SeekFrom::Start(at))?;
        } else {
            f.seek_relative(64)?;
        }
        if self.locked {
            return Ok(());
        }
        // Во встроенном архиве Godot 3 смещения считаются от начала exe, но часть
        // сборок пишет их от начала архива. Правильные всегда лежат после списка
        for _ in 0..u32le(&mut f)? {
            let len = u32le(&mut f)?;
            if len > 1 << 16 {
                return Err(bad("список файлов повреждён"));
            }
            let mut name = vec![0; len as usize];
            f.read_exact(&mut name)?;
            let name = String::from_utf8_lossy(&name).trim_end_matches('\0').to_string();
            let (ofs, size) = (u64le(&mut f)?, u64le(&mut f)?);
            f.seek_relative(16)?;
            let flags = if format > 1 { u32le(&mut f)? } else { 0 };
            // Удалённый файл из патча
            if flags & 2 != 0 {
                continue;
            }
            let name = name.strip_prefix("res://").unwrap_or(&name).to_string();
            self.index.insert(name, Entry { at: base.wrapping_add(ofs), size, locked: flags & 1 != 0 });
        }
        if format == 1 && start > 0 {
            let list_end = f.stream_position()?;
            if self.index.values().any(|e| e.size > 0 && e.at < list_end) {
                self.index.values_mut().for_each(|e| e.at += start);
            }
        }
        if self.index.values().any(|e| e.at.checked_add(e.size).is_none_or(|end| end > size)) {
            // Обрезанный архив: показываем то, что цело
            self.index.retain(|_, e| e.at.checked_add(e.size).is_some_and(|end| end <= size));
        }
        Ok(())
    }

    pub fn read(&self, name: &str) -> Res<Vec<u8>> {
        self.head(name, u64::MAX)
    }

    /// Начало файла: по нему видно, что внутри.
    pub fn head(&self, name: &str, max: u64) -> Res<Vec<u8>> {
        let e = self.index.get(name).ok_or("Файла нет в архиве.")?;
        if e.locked {
            return Err("Автор зашифровал этот файл.".into());
        }
        let bad = |e| err("Не удалось прочитать архив", &self.path, e);
        let mut f = File::open(&self.path).map_err(bad)?;
        f.seek(SeekFrom::Start(e.at)).map_err(bad)?;
        let mut out = vec![0; e.size.min(max) as usize];
        f.read_exact(&mut out).map_err(bad)?;
        Ok(out)
    }
}
