//! Unreal Engine 4 и 5: архивы .pak, файлы перевода .locres, наш архив-заплатка.
//!
//! Игра сама берёт файл из архива с окончанием `_P` раньше, чем из своих. Поэтому её архивы
//! мы не трогаем: рядом ложится один наш, а чтобы убрать перевод, достаточно его удалить.

use crate::{detect::Game, files, lang, mask, project, Found, Res};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::{Path, PathBuf};

/// Число перед `_P` движок считает номером заплатки: наша встаёт после авторских.
const OURS: &str = "OctopusBridge_999_P.pak";
/// Все имена в архивах считаются от этой папки: она ведёт к корню игры.
const MOUNT: &str = "../../../";
const MAGIC: u32 = 0x5A6F_12E1;
/// Больше этого один файл перевода не бывает, а в битом архиве размер может быть любым.
const MAX: u64 = 1 << 29;

const SECRET: &str = "Автор зашифровал архивы этой игры. Такие игры на Unreal пока не поддерживаются.";
const OODLE: &str = "Текст этой игры сжат способом Oodle. Программа его пока не читает.";
const STRANGE: &str = "Архивы этой игры на Unreal программа прочитать не смогла: их формат ей незнаком или файл повреждён.";
const NOTHING: &str = "В этой игре нет файлов перевода Unreal: текст лежит прямо в сценах и коде. Такой текст программа пока не читает.";

// ── Чтение по байтам ──

struct Cur<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Cur<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    /// Строка движка: длина с нулём в конце, отрицательная у UTF-16.
    fn text(&mut self) -> Option<String> {
        let n = self.u32()? as i32;
        if n >= 0 {
            let s = self.take(n as usize)?;
            return Some(s.strip_suffix(&[0]).unwrap_or(s).iter().map(|b| *b as char).collect());
        }
        let s = self.take((n.unsigned_abs() as usize).checked_mul(2)?)?;
        let w: Vec<u16> = s.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(String::from_utf16_lossy(w.strip_suffix(&[0]).unwrap_or(&w)))
    }
}

fn put_text(out: &mut Vec<u8>, s: &str) {
    if s.is_empty() {
        out.extend([0; 4]);
    } else if s.is_ascii() {
        out.extend((s.len() as i32 + 1).to_le_bytes());
        out.extend(s.as_bytes());
        out.push(0);
    } else {
        let w: Vec<u16> = s.encode_utf16().chain([0]).collect();
        out.extend((-(w.len() as i32)).to_le_bytes());
        out.extend(w.into_iter().flat_map(u16::to_le_bytes));
    }
}

/// Без верной суммы движок сочтёт архив повреждённым и закроет игру.
fn sha1(d: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut m = d.to_vec();
    m.push(0x80);
    m.resize((m.len() + 8).next_multiple_of(64) - 8, 0);
    m.extend((d.len() as u64 * 8).to_be_bytes());
    for c in m.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(c[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, w) in w.iter().enumerate() {
            let (f, k) = match i / 20 {
                0 => ((b & c) | (!b & d), 0x5A827999),
                1 => (b ^ c ^ d, 0x6ED9EBA1),
                2 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6u32),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*w);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t);
        }
        for (h, x) in h.iter_mut().zip([a, b, c, d, e]) {
            *h = h.wrapping_add(x);
        }
    }
    let mut out = [0; 20];
    out.chunks_exact_mut(4).zip(h).for_each(|(o, h)| o.copy_from_slice(&h.to_be_bytes()));
    out
}

// ── Архив ──

/// Версия 8 бывает двух видов: в первой (4.22) на одно имя сжатия меньше.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Version {
    pub major: u32,
    pub early: bool,
}

struct Entry {
    offset: u64,
    packed: u64,
    size: u64,
    /// Номер способа сжатия, 0 без сжатия.
    method: u32,
    blocks: Vec<(u64, u64)>,
    block: u64,
    locked: bool,
}

impl Entry {
    fn head(v: Version, method: u32, blocks: usize) -> u64 {
        let m = if v.early { 1 } else { 4 };
        24 + m + 20 + if method != 0 { 4 + 16 * blocks as u64 } else { 0 } + 5
    }

    fn read(c: &mut Cur, v: Version) -> Option<Entry> {
        let (offset, packed, size) = (c.u64()?, c.u64()?, c.u64()?);
        let method = if v.early { c.u8()? as u32 } else { c.u32()? };
        c.take(20)?;
        let mut blocks = vec![];
        if method != 0 {
            for _ in 0..c.u32()? {
                blocks.push((c.u64()?, c.u64()?));
            }
        }
        let locked = c.u8()? & 1 != 0;
        let block = c.u32()? as u64;
        if v.major < 5 {
            // До версии 5 куски считались от начала архива, а не от начала записи
            for b in &mut blocks {
                *b = (b.0.checked_sub(offset)?, b.1.checked_sub(offset)?);
            }
        }
        Some(Entry { offset, packed, size, method, blocks, block, locked })
    }

    /// Короткая запись из новых архивов: что можно вычислить, в ней опущено.
    fn read_short(c: &mut Cur, v: Version) -> Option<Entry> {
        let bits = c.u32()?;
        let (method, locked, count) = (bits >> 23 & 0x3f, bits >> 22 & 1 != 0, (bits >> 6 & 0xffff) as usize);
        let block = if bits & 0x3f == 0x3f { c.u32()? } else { (bits & 0x3f) << 11 } as u64;
        let mut num = |bit: u32| if bits >> bit & 1 != 0 { c.u32().map(u64::from) } else { c.u64() };
        let (offset, size) = (num(31)?, num(30)?);
        let packed = if method == 0 { size } else { num(29)? };
        let mut at = Entry::head(v, method, count);
        let mut blocks = vec![];
        if count == 1 && !locked {
            blocks.push((at, at + packed));
        } else {
            for _ in 0..count {
                let n = c.u32()? as u64;
                blocks.push((at, at + n));
                at += if locked { n.next_multiple_of(16) } else { n };
            }
        }
        Some(Entry { offset, packed, size, method, blocks, block, locked })
    }

    fn write(&self, out: &mut Vec<u8>, v: Version, offset: u64, sum: &[u8; 20]) {
        for n in [offset, self.packed, self.size] {
            out.extend(n.to_le_bytes());
        }
        out.extend(if v.early { &[0u8][..] } else { &[0; 4] });
        out.extend(sum);
        out.extend([0; 5]);
    }
}

pub struct Pak {
    path: PathBuf,
    pub version: Version,
    methods: Vec<String>,
    /// Только файлы перевода: остальных в игре сотни тысяч, и нам они не нужны.
    index: BTreeMap<String, Entry>,
}

enum Trouble {
    Secret,
    Strange,
    Oodle,
}

impl Trouble {
    fn text(&self) -> &'static str {
        match self {
            Trouble::Secret => SECRET,
            Trouble::Strange => STRANGE,
            Trouble::Oodle => OODLE,
        }
    }
}

struct Footer {
    version: Version,
    locked: bool,
    at: u64,
    size: u64,
    sum: [u8; 20],
    methods: Vec<String>,
}

fn part(f: &mut fs::File, at: u64, size: u64) -> Option<Vec<u8>> {
    // Размер сверяем с файлом: иначе битый архив попросил бы всю память
    let len = f.metadata().ok()?.len();
    if at.checked_add(size)? > len {
        return None;
    }
    let mut d = vec![0; size as usize];
    f.seek(SeekFrom::Start(at)).ok()?;
    f.read_exact(&mut d).ok()?;
    Some(d)
}

fn footer(f: &mut fs::File) -> Option<Footer> {
    let len = f.metadata().ok()?.len();
    // Размер хвоста зависит от версии, а версия записана в самом хвосте
    for (size, names) in [(221u64, 5), (222, 5), (189, 4), (61, 0), (45, 0), (44, 0)] {
        let Some(d) = len.checked_sub(size).and_then(|at| part(f, at, size)) else { continue };
        let mut c = Cur { d: &d, at: if size >= 61 { 16 } else { 0 } };
        let locked = size >= 45 && c.u8()? != 0;
        if c.u32()? != MAGIC {
            continue;
        }
        let major = c.u32()?;
        let fits = match size {
            221 => major == 8 || (10..=12).contains(&major),
            222 => major == 9,
            189 => major == 8,
            61 => major == 7,
            45 => (4..7).contains(&major),
            _ => major == 3,
        };
        // Хвосты соседних версий отличаются одним байтом в начале и накладываются друг на друга
        if !fits {
            continue;
        }
        let (at, n) = (c.u64()?, c.u64()?);
        let sum = c.take(20)?.try_into().ok()?;
        // Индекс одним куском памяти: его устройство своё у каждой сборки движка
        if major == 9 && c.u8()? != 0 {
            return None;
        }
        let mut methods: Vec<String> = (0..names).filter_map(|_| c.take(32)).map(|s| s.iter().take_while(|b| **b != 0).map(|b| *b as char).collect()).collect();
        if names == 0 {
            methods = ["Zlib", "Gzip", "", "Oodle"].map(String::from).to_vec();
        }
        return Some(Footer { version: Version { major, early: size == 189 }, locked, at, size: n, sum, methods });
    }
    None
}

/// Имя от корня игры: `Игра/Content/…`.
fn full(mount: &str, name: &str) -> String {
    let s = format!("{}/{}", mount.trim_end_matches('/'), name.trim_start_matches('/'));
    let mut s = s.as_str();
    while let Some(t) = s.strip_prefix("../").or_else(|| s.strip_prefix('/')) {
        s = t;
    }
    s.to_string()
}

/// (раздел, язык) у файла `…/Content/Localization/Раздел/язык/Раздел.locres`.
fn spot(name: &str) -> Option<(&str, &str)> {
    let p: Vec<&str> = name.split('/').collect();
    let n = p.len();
    // Тексты самого движка это сообщения для разработчика
    let ours = n >= 6 && p[0] != "Engine" && p[n - 4].eq_ignore_ascii_case("Localization") && p[n - 5].eq_ignore_ascii_case("Content");
    (ours && p[n - 1].to_lowercase().ends_with(".locres")).then(|| (p[n - 3], p[n - 2]))
}

fn wanted(name: &str) -> bool {
    spot(name).is_some() || name.to_lowercase().ends_with(".locmeta") && name.contains("/Content/Localization/") && !name.starts_with("Engine/")
}

impl Pak {
    pub fn open(path: &Path) -> Res<Pak> {
        Pak::read_index(path).map_err(|t| t.text().into())
    }

    fn read_index(path: &Path) -> Result<Pak, Trouble> {
        let mut f = fs::File::open(path).map_err(|_| Trouble::Strange)?;
        let foot = footer(&mut f).ok_or(Trouble::Strange)?;
        if foot.locked {
            return Err(Trouble::Secret);
        }
        let d = part(&mut f, foot.at, foot.size).filter(|d| sha1(d) == foot.sum).ok_or(Trouble::Strange)?;
        let index = Pak::index(&mut f, &d, foot.version).ok_or(Trouble::Strange)?;
        Ok(Pak { path: path.into(), version: foot.version, methods: foot.methods, index })
    }

    fn index(f: &mut fs::File, d: &[u8], v: Version) -> Option<BTreeMap<String, Entry>> {
        let mut c = Cur { d, at: 0 };
        let (mount, count) = (c.text()?, c.u32()?);
        let mut out = BTreeMap::new();
        if v.major < 10 {
            for _ in 0..count {
                let name = full(&mount, &c.text()?);
                let e = Entry::read(&mut c, v)?;
                if wanted(&name) {
                    out.insert(name, e);
                }
            }
            return Some(out);
        }
        c.u64()?;
        if c.u32()? != 0 {
            c.take(36)?;
        }
        // Без полного списка имён в архиве остаются только их суммы: искать в нём нечего
        if c.u32()? == 0 {
            return None;
        }
        let (at, size) = (c.u64()?, c.u64()?);
        c.take(20)?;
        let n = c.u32()? as usize;
        let short = c.take(n)?;
        let mut long = vec![];
        for _ in 0..c.u32()? {
            long.push(Some(Entry::read(&mut c, v)?));
        }
        let dirs = part(f, at, size)?;
        let mut c = Cur { d: &dirs, at: 0 };
        for _ in 0..c.u32()? {
            let dir = c.text()?;
            for _ in 0..c.u32()? {
                let name = full(&mount, &format!("{}{}", dir.trim_start_matches('/'), c.text()?));
                let at = c.u32()? as i32;
                // Этим числом помечен файл, который заплатка удаляет
                if at == i32::MIN || !wanted(&name) {
                    continue;
                }
                let e = if at >= 0 { Entry::read_short(&mut Cur { d: short, at: at as usize }, v)? } else { long.get_mut(at.unsigned_abs() as usize - 1)?.take()? };
                out.insert(name, e);
            }
        }
        Some(out)
    }

    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.index.keys()
    }

    pub fn read(&self, name: &str) -> Res<Vec<u8>> {
        self.file(name).map_err(|t| t.text().into())
    }

    fn file(&self, name: &str) -> Result<Vec<u8>, Trouble> {
        let e = self.index.get(name).ok_or(Trouble::Strange)?;
        if e.locked {
            return Err(Trouble::Secret);
        }
        let how = if e.method == 0 { "" } else { self.methods.get(e.method as usize - 1).ok_or(Trouble::Strange)? };
        if how.eq_ignore_ascii_case("oodle") {
            return Err(Trouble::Oodle);
        }
        self.unpack(e, &how.to_lowercase()).filter(|d| d.len() as u64 == e.size).ok_or(Trouble::Strange)
    }

    fn unpack(&self, e: &Entry, how: &str) -> Option<Vec<u8>> {
        if e.size > MAX {
            return None;
        }
        let mut f = fs::File::open(&self.path).ok()?;
        if e.method == 0 {
            return part(&mut f, e.offset.checked_add(Entry::head(self.version, 0, 0))?, e.size);
        }
        let mut out = vec![];
        for (from, to) in &e.blocks {
            let left = e.size.checked_sub(out.len() as u64)?;
            let room = if e.block == 0 { left } else { left.min(e.block) };
            let d = part(&mut f, e.offset.checked_add(*from)?, to.checked_sub(*from)?)?;
            let mut one = vec![];
            match how {
                "zlib" => drop(flate2::read::ZlibDecoder::new(&d[..]).take(room).read_to_end(&mut one).ok()?),
                "gzip" => drop(flate2::read::GzDecoder::new(&d[..]).take(room).read_to_end(&mut one).ok()?),
                "zstd" => drop(zstd::stream::read::Decoder::new(&d[..]).ok()?.take(room).read_to_end(&mut one).ok()?),
                "lz4" => one = crate::wolf::unlz4(&d, room as usize)?,
                _ => return None,
            }
            out.extend(one);
        }
        Some(out)
    }
}

/// Собрать архив той же версии, что у самой игры: её движок такую точно читает.
pub fn pack(list: &[(String, Vec<u8>)], v: Version) -> Vec<u8> {
    // Версии 9 и 10 жили по одному выпуску движка и с ошибками, а восьмую те выпуски тоже читают
    // Двенадцатая появилась в Unreal 5.8, и одиннадцатую он тоже читает: на ней сделаны заплатки к таким играм
    let v = match v.major {
        9 | 10 => Version { major: 8, early: false },
        12 => Version { major: 11, early: false },
        _ => v,
    };
    let mut out = vec![];
    let mut all = vec![];
    for (n, d) in list {
        let e = Entry { offset: out.len() as u64, packed: d.len() as u64, size: d.len() as u64, method: 0, blocks: vec![], block: 0, locked: false };
        let sum = sha1(d);
        e.write(&mut out, v, 0, &sum);
        out.extend(d);
        all.push((n, e, sum));
    }
    let start = out.len() as u64;
    let mut index = vec![];
    put_text(&mut index, MOUNT);
    index.extend((all.len() as u32).to_le_bytes());
    let mut more = vec![];
    if v.major < 10 {
        for (n, e, sum) in &all {
            put_text(&mut index, n);
            e.write(&mut index, v, e.offset, sum);
        }
    } else {
        let (mut short, mut hashes) = (vec![], (all.len() as u32).to_le_bytes().to_vec());
        let mut dirs: BTreeMap<String, Vec<(&str, u32)>> = BTreeMap::from([("/".to_string(), vec![])]);
        for (n, e, _) in &all {
            let at = short.len() as u32;
            // Все три числа помещаются в 32 бита: весь архив меньше 4 ГБ
            short.extend((0b111u32 << 29).to_le_bytes());
            short.extend((e.offset as u32).to_le_bytes());
            short.extend((e.size as u32).to_le_bytes());
            hashes.extend(fnv(n).to_le_bytes());
            hashes.extend(at.to_le_bytes());
            for (i, _) in n.match_indices('/') {
                dirs.entry(n[..=i].to_string()).or_default();
            }
            let (dir, name) = n.rsplit_once('/').map_or(("/".to_string(), n.as_str()), |(d, f)| (format!("{d}/"), f));
            dirs.entry(dir).or_default().push((name, at));
        }
        hashes.extend([0; 4]);
        let mut tree = (dirs.len() as u32).to_le_bytes().to_vec();
        for (dir, files) in &dirs {
            put_text(&mut tree, dir);
            tree.extend((files.len() as u32).to_le_bytes());
            for (n, at) in files {
                put_text(&mut tree, n);
                tree.extend(at.to_le_bytes());
            }
        }
        index.extend([0; 8]);
        // Две таблицы лежат сразу за индексом, его длина уже известна
        let mut at = start + index.len() as u64 + 2 * 40 + 4 + short.len() as u64 + 4;
        for t in [&hashes, &tree] {
            index.extend(1u32.to_le_bytes());
            index.extend(at.to_le_bytes());
            index.extend((t.len() as u64).to_le_bytes());
            index.extend(sha1(t));
            at += t.len() as u64;
        }
        index.extend((short.len() as u32).to_le_bytes());
        index.extend(short);
        index.extend([0; 4]);
        more = [hashes, tree].concat();
    }
    out.extend(&index);
    out.extend(more);
    if v.major >= 7 {
        out.extend([0; 16]);
    }
    if v.major >= 4 {
        out.push(0);
    }
    out.extend(MAGIC.to_le_bytes());
    out.extend(v.major.to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend((index.len() as u64).to_le_bytes());
    out.extend(sha1(&index));
    if v.major >= 8 {
        out.extend(vec![0; if v.early { 4 } else { 5 } * 32]);
    }
    out
}

/// По этой сумме имени новые движки ищут файл.
fn fnv(name: &str) -> u64 {
    name.to_lowercase().encode_utf16().flat_map(u16::to_le_bytes).fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

// ── Файл перевода ──

const LOCRES: [u8; 16] = [0x0E, 0x14, 0x74, 0x75, 0x67, 0x4A, 0x03, 0xFC, 0x4A, 0x15, 0x90, 0x9D, 0xC3, 0x37, 0x7F, 0x1B];
const LOCMETA: [u8; 16] = [0x4F, 0xEE, 0x4C, 0xA1, 0x68, 0x48, 0x55, 0x83, 0x6C, 0x4C, 0x46, 0xBD, 0x70, 0xDA, 0x50, 0x7C];

/// Строки и места, где они стоят в файле. Всё прочее при записи остаётся байт в байт.
struct Locres {
    lines: Vec<(Range<usize>, String)>,
    /// (группа, номер строки): одна строка бывает сразу в нескольких местах.
    uses: Vec<(String, usize)>,
}

fn locres(d: &[u8]) -> Option<Locres> {
    let mut c = Cur { d, at: 0 };
    let version = if d.starts_with(&LOCRES) {
        c.at = 16;
        c.u8()?
    } else {
        0
    };
    if version > 3 {
        return None;
    }
    let mut lines = vec![];
    let text = |c: &mut Cur| {
        let at = c.at;
        let s = c.text()?;
        Some((at..c.at, s))
    };
    let mut array = d.len();
    if version >= 1 {
        array = usize::try_from(c.u64()?).ok()?;
        let mut s = Cur { d, at: array };
        for _ in 0..s.u32()? {
            lines.push(text(&mut s)?);
            if version >= 2 {
                s.u32()?;
            }
        }
    }
    if version >= 2 {
        c.u32()?;
    }
    let mut uses = vec![];
    for _ in 0..c.u32()? {
        if version >= 2 {
            c.u32()?;
        }
        let group = c.text()?;
        for _ in 0..c.u32()? {
            if version >= 2 {
                c.u32()?;
            }
            c.text()?;
            c.u32()?;
            let i = if version >= 1 {
                c.u32()? as usize
            } else {
                lines.push(text(&mut c)?);
                lines.len() - 1
            };
            if i >= lines.len() {
                return None;
            }
            uses.push((group.clone(), i));
        }
    }
    // Строки стоят последними: только поэтому их длину можно менять, не трогая остальное
    (c.at <= array).then_some(Locres { lines, uses })
}

fn plain(s: &str) -> String {
    s.replace("\r\n", "\n")
}

fn rebuild(d: &[u8], dict: &Map<String, Value>) -> Option<Vec<u8>> {
    let l = locres(d)?;
    let (mut out, mut at, mut changed) = (vec![], 0, false);
    for (r, s) in &l.lines {
        let Some(tr) = dict.get(&plain(s)).and_then(Value::as_str) else { continue };
        out.extend(&d[at..r.start]);
        put_text(&mut out, &if s.contains("\r\n") { plain(tr).replace('\n', "\r\n") } else { tr.to_string() });
        at = r.end;
        changed = true;
    }
    out.extend(&d[at..]);
    changed.then_some(out)
}

/// Язык, на котором игру писали.
fn native(d: &[u8]) -> Option<String> {
    let mut c = Cur { d: d.strip_prefix(&LOCMETA)?, at: 1 };
    c.text().filter(|s| !s.is_empty())
}

// ── Игра ──

fn paks_dir(root: &Path) -> Option<PathBuf> {
    let mut all: Vec<PathBuf> = fs::read_dir(root).ok()?.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n != "Engine")).map(|p| p.join("Content/Paks")).collect();
    all.sort();
    all.into_iter().find(|p| !paks(p).is_empty())
}

/// Архивы игры без нашего, в том порядке, в каком один перекрывает другой.
fn paks(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = files::walk(dir).into_iter().filter(|p| files::ext(p) == "pak" && p.file_name().is_some_and(|n| n != OURS)).collect();
    v.sort_by_cached_key(|p| {
        let n = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let patch = n.strip_suffix("_P").map_or(0, |n| n.rsplit_once('_').and_then(|(_, n)| n.parse::<u64>().ok()).unwrap_or(0) + 1);
        (patch, n)
    });
    v
}

/// Папка игры, если выбрали exe в глубине: `Игра/Binaries/Win64/….exe`.
pub fn top(exe: &Path) -> Option<&Path> {
    let project = exe.parent()?.parent().filter(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Binaries")))?.parent()?;
    let root = project.parent()?;
    (!paks(&project.join("Content/Paks")).is_empty()).then_some(root)
}

pub fn is_game(root: &Path) -> bool {
    paks_dir(root).is_some()
}

/// Имя проекта: так автор назвал игру в самом движке.
pub fn title(root: &Path) -> Option<String> {
    Some(paks_dir(root)?.parent()?.parent()?.file_name()?.to_string_lossy().into_owned())
}

/// Сама игра. exe в корне, если он есть, только запускает её.
pub fn program(root: &Path) -> Option<PathBuf> {
    let dir = paks_dir(root)?.parent()?.parent()?.join("Binaries");
    let mut all: Vec<PathBuf> = files::walk(&dir).into_iter().filter(|p| files::ext(p) == "exe").collect();
    all.sort_by_key(|p| !p.to_string_lossy().to_lowercase().ends_with("-shipping.exe"));
    all.into_iter().next()
}

/// Почему с этой игрой работать нельзя.
pub fn blocked(root: &Path) -> Option<&'static str> {
    let bin = program(root).and_then(|p| p.parent().map(Path::to_path_buf));
    let guard = ["EasyAntiCheat", "BattlEye", "start_protected_game.exe"];
    if [Some(root.to_path_buf()), bin].iter().flatten().any(|d| guard.iter().any(|n| d.join(n).exists())) {
        return Some("В этой игре стоит защита от вмешательства (античит). Такие игры не поддерживаются.");
    }
    if files::walk(&paks_dir(root)?).iter().any(|p| files::ext(p) == "sig") {
        return Some("Архивы этой игры подписаны автором, и чужой архив она не примет. Такие игры на Unreal не поддерживаются.");
    }
    None
}

/// «4.27»: движок пишет свою версию внутрь программы.
pub fn version(root: &Path) -> Option<String> {
    let mut f = fs::File::open(program(root)?).ok()?;
    let rx = regex::bytes::Regex::new(r"(?-u)U\x00E\x00[45]\x00\+\x00R\x00e\x00l\x00e\x00a\x00s\x00e\x00-\x00([45])\x00\.\x00(\d)\x00(?:(\d)\x00)?").ok()?;
    let mut d = vec![];
    loop {
        let n = f.by_ref().take(8 << 20).read_to_end(&mut d).ok()?;
        if let Some(c) = rx.captures(&d) {
            let s = |i| c.get(i).map_or(String::new(), |m: regex::bytes::Match| String::from_utf8_lossy(m.as_bytes()).into_owned());
            return Some(format!("{}.{}{}", s(1), s(2), s(3)));
        }
        if n == 0 {
            return None;
        }
        // Запись могла попасть на границу двух кусков
        d.drain(..d.len().saturating_sub(128));
    }
}

/// Все файлы перевода игры, уже распакованные.
struct Site {
    dir: PathBuf,
    version: Option<Version>,
    files: BTreeMap<String, Vec<u8>>,
    trouble: Vec<Trouble>,
}

impl Site {
    fn open(root: &Path) -> Res<Site> {
        let dir = paks_dir(root).ok_or(STRANGE)?;
        let mut s = Site { dir, version: None, files: BTreeMap::new(), trouble: vec![] };
        for p in paks(&s.dir) {
            let pak = match Pak::read_index(&p) {
                Ok(p) => p,
                Err(t) => {
                    s.trouble.push(t);
                    continue;
                }
            };
            for n in pak.names() {
                match pak.file(n) {
                    Ok(d) => {
                        s.files.insert(n.clone(), d);
                        s.version = Some(pak.version);
                    }
                    Err(t) => s.trouble.push(t),
                }
            }
        }
        Ok(s)
    }

    fn native(&self) -> Option<String> {
        self.files.iter().filter(|(n, _)| n.to_lowercase().ends_with(".locmeta")).find_map(|(_, d)| native(d))
    }

    fn cultures(&self) -> BTreeSet<&str> {
        self.files.keys().filter_map(|n| spot(n)).map(|s| s.1).collect()
    }

    /// Язык, который заменяем: выбранный, иначе родной, иначе английский.
    fn culture(&self, from: Option<&str>) -> Option<String> {
        let all = self.cultures();
        let has = |c: &str| all.iter().find(|a| a.eq_ignore_ascii_case(c)).map(|s| s.to_string());
        from.and_then(has).or_else(|| has(&self.native()?)).or_else(|| has("en")).or_else(|| all.first().map(|s| s.to_string()))
    }

    fn texts(&self, culture: &str) -> Vec<(&String, &Vec<u8>)> {
        self.files.iter().filter(|(n, _)| spot(n).is_some_and(|s| s.1 == culture)).collect()
    }

    fn why(&self) -> &'static str {
        let has = |f: fn(&Trouble) -> bool| self.trouble.iter().find(|t| f(t));
        // Сначала причина, которая точно относится к тексту
        has(|t| matches!(t, Trouble::Oodle)).or_else(|| has(|t| matches!(t, Trouble::Secret))).or_else(|| has(|_| true)).map_or(NOTHING, Trouble::text)
    }
}

pub fn langs(game: &Game) -> Vec<lang::Own> {
    let Ok(s) = Site::open(&game.root) else { return vec![] };
    let now = s.culture(None);
    let own = |c: &str| {
        let (short, name) = lang::known(c).unwrap_or(("", c.to_string()));
        lang::Own { code: c.into(), short: short.into(), name, now: now.as_deref() == Some(c) }
    };
    s.cultures().into_iter().map(own).collect()
}

/// Архивы и файлы перевода, которые прочитать не вышло.
pub fn gaps(game: &Game) -> usize {
    Site::open(&game.root).map_or(1, |s| s.trouble.len())
}

pub fn extract(game: &Game, from: Option<&str>) -> Res<Vec<Found>> {
    let s = Site::open(&game.root)?;
    let culture = s.culture(from).ok_or_else(|| s.why())?;
    let mut out = vec![];
    for (n, d) in s.texts(&culture) {
        let Some(l) = locres(d) else { return Err(STRANGE.into()) };
        let part = spot(n).map_or("", |s| s.0);
        for (group, i) in &l.uses {
            let src = plain(&l.lines[*i].1);
            if src.trim().is_empty() {
                continue;
            }
            // Группа без имени или с кодом вместо имени человеку ничего не скажет
            let code = group.len() == 32 && group.bytes().all(|b| b.is_ascii_hexdigit());
            let place = if group.is_empty() || code { part.to_string() } else { format!("{part}: {group}") };
            let skip = mask::looks_like_code(&src);
            out.push(Found::new(src, place).skip(skip));
        }
    }
    if out.is_empty() {
        return Err(NOTHING.into());
    }
    Ok(out)
}

fn ours(root: &Path) -> Option<PathBuf> {
    Some(paks_dir(root)?.join(OURS))
}

pub fn installed(root: &Path) -> bool {
    ours(root).is_some_and(|p| p.is_file())
}

pub fn install(game: &Game, dict: &Map<String, Value>, from: Option<&str>) -> Res<()> {
    let s = Site::open(&game.root)?;
    let culture = s.culture(from).ok_or_else(|| s.why())?;
    let list: Vec<(String, Vec<u8>)> = s.texts(&culture).into_iter().filter_map(|(n, d)| Some((n.clone(), rebuild(d, dict)?))).collect();
    let Some(version) = s.version.filter(|_| !list.is_empty()) else { return uninstall(&game.root) };
    let data = pack(&list, version);
    let to = s.dir.join(OURS);
    if fs::read(&to).is_ok_and(|d| d == data) {
        return Ok(());
    }
    // Сначала пишем в стороне и проверяем: игра не должна увидеть сломанный архив
    let tmp = game.root.join(project::DIR).join("unreal.pak");
    files::atomic_write(&tmp, &data)?;
    let good = Pak::open(&tmp).is_ok_and(|p| list.iter().all(|(n, d)| p.read(n).as_ref() == Ok(d) && locres(d).is_some()));
    files::remove(&tmp)?;
    if !good {
        return Err(files::err("Перевод не сложился в файл", &to, "архив не читается"));
    }
    files::atomic_write(&to, &data)
}

pub fn uninstall(root: &Path) -> Res<()> {
    if let Some(p) = ours(root) {
        files::remove(&p)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums() {
        let hex = |d: &[u8]| sha1(d).iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(hex(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"), "84983e441c3bd26ebaae4aa1f95129e5e54670f1");
        assert_eq!(hex(&[b'a'; 1_000_000]), "34aa973cd4c4daa4f61eeb2bdbad27316534016f");
    }

    #[test]
    fn places() {
        assert_eq!(full("../../../", "G/Content/a"), "G/Content/a");
        assert_eq!(full("../../../G/Content/", "/a"), "G/Content/a");
        assert_eq!(spot("G/Content/Localization/Game/en/Game.locres"), Some(("Game", "en")));
        assert_eq!(spot("G/Plugins/P/Content/Localization/P/de-DE/P.locres"), Some(("P", "de-DE")));
        assert_eq!(spot("Engine/Content/Localization/Engine/en/Engine.locres"), None);
    }
}
