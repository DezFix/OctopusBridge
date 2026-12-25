//! Читы: скорость, сцены и значения из кода игры по именам самого автора.

use crate::api::{text, P};
use crate::engine::{ptr, Engine, Keep};
use crate::link::json;
use crate::screen::Screen;
use crate::words::Words;
use std::collections::{HashMap, HashSet};
use std::ptr::null_mut;

// Виды значений из `il2cpp-blob.h`
const BOOL: i32 = 2;
const I1: i32 = 4;
const U1: i32 = 5;
const I2: i32 = 6;
const U2: i32 = 7;
const I4: i32 = 8;
const U4: i32 = 9;
const I8: i32 = 10;
const U8: i32 = 11;
const R4: i32 = 12;
const R8: i32 = 13;
const STRING: i32 = 14;
const CLASS: i32 = 18;
const GENERIC: i32 = 21;
const ARRAY: i32 = 29;

fn simple(t: i32) -> bool {
    matches!(t, BOOL | I1..=STRING)
}

fn size(t: i32) -> usize {
    match t {
        BOOL | I1 | U1 => 1,
        I2 | U2 => 2,
        I4 | U4 | R4 => 4,
        _ => 8,
    }
}

#[derive(Clone)]
struct Field {
    f: P,
    name: String,
    kind: i32,
    fixed: bool,
}

enum Place {
    /// Поле предмета или класса, если предмета нет.
    Field(Option<Keep>, P),
    /// Место в массиве или списке.
    Item(Keep, bool, usize),
}

struct Slot {
    at: Place,
    kind: i32,
    name: String,
    player: bool,
    /// Предмет Unity, которому принадлежит значение: убитого врага правка трогать не должна.
    host: Option<Keep>,
}

pub struct Cheats {
    speed: f32,
    own: f32,
    set: Option<f32>,
    paused: bool,
    slots: Vec<(String, Slot)>,
    index: HashMap<String, usize>,
    frozen: HashMap<String, (Slot, String)>,
    mine: HashMap<usize, bool>,
    of: HashMap<usize, Vec<Field>>,
    statics: Option<Vec<(P, Vec<Field>)>>,
    numbers: HashMap<(usize, usize), String>,
    last: HashMap<String, usize>,
    scanned: f64,
    cut: bool,
}

impl Default for Cheats {
    fn default() -> Self {
        Cheats { speed: 1., own: 1., set: None, paused: false, slots: vec![], index: HashMap::new(), frozen: HashMap::new(), mine: HashMap::new(), of: HashMap::new(), statics: None, numbers: HashMap::new(), last: HashMap::new(), scanned: -100., cut: false }
    }
}

const MAX: usize = 6000;
const MANY: usize = 200;

/// Библиотеки самой Unity и её дополнений: значений игры в них нет.
fn game_code(name: &str) -> bool {
    let n = name.to_lowercase();
    const OTHER: &[&str] = &["unity", "system", "mscorlib", "mono", "netstandard", "microsoft", "newtonsoft", "dotween", "steamworks", "com.", "facepunch", "rewired", "cinemachine", "tmpro", "sirenix", "spine", "unitask", "nunit", "i18n", "__generated"];
    n.starts_with("assembly-csharp") || !OTHER.iter().any(|o| n.starts_with(o))
}

impl Slot {
    fn copy(&self, e: &Engine) -> Option<Slot> {
        let at = match &self.at {
            Place::Field(None, f) => Place::Field(None, *f),
            Place::Field(Some(k), f) => Place::Field(Some(e.keep(k.get())?), *f),
            Place::Item(k, l, i) => Place::Item(e.keep(k.get())?, *l, *i),
        };
        Some(Slot { at, kind: self.kind, name: self.name.clone(), player: self.player, host: self.host.as_ref().and_then(|h| e.keep(h.get())) })
    }

    fn alive(&self, e: &Engine) -> bool {
        self.host.as_ref().is_none_or(|h| e.alive(h.get()).is_some())
    }

    /// Прочитать или записать восемь байт значения. У строки это её адрес.
    fn raw(&self, e: &Engine, new: Option<u64>) -> Option<u64> {
        let mut v = new.unwrap_or(0);
        let p = ptr(&mut v);
        unsafe {
            match &self.at {
                Place::Field(None, f) => match new {
                    // Строку движок ждёт саму, а не её адрес в памяти
                    Some(n) if self.kind == STRING => (e.a.field_static_set_value?)(*f, n as P),
                    Some(_) => (e.a.field_static_set_value?)(*f, p),
                    None => (e.a.field_static_get_value?)(*f, p),
                },
                Place::Field(Some(o), f) => match new {
                    Some(n) if self.kind == STRING => (e.a.field_set_value)(o.get(), *f, n as P),
                    Some(_) => (e.a.field_set_value)(o.get(), *f, p),
                    None => (e.a.field_get_value)(o.get(), *f, p),
                },
                Place::Item(o, list, i) => {
                    let (array, n) = items(e, o.get(), *list)?;
                    if *i >= n {
                        return None;
                    }
                    let at = e.a.at(array, *i, size(self.kind))?;
                    match new {
                        Some(n) if self.kind == STRING => match e.a.gc_wbarrier_set_field {
                            Some(set) => set(array, at.cast(), n as P),
                            None => *at.cast::<u64>() = n,
                        },
                        Some(_) => std::ptr::copy_nonoverlapping(p.cast::<u8>(), at.cast(), size(self.kind)),
                        None => std::ptr::copy_nonoverlapping(at.cast::<u8>(), p.cast(), size(self.kind)),
                    }
                }
            }
        }
        Some(v)
    }

    /// Значение в виде JSON.
    fn read(&self, e: &Engine) -> Option<String> {
        if !self.alive(e) {
            return None;
        }
        let v = self.raw(e, None)?;
        Some(match self.kind {
            BOOL => (v as u8 != 0).to_string(),
            I1 => (v as i8).to_string(),
            U1 => (v as u8).to_string(),
            I2 => (v as i16).to_string(),
            U2 => (v as u16).to_string(),
            I4 => (v as i32).to_string(),
            U4 => (v as u32).to_string(),
            I8 => (v as i64).to_string(),
            U8 => v.to_string(),
            R4 => Some(f32::from_bits(v as u32)).filter(|x| x.is_finite())?.to_string(),
            R8 => Some(f64::from_bits(v)).filter(|x| x.is_finite())?.to_string(),
            _ => {
                let s = e.a.read(v as P).filter(|s| s.chars().count() <= 200)?;
                let mut b = String::new();
                json(&mut b, &s);
                b
            }
        })
    }

    /// Первая буква это тип значения: b, n или s. Тип поля важнее.
    fn write(&self, e: &Engine, v: &str) -> Option<()> {
        if !self.alive(e) {
            return None;
        }
        let x = v.get(1..)?;
        let whole = || x.parse::<i128>().ok().or_else(|| x.parse::<f64>().ok().filter(|f| f.is_finite()).map(|f| f.round() as i128));
        // Число, которое не помещается, лучше не записать, чем испортить
        let fit = |a: i128, b: i128| whole().filter(|n| (a..=b).contains(n)).map(|n| n as u64);
        let raw = match self.kind {
            BOOL => (x == "1" || x == "true") as u64,
            I1 => fit(i8::MIN as i128, i8::MAX as i128)?,
            U1 => fit(0, u8::MAX as i128)?,
            I2 => fit(i16::MIN as i128, i16::MAX as i128)?,
            U2 => fit(0, u16::MAX as i128)?,
            I4 => fit(i32::MIN as i128, i32::MAX as i128)?,
            U4 => fit(0, u32::MAX as i128)?,
            I8 => fit(i64::MIN as i128, i64::MAX as i128)?,
            U8 => fit(0, u64::MAX as i128)?,
            R4 => x.parse::<f32>().ok().filter(|f| f.is_finite())?.to_bits() as u64,
            R8 => x.parse::<f64>().ok().filter(|f| f.is_finite())?.to_bits(),
            STRING => e.a.string(x) as u64,
            _ => return None,
        };
        self.raw(e, Some(raw)).map(|_| ())
    }
}

/// Массив и сколько в нём занято. У списка массив внутри и бывает с запасом.
fn items(e: &Engine, o: P, list: bool) -> Option<(P, usize)> {
    if !list {
        return Some((o, unsafe { (e.a.array_length)(o) } as usize));
    }
    let array = e.inside(o, "_items")?;
    let mut n = 0i32;
    unsafe { (e.a.field_get_value)(o, e.a.field(e.class_of(o), "_size")?, ptr(&mut n)) };
    Some((array, (n.max(0) as usize).min(unsafe { (e.a.array_length)(array) } as usize)))
}

/// Обход значений за один проход.
struct Walk<'a> {
    e: &'a Engine,
    seen: HashSet<usize>,
    slots: Vec<(String, Slot)>,
    tail: Vec<(String, Slot)>,
    player: bool,
    cut: bool,
}

impl Cheats {
    pub fn step(&mut self, e: &Engine) {
        if self.speed != 1. || self.paused || self.set.is_some() {
            if let Some(now) = e.speed() {
                // Игра поменяла скорость сама, например открыла меню: помним её значение
                if Some(now) != self.set {
                    self.own = now;
                }
                let mut to = if self.paused { 0. } else { self.own * self.speed };
                if self.speed == 1. && !self.paused {
                    self.set = None;
                    to = self.own;
                } else {
                    self.set = Some(to);
                }
                if now != to {
                    e.set_speed(to);
                }
            }
        }
        for (s, v) in self.frozen.values() {
            s.write(e, v);
        }
    }

    fn hold(&mut self, e: &Engine) {
        if self.set.is_none() {
            self.own = e.speed().unwrap_or(1.);
            self.set = Some(self.own);
        }
    }

    pub fn run(&mut self, op: &str, c: &HashMap<&str, &str>, e: &Engine) {
        let id = c.get("id").and_then(|s| s.get(1..)).unwrap_or("");
        let v = c.get("value").copied().unwrap_or("");
        let slot = self.index.get(id).map(|i| &self.slots[*i].1);
        match op {
            "speed" => {
                self.hold(e);
                self.speed = v.get(1..).and_then(|x| x.parse::<f32>().ok()).unwrap_or(1.).clamp(0.1, 20.);
            }
            "pause" => {
                self.hold(e);
                self.paused = v == "b1";
            }
            "restart" => e.load(&e.scene()),
            "goto" => e.load(id),
            "set" => {
                if let Some(s) = slot {
                    s.write(e, v);
                    if let Some(f) = self.frozen.get_mut(id) {
                        f.1 = v.into();
                    }
                }
            }
            "freeze" => {
                let one = slot.filter(|_| c.get("on") == Some(&"b1")).and_then(|s| s.copy(e));
                match one {
                    Some(s) => drop(self.frozen.insert(id.into(), (s, v.into()))),
                    None => drop(self.frozen.remove(id)),
                }
            }
            _ => {}
        }
    }

    pub fn state(&mut self, want: &str, now: f64, e: &mut Engine, w: &Words, s: &Screen) -> String {
        let mut b = String::from("{\"ready\":true");
        match want {
            "main" => {
                b += &format!(",\"main\":{{\"speed\":{},\"paused\":{},\"scene\":", self.speed, self.paused);
                json(&mut b, &e.scene());
                b += &format!(",\"info\":[{},{},{}],\"error\":", s.seen, s.translated, w.count());
                json(&mut b, &e.error);
                b.push('}');
            }
            "rooms" => {
                b += ",\"rooms\":[";
                for (i, n) in e.scenes().iter().enumerate() {
                    if i > 0 {
                        b.push(',');
                    }
                    json(&mut b, n);
                }
                b.push(']');
            }
            "vars" | "flags" => {
                if now >= self.scanned + 3. {
                    self.scanned = now;
                    self.collect(e);
                }
                b += &format!(",\"{want}\":[");
                let mut first = true;
                for (id, x) in &self.slots {
                    if (x.kind == BOOL) != (want == "flags") {
                        continue;
                    }
                    let Some(v) = x.read(e) else { continue };
                    if !std::mem::replace(&mut first, false) {
                        b.push(',');
                    }
                    b += "{\"id\":";
                    json(&mut b, id);
                    b += ",\"name\":";
                    json(&mut b, &x.name);
                    b += &format!(",\"value\":{v},\"frozen\":{},\"player\":{}}}", self.frozen.contains_key(id), x.player);
                }
                b += if self.cut { "],\"cut\":true" } else { "]" };
            }
            _ => {}
        }
        b.push('}');
        b
    }

    fn ours(&mut self, e: &Engine, class: P) -> bool {
        let image = unsafe { (e.a.class_get_image)(class) };
        *self.mine.entry(image as usize).or_insert_with(|| game_code(&text(unsafe { (e.a.image_get_name)(image) })))
    }

    fn fields(&mut self, e: &Engine, class: P) -> Vec<Field> {
        if let Some(f) = self.of.get(&(class as usize)) {
            return f.clone();
        }
        let list: Vec<P> = e.a.parents(class).collect();
        let mut out = vec![];
        for c in list {
            if !self.ours(e, c) {
                break;
            }
            out.extend(useful(e, c, false));
        }
        self.of.insert(class as usize, out.clone());
        out
    }

    /// Общие значения классов. Класс, который игра ещё не трогала, не запускаем: это
    /// могло бы изменить её поведение. Такие появятся, когда игра до них дойдёт.
    fn statics(&mut self, e: &Engine) -> Vec<(P, Vec<Field>)> {
        let (Some(count), Some(get), Some(data), Some(_), Some(_)) = (e.a.image_get_class_count, e.a.image_get_class, e.a.class_get_static_field_data, e.a.field_static_get_value, e.a.field_static_set_value) else { return vec![] };
        if self.statics.is_none() {
            let mut out = vec![];
            for image in e.a.images().into_iter().filter(|i| game_code(&text(unsafe { (e.a.image_get_name)(*i) }))) {
                for i in 0..unsafe { count(image) } {
                    let c = unsafe { get(image, i) };
                    let odd = |f: Option<unsafe extern "C" fn(P) -> bool>| f.is_some_and(|f| unsafe { f(c) });
                    if c.is_null() || odd(e.a.class_is_generic) || odd(e.a.class_is_enum) || e.name_of(c).starts_with('<') {
                        continue;
                    }
                    let f = useful(e, c, true);
                    if !f.is_empty() {
                        out.push((c, f));
                    }
                }
            }
            self.statics = Some(out);
        }
        self.statics.iter().flatten().filter(|x| unsafe { !data(x.0).is_null() }).cloned().collect()
    }

    fn collect(&mut self, e: &mut Engine) {
        self.slots.clear();
        self.index.clear();
        let Some(script) = e.script else { return };
        // Пока обходим, этот массив держит все найденные предметы
        let Some(all) = e.find(script) else { return };
        let e = &*e;
        let mut list = vec![];
        let mut count: HashMap<usize, usize> = HashMap::new();
        let mut players = HashSet::new();
        for o in e.a.items(all.get()) {
            let class = e.class_of(o);
            let Some(id) = e.alive(o).filter(|_| self.ours(e, class)) else { continue };
            // Заготовки, которых нет на сцене: их значения человеку ни к чему
            let host = e.get(o, "gameObject").filter(|g| !g.is_null());
            if host.and_then(|g| e.value::<bool>(g, "activeInHierarchy")) == Some(false) {
                continue;
            }
            *count.entry(class as usize).or_default() += 1;
            let fields = self.fields(e, class);
            fields.iter().for_each(|f| point(e, f, o, &mut players));
            list.push((o, id, class, host.and_then(|g| e.alive(g)), fields));
        }
        let statics = self.statics(e);
        statics.iter().flat_map(|x| &x.1).for_each(|f| point(e, f, null_mut(), &mut players));
        let hero = |o: P, host: Option<usize>| host.is_some_and(|h| players.contains(&h)) || e.string(o, "tag").as_deref() == Some("Player");
        // Персонажей одного класса бывают сотни: сначала игрок, потом то, что в игре одно, потом остальные
        let mut order: Vec<(u8, usize)> = list.iter().enumerate().map(|(i, x)| (if hero(x.0, x.3) { 0 } else if count[&(x.2 as usize)] == 1 { 1 } else { 3 }, i)).collect();
        order.push((2, usize::MAX));
        order.sort();
        let mut w = Walk { e, seen: HashSet::new(), slots: vec![], tail: vec![], player: false, cut: false };
        for (rank, i) in order {
            w.player = rank == 0;
            if i == usize::MAX {
                for (c, f) in &statics {
                    let n = e.name_of(*c);
                    self.walk(&mut w, f, null_mut(), &n, &n, 0, null_mut());
                }
                continue;
            }
            let (o, id, class, _, fields) = &list[i];
            let kind = e.name_of(*class);
            // Номер закреплён за объектом: иначе после чьей-то смерти правка попала бы в другого
            let n = self.last.get(&kind).copied().unwrap_or(0);
            let label = self.numbers.entry((*id, *class as usize)).or_insert_with(|| {
                self.last.insert(kind.clone(), n + 1);
                if n == 0 { kind.clone() } else { format!("{kind}#{}", n + 1) }
            });
            let label = label.clone();
            let name = e.name(*o).unwrap_or_default();
            let name = if name.is_empty() || name == kind { kind } else { format!("{name} · {kind}") };
            self.walk(&mut w, fields, *o, &label, &name, 0, *o);
        }
        let Walk { slots, tail, cut, .. } = w;
        self.cut = cut || slots.len() + tail.len() > MAX;
        for (id, s) in slots.into_iter().chain(tail).take(MAX) {
            let mut free = id.clone();
            let mut n = 2;
            while self.index.contains_key(&free) {
                free = format!("{id} ({n})");
                n += 1;
            }
            self.index.insert(free.clone(), self.slots.len());
            self.slots.push((free, s));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn walk(&mut self, w: &mut Walk, fields: &[Field], o: P, id: &str, name: &str, deep: u8, host: P) {
        if !o.is_null() && !w.seen.insert(o as usize) {
            return;
        }
        for f in fields {
            let (id, name) = (format!("{id}.{}", f.name), format!("{name}.{}", f.name));
            if simple(f.kind) {
                let at = if o.is_null() { None } else { w.e.keep(o) };
                if f.fixed || at.is_none() != o.is_null() {
                    continue;
                }
                w.put(id, name, Place::Field(at, f.f), f.kind, host);
            } else if deep <= 2 {
                if let Some(v) = value(w.e, f, o) {
                    self.inside(w, v, &id, &name, deep + 1, host);
                }
            }
        }
    }

    fn inside(&mut self, w: &mut Walk, v: P, id: &str, name: &str, deep: u8, host: P) {
        let e = w.e;
        let class = e.class_of(v);
        // Объекты сцены обойдём и так, а данные автора бывают только по ссылке
        if e.component.is_some_and(|c| e.a.is(class, c)) || e.object.is_some_and(|c| e.a.is(class, c)) {
            return;
        }
        let kind = e.name_of(class);
        let array = unsafe { (e.a.type_get_type)((e.a.class_get_type)(class)) } == ARRAY;
        if array || kind == "List`1" {
            let Some((data, n)) = items(e, v, !array) else { return };
            let Some(item) = e.a.class_get_element_class.map(|f| unsafe { f(e.class_of(data)) }).filter(|c| !c.is_null()) else { return };
            let t = unsafe { (e.a.type_get_type)((e.a.class_get_type)(item)) };
            // Перечисление внутри тоже число, но менять его вслепую нельзя
            if e.a.class_is_enum.is_some_and(|f| unsafe { f(item) }) || !simple(t) && unsafe { (e.a.class_is_valuetype)(item) } {
                return;
            }
            for i in 0..n.min(MANY) {
                let (id, name) = (format!("{id}[{i}]"), format!("{name}[{i}]"));
                if simple(t) {
                    let Some(k) = e.keep(v) else { return };
                    w.put(id, name, Place::Item(k, !array, i), t, host);
                } else if deep < 3 {
                    let Some(x) = e.a.at(data, i, 8).map(|p| unsafe { *p.cast::<P>() }).filter(|p| !p.is_null()) else { continue };
                    self.inside(w, x, &id, &name, deep + 1, host);
                }
            }
        } else if self.ours(e, class) {
            let f = self.fields(e, class);
            self.walk(w, &f, v, id, name, deep, host);
        }
    }
}

impl Walk<'_> {
    fn put(&mut self, id: String, name: String, at: Place, kind: i32, host: P) {
        let s = Slot { at, kind, name, player: self.player, host: self.e.keep(host) };
        // Таблицы автора бывают на тысячи строк: они идут в конец и не вытесняют обычные значения
        let to = if self.player || !id.contains('[') { &mut self.slots } else { &mut self.tail };
        if to.len() < MAX { to.push((id, s)) } else { self.cut = true }
    }
}

/// Поля класса, в которых бывают значения игры.
fn useful(e: &Engine, class: P, fixed_place: bool) -> Vec<Field> {
    let mut out = vec![];
    for f in e.a.fields(class) {
        let flags = unsafe { (e.a.field_get_flags)(f) };
        // 0x10 общее для класса, 0x40 постоянное, 0x20 только для чтения
        if (flags & 0x10 != 0) != fixed_place || flags & 0x40 != 0 {
            continue;
        }
        // Отдельное значение для каждого потока: читать такое этим способом нельзя
        if fixed_place && e.a.field_get_offset.is_none_or(|o| unsafe { o(f) } as i32 == -1) {
            continue;
        }
        let t = unsafe { (e.a.field_get_type)(f) };
        let kind = unsafe { (e.a.type_get_type)(t) };
        let link = matches!(kind, CLASS | ARRAY) || kind == GENERIC && !unsafe { (e.a.class_is_valuetype)((e.a.class_from_type)(t)) };
        if !simple(kind) && !link {
            continue;
        }
        let raw = text(unsafe { (e.a.field_get_name)(f) });
        // Свойство вида `Gold { get; set; }` хранится под именем `<Gold>k__BackingField`
        let name = raw.strip_prefix('<').and_then(|s| s.split_once('>')).map(|x| x.0.to_string()).filter(|s| !s.is_empty()).unwrap_or(raw);
        out.push(Field { f, name, kind, fixed: flags & 0x20 != 0 });
    }
    out
}

/// Предмет, на который ссылается поле.
fn value(e: &Engine, f: &Field, o: P) -> Option<P> {
    let mut v: P = null_mut();
    unsafe {
        match o.is_null() {
            true => (e.a.field_static_get_value?)(f.f, ptr(&mut v)),
            false => (e.a.field_get_value)(o, f.f, ptr(&mut v)),
        }
    }
    (!v.is_null()).then_some(v)
}

/// Чьи значения человек ищет чаще всего: на них указывают поля вида `player` и `playerStats`.
fn point(e: &Engine, f: &Field, o: P, out: &mut HashSet<usize>) {
    if simple(f.kind) || !f.name.to_lowercase().contains("player") {
        return;
    }
    let Some(v) = value(e, f, o) else { return };
    let mut mark = |v: P| {
        let class = e.class_of(v);
        let g = if e.component.is_some_and(|c| e.a.is(class, c)) {
            e.alive(v).and_then(|_| e.get(v, "gameObject"))
        } else {
            e.object.filter(|c| e.a.is(class, *c)).map(|_| v)
        };
        out.extend(g.and_then(|g| e.alive(g)));
    };
    if f.kind != ARRAY && e.name_of(e.class_of(v)) != "List`1" {
        return mark(v);
    }
    let Some((data, n)) = items(e, v, f.kind != ARRAY) else { return };
    // Только ссылки: у чисел внутри массива другого размера место
    let link = e.a.class_get_element_class.is_some_and(|f| unsafe { !(e.a.class_is_valuetype)(f(e.class_of(data))) });
    if link {
        (0..n.min(16)).filter_map(|i| e.a.at(data, i, 8)).map(|p| unsafe { *p.cast::<P>() }).filter(|p| !p.is_null()).for_each(&mut mark);
    }
}
