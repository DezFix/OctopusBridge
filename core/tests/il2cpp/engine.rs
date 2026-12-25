//! Выдуманный `GameAssembly.dll`: те же функции наружу, что у настоящего, а внутри
//! десяток простых классов. Настоящей игры для проверки нет, поэтому заглушка строгая:
//! чужой поток, лишний аргумент или запись не туда сразу попадают в `wrong.txt`.
#![allow(static_mut_refs, dangerous_implicit_autorefs, private_interfaces, clippy::missing_safety_doc)]

use std::ffi::{c_char, CStr, CString};
use std::ptr::null_mut;

type P = *mut u8;
type Call = fn(P, &[P]) -> P;

pub struct Type {
    kind: i32,
    name: CString,
    class: *mut Class,
}
pub struct Method {
    name: CString,
    args: Vec<*mut Type>,
    f: Call,
    fixed: bool,
}
pub struct Field {
    name: CString,
    t: *mut Type,
    flags: i32,
    at: usize,
}
pub struct Class {
    name: CString,
    space: CString,
    parent: *mut Class,
    image: *mut Image,
    t: *mut Type,
    item: *mut Class,
    methods: Vec<*mut Method>,
    fields: Vec<*mut Field>,
    statics: *mut [u64; 16],
}
pub struct Image {
    name: CString,
    classes: Vec<*mut Class>,
}
#[repr(C)]
struct Obj {
    class: *mut Class,
    lock: usize,
    data: [u64; 24],
}

struct World {
    main: std::thread::ThreadId,
    images: Vec<*mut Image>,
    types: Vec<*mut Type>,
    handles: Vec<P>,
    icalls: Vec<(&'static str, usize)>,
    live: Vec<P>,
    time: f32,
    scene: String,
    log: Vec<String>,
    bare: bool,
}
static mut W: Option<World> = None;

fn w() -> &'static mut World {
    unsafe { W.as_mut().unwrap() }
}
fn wrong(what: &str) {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().append(true).create(true).open("wrong.txt").unwrap();
    writeln!(f, "{what}").unwrap();
}
fn leak<T>(v: T) -> *mut T {
    Box::leak(Box::new(v))
}
fn c(s: &str) -> CString {
    CString::new(s).unwrap()
}
fn main_only() {
    if std::thread::current().id() != w().main {
        wrong("чужой поток");
    }
}

// ── Предметы ──

fn size(t: *mut Type) -> usize {
    match unsafe { (*t).kind } {
        2 | 4 | 5 => 1,
        6 | 7 => 2,
        8 | 9 | 12 | 17 => 4,
        _ => 8,
    }
}
fn make(class: *mut Class) -> P {
    leak(Obj { class, lock: 0, data: [0; 24] }).cast()
}
fn slot(o: P, name: &str) -> *mut u64 {
    unsafe {
        let mut k = (*o.cast::<Obj>()).class;
        while !k.is_null() {
            if let Some(f) = (*k).fields.iter().find(|f| (***f).name.to_str() == Ok(name)) {
                return o.add((**f).at).cast();
            }
            k = (*k).parent;
        }
    }
    panic!("нет поля {name}");
}
fn get(o: P, name: &str) -> u64 {
    unsafe { *slot(o, name) }
}
fn put(o: P, name: &str, v: u64) {
    unsafe { *slot(o, name) = v }
}
fn array(item: *mut Class, n: usize) -> P {
    let b: &mut [u64] = Box::leak(vec![0u64; 4 + n].into_boxed_slice());
    b[0] = array_of(item) as u64;
    b[3] = n as u64;
    b.as_mut_ptr().cast()
}
fn items(a: P) -> *mut u8 {
    unsafe { a.add(32) }
}
fn array_of(item: *mut Class) -> *mut Class {
    unsafe {
        let name = format!("{}[]", (*item).name.to_str().unwrap());
        if let Some(k) = (*(*item).image).classes.iter().find(|k| (***k).name.to_str() == Ok(&name)) {
            return *k;
        }
        let k = class((*(*item).image).name.to_str().unwrap(), "System", &name, null_mut(), 29);
        (*k).item = item;
        k
    }
}
fn string(s: &str) -> P {
    let v: Vec<u16> = s.encode_utf16().collect();
    let b: &mut [u64] = Box::leak(vec![0u64; 4 + v.len() / 4].into_boxed_slice());
    let p: P = b.as_mut_ptr().cast();
    unsafe {
        *p.cast::<*mut Class>() = find("System", "String");
        *p.add(16).cast::<i32>() = v.len() as i32;
        std::ptr::copy_nonoverlapping(v.as_ptr(), p.add(20).cast(), v.len());
    }
    p
}
fn read(p: P) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe {
        if (*p.cast::<Obj>()).class != find("System", "String") {
            wrong("это не строка");
            return String::new();
        }
        String::from_utf16(std::slice::from_raw_parts(p.add(20).cast::<u16>(), *p.add(16).cast::<i32>() as usize)).unwrap()
    }
}
fn boxed<T>(name: &str, v: T) -> P {
    let o = make(find("System", name));
    unsafe { *o.add(16).cast::<T>() = v };
    o
}
unsafe fn val<T: Copy>(p: P) -> T {
    *p.cast::<T>()
}

// ── Устройство классов ──

fn find(space: &str, name: &str) -> *mut Class {
    w().images.iter().flat_map(|i| unsafe { (**i).classes.iter() }).copied().find(|k| unsafe { (**k).name.to_str() == Ok(name) && (**k).space.to_str() == Ok(space) }).unwrap_or(null_mut())
}
fn ty(name: &str) -> *mut Type {
    w().types.iter().copied().find(|t| unsafe { (**t).name.to_str() == Ok(name) }).unwrap_or_else(|| panic!("нет типа {name}"))
}
fn class(image: &str, space: &str, name: &str, parent: *mut Class, kind: i32) -> *mut Class {
    let i = w().images.iter().copied().find(|i| unsafe { (**i).name.to_str() == Ok(image) }).unwrap_or_else(|| {
        let i = leak(Image { name: c(image), classes: vec![] });
        w().images.push(i);
        i
    });
    let full = if space.is_empty() { name.into() } else { format!("{space}.{name}") };
    let t = leak(Type { kind, name: c(&full), class: null_mut() });
    let k = leak(Class { name: c(name), space: c(space), parent, image: i, t, item: null_mut(), methods: vec![], fields: vec![], statics: leak([0; 16]) });
    unsafe {
        (*t).class = k;
        (*i).classes.push(k);
    }
    w().types.push(t);
    k
}
fn field(k: *mut Class, name: &str, t: &str, flags: i32) {
    unsafe {
        let (mut n, mut up) = (0, k);
        while !up.is_null() {
            n += (*up).fields.iter().filter(|f| (***f).flags & 0x10 == 0).count();
            up = (*up).parent;
        }
        let at = if flags & 0x10 != 0 { (*k).fields.len() * 8 } else { 16 + n * 8 };
        (*k).fields.push(leak(Field { name: c(name), t: ty(t), flags, at }));
    }
}
fn method(k: *mut Class, name: &str, args: &[&str], fixed: bool, f: Call) {
    unsafe { (*k).methods.push(leak(Method { name: c(name), args: args.iter().map(|a| ty(a)).collect(), f, fixed })) }
}
fn spawn(k: *mut Class) -> P {
    let o = make(k);
    put(o, "m_CachedPtr", o as u64 ^ 0x5000_0000_0000_0000);
    o
}
fn is(mut k: *mut Class, want: *mut Class) -> bool {
    while !k.is_null() && k != want {
        k = unsafe { (*k).parent };
    }
    !k.is_null()
}
fn alive_of(kind: P) -> P {
    let want = unsafe { *kind.add(16).cast::<*mut Class>() };
    let list: Vec<P> = w().live.iter().copied().filter(|o| is(unsafe { (*o.cast::<Obj>()).class }, want)).collect();
    let a = array(find("UnityEngine", "Object"), list.len());
    unsafe { std::ptr::copy_nonoverlapping(list.as_ptr(), items(a).cast(), list.len()) };
    a
}

extern "C" fn i_find(kind: P) -> P {
    main_only();
    alive_of(kind)
}
extern "C" fn i_time() -> f32 {
    w().time
}
extern "C" fn i_set_time(v: f32) {
    main_only();
    w().time = v
}
extern "C" fn i_name(id: i32) -> P {
    if id != 7 {
        wrong("не та сцена");
    }
    string(&w().scene)
}
extern "C" fn i_title(o: P) -> P {
    get(o, "title") as P
}
extern "C" fn i_background(on: bool) {
    w().log.push(format!("background {on}"));
}

macro_rules! prop {
    ($k:expr, $get:literal, $set:literal, $field:literal, $t:literal) => {
        method($k, $set, &[$t], false, |o, a| {
            put(o, $field, match $t {
                "System.Boolean" => unsafe { val::<u8>(a[0]) as u64 },
                "System.Single" | "System.Int32" => unsafe { val::<u32>(a[0]) as u64 },
                _ => a[0] as u64,
            });
            null_mut()
        });
        if !(w().bare && $t == "System.String") {
            method($k, $get, &[], false, |o, _| match $t {
                "System.Boolean" => boxed("Boolean", get(o, $field) as u8),
                "System.Single" | "System.Int32" => boxed("Int32", get(o, $field) as u32),
                _ => get(o, $field) as P,
            });
        }
    };
}

fn build(bare: bool) {
    unsafe { W = Some(World { main: std::thread::current().id(), images: vec![], types: vec![], handles: vec![null_mut()], icalls: vec![], live: vec![], time: 1., scene: "Town".into(), log: vec![], bare }) };
    let lib = "mscorlib.dll";
    let object = class(lib, "System", "Object", null_mut(), 28);
    for (n, k) in [("Boolean", 2), ("Char", 3), ("Int16", 6), ("Int32", 8), ("Int64", 10), ("Single", 12), ("Double", 13), ("String", 14), ("IntPtr", 24)] {
        class(lib, "System", n, object, k);
    }
    let kind = class(lib, "System", "Type", object, 18);
    field(kind, "_impl", "System.IntPtr", 1);
    for n in ["Int32", "String", "Object"] {
        array_of(find("System", n));
    }
    let list = |of: &str, array: &str| {
        let k = class(lib, "System.Collections.Generic", "List`1", object, 21);
        unsafe { (*(*k).t).name = c(&format!("List<{of}>")) };
        field(k, "_items", array, 1);
        field(k, "_size", "System.Int32", 1);
        method(k, ".ctor", &[], false, |_, _| null_mut());
        k
    };
    list("int", "System.Int32[]");

    let core = "UnityEngine.CoreModule.dll";
    let base = class(core, "UnityEngine", "Object", object, 18);
    field(base, "m_CachedPtr", "System.IntPtr", 1);
    field(base, "title", "System.String", 1);
    field(base, "hide", "System.Int32", 1);
    prop!(base, "get_name", "set_name", "title", "System.String");
    prop!(base, "get_hideFlags", "set_hideFlags", "hide", "System.Int32");
    let game = class(core, "UnityEngine", "GameObject", base, 18);
    method(game, "get_activeInHierarchy", &[], false, |_, _| boxed("Boolean", 1u8));
    let part = class(core, "UnityEngine", "Component", base, 18);
    field(part, "host", "UnityEngine.GameObject", 1);
    field(part, "label", "System.String", 1);
    method(part, "get_gameObject", &[], false, |o, _| get(o, "host") as P);
    method(part, "get_tag", &[], false, |o, _| get(o, "label") as P);
    let script = class(core, "UnityEngine", "MonoBehaviour", part, 18);
    let time = class(core, "UnityEngine", "Time", object, 18);
    let app = class(core, "UnityEngine", "Application", object, 18);
    let space = "UnityEngine.SceneManagement";
    let scene = class(core, space, "Scene", object, 17);
    field(scene, "m_Handle", "System.Int32", 1);
    let scenes = class(core, space, "SceneManager", object, 18);
    let paths = class(core, space, "SceneUtility", object, 18);
    method(scenes, "GetActiveScene", &[], true, |_, _| {
        let o = make(find("UnityEngine.SceneManagement", "Scene"));
        put(o, "m_Handle", 7);
        o
    });
    method(scenes, "LoadScene", &["System.String"], true, |_, a| {
        w().scene = read(a[0]);
        null_mut()
    });
    if bare {
        // Автор вырезал всё лишнее: остались только встроенные функции
        w().icalls = vec![
            ("UnityEngine.ResourcesAPIInternal::FindObjectsOfTypeAll", i_find as *const () as usize),
            ("UnityEngine.Object::GetName", i_title as *const () as usize),
            ("UnityEngine.Time::get_timeScale", i_time as *const () as usize),
            ("UnityEngine.Time::set_timeScale", i_set_time as *const () as usize),
            ("UnityEngine.SceneManagement.Scene::GetNameInternal", i_name as *const () as usize),
            ("UnityEngine.Application::set_runInBackground", i_background as *const () as usize),
        ];
    } else {
        method(base, "FindObjectsOfType", &["System.Type"], true, |_, a| alive_of(a[0]));
        method(time, "get_timeScale", &[], true, |_, _| boxed("Single", w().time));
        method(time, "set_timeScale", &["System.Single"], true, |_, a| {
            w().time = unsafe { val(a[0]) };
            null_mut()
        });
        method(app, "set_runInBackground", &["System.Boolean"], true, |_, a| {
            i_background(unsafe { val::<u8>(a[0]) } == 1);
            null_mut()
        });
        method(scene, "GetNameInternal", &["System.Int32"], true, |_, a| i_name(unsafe { val(a[0]) }));
        method(scenes, "get_sceneCountInBuildSettings", &[], true, |_, _| boxed("Int32", 2i32));
        method(paths, "GetScenePathByBuildIndex", &["System.Int32"], true, |_, a| string(["Assets/Scenes/Town.unity", "Assets/Forest.unity"][unsafe { val::<i32>(a[0]) } as usize]));
    }
    let font = class("UnityEngine.TextRenderingModule.dll", "UnityEngine", "Font", base, 18);
    method(font, "HasCharacter", &["System.Char"], false, |_, a| boxed("Boolean", (unsafe { val::<u16>(a[0]) } < 128) as u8));
    method(font, "CreateDynamicFontFromOSFont", &["System.String", "System.Int32"], true, |_, a| {
        let f = spawn(find("UnityEngine", "Font"));
        put(f, "title", a[0] as u64);
        f
    });
    method(font, ".ctor", &["System.String"], false, |o, a| {
        put(o, "m_CachedPtr", o as u64);
        put(o, "title", a[0] as u64);
        null_mut()
    });

    let label = class("UnityEngine.UI.dll", "UnityEngine.UI", "Text", script, 18);
    for (n, t) in [("m_Text", "System.String"), ("face", "UnityEngine.Font"), ("size", "System.Int32"), ("fit", "System.Boolean"), ("max", "System.Int32"), ("min", "System.Int32")] {
        field(label, n, t, 1);
    }
    prop!(label, "get_text", "set_text", "m_Text", "System.String");
    prop!(label, "get_font", "set_font", "face", "UnityEngine.Font");
    prop!(label, "get_fontSize", "set_fontSize", "size", "System.Int32");
    prop!(label, "get_resizeTextForBestFit", "set_resizeTextForBestFit", "fit", "System.Boolean");
    prop!(label, "get_resizeTextMaxSize", "set_resizeTextMaxSize", "max", "System.Int32");
    prop!(label, "get_resizeTextMinSize", "set_resizeTextMinSize", "min", "System.Int32");

    let tmp = "Unity.TextMeshPro.dll";
    let asset = class(tmp, "TMPro", "TMP_FontAsset", base, 18);
    array_of(asset);
    let spare = list("font", "System.TMP_FontAsset[]");
    method(spare, "Add", &["TMPro.TMP_FontAsset"], false, |o, a| {
        w().log.push(format!("spare {}", read(get(a[0], "title") as P).ends_with("arial.ttf")));
        put(o, "_size", get(o, "_size") + 1);
        null_mut()
    });
    field(asset, "m_FallbackFontAssetTable", "List<font>", 1);
    prop!(asset, "get_fallbackFontAssetTable", "set_fallbackFontAssetTable", "m_FallbackFontAssetTable", "List<font>");
    method(asset, "HasCharacters", &["System.String"], false, |_, a| boxed("Boolean", read(a[0]).is_ascii() as u8));
    method(asset, "CreateFontAsset", &["UnityEngine.Font"], true, |_, a| {
        let f = spawn(find("TMPro", "TMP_FontAsset"));
        put(f, "title", get(a[0], "title"));
        f
    });
    let text = class(tmp, "TMPro", "TMP_Text", script, 18);
    field(text, "m_text", "System.String", 1);
    field(text, "face", "TMPro.TMP_FontAsset", 1);
    prop!(text, "get_text", "set_text", "m_text", "System.String");
    prop!(text, "get_font", "set_font", "face", "TMPro.TMP_FontAsset");
    class(tmp, "TMPro", "TextMeshProUGUI", text, 18);

    // ── Код самой игры ──
    let own = "Assembly-CSharp.dll";
    let stats = class(own, "", "Stats", object, 18);
    field(stats, "<Power>k__BackingField", "System.Int64", 1);
    let hero = class(own, "", "Hero", script, 18);
    for (n, t) in [("gold", "System.Int32"), ("hp", "System.Single"), ("alive", "System.Boolean"), ("nick", "System.String"), ("bag", "List<int>"), ("slots", "System.Int32[]"), ("stats", "Stats"), ("tiny", "System.Int16")] {
        field(hero, n, t, 1);
    }
    let state = class(own, "", "GameState", object, 18);
    field(state, "score", "System.Double", 0x16);
    field(state, "MAX", "System.Int32", 0x56);
    field(state, "player", "Hero", 0x16);
    let cold = class(own, "", "NeverUsed", object, 18);
    field(cold, "secret", "System.Int32", 0x16);
    unsafe { (*cold).statics = null_mut() };

    let host = spawn(game);
    let add = |k: *mut Class, name: &str| {
        let o = spawn(k);
        put(o, "host", host as u64);
        put(o, "title", string(name) as u64);
        w().live.push(o);
        o
    };
    let t = add(label, "Button");
    put(t, "m_Text", string("  Start the game ") as u64);
    put(t, "face", spawn(font) as u64);
    put(t, "size", 20);
    let t = add(find("TMPro", "TextMeshProUGUI"), "Day");
    put(t, "m_text", string("Day 5") as u64);
    put(t, "face", spawn(asset) as u64);
    let t = add(find("TMPro", "TextMeshProUGUI"), "Fresh");
    put(t, "m_text", string("Unknown line 12") as u64);
    add(label, "Typing");
    let h = add(hero, "Bob");
    put(h, "gold", 100);
    put(h, "hp", 7.5f32.to_bits() as u64);
    put(h, "alive", 1);
    put(h, "nick", string("Neo") as u64);
    put(h, "tiny", 0xABCD_0000_0005);
    let bag = make(ty_class("List<int>"));
    let room = array(find("System", "Int32"), 4);
    unsafe { items(room).cast::<[i32; 4]>().write([11, 22, 33, 44]) };
    put(bag, "_items", room as u64);
    put(bag, "_size", 2);
    put(h, "bag", bag as u64);
    let slots = array(find("System", "Int32"), 3);
    unsafe { items(slots).cast::<[i32; 3]>().write([1, 2, 3]) };
    put(h, "slots", slots as u64);
    let s = make(stats);
    put(s, "<Power>k__BackingField", 9_000_000_000);
    put(h, "stats", s as u64);
    unsafe {
        (*(*state).statics)[0] = 1.5f64.to_bits();
        (*(*state).statics)[2] = h as u64;
    }
}
fn ty_class(n: &str) -> *mut Class {
    unsafe { (*ty(n)).class }
}

// ── Управление из выдуманной игры ──

#[no_mangle]
pub extern "C" fn game_start(bare: bool) {
    build(bare)
}

/// Один кадр: игра печатает реплику по букве и пишет, что сейчас на экране.
#[no_mangle]
pub extern "C" fn game_frame(n: u32) {
    let of = |name: &str| w().live.iter().copied().find(|o| read(get(*o, "title") as P) == name).unwrap();
    let line = "Hello there, traveler";
    let typing = of("Typing");
    // Реплика появляется, только когда плагин уже работает
    let typed = (n.saturating_sub(60) / 6) as usize;
    if n % 6 == 0 && (1..=line.len()).contains(&typed) {
        put(typing, "m_Text", string(&line[..typed]) as u64);
    }
    let hero = of("Bob");
    let now = read(get(typing, "m_Text") as P);
    if typed <= line.len() && w().log.last() != Some(&now) {
        w().log.push(now);
    }
    let int = |p: P, i: usize| unsafe { *items(p).cast::<i32>().add(i) };
    let bag = get(get(hero, "bag") as P, "_items") as P;
    let button = of("Button");
    let day = of("Day");
    let state = unsafe { &*(*find("", "GameState")).statics };
    let mut out = vec![
        ("button", read(get(button, "m_Text") as P)),
        ("button font", read(get(get(button, "face") as P, "title") as P)),
        ("button fit", format!("{} {} {}", get(button, "fit"), get(button, "max"), get(button, "min"))),
        ("day", read(get(day, "m_text") as P)),
        ("fresh", read(get(of("Fresh"), "m_text") as P)),
        ("typing", read(get(typing, "m_Text") as P)),
        ("gold", get(hero, "gold").to_string()),
        ("hp", f32::from_bits(get(hero, "hp") as u32).to_string()),
        ("alive", (get(hero, "alive") as u8).to_string()),
        ("nick", read(get(hero, "nick") as P)),
        ("tiny", format!("{:x}", get(hero, "tiny"))),
        ("bag", format!("{} {} {}", int(bag, 0), int(bag, 1), int(bag, 2))),
        ("power", get(get(hero, "stats") as P, "<Power>k__BackingField").to_string()),
        ("score", f64::from_bits(state[0]).to_string()),
        ("time", w().time.to_string()),
        ("scene", w().scene.clone()),
        ("handles", w().handles.iter().filter(|h| !h.is_null()).count().to_string()),
    ];
    out.extend(w().log.iter().map(|l| ("log", l.clone())));
    let t: String = out.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
    std::fs::write("screen.tmp", t).and_then(|_| std::fs::rename("screen.tmp", "screen.txt")).ok();
}

// ── Функции наружу ──

macro_rules! out {
    ($($n:ident($($a:ident: $t:ty),*) $(-> $r:ty)? $b:block)*) => { $(
        #[no_mangle]
        pub unsafe extern "C" fn $n($($a: $t),*) $(-> $r)? {
            main_only();
            $b
        }
    )* };
}

/// Единственное, что плагин спрашивает из своего потока.
#[no_mangle]
pub extern "C" fn il2cpp_get_corlib() -> P {
    unsafe { W.as_ref().map_or(null_mut(), |w| w.images[0].cast()) }
}

unsafe fn next<T>(list: &[*mut T], it: *mut usize) -> *mut T {
    let r = list.get(*it).copied().unwrap_or(null_mut());
    *it += 1;
    r
}

out! {
    il2cpp_domain_get() -> P { 8 as P }
    il2cpp_domain_get_assemblies(_d: P, n: *mut usize) -> *const *mut Image { *n = w().images.len(); w().images.as_ptr() }
    il2cpp_assembly_get_image(a: P) -> P { a }
    il2cpp_image_get_name(i: *mut Image) -> *const c_char { (*i).name.as_ptr() }
    il2cpp_image_get_class_count(i: *mut Image) -> usize { (*i).classes.len() }
    il2cpp_image_get_class(i: *mut Image, n: usize) -> *mut Class { (*i).classes[n] }
    il2cpp_class_from_name(i: *mut Image, s: *const c_char, n: *const c_char) -> *mut Class {
        (*i).classes.iter().copied().find(|k| (**k).name.as_c_str() == CStr::from_ptr(n) && (**k).space.as_c_str() == CStr::from_ptr(s)).unwrap_or(null_mut())
    }
    il2cpp_class_get_name(k: *mut Class) -> *const c_char { (*k).name.as_ptr() }
    il2cpp_class_get_parent(k: *mut Class) -> *mut Class { (*k).parent }
    il2cpp_class_get_image(k: *mut Class) -> *mut Image { (*k).image }
    il2cpp_class_get_type(k: *mut Class) -> *mut Type { (*k).t }
    il2cpp_class_get_element_class(k: *mut Class) -> *mut Class { if (*k).item.is_null() { k } else { (*k).item } }
    il2cpp_class_get_static_field_data(k: *mut Class) -> P { (*k).statics.cast() }
    il2cpp_class_get_methods(k: *mut Class, it: *mut usize) -> *mut Method { next(&(*k).methods, it) }
    il2cpp_class_get_fields(k: *mut Class, it: *mut usize) -> *mut Field { next(&(*k).fields, it) }
    il2cpp_class_from_type(t: *mut Type) -> *mut Class { (*t).class }
    il2cpp_class_is_valuetype(k: *mut Class) -> bool { matches!((*(*k).t).kind, 2..=13 | 17 | 24) }
    il2cpp_class_is_generic(_k: *mut Class) -> bool { false }
    il2cpp_class_is_enum(_k: *mut Class) -> bool { false }
    il2cpp_method_get_name(m: *mut Method) -> *const c_char { (*m).name.as_ptr() }
    il2cpp_method_get_param_count(m: *mut Method) -> u32 { (*m).args.len() as u32 }
    il2cpp_method_get_param(m: *mut Method, i: u32) -> *mut Type { (*m).args[i as usize] }
    il2cpp_method_is_generic(_m: *mut Method) -> bool { false }
    il2cpp_field_get_name(f: *mut Field) -> *const c_char { (*f).name.as_ptr() }
    il2cpp_field_get_flags(f: *mut Field) -> i32 { (*f).flags }
    il2cpp_field_get_offset(f: *mut Field) -> usize { (*f).at }
    il2cpp_field_get_type(f: *mut Field) -> *mut Type { (*f).t }
    il2cpp_field_get_value(o: P, f: *mut Field, v: P) { std::ptr::copy_nonoverlapping(o.add((*f).at), v, size((*f).t)) }
    il2cpp_field_set_value(o: P, f: *mut Field, v: P) {
        // Как в настоящем: предмет передают сам, а число по адресу
        if size((*f).t) == 8 && matches!((*(*f).t).kind, 14 | 18 | 21 | 29) { *o.add((*f).at).cast::<P>() = v } else { std::ptr::copy_nonoverlapping(v, o.add((*f).at), size((*f).t)) }
    }
    il2cpp_field_static_get_value(f: *mut Field, v: P) { std::ptr::copy_nonoverlapping(place(f), v, size((*f).t)) }
    il2cpp_field_static_set_value(f: *mut Field, v: P) { std::ptr::copy_nonoverlapping(v, place(f), size((*f).t)) }
    il2cpp_type_get_object(t: *mut Type) -> P {
        let o = make(find("System", "Type"));
        *o.add(16).cast() = (*t).class;
        o
    }
    il2cpp_type_get_type(t: *mut Type) -> i32 { (*t).kind }
    il2cpp_type_get_name(t: *mut Type) -> *mut c_char { (*t).name.clone().into_raw() }
    il2cpp_free(p: P) { drop(CString::from_raw(p.cast())) }
    il2cpp_object_get_class(o: *mut Obj) -> *mut Class { (*o).class }
    il2cpp_object_unbox(o: P) -> P { o.add(16) }
    il2cpp_object_new(k: *mut Class) -> P { make(k) }
    il2cpp_runtime_invoke(m: *mut Method, o: P, args: *const P, bad: *mut P) -> P {
        *bad = null_mut();
        if o.is_null() != (*m).fixed {
            wrong(&format!("вызов не того вида: {:?}", (*m).name));
        }
        ((*m).f)(o, std::slice::from_raw_parts(args, (*m).args.len()))
    }
    il2cpp_string_length(s: P) -> i32 { *s.add(16).cast() }
    il2cpp_string_chars(s: P) -> *const u16 { s.add(20).cast() }
    il2cpp_string_new_utf16(s: *const u16, n: i32) -> P { string(&String::from_utf16(std::slice::from_raw_parts(s, n as usize)).unwrap()) }
    il2cpp_array_length(a: P) -> u32 { *a.add(24).cast() }
    il2cpp_thread_current() -> P { if std::thread::current().id() == w().main { 8 as P } else { null_mut() } }
    il2cpp_gchandle_new(o: P, _pinned: bool) -> u32 { w().handles.push(o); w().handles.len() as u32 - 1 }
    il2cpp_gchandle_get_target(h: u32) -> P { w().handles[h as usize] }
    il2cpp_gchandle_free(h: u32) { w().handles[h as usize] = null_mut() }
    il2cpp_resolve_icall(n: *const c_char) -> usize {
        let n = CStr::from_ptr(n).to_str().unwrap().split('(').next().unwrap();
        w().icalls.iter().find(|x| x.0 == n).map_or(0, |x| x.1)
    }
}

unsafe fn place(f: *mut Field) -> P {
    let k = w().images.iter().flat_map(|i| (**i).classes.iter()).copied().find(|k| (**k).fields.contains(&f)).unwrap();
    (*k).statics.cast::<u8>().add((*f).at)
}
