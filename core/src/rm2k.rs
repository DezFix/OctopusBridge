//! RPG Maker 2000 и 2003. Скриптов в игре нет, поэтому, как и у Wolf RPG,
//! перевод вписывается в файлы: до запуска, с копией и полным возвратом.
//! Файлы `.ldb` и `.lmu` это вложенные куски «номер, длина, данные».

use crate::detect::Game;
use crate::{files, mask, project, wolf, Found, Res};
use encoding_rs::Encoding;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

type Bad<T> = Result<T, &'static str>;

// ── Разбор ──

struct Cur<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> Cur<'a> {
    fn new(d: &'a [u8]) -> Self {
        Cur { d, p: 0 }
    }

    /// Число по семь бит в байте, старшие впереди.
    fn num(&mut self) -> Bad<u32> {
        let mut v = 0u32;
        for _ in 0..5 {
            let b = *self.d.get(self.p).ok_or("файл обрывается")?;
            self.p += 1;
            v = v << 7 | (b & 0x7f) as u32;
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err("слишком длинное число")
    }

    fn raw(&mut self) -> Bad<&'a [u8]> {
        let n = self.num()? as usize;
        let end = self.p.checked_add(n).filter(|e| *e <= self.d.len()).ok_or("файл обрывается")?;
        let r = &self.d[self.p..end];
        self.p = end;
        Ok(r)
    }

    fn end(&self) -> bool {
        self.p >= self.d.len()
    }
}

fn num(out: &mut Vec<u8>, v: u32) {
    for k in (0..5).rev() {
        if k == 0 || v >> (7 * k) != 0 {
            out.push((v >> (7 * k)) as u8 & 0x7f | if k > 0 { 0x80 } else { 0 });
        }
    }
}

fn raw(out: &mut Vec<u8>, d: &[u8]) {
    num(out, d.len() as u32);
    out.extend(d);
}

enum Rule {
    /// Надпись и где она стоит.
    Text(&'static str),
    /// Надпись, для которой в игре всего две клетки.
    Tiny,
    /// Имя файла: по нему видно, на какой Windows игра найдёт свои картинки.
    Asset,
    List(&'static [(u32, Rule)]),
    Set(&'static [(u32, Rule)]),
    /// Все поля набора это надписи.
    Terms,
    Code,
}
use Rule::*;

const BASE: &[(u32, Rule)] = &[
    (0x0b, List(&[(1, Text("Имя")), (2, Text("Герои")), (3, Asset), (0x0f, Asset), (0x43, Text("Герои"))])),
    (0x0c, List(&[(1, Text("Навыки")), (2, Text("Навыки")), (3, Text("Навыки")), (4, Text("Навыки"))])),
    (0x0d, List(&[(1, Text("Предметы")), (2, Text("Предметы"))])),
    (0x0e, List(&[(1, Text("Враги")), (2, Asset)])),
    (0x0f, List(&[(0x0b, List(&[(0x0c, Code)]))])),
    (0x12, List(&[(1, Text("Состояния")), (0x33, Text("Состояния")), (0x34, Text("Состояния")), (0x35, Text("Состояния")), (0x36, Text("Состояния")), (0x37, Text("Состояния"))])),
    (0x14, List(&[(2, Asset)])),
    (0x15, Terms),
    (0x16, Set(&[(0x11, Asset), (0x12, Asset), (0x13, Asset)])),
    (0x19, List(&[(0x16, Code)])),
    (0x1d, Set(&[(0x0a, List(&[(1, Text("Термины"))]))])),
    (0x1e, List(&[(1, Text("Классы"))])),
];
const MAP: &[(u32, Rule)] = &[(0x20, Asset), (0x51, List(&[(5, List(&[(0x15, Asset), (0x34, Code)]))]))];

const SAY: u32 = 10110;
const SAY_MORE: u32 = 20110;
const FACE: u32 = 10130;
const CHOICE: u32 = 20140;
const RENAME: u32 = 10610;
const RETITLE: u32 = 10620;
const IF: u32 = 12010;
/// Список ответов для редактора, заметки автора и пустая команда.
const NOTES: [u32; 3] = [10140, 12410, 22410];

#[derive(Clone)]
struct Cmd<'a> {
    code: u32,
    indent: u32,
    s: &'a [u8],
    args: Vec<u32>,
}

impl Cmd<'_> {
    fn put(&self, s: &[u8], code: u32, out: &mut Vec<u8>) {
        num(out, code);
        num(out, self.indent);
        raw(out, s);
        num(out, self.args.len() as u32);
        self.args.iter().for_each(|a| num(out, *a));
    }
}

/// Что записать вместо найденного.
struct Swap<'a> {
    dict: &'a Map<String, Value>,
    to: &'static Encoding,
    faces: bool,
}

/// Один проход по файлу: собирает надписи, а с `swap` ещё и меняет их.
/// Без `swap` на выходе тот же файл до байта: так видно, что он понят верно.
struct Walk<'a> {
    enc: &'static Encoding,
    swap: Option<Swap<'a>>,
    place: String,
    out: Vec<Found>,
    bytes: Vec<u8>,
    /// Имена файлов не из одних латинских букв.
    foreign: bool,
    faces: bool,
}

impl<'a> Walk<'a> {
    fn new(enc: &'static Encoding, swap: Option<Swap<'a>>) -> Self {
        Walk { enc, swap, place: String::new(), out: vec![], bytes: vec![], foreign: false, faces: false }
    }

    fn file(&mut self, d: &[u8]) -> Bad<Vec<u8>> {
        let mut c = Cur::new(d);
        let head = c.raw()?;
        let rules = match head {
            b"LcfDataBase" => BASE,
            b"LcfMapUnit" => MAP,
            _ => return Err("незнакомый заголовок, возможно, автор зашифровал файл"),
        };
        let mut out = vec![];
        raw(&mut out, head);
        self.set(&mut c, rules, true, &mut out)?;
        // За последним куском бывает хвост: он нам не нужен, но остаётся на месте
        out.extend(&d[c.p..]);
        Ok(out)
    }

    fn set(&mut self, c: &mut Cur, rules: &'static [(u32, Rule)], top: bool, out: &mut Vec<u8>) -> Bad<()> {
        let mut parts: Vec<(u32, Vec<u8>)> = vec![];
        let mut closed = false;
        while !(top && c.end()) {
            let id = c.num()?;
            if id == 0 {
                closed = true;
                break;
            }
            let d = c.raw()?;
            let new = match rules.iter().find(|r| r.0 == id) {
                Some((_, r)) => self.part(d, r)?,
                None => d.to_vec(),
            };
            // Длина команд записана ещё и отдельно, куском раньше
            if matches!(rules.iter().find(|r| r.0 == id), Some((_, Code))) && new.len() != d.len() {
                if let Some(p) = parts.iter_mut().find(|p| p.0 == id - 1) {
                    p.1.clear();
                    num(&mut p.1, new.len() as u32);
                }
            }
            parts.push((id, new));
        }
        for (id, d) in parts {
            num(out, id);
            raw(out, &d);
        }
        if closed {
            out.push(0);
        }
        Ok(())
    }

    fn part(&mut self, d: &[u8], rule: &'static Rule) -> Bad<Vec<u8>> {
        let mut c = Cur::new(d);
        let mut out = vec![];
        match rule {
            Text(place) => return Ok(self.label(d, place, false)),
            Tiny => return Ok(self.label(d, "Термины", true)),
            Asset => {
                self.foreign |= !d.is_ascii();
                return Ok(d.to_vec());
            }
            Code => return self.code(d),
            Set(r) => self.set(&mut c, r, false, &mut out)?,
            List(r) => {
                let n = c.num()?;
                num(&mut out, n);
                for _ in 0..n {
                    num(&mut out, c.num()?);
                    self.set(&mut c, r, false, &mut out)?;
                }
            }
            Terms => {
                while !c.end() {
                    let id = c.num()?;
                    num(&mut out, id);
                    if id == 0 {
                        break;
                    }
                    let s = c.raw()?;
                    raw(&mut out, &self.part(s, if (0x7f..=0x82).contains(&id) { &Tiny } else { &Text("Термины") })?);
                }
            }
        }
        out.extend(&d[c.p..]);
        Ok(out)
    }

    fn text(&self, d: &[u8]) -> String {
        self.enc.decode_without_bom_handling(d).0.into_owned()
    }

    fn found(&mut self, src: &str, place: &str, skip: bool) {
        if src.chars().any(char::is_alphabetic) {
            self.out.push(Found::new(src, place).skip(skip || mask::looks_like_code(src)));
        }
    }

    fn label(&mut self, d: &[u8], place: &str, skip: bool) -> Vec<u8> {
        self.bytes.extend(d);
        self.bytes.push(b'\n');
        let s = self.text(d);
        // Пробелы по краям нужны движку: слова в бою он склеивает сам
        let src = s.trim();
        self.found(src, place, skip);
        match self.swap.as_ref().and_then(|w| Some((w, w.dict.get(src)?.as_str()?))) {
            Some((w, tr)) => {
                let at = s.find(src).unwrap_or(0);
                let tr = tr.split_whitespace().collect::<Vec<_>>().join(" ");
                wolf::encode_as(w.to, &format!("{}{tr}{}", &s[..at], &s[at + src.len()..]))
            }
            None => d.to_vec(),
        }
    }

    fn code(&mut self, d: &[u8]) -> Bad<Vec<u8>> {
        let mut c = Cur::new(d);
        let mut list: Vec<Cmd> = vec![];
        while !c.end() && d[c.p] != 0 {
            let (code, indent, s, n) = (c.num()?, c.num()?, c.raw()?, c.num()?);
            let args = (0..n).map(|_| c.num()).collect::<Bad<Vec<_>>>()?;
            list.push(Cmd { code, indent, s, args });
        }
        let place = self.place.clone();
        let mut out = vec![];
        // Портрет сужает окно. Пока команды портрета не было, он мог остаться от другого события
        let mut face = None;
        let mut i = 0;
        while i < list.len() {
            let cmd = &list[i];
            i += 1;
            match cmd.code {
                SAY => {
                    let from = i - 1;
                    while list.get(i).is_some_and(|c| c.code == SAY_MORE) {
                        i += 1;
                    }
                    self.say(&list[from..i], face, &place, &mut out);
                    continue;
                }
                FACE => {
                    face = Some(!cmd.s.is_empty());
                    self.faces |= !cmd.s.is_empty();
                    self.foreign |= !cmd.s.is_ascii();
                }
                CHOICE => {
                    let s = self.label(cmd.s, &format!("{place}, выбор"), false);
                    cmd.put(&s, cmd.code, &mut out);
                    continue;
                }
                RENAME | RETITLE => {
                    let s = self.label(cmd.s, if cmd.code == RENAME { "Имя" } else { "Герои" }, false);
                    cmd.put(&s, cmd.code, &mut out);
                    continue;
                }
                // «Героя зовут так-то»: имя переведено, значит, и проверка должна знать перевод
                IF if cmd.args.first() == Some(&5) && cmd.args.get(2) == Some(&1) => {
                    let s = match self.swap.as_ref().and_then(|w| Some((w, w.dict.get(self.text(cmd.s).trim())?.as_str()?))) {
                        Some((w, tr)) => wolf::encode_as(w.to, tr),
                        None => cmd.s.to_vec(),
                    };
                    cmd.put(&s, cmd.code, &mut out);
                    continue;
                }
                c if !NOTES.contains(&c) => self.foreign |= !cmd.s.is_ascii(),
                _ => {}
            }
            cmd.put(cmd.s, cmd.code, &mut out);
        }
        out.extend(&d[c.p..]);
        Ok(out)
    }

    /// Реплика: первая строка окна и до трёх следующих.
    fn say(&mut self, cmds: &[Cmd], face: Option<bool>, place: &str, out: &mut Vec<u8>) {
        let lines: Vec<String> = cmds.iter().map(|c| self.text(c.s)).collect();
        cmds.iter().for_each(|c| {
            self.bytes.extend(c.s);
            self.bytes.push(b'\n');
        });
        let src = lines.join("\n").trim_end().to_string();
        self.found(&src, place, false);
        let new = self.swap.as_ref().and_then(|w| {
            let tr = w.dict.get(&src)?.as_str()?;
            let cells = |s: &str| cells(w.to, s);
            let widest = lines.iter().map(|l| wolf::cells(l)).max().unwrap_or(0);
            let max = if face.unwrap_or(w.faces && widest <= NARROW) { NARROW } else { WIDE };
            Some(wolf::wrap_by(tr, max, &cells).iter().map(|l| wolf::encode_as(w.to, l)).collect::<Vec<_>>())
        });
        match new {
            // Пятая строка в окно не входит: продолжаем в следующем
            Some(new) => new.iter().enumerate().for_each(|(k, l)| cmds[0].put(l, if k % 4 == 0 { SAY } else { SAY_MORE }, out)),
            None => cmds.iter().for_each(|c| c.put(c.s, c.code, out)),
        }
    }
}

/// Сколько клеток входит в строку окна, без портрета и с ним.
const WIDE: usize = 50;
const NARROW: usize = 38;

/// Клетка это один байт: в японской кодировке русская буква занимает две.
fn cells(enc: &'static Encoding, s: &str) -> usize {
    let own = regex_codes().find_iter(s).map(|m| match m.as_str().as_bytes() {
        [b'\\', b'n' | b'N', ..] => 8,
        [b'\\', b'v' | b'V', ..] => 4,
        [b'$', ..] => 2,
        [b'\\', b'\\' | b'_', ..] => 1,
        _ => 0,
    });
    own.sum::<usize>() + wolf::encode_as(enc, &regex_codes().replace_all(s, "")).len()
}

fn regex_codes() -> &'static regex::Regex {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| regex::Regex::new(mask::RM2K).unwrap())
}

// ── Кодировка ──

/// На какой Windows делали игру. В самих файлах этого нет, судим по байтам.
fn guess(d: &[u8]) -> &'static Encoding {
    let high = d.iter().filter(|b| **b >= 0x80).count();
    if high == 0 {
        return encoding_rs::WINDOWS_1252;
    }
    let read = |e: &'static Encoding| e.decode_without_bom_handling_and_without_replacement(d);
    let count = |s: &str, a: u32, b: u32| s.chars().filter(|c| (a..=b).contains(&(*c as u32))).count();
    // Азбука в других кодировках почти не встречается
    if read(encoding_rs::SHIFT_JIS).is_some_and(|s| count(&s, 0x3041, 0x30fa) * 10 > high) {
        return encoding_rs::SHIFT_JIS;
    }
    if read(encoding_rs::EUC_KR).is_some_and(|s| count(&s, 0xac00, 0xd7a3) * 3 > high) {
        return encoding_rs::EUC_KR;
    }
    let letters = d.iter().filter(|b| b.is_ascii_alphabetic()).count();
    // В европейских языках буква со знаком стоит среди обычных, в русском чужих почти нет
    if high * 2 < letters {
        return encoding_rs::WINDOWS_1252;
    }
    let russian = encoding_rs::WINDOWS_1251.decode_without_bom_handling(d).0;
    if count(&russian, 0x430, 0x44f) * 2 > high {
        return encoding_rs::WINDOWS_1251;
    }
    if read(encoding_rs::GBK).is_some_and(|s| count(&s, 0x4e00, 0x9fff) * 4 > high) {
        return encoding_rs::GBK;
    }
    encoding_rs::WINDOWS_1252
}

fn wide(e: &'static Encoding) -> bool {
    [encoding_rs::SHIFT_JIS, encoding_rs::EUC_KR, encoding_rs::GBK, encoding_rs::BIG5].contains(&e)
}

/// Чем писать перевод. Игра на японском ищет и картинки с японскими именами,
/// запускать её всё равно нужно как японскую: русские буквы в той таблице есть.
fn encoding_for(own: &'static Encoding, foreign: bool, target: &str) -> &'static Encoding {
    if wide(own) || foreign {
        return own;
    }
    match target.split('-').next().unwrap_or(target) {
        "ru" | "uk" | "be" | "bg" | "sr" | "mk" | "kk" => encoding_rs::WINDOWS_1251,
        "pl" | "cs" | "hu" | "sk" | "ro" | "hr" | "sl" => encoding_rs::WINDOWS_1250,
        "tr" => encoding_rs::WINDOWS_1254,
        "el" => encoding_rs::WINDOWS_1253,
        "he" => encoding_rs::WINDOWS_1255,
        "ar" => encoding_rs::WINDOWS_1256,
        "lt" | "lv" | "et" => encoding_rs::WINDOWS_1257,
        "vi" => encoding_rs::WINDOWS_1258,
        "th" => encoding_rs::WINDOWS_874,
        "ja" => encoding_rs::SHIFT_JIS,
        "ko" => encoding_rs::EUC_KR,
        "zh" if target.ends_with("TW") => encoding_rs::BIG5,
        "zh" => encoding_rs::GBK,
        _ => encoding_rs::WINDOWS_1252,
    }
}

// ── Наружу ──

pub fn is_game(root: &Path) -> bool {
    root.join("RPG_RT.ldb").is_file() && root.join("RPG_RT.lmt").is_file()
}

/// Кусок с боевыми командами есть только в файлах 2003.
pub fn label(root: &Path) -> String {
    let new = original(&root.join("RPG_RT.ldb")).ok().is_some_and(|d| {
        let mut c = Cur::new(&d);
        let mut ids = vec![];
        let _ = c.raw();
        while let Ok(id) = c.num() {
            if id == 0 || c.raw().is_err() {
                break;
            }
            ids.push(id);
        }
        ids.contains(&0x1d)
    });
    format!("RPG Maker {}", if new { 2003 } else { 2000 })
}

pub fn title(root: &Path) -> Option<String> {
    let d = std::fs::read(root.join("RPG_RT.ini")).ok()?;
    let enc = read_all(root).map_or_else(|_| guess(&d), |a| a.enc);
    let t = enc.decode_without_bom_handling(&d).0.into_owned();
    t.lines().find_map(|l| l.split_once('=').filter(|x| x.0.trim().eq_ignore_ascii_case("GameTitle")).map(|x| x.1.trim().to_string())).filter(|s| !s.is_empty())
}

/// Что записано программой: путь и контрольная сумма.
#[derive(Default, Serialize, Deserialize)]
struct Note {
    files: BTreeMap<String, u32>,
}

fn note_path(root: &Path) -> PathBuf {
    root.join(project::DIR).join("rm2k.json")
}

fn note(root: &Path) -> Note {
    files::read_text(&note_path(root)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save(root: &Path, n: &Note) -> Res<()> {
    files::atomic_write(&note_path(root), &serde_json::to_vec_pretty(n).map_err(|e| e.to_string())?)
}

fn sum(d: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(d);
    c.sum()
}

fn name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn original(p: &Path) -> Res<Vec<u8>> {
    let d = std::fs::read(p).map_err(|e| files::err("Не удалось прочитать", p, e))?;
    let ours = p.parent().is_some_and(|r| note(r).files.get(&name(p)) == Some(&sum(&d)));
    // Файл заменили после нас, например обновили игру: тогда он и есть исходный
    if ours && files::backup_path(p).is_file() { files::read_backup(p) } else { Ok(d) }
}

fn sources(root: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(root).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file() && (files::ext(p) == "lmu" || name(p).eq_ignore_ascii_case("RPG_RT.ldb"))).collect();
    v.sort();
    v
}

struct All {
    enc: &'static Encoding,
    foreign: bool,
    faces: bool,
    /// Файлы, которые программа поняла до последнего байта.
    docs: Vec<(PathBuf, Vec<u8>)>,
}

fn read_all(root: &Path) -> Res<All> {
    let mut w = Walk::new(encoding_rs::WINDOWS_1252, None);
    let (mut docs, mut why) = (vec![], None);
    for p in sources(root) {
        let d = original(&p)?;
        match w.file(&d) {
            Ok(same) if same == d => docs.push((p, d)),
            r => {
                let e = files::err("Не удалось разобрать", &p, r.err().unwrap_or("необычное устройство файла"));
                // Без базы нет ни имён, ни кодировки, а одна странная карта игре не мешает
                if files::ext(&p) == "ldb" {
                    return Err(e);
                }
                why = Some(e);
            }
        }
    }
    if docs.is_empty() {
        return Err(why.unwrap_or_else(|| "В папке игры нет файлов RPG Maker 2000/2003.".into()));
    }
    Ok(All { enc: guess(&w.bytes), foreign: w.foreign, faces: w.faces, docs })
}

fn place(p: &Path) -> String {
    let n = name(p).to_lowercase();
    match n.strip_prefix("map").and_then(|n| n.strip_suffix(".lmu")).and_then(|n| n.parse::<u32>().ok()) {
        Some(n) => format!("Карта {n:03}"),
        None => "Общие события".into(),
    }
}

pub fn extract(game: &Game) -> Res<Vec<Found>> {
    let all = read_all(&game.root)?;
    let mut w = Walk::new(all.enc, None);
    for (p, d) in &all.docs {
        w.place = place(p);
        w.file(d).map_err(|e| files::err("Не удалось разобрать", p, e))?;
    }
    Ok(w.out)
}

pub fn installed(root: &Path) -> bool {
    note_path(root).is_file()
}

pub fn install(game: &Game, dict: &Map<String, Value>, target: &str) -> Res<()> {
    let root = &game.root;
    let all = read_all(root)?;
    let to = encoding_for(all.enc, all.foreign, target);
    let mut made = vec![];
    for (p, d) in &all.docs {
        let mut w = Walk::new(all.enc, Some(Swap { dict, to, faces: all.faces }));
        let bad = |e| files::err("Перевод не сложился в файл", p, e);
        let new = w.file(d).map_err(bad)?;
        // Перед записью читаем свой же файл: сломанный игра бы не открыла
        if Walk::new(to, None).file(&new).map_err(bad)? != new {
            return Err(bad("необычное устройство файла"));
        }
        made.push((p, d, new));
    }
    let r = put(root, made);
    if r.is_err() {
        // Полдела хуже, чем ничего
        uninstall(root)?;
    }
    r
}

fn put(root: &Path, made: Vec<(&PathBuf, &Vec<u8>, Vec<u8>)>) -> Res<()> {
    let mut n = note(root);
    save(root, &n)?;
    for (p, was, new) in made {
        let now = std::fs::read(p).map_err(|e| files::err("Не удалось прочитать", p, e))?;
        if now == new {
            continue;
        }
        if new != *was {
            if now == *was {
                files::atomic_write(&files::backup_path(p), was)?;
            }
            // Запись раньше файла: после сбоя видно, что он наш
            n.files.insert(name(p), sum(&new));
            save(root, &n)?;
        }
        files::atomic_write(p, &new)?;
        if new == *was {
            n.files.remove(&name(p));
            files::drop_backup(p);
            save(root, &n)?;
        }
    }
    Ok(())
}

pub fn uninstall(root: &Path) -> Res<()> {
    let n = note(root);
    for (f, own) in &n.files {
        let p = root.join(f);
        if !files::backup_path(&p).is_file() {
            continue;
        }
        // Новый файл положил не мы: старую копию поверх него не пишем
        if std::fs::read(&p).map_or(true, |d| sum(&d) == *own) {
            files::atomic_write(&p, &files::read_backup(&p)?)?;
        }
        files::drop_backup(&p);
    }
    files::remove(&note_path(root))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        for v in [0, 1, 127, 128, 300, 16384, 1 << 28, u32::MAX] {
            let mut b = vec![];
            num(&mut b, v);
            assert_eq!(Cur::new(&b).num(), Ok(v));
        }
    }

    #[test]
    fn encodings() {
        let e = |enc: &'static Encoding, s: &str| guess(&enc.encode(s).0);
        assert_eq!(e(encoding_rs::SHIFT_JIS, "こんにちは。古い鍵を見つけた"), encoding_rs::SHIFT_JIS);
        assert_eq!(e(encoding_rs::EUC_KR, "안녕하세요 오래된 열쇠"), encoding_rs::EUC_KR);
        assert_eq!(e(encoding_rs::GBK, "你好，我找到了一把旧钥匙"), encoding_rs::GBK);
        assert_eq!(e(encoding_rs::WINDOWS_1251, "Здравствуй, я нашёл старый ключ"), encoding_rs::WINDOWS_1251);
        assert_eq!(e(encoding_rs::WINDOWS_1252, "Déjà vu, la clé rouillée était là"), encoding_rs::WINDOWS_1252);
        assert_eq!(e(encoding_rs::WINDOWS_1252, "Hello"), encoding_rs::WINDOWS_1252);
        assert_eq!(encoding_for(encoding_rs::WINDOWS_1252, false, "ru"), encoding_rs::WINDOWS_1251);
        assert_eq!(encoding_for(encoding_rs::SHIFT_JIS, false, "ru"), encoding_rs::SHIFT_JIS);
    }
}
