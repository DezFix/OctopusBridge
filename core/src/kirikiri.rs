//! Kirikiri и её сценарии KAG (`.ks`). Файлы автора не трогаем: переведённые
//! сценарии кладём отдельным архивом `patch.xp3`, движок сам берёт его первым.

use crate::detect::Game;
use crate::{files, mask, project, wolf, Found, Res};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

macro_rules! rx {
    ($e:expr) => {{
        static R: OnceLock<regex::Regex> = OnceLock::new();
        R.get_or_init(|| regex::Regex::new($e).unwrap())
    }};
}

// ── Архив XP3 ──

const MARK: &[u8; 11] = b"XP3\r\n \n\x1a\x8b\x67\x01";
const LOCKED: &str = "Автор зашифровал сценарии игры. Защиту программа не обходит.";

struct Item {
    /// Сжат ли кусок, где он лежит и сколько занимает.
    parts: Vec<(bool, u64, u64)>,
    size: u64,
    sum: u32,
}

pub struct Xp3 {
    path: PathBuf,
    index: BTreeMap<String, Item>,
}

fn adler(d: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for c in d.chunks(5552) {
        for x in c {
            a += *x as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    b << 16 | a
}

/// Распаковать не больше обещанного: повреждённый архив не должен съесть память.
fn unzip(d: &[u8], size: u64) -> std::io::Result<Vec<u8>> {
    let mut out = vec![];
    flate2::read::ZlibDecoder::new(d).take(size).read_to_end(&mut out)?;
    Ok(out)
}

fn u64_at(d: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(d.get(at..at + 8)?.try_into().ok()?))
}

/// Куски вида «имя из четырёх букв, длина, данные».
fn chunks(d: &[u8]) -> Vec<(&[u8], &[u8])> {
    let (mut out, mut p) = (vec![], 0);
    while let (Some(name), Some(n)) = (d.get(p..p + 4), u64_at(d, p + 4)) {
        let Some(body) = usize::try_from(n).ok().and_then(|n| d.get(p + 12..(p + 12).checked_add(n)?)) else { break };
        out.push((name, body));
        p += 12 + body.len();
    }
    out
}

/// Где в файле начинается архив. Его приклеивают и к самому exe сразу за программой.
fn start(f: &mut File) -> std::io::Result<Option<u64>> {
    let mut head = [0; 11];
    f.seek(SeekFrom::Start(0))?;
    if f.read_exact(&mut head).is_err() {
        return Ok(None);
    }
    if &head == MARK {
        return Ok(Some(0));
    }
    if !head.starts_with(b"MZ") {
        return Ok(None);
    }
    let mut d = vec![];
    f.seek(SeekFrom::Start(0))?;
    f.take(32 << 20).read_to_end(&mut d)?;
    Ok((16..d.len().saturating_sub(10)).step_by(16).find(|i| &d[*i..*i + 11] == MARK).map(|i| i as u64))
}

impl Xp3 {
    /// `None`: в файле нет архива.
    pub fn open(path: &Path) -> Res<Option<Xp3>> {
        let bad = |e: std::io::Error| files::err("Не удалось прочитать архив", path, e);
        let mut f = File::open(path).map_err(bad)?;
        let Some(base) = start(&mut f).map_err(bad)? else { return Ok(None) };
        let index = Self::list(&mut f, base).map_err(bad)?;
        Ok(Some(Xp3 { path: path.into(), index }))
    }

    fn list(f: &mut File, base: u64) -> std::io::Result<BTreeMap<String, Item>> {
        let odd = || std::io::Error::other("необычный список файлов");
        let all = f.metadata()?.len();
        let mut index = BTreeMap::new();
        let num = |f: &mut File| -> std::io::Result<u64> {
            let mut b = [0; 8];
            f.read_exact(&mut b)?;
            Ok(u64::from_le_bytes(b))
        };
        f.seek(SeekFrom::Start(base + 11))?;
        // Список бывает из нескольких частей, у каждой есть ссылка на следующую
        for _ in 0..64 {
            let at = num(f)?.checked_add(base).ok_or_else(odd)?;
            f.seek(SeekFrom::Start(at))?;
            let mut flag = [0];
            f.read_exact(&mut flag)?;
            let packed = num(f)?;
            if packed > all {
                return Err(odd());
            }
            let size = if flag[0] & 7 == 1 { num(f)? } else { packed };
            let mut d = vec![0; packed as usize];
            f.read_exact(&mut d)?;
            if flag[0] & 7 == 1 {
                d = unzip(&d, size.min(1 << 30))?;
            }
            for (_, file) in chunks(&d).into_iter().filter(|c| c.0 == b"File") {
                Self::item(file, base, &mut index).ok_or_else(odd)?;
            }
            if flag[0] & 0x80 == 0 {
                break;
            }
        }
        Ok(index)
    }

    fn item(file: &[u8], base: u64, index: &mut BTreeMap<String, Item>) -> Option<()> {
        let list = chunks(file);
        let get = |n: &[u8]| list.iter().find(|c| c.0 == n).map(|c| c.1);
        let info = get(b"info")?;
        let n = u16::from_le_bytes(info.get(20..22)?.try_into().ok()?) as usize;
        let name: Vec<u16> = info.get(22..22 + n * 2)?.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let parts = get(b"segm")?.chunks_exact(28).map(|s| Some((s[0] & 7 == 1, u64_at(s, 4)?.checked_add(base)?, u64_at(s, 20)?))).collect::<Option<Vec<_>>>()?;
        let sum = get(b"adlr").and_then(|s| Some(u32::from_le_bytes(s.get(..4)?.try_into().ok()?))).unwrap_or(0);
        index.insert(String::from_utf16_lossy(&name).to_lowercase().replace('\\', "/"), Item { parts, size: u64_at(info, 4)?, sum });
        Some(())
    }

    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.index.keys()
    }

    pub fn read(&self, name: &str) -> Res<Vec<u8>> {
        let bad = |e: std::io::Error| files::err("Не удалось прочитать архив", &self.path, e);
        let it = self.index.get(name).ok_or("Файл не найден.")?;
        let mut f = File::open(&self.path).map_err(bad)?;
        let mut out = vec![];
        for (zip, at, len) in &it.parts {
            let mut d = vec![];
            f.seek(SeekFrom::Start(*at)).map_err(bad)?;
            (&mut f).take(*len).read_to_end(&mut d).map_err(bad)?;
            // Сжатый кусок не распаковался: его зашифровали поверх
            out.extend(if *zip { unzip(&d, it.size).map_err(|_| LOCKED)? } else { d });
        }
        // Сумма считается от исходного файла: не сошлась, значит, автор его зашифровал
        if out.len() as u64 != it.size || adler(&out) != it.sum {
            return Err(LOCKED.into());
        }
        Ok(out)
    }
}

/// Собрать архив из готовых файлов.
fn pack(list: &[(String, Vec<u8>)]) -> Res<Vec<u8>> {
    let zip = |d: &[u8]| -> std::io::Result<Vec<u8>> {
        let mut e = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        e.write_all(d)?;
        e.finish()
    };
    let chunk = |name: &[u8], d: &[u8]| [name, &(d.len() as u64).to_le_bytes(), d].concat();
    let mut out = [&MARK[..], &[0; 8]].concat();
    let mut index = vec![];
    for (name, d) in list {
        let z = zip(d).map_err(|e| e.to_string())?;
        let (size, packed, at) = ((d.len() as u64).to_le_bytes(), (z.len() as u64).to_le_bytes(), (out.len() as u64).to_le_bytes());
        let wide: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let info = [&[0; 4][..], &size, &packed, &((wide.len() / 2) as u16).to_le_bytes(), &wide].concat();
        let segm = [&1u32.to_le_bytes()[..], &at, &size, &packed].concat();
        index.extend(chunk(b"File", &[chunk(b"info", &info), chunk(b"segm", &segm), chunk(b"adlr", &adler(d).to_le_bytes())].concat()));
        out.extend(z);
    }
    let at = (out.len() as u64).to_le_bytes();
    out[11..19].copy_from_slice(&at);
    let z = zip(&index).map_err(|e| e.to_string())?;
    out.push(1);
    out.extend((z.len() as u64).to_le_bytes());
    out.extend((index.len() as u64).to_le_bytes());
    out.extend(z);
    Ok(out)
}

/// Текст в любой из записей, которые понимает движок. `None`: он перемешан нарочно.
fn text(d: &[u8]) -> Option<String> {
    let wide = |d: &[u8]| encoding_rs::UTF_16LE.decode_without_bom_handling(d).0.into_owned();
    match d {
        [0xff, 0xfe, rest @ ..] => Some(wide(rest)),
        // Режим 2 это просто сжатие, а 0 и 1 автор включает, чтобы текст не читали
        [0xfe, 0xfe, 2, 0xff, 0xfe, rest @ ..] => Some(wide(&unzip(rest.get(16..)?, u64_at(rest, 8)?.min(1 << 28)).ok()?)),
        [0xfe, 0xfe, ..] => None,
        _ => Some(crate::tyrano::text(d)).filter(|t| !t.contains('\0')),
    }
}

// ── Файлы игры ──

#[derive(Default, Serialize, Deserialize)]
struct Note {
    file: String,
    sum: u32,
}

fn note_path(root: &Path) -> PathBuf {
    root.join(project::DIR).join("kirikiri.json")
}

fn note(root: &Path) -> Option<Note> {
    serde_json::from_str(&files::read_text(&note_path(root)).ok()?).ok()
}

/// Наш ли это архив: игру могли обновить, и тогда под тем же именем лежит чужой.
fn ours(root: &Path) -> Option<PathBuf> {
    let n = note(root)?;
    let p = root.join(&n.file);
    (adler(&std::fs::read(&p).ok()?) == n.sum).then_some(p)
}

fn archives(root: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(root).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file() && files::ext(p) == "xp3").collect();
    // Чем дальше, тем главнее: сначала основной архив, в конце заплатки по порядку номеров
    v.sort_by_key(|p| {
        let n = stem(p);
        let patch = n.strip_prefix("patch").map(|x| x.parse::<u32>().unwrap_or(1));
        (if n == "data" { 0 } else if patch.is_some() { 2 } else { 1 }, patch, n)
    });
    v
}

fn stem(p: &Path) -> String {
    p.file_stem().unwrap_or_default().to_string_lossy().to_lowercase()
}

pub fn is_game(root: &Path) -> bool {
    !archives(root).is_empty() || root.join("data/startup.tjs").is_file()
}

/// Весь архив приклеен к exe, рядом с ним ничего нет.
pub fn inside(exe: &Path) -> bool {
    File::open(exe).and_then(|mut f| start(&mut f)).is_ok_and(|x| x.is_some())
}

enum From {
    Pack(usize),
    Disk(PathBuf),
}

pub struct Site {
    packs: Vec<Xp3>,
    /// Движок ищет файлы по одному имени, без папки. Позже найденный главнее.
    files: BTreeMap<String, (From, String)>,
    /// Одно имя дважды в одном месте: какой из двух возьмёт игра, не угадать.
    twins: HashSet<String>,
    trouble: Option<String>,
}

impl Site {
    pub fn open(root: &Path, exe: &Path) -> Site {
        let mut s = Site { packs: vec![], files: BTreeMap::new(), twins: HashSet::new(), trouble: None };
        let own = ours(root);
        let mut list = archives(root);
        list.retain(|p| Some(p) != own.as_ref());
        list.insert(0, exe.into());
        for (i, p) in list.iter().enumerate() {
            match Xp3::open(p) {
                Ok(Some(x)) => {
                    let k = s.packs.len();
                    s.add(x.names().map(|n| (n.clone(), From::Pack(k))).collect());
                    s.packs.push(x);
                }
                Ok(None) => {}
                Err(e) => s.trouble = Some(e),
            }
            if i == 0 {
                let dir = root.join("data");
                s.add(files::walk(&dir).into_iter().map(|p| (p.strip_prefix(&dir).unwrap_or(&p).to_string_lossy().replace('\\', "/"), From::Disk(p.clone()))).collect());
            }
        }
        s
    }

    fn add(&mut self, list: Vec<(String, From)>) {
        let mut seen = HashSet::new();
        for (path, from) in list {
            let name = path.rsplit('/').next().unwrap_or(&path).to_lowercase();
            // Более важный архив снимает сомнения, оставшиеся от прежнего
            if seen.insert(name.clone()) {
                self.twins.remove(&name);
            } else {
                self.twins.insert(name.clone());
            }
            self.files.insert(name, (from, path));
        }
    }

    fn read(&self, name: &str) -> Res<String> {
        let (from, path) = self.files.get(name).ok_or("Файл не найден.")?;
        let d = match from {
            From::Pack(i) => self.packs[*i].read(path)?,
            From::Disk(p) => std::fs::read(p).map_err(|e| files::err("Не удалось прочитать", p, e))?,
        };
        text(&d).ok_or_else(|| LOCKED.into())
    }

    /// Файлы с кодом и сценарии. `None`: прочитать не вышло.
    pub fn sources(&self) -> Vec<(String, Option<String>)> {
        self.files.keys().filter(|n| n.ends_with(".tjs") || n.ends_with(".ks")).map(|n| (n.clone(), self.read(n).ok())).collect()
    }

    /// Все имена в архивах вместе с самим архивом.
    pub fn packed(&self) -> Vec<(String, String)> {
        self.packs.iter().flat_map(|x| x.names().map(|n| (x.path.file_name().unwrap_or_default().to_string_lossy().into_owned(), n.clone()))).collect()
    }

    fn scenarios(&self) -> Res<Vec<(String, String)>> {
        let mut why = self.trouble.clone();
        let mut out = vec![];
        for n in self.files.keys().filter(|n| n.ends_with(".ks") && !self.twins.contains(*n)) {
            match self.read(n) {
                Ok(t) => out.push((n.clone(), t)),
                Err(e) => why = Some(e),
            }
        }
        if out.is_empty() {
            let built = self.files.keys().any(|n| n.ends_with(".scn") || n.ends_with(".psb"));
            return Err(why.unwrap_or_else(|| if built { "Сценарии этой игры собраны в двоичный вид. Читать его программа пока не умеет." } else { "В игре не найдены сценарии Kirikiri." }.into()));
        }
        Ok(out)
    }

    pub fn title(&self) -> Option<String> {
        let t = self.read("config.tjs").ok()?;
        let c = rx!(r#"(?m)^\s*;?\s*System\.title\s*=\s*"([^"\r\n]+)""#).captures(&t)?;
        Some(c[1].trim().to_string()).filter(|s| !s.is_empty())
    }
}

// ── Сценарий ──

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Say,
    /// Значение у тега, в кавычках или без них.
    Attr { quoted: bool },
    /// Название места в списке сохранений: `*метка|Название`.
    Title,
}

#[derive(Debug)]
struct Piece {
    at: Range<usize>,
    src: String,
    kind: Kind,
    who: String,
    /// Перед куском началась новая строка на экране.
    fresh: bool,
    /// Кусок стоит в самом начале строки файла.
    first: bool,
    /// По значению игра может искать голос или портрет.
    key: bool,
}

/// Теги, после которых текст на экране идёт с новой строки.
const FRESH: [&str; 6] = ["r", "p", "cm", "ct", "er", "locate"];
/// Теги внутри фразы: на них её не режем.
const INLINE: [&str; 8] = ["font", "resetfont", "ruby", "emb", "graph", "ch", "style", "resetstyle"];

struct Rules {
    /// Свои команды автора, внутри которых есть перенос строки.
    fresh: HashSet<String>,
    /// Конец строки в файле не считается переносом.
    joined: bool,
}

fn tag_name(t: &str) -> String {
    t.split(|c: char| c.is_whitespace() || c == ']').find(|s| !s.is_empty()).unwrap_or_default().to_lowercase()
}

/// Конец тега, который начинается в `at` со скобки.
fn tag_end(s: &str, at: usize) -> usize {
    let mut q = false;
    for (i, c) in s[at..].char_indices() {
        match c {
            '"' => q = !q,
            ']' if !q => return at + i + 1,
            _ => {}
        }
    }
    s.len()
}

/// Строки файла без знаков переноса и табуляции в начале: её движок пропускает.
fn rows(t: &str) -> Vec<Range<usize>> {
    let mut at = 0;
    t.split_inclusive('\n')
        .map(|l| {
            let from = at + l.len() - l.trim_start_matches('\t').len();
            let to = at + l.trim_end_matches(['\r', '\n']).len();
            at += l.len();
            from.min(to)..to
        })
        .collect()
}

fn scan(t: &str, rules: &Rules) -> Vec<Piece> {
    let mut out = vec![];
    let (mut script, mut who, mut fresh) = (false, String::new(), true);
    for row in rows(t) {
        let l = &t[row.clone()];
        let bare = l.trim_end_matches('\\');
        if script || matches!(bare, "[iscript]" | "@iscript") {
            script = !matches!(bare, "[endscript]" | "@endscript");
            continue;
        }
        fresh |= !rules.joined;
        match l.chars().next() {
            None | Some(';') => {}
            Some('*') => {
                who.clear();
                if let Some(i) = l.find('|') {
                    push(&mut out, t, row.start + i + 1..row.end, Kind::Title, "", false);
                }
            }
            Some('@') => {
                attrs(&mut out, t, row.start + 1..row.end, &mut who);
                fresh |= rules.fresh.contains(&tag_name(&l[1..]));
            }
            _ => {
                let end = row.start + bare.len();
                let (mut from, mut i) = (row.start, row.start);
                let say = |out: &mut Vec<Piece>, at: Range<usize>, who: &mut String, fresh: &mut bool| {
                    let first = at.start == row.start;
                    let name = rx!(r"^\s*【([^】\[\]]+)】").captures(&t[at.clone()]).map(|c| c.get(1).unwrap().range());
                    let mut at = at;
                    if let Some(n) = name.filter(|_| first) {
                        *who = t[at.start + n.start..at.start + n.end].trim().to_string();
                        push(out, t, at.start + n.start..at.start + n.end, Kind::Say, "", false);
                        at.start += n.end + '】'.len_utf8();
                    }
                    if push(out, t, at.clone(), Kind::Say, who, *fresh) {
                        out.last_mut().unwrap().first = at.start == row.start;
                        *fresh = false;
                    }
                };
                while i < end {
                    if t[i..].starts_with("[[") {
                        i += 2;
                    } else if t[i..].starts_with('[') {
                        let to = tag_end(&t[..end], i);
                        let name = tag_name(&t[i + 1..to]);
                        if !INLINE.contains(&name.as_str()) && name.is_ascii() {
                            say(&mut out, from..i, &mut who, &mut fresh);
                            attrs(&mut out, t, i + 1..to - t[..to].ends_with(']') as usize, &mut who);
                            fresh |= rules.fresh.contains(&name);
                            if matches!(name.as_str(), "p" | "cm" | "ct" | "er") {
                                who.clear();
                            }
                            from = to;
                        }
                        i = to;
                    } else {
                        i += t[i..].chars().next().map_or(1, char::len_utf8);
                    }
                }
                say(&mut out, from..end, &mut who, &mut fresh);
            }
        }
    }
    out
}

fn push(out: &mut Vec<Piece>, t: &str, at: Range<usize>, kind: Kind, who: &str, fresh: bool) -> bool {
    let s = &t[at.clone()];
    let from = at.start + s.len() - s.trim_start().len();
    let at = from..(at.start + s.trim_end().len()).max(from);
    // Подсказка чтения стоит посреди слова и переводу мешает
    let src = rx!(r"(?i)\[ruby\s[^\]]*\]").replace_all(&t[at.clone()], "").into_owned();
    let some = mask::strip("kirikiri", &src).chars().any(char::is_alphabetic);
    if some {
        out.push(Piece { at, src, kind, who: who.into(), fresh, first: false, key: false });
    }
    some
}

/// Надписи в значениях тега.
fn attrs(out: &mut Vec<Piece>, t: &str, at: Range<usize>, who: &mut String) {
    let s = &t[at.clone()];
    let tag = tag_name(s);
    if INLINE.contains(&tag.as_str()) || matches!(tag.as_str(), "eval" | "macro" | "if" | "elsif" | "loadplugin") {
        return;
    }
    let speaks = matches!(tag.as_str(), "nm" | "say" | "talk") || tag.contains("name");
    for c in rx!(r#"([A-Za-z_]+)\s*=\s*(?:"([^"]*)"|([^\s"\]]+))"#).captures_iter(s) {
        let (v, quoted) = c.get(2).map(|m| (m, true)).or(c.get(3).map(|m| (m, false))).unwrap();
        // `&f.name` и `%text` это значения, а не надписи. Латиница без пробелов похожа на имя файла
        if v.as_str().starts_with(['&', '%']) || v.as_str().is_ascii() && !v.as_str().trim().contains(' ') {
            continue;
        }
        let key = c[1].to_lowercase();
        let name = speaks && matches!(key.as_str(), "text" | "name" | "t" | "n" | "chara");
        if name {
            *who = v.as_str().trim().into();
        }
        if (name || matches!(key.as_str(), "text" | "caption" | "title")) && push(out, t, at.start + v.start()..at.start + v.end(), Kind::Attr { quoted }, "", false) {
            out.last_mut().unwrap().key = name;
        }
    }
}

fn rules(all: &[(String, String)], config: &str) -> Rules {
    let mut fresh: HashSet<String> = FRESH.iter().map(|s| s.to_string()).collect();
    let mut macros: HashMap<String, HashSet<String>> = HashMap::new();
    for (_, t) in all {
        let mut open: Option<String> = None;
        for c in rx!(r"(?m)^\t*@(\S[^\r\n]*)|\[([^\[\]]+)\]").captures_iter(t) {
            let body = c.get(1).or(c.get(2)).unwrap().as_str();
            match tag_name(body).as_str() {
                "macro" => open = rx!(r#"name\s*=\s*"?([^\s"\]]+)"#).captures(body).map(|c| c[1].to_lowercase()),
                "endmacro" => open = None,
                n => {
                    if let Some(m) = &open {
                        macros.entry(m.clone()).or_default().insert(n.into());
                    }
                }
            }
        }
    }
    // Команда вызывает другую команду, поэтому идём по кругу, пока находится новое
    loop {
        let more: Vec<String> = macros.iter().filter(|(k, v)| !fresh.contains(*k) && v.iter().any(|t| fresh.contains(t))).map(|x| x.0.clone()).collect();
        if more.is_empty() {
            break;
        }
        fresh.extend(more);
    }
    Rules { fresh, joined: rx!(r"(?m)^\s*;?\s*(?:global\.)?ignoreCR\s*=\s*(?:true|1)").is_match(config) }
}

/// Сколько клеток входит в строку окна: сам движок режет слова посередине.
fn window(config: &str) -> Option<usize> {
    let get = |k: &str| {
        let c = regex::Regex::new(&format!(r"(?m)^\s*;?\s*{k}\s*=\s*(\d+)\s*(?:-\s*(\d+))?\s*;")).unwrap().captures(config)?;
        let num = |i| c.get(i).and_then(|m: regex::Match| m.as_str().parse::<usize>().ok()).unwrap_or(0);
        num(1).checked_sub(num(2))
    };
    let room = get("mw")?.checked_sub(get("marginL").unwrap_or(8) + get("marginR").unwrap_or(8))?;
    let cells = (room * 2).checked_div(get("defaultFontSize")?)?;
    (cells >= 22).then(|| cells - 2)
}

fn width(s: &str) -> usize {
    wolf::cells(&mask::strip("kirikiri", s))
}

/// Перевод, который сценарий поймёт: лишняя скобка остановила бы игру ошибкой.
fn safe(p: &Piece, tr: &str) -> String {
    let one = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    match p.kind {
        Kind::Title => one(tr),
        Kind::Attr { quoted } => {
            let s = one(tr).replace(['"', '`'], "'");
            let s = if s.starts_with(['&', '%']) { format!(" {s}") } else { s };
            if quoted { s } else { format!("\"{s}\"") }
        }
        Kind::Say => {
            let (mut out, mut at) = (String::new(), 0);
            for m in rx!(r#"\[\[|\[(?:"[^"]*"|[^\]"\n])*\]"#).find_iter(tr) {
                out += &tr[at..m.start()].replace('[', "[[");
                out += m.as_str();
                at = m.end();
            }
            out + &tr[at..].replace('[', "[[")
        }
    }
}

fn rebuild(t: &str, dict: &Map<String, Value>, rules: &Rules, max: Option<usize>) -> Option<String> {
    let (mut out, mut at, mut col, mut changed) = (String::new(), 0, 0, false);
    for p in scan(t, rules) {
        if p.fresh {
            col = 0;
        }
        let Some(tr) = dict.get(&p.src).and_then(Value::as_str) else {
            col += if p.kind == Kind::Say { width(&p.src) } else { 0 };
            continue;
        };
        let mut s = safe(&p, tr);
        if p.kind == Kind::Say {
            let list = match max {
                // Перед куском в строке уже что-то есть: место под это занимает метка
                Some(max) => wolf::wrap_by(&format!("\u{1}{s}"), max, &|s| if s.starts_with('\u{1}') { col + width(&s[1..]) } else { width(s) }),
                None => s.split('\n').map(String::from).collect(),
            };
            let last = list.last().map_or(0, |l| width(l.trim_start_matches('\u{1}')));
            col = if list.len() > 1 { last } else { col + last };
            s = list.join("[r]").replace('\u{1}', "");
            // С этих знаков начинаются команды
            if p.first && s.starts_with([';', '*', '@']) {
                s.insert(0, ' ');
            }
        }
        out += &t[at..p.at.start];
        out += &s;
        at = p.at.end;
        changed = true;
    }
    changed.then(|| out + &t[at..])
}

// ── Наружу ──

pub fn extract(game: &Game) -> Res<Vec<Found>> {
    let site = Site::open(&game.root, &game.start);
    let all = site.scenarios()?;
    let rules = rules(&all, &site.read("config.tjs").unwrap_or_default());
    let mut out = vec![];
    for (n, t) in &all {
        for p in scan(t, &rules) {
            let place = if p.kind == Kind::Say { n.clone() } else { format!("{n}, меню") };
            let skip = p.key || mask::looks_like_code(&p.src);
            out.push(Found::new(p.src, place).skip(skip).by(p.who));
        }
    }
    Ok(out)
}

pub fn installed(root: &Path) -> bool {
    ours(root).is_some()
}

/// Имя архива, который игра возьмёт последним. Правила она хранит в своём же скрипте.
fn slot(root: &Path, site: &Site) -> Res<String> {
    let init: String = ["startup.tjs", "initialize.tjs"].iter().filter_map(|n| site.read(n).ok()).collect::<Vec<_>>().join("\n").to_lowercase();
    let own = ours(root);
    let taken: Vec<String> = archives(root).iter().filter(|p| Some(*p) != own.as_ref()).map(|p| stem(p)).filter(|n| n.starts_with("patch")).collect();
    let numbered = rx!(r#""patch"\s*\+"#).is_match(&init);
    if taken.is_empty() && init.contains("patch.xp3") {
        return Ok("patch.xp3".into());
    }
    if numbered {
        let n = (2..).find(|i| !taken.contains(&format!("patch{i}"))).unwrap();
        return Ok(format!("patch{n}.xp3"));
    }
    Err("Эта игра не подключает дополнительные архивы, поэтому вставить в неё перевод нельзя.".into())
}

pub fn install(game: &Game, dict: &Map<String, Value>) -> Res<()> {
    let root = &game.root;
    let site = Site::open(root, &game.start);
    let all = site.scenarios()?;
    let config = site.read("config.tjs").unwrap_or_default();
    let (rules, max) = (rules(&all, &config), window(&config));
    let list: Vec<(String, Vec<u8>)> = all
        .iter()
        .filter_map(|(n, t)| {
            let new = rebuild(t, dict, &rules, max)?;
            // В UTF-16 движок читает любые буквы, а не только японские
            Some((n.clone(), [0xff, 0xfe].into_iter().chain(new.encode_utf16().flat_map(u16::to_le_bytes)).collect()))
        })
        .collect();
    if list.is_empty() {
        return uninstall(root);
    }
    let to = root.join(slot(root, &site)?);
    let data = pack(&list)?;
    if ours(root).is_some_and(|p| p != to) {
        uninstall(root)?;
    }
    if to.exists() && ours(root).is_none() {
        return Err(files::err("Не удалось записать", &to, "такой файл уже есть"));
    }
    // Сначала пишем рядом и проверяем: игра не должна увидеть сломанный архив
    let tmp = root.join(project::DIR).join("kirikiri.xp3");
    files::atomic_write(&tmp, &data)?;
    let back = Xp3::open(&tmp)?.is_some_and(|x| list.iter().all(|(n, d)| x.read(n).as_ref() == Ok(d)));
    files::remove(&tmp)?;
    if !back {
        return Err(files::err("Перевод не сложился в файл", &to, "архив не читается"));
    }
    files::atomic_write(&to, &data)?;
    let n = Note { file: to.file_name().unwrap_or_default().to_string_lossy().into_owned(), sum: adler(&data) };
    let saved = serde_json::to_vec_pretty(&n).map_err(|e| e.to_string()).and_then(|d| files::atomic_write(&note_path(root), &d));
    if saved.is_err() {
        // Без записи программа не узнала бы свой архив и не смогла бы его убрать
        files::remove(&to)?;
    }
    saved
}

pub fn uninstall(root: &Path) -> Res<()> {
    if let Some(p) = ours(root) {
        files::remove(&p)?;
    }
    files::remove(&note_path(root))?;
    Ok(())
}
