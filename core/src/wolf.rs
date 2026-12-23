//! Wolf RPG Editor. Скриптов в игре нет, и дать ей свой мы не можем, поэтому
//! это единственный движок, где перевод вписывается в файлы: до запуска, с копией
//! и полным возвратом. Архивы `.wolf` при этом распаковываются рядом.

use crate::detect::Game;
use crate::dxa::Dxa;
use crate::{files, mask, project, Found, Res};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

// ── Где лежат файлы ──

/// Что программа распаковала и отложила. По этому списку всё возвращается назад.
#[derive(Default, Serialize, Deserialize)]
struct Note {
    files: Vec<String>,
    packs: Vec<String>,
}

fn note_path(root: &Path) -> PathBuf {
    root.join(project::DIR).join("wolf.json")
}

fn note(root: &Path) -> Note {
    files::read_text(&note_path(root)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

struct Store {
    /// Путь архива без пометки копии и он сам.
    packs: Vec<(PathBuf, Dxa)>,
    trouble: Option<String>,
}

enum From {
    Pack(usize, String),
    Disk,
}

struct Text {
    dest: PathBuf,
    from: From,
}

fn is_text(name: &str) -> bool {
    // Старые копии, которые редактор складывает сам: игра их не читает
    if name.to_lowercase().contains("autobackup") {
        return false;
    }
    matches!(files::ext(Path::new(name)).as_str(), "dat" | "mps")
}

/// Архив распаковывается в папку со своим именем.
fn out_dir(pack: &Path) -> PathBuf {
    pack.with_extension("")
}

fn pack_files(root: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = [root.to_path_buf(), root.join("Data")]
        .iter()
        .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()))
        .filter(|p| p.is_file())
        .filter_map(|p| {
            let s = p.to_string_lossy().into_owned();
            let low = s.to_lowercase();
            low.strip_suffix(".ob_backup").unwrap_or(&low).ends_with(".wolf").then(|| PathBuf::from(&s[..s.len() - if low.ends_with(".ob_backup") { 10 } else { 0 }]))
        })
        .filter(|p| p.parent() != Some(root) || p.file_stem().is_some_and(|s| s.eq_ignore_ascii_case("data")))
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Движок узнаём по его папке данных или архиву.
pub fn is_game(root: &Path) -> bool {
    root.join("Data/BasicData/Game.dat").is_file() || !pack_files(root).is_empty()
}

pub fn packs(root: &Path) -> Vec<(String, Dxa)> {
    let s = Store::open(root);
    s.packs.into_iter().filter(|p| p.0.is_file()).map(|(p, d)| (p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/"), d)).collect()
}

impl Store {
    fn open(root: &Path) -> Self {
        let mut s = Store { packs: vec![], trouble: None };
        for p in pack_files(root) {
            let bak = files::backup_path(&p);
            match Dxa::open(if p.is_file() { &p } else { &bak }) {
                Ok(d) => s.packs.push((p, d)),
                Err(e) => s.trouble = Some(e),
            }
        }
        s
    }

    fn texts(&self, root: &Path) -> Vec<Text> {
        let ours: HashSet<PathBuf> = note(root).files.iter().map(|f| root.join(f)).collect();
        let mut out: BTreeMap<String, Text> = BTreeMap::new();
        for (i, (p, d)) in self.packs.iter().enumerate() {
            for n in d.index.keys().filter(|n| is_text(n)) {
                let dest = out_dir(p).join(n);
                // Файл рядом с архивом положил автор или игрок: берём его
                let from = if dest.is_file() && !ours.contains(&dest) { From::Disk } else { From::Pack(i, n.clone()) };
                out.insert(dest.to_string_lossy().to_lowercase(), Text { dest, from });
            }
        }
        for dest in files::walk(&root.join("Data")) {
            if is_text(&dest.to_string_lossy()) {
                out.entry(dest.to_string_lossy().to_lowercase()).or_insert(Text { dest, from: From::Disk });
            }
        }
        out.into_values().collect()
    }

    /// Файл, каким его сделал автор.
    fn original(&self, t: &Text) -> Res<Vec<u8>> {
        match &t.from {
            From::Pack(i, n) => self.packs[*i].1.read(n),
            From::Disk => {
                let bak = files::backup_path(&t.dest);
                let p = if bak.is_file() { &bak } else { &t.dest };
                std::fs::read(p).map_err(|e| files::err("Не удалось прочитать", p, e))
            }
        }
    }

    /// Имена картинок и музыки: автор часто пишет их без расширения.
    fn resources(&self, root: &Path) -> HashSet<String> {
        let packed = self.packs.iter().flat_map(|(_, d)| d.index.keys().cloned());
        let loose = files::walk(&root.join("Data")).into_iter().map(|p| p.to_string_lossy().into_owned());
        packed.chain(loose).filter(|n| !is_text(n)).filter_map(|n| Some(Path::new(&n).file_stem()?.to_string_lossy().to_lowercase())).collect()
    }
}

// ── Разбор файлов ──

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Say,
    Text,
    /// Сравнение: переводится вместе со всеми, но само по себе не текст.
    Check,
}

#[derive(Debug)]
struct Slot {
    at: usize,
    /// Вместе с длиной впереди.
    end: usize,
    text: String,
    kind: Kind,
    place: String,
    /// Для реплики: вся команда и место, где записано число команд.
    cmd: (usize, usize, usize),
}

struct Doc {
    /// Файл после распаковки и место, с которого он был сжат.
    data: Vec<u8>,
    packed: Option<usize>,
    utf8: bool,
    slots: Vec<Slot>,
    /// Имена, по которым игра ищет данные и события.
    names: Vec<String>,
    /// Числа, которые зависят от длины файла (Game.dat).
    sizes: Vec<usize>,
    title: String,
    /// Место, где записано число команд у события, которое идёт всё время.
    always: Option<usize>,
}

struct Cur<'a> {
    d: &'a [u8],
    i: usize,
    utf8: bool,
}

type Bad<T> = Result<T, &'static str>;
const CUT: &str = "файл обрывается";

impl Cur<'_> {
    fn raw(&mut self, n: usize) -> Bad<&[u8]> {
        let e = self.i.checked_add(n).filter(|e| *e <= self.d.len()).ok_or(CUT)?;
        let r = &self.d[self.i..e];
        self.i = e;
        Ok(r)
    }
    fn u8(&mut self) -> Bad<u8> {
        Ok(self.raw(1)?[0])
    }
    fn u32(&mut self) -> Bad<u32> {
        Ok(u32::from_le_bytes(self.raw(4)?.try_into().unwrap()))
    }
    fn count(&mut self) -> Bad<usize> {
        let n = self.u32()? as usize;
        if n > self.d.len() { Err("незнакомое устройство файла") } else { Ok(n) }
    }
    fn is(&mut self, what: &[u8]) -> Bad<()> {
        if self.raw(what.len())? == what { Ok(()) } else { Err("незнакомое устройство файла") }
    }
    fn str(&mut self) -> Bad<(usize, String)> {
        let at = self.i;
        let n = self.count()?;
        if n == 0 {
            return Err("незнакомое устройство файла");
        }
        let utf8 = self.utf8;
        let b = self.raw(n)?;
        let b = b.strip_suffix(b"\0").unwrap_or(b);
        Ok((at, if utf8 { String::from_utf8_lossy(b).into_owned() } else { encoding_rs::SHIFT_JIS.decode_without_bom_handling(b).0.into_owned() }))
    }
    fn strs(&mut self) -> Bad<()> {
        for _ in 0..self.count()? {
            self.str()?;
        }
        Ok(())
    }
}

fn route(c: &mut Cur) -> Bad<()> {
    c.raw(6)?;
    for _ in 0..c.count()? {
        c.u8()?;
        let n = c.u8()? as usize;
        c.raw(n * 4)?;
        c.is(&[1, 0])?;
    }
    Ok(())
}

/// Команды события. `tail`: в версии 3.5 у каждой команды есть хвост.
fn commands(c: &mut Cur, tail: bool, place: &str, slots: &mut Vec<Slot>, names: &mut Vec<String>) -> Bad<()> {
    let count_at = c.i;
    for _ in 0..c.count()? {
        let start = c.i;
        let n = (c.u8()? as usize).checked_sub(1).ok_or("незнакомое устройство файла")?;
        let code = c.u32()?;
        let mut args = vec![];
        for _ in 0..n {
            args.push(c.u32()?);
        }
        c.u8()?;
        let first = slots.len();
        for i in 0..c.u8()? {
            let (at, text) = c.str()?;
            let kind = match (code, i) {
                (101, _) => Kind::Say,
                (102, _) | (122, 0) | (250, 0) | (210 | 300, 1..) => Kind::Text,
                // Картинка бывает из файла, а бывает надписью
                (150, 0) if args.first().is_some_and(|a| a >> 4 & 7 == 2) => Kind::Text,
                (112, _) => Kind::Check,
                (250, 1..) | (300, 0) => {
                    names.push(text);
                    continue;
                }
                _ => continue,
            };
            slots.push(Slot { at, end: c.i, text, kind, place: place.into(), cmd: (start, 0, count_at) });
        }
        match c.u8()? {
            0 => {}
            1 => route(c)?,
            _ => return Err("незнакомое устройство файла"),
        }
        if tail {
            let n = c.u8()? as usize;
            c.raw(n)?;
        }
        let end = c.i;
        slots[first..].iter_mut().for_each(|s| s.cmd.1 = end);
    }
    Ok(())
}

/// Запуск события «параллельно, всегда».
const ALWAYS: u8 = 3;
/// Системные переменные движка: мышь листает текст и выбирает ответы, курсор виден.
/// Движок умеет это сам, но авторы редко включают.
const MOUSE: [u32; 2] = [9_000_073, 9_000_074];

/// Команда «переменная = 1».
fn turn_on(var: u32) -> Vec<u8> {
    let mut o = vec![5];
    [121, var, 1, 0, 0].iter().for_each(|n| o.extend(n.to_le_bytes()));
    o.extend([0, 0, 0]);
    o
}

const MAP: &[u8] = b"\0\0\0\0\0\0\0\0\0\0WOLFM\0";

fn parse(name: &str, src: &[u8]) -> Bad<Doc> {
    let low = name.to_lowercase();
    let base = low.rsplit(['/', '\\']).next().unwrap_or(&low);
    let map = base.ends_with(".mps");
    if src.get(1) == Some(&0x50) || (!map && src.first() != Some(&0)) {
        return Err("файл защищён автором");
    }
    let mut data = src.to_vec();
    let mut packed = None;
    let utf8 = if map { src.get(16) == Some(&0x55) } else { src.get(6) == Some(&0x55) };
    let version = if map { src.get(20) } else { src.get(10) }.copied().ok_or(CUT)?;
    let at = match (map, base) {
        (true, _) if version >= 0x65 => Some(25),
        (false, "commonevent.dat") if matches!(version, 0x93 | 0xcc) => Some(11),
        (false, "game.dat") => None,
        (false, _) if version == 0xc4 => Some(11),
        _ => None,
    };
    if let Some(at) = at {
        let n = |i: usize| src.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize).ok_or(CUT);
        let body = src.get(at + 8..at + 8 + n(at + 4)?).ok_or(CUT)?;
        data.truncate(at);
        data.extend(unlz4(body, n(at)?).ok_or("сжатие повреждено")?);
        packed = Some(at);
    }
    let mut c = Cur { d: &data, i: 0, utf8 };
    let (mut slots, mut names, mut sizes, mut title, mut always) = (vec![], vec![], vec![], String::new(), None);
    let mark = if utf8 { 0x55 } else { 0 };
    if map {
        c.is(MAP)?;
        c.raw(9)?;
        c.str()?;
        c.u32()?;
        let (w, h, n) = (c.count()?, c.count()?, c.count()?);
        let new = version >= 0x67;
        let layers = if new { (c.u32()?, c.count()?).1 } else { 3 };
        if data.len() > c.i + 1 {
            let empty = utf8 && data.get(c.i..c.i + 4) == Some(&[0xff; 4]);
            c.raw(if empty { 4 } else { w.checked_mul(h).and_then(|x| x.checked_mul(layers * 4)).ok_or(CUT)? })?;
        }
        let place = name.rsplit(['/', '\\']).next().unwrap_or(name);
        for _ in 0..n {
            c.is(&[0x6f, 0x39, 0x30, 0, 0])?;
            c.u32()?;
            c.str()?;
            c.raw(8)?;
            let pages = c.count()?;
            c.is(&[0; 4])?;
            for _ in 0..pages {
                c.is(&[0x79])?;
                c.u32()?;
                c.str()?;
                c.raw(4 + 37)?;
                route(&mut c)?;
                commands(&mut c, new, place, &mut slots, &mut names)?;
                let more = c.u32()? > 3;
                c.raw(if more { 4 } else { 3 })?;
                c.is(&[0x7a])?;
            }
            c.is(&[0x70])?;
        }
        c.is(&[0x66])?;
    } else if base == "game.dat" {
        c.is(&[0, 0x57, 0, 0, 0x4f, 0x4c, mark, 0x46, 0x4d, 0])?;
        let n = c.count()?;
        c.raw(n)?;
        for i in 0..c.count()? {
            if i == 2 {
                // Здесь ключ, а не строка
                let n = c.count()?;
                c.raw(n)?;
                continue;
            }
            let (at, text) = c.str()?;
            if i == 0 {
                title = text.clone();
            }
            if matches!(i, 0 | 8 | 11 | 12) {
                slots.push(Slot { at, end: c.i, text, kind: Kind::Text, place: "Название игры".into(), cmd: (0, 0, 0) });
            }
        }
        sizes.push(c.i);
        c.raw(8)?;
        let n = c.count()?;
        c.raw(n * 2)?;
        sizes.extend([c.i, c.i + 4]);
        c.raw(8)?;
    } else if base == "commonevent.dat" {
        c.is(&[0, 0x57, 0, 0, 0x4f, 0x4c, mark, 0x46, 0x43, 0])?;
        c.u8()?;
        let new = packed.is_some();
        for _ in 0..c.count()? {
            c.is(&[0x8e])?;
            let run = c.raw(15)?[4] & 15;
            c.str()?;
            // Устройство команд версии 3.5 другое, в неё свои не вписываем
            if run == ALWAYS && !new && always.is_none() {
                always = Some(c.i);
            }
            commands(&mut c, new, "Общие события", &mut slots, &mut names)?;
            c.str()?;
            c.str()?;
            c.is(&[0x8f])?;
            c.strs()?;
            let n = c.count()?;
            c.raw(n)?;
            for _ in 0..c.count()? {
                c.strs()?;
            }
            for _ in 0..c.count()? {
                let n = c.count()?;
                c.raw(n * 4)?;
            }
            c.raw(0x1d)?;
            for _ in 0..100 {
                c.str()?;
            }
            c.is(&[0x91])?;
            c.str()?;
            match c.u8()? {
                0x91 => {}
                0x92 => {
                    c.str()?;
                    c.u32()?;
                    c.is(&[0x92])?;
                }
                _ => return Err("незнакомое устройство файла"),
            }
        }
    } else {
        c.is(&[0, 0x57, 0, 0, 0x4f, 0x4c, mark, 0x46, 0x4d, 0])?;
        c.u8()?;
        for _ in 0..c.count()? {
            c.is(&[0xfe, 0xff, 0xff, 0xff])?;
            let how = c.u32()?;
            let fields = c.count()?;
            if how == 0x1d4c0 {
                c.str()?;
            }
            let mut text = 0;
            for _ in 0..fields {
                text += (c.u32()? >= 2000) as usize;
            }
            for _ in 0..c.count()? {
                c.raw((fields - text) * 4)?;
                for _ in 0..text {
                    let (at, text) = c.str()?;
                    slots.push(Slot { at, end: c.i, text, kind: Kind::Text, place: "База данных".into(), cmd: (0, 0, 0) });
                }
            }
        }
    }
    Ok(Doc { data, packed, utf8, slots, names, sizes, title, always })
}

fn unlz4(s: &[u8], size: usize) -> Option<Vec<u8>> {
    if size > 1 << 30 {
        return None;
    }
    let mut out = Vec::with_capacity(size);
    let mut i = 0;
    let long = |i: &mut usize, n: usize| -> Option<usize> {
        let mut n = n;
        if n == 15 {
            loop {
                let b = *s.get(*i)? as usize;
                *i += 1;
                n += b;
                if b != 255 {
                    break;
                }
            }
        }
        Some(n)
    };
    while i < s.len() {
        let t = s[i] as usize;
        i += 1;
        let n = long(&mut i, t >> 4)?;
        out.extend(s.get(i..i.checked_add(n)?)?);
        i += n;
        if i == s.len() {
            break;
        }
        let back = u16::from_le_bytes(s.get(i..i + 2)?.try_into().unwrap()) as usize;
        i += 2;
        let n = long(&mut i, t & 15)? + 4;
        let from = out.len().checked_sub(back).filter(|_| back > 0)?;
        for k in 0..n {
            out.push(out[from + k]);
        }
    }
    (out.len() == size).then_some(out)
}

/// Без сжатия, но по всем правилам: игре всё равно, а нам меньше кода.
fn lz4(d: &[u8]) -> Vec<u8> {
    let mut out = vec![(d.len().min(15) as u8) << 4];
    if d.len() >= 15 {
        let n = d.len() - 15;
        out.extend(std::iter::repeat_n(255, n / 255));
        out.push((n % 255) as u8);
    }
    out.extend(d);
    out
}

// ── Текст ──

/// Буквы, которых нет в японской кодировке, заменяем похожими.
fn encode(s: &str, utf8: bool) -> Vec<u8> {
    if utf8 {
        return s.as_bytes().to_vec();
    }
    let mut out = vec![];
    for ch in s.chars() {
        let mut b = [0; 4];
        let (r, _, bad) = encoding_rs::SHIFT_JIS.encode(ch.encode_utf8(&mut b));
        if !bad {
            out.extend(&*r);
            continue;
        }
        let near = match ch {
            'і' | 'ї' | 'í' | 'ì' | 'î' | 'ï' | 'ı' => "i",
            'І' | 'Ї' | 'Í' | 'Ì' | 'Î' | 'Ï' | 'İ' => "I",
            'є' => "э",
            'Є' => "Э",
            'ґ' => "г",
            'Ґ' => "Г",
            'ў' => "у",
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ą' | 'ă' => "a",
            'Á' | 'À' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Ą' => "A",
            'é' | 'è' | 'ê' | 'ë' | 'ę' | 'ě' => "e",
            'É' | 'È' | 'Ê' | 'Ë' | 'Ę' => "E",
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' | 'ő' => "o",
            'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => "O",
            'ú' | 'ù' | 'û' | 'ü' | 'ů' | 'ű' => "u",
            'Ú' | 'Ù' | 'Û' | 'Ü' => "U",
            'ç' | 'ć' | 'č' => "c",
            'Ç' | 'Ć' | 'Č' => "C",
            'ñ' | 'ń' | 'ň' => "n",
            'Ñ' => "N",
            'ł' => "l",
            'Ł' => "L",
            'ś' | 'š' | 'ş' => "s",
            'Ś' | 'Š' | 'Ş' => "S",
            'ź' | 'ż' | 'ž' => "z",
            'Ż' | 'Ž' => "Z",
            'ğ' => "g",
            'ř' => "r",
            'ý' => "y",
            'ß' => "ss",
            '«' | '»' | '„' => "\"",
            '–' | '—' | '−' => "-",
            '\u{a0}' | '\u{202f}' => " ",
            '¿' | '¡' => "",
            _ => "?",
        };
        out.extend(near.as_bytes());
    }
    out
}

/// Ширина на экране: в японских шрифтах русская буква занимает две клетки.
fn width(s: &str) -> usize {
    mask::strip("wolf", s).chars().map(|c| if c.is_ascii() || matches!(c as u32, 0xff61..=0xff9f | 0xa0..=0x24f) { 1 } else { 2 }).sum()
}

/// Одна фраза, разложенная по строкам, или список, где строки сами по себе.
fn prose(s: &str) -> bool {
    let w: Vec<usize> = s.lines().map(width).collect();
    let max = w.iter().max().copied().unwrap_or(0);
    max >= 20 && w[..w.len() - 1].iter().all(|x| x * 10 >= max * 6)
}

/// Куски, которые переводятся отдельно.
fn units(s: &str, kind: Kind) -> Vec<String> {
    let s = s.replace('\r', "");
    if kind == Kind::Say || !s.trim().contains('\n') || prose(s.trim_end()) {
        return vec![s.trim_end_matches('\n').into()];
    }
    s.split('\n').map(String::from).collect()
}

fn wrap(s: &str, max: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for par in s.split('\n') {
        let mut line = String::new();
        for word in par.split(' ') {
            let next = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if width(&next) <= max || line.is_empty() {
                line = next;
            } else {
                out.push(std::mem::replace(&mut line, word.into()));
            }
        }
        // Язык без пробелов режем по буквам, код при этом остаётся целым
        while width(&line) > max && !line.contains(' ') && !line.contains('\\') {
            let cut = line.char_indices().map(|(i, _)| i).skip(1).take_while(|i| width(&line[..*i]) <= max).last().unwrap_or(line.len());
            if cut == line.len() {
                break;
            }
            let rest = line.split_off(cut);
            out.push(std::mem::replace(&mut line, rest));
        }
        out.push(line);
    }
    out
}

/// Окно реплик: сколько клеток в ширину и строк в высоту, судя по самой игре.
fn window(docs: &[(usize, Doc)]) -> (usize, usize) {
    let (mut w, mut h) = (vec![], vec![]);
    for s in docs.iter().flat_map(|d| &d.1.slots).filter(|s| s.kind == Kind::Say) {
        w.extend(s.text.lines().map(width));
        h.push(body(&s.text).1.trim_end().lines().count());
    }
    let top = |mut v: Vec<usize>, no| {
        v.sort();
        v.get(v.len().saturating_sub(1 + v.len() / 100)).copied().unwrap_or(no)
    };
    (top(w, 44).max(24), top(h, 3).max(2))
}

/// `@1` в первой строке это портрет, он нужен каждому окну реплики.
fn body(s: &str) -> (&str, &str) {
    match s.split_once('\n') {
        Some((a, b)) if a.trim_end().strip_prefix('@').is_some_and(|x| !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit() || c == b'-')) => s.split_at(s.len() - b.len()),
        _ => ("", s),
    }
}


// ── Наружу ──

fn read_all(game: &Game) -> Res<(Store, Vec<Text>, Vec<(usize, Doc)>)> {
    let store = Store::open(&game.root);
    let texts = store.texts(&game.root);
    let (mut docs, mut why) = (vec![], store.trouble.clone());
    for (i, t) in texts.iter().enumerate() {
        let name = t.dest.to_string_lossy();
        match store.original(t).and_then(|d| parse(&name, &d).map_err(|e| files::err("Не удалось разобрать", &t.dest, e))) {
            Ok(d) => docs.push((i, d)),
            Err(e) => why = Some(why.unwrap_or(e)),
        }
    }
    if docs.iter().all(|d| d.1.slots.is_empty()) {
        return Err(why.unwrap_or_else(|| "В папке Data нет файлов игры.".into()));
    }
    Ok((store, texts, docs))
}

pub fn title(root: &Path) -> Option<String> {
    let store = Store::open(root);
    let t = store.texts(root).into_iter().find(|t| t.dest.file_name().is_some_and(|n| n.eq_ignore_ascii_case("game.dat")))?;
    let d = parse("Game.dat", &store.original(&t).ok()?).ok()?;
    Some(d.title.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn extract(game: &Game) -> Res<Vec<Found>> {
    let (store, _, docs) = read_all(game)?;
    let res = store.resources(&game.root);
    let names: HashSet<&String> = docs.iter().flat_map(|d| &d.1.names).filter(|n| !n.is_empty()).collect();
    let checks: HashSet<&String> = docs.iter().flat_map(|d| &d.1.slots).filter(|s| s.kind == Kind::Check).map(|s| &s.text).collect();
    let mut out = vec![];
    for s in docs.iter().flat_map(|d| &d.1.slots).filter(|s| s.kind != Kind::Check) {
        for src in units(&s.text, s.kind) {
            let t = src.trim();
            if !mask::strip("wolf", t).chars().any(char::is_alphabetic) {
                continue;
            }
            let ascii_key = t.is_ascii() && !t.contains(' ') && !mask::looks_like_word(t);
            let skip = s.kind != Kind::Say
                && (names.contains(&s.text) || checks.contains(&s.text) || res.contains(&t.to_lowercase()) || is_file(t) || mask::looks_like_code(t) || ascii_key);
            out.push(Found { src, place: s.place.clone(), skip });
        }
    }
    Ok(out)
}

fn is_file(s: &str) -> bool {
    matches!(files::ext(Path::new(s)).as_str(), "png" | "jpg" | "jpeg" | "bmp" | "gif" | "ogg" | "mp3" | "wav" | "mid" | "midi" | "avi" | "mp4" | "wmv" | "mps" | "dat" | "txt" | "ttf" | "otf" | "sav" | "wolf")
}

/// Файл с переводом. `None`: менять в нём нечего.
fn translate(d: &Doc, dict: &Map<String, Value>, names: &HashSet<&String>, (w, h): (usize, usize), mouse: bool) -> Option<Vec<u8>> {
    let mut edits: Vec<(usize, usize, Vec<u8>)> = vec![];
    let mut more: BTreeMap<usize, u32> = BTreeMap::new();
    let pack = |s: &str| {
        let mut b = encode(s, d.utf8);
        b.push(0);
        let mut out = (b.len() as u32).to_le_bytes().to_vec();
        out.extend(b);
        out
    };
    for s in d.slots.iter().filter(|s| !names.contains(&s.text)) {
        let mut hit = false;
        let list: Vec<String> = units(&s.text, s.kind).into_iter().map(|u| match dict.get(&u).and_then(Value::as_str) {
            Some(t) => { hit = true; t.to_string() }
            None => u,
        }).collect();
        if !hit {
            continue;
        }
        let nl = if s.text.contains("\r\n") { "\r\n" } else { "\n" };
        if s.kind != Kind::Say {
            let lines = s.text.trim_end().lines().count();
            let mut text = list.join("\n");
            if list.len() == 1 && lines > 1 {
                // Окно подписи неизвестно: держим столько же строк, сколько было
                let mut max = s.text.lines().map(width).max().unwrap_or(0).max(8);
                while wrap(&text, max).len() > lines && max < 400 {
                    max += 2;
                }
                text = wrap(&text, max).join("\n");
            }
            edits.push((s.at, s.end, pack(&text.replace('\n', nl))));
            continue;
        }
        let (face, text) = body(&list[0]);
        let lines = wrap(text, w);
        for (i, part) in lines.chunks(h).enumerate() {
            let text = pack(&format!("{}{}", face.replace(['\r', '\n'], "") + if face.is_empty() { "" } else { nl }, part.join(nl)));
            if i == 0 {
                edits.push((s.at, s.end, text));
            } else {
                // Не влезло в окно: продолжаем ещё одной такой же командой
                let mut cmd = d.data[s.cmd.0..s.at].to_vec();
                cmd.extend(text);
                cmd.extend(&d.data[s.end..s.cmd.1]);
                edits.push((s.cmd.1, s.cmd.1, cmd));
                *more.entry(s.cmd.2).or_default() += 1;
            }
        }
    }
    if let Some(at) = d.always.filter(|_| mouse) {
        edits.push((at + 4, at + 4, MOUSE.iter().flat_map(|v| turn_on(*v)).collect()));
        *more.entry(at).or_default() += MOUSE.len() as u32;
    }
    if edits.is_empty() {
        return None;
    }
    let num = |at: usize| u32::from_le_bytes(d.data[at..at + 4].try_into().unwrap());
    edits.extend(more.into_iter().map(|(at, n)| (at, at + 4, (num(at) + n).to_le_bytes().to_vec())));
    let grow: i64 = edits.iter().map(|e| e.2.len() as i64 - (e.1 - e.0) as i64).sum();
    edits.extend(d.sizes.iter().map(|&at| (at, at + 4, ((num(at) as i64 + grow) as u32).to_le_bytes().to_vec())));
    edits.sort_by_key(|e| (e.0, e.1));
    let (mut out, mut at) = (vec![], 0);
    for (a, b, new) in edits {
        out.extend(&d.data[at..a]);
        out.extend(new);
        at = b;
    }
    out.extend(&d.data[at..]);
    if let Some(from) = d.packed {
        let body = out.split_off(from);
        let z = lz4(&body);
        out.extend((body.len() as u32).to_le_bytes());
        out.extend((z.len() as u32).to_le_bytes());
        out.extend(z);
    }
    Some(out)
}

pub fn installed(root: &Path) -> bool {
    note_path(root).is_file()
}

fn save(root: &Path, n: &Note) -> Res<()> {
    files::atomic_write(&note_path(root), &serde_json::to_vec_pretty(n).map_err(|e| e.to_string())?)
}

/// `mouse`: включить мышь в сообщениях и выборах.
pub fn install(game: &Game, dict: &Map<String, Value>, mouse: bool) -> Res<()> {
    let root = &game.root;
    let r = put(root, game, dict, mouse);
    // Полдела хуже, чем ничего: игра без части файлов не запустится
    if r.is_err() && !note(root).packs.is_empty() {
        uninstall(root)?;
    }
    r
}

fn put(root: &Path, game: &Game, dict: &Map<String, Value>, mouse: bool) -> Res<()> {
    let (mut store, texts, docs) = read_all(game)?;
    if mouse && docs.iter().all(|d| d.1.always.is_none()) {
        return Err("В этой игре мышь включить не получится: в ней нет подходящего события, или она сделана на Wolf RPG 3.5.".into());
    }
    let names: HashSet<&String> = docs.iter().flat_map(|d| &d.1.names).filter(|n| !n.is_empty()).collect();
    let room = window(&docs);
    let mut n = note(root);
    let rel = |p: &Path| p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/");
    let mut new = vec![];
    for (i, d) in &docs {
        let made = translate(d, dict, &names, room, mouse);
        // Перед записью читаем свой же файл: сломанный игра бы не открыла
        if let Some(b) = &made {
            parse(&texts[*i].dest.to_string_lossy(), b).map_err(|e| files::err("Перевод не сложился в файл", &texts[*i].dest, e))?;
        }
        new.push((&texts[*i], made));
    }
    for (k, (p, d)) in store.packs.iter_mut().enumerate() {
        let need = new.iter().any(|(t, b)| b.is_some() && matches!(t.from, From::Pack(i, _) if i == k));
        if !need || !p.is_file() {
            continue;
        }
        let dir = out_dir(p);
        let list: Vec<&String> = d.index.keys().filter(|f| !dir.join(f).exists() || n.files.contains(&rel(&dir.join(f)))).collect();
        n.files.extend(list.iter().map(|f| rel(&dir.join(f))));
        n.files.sort();
        n.files.dedup();
        n.packs.push(rel(p));
        save(root, &n)?;
        for f in list {
            files::atomic_write(&dir.join(f), &d.read(f)?)?;
        }
        // Пока архив на месте, игра берёт файлы из него
        std::fs::rename(&*p, files::backup_path(p)).map_err(|e| files::err("Не удалось отложить архив", p, e))?;
        d.moved(files::backup_path(p));
    }
    save(root, &n)?;
    for (t, made) in new {
        let data = match (&t.from, made) {
            (_, Some(b)) => {
                if matches!(t.from, From::Disk) {
                    files::backup_once(&t.dest)?;
                }
                b
            }
            (From::Disk, None) if files::backup_path(&t.dest).is_file() => files::read_backup(&t.dest)?,
            (From::Pack(..), None) if t.dest.is_file() => store.original(t)?,
            _ => continue,
        };
        if std::fs::read(&t.dest).ok().as_deref() != Some(&data) {
            files::atomic_write(&t.dest, &data)?;
        }
    }
    Ok(())
}

pub fn uninstall(root: &Path) -> Res<()> {
    let n = note(root);
    for p in &n.packs {
        let p = root.join(p);
        let bak = files::backup_path(&p);
        if bak.is_file() {
            std::fs::rename(&bak, &p).map_err(|e| files::err("Не удалось вернуть архив", &p, e))?;
        }
    }
    let mut dirs = HashSet::new();
    for f in &n.files {
        let p = root.join(f);
        // Картинку заменил человек: её не трогаем
        if !files::backup_path(&p).is_file() {
            files::remove(&p)?;
            dirs.extend(p.ancestors().skip(1).take_while(|d| *d != root).map(Path::to_path_buf));
        }
    }
    let mut dirs: Vec<_> = dirs.into_iter().collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    dirs.iter().for_each(|d| drop(std::fs::remove_dir(d)));
    for p in files::walk(&root.join("Data")) {
        let s = p.to_string_lossy().into_owned();
        if let Some(own) = s.strip_suffix(".ob_backup").filter(|s| is_text(s) || s.to_lowercase().contains("autobackup")) {
            let own = Path::new(own);
            files::atomic_write(own, &files::read_backup(own)?)?;
            files::drop_backup(own);
        }
    }
    files::remove(&note_path(root))?;
    Ok(())
}
