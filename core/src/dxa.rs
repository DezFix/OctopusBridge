//! Архивы `.wolf`: формат DXArchive версий 5, 6 и 8. Только чтение.

use crate::{files::err, Res};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Ключи самого редактора, одинаковые для всех игр одной версии.
const OLD: [&[u8]; 3] = [
    b"\x0f\x53\xe1\x3e\x04\x37\x12\x17\x60\x0f\x53\xe1",
    b"\x4c\xd9\x2a\xb7\x28\x9b\xac\x07\x3e\x77\xec\x4c",
    b"8P@(rO!p;s58",
];
const NEW: [&[u8]; 5] = [
    b"WLFRPrO!p(;s5((8P@((UFWlu$#5(=",
    b"\x0F\x53\xE1\x3E\x8E\xB5\x41\x91\x52\x16\x55\xAE\x34\xC9\x8F\x79\x59\x2F\x59\x6B\x95\x19\x9B\x1B\x35\x9A\x2F\xDE\xC9\x7C\x12\x96\xC3\x14\xB5\x0F\x53\xE1\x3E\x8E",
    b"\x31\xF9\x01\x36\xA3\xE3\x8D\x3C\x7B\xC3\x7D\x25\xAD\x63\x28\x19\x1B\xF7\x8E\x6C\xC4\xE5\xE2\x76\x82\xEA\x4F\xED\x61\xDA\xE0\x44\x5B\xB6\x46\x3B\x06\xD5\xCE\xB6\x78\x58\xD0\x7C\x82",
    b"nGui9('&1=@3#a",
    b"Ph=X3^]o2A(,1=@3#a",
];
const NONE: u64 = u64::MAX;

#[derive(Clone)]
pub struct Entry {
    at: u64,
    pub size: u64,
    /// Длины после сжатия, `NONE`: не сжато.
    lz: u64,
    huff: u64,
    key: Vec<u8>,
}

pub struct Dxa {
    path: PathBuf,
    pub version: u16,
    /// Сколько килобайт с каждого края сжато по Хаффману.
    edge: u8,
    pub index: BTreeMap<String, Entry>,
}

fn n(b: &[u8], i: usize, len: usize) -> Option<u64> {
    let mut v = [0u8; 8];
    v[..len].copy_from_slice(b.get(i..i.checked_add(len)?)?);
    // Пустое значение у старых версий четырёхбайтное
    if len == 4 && v[..4] == [0xff; 4] { Some(NONE) } else { Some(u64::from_le_bytes(v)) }
}

fn xor(d: &mut [u8], key: &[u8], pos: u64) {
    if !key.is_empty() {
        let from = (pos % key.len() as u64) as usize;
        d.iter_mut().enumerate().for_each(|(i, b)| *b ^= key[(from + i) % key.len()]);
    }
}

pub fn old_key(src: &[u8]) -> Vec<u8> {
    let mut k: Vec<u8> = src.iter().cycle().take(12).copied().collect();
    k[0] = !k[0];
    k[1] = k[1].rotate_left(4);
    k[2] ^= 0x8a;
    k[3] = !k[3].rotate_left(4);
    k[4] = !k[4];
    k[5] ^= 0xac;
    k[6] = !k[6];
    k[7] = !k[7].rotate_right(3);
    k[8] = k[8].rotate_right(5);
    k[9] ^= 0x7f;
    k[10] = k[10].rotate_left(4) ^ 0xd6;
    k[11] ^= 0xcc;
    k
}

pub fn new_key(src: &[u8]) -> Vec<u8> {
    let mut s = src.to_vec();
    if s.len() < 4 {
        s.extend(b"DXBDXARC\0");
    }
    let crc = |odd: usize| {
        let mut c = flate2::Crc::new();
        c.update(&s.iter().skip(odd).step_by(2).copied().collect::<Vec<_>>());
        c.sum().to_le_bytes()
    };
    let (a, b) = (crc(0), crc(1));
    a.iter().chain(&b[..3]).copied().collect()
}

impl Dxa {
    /// Архив переименовали, пока мы с ним работали.
    pub fn moved(&mut self, to: PathBuf) {
        self.path = to;
    }

    pub fn open(path: &Path) -> Res<Self> {
        let bad = |e: &str| err("Не удалось открыть архив", path, e);
        let mut f = File::open(path).map_err(|e| bad(&e.to_string()))?;
        let mut head = [0u8; 64];
        let got = f.by_ref().take(64).read(&mut head).map_err(|e| bad(&e.to_string()))?;
        if got < 48 {
            return Err(bad("файл слишком короткий"));
        }
        if &head[..4] == b"DX\x08\0" {
            for k in NEW {
                if let Some(a) = Self::new(path, &mut f, &head, k) {
                    return Ok(a);
                }
            }
        } else {
            for k in OLD {
                let key = old_key(k);
                let mut h = head;
                xor(&mut h, &key, 0);
                if &h[..2] == b"DX" {
                    if let Some(a) = Self::old(path, &mut f, &h, &key) {
                        return Ok(a);
                    }
                }
            }
        }
        Err(bad("неизвестная версия или ключ автора"))
    }

    fn old(path: &Path, f: &mut File, h: &[u8], key: &[u8]) -> Option<Self> {
        let version = n(h, 2, 2)? as u16;
        let w = match version {
            5 => 4,
            6 => 8,
            _ => return None,
        };
        let a = |i: usize| n(h, 8 + i * w, w);
        let size = n(h, 4, 4)? as usize;
        let (data, names, files, dirs) = (a(0)?, a(1)?, a(2)? as usize, a(3)? as usize);
        if size > 512 << 20 || names.checked_add(size as u64)? > f.metadata().ok()?.len() {
            return None;
        }
        f.seek(SeekFrom::Start(names)).ok()?;
        let mut t = vec![0; size];
        f.read_exact(&mut t).ok()?;
        xor(&mut t, key, 0);
        Self::build(path, version, 0xff, &t, files, dirs, w, data, &|_| key.to_vec())
    }

    fn new(path: &Path, f: &mut File, h: &[u8], word: &[u8]) -> Option<Self> {
        let size = n(h, 4, 4)? as usize;
        let (data, names, files, dirs) = (n(h, 8, 8)?, n(h, 16, 8)?, n(h, 24, 8)? as usize, n(h, 32, 8)? as usize);
        let (flags, edge) = (n(h, 44, 4)?, h[48]);
        let len = f.metadata().ok()?.len().checked_sub(names)?;
        if size > 512 << 20 || len > 512 << 20 {
            return None;
        }
        f.seek(SeekFrom::Start(names)).ok()?;
        let mut t = vec![];
        f.read_to_end(&mut t).ok()?;
        let open = flags & 1 != 0;
        if !open {
            xor(&mut t, &new_key(word), 0);
        }
        if flags & 2 == 0 {
            t = unlz(&unhuff(&t, 512 << 20)?)?;
        }
        if t.len() < size {
            return None;
        }
        Self::build(path, 8, edge, &t, files, dirs, 8, data, &|name| if open { vec![] } else { new_key(&[word, name].concat()) })
    }

    #[allow(clippy::too_many_arguments)]
    fn build(path: &Path, version: u16, edge: u8, t: &[u8], files: usize, dirs: usize, w: usize, data: u64, key: &dyn Fn(&[u8]) -> Vec<u8>) -> Option<Self> {
        let mut index = BTreeMap::new();
        let name = |at: u64| -> Option<(Vec<u8>, String)> {
            let at = at as usize;
            let cut = |i: usize| t.get(i..).map(|s| s.split(|b| *b == 0).next().unwrap_or_default());
            let skip = n(t, at, 2)? as usize * 4 + 4;
            let raw = cut(at + skip)?;
            let text = match std::str::from_utf8(raw) {
                Ok(s) => s.to_string(),
                Err(_) => encoding_rs::SHIFT_JIS.decode(raw).0.into_owned(),
            };
            Some((cut(at + 4)?.to_vec(), text))
        };
        // Каталог: свой адрес, родитель, число файлов, где их список. `up`: имена
        // папок снизу вверх, из них в новой версии складывается ключ файла.
        let mut stack = vec![(0u64, String::new(), Vec::<u8>::new())];
        let row = if w == 4 { 44 } else if version == 8 { 72 } else { 64 };
        while let Some((dir, at, up)) = stack.pop() {
            let d = dirs.checked_add(dir as usize)?;
            let (count, list) = (n(t, d + 2 * w, w)?, n(t, d + 3 * w, w)? as usize);
            if count > 1_000_000 || at.len() > 4000 {
                return None;
            }
            for i in 0..count as usize {
                let e = files.checked_add(list)?.checked_add(i * row)?;
                let time = e + 2 * w + 24;
                let (from, size, lz) = (n(t, time, w)?, n(t, time + w, w)?, n(t, time + 2 * w, w)?);
                let (raw, name) = name(n(t, e, w)?)?;
                if name.is_empty() || name.contains(['/', '\\', ':']) || name == ".." {
                    return None;
                }
                let full = if at.is_empty() { name } else { format!("{at}/{name}") };
                let word = [raw.as_slice(), &up].concat();
                if n(t, e + w, w)? & 0x10 != 0 {
                    stack.push((from, full, word));
                } else {
                    let huff = if version == 8 { n(t, time + 3 * w, w)? } else { NONE };
                    index.insert(full, Entry { at: data + from, size, lz, huff, key: key(&word) });
                }
            }
        }
        (!index.is_empty()).then(|| Dxa { path: path.to_path_buf(), version, edge, index })
    }

    pub fn read(&self, name: &str) -> Res<Vec<u8>> {
        let e = self.index.get(name).ok_or("Файла нет в архиве")?;
        if e.size == 0 {
            return Ok(vec![]);
        }
        let io = |e: std::io::Error| err("Не удалось прочитать архив", &self.path, e);
        let mut f = File::open(&self.path).map_err(io)?;
        let left = f.metadata().map_err(io)?.len();
        f.seek(SeekFrom::Start(e.at)).map_err(io)?;
        let mut take = |len: u64, pos: u64| -> Res<Vec<u8>> {
            if len > left {
                return Err("Архив повреждён.".into());
            }
            let mut d = vec![0; len as usize];
            f.read_exact(&mut d).map_err(io)?;
            xor(&mut d, &e.key, pos);
            Ok(d)
        };
        let flat = if e.lz == NONE { e.size } else { e.lz };
        let mut d = if e.huff == NONE {
            take(flat, e.size)?
        } else {
            let mut d = unhuff(&take(e.huff, e.size)?, flat as usize).ok_or("Архив повреждён.")?;
            let k = self.edge as u64 * 1024;
            if self.edge != 0xff && flat > k * 2 {
                // Сжаты только края большого файла, середина лежит следом как есть
                let middle = take(flat - k * 2, e.size + e.huff)?;
                let k = (k as usize).min(d.len());
                d.splice(k..k, middle);
            }
            d
        };
        if e.lz != NONE {
            d = unlz(&d).ok_or("Архив повреждён.")?;
        }
        if d.len() as u64 != e.size {
            return Err("Архив повреждён.".into());
        }
        Ok(d)
    }
}

fn unlz(s: &[u8]) -> Option<Vec<u8>> {
    let size = n(s, 0, 4)? as usize;
    let end = (n(s, 4, 4)? as usize).min(s.len());
    let (key, mut i) = (*s.get(8)?, 9);
    if size > 1 << 30 {
        return None;
    }
    let mut out = Vec::with_capacity(size);
    while i < end {
        let b = s[i];
        if b != key {
            out.push(b);
            i += 1;
            continue;
        }
        let mut code = *s.get(i + 1)?;
        i += 2;
        if code == key {
            out.push(key);
            continue;
        }
        if code > key {
            code -= 1;
        }
        let mut len = (code >> 3) as usize;
        if code & 4 != 0 {
            len |= (*s.get(i)? as usize) << 5;
            i += 1;
        }
        let w = (code & 3).min(2) as usize + 1;
        let back = n(s, i, w)? as usize + 1;
        i += w;
        let from = out.len().checked_sub(back)?;
        for k in 0..len + 4 {
            out.push(out[from + k]);
        }
    }
    (out.len() == size).then_some(out)
}

fn unhuff(s: &[u8], max: usize) -> Option<Vec<u8>> {
    // Заголовок читается от старшего бита, а сами данные от младшего
    let mut at = 0usize;
    let mut bits = |c: u32| -> Option<u64> {
        let mut v = 0;
        for _ in 0..c {
            v = v << 1 | (*s.get(at / 8)? >> (7 - at % 8) & 1) as u64;
            at += 1;
        }
        Some(v)
    };
    let mut len = || {
        let c = bits(6)? as u32 + 1;
        bits(c)
    };
    let size = len()? as usize;
    len()?;
    if size > max {
        return None;
    }
    let mut weight = vec![0u32; 511];
    for i in 0..256 {
        let c = (bits(3)? as u32 + 1) * 2;
        let minus = bits(1)? == 1;
        let v = bits(c)? as u32;
        let was = if i == 0 { 0 } else { weight[i - 1] };
        weight[i] = if i > 0 && minus { was.wrapping_sub(v) } else { was.wrapping_add(v) } & 0xffff;
    }
    let mut pos = at.div_ceil(8) * 8;
    let mut free: Vec<usize> = (0..256).collect();
    let mut kids = vec![[0usize; 2]; 511];
    for node in 256..511 {
        // Два самых лёгких узла, при равенстве тот, что раньше
        let mut pick = || {
            let k = (0..free.len()).min_by_key(|k| (weight[free[*k]], free[*k]))?;
            Some(free.remove(k))
        };
        let (a, b) = (pick()?, pick()?);
        kids[node] = [a, b];
        weight[node] = weight[a].wrapping_add(weight[b]);
        free.push(node);
    }
    let mut out = Vec::with_capacity(size);
    for _ in 0..size {
        let mut node = 510;
        while node > 255 {
            node = kids[node][(*s.get(pos / 8)? >> (pos % 8) & 1) as usize];
            pos += 1;
        }
        out.push(node as u8);
    }
    Some(out)
}
