//! Архив zip, в том числе приклеенный к концу exe: так собирают игры на NW.js.

use crate::{files::err, Res};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub struct Entry {
    method: u16,
    packed: u64,
    pub size: u64,
    at: u64,
    /// Место записи в оглавлении, чтобы подменить один файл.
    row: usize,
}

pub struct Zip {
    path: PathBuf,
    /// Перед архивом может стоять exe: места внутри считаются без него.
    shift: u64,
    list: Vec<u8>,
    list_at: u64,
    tail: Vec<u8>,
    pub index: BTreeMap<String, Entry>,
}

fn u16_at(b: &[u8], i: usize) -> u64 {
    b.get(i..i + 2).map_or(0, |x| u16::from_le_bytes(x.try_into().unwrap()) as u64)
}

fn u32_at(b: &[u8], i: usize) -> u64 {
    b.get(i..i + 4).map_or(0, |x| u32::from_le_bytes(x.try_into().unwrap()) as u64)
}

/// Собрать новый архив: так устроены таблицы Excel.
pub fn write(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut list) = (vec![], vec![]);
    for (name, data) in files {
        let mut crc = flate2::Crc::new();
        crc.update(data);
        let mut z = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::default());
        // В память запись не срывается
        let _ = z.write_all(data);
        let packed = z.finish().unwrap_or_default();
        let at = out.len() as u32;
        let mut h = vec![20, 0, 0, 0, 8, 0, 0, 0, 0x21, 0];
        h.extend(crc.sum().to_le_bytes());
        h.extend((packed.len() as u32).to_le_bytes());
        h.extend((data.len() as u32).to_le_bytes());
        h.extend((name.len() as u16).to_le_bytes());
        h.extend([0, 0]);
        out.extend(b"PK\x03\x04");
        out.extend(&h);
        out.extend(name.as_bytes());
        out.extend(packed);
        list.extend(b"PK\x01\x02\x14\0");
        list.extend(&h);
        list.extend([0; 10]);
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let (at, size, n) = (out.len() as u32, list.len() as u32, (files.len() as u16).to_le_bytes());
    out.extend(list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend(n);
    out.extend(n);
    out.extend(size.to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}

impl Zip {
    /// `None`: в файле нет архива.
    pub fn open(path: &Path) -> Option<Self> {
        let mut f = File::open(path).ok()?;
        let len = f.metadata().ok()?.len();
        let n = len.min(66_000);
        f.seek(SeekFrom::Start(len - n)).ok()?;
        let mut end = vec![];
        f.read_to_end(&mut end).ok()?;
        let i = end.windows(4).rposition(|w| w == b"PK\x05\x06")?;
        let tail = end[i..].to_vec();
        let (size, off) = (u32_at(&tail, 12), u32_at(&tail, 16));
        let list_at = (len - n + i as u64).checked_sub(size)?;
        let shift = list_at.checked_sub(off)?;
        f.seek(SeekFrom::Start(list_at)).ok()?;
        let mut list = vec![0; size as usize];
        f.read_exact(&mut list).ok()?;
        let (mut index, mut i) = (BTreeMap::new(), 0);
        while list.get(i..i + 4) == Some(b"PK\x01\x02") {
            let (a, b, c) = (u16_at(&list, i + 28) as usize, u16_at(&list, i + 30) as usize, u16_at(&list, i + 32) as usize);
            let name = String::from_utf8_lossy(list.get(i + 46..i + 46 + a)?).replace('\\', "/");
            let e = Entry { method: u16_at(&list, i + 10) as u16, packed: u32_at(&list, i + 20), size: u32_at(&list, i + 24), at: u32_at(&list, i + 42), row: i };
            if !name.ends_with('/') {
                index.insert(name, e);
            }
            i += 46 + a + b + c;
        }
        (!index.is_empty()).then(|| Zip { path: path.to_path_buf(), shift, list, list_at, tail, index })
    }

    pub fn read(&self, name: &str) -> Res<Vec<u8>> {
        let io = |e: std::io::Error| err("Не удалось прочитать архив", &self.path, e);
        let e = self.index.get(name).ok_or("Файла нет в архиве")?;
        let mut f = File::open(&self.path).map_err(io)?;
        f.seek(SeekFrom::Start(self.shift + e.at)).map_err(io)?;
        let mut h = [0u8; 30];
        f.read_exact(&mut h).map_err(io)?;
        if !h.starts_with(b"PK\x03\x04") {
            return Err("Архив повреждён.".into());
        }
        f.seek(SeekFrom::Current((u16_at(&h, 26) + u16_at(&h, 28)) as i64)).map_err(io)?;
        let raw = f.take(e.packed);
        let mut out = vec![];
        match e.method {
            0 => raw.take(e.size).read_to_end(&mut out),
            8 => flate2::read::DeflateDecoder::new(raw).take(e.size).read_to_end(&mut out),
            _ => return Err("Такое сжатие архива программа не знает.".into()),
        }
        .map_err(io)?;
        Ok(out)
    }

    /// Копия архива, где подменён один файл. Остальное не перепаковываем,
    /// поэтому большая игра копируется за секунды и ничего не теряет.
    pub fn copy_with(&self, to: &Path, name: &str, data: &[u8]) -> Res<()> {
        let e = self.index.get(name).ok_or("Файла нет в архиве")?;
        let mut crc = flate2::Crc::new();
        crc.update(data);
        let (sum, size) = (crc.sum().to_le_bytes(), (data.len() as u32).to_le_bytes());
        let key = &self.list[e.row + 46..e.row + 46 + u16_at(&self.list, e.row + 28) as usize];
        let at = self.list_at - self.shift;
        if at + (data.len() + self.list.len()) as u64 > u32::MAX as u64 {
            return Err("Архив игры больше 4 ГБ, такой программа не меняет.".into());
        }
        let mut add = b"PK\x03\x04\x14\0".to_vec();
        add.extend(&self.list[e.row + 8..e.row + 10]);
        add.extend([0, 0]);
        add.extend(&self.list[e.row + 12..e.row + 16]);
        add.extend(sum);
        add.extend(size);
        add.extend(size);
        add.extend((key.len() as u16).to_le_bytes());
        add.extend([0, 0]);
        add.extend(key);
        add.extend(data);
        let mut list = self.list.clone();
        let r = e.row;
        list[r + 10..r + 12].copy_from_slice(&[0, 0]);
        list[r + 16..r + 20].copy_from_slice(&sum);
        list[r + 20..r + 24].copy_from_slice(&size);
        list[r + 24..r + 28].copy_from_slice(&size);
        list[r + 42..r + 46].copy_from_slice(&(at as u32).to_le_bytes());
        let mut tail = self.tail.clone();
        tail[16..20].copy_from_slice(&((at + add.len() as u64) as u32).to_le_bytes());

        let io = |e: std::io::Error| err("Не удалось записать", to, e);
        let tmp = to.with_extension("ob_tmp");
        let write = || -> std::io::Result<()> {
            let mut out = File::create(&tmp)?;
            std::io::copy(&mut File::open(&self.path)?.take(self.list_at), &mut out)?;
            for part in [&add, &list, &tail] {
                out.write_all(part)?;
            }
            out.sync_all()?;
            drop(out);
            std::fs::rename(&tmp, to)
        };
        write().map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            io(e)
        })
    }
}
