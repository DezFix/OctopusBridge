//! Unity: обычные сборки (папка `Managed`) и сборки IL2CPP (`GameAssembly.dll`).
//!
//! Текст игры только читаем: перевод подставляет наша библиотека внутри игры.
//! Чужих загрузчиков нет. Начиная с Unity 2020.2 движок сам берёт список библиотек
//! и методов для запуска из двух JSON рядом с данными, туда мы и вписываемся.
//!
//! В обычных сборках старше 2020.2 этих списков нет: нашу библиотеку просит загрузить
//! `version.dll`, тот же, что и в сборках IL2CPP.
//!
//! В сборках IL2CPP библиотек C# нет. Там наш плагин лежит рядом с игрой под именем
//! `version.dll`: Windows сама загружает его вместо системного, а он передаёт ей все вызовы.

use crate::detect::Game;
use crate::{files, mask, rgss, wolf, Found, Res};
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Собирается из `hooks/unity/OctopusBridge.cs` вместе с программой.
const DLL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/OctopusBridge.dll"));
const DLL_NAME: &str = "OctopusBridge.dll";
/// Собирается из `hooks/il2cpp`.
const NATIVE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/native/version.dll"));
const NATIVE_NAME: &str = "version.dll";
/// Новый Mono, он есть в играх с 2018 года.
const MONO: &str = "MonoBleedingEdge/EmbedRuntime/mono-2.0-bdwgc.dll";
const META: &str = "il2cpp_data/Metadata/global-metadata.dat";
const LIBS: &str = "ScriptingAssemblies.json";
const STARTS: &str = "RuntimeInitializeOnLoads.json";

// ── Что за игра ──

/// Папка `<имя exe>_Data`, а если exe переименовали, то единственная подходящая.
pub fn data_dir(root: &Path, exe: Option<&Path>) -> Option<PathBuf> {
    let good = |p: &PathBuf| ["globalgamemanagers", "data.unity3d", "mainData"].iter().any(|n| p.join(n).is_file());
    let own = exe.and_then(|e| e.file_stem()).map(|s| root.join(format!("{}_Data", s.to_string_lossy()))).filter(good);
    own.or_else(|| {
        let mut v: Vec<_> = std::fs::read_dir(root).ok()?.flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().ends_with("_Data") && good(p)).collect();
        v.sort();
        v.into_iter().next()
    })
}

fn dir(game: &Game) -> Res<PathBuf> {
    data_dir(&game.root, Some(&game.start)).ok_or_else(|| "Не найдена папка данных игры на Unity.".into())
}

/// `2021.3.5` из заголовка файла с данными.
pub fn version(data: &Path) -> Option<String> {
    ["globalgamemanagers", "data.unity3d", "mainData"].iter().find_map(|n| {
        let mut b = vec![];
        File::open(data.join(n)).ok()?.take(256).read_to_end(&mut b).ok()?;
        let t: String = b.iter().map(|&c| if c.is_ascii_graphic() { c as char } else { ' ' }).collect();
        let r = regex::Regex::new(r"\b(\d{1,4}\.\d+\.\d+)[abfp]\d+").unwrap();
        r.captures(&t).map(|c| c[1].to_string())
    })
}

/// Название, которое автор дал игре. Второе в `app.info`, первое там имя автора.
pub fn title(data: &Path) -> Option<String> {
    files::read_text(&data.join("app.info")).ok()?.lines().nth(1).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Код игры переведён в машинный, библиотек C# рядом нет.
pub fn il2cpp(root: &Path) -> bool {
    root.join("GameAssembly.dll").is_file()
}

/// Для какого процессора собрана программа или библиотека.
fn machine(p: &Path) -> Option<u16> {
    let mut f = File::open(p).ok()?;
    let mut h = [0; 64];
    f.read_exact(&mut h).ok()?;
    f.seek(SeekFrom::Start(u32::from_le_bytes(h[60..].try_into().unwrap()) as u64)).ok()?;
    let mut s = [0; 6];
    f.read_exact(&mut s).ok()?;
    (&h[..2] == b"MZ" && &s[..4] == b"PE\0\0").then(|| u16::from_le_bytes([s[4], s[5]]))
}

/// Наша ли это библиотека. Под тем же именем себя ставят и другие загрузчики.
pub fn native_is_ours(p: &Path) -> bool {
    std::fs::read(p).is_ok_and(|d| d.windows(18).any(|w| w == b"OctopusBridge.Step"))
}

/// Обычная сборка без списков библиотек. Список появился в Unity 2020.2.
fn old(root: &Path, data: &Path) -> bool {
    !il2cpp(root) && !(data.join(LIBS).is_file() && data.join(STARTS).is_file())
}

/// Почему перевод в эту игру не подключить. `None`: можно.
pub fn blocked(root: &Path, data: &Path) -> Option<&'static str> {
    let (il2cpp, old) = (il2cpp(root), old(root, data));
    // Защиту от вмешательства не обходим: такие игры не трогаем совсем
    if (il2cpp || old) && ["EasyAntiCheat", "BattlEye", "start_protected_game.exe"].iter().any(|n| root.join(n).exists()) {
        return Some("В этой игре стоит защита от вмешательства (античит). Такие игры не поддерживаются.");
    }
    if il2cpp && machine(&root.join("GameAssembly.dll")) == Some(0x14c) {
        return Some("Эта игра на Unity IL2CPP 32-битная. Пока поддерживаются только 64-битные.");
    }
    if old {
        let mono = root.join(MONO);
        // До 2018 года у Unity были другой Mono и другие библиотеки, наша к ним не подойдёт
        if !mono.is_file() || !data.join("Managed/UnityEngine.CoreModule.dll").is_file() {
            return Some("Эта игра сделана на старой версии Unity. Пока поддерживаются версии от 2018.");
        }
        if machine(&mono) == Some(0x14c) {
            return Some("Эта игра на старой Unity 32-битная. Пока поддерживаются только 64-битные.");
        }
    }
    None
}

// ── Чтение файлов Unity ──

trait Src: Read + Seek {}
impl<T: Read + Seek> Src for T {}

struct Rd<'a> {
    s: &'a mut dyn Src,
    big: bool,
}

type Io<T> = std::io::Result<T>;

fn broken<T>() -> Io<T> {
    Err(std::io::ErrorKind::InvalidData.into())
}

impl Rd<'_> {
    fn take<const N: usize>(&mut self) -> Io<[u8; N]> {
        let mut b = [0; N];
        self.s.read_exact(&mut b)?;
        if !self.big {
            b.reverse();
        }
        Ok(b)
    }
    fn u8(&mut self) -> Io<u8> {
        Ok(self.take::<1>()?[0])
    }
    fn u16(&mut self) -> Io<u16> {
        Ok(u16::from_be_bytes(self.take()?))
    }
    fn u32(&mut self) -> Io<u32> {
        Ok(u32::from_be_bytes(self.take()?))
    }
    fn u64(&mut self) -> Io<u64> {
        Ok(u64::from_be_bytes(self.take()?))
    }
    fn skip(&mut self, n: u64) -> Io<()> {
        self.s.seek(SeekFrom::Current(n as i64)).map(drop)
    }
    fn align(&mut self, n: u64) -> Io<()> {
        let p = self.s.stream_position()?;
        self.skip(p.wrapping_neg() % n)
    }
    fn text(&mut self) -> Io<String> {
        let mut v = vec![];
        loop {
            match self.u8()? {
                0 => return Ok(String::from_utf8_lossy(&v).into_owned()),
                _ if v.len() > 4000 => return broken(),
                c => v.push(c),
            }
        }
    }
    /// Количество записей. Огромное число значит, что формат мы поняли неверно.
    fn count(&mut self) -> Io<u32> {
        let n = self.u32()?;
        if n > 20_000_000 { broken() } else { Ok(n) }
    }
}

const TEXT_ASSET: i32 = 49;
const TEXT_MESH: i32 = 102;
const SCRIPT: i32 = 114;

struct Obj {
    class: i32,
    at: u64,
    size: u64,
}

/// Оглавление файла сцены или ресурсов: только объекты, где бывает текст.
/// Формат до 17 остался от Unity 5.4 и старше, такие игры мы не подключаем.
fn objects(s: &mut dyn Src) -> Io<Vec<Obj>> {
    let len = s.seek(SeekFrom::End(0))?;
    s.seek(SeekFrom::Start(0))?;
    let mut r = Rd { s, big: true };
    let (_, _, v, mut base) = (r.u32()?, r.u32()?, r.u32()?, r.u32()? as u64);
    if !(17..=40).contains(&v) {
        return broken();
    }
    let big = r.u8()? != 0;
    r.skip(3)?;
    if v >= 22 {
        r.u32()?;
        r.u64()?;
        base = r.u64()?;
        r.u64()?;
    }
    if base > len {
        return broken();
    }
    r.big = big;
    r.text()?;
    r.u32()?;
    let tree = r.u8()? != 0;
    let mut types = vec![];
    for _ in 0..r.count()? {
        let class = r.u32()? as i32;
        r.skip(if class == SCRIPT { 3 + 32 } else { 3 + 16 })?;
        if tree {
            let (n, text) = (r.count()? as u64, r.count()? as u64);
            r.skip(n * if v >= 19 { 32 } else { 24 } + text)?;
            if v >= 21 {
                let n = r.count()? as u64;
                r.skip(n * 4)?;
            }
        }
        types.push(class);
    }
    let mut out = vec![];
    for _ in 0..r.count()? {
        r.align(4)?;
        r.u64()?;
        let at = base + if v >= 22 { r.u64()? } else { r.u32()? as u64 };
        let size = r.u32()? as u64;
        let class = *types.get(r.u32()? as usize).ok_or(std::io::ErrorKind::InvalidData)?;
        if matches!(class, TEXT_ASSET | TEXT_MESH | SCRIPT) && at + size <= len && size <= 64 << 20 {
            out.push(Obj { class, at, size });
        }
    }
    Ok(out)
}

/// Строка с длиной впереди, как её пишет Unity. Возвращает и место после неё.
fn string(d: &[u8], i: usize) -> Option<(&str, usize)> {
    let n = u32::from_le_bytes(d.get(i..i + 4)?.try_into().unwrap()) as usize;
    let end = (i + 4).checked_add(n)?;
    let next = end.next_multiple_of(4);
    let s = std::str::from_utf8(d.get(i + 4..end)?).ok()?;
    let pad = d.get(end..next.min(d.len()))?;
    (pad.iter().all(|b| *b == 0) && !s.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))).then_some((s, next))
}

/// Все строки объекта. Какие в нём поля, знает только код игры, поэтому ищем
/// по виду: длина, буквы, нули до границы в четыре байта.
fn strings(d: &[u8], from: usize, mut f: impl FnMut(&str)) {
    let mut i = from;
    while i + 4 < d.len() {
        match string(d, i) {
            Some((s, next)) if s.len() > 1 => {
                f(s);
                i = next;
            }
            _ => i += 4,
        }
    }
}

struct Out {
    list: Vec<Found>,
    seen: HashSet<String>,
}

impl Out {
    fn add(&mut self, s: &str, place: &str, skip: bool) {
        let s = s.replace("\r\n", "\n");
        let s = s.trim();
        if s.chars().any(char::is_alphabetic) && self.seen.insert(s.into()) {
            self.list.push(Found::new(s, place).skip(skip));
        }
    }

    /// Строка из компонента: надпись или имя, по которому игра что-то ищет.
    /// Сомнительные не переводим заранее: если игра их покажет, они переведутся на ходу.
    fn guess(&mut self, s: &str, place: &str) {
        if let Some(skip) = looks(s) {
            self.add(s, place, skip);
        }
    }

    /// Файл с текстом: таблица, JSON или сценарий. Берём построчно, иначе
    /// переводчик склеит строки и игра их не узнает.
    fn document(&mut self, t: &str, place: &str) {
        let t = t.trim_start_matches('\u{feff}');
        if let Ok(v @ (Value::Object(_) | Value::Array(_))) = serde_json::from_str::<Value>(t) {
            return self.tree(&v, place);
        }
        if t.trim_start().starts_with("<?xml") {
            let r = regex::Regex::new(r">([^<>]+)<").unwrap();
            return r.captures_iter(t).for_each(|c| self.guess(&c[1], place));
        }
        for l in t.lines() {
            self.guess(l, place);
            // Ячейки таблицы игра показывает по одной
            if l.contains('\t') || l.contains(',') && l.contains('"') {
                let sep = if l.contains('\t') { '\t' } else { ',' };
                cells(l, sep).iter().for_each(|c| self.guess(c, place));
            }
        }
    }

    fn tree(&mut self, v: &Value, place: &str) {
        match v {
            Value::String(s) => self.guess(s, place),
            Value::Array(a) => a.iter().for_each(|x| self.tree(x, place)),
            Value::Object(o) => o.values().for_each(|x| self.tree(x, place)),
            _ => {}
        }
    }
}

fn cells(l: &str, sep: char) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (vec![], String::new(), false);
    let mut it = l.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                it.next();
                cur.push('"');
            }
            '"' => quoted = !quoted,
            c if c == sep && !quoted => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// `None`: точно не надпись. `Some(true)`: похоже на служебное имя.
fn looks(s: &str) -> Option<bool> {
    let s = s.trim();
    let letters = s.chars().filter(|c| c.is_alphabetic()).count();
    if letters < 2 && !s.chars().any(mask::is_cjk) || s.len() > 20_000 || mask::looks_like_code(s) {
        return None;
    }
    if !s.is_ascii() && s.chars().any(|c| !c.is_ascii() && c.is_alphabetic()) {
        return Some(false);
    }
    let word = s.chars().all(|c| c.is_ascii_alphabetic());
    if word {
        // «Start» и «NEW» бывают кнопками, `isOpen` и `idle` нет
        let mut c = s.chars();
        let label = c.next().is_some_and(|c| c.is_uppercase()) && (c.clone().all(|c| c.is_lowercase()) || c.all(|c| c.is_uppercase()));
        return Some(!label || s.len() > 14);
    }
    // Имя типа, путь привязки, номер версии
    if s.contains("Version=") || s.contains("::") || !s.contains(' ') && s.contains(['/', '_', '.', '=', '(', '{', '<']) {
        return None;
    }
    Some(!s.contains(' ') && !s.ends_with(['!', '?', ':', '…']))
}

fn scene(s: &mut dyn Src, place: &str, out: &mut Out) -> Io<()> {
    let list = objects(s)?;
    // Перед полями скрипта: ссылка на объект, включён ли он, ссылка на сам скрипт
    let link = 12;
    let mut d = vec![];
    for o in list {
        d.resize(o.size as usize, 0);
        s.seek(SeekFrom::Start(o.at))?;
        s.read_exact(&mut d)?;
        match o.class {
            TEXT_ASSET => {
                if let Some((t, _)) = string(&d, 0).and_then(|(_, i)| string(&d, i)) {
                    out.document(t, place);
                }
            }
            TEXT_MESH => {
                if let Some((t, _)) = string(&d, link) {
                    out.guess(t, place);
                }
            }
            _ => {
                let name = link * 2 + 4;
                let from = string(&d, name).map_or(name, |x| x.1);
                strings(&d, from, |t| out.guess(t, place));
            }
        }
    }
    Ok(())
}

fn unpack(kind: u32, d: Vec<u8>, size: usize) -> Io<Vec<u8>> {
    let bad = std::io::Error::from(std::io::ErrorKind::InvalidData);
    match kind {
        0 => Ok(d),
        1 => {
            let opt = lzma_rs::decompress::Options { unpacked_size: lzma_rs::decompress::UnpackedSize::UseProvided(Some(size as u64)), ..Default::default() };
            let mut out = Vec::with_capacity(size.min(256 << 20));
            lzma_rs::lzma_decompress_with_options(&mut Cursor::new(d), &mut out, &opt).map_err(|_| bad)?;
            Ok(out)
        }
        2 | 3 => wolf::unlz4(&d, size).ok_or(bad),
        _ => Err(bad),
    }
}

/// Архив UnityFS. Картинки и звук внутри пропускаем: они лежат отдельными файлами.
fn bundle(s: &mut dyn Src, place: &str, out: &mut Out) -> Io<()> {
    s.seek(SeekFrom::Start(0))?;
    let mut r = Rd { s, big: true };
    if r.text()? != "UnityFS" {
        return broken();
    }
    let v = r.u32()?;
    r.text()?;
    r.text()?;
    r.u64()?;
    let (packed, size, flags) = (r.count()? as usize, r.count()? as usize, r.u32()?);
    if v >= 7 {
        r.align(16)?;
    }
    let after = r.s.stream_position()?;
    let tail = flags & 0x80 != 0;
    if tail {
        r.s.seek(SeekFrom::End(-(packed as i64)))?;
    }
    let mut d = vec![0; packed];
    r.s.read_exact(&mut d)?;
    if tail {
        r.s.seek(SeekFrom::Start(after))?;
    }
    if flags & 0x200 != 0 {
        r.align(16)?;
    }
    let mut at = r.s.stream_position()?;
    let mut list = Cursor::new(unpack(flags & 0x3f, d, size)?);
    let mut l = Rd { s: &mut list, big: true };
    l.skip(16)?;
    let mut blocks = vec![];
    let mut from = 0u64;
    for _ in 0..l.count()? {
        let (full, packed, flags) = (l.u32()? as u64, l.u32()? as u64, l.u16()?);
        blocks.push((from, full, at, packed, flags as u32 & 0x3f));
        from += full;
        at += packed;
    }
    for _ in 0..l.count()? {
        let (off, size) = (l.u64()?, l.u64()?);
        l.u32()?;
        let name = l.text()?;
        if name.ends_with(".resS") || name.ends_with(".resource") || size > 1 << 30 {
            continue;
        }
        let mut file = Vec::with_capacity(size as usize);
        for &(from, full, at, packed, kind) in blocks.iter().filter(|b| b.0 < off + size && b.0 + b.1 > off) {
            let mut d = vec![0; packed as usize];
            r.s.seek(SeekFrom::Start(at))?;
            r.s.read_exact(&mut d)?;
            let d = unpack(kind, d, full as usize)?;
            let (a, b) = (off.saturating_sub(from) as usize, (off + size - from).min(full) as usize);
            file.extend(d.get(a..b).ok_or(std::io::ErrorKind::InvalidData)?);
        }
        // Внутри бывают не только сцены: чужое просто пропускаем
        let _ = scene(&mut Cursor::new(file), place, out);
    }
    Ok(())
}

/// Строки в кавычках из библиотеки C#: они лежат в её разделе `#US`.
fn literals(d: &[u8]) -> Option<Vec<String>> {
    let at = d.windows(4).position(|w| w == b"BSJB")?;
    let u32_at = |i: usize| Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().unwrap()) as usize);
    let mut i = at + 16 + u32_at(at + 12)?;
    let n = u16::from_le_bytes(d.get(i + 2..i + 4)?.try_into().unwrap());
    i += 4;
    for _ in 0..n {
        let (off, size) = (u32_at(i)?, u32_at(i + 4)?);
        let len = d.get(i + 8..)?.iter().position(|b| *b == 0)?;
        let name = &d[i + 8..i + 8 + len];
        i += 8 + (len + 1).next_multiple_of(4);
        if name != b"#US" {
            continue;
        }
        let heap = d.get(at + off..(at + off).checked_add(size)?)?;
        let (mut out, mut k) = (vec![], 1);
        while k < heap.len() {
            let b = heap[k] as usize;
            let next = |n: usize| heap.get(k + n).map(|x| *x as usize);
            let (len, head) = match b {
                0..=0x7f => (b, 1),
                0x80..=0xbf => ((b & 0x3f) << 8 | next(1)?, 2),
                _ => ((b & 0x1f) << 24 | next(1)? << 16 | next(2)? << 8 | next(3)?, 4),
            };
            k += head;
            let Some(raw) = heap.get(k..k + len) else { break };
            k += len;
            let wide: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            out.extend(String::from_utf16(&wide).ok());
        }
        return Some(out);
    }
    None
}

/// Строки в кавычках из `global-metadata.dat`. В начале файла стоят места таблицы строк
/// и самих букв. Новые версии пишут рядом ещё и количество, а длину строки убрали,
/// поэтому берём ту раскладку, в которой все числа сходятся.
fn metadata(d: &[u8]) -> Option<Vec<String>> {
    let at = |i: usize| Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().unwrap()) as usize);
    // Другое начало значит, что автор файл зашифровал
    if at(0)? != 0xFAB1_1BAF {
        return None;
    }
    let read = |data: usize, long: bool| -> Option<Vec<String>> {
        let (table, size, from, len) = (at(8)?, at(12)?, at(data)?, at(data + 4)?);
        // Буквы всегда лежат после таблицы. Иначе это не то число
        if from < table.checked_add(size)? {
            return None;
        }
        let table = d.get(table..table + size)?;
        let text = d.get(from..from.checked_add(len)?)?;
        let n: Vec<usize> = table.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap()) as usize).collect();
        let parts: Vec<(usize, usize)> = if long {
            (n.len() % 2 == 0).then(|| n.chunks_exact(2).map(|c| (c[1], c[0])).collect())?
        } else {
            n.iter().enumerate().map(|(i, a)| Some((*a, n.get(i + 1).copied().unwrap_or(len).checked_sub(*a)?))).collect::<Option<_>>()?
        };
        parts.iter().map(|(a, n)| std::str::from_utf8(text.get(*a..a.checked_add(*n)?)?).ok().map(String::from)).collect()
    };
    [(16, true), (16, false), (20, false), (20, true)].into_iter().find_map(|(data, long)| read(data, long)).filter(|v| !v.is_empty())
}

pub fn extract(game: &Game) -> Res<Vec<Found>> {
    let data = dir(game)?;
    let mut out = Out { list: vec![], seen: HashSet::new() };
    let mut read = 0;
    for p in files::walk(&data) {
        let rel = p.strip_prefix(&data).unwrap_or(&p).to_string_lossy().replace('\\', "/");
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if rel.starts_with("Managed/") {
            // Библиотеки самой Unity переводить незачем
            if name.starts_with("Assembly-") && name.ends_with(".dll") {
                for s in std::fs::read(&p).ok().and_then(|d| literals(&d)).unwrap_or_default() {
                    if let Some(skip) = looks(&s) {
                        // Английские фразы в коде чаще всего сообщения об ошибках
                        out.add(&s, "Код игры", skip || s.is_ascii());
                    }
                }
            }
            continue;
        }
        if rel.starts_with("il2cpp_data/") {
            if rel == META {
                for s in std::fs::read(&p).ok().and_then(|d| metadata(&d)).unwrap_or_default() {
                    if let Some(skip) = looks(&s) {
                        out.add(&s, "Код игры", skip || s.is_ascii());
                    }
                }
            }
            continue;
        }
        if rel == LIBS || rel == STARTS || name.ends_with(".ob_backup") || matches!(files::ext(&p).as_str(), "ress" | "resource" | "dll" | "exe" | "info") {
            continue;
        }
        let Ok(f) = File::open(&p) else { continue };
        let mut f = BufReader::new(f);
        let mut head = [0; 7];
        let whole = f.read_exact(&mut head).is_ok();
        let ok = if whole && &head == b"UnityFS" { bundle(&mut f, &name, &mut out) } else { scene(&mut f, &name, &mut out) };
        read += ok.is_ok() as usize;
        if ok.is_err() && rel.starts_with("StreamingAssets/") && matches!(files::ext(&p).as_str(), "txt" | "json" | "csv" | "tsv" | "xml") {
            if let Ok(t) = files::read_text(&p) {
                out.document(&t, &name);
            }
        }
    }
    if read == 0 {
        return Err("Файлы игры не читаются. Скорее всего, автор их зашифровал.".into());
    }
    Ok(out.list)
}

// ── Подключение ──

fn has(v: &Value) -> bool {
    let name = |s: &Value| s.as_str().is_some_and(|s| s.trim_end_matches(".dll") == "OctopusBridge");
    v["names"].as_array().into_iter().flatten().any(name) || v["root"].as_array().into_iter().flatten().any(|x| name(&x["assemblyName"]))
}

fn parse(p: &Path) -> Res<Value> {
    serde_json::from_str(files::read_text(p)?.trim_start_matches('\u{feff}')).map_err(|e| files::err("Не удалось прочитать", p, e))
}

/// Вписать себя в список. Копия автора лежит рядом и возвращается байт в байт.
fn put(p: &Path, f: impl Fn(&mut Value) -> Option<()>) -> Res<()> {
    let mut v = parse(p)?;
    if has(&v) {
        return Ok(());
    }
    // Копия могла остаться от прошлой версии игры
    files::drop_backup(p);
    files::backup_once(p)?;
    f(&mut v).ok_or_else(|| files::err("Не удалось прочитать", p, "непонятное содержимое"))?;
    files::atomic_write(p, v.to_string().as_bytes())?;
    if parse(p)? != v {
        return Err(files::err("Не удалось записать", p, "файл записался с ошибкой"));
    }
    Ok(())
}

fn back(p: &Path) -> Res<()> {
    // Игру обновили поверх: наш след исчез сам, а старая копия только навредит
    if files::backup_path(p).is_file() && parse(p).map_or(true, |v| has(&v)) {
        files::atomic_write(p, &files::read_backup(p)?)?;
    }
    files::drop_backup(p);
    Ok(())
}

pub fn installed(game: &Game) -> bool {
    if il2cpp(&game.root) {
        return native_is_ours(&game.root.join(NATIVE_NAME));
    }
    dir(game).is_ok_and(|d| d.join("Managed").join(DLL_NAME).is_file() && (!old(&game.root, &d) || native_is_ours(&game.root.join(NATIVE_NAME))))
}

/// `font`: `None` менять, если нет букв, `always` всегда, `off` никогда.
pub fn install(game: &Game, dict: &Map<String, Value>, linked: bool, target: &str, font: Option<&str>) -> Res<()> {
    let data = dir(game)?;
    if let Some(e) = blocked(&game.root, &data) {
        return Err(e.into());
    }
    if DLL.is_empty() {
        return Err("Эта сборка программы сделана без плагина для Unity.".into());
    }
    let native = game.root.join(NATIVE_NAME);
    let (il2cpp, old) = (il2cpp(&game.root), old(&game.root, &data));
    if (il2cpp || old) && native.exists() && !native_is_ours(&native) {
        return Err("Рядом с игрой уже лежит чужой version.dll, обычно это загрузчик модов. Уберите его, чтобы подключить перевод.".into());
    }
    let letters = crate::font::letters(target);
    rgss::words(&game.root, dict, linked, &[("letters", letters), ("font", font.unwrap_or("auto"))])?;
    let load = || if std::fs::read(&native).ok().as_deref() == Some(NATIVE) { Ok(()) } else { files::atomic_write(&native, NATIVE) };
    if il2cpp {
        return load();
    }
    let dll = data.join("Managed").join(DLL_NAME);
    if std::fs::read(&dll).ok().as_deref() != Some(DLL) {
        files::atomic_write(&dll, DLL)?;
    }
    if old {
        return load().inspect_err(|_| {
            let _ = uninstall(game);
        });
    }
    let work = || {
        put(&data.join(LIBS), |v| {
            let n = v.get("names")?.as_array()?.len();
            if v.get("types")?.as_array()?.len() != n {
                return None;
            }
            v.get_mut("names")?.as_array_mut()?.push(DLL_NAME.into());
            // 16: библиотека игры, а не самой Unity
            v.get_mut("types")?.as_array_mut()?.push(16.into());
            Some(())
        })?;
        put(&data.join(STARTS), |v| {
            // 0: после загрузки первой сцены, когда движок уже готов
            v.get_mut("root")?.as_array_mut()?.push(json!({"assemblyName": "OctopusBridge", "nameSpace": "", "className": "OctopusBridge", "methodName": "Begin", "loadTypes": 0, "isUnityClass": false}));
            Some(())
        })
    };
    work().inspect_err(|_| {
        let _ = uninstall(game);
    })
}

pub fn uninstall(game: &Game) -> Res<()> {
    let native = game.root.join(NATIVE_NAME);
    if native_is_ours(&native) {
        files::remove(&native)?;
    }
    if il2cpp(&game.root) {
        return rgss::drop_words(&game.root);
    }
    let data = dir(game)?;
    // Сначала списки: если библиотека исчезнет раньше, игра будет её искать
    for n in [STARTS, LIBS] {
        back(&data.join(n))?;
    }
    files::remove(&data.join("Managed").join(DLL_NAME))?;
    rgss::drop_words(&game.root)
}

pub fn trouble(root: &Path) -> String {
    match files::read_text(&rgss::live(root).join("error.txt")) {
        Ok(t) => format!("Плагин перевода не запустился в этой игре: {}.", t.lines().next().unwrap_or("?")),
        Err(_) if data_dir(root, None).is_some_and(|d| old(root, &d)) => "Игра не вышла на связь. Поддержка Unity старше 2020.2 пробная и подходит не каждой игре.".into(),
        Err(_) if il2cpp(root) => "Игра не вышла на связь. Поддержка Unity IL2CPP пробная и подходит не каждой игре.".into(),
        Err(_) => "Игра не вышла на связь. Возможно, она запускает другой exe: добавьте в программу его.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_and_service_names() {
        for (s, want) in [
            ("Hello there, friend.", Some(false)),
            ("Start", Some(false)),
            ("QUIT", Some(false)),
            ("Ещё раз", Some(false)),
            ("村", Some(false)),
            ("isOpen", Some(true)),
            ("idle", Some(true)),
            ("PlayerController", Some(true)),
            ("Assets/Scenes/Town.unity", None),
            ("player_speed", None),
            ("UnityEngine.UI.Button, UnityEngine.UI, Version=1.0.0.0", None),
            ("<Keyboard>/space", None),
            ("x", None),
            ("123", None),
        ] {
            assert_eq!(looks(s), want, "{s}");
        }
    }

    #[test]
    fn table_cells() {
        assert_eq!(cells(r#"a,"b, ""c""",d"#, ','), ["a", "b, \"c\"", "d"]);
    }

    #[test]
    fn packed_blocks() {
        let mut z = vec![];
        lzma_rs::lzma_compress_with_options(&mut Cursor::new(b"hello hello hello"), &mut z, &lzma_rs::compress::Options { unpacked_size: lzma_rs::compress::UnpackedSize::SkipWritingToHeader }).unwrap();
        assert_eq!(unpack(1, z, 17).unwrap(), b"hello hello hello");
        assert!(unpack(9, vec![], 0).is_err());
    }
}
