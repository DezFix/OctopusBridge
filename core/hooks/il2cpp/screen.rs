//! Надписи на экране: что игра показывает и что показать вместо этого.

use crate::api::P;
use crate::engine::{ptr, Engine, Keep};
use crate::words::{letters, Words};
use std::collections::{HashMap, HashSet};
use std::ptr::null_mut;
use std::time::Instant;

#[derive(Default)]
struct View {
    src: Option<String>,
    shown: String,
    since: f64,
    rev: Option<u64>,
    growing: bool,
    told: bool,
    dressed: bool,
    failed: u8,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Ui,
    Tmp,
    Mesh,
}

struct Source {
    kind: Kind,
    class: P,
    list: Option<Keep>,
}

pub struct Screen {
    sources: Vec<Source>,
    views: HashMap<usize, View>,
    next: f64,
    rest: f64,
    fonts: Fonts,
    pub seen: usize,
    pub translated: usize,
}

/// Столько надпись должна простоять, чтобы считаться дописанной.
const QUIET: f64 = 0.4;

impl Screen {
    pub fn new(e: &Engine) -> Self {
        let sources = [(Kind::Ui, "UnityEngine.UI", "Text"), (Kind::Tmp, "TMPro", "TMP_Text"), (Kind::Mesh, "UnityEngine", "TextMesh")]
            .into_iter()
            .filter_map(|(kind, space, name)| Some(Source { kind, class: e.a.class(space, name)?, list: None }))
            .collect();
        Screen { sources, views: HashMap::new(), next: 0., rest: 0., fonts: Fonts::default(), seen: 0, translated: 0 }
    }

    pub fn step(&mut self, e: &mut Engine, w: &mut Words, now: f64) {
        if self.sources.is_empty() {
            return e.fail("NoLabels");
        }
        if now < self.rest {
            return;
        }
        let from = Instant::now();
        if now >= self.next {
            self.next = now + 0.3;
            if self.views.len() > 5000 {
                self.views.clear();
            }
            let mut none = true;
            for s in &mut self.sources {
                s.list = e.find(s.class);
                none &= s.list.is_none();
            }
            if none {
                e.fail("NoFind");
            }
        }
        for s in &self.sources {
            let Some(list) = &s.list else { continue };
            for o in e.a.items(list.get()) {
                let Some(id) = e.alive(o) else { continue };
                let v = self.views.entry(id).or_default();
                if v.failed > 3 {
                    continue;
                }
                match look(v, s.kind, o, e, w, &mut self.fonts, now) {
                    Some(Did::Saw) => self.seen += 1,
                    Some(Did::Put) => {
                        self.seen += 1;
                        self.translated += 1;
                    }
                    Some(Did::Nothing) => {}
                    None => {
                        // Сбой в одной надписи не должен оставить без перевода все остальные
                        v.failed += 1;
                        e.fail("NoText");
                    }
                }
            }
        }
        // В тяжёлой игре отдыхаем дольше, чем работаем: кадры важнее
        let took = from.elapsed().as_secs_f64();
        self.rest = if took > 0.004 { now + took * 10. } else { 0. };
    }
}

enum Did {
    Nothing,
    Saw,
    Put,
}

fn read(e: &Engine, o: P, kind: Kind) -> Option<String> {
    if e.has(o, "text") {
        return Some(e.string(o, "text").unwrap_or_default());
    }
    // Чтение вырезано, а само поле осталось
    let name = match kind {
        Kind::Ui => "m_Text",
        Kind::Tmp => "m_text",
        Kind::Mesh => return None,
    };
    e.a.field(e.class_of(o), name)?;
    Some(e.inside(o, name).and_then(|s| e.a.read(s)).unwrap_or_default())
}

fn look(v: &mut View, kind: Kind, o: P, e: &mut Engine, w: &mut Words, fonts: &mut Fonts, now: f64) -> Option<Did> {
    let cur = read(e, o, kind)?;
    if cur.is_empty() {
        v.src = None;
        v.growing = false;
        return Some(Did::Nothing);
    }
    let mut did = Did::Nothing;
    if v.src.is_none() || cur != v.shown {
        let mut src = cur.clone();
        if let Some(old) = &v.src {
            // Игра дописала букву к тому, что видит в надписи, то есть к нашему переводу
            if v.shown != *old && !v.shown.is_empty() {
                if let Some(more) = cur.strip_prefix(v.shown.as_str()).filter(|m| (1..=3).contains(&m.chars().count())) {
                    src = format!("{old}{more}");
                }
            }
        }
        v.growing = v.src.as_ref().is_some_and(|old| src.len() > old.len() && src.starts_with(old.as_str()));
        v.src = Some(src);
        v.shown = cur;
        v.since = now;
        v.told = false;
        v.rev = None;
        did = Did::Saw;
    }
    let src = v.src.clone()?;
    let still = now - v.since >= QUIET;
    if v.rev != Some(w.rev) {
        v.rev = Some(w.rev);
        if !letters(&src) {
            return Some(did);
        }
        let t = w.find(&src).or_else(|| if v.growing && !still { w.part(&src) } else { None });
        if let Some(t) = t {
            return if t == v.shown { Some(did) } else { put(v, o, kind, &src, &t, e, w, fonts) };
        }
    }
    // Реплика, которая ещё печатается, целой не будет: ждём, пока она замрёт
    if still && !v.told {
        v.told = true;
        if w.find(&src).is_none() {
            w.miss(&src);
        }
    }
    Some(did)
}

#[allow(clippy::too_many_arguments)]
fn put(v: &mut View, o: P, kind: Kind, src: &str, t: &str, e: &mut Engine, w: &Words, fonts: &mut Fonts) -> Option<Did> {
    let (a, b) = (src.chars().count(), t.chars().count());
    if !v.dressed || b > a {
        v.dressed = true;
        let longer = b * 10 > a * 11;
        match kind {
            Kind::Ui => dress_ui(e, w, fonts, o, longer),
            Kind::Tmp => dress_tmp(e, w, fonts, o, longer),
            // Свой шрифт здесь требует и своего материала, поэтому оставляем шрифт автора
            Kind::Mesh => {}
        }
    }
    let s = e.a.string(t);
    if !e.set(o, "text", s) {
        return None;
    }
    v.shown = read(e, o, kind)?;
    Some(Did::Put)
}

/// Длинный перевод сам уменьшается до размеров надписи.
fn dress_ui(e: &mut Engine, w: &Words, fonts: &mut Fonts, o: P, longer: bool) {
    if let Some(f) = fonts.plain(e, w, e.get(o, "font").unwrap_or(null_mut())) {
        e.set(o, "font", f);
    }
    let size = e.value::<i32>(o, "fontSize").unwrap_or(0);
    if longer && size > 0 && e.value::<bool>(o, "resizeTextForBestFit") == Some(false) {
        let (mut max, mut min, mut on) = (size, (size * 6 / 10).max(1), 1u8);
        if e.set(o, "resizeTextMaxSize", ptr(&mut max)) && e.set(o, "resizeTextMinSize", ptr(&mut min)) {
            e.set(o, "resizeTextForBestFit", ptr(&mut on));
        }
    }
}

fn dress_tmp(e: &mut Engine, w: &Words, fonts: &mut Fonts, o: P, longer: bool) {
    fonts.tmp(e, w, o);
    let size = e.value::<f32>(o, "fontSize").unwrap_or(0.);
    if longer && size > 0. && e.value::<bool>(o, "enableAutoSizing") == Some(false) {
        let (mut max, mut min, mut on) = (size, size * 0.6, 1u8);
        if e.set(o, "fontSizeMax", ptr(&mut max)) && e.set(o, "fontSizeMin", ptr(&mut min)) {
            e.set(o, "enableAutoSizing", ptr(&mut on));
        }
    }
}

#[derive(Default)]
struct Fonts {
    own: Option<Keep>,
    asset: Option<Keep>,
    tried: [bool; 2],
    done: HashSet<usize>,
}

impl Fonts {
    /// Замена шрифту автора или `None`, если он подходит.
    fn plain(&mut self, e: &Engine, w: &Words, f: P) -> Option<P> {
        let (need, mode) = (w.conf("letters"), w.conf("font"));
        if mode == "off" || need.is_empty() && mode != "always" {
            return None;
        }
        if mode != "always" && !f.is_null() && need.chars().all(|c| has_char(e, f, c)) {
            return None;
        }
        if !std::mem::replace(&mut self.tried[0], true) {
            self.own = system_font(e).and_then(|f| e.keep(f));
        }
        self.own.as_ref().map(Keep::get)
    }

    fn tmp(&mut self, e: &mut Engine, w: &Words, t: P) {
        let (need, mode) = (w.conf("letters").to_string(), w.conf("font").to_string());
        let f = e.get(t, "font").unwrap_or(null_mut());
        if mode == "off" || need.is_empty() && mode != "always" {
            return;
        }
        let Some(id) = e.alive(f) else { return };
        if mode != "always" {
            if !self.done.insert(id) {
                return;
            }
            let s = e.a.string(&need);
            if e.invoke(f, "HasCharacters", &["System.String"], &mut [s]).and_then(|r| e.a.unbox::<bool>(r)) == Some(true) {
                return;
            }
        }
        if !std::mem::replace(&mut self.tried[1], true) {
            self.asset = tmp_font(e).and_then(|f| e.keep(f));
        }
        let Some(own) = self.asset.as_ref().map(Keep::get) else { return e.fail("NoFont") };
        if e.alive(own) == Some(id) {
            return;
        }
        if mode == "always" {
            e.set(t, "font", own);
        } else if spare(e, f, own).is_none() {
            // Буквы автора остаются, наш шрифт рисует только те, которых не хватает
            e.fail("NoFont");
        }
    }
}

fn has_char(e: &Engine, f: P, c: char) -> bool {
    let mut n = c as u16;
    if let Some(r) = e.invoke(f, "HasCharacter", &["System.Char"], &mut [ptr(&mut n)]) {
        return e.a.unbox::<bool>(r).unwrap_or(true);
    }
    // Не узнать: шрифт автора не трогаем
    let Some(p) = e.a.inner("UnityEngine.Font::HasCharacter(System.Int32)") else { return true };
    unsafe { std::mem::transmute::<P, unsafe extern "C" fn(P, i32) -> bool>(p)(f, c as i32) }
}

/// Чтобы движок не выгрузил наш шрифт при смене сцены.
fn stay(e: &Engine, o: P) {
    let mut hide = 61i32;
    e.set(o, "hideFlags", ptr(&mut hide));
}

fn system_font(e: &Engine) -> Option<P> {
    let mut size = 32i32;
    let name = e.a.string("Arial");
    let made = e.shared("UnityEngine", "Font", "CreateDynamicFontFromOSFont", &["System.String", "System.Int32"], &mut [name, ptr(&mut size)]).filter(|f| !f.is_null());
    let f = made.or_else(|| {
        let p = e.a.inner("UnityEngine.Font::Internal_CreateDynamicFont(UnityEngine.Font,System.String[],System.Int32)")?;
        let class = e.a.class("UnityEngine", "Font")?;
        unsafe {
            let f = (e.a.object_new)(class);
            let list = (e.a.array_new?)(e.class_of(name), 1);
            let at = e.a.at(list, 0, 8)?.cast::<P>();
            match e.a.gc_wbarrier_set_field {
                Some(set) => set(list, at, name),
                None => *at = name,
            }
            std::mem::transmute::<P, unsafe extern "C" fn(P, P, i32)>(p)(f, list, size);
            Some(f)
        }
    })?;
    e.alive(f)?;
    stay(e, f);
    Some(f)
}

/// Шрифт для TextMesh Pro из файла Windows: по имени старые версии его не читают.
fn tmp_font(e: &Engine) -> Option<P> {
    let dir = std::path::Path::new(&std::env::var_os("WINDIR")?).join("Fonts");
    let class = e.a.class("UnityEngine", "Font")?;
    let asset = e.a.class("TMPro", "TMP_FontAsset")?;
    for n in ["arial.ttf", "segoeui.ttf", "tahoma.ttf"] {
        let p = dir.join(n);
        if !p.is_file() {
            continue;
        }
        let path = e.a.string(&p.to_string_lossy());
        let f = unsafe { (e.a.object_new)(class) };
        if e.invoke(f, ".ctor", &["System.String"], &mut [path]).is_none() {
            let make = e.a.inner("UnityEngine.Font::Internal_CreateFontFromPath(UnityEngine.Font,System.String)")?;
            unsafe { std::mem::transmute::<P, unsafe extern "C" fn(P, P)>(make)(f, path) }
        }
        if e.alive(f).is_none() {
            continue;
        }
        stay(e, f);
        // Те же числа, что стоят в самом TextMesh Pro по умолчанию
        let (mut size, mut pad, mut mode, mut side, mut dynamic, mut many) = (90i32, 9i32, 4165i32, 1024i32, 1i32, 1u8);
        let made = if let Some(m) = e.a.method(asset, "CreateFontAsset", &["UnityEngine.Font"]) {
            e.a.call(m, null_mut(), &mut [f])
        } else {
            let m = e.a.method(asset, "CreateFontAsset", &["UnityEngine.Font", "System.Int32", "System.Int32", "*", "System.Int32", "System.Int32", "*", "System.Boolean"])?;
            let side = ptr(&mut side);
            e.a.call(m, null_mut(), &mut [f, ptr(&mut size), ptr(&mut pad), ptr(&mut mode), side, side, ptr(&mut dynamic), ptr(&mut many)])
        };
        if let Some(a) = made.filter(|a| e.alive(*a).is_some()) {
            stay(e, a);
            return Some(a);
        }
    }
    None
}

/// Добавить наш шрифт запасным к шрифту автора.
fn spare(e: &Engine, f: P, own: P) -> Option<()> {
    let class = e.class_of(f);
    let mut list = e.get(f, "fallbackFontAssetTable").filter(|l| !l.is_null()).or_else(|| e.inside(f, "m_FallbackFontAssetTable"));
    if list.is_none() {
        let field = e.a.field(class, "m_FallbackFontAssetTable")?;
        let new = unsafe { (e.a.object_new)((e.a.class_from_type)((e.a.field_get_type)(field))) };
        e.invoke(new, ".ctor", &[], &mut [])?;
        unsafe { (e.a.field_set_value)(f, field, new) };
        list = Some(new);
    }
    e.invoke(list?, "Add", &["*"], &mut [own]).map(|_| ())
}
