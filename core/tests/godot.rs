//! Godot без самого движка: архивы и ресурсы собираем здесь же.

use ob_core::assets::Assets;
use ob_core::detect::{detect, Engine};
use ob_core::pck::Pck;
use ob_core::{extract, files, godot, gres, langs, mask};
use std::fs;
use std::path::Path;

fn p32(v: &mut Vec<u8>, n: u32) {
    v.extend(n.to_le_bytes());
}

fn p64(v: &mut Vec<u8>, n: u64) {
    v.extend(n.to_le_bytes());
}

/// Строка с нулём на конце, как её пишет Godot.
fn ps(v: &mut Vec<u8>, s: &str) {
    p32(v, s.len() as u32 + 1);
    v.extend(s.bytes());
    v.push(0);
}

/// Архив нужной версии. `start`: сколько байт будет перед ним.
fn pack(format: u32, list: &[(&str, Vec<u8>)], start: u64) -> Vec<u8> {
    let major = if format == 1 { 3 } else { 4 };
    let mut v = b"GDPC".to_vec();
    for n in [format, major, 2, 1] {
        p32(&mut v, n);
    }
    let dir: usize = 4 + list.iter().map(|(n, _)| 4 + n.len().next_multiple_of(4) + 32 + if format > 1 { 4 } else { 0 }).sum::<usize>();
    let head = 20 + 64 + if format > 1 { 12 } else { 0 };
    let body = (head + dir) as u64;
    if format > 1 {
        p32(&mut v, 2);
        p64(&mut v, if format == 2 { body } else { head as u64 });
    }
    let all: usize = list.iter().map(|(_, d)| d.len()).sum();
    if format > 2 {
        // В новых версиях список лежит в конце, после самих файлов
        p64(&mut v, (head + all) as u64);
        v.extend([0; 56]);
        list.iter().for_each(|(_, d)| v.extend(d));
    } else {
        v.extend([0; 64]);
    }
    p32(&mut v, list.len() as u32);
    let mut at = 0;
    for (n, d) in list {
        let full = n.len().next_multiple_of(4);
        p32(&mut v, full as u32);
        v.extend(n.bytes().chain(std::iter::repeat(0)).take(full));
        p64(&mut v, if format == 1 { start + body + at } else { at });
        p64(&mut v, d.len() as u64);
        v.extend([0; 16]);
        if format > 1 {
            p32(&mut v, 0);
        }
        at += d.len() as u64;
    }
    if format <= 2 {
        list.iter().for_each(|(_, d)| v.extend(d));
    }
    v
}

enum V<'a> {
    S(&'a str),
    I(i32),
    B(Vec<u8>),
    N(Vec<i32>),
    L(Vec<V<'a>>),
    D(Vec<(&'a str, V<'a>)>),
    Strs(Vec<&'a str>),
}

fn var(v: &mut Vec<u8>, x: &V) {
    match x {
        V::S(s) => {
            p32(v, 5);
            ps(v, s);
        }
        V::I(n) => {
            p32(v, 3);
            p32(v, *n as u32);
        }
        V::B(b) => {
            p32(v, 31);
            p32(v, b.len() as u32);
            v.extend(b);
            v.extend(vec![0; (4 - b.len() % 4) % 4]);
        }
        V::N(l) => {
            p32(v, 32);
            p32(v, l.len() as u32);
            l.iter().for_each(|n| p32(v, *n as u32));
        }
        V::L(l) => {
            p32(v, 30);
            p32(v, l.len() as u32);
            l.iter().for_each(|x| var(v, x));
        }
        V::D(l) => {
            p32(v, 26);
            p32(v, l.len() as u32);
            l.iter().for_each(|(k, x)| {
                var(v, &V::S(k));
                var(v, x);
            });
        }
        V::Strs(l) => {
            p32(v, 34);
            p32(v, l.len() as u32);
            l.iter().for_each(|s| ps(v, s));
        }
    }
}

fn resource(kind: &str, props: &[(&str, V)], squeeze: bool) -> Vec<u8> {
    let mut v = vec![];
    if !squeeze {
        v.extend(b"RSRC");
    }
    for n in [0, 0, 4, 2, 5] {
        p32(&mut v, n);
    }
    ps(&mut v, kind);
    p64(&mut v, 0);
    p32(&mut v, 0);
    p64(&mut v, 0);
    v.extend([0; 44]);
    p32(&mut v, props.len() as u32);
    props.iter().for_each(|(k, _)| ps(&mut v, k));
    p32(&mut v, 0);
    p32(&mut v, 1);
    ps(&mut v, "local://0");
    let at = v.len() as u64 + 8;
    p64(&mut v, at);
    ps(&mut v, kind);
    p32(&mut v, props.len() as u32);
    for (i, (_, x)) in props.iter().enumerate() {
        p32(&mut v, i as u32);
        var(&mut v, x);
    }
    v.extend(b"RSRC");
    if !squeeze {
        return v;
    }
    let block = 64;
    let mut parts: Vec<Vec<u8>> = v.chunks(block).map(|c| zstd::encode_all(c, 3).unwrap()).collect();
    if v.len().is_multiple_of(block) {
        parts.push(vec![]);
    }
    let mut out = b"RSCC".to_vec();
    for n in [2, block as u32, v.len() as u32] {
        p32(&mut out, n);
    }
    parts.iter().for_each(|p| p32(&mut out, p.len() as u32));
    parts.iter().for_each(|p| out.extend(p));
    out
}

fn town(squeeze: bool) -> Vec<u8> {
    let names = V::Strs(vec!["Town", "Node2D", "text", "Hello", "Label", "node_name", "phrase"]);
    let vals = V::L(vec![V::S("Welcome to town"), V::S("inner_key"), V::S("The old gate is shut."), V::S("Start")]);
    // Узел без свойств, надпись с двумя свойствами и кнопка с одним
    let nodes = V::N(vec![-1, -1, 1, 0, -1, 0, 0, 0, 0, 4, 3, -1, 3, 2, 0, 5, 1, 6, 2, 1, 0, 0, 0, 4, 3, -1, 1, 2, 3, 0]);
    resource("PackedScene", &[("_bundled", V::D(vec![("names", names), ("variants", vals), ("node_count", V::I(3)), ("nodes", nodes)]))], squeeze)
}

/// Файл перевода с одной ячейкой на строку, как его раскладывает движок.
fn words(locale: &str, list: &[&str]) -> Vec<u8> {
    let (mut hash, mut table, mut text) = (vec![-1], vec![], vec![]);
    for (i, s) in list.iter().enumerate() {
        hash.push(table.len() as i32);
        // Первая строка сжата: 1 это «the», 254 отдельный байт
        let d = if i == 0 { vec![1, 0, 254, b'k', 254, b'e', 254, b'y', 254, 0] } else { [s.as_bytes(), &[0]].concat() };
        table.extend([1, 7, 99, text.len() as i32, d.len() as i32, if i == 0 { 8 } else { d.len() as i32 }]);
        text.extend(d);
    }
    let mut p = vec![("hash_table", V::N(hash)), ("bucket_table", V::N(table)), ("strings", V::B(text))];
    if locale != "en" {
        p.push(("locale", V::S(locale)));
    }
    resource("OptimizedTranslation", &p, false)
}

fn encoded(v: &mut Vec<u8>, s: &str) {
    p32(v, 4);
    p32(v, s.len() as u32);
    v.extend(s.bytes());
    v.extend(vec![0; (4 - s.len() % 4) % 4]);
}

fn gdc(new: bool) -> Vec<u8> {
    let mut c = vec![];
    // Имена, значения, строки кода, знаки
    for n in [1, 4, 1, 4] {
        p32(&mut c, n);
    }
    p32(&mut c, 4);
    for ch in "text".chars() {
        let word = (ch as u32).to_le_bytes();
        c.extend(word[..if new { 4 } else { 1 }].iter().map(|b| b ^ 0xb6));
    }
    encoded(&mut c, "You found a rusty key");
    encoded(&mut c, "door_open");
    encoded(&mut c, "unlock");
    encoded(&mut c, "Backpack");
    c.extend(vec![0; if new { 16 } else { 8 }]);
    // text = "unlock", дальше просто "Backpack"
    let (name, value) = if new { (2u32, 3u32) } else { (1, 2) };
    for t in [name | 0x80, 20, value | 0x80 | 2 << 8, value | 0x80 | 3 << 8] {
        if t & 0x80 != 0 { p32(&mut c, t) } else { c.push(t as u8) }
        if new { p32(&mut c, 1) }
    }
    let mut v = b"GDSC".to_vec();
    p32(&mut v, if new { 101 } else { 13 });
    if new {
        p32(&mut v, c.len() as u32);
        v.extend(zstd::encode_all(&c[..], 3).unwrap());
    } else {
        v.extend(c);
    }
    v
}

fn settings(list: &[(&str, Option<&str>)]) -> Vec<u8> {
    let mut v = b"ECFG".to_vec();
    p32(&mut v, list.len() as u32);
    for (k, x) in list {
        ps(&mut v, k);
        let mut d = vec![];
        match x {
            Some(s) => encoded(&mut d, s),
            None => [1, 1].iter().for_each(|n| p32(&mut d, *n)),
        }
        p32(&mut v, d.len() as u32);
        v.extend(d);
    }
    v
}

fn list() -> Vec<(&'static str, Vec<u8>)> {
    let remap = |p: &str| format!("[remap]\n\npath=\"res://{p}\"\n").into_bytes();
    let png = b"\x89PNG\r\n\x1a\nxxxxIEND1234".to_vec();
    let mut ctex = b"GST2".to_vec();
    ctex.extend([0; 52]);
    ctex.extend(&png);
    ctex.extend([7; 9]);
    vec![
        ("res://project.binary", settings(&[("application/config/name", Some("Quiet Harbor")), ("internationalization/locale/fallback", Some("en"))])),
        ("res://town.tscn.remap", remap(".godot/exported/1/export-ab-town.scn")),
        ("res://.godot/exported/1/export-ab-town.scn", town(true)),
        ("res://ui/menu.tscn", b"[gd_scene format=2]\n\n[node name=\"New Game\" type=\"Button\"]\ntext = \"Begin the\\njourney\"\ngroup = \"main menu keys\"\n[node name=\"L\" type=\"Label\" parent=\".\"]\n\"data\" = {\n\"title\": \"Harbor\",\n\"id\": \"harbor_1\"\n}\n".to_vec()),
        ("res://hero.gd", b"# This Comment is not text\nvar a = \"Your boat is ready\"\nfunc f():\n\tprint(\"Debug Line Here\")\n\tget_node(\"Main Menu/Start\")\n\tsay(\"\"\"Good Morning,\nCaptain\"\"\")\n\tx = $\"My Node\"\n".to_vec()),
        ("res://quest.gdc", gdc(true)),
        ("res://old.gdc", gdc(false)),
        ("res://talk.json", br#"{"lines":[{"speaker":"Ann","text":"Where to?","id":"go_1"}],"ink":["^See you","\n"]}"#.to_vec()),
        ("res://night.txt", b"Ann: The storm is coming\n- Run away => end\n~ start\nif has_key\n".to_vec()),
        ("res://hero.png.import", remap(".godot/imported/hero.png-1.ctex")),
        ("res://.godot/imported/hero.png-1.ctex", ctex),
        ("res://ding.wav.import", remap(".godot/imported/ding.wav-1.sample")),
        ("res://.godot/imported/ding.wav-1.sample", resource("AudioStreamWAV", &[("data", V::B(vec![0, 127, 128])), ("mix_rate", V::I(8000))], false)),
        ("res://.godot/imported/text.en.translation", words("en", &["the key", "Leave the harbor"])),
        ("res://.godot/imported/text.de.translation", words("de", &["the key", "Hafen verlassen"])),
    ]
}

fn game(root: &Path, format: u32) {
    fs::write(root.join("Harbor.exe"), b"MZ").unwrap();
    fs::write(root.join("Harbor.console.exe"), b"MZ").unwrap();
    fs::write(root.join("Harbor.pck"), pack(format, &list(), 0)).unwrap();
}

#[test]
fn finds_text() {
    for format in [1, 2, 3] {
        let d = tempfile::tempdir().unwrap();
        game(d.path(), format);
        let g = detect(d.path()).unwrap();
        assert_eq!((g.engine, g.name.as_str(), g.start.file_name().unwrap().to_str()), (Engine::Godot, "Quiet Harbor", Some("Harbor.exe")));
        assert_eq!(g.label, if format == 1 { "Godot 3.2" } else { "Godot 4.2" });
        let l = langs(&g);
        assert_eq!(l.iter().map(|o| (o.code.as_str(), o.now)).collect::<Vec<_>>(), [("de", false), ("en", true)]);
        let found = extract(&g, Some("en")).unwrap();
        let has = |s: &str| found.iter().any(|f| f.src == s && !f.skip);
        for s in ["the key", "Leave the harbor", "Welcome to town", "The old gate is shut.", "Start", "Begin the\njourney", "Harbor", "Your boat is ready", "Good Morning,\nCaptain", "You found a rusty key", "Ann", "Where to?", "See you", "The storm is coming", "Run away", "unlock"] {
            assert!(has(s), "не найдено: {s:?}, версия архива {format}: {found:?}");
        }
        for s in ["inner_key", "Hafen verlassen", "New Game", "main menu keys", "harbor_1", "This Comment is not text", "Debug Line Here", "Main Menu/Start", "My Node", "door_open", "go_1"] {
            assert!(!has(s), "лишнее: {s:?}");
        }
        // Слово из кода ждёт, пока его покажет игра
        assert!(found.iter().any(|f| f.src == "Backpack" && f.skip));
        assert_eq!(found.iter().find(|f| f.src == "Start").unwrap().place, "town.tscn");
    }
}

#[test]
fn pack_inside_exe() {
    for (format, ours) in [(1, true), (1, false), (2, true), (3, true)] {
        let d = tempfile::tempdir().unwrap();
        let mut exe = vec![7u8; 1000];
        exe[..2].copy_from_slice(b"MZ");
        exe[0x3c..0x40].copy_from_slice(&900u32.to_le_bytes());
        // Godot 3 считает места файлов от начала exe, некоторые сборки от начала архива
        let p = pack(format, &list(), if ours { 1000 } else { 0 });
        exe.extend(&p);
        p64(&mut exe, p.len() as u64);
        exe.extend(b"GDPC");
        fs::write(d.path().join("One.exe"), &exe).unwrap();
        let g = detect(d.path()).unwrap();
        assert_eq!(g.name, "Quiet Harbor");
        assert!(extract(&g, None).unwrap().iter().any(|f| f.src == "Your boat is ready"));
    }
}

#[test]
fn honest_refusals() {
    let d = tempfile::tempdir().unwrap();
    game(d.path(), 2);
    fs::write(d.path().join("Harbor.pck"), pack(2, &[("project.binary", settings(&[("application/config/disable_project_settings_override", None)]))], 0)).unwrap();
    assert!(detect(d.path()).unwrap_err().contains("Автор запретил"));
    // Список файлов зашифрован: играть и переводить по ходу игры всё равно можно
    let mut p = pack(2, &list(), 0);
    p[20] |= 1;
    fs::write(d.path().join("Harbor.pck"), p).unwrap();
    let g = detect(d.path()).unwrap();
    assert!(g.label.contains("зашифрован") && extract(&g, None).unwrap().is_empty());
    // Испорченные файлы не роняют программу
    for n in 0..400 {
        let mut p = town(false);
        let at = n % p.len();
        p[at] = p[at].wrapping_add(0x7f);
        let _ = gres::parse(&p);
        let _ = gres::parse(&town(true)[..n.min(300)]);
        let _ = gres::script(&gdc(n % 2 == 0)[..n % 40]);
    }
    fs::write(d.path().join("Harbor.pck"), &pack(3, &list(), 0)[..200]).unwrap();
    assert!(Pck::open(&d.path().join("Harbor.pck")).is_err());
}

#[test]
fn installs_and_leaves_no_trace() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    game(root, 2);
    let g = detect(root).unwrap();
    let cfg = root.join("override.cfg");
    let read = || files::read_text(&cfg).unwrap();
    godot::install(&g, Some("http://127.0.0.1:5/rpc/abc"), "ru", None, None, &[]).unwrap();
    let hook = files::read_text(&root.join("ob_translation/ob_octopus.gd")).unwrap();
    assert!(hook.contains("const LINK = \"http://127.0.0.1:5/rpc/abc\"") && hook.contains("const SCENES = [\"res://town.tscn\",\"res://ui/menu.tscn\"]"), "{hook}");
    assert!(!hook.contains("__") || !hook.contains("#3") && !hook.contains("#4"));
    assert!(hook.contains("JSON.stringify") && !hook.contains("to_json"));
    assert!(read().contains("[autoload]\n\nOctopusBridge=\"") && read().contains("file_logging/log_path=") && !read().contains('\\'));
    assert!(godot::installed(root));
    // Программу закрыли: связь и журнал больше не нужны, перевод остаётся
    godot::install(&g, None, "ru", None, Some("always"), &[]).unwrap();
    assert!(!read().contains("file_logging") && read().contains("OctopusBridge="));
    godot::uninstall(root).unwrap();
    assert!(!cfg.exists() && !godot::installed(root));

    // Файл автора возвращается байт в байт
    let own = "[display]\r\n\r\nwindow/size/width=640";
    fs::write(&cfg, own).unwrap();
    for _ in 0..2 {
        godot::install(&g, Some("http://127.0.0.1:5/rpc/abc"), "ru", None, None, &[]).unwrap();
        assert!(read().contains("window/size/width=640") && read().matches("OctopusBridge=").count() == 1);
    }
    godot::uninstall(root).unwrap();
    assert_eq!(fs::read(&cfg).unwrap(), own.as_bytes());
    assert!(!files::backup_path(&cfg).exists());

    // Игра сама пересохранила настройки вместе с нашими строками
    fs::write(&cfg, "config_version=5\n\n[autoload]\n\nOctopusBridge=\"x\"\n\n[debug]\n\nfile_logging/log_path=\"D:/g/ob_translation/godot.log\"\n\n[display]\n\nwidth=1280\n").unwrap();
    godot::uninstall(root).unwrap();
    assert!(read().contains("width=1280") && !read().contains("OctopusBridge") && !read().contains("ob_translation") && !read().contains("[autoload]"));
}

#[test]
fn explains_trouble() {
    let d = tempfile::tempdir().unwrap();
    let log = |t: &str| {
        files::atomic_write(&d.path().join("ob_translation/godot.log"), t.as_bytes()).unwrap();
        godot::trouble(d.path())
    };
    assert!(godot::trouble(d.path()).contains("override.cfg"));
    let t = log("Godot Engine v4.2\nSecret line of the game\nSCRIPT ERROR: Parse Error: Unexpected token\n   at: GDScript::reload (D:/g/ob_translation/ob_octopus.gd:12)\nAnother secret line\n");
    assert!(t.contains("Unexpected token") && t.contains("ob_octopus.gd:12") && !t.contains("ecret"), "{t}");
    assert!(log("Godot Engine v4.2\nob_octopus: started\n").contains("антивирус"));
    assert!(log("Godot Engine v4.2\n").contains("не подключила"));
}

#[test]
fn opens_files() {
    let d = tempfile::tempdir().unwrap();
    game(d.path(), 2);
    let a = Assets::open(&detect(d.path()).unwrap());
    let names: Vec<_> = a.list().into_iter().map(|i| (i.path, i.kind)).collect();
    assert_eq!(names, [("ding.wav".to_string(), "audio"), ("hero.png".into(), "image"), ("night.txt".into(), "text"), ("talk.json".into(), "text")]);
    let pack = Some("Harbor.pck");
    assert_eq!(a.read("hero.png", pack).unwrap(), b"\x89PNG\r\n\x1a\nxxxxIEND1234");
    let wav = a.read("ding.wav", pack).unwrap();
    assert_eq!((&wav[..4], wav.len(), &wav[44..]), (&b"RIFF"[..], 47, &[128u8, 255, 0][..]));
    assert!(a.replace("hero.png", pack, vec![1]).is_err());
}

/// Игра только с этими файлами и своими настройками.
fn small(root: &Path, more: &[(&str, &[u8])]) -> ob_core::detect::Game {
    let mut l = vec![("res://project.binary", settings(&[("application/config/name", Some("Small"))]))];
    l.extend(more.iter().map(|(n, d)| (*n, d.to_vec())));
    fs::write(root.join("G.exe"), b"MZ").unwrap();
    fs::write(root.join("G.pck"), pack(2, &l, 0)).unwrap();
    detect(root).unwrap()
}

#[test]
fn languages_in_own_files() {
    let d = tempfile::tempdir().unwrap();
    let g = small(d.path(), &[
        ("res://json/tl/en/talk/a.json", br#"{"1":{"text":"Hello there"},"2":{"text":"Good night"}}"#),
        ("res://json/tl/ru/talk/a.json", r#"{"1":{"text":"Привет вам"},"2":{"text":"Доброй ночи"}}"#.as_bytes()),
        ("res://json/tl/ja/talk/a.json", r#"{"1":{"text":"こんにちは"}}"#.as_bytes()),
        ("res://json/master/talk/a.json", br#"{"1":{"text":"Hello there, draft"}}"#),
        ("res://json/hint.json", br#"{"text":"Press any key"}"#),
    ]);
    assert_eq!(langs(&g).into_iter().map(|o| o.code).collect::<Vec<_>>(), ["en", "ja", "ru"]);
    let list = |from| extract(&g, Some(from)).unwrap().into_iter().filter(|f| !f.skip).map(|f| f.src).collect::<Vec<_>>();
    assert_eq!(list("en"), ["Hello there", "Good night", "Press any key"]);
    assert_eq!(list("ja"), ["こんにちは", "Press any key"]);
    assert!(extract(&g, Some("en")).unwrap().iter().any(|f| f.src == "Hello there, draft" && f.skip));
    // Движок о таких языках не знает: просить его переключиться бесполезно
    let same = [("こんにちは".to_string(), "Привет".to_string())];
    godot::install(&g, None, "ru", Some("en"), None, &same).unwrap();
    let dir = d.path().join("ob_translation");
    let hook = files::read_text(&dir.join("ob_octopus.gd")).unwrap();
    assert!(hook.contains("const FROM = \"\"") && hook.contains("/ob_translation/same.json\""));
    assert_eq!(files::read_text(&dir.join("same.json")).unwrap(), r#"[["こんにちは","Привет"]]"#);
    godot::uninstall(d.path()).unwrap();
    assert!(!dir.join("same.json").exists());
}

#[test]
fn gettext() {
    let d = tempfile::tempdir().unwrap();
    let po = "msgid \"\"\nmsgstr \"\"\n\"Language: de\\n\"\n\n# Kommentar \"x\"\nmsgctxt \"menu\"\nmsgid \"Open the \"\n\"door\"\nmsgstr \"Öffne die\\nTür\"\n\nmsgid \"Not done yet\"\nmsgstr \"\"\n\nmsgid \"one key\"\nmsgid_plural \"%d keys\"\nmsgstr[0] \"ein Schlüssel\"\nmsgstr[1] \"%d Schlüssel\"\n";
    // Собранный файл: заголовок и одна строка
    let mut mo = vec![];
    let words = ["", "Open the door", "Language: fr\n", "Ouvre la porte"];
    [0x950412deu32, 0, 2, 28, 44, 0, 0].iter().for_each(|n| p32(&mut mo, *n));
    let mut at = 60;
    for w in words {
        p32(&mut mo, w.len() as u32);
        p32(&mut mo, at);
        at += w.len() as u32;
    }
    words.iter().for_each(|w| mo.extend(w.bytes()));
    let g = small(d.path(), &[("res://de.po", po.as_bytes()), ("res://french.mo", &mo)]);
    assert_eq!(langs(&g).into_iter().map(|o| (o.code, o.now)).collect::<Vec<_>>(), [("de".into(), false), ("fr".into(), false), ("en".to_string(), true)]);
    let list = |from| extract(&g, Some(from)).unwrap().into_iter().map(|f| f.src).collect::<Vec<_>>();
    assert_eq!(list("de"), ["Öffne die\nTür", "ein Schlüssel", "%d Schlüssel"]);
    assert_eq!(list("fr"), ["Ouvre la porte"]);
    assert_eq!(list("en"), ["Open the door", "Not done yet", "one key"]);
    godot::install(&g, None, "ru", Some("de"), None, &[]).unwrap();
    assert!(files::read_text(&d.path().join("ob_translation/ob_octopus.gd")).unwrap().contains("const FROM = \"de\""));
}

#[test]
fn clips_inside_and_beside() {
    let d = tempfile::tempdir().unwrap();
    let clip = include_bytes!("data/clip.ogv");
    let g = small(d.path(), &[("res://v/intro.ogv", clip), ("res://v/wave.gif", b"GIF89a")]);
    fs::create_dir(d.path().join("movies")).unwrap();
    fs::write(d.path().join("movies/end.webm"), b"webm").unwrap();
    let a = Assets::open(&g);
    let list: Vec<_> = a.list().into_iter().map(|i| (i.path, i.kind, i.pack.is_some())).collect();
    assert_eq!(list, [("v/intro.ogv".to_string(), "video", true), ("v/wave.gif".into(), "image", true), ("movies/end.webm".into(), "video", false)]);
    assert_eq!(a.read("v/intro.ogv", Some("G.pck")).unwrap(), clip);
    // Файл рядом с игрой, в отличие от архива, можно заменить и вернуть
    a.replace("movies/end.webm", None, b"mine".to_vec()).unwrap();
    assert_eq!(a.read("movies/end.webm", None).unwrap(), b"mine");
    a.restore("movies/end.webm").unwrap();
    assert_eq!(a.read("movies/end.webm", None).unwrap(), b"webm");
}

#[test]
fn builds_ogg() {
    let d = tempfile::tempdir().unwrap();
    let head = b"\x01vorbis".to_vec();
    let big = vec![5u8; 70_000];
    let mut seq = resource("OggPacketSequence", &[("packet_data", V::L(vec![V::L(vec![V::B(head)]), V::L(vec![V::B(big), V::B(vec![9; 255])])])), ("granule_positions", V::N(vec![0, 800]))], false);
    let list = [("a.ogg.import", b"path=\"res://a.oggvorbisstr\"".to_vec()), ("a.oggvorbisstr", std::mem::take(&mut seq))];
    fs::write(d.path().join("G.exe"), b"MZ").unwrap();
    fs::write(d.path().join("G.pck"), pack(2, &list, 0)).unwrap();
    let o = Assets::open(&detect(d.path()).unwrap()).read("a.ogg", Some("G.pck")).unwrap();
    // Разбираем обратно: каждая страница цела, пакеты той же длины
    let (mut i, mut lens, mut cur, mut pages) = (0, vec![], 0usize, 0);
    while i < o.len() {
        assert_eq!(&o[i..i + 4], b"OggS");
        let n = o[i + 26] as usize;
        for l in &o[i + 27..i + 27 + n] {
            cur += *l as usize;
            if *l < 255 {
                lens.push(std::mem::take(&mut cur));
            }
        }
        i += 27 + n + o[i + 27..i + 27 + n].iter().map(|x| *x as usize).sum::<usize>();
        pages += 1;
    }
    assert_eq!((i, lens, pages), (o.len(), vec![7, 70_000, 255], 3));
}

#[test]
fn keeps_codes() {
    let m = mask::mask("godot", "[b]{name}[/b] found %d coins, 100%% true");
    // Коды в начале строки переводчику не отдаём вовсе
    assert_eq!(m.text, "found <x0/> coins, 100<x1/> true");
    assert!(mask::same_codes("godot", "Gold: {0}", "Золото: {0}") && !mask::same_codes("godot", "Gold: %d", "Золото"));
}

/// Собранный скрипт: строки (номер, отступ, слова). Номера слов как в самом Godot:
/// 13 это Godot 3, 100 это 4.3, 101 с версии 4.5.
fn compiled(version: u32, rows: &[(u32, u32, &str)]) -> Vec<u8> {
    let new = version >= 100;
    let sign = |w: &str| -> Option<u32> {
        let known = [("func", 50, 60), ("var", 61, 70), ("(", 82, 77), (")", 83, 78), (".", 86, 81), (":", 88, 84), (",", 84, 79), ("=", 23, 28), ("if", 40, 40)];
        let k = known.iter().find(|k| k.0 == w)?;
        // В 4.3 ещё не было знака «...», поэтому всё после него сдвинуто
        Some(if !new { k.1 } else if version == 100 && k.2 > 83 { k.2 - 1 } else { k.2 })
    };
    let (mut names, mut values): (Vec<&str>, Vec<&str>) = (vec![], vec![]);
    let (mut lines, mut cols, mut tokens): (Vec<u8>, Vec<u8>, Vec<u32>) = (vec![], vec![], vec![]);
    for (row, tabs, text) in rows {
        if !new && !tokens.is_empty() {
            tokens.push(91 | tabs << 8);
        }
        for (v, n) in [(&mut lines, *row), (&mut cols, tabs * 4 + 1)] {
            p32(v, tokens.len() as u32);
            p32(v, n);
        }
        for w in text.split(' ') {
            let mut at = |list: &mut Vec<&'static str>, kind: u32| {
                let w: &'static str = Box::leak(w.to_string().into_boxed_str());
                let i = list.iter().position(|x| *x == w).unwrap_or_else(|| {
                    list.push(w);
                    list.len() - 1
                });
                kind | (i as u32) << 8 | 0x80
            };
            let t = sign(w).unwrap_or_else(|| if w.starts_with('"') || w.starts_with(char::is_numeric) { at(&mut values, if new { 3 } else { 2 }) } else { at(&mut names, if new { 2 } else { 1 }) });
            tokens.push(t);
        }
    }
    let mut c = vec![];
    for n in [names.len(), values.len(), rows.len(), tokens.len()] {
        p32(&mut c, n as u32);
    }
    for w in names {
        p32(&mut c, w.len() as u32);
        for ch in w.chars() {
            c.extend((ch as u32).to_le_bytes()[..if new { 4 } else { 1 }].iter().map(|b| b ^ 0xb6));
        }
    }
    for v in values {
        if let Some(s) = v.strip_prefix('"') {
            let s = s.trim_end_matches('"');
            p32(&mut c, 4);
            p32(&mut c, s.len() as u32);
            c.extend(s.bytes());
            c.extend(vec![0; (4 - s.len() % 4) % 4]);
        } else {
            p32(&mut c, 2);
            p32(&mut c, v.parse().unwrap());
        }
    }
    c.extend(lines);
    if new {
        c.extend(cols);
    }
    for t in tokens {
        // У перевода строки в Godot 3 отступ лежит в старших битах
        if t > 0x7f { p32(&mut c, t | 0x80) } else { c.push(t as u8) }
        if new { p32(&mut c, 1) }
    }
    let mut v = b"GDSC".to_vec();
    p32(&mut v, version);
    if new {
        p32(&mut v, 0);
    }
    v.extend(c);
    v
}

#[test]
fn compiled_script_reads_like_code() {
    let rows = [(3, 0, "var port = 8080"), (5, 0, "func open_page ( url , n ) :"), (6, 1, "if n :"), (9, 2, "OS . create_process ( \"browser.exe\" , url )")];
    for v in [13, 100, 101] {
        let (t, numbered) = ob_core::gres::code(&compiled(v, &rows)).unwrap();
        assert!(numbered);
        assert_eq!(t, "\n\nvar port = 8080\n\nfunc open_page(url, n):\n\tif n:\n\n\n\t\tOS.create_process(\"browser.exe\", url)", "{v}");
    }
    // Незнакомая версия: имена и строки всё равно видны, номеров строк нет
    let (t, numbered) = ob_core::gres::code(&compiled(12, &rows)).unwrap();
    assert!(!numbered && t.contains("OS.create_process") && t.contains("browser.exe"));
}

/// Находка показывает код вокруг, и видно, что связь не выходит за пределы компьютера.
#[test]
fn guard_shows_code_around() {
    let d = tempfile::tempdir().unwrap();
    game(d.path(), 2);
    let g = detect(d.path()).unwrap();
    let rows = |host: &'static str| [(2, 0, "func start ( ) :".to_string()), (3, 1, "var s = TCPServer . new ( )".into()), (4, 1, format!("s . listen ( 8080 , \"{host}\" )")), (20, 0, "func go ( ) :".into()), (21, 1, "OS . create_process ( \"browser.exe\" , 1 )".into())];
    let make = |host| {
        let r = rows(host);
        compiled(101, &r.iter().map(|r| (r.0, r.1, r.2.as_str())).collect::<Vec<_>>())
    };
    let mut l = list();
    l.extend([("res://a.gdc", make("127.0.0.1")), ("res://b.gdc", make("*"))]);
    fs::write(d.path().join("Harbor.pck"), pack(2, &l, 0)).unwrap();
    let r = ob_core::guard::check(&g);
    let of = |kind: &str, file: &str| r.marks.iter().find(|m| m.kind == kind && m.file == file).unwrap();
    let run = of("run", "a.gdc");
    assert_eq!((run.line, run.level, run.near.len()), (21, 2, 5));
    assert_eq!(run.near[4], (21, "    OS.create_process(\"browser.exe\", 1)".to_string(), true));
    assert_eq!(run.near[0], (2, "func start():".to_string(), false));
    assert_eq!((of("net", "a.gdc").local, of("net", "b.gdc").local), (true, false));
}

#[test]
fn guard_reads_compiled_scripts() {
    let d = tempfile::tempdir().unwrap();
    game(d.path(), 2);
    let g = detect(d.path()).unwrap();
    let r = ob_core::guard::check(&g);
    assert!(r.marks.is_empty() && r.scripts == 4 && r.unread == 0, "честная игра: {:?}", r);
    let mut l = list();
    l.extend([("res://a.gdc", compiled(101, &[(1, 0, "OS . execute")])), ("res://b.gdc", compiled(13, &[(1, 0, "OS . execute")])), ("res://c.gdc", b"GDSC??".to_vec()), ("res://d.gd", b"func f():\n\tHTTPRequest.new()\n".to_vec())]);
    fs::write(d.path().join("Harbor.pck"), pack(2, &l, 0)).unwrap();
    let r = ob_core::guard::check(&g);
    assert_eq!(r.marks.iter().map(|m| (m.kind, m.file.as_str(), m.line)).collect::<Vec<_>>(), [("run", "a.gdc", 1), ("run", "b.gdc", 1), ("net", "d.gd", 2)]);
    assert_eq!(r.unread, 1);
}
