//! Ruby Marshal 4.8: так RPG Maker XP, VX и Ace хранят данные. Код не исполняем.

#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    Nil,
    Bool(bool),
    Int(i64),
    Str(Vec<u8>),
    Sym(String),
    List(Vec<Val>),
    Map(Vec<(Val, Val)>),
    Obj(String, Vec<(String, Val)>),
    /// Прочитано, но для нас не важно.
    Other,
}

impl Val {
    pub fn get(&self, name: &str) -> &Val {
        match self {
            Val::Obj(_, v) => v.iter().find(|x| x.0 == name).map_or(&Val::Nil, |x| &x.1),
            _ => &Val::Nil,
        }
    }

    pub fn list(&self) -> &[Val] {
        if let Val::List(v) = self { v } else { &[] }
    }

    /// Значения списка или словаря: события карты лежат в словаре.
    pub fn each(&self) -> Vec<&Val> {
        match self {
            Val::List(v) => v.iter().collect(),
            Val::Map(v) => v.iter().map(|x| &x.1).collect(),
            _ => vec![],
        }
    }

    pub fn int(&self) -> i64 {
        if let Val::Int(i) = self { *i } else { 0 }
    }

    pub fn text(&self) -> Option<String> {
        if let Val::Str(b) = self { Some(crate::tyrano::text(b)) } else { None }
    }
}

struct Cur<'a> {
    d: &'a [u8],
    i: usize,
    syms: Vec<String>,
    objs: Vec<Val>,
    deep: usize,
}

pub fn load(d: &[u8]) -> Option<Val> {
    if d.get(..2) != Some(&[4, 8]) {
        return None;
    }
    Cur { d, i: 2, syms: vec![], objs: vec![], deep: 0 }.val()
}

impl Cur<'_> {
    fn byte(&mut self) -> Option<u8> {
        self.i += 1;
        self.d.get(self.i - 1).copied()
    }

    fn int(&mut self) -> Option<i64> {
        let c = self.byte()? as i8;
        Some(match c {
            0 => 0,
            1..=4 => (0..c).try_fold(0i64, |v, k| Some(v | (self.byte()? as i64) << (8 * k)))?,
            -4..=-1 => (0..-c).try_fold(-1i64, |v, k| Some(v & !(0xff << (8 * k)) | (self.byte()? as i64) << (8 * k)))?,
            5.. => c as i64 - 5,
            _ => c as i64 + 5,
        })
    }

    fn len(&mut self) -> Option<usize> {
        self.int().filter(|n| *n >= 0 && *n as usize <= self.d.len()).map(|n| n as usize)
    }

    fn bytes(&mut self) -> Option<Vec<u8>> {
        let n = self.len()?;
        let r = self.d.get(self.i..self.i + n)?.to_vec();
        self.i += n;
        Some(r)
    }

    fn sym(&mut self) -> Option<String> {
        match self.byte()? {
            b':' => {
                let s = String::from_utf8_lossy(&self.bytes()?).into_owned();
                self.syms.push(s.clone());
                Some(s)
            }
            b';' => {
                let i = self.len()?;
                self.syms.get(i).cloned()
            }
            b'I' => {
                let s = self.sym()?;
                self.vars()?;
                Some(s)
            }
            _ => None,
        }
    }

    fn vars(&mut self) -> Option<Vec<(String, Val)>> {
        let n = self.len()?;
        (0..n).map(|_| Some((self.sym()?.trim_start_matches('@').to_string(), self.val()?))).collect()
    }

    fn keep(&mut self, v: Val) -> Val {
        self.objs.push(v.clone());
        v
    }

    fn val(&mut self) -> Option<Val> {
        self.deep += 1;
        if self.deep > 2000 {
            return None;
        }
        let r = self.one();
        self.deep -= 1;
        r
    }

    fn one(&mut self) -> Option<Val> {
        Some(match self.byte()? {
            b'0' => Val::Nil,
            b'T' => Val::Bool(true),
            b'F' => Val::Bool(false),
            b'i' => Val::Int(self.int()?),
            b':' | b';' => {
                self.i -= 1;
                Val::Sym(self.sym()?)
            }
            b'@' => {
                let i = self.len()?;
                self.objs.get(i).cloned().unwrap_or(Val::Other)
            }
            b'I' => {
                let v = self.val()?;
                self.vars()?;
                v
            }
            b'"' => {
                let s = Val::Str(self.bytes()?);
                self.keep(s)
            }
            b'f' | b'c' | b'm' | b'M' => {
                self.bytes()?;
                self.keep(Val::Other)
            }
            b'/' => {
                self.bytes()?;
                self.byte()?;
                self.keep(Val::Other)
            }
            b'l' => {
                self.byte()?;
                let n = self.len()? * 2;
                self.i += n;
                self.keep(Val::Other)
            }
            // Списки могут ссылаться сами на себя: место в таблице занимаем сразу
            b'[' => {
                self.keep(Val::Other);
                let n = self.len()?;
                Val::List((0..n).map(|_| self.val()).collect::<Option<_>>()?)
            }
            k @ (b'{' | b'}') => {
                self.keep(Val::Other);
                let n = self.len()?;
                let v = (0..n).map(|_| Some((self.val()?, self.val()?))).collect::<Option<_>>()?;
                if k == b'}' {
                    self.val()?;
                }
                Val::Map(v)
            }
            b'o' | b'S' => {
                let at = self.objs.len();
                self.objs.push(Val::Other);
                let c = self.sym()?;
                let v = Val::Obj(c, self.vars()?);
                // Большие объекты не копируем: на них ссылаются редко
                if self.i < 1 << 16 {
                    self.objs[at] = v.clone();
                }
                v
            }
            b'u' => {
                self.sym()?;
                self.bytes()?;
                self.keep(Val::Other)
            }
            b'U' => {
                self.keep(Val::Other);
                self.sym()?;
                self.val()?;
                Val::Other
            }
            b'e' | b'C' => {
                self.sym()?;
                self.val()?
            }
            b'd' => {
                self.keep(Val::Other);
                self.sym()?;
                self.val()?
            }
            _ => return None,
        })
    }
}

fn put_int(out: &mut Vec<u8>, n: i64) {
    match n {
        0 => out.push(0),
        1..=122 => out.push(n as u8 + 5),
        -123..=-1 => out.push((n - 5) as u8),
        _ => {
            let b = n.to_le_bytes();
            let len = (1..=4).find(|k| n >> (8 * k) == if n < 0 { -1 } else { 0 }).unwrap_or(4);
            out.push(if n < 0 { (-(len as i8)) as u8 } else { len as u8 });
            out.extend(&b[..len]);
        }
    }
}

/// Файл скриптов: номер, название и сжатый код каждого раздела.
pub fn scripts(list: &[(i64, Vec<u8>, Vec<u8>)], utf8: bool) -> Vec<u8> {
    let mut out = vec![4, 8, b'['];
    put_int(&mut out, list.len() as i64);
    for (i, (id, name, code)) in list.iter().enumerate() {
        out.extend(b"[\x08i");
        put_int(&mut out, *id);
        out.extend(if utf8 { &b"I\""[..] } else { b"\"" });
        put_int(&mut out, name.len() as i64);
        out.extend(name);
        if utf8 {
            // Новый Ruby различает строки по кодировке: название помечаем как UTF-8
            out.extend(if i == 0 { &b"\x06:\x06ET"[..] } else { b"\x06;\0T" });
        }
        out.push(b'"');
        put_int(&mut out, code.len() as i64);
        out.extend(code);
    }
    out
}
