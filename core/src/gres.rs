//! Двоичные ресурсы Godot: сцены, темы, звуки, переводы. Разбираем целиком,
//! чтобы знать, у какого свойства какая строка, а не гадать по байтам.

use crate::{smaz, Res};
use std::io::Read;

#[derive(Debug, Clone, PartialEq)]
pub enum Var {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    /// Имя узла, метода, сигнала: переводить нельзя.
    Name(String),
    Bytes(Vec<u8>),
    Ints(Vec<i64>),
    List(Vec<Var>),
    Dict(Vec<(Var, Var)>),
    /// Числа, цвета, ссылки: текста в них нет.
    Other,
}

impl Var {
    pub fn text(&self) -> Option<&str> {
        if let Var::Str(s) | Var::Name(s) = self { Some(s) } else { None }
    }

    pub fn int(&self) -> Option<i64> {
        if let Var::Int(n) = self { Some(*n) } else { None }
    }

    pub fn field(&self, key: &str) -> Option<&Var> {
        let Var::Dict(d) = self else { return None };
        d.iter().find(|(k, _)| k.text() == Some(key)).map(|(_, v)| v)
    }
}

/// Один ресурс внутри файла: вид и свойства.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub kind: String,
    pub props: Vec<(String, Var)>,
}

impl Part {
    pub fn get(&self, key: &str) -> Option<&Var> {
        self.props.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }
}

pub struct Bin<'a> {
    d: &'a [u8],
    i: usize,
}

type Opt<T> = Option<T>;

impl<'a> Bin<'a> {
    pub fn new(d: &'a [u8]) -> Self {
        Bin { d, i: 0 }
    }

    pub fn take(&mut self, n: usize) -> Opt<&'a [u8]> {
        let s = self.d.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(s)
    }

    pub fn u32(&mut self) -> Opt<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    pub fn u64(&mut self) -> Opt<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }

    /// Длина, которой можно верить: она не больше остатка файла.
    fn len(&mut self) -> Opt<usize> {
        let n = self.u32()? as usize;
        (n <= self.d.len() - self.i).then_some(n)
    }

    pub fn str(&mut self) -> Opt<String> {
        let n = self.len()?;
        Some(String::from_utf8_lossy(self.take(n)?).trim_end_matches('\0').into())
    }
}

/// Сжатый файл `RSCC` или уже готовые данные.
fn plain(d: &[u8]) -> Res<std::borrow::Cow<'_, [u8]>> {
    if !d.starts_with(b"RSCC") {
        return Ok(d.into());
    }
    let bad = || "Сжатый файл повреждён.".to_string();
    let mut b = Bin::new(&d[4..]);
    let (mode, block, total) = (b.u32().ok_or_else(bad)?, b.u32().ok_or_else(bad)? as usize, b.u32().ok_or_else(bad)? as usize);
    if block == 0 {
        return Err(bad());
    }
    let sizes: Vec<usize> = (0..total / block + 1).map(|_| b.u32().map(|n| n as usize)).collect::<Opt<_>>().ok_or_else(bad)?;
    let mut out = Vec::new();
    for n in sizes {
        let part = b.take(n).ok_or_else(bad)?;
        // Размер блока и общий размер известны заранее: лишнего не распакуем
        let want = block.min(total - out.len());
        if want == 0 {
            break;
        }
        out.extend(unpack(mode, part, want).ok_or_else(bad)?);
    }
    Ok(out.into())
}

pub fn unpack(mode: u32, d: &[u8], want: usize) -> Opt<Vec<u8>> {
    let mut v = vec![];
    let limit = want as u64;
    match mode {
        1 => flate2::read::ZlibDecoder::new(d).take(limit).read_to_end(&mut v).ok()?,
        2 => zstd::stream::read::Decoder::new(d).ok()?.take(limit).read_to_end(&mut v).ok()?,
        3 => flate2::read::GzDecoder::new(d).take(limit).read_to_end(&mut v).ok()?,
        _ => return None,
    };
    (v.len() == want).then_some(v)
}

struct File<'a> {
    b: Bin<'a>,
    /// Размер дробного числа: 4 или 8 байт.
    real: usize,
    format: u32,
    names: Vec<String>,
}

pub fn parse(d: &[u8]) -> Res<Vec<Part>> {
    if !d.starts_with(b"RSRC") && !d.starts_with(b"RSCC") {
        return Err("Это не ресурс Godot.".into());
    }
    let d = plain(d)?;
    parts(&d).ok_or_else(|| "Ресурс не разобрать: он повреждён или сделан незнакомой версией Godot.".into())
}

fn parts(d: &[u8]) -> Opt<Vec<Part>> {
    let mut f = File { b: Bin::new(d), real: 4, format: 0, names: vec![] };
    // После распаковки метки RSRC в начале нет: её заменяла RSCC
    if d.starts_with(b"RSRC") {
        f.b.take(4)?;
    }
    if f.b.u32()? != 0 {
        return None;
    }
    f.b.u32()?;
    let (_major, _minor) = (f.b.u32()?, f.b.u32()?);
    f.format = f.b.u32()?;
    f.b.str()?;
    f.b.u64()?;
    let flags = f.b.u32()?;
    if flags & 4 != 0 {
        f.real = 8;
    }
    f.b.u64()?;
    if flags & 8 != 0 {
        f.b.str()?;
    }
    f.b.take(44)?;
    for _ in 0..f.b.u32()? {
        let s = f.b.str()?;
        f.names.push(s);
    }
    for _ in 0..f.b.u32()? {
        f.b.str()?;
        f.b.str()?;
        if flags & 2 != 0 {
            f.b.u64()?;
        }
    }
    let mut at = vec![];
    for _ in 0..f.b.u32()? {
        f.b.str()?;
        at.push(f.b.u64()? as usize);
    }
    let mut out = vec![];
    for i in at {
        f.b.i = i;
        let mut p = Part { kind: f.b.str()?, props: vec![] };
        for _ in 0..f.b.u32()? {
            let name = f.name()?;
            p.props.push((name, f.var(0)?));
        }
        out.push(p);
    }
    Some(out)
}

impl File<'_> {
    fn name(&mut self) -> Opt<String> {
        let id = self.b.u32()?;
        if id & 0x8000_0000 != 0 {
            let s = self.b.take((id & 0x7fff_ffff) as usize)?;
            return Some(String::from_utf8_lossy(s).trim_end_matches('\0').into());
        }
        self.names.get(id as usize).cloned()
    }

    fn skip(&mut self, n: usize) -> Opt<Var> {
        self.b.take(n)?;
        Some(Var::Other)
    }

    fn many(&mut self, each: usize) -> Opt<Var> {
        let n = self.b.u32()? as usize;
        self.skip(n.checked_mul(each)?)
    }

    fn var(&mut self, deep: usize) -> Opt<Var> {
        if deep > 60 {
            return None;
        }
        let r = self.real;
        Some(match self.b.u32()? {
            1 => Var::Nil,
            2 => Var::Bool(self.b.u32()? != 0),
            3 => Var::Int(self.b.u32()? as i32 as i64),
            4 => Var::Float(if r == 8 { f64::from_bits(self.b.u64()?) } else { f32::from_bits(self.b.u32()?) as f64 }),
            5 => Var::Str(self.b.str()?),
            10 => self.skip(2 * r)?,
            12 => self.skip(3 * r)?,
            11 | 13 | 14 | 50 => self.skip(4 * r)?,
            15 | 18 => self.skip(6 * r)?,
            16 => self.skip(9 * r)?,
            17 => self.skip(12 * r)?,
            52 => self.skip(16 * r)?,
            20 | 46 | 51 => self.skip(16)?,
            45 => self.skip(8)?,
            47 => self.skip(12)?,
            22 => {
                let n = self.b.u32()?;
                let (names, mut subs) = (n & 0xffff, (n >> 16) & 0x7fff);
                if self.format < 3 {
                    subs += 1;
                }
                for _ in 0..names + subs {
                    self.name()?;
                }
                Var::Other
            }
            23 => self.skip(4)?,
            24 => match self.b.u32()? {
                0 => Var::Nil,
                1 => {
                    self.b.str()?;
                    self.b.str()?;
                    Var::Other
                }
                2 | 3 => self.skip(4)?,
                _ => return None,
            },
            26 => {
                let n = self.b.u32()? & 0x7fff_ffff;
                let mut v = vec![];
                for _ in 0..n {
                    v.push((self.var(deep + 1)?, self.var(deep + 1)?));
                }
                Var::Dict(v)
            }
            30 => {
                let n = self.b.u32()? & 0x7fff_ffff;
                let mut v = vec![];
                for _ in 0..n {
                    v.push(self.var(deep + 1)?);
                }
                Var::List(v)
            }
            31 => {
                let n = self.b.len()?;
                let v = self.b.take(n)?.to_vec();
                self.b.take((4 - n % 4) % 4)?;
                Var::Bytes(v)
            }
            32 => {
                let n = self.b.u32()? as usize;
                let d = self.b.take(n.checked_mul(4)?)?;
                Var::Ints(d.chunks_exact(4).map(|c| i32::from_le_bytes(c.try_into().unwrap()) as i64).collect())
            }
            48 => {
                let n = self.b.u32()? as usize;
                let d = self.b.take(n.checked_mul(8)?)?;
                Var::Ints(d.chunks_exact(8).map(|c| i64::from_le_bytes(c.try_into().unwrap())).collect())
            }
            33 => self.many(4)?,
            49 => self.many(8)?,
            34 => {
                let n = self.b.u32()?;
                let mut v = vec![];
                for _ in 0..n {
                    v.push(Var::Str(self.b.str()?));
                }
                Var::List(v)
            }
            35 => self.many(3 * r)?,
            36 => self.many(16)?,
            37 => self.many(2 * r)?,
            53 => self.many(4 * r)?,
            40 => Var::Int(self.b.u64()? as i64),
            41 => Var::Float(f64::from_bits(self.b.u64()?)),
            42 | 43 => Var::Other,
            44 => Var::Name(self.b.str()?),
            _ => return None,
        })
    }
}

/// Перевод автора: язык и все строки. `None`: это не файл перевода.
pub fn translation(parts: &[Part]) -> Option<(String, Vec<String>)> {
    let p = parts.iter().rev().find(|p| p.kind.ends_with("Translation"))?;
    // Язык по умолчанию движок в файл не пишет
    let locale = p.get("locale").and_then(Var::text).unwrap_or("en").to_string();
    let mut out = vec![];
    if let (Some(Var::Ints(hash)), Some(Var::Ints(table)), Some(Var::Bytes(text))) = (p.get("hash_table"), p.get("bucket_table"), p.get("strings")) {
        let word = |i: usize| table.get(i).map(|n| *n as u32 as usize);
        let mut spots = vec![];
        for &h in hash.iter().filter(|h| **h as u32 != u32::MAX) {
            let h = h as u32 as usize;
            for k in 0..word(h).unwrap_or(0).min(table.len()) {
                let at = h + 2 + k * 4;
                if let (Some(ofs), Some(packed), Some(full)) = (word(at + 1), word(at + 2), word(at + 3)) {
                    spots.push((ofs, packed, full));
                }
            }
        }
        // Порядок в файле тот же, что у автора в таблице
        spots.sort_unstable();
        spots.dedup();
        for (ofs, packed, full) in spots {
            let Some(d) = ofs.checked_add(packed).and_then(|end| text.get(ofs..end)) else { continue };
            let s = if packed == full { Some(d.to_vec()) } else { smaz::unpack(d) };
            out.extend(s.map(|s| String::from_utf8_lossy(&s).trim_end_matches('\0').to_string()));
        }
    } else {
        match p.get("messages") {
            // Godot 3: ключ и перевод по очереди
            Some(Var::List(v)) => out.extend(v.iter().skip(1).step_by(2).filter_map(|v| v.text()).map(String::from)),
            Some(Var::Dict(d)) => d.iter().for_each(|(_, v)| all(v, &mut out)),
            _ => {}
        }
    }
    Some((locale, out))
}

fn all(v: &Var, out: &mut Vec<String>) {
    match v {
        Var::Str(s) | Var::Name(s) => out.push(s.clone()),
        Var::List(l) => l.iter().for_each(|v| all(v, out)),
        Var::Dict(d) => d.iter().for_each(|(_, v)| all(v, out)),
        _ => {}
    }
}

/// Строки из собранного скрипта `.gdc` и имя перед каждой: в `label.text = "Play"`
/// и `add_item("Play")` это `text` и `add_item`. Имени может и не быть.
pub fn script(d: &[u8]) -> Option<Vec<(String, String)>> {
    let mut code = String::new();
    compiled(d, &mut code).map(|x| x.0)
}

/// Собранный скрипт обратно в виде кода, по нему видно, что игра делает. Комментариев
/// в нём нет. `true`: строки стоят на своих местах, как у автора. Для незнакомых
/// версий остаются только имена вида `OS.execute` и сами строки.
pub fn code(d: &[u8]) -> Option<(String, bool)> {
    let mut code = String::new();
    let (strings, whole) = compiled(d, &mut code)?;
    let known = signs(u32::from_le_bytes(d.get(4..8)?.try_into().unwrap())).is_some();
    if !known {
        strings.iter().for_each(|(s, _)| code += &format!("\n{s:?}"));
    }
    whole.then_some((code, known))
}

/// Слова и знаки GDScript по номерам, из `gdscript_tokenizer.cpp`. `#`: у знака
/// своё значение или в коде его не видно.
const SIGNS3: &str = "# # # self # # in == != < <= > >= and or not + - * / % << >> = += -= *= /= %= <<= >>= &= |= ^= & | ^ ~ ++ -- if elif else for while break continue pass return match func class class_name extends is onready tool static export setget const var as void enum preload assert yield signal breakpoint rpc sync master puppet slave remotesync mastersync puppetsync [ ] { } ( ) , ; . ? : $ -> # PI TAU _ INF NAN";
const SIGNS4: &str = "# # # # < <= > >= == != and or not && || ! & | ~ ^ << >> + - * ** / % = += -= *= **= /= %= <<= >>= &= |= ^= if elif else for while break continue pass return match when as assert await breakpoint class class_name const enum extends func in is namespace preload self signal static super trait var void yield [ ] { } ( ) , ; . .. ... : $ -> _ # # # PI TAU INF NAN";
const TYPES3: [&str; 27] = ["null", "bool", "int", "float", "String", "Vector2", "Rect2", "Vector3", "Transform2D", "Plane", "Quat", "AABB", "Basis", "Transform", "Color", "NodePath", "RID", "Object", "Dictionary", "Array", "PoolByteArray", "PoolIntArray", "PoolRealArray", "PoolStringArray", "PoolVector2Array", "PoolVector3Array", "PoolColorArray"];

/// Список знаков для версии файла: 13 это Godot 3.1 и новее, 100 это 4.3 и 4.4, 101 с 4.5.
fn signs(version: u32) -> Option<Vec<&'static str>> {
    let list = |s: &'static str| s.split(' ').map(|w| if w == "#" { "" } else { w }).collect::<Vec<_>>();
    match version {
        13 => Some(list(SIGNS3)),
        100 => Some(list(SIGNS4).into_iter().filter(|s| *s != "...").collect()),
        101 => Some(list(SIGNS4)),
        _ => None,
    }
}

/// Дописать слово в строку кода, с пробелом там, где его ставят люди.
fn put(code: &mut String, w: &str) {
    let last = code.chars().next_back().unwrap_or('\n');
    let glued = matches!(w, "." | ")" | "]" | "}" | "," | ":" | ";") || matches!(w, "(" | "[") && (last.is_alphanumeric() || "_)]\"".contains(last));
    if !glued && !last.is_whitespace() && !".([{$!~@".contains(last) {
        code.push(' ');
    }
    code.push_str(w);
}

type Strings = Vec<(String, String)>;

fn compiled(d: &[u8], code: &mut String) -> Option<(Strings, bool)> {
    let mut b = Bin::new(d.strip_prefix(b"GDSC")?);
    let version = b.u32()?;
    let full;
    // В Godot 3 имена идут побайтно, с версии 4.3 по четыре байта на букву
    let (mut b, wide) = if version >= 100 {
        let size = b.u32()? as usize;
        let rest = b.take(b.d.len() - b.i)?;
        full = if size == 0 { rest.to_vec() } else { unpack(2, rest, size)? };
        (Bin::new(&full), 4)
    } else {
        (b, 1)
    };
    let names = b.u32()?;
    let count = b.u32()?;
    let lines = b.u32()?;
    let tokens = b.u32()?;
    let mut words = vec![];
    for _ in 0..names {
        let n = b.u32()? as usize;
        // Имена лежат со сдвигом: каждый байт с битами 0xb6
        let raw: Vec<u8> = b.take(n.checked_mul(wide)?)?.iter().map(|x| x ^ 0xb6).collect();
        words.push(if wide == 4 {
            raw.chunks_exact(4).filter_map(|c| char::from_u32(u32::from_le_bytes(c.try_into().unwrap()))).filter(|c| *c != '\0').collect()
        } else {
            String::from_utf8_lossy(&raw).trim_end_matches('\0').to_string()
        });
    }
    let mut out = vec![];
    // Те же значения так, как их пишут в коде
    let mut shown = vec![];
    let mut whole = true;
    for _ in 0..count {
        let Some(v) = encoded(&mut b) else {
            whole = false;
            break;
        };
        shown.push(match &v {
            Var::Nil => "null".into(),
            Var::Bool(b) => b.to_string(),
            Var::Int(n) => n.to_string(),
            Var::Float(n) => format!("{n:?}"),
            Var::Str(s) => format!("{s:?}"),
            Var::Name(s) => format!("&{s:?}"),
            _ => "…".into(),
        });
        out.push(if let Var::Str(s) = v { Some((s, String::new())) } else { None });
    }
    // Дальше идёт сам код. Не разобрали его: строки всё равно есть, просто без имён
    if whole {
        whole = owners(&mut b, version, lines, tokens, &words, &shown, &mut out, code).is_some();
    }
    Some((out.into_iter().flatten().collect(), whole))
}

/// Ищем в коде тройки «имя, знак, строка» и заодно записываем сам код.
#[allow(clippy::too_many_arguments)]
fn owners(b: &mut Bin, version: u32, lines: u32, tokens: u32, words: &[String], shown: &[String], out: &mut [Option<(String, String)>], code: &mut String) -> Option<()> {
    let new = version >= 100;
    // Номера строк: в новых версиях за ними ещё и столбцы
    let mut at = b.take((lines as usize).checked_mul(if new { 16 } else { 8 })?)?.chunks_exact(8).map(|c| {
        let n = |i: usize| u32::from_le_bytes(c[i..i + 4].try_into().unwrap());
        (n(0), n(4) & 0xff_ffff)
    });
    let rows: std::collections::HashMap<u32, u32> = at.by_ref().take(lines as usize).collect();
    let cols: std::collections::HashMap<u32, u32> = at.collect();
    let signs = signs(version);
    let (mut row, mut indent) = (1, 0);
    let (name, value) = if new { (2, 3) } else { (1, 2) };
    let mut last: [Option<usize>; 2] = [None, None];
    for n in 0..tokens {
        let long = b.d.get(b.i)? & 0x80 != 0;
        let t = if long { b.u32()? } else { b.take(1)?[0] as u32 };
        if new {
            b.take(4)?;
        }
        let (kind, i) = (t & 0x7f, (t >> 8) as usize);
        if long && kind == value {
            if let (Some(w), Some(Some(s))) = (last[0].and_then(|w| words.get(w)), out.get_mut(i)) {
                if s.1.is_empty() {
                    s.1 = w.clone();
                }
            }
        }
        if let Some(signs) = &signs {
            // Пропущенные строки оставляем пустыми: тогда номера те же, что у автора
            if let Some(to) = rows.get(&n).copied().filter(|r| *r > row && *r < 200_000) {
                (row..to).for_each(|_| code.push('\n'));
                row = to;
                let tabs = if new { cols.get(&n).map_or(0, |c| c.saturating_sub(1) / 4) } else { indent };
                (0..tabs.min(20)).for_each(|_| code.push('\t'));
            }
            let sign = signs.get(kind as usize).copied().unwrap_or("");
            if long && (kind == name || new && kind == 1) {
                put(code, words.get(i)?);
            } else if long && kind == value {
                put(code, shown.get(i)?);
            } else if !new && kind == 4 {
                put(code, TYPES3.get(i).unwrap_or(&"?"));
            } else if !new && kind == 5 {
                // Номера встроенных функций менялись от версии к версии, имя угадывать не будем
                put(code, "builtin");
            } else if !new && kind == 91 {
                indent = i as u32;
            } else if !sign.is_empty() {
                put(code, sign);
            }
        } else if let Some(w) = words.get(i).filter(|_| long && kind == name) {
            // Между двумя именами один знак: почти всегда это точка
            code.push(if last[0].is_some() && last[1].is_none() { '.' } else { '\n' });
            code.push_str(w);
        }
        last = [last[1], (long && kind == name).then_some(i)];
    }
    Some(())
}

/// Значение в том виде, в каком Godot хранит его в скриптах и настройках.
pub fn encoded(b: &mut Bin) -> Option<Var> {
    let head = b.u32()?;
    let big = head & 1 << 16 != 0;
    let word = |b: &mut Bin| -> Option<String> {
        let n = b.len()?;
        let s = String::from_utf8_lossy(b.take(n)?).trim_end_matches('\0').to_string();
        b.take((4 - n % 4) % 4)?;
        Some(s)
    };
    Some(match head & 0xff {
        0 => Var::Nil,
        1 => Var::Bool(b.u32()? != 0),
        2 => Var::Int(if big { b.u64()? as i64 } else { b.u32()? as i32 as i64 }),
        3 => Var::Float(if big { f64::from_bits(b.u64()?) } else { f32::from_bits(b.u32()?) as f64 }),
        4 => Var::Str(word(b)?),
        21 => Var::Name(word(b)?),
        // Список строк: 23 в Godot 3, 34 в Godot 4
        23 | 34 => {
            let n = b.u32()?;
            (0..n).map(|_| word(b).map(Var::Str)).collect::<Option<_>>().map(Var::List)?
        }
        // Остальное в скриптах не встречается, а длина зависит от версии
        _ => return None,
    })
}
