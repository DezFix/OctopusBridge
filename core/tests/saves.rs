//! Правка сохранений на выдуманных играх.

use ob_core::detect::{detect, Engine, Game};
use ob_core::saves::{self, Field};
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::Path;

fn put(root: &Path, name: &str, data: impl AsRef<[u8]>) {
    let p = root.join(name);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, data).unwrap();
}
fn game(root: &Path, engine: Engine) -> Game {
    Game { root: root.into(), start: root.join("Game.exe"), engine, name: "Quiet Town".into(), label: String::new() }
}
fn at<'a>(v: &'a [Field], id: &str) -> &'a Value {
    &v.iter().find(|f| f.id == id).unwrap_or_else(|| panic!("нет {id}")).value
}
fn set(g: &Game, slot: &str, id: &str, to: Value) -> Result<(), String> {
    let old = at(&saves::open(g, slot).unwrap(), id).clone();
    saves::set(g, slot, id, &old, &to)
}
/// Поменять всё сразу и вернуть исходный файл до байта.
fn round(g: &Game, slot: &str, list: &[(&str, Value)]) {
    let p = g.root.join(slot);
    let was = fs::read(&p).unwrap();
    for (id, v) in list {
        set(g, slot, id, v.clone()).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert_eq!(at(&saves::open(g, slot).unwrap(), id), v);
    }
    let v = saves::open(g, slot).unwrap();
    list.iter().for_each(|(id, x)| assert_eq!(at(&v, id), x));
    assert!(saves::list(g).iter().any(|s| s.id == slot && s.changed));
    // Чужой вид значения не проходит, файл при этом не меняется
    let now = fs::read(&p).unwrap();
    assert!(set(g, slot, "gold", json!("много")).is_err() && set(g, slot, "gold", json!(-5)).is_err() && set(g, slot, "gold", json!(true)).is_err());
    assert!(saves::set(g, slot, "gold", &json!(1), &json!(2)).is_err() && saves::set(g, slot, "нет/1", &json!(1), &json!(2)).is_err());
    assert_eq!(fs::read(&p).unwrap(), now);
    saves::restore(g, slot).unwrap();
    assert_eq!(fs::read(&p).unwrap(), was);
    assert!(!saves::list(g)[0].changed && saves::restore(g, slot).is_err());
}

#[test]
fn mz() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    put(r, "data/System.json", json!({"switches": ["", "Door open", ""], "variables": ["", "Days", "", "Mood"]}).to_string());
    put(r, "data/Items.json", json!([null, {"id": 1, "name": "Potion"}, {"id": 2, "name": "Key"}]).to_string());
    let z = |v: Value| {
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::fast());
        z.write_all(v.to_string().as_bytes()).unwrap();
        z.finish().unwrap().into_iter().map(char::from).collect::<String>()
    };
    let save = json!({
        "party": {"_gold": 50, "_items": {"1": 3}, "_weapons": {}, "@": "Game_Party"},
        "actors": {"_data": [null, {"_name": "Ann", "_hp": 10, "_mp": 0, "_tp": 0, "_classId": 2, "_exp": {"2": 7}, "_speed": 0.1}]},
        "variables": {"_data": [null, 4]}, "switches": {"_data": []}, "map": {"x": 1e-7, "big": 12345678901234567890u64}
    });
    put(r, "save/file1.rmmzsave", z(save));
    put(r, "save/global.rmmzsave", z(json!([])));
    put(r, "save/file2.rmmzsave", "зашифровано");
    let g = game(r, Engine::Rpgm);
    assert_eq!(saves::list(&g).len(), 2);
    assert!(saves::open(&g, "save/file2.rmmzsave").is_err() && saves::open(&g, "../x").is_err());
    let v = saves::open(&g, "save/file1.rmmzsave").unwrap();
    assert_eq!((at(&v, "item/1"), at(&v, "item/2"), at(&v, "flag/1")), (&json!(3), &json!(0), &json!(false)));
    round(&g, "save/file1.rmmzsave", &[("gold", json!(9999)), ("item/2", json!(1)), ("item/1", json!(0)), ("var/3", json!(8)), ("flag/1", json!(true)), ("actor/1/hp", json!(99)), ("actor/1/exp", json!(500))]);
    // Игра сохранилась поверх нашей правки: старое возвращать нельзя
    set(&g, "save/file1.rmmzsave", "gold", json!(1)).unwrap();
    put(r, "save/file1.rmmzsave", z(json!({"party": {"_gold": 2}})));
    assert!(saves::restore(&g, "save/file1.rmmzsave").is_err());
    assert_eq!(at(&saves::open(&g, "save/file1.rmmzsave").unwrap(), "gold"), &json!(2));
}

// ── Ruby ──

fn int(n: i64) -> Vec<u8> {
    [vec![b'i'], ob_core::marshal::int(n)].concat()
}
fn sym(s: &str) -> Vec<u8> {
    [vec![b':'], ob_core::marshal::int(s.len() as i64), s.as_bytes().to_vec()].concat()
}
fn obj(class: &str, vars: &[(&str, Vec<u8>)]) -> Vec<u8> {
    [vec![b'o'], sym(class), ob_core::marshal::int(vars.len() as i64), vars.iter().flat_map(|(k, v)| [sym(k), v.clone()].concat()).collect()].concat()
}
fn arr(v: &[Vec<u8>]) -> Vec<u8> {
    [vec![b'['], ob_core::marshal::int(v.len() as i64), v.concat()].concat()
}
fn hash(v: &[(i64, Vec<u8>)]) -> Vec<u8> {
    [vec![b'{'], ob_core::marshal::int(v.len() as i64), v.iter().flat_map(|(k, v)| [int(*k), v.clone()].concat()).collect()].concat()
}
fn text(s: &str) -> Vec<u8> {
    [vec![b'"'], ob_core::marshal::int(s.len() as i64), s.as_bytes().to_vec()].concat()
}

#[test]
fn ruby() {
    for (ext, one) in [("rxdata", false), ("rvdata2", true)] {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        let head = [4u8, 8];
        let named = |n: &str| obj("RPG::Item", &[("@name", text(n))]);
        put(r, &format!("Data/System.{ext}"), [&head[..], &obj("RPG::System", &[("@switches", arr(&[vec![b'0'], text("Door"), text("Bell"), text("Lamp")])), ("@variables", arr(&[vec![b'0'], text("Days"), text(""), text("Mood")]))])].concat());
        put(r, &format!("Data/Items.{ext}"), [&head[..], &arr(&[vec![b'0'], named("Potion"), named("Key")])].concat());
        put(r, &format!("Data/Scripts.{ext}"), [&head[..], &arr(&[])].concat());
        // Дробное число, ссылка на объект и чужой класс наш разбор не меняет, но пройти мимо обязан
        let float = [b'f', 8, b'1', b'.', b'5'].to_vec();
        let exp = if one { hash(&[(2, int(70))]) } else { int(70) };
        let hero = obj("Game_Actor", &[("@name", text("Ann")), ("@hp", int(300)), ("@class_id", int(2)), ("@exp", exp), ("@speed", float)]);
        let parts = [
            ("a", obj("Game_Switches", &[("@data", arr(&[vec![b'0'], vec![b'T']]))])),
            ("b", obj("Game_Variables", &[("@data", arr(&[vec![b'0'], int(5)]))])),
            ("c", obj("Game_Actors", &[("@data", arr(&[vec![b'0'], hero]))])),
            ("d", obj("Game_Party", &[("@gold", int(120)), ("@items", hash(&[(1, int(3))])), ("@weapons", hash(&[]))])),
            ("e", [&[b'u'][..], &sym("Table"), &[7, 1, 2]].concat()),
        ];
        let save = if one {
            let body: Vec<u8> = parts.iter().flat_map(|(k, v)| [sym(k), v.clone()].concat()).collect();
            [&head[..], &[b'{', 0], &head, &[b'{'], &ob_core::marshal::int(5), &body].concat()
        } else {
            parts.iter().flat_map(|(_, v)| [&head[..], v].concat()).collect()
        };
        let slot = format!("Save01.{ext}");
        put(r, &slot, save);
        let g = game(r, Engine::Rgss);
        let v = saves::open(&g, &slot).unwrap();
        assert_eq!((at(&v, "gold"), at(&v, "actor/1/exp"), at(&v, "item/2"), at(&v, "flag/1")), (&json!(120), &json!(70), &json!(0), &json!(true)));
        round(&g, &slot, &[("gold", json!(70000)), ("item/2", json!(9)), ("item/1", json!(0)), ("var/1", json!(-300)), ("var/3", json!(1)), ("flag/3", json!(true)), ("flag/1", json!(false)), ("actor/1/hp", json!(5)), ("actor/1/exp", json!(123456))]);
        assert!(set(&g, &slot, "gold", json!(5_000_000_000i64)).is_err());
    }
}

// ── RPG Maker 2000/2003 ──

fn num(v: usize) -> Vec<u8> {
    let mut out = vec![(v & 0x7f) as u8];
    let mut v = v >> 7;
    while v > 0 {
        out.insert(0, (v & 0x7f) as u8 | 0x80);
        v >>= 7;
    }
    out
}
fn raw(d: impl AsRef<[u8]>) -> Vec<u8> {
    [num(d.as_ref().len()), d.as_ref().to_vec()].concat()
}
fn part(id: usize, d: impl AsRef<[u8]>) -> Vec<u8> {
    [num(id), raw(d)].concat()
}
fn pack(parts: &[Vec<u8>]) -> Vec<u8> {
    [parts.concat(), vec![0]].concat()
}
fn rows(items: &[Vec<u8>]) -> Vec<u8> {
    [num(items.len()), items.iter().enumerate().flat_map(|(i, d)| [num(i + 1), d.clone()].concat()).collect()].concat()
}

#[test]
fn old() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    let named = |n: &str| pack(&[part(1, n)]);
    put(r, "RPG_RT.exe", "MZ");
    put(r, "RPG_RT.lmt", raw("LcfMapTree"));
    put(r, "RPG_RT.ldb", [raw("LcfDataBase"), part(0x0b, rows(&[named("Ann")])), part(0x0d, rows(&[named("Potion"), named("Key")])), part(0x17, rows(&[named("Door"), named("Bell")])), part(0x18, rows(&[named("Days"), named("Mood"), named("Rain")]))].concat());
    let save = [
        raw("LcfSaveData"),
        part(0x64, pack(&[part(0x0b, "Ann")])),
        part(0x65, pack(&[part(0x1f, num(1)), part(0x20, [1]), part(0x21, num(2)), part(0x22, [5, 0, 0, 0, 0xff, 0xff, 0xff, 0xff])])),
        part(0x6c, rows(&[pack(&[part(0x1f, num(3)), part(0x47, num(200))])])),
        part(0x6d, pack(&[part(0x0b, num(1)), part(0x0c, [1, 0]), part(0x0d, [4]), part(0x0e, [0]), part(0x15, num(300))])),
        part(0x6f, pack(&[])),
    ]
    .concat();
    put(r, "Save01.lsd", save);
    let g = detect(r).unwrap();
    assert_eq!(g.engine, Engine::Rm2k);
    let v = saves::open(&g, "Save01.lsd").unwrap();
    assert_eq!((at(&v, "var/2"), at(&v, "flag/1"), at(&v, "item/1"), at(&v, "actor/1/hp")), (&json!(-1), &json!(true), &json!(4), &json!(200)));
    round(&g, "Save01.lsd", &[("gold", json!(99999)), ("item/2", json!(7)), ("item/1", json!(0)), ("var/3", json!(-12)), ("flag/2", json!(true)), ("actor/1/hp", json!(999))]);
    assert!(set(&g, "Save01.lsd", "item/1", json!(500)).is_err());
}
