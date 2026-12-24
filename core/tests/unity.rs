//! Unity на выдуманной игре: чтение файлов, установка плагина и его работа.

use ob_core::detect::{detect, Engine, Game};
use ob_core::{extract, unity};
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ob_unity_{}_{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn text(s: &str) -> Vec<u8> {
    let mut v = (s.len() as u32).to_le_bytes().to_vec();
    v.extend(s.bytes());
    v.resize(v.len().next_multiple_of(4), 0);
    v
}

/// Компонент: ссылки, имя, число, которое похоже на длину, и строки.
fn script(name: &str, list: &[&str]) -> Vec<u8> {
    let mut v = vec![0; 12];
    v.extend(1u32.to_le_bytes());
    v.extend([7; 12]);
    v.extend(text(name));
    v.extend(9u32.to_le_bytes());
    list.iter().for_each(|s| v.extend(text(s)));
    v
}

/// Файл сцены формата 22, как в Unity 2020 и новее.
fn scene(list: &[(u32, Vec<u8>)], tree: bool) -> Vec<u8> {
    let mut m = b"2021.3.5f1\0".to_vec();
    m.extend(19u32.to_le_bytes());
    m.push(tree as u8);
    m.extend((list.len() as u32).to_le_bytes());
    for (class, _) in list {
        m.extend(class.to_le_bytes());
        m.extend([0, 0xff, 0xff]);
        m.extend(vec![5; if *class == 114 { 32 } else { 16 }]);
        if tree {
            m.extend(1u32.to_le_bytes());
            m.extend(5u32.to_le_bytes());
            m.extend([1; 32 + 5]);
            m.extend(2u32.to_le_bytes());
            m.extend([0; 8]);
        }
    }
    m.extend((list.len() as u32).to_le_bytes());
    let mut data = vec![];
    for (i, (_, d)) in list.iter().enumerate() {
        m.resize((m.len() + 48).next_multiple_of(4) - 48, 0);
        m.extend((i as u64 + 1).to_le_bytes());
        m.extend((data.len() as u64).to_le_bytes());
        m.extend((d.len() as u32).to_le_bytes());
        m.extend((i as u32).to_le_bytes());
        data.extend(d);
        data.resize(data.len().next_multiple_of(16), 0);
    }
    let base = (48 + m.len()).next_multiple_of(16);
    let mut f = vec![0; 8];
    f.extend(22u32.to_be_bytes());
    f.extend([0; 8]);
    f.extend((m.len() as u32).to_be_bytes());
    f.extend(((base + data.len()) as u64).to_be_bytes());
    f.extend((base as u64).to_be_bytes());
    f.extend([0; 8]);
    assert_eq!(f.len(), 48);
    f.extend(m);
    f.resize(base, 0);
    f.extend(data);
    f
}

/// Сжатие LZ4 одними буквами: правилам формата не противоречит.
fn lz4(d: &[u8]) -> Vec<u8> {
    let mut v = vec![];
    if d.len() < 15 {
        v.push((d.len() as u8) << 4);
    } else {
        v.push(0xf0);
        let mut n = d.len() - 15;
        while n >= 255 {
            v.push(255);
            n -= 255;
        }
        v.push(n as u8);
    }
    v.extend(d);
    v
}

fn bundle(files: &[(&str, Vec<u8>)], tail: bool) -> Vec<u8> {
    let all: Vec<u8> = files.iter().flat_map(|f| f.1.clone()).collect();
    // Граница блоков приходится на середину файла
    let blocks: Vec<&[u8]> = all.chunks(100).collect();
    let packed: Vec<Vec<u8>> = blocks.iter().enumerate().map(|(i, b)| if i % 2 == 0 { lz4(b) } else { b.to_vec() }).collect();
    let mut l = vec![0; 16];
    l.extend((blocks.len() as u32).to_be_bytes());
    for (i, b) in blocks.iter().enumerate() {
        l.extend((b.len() as u32).to_be_bytes());
        l.extend((packed[i].len() as u32).to_be_bytes());
        l.extend((if i % 2 == 0 { 3u16 } else { 0 }).to_be_bytes());
    }
    l.extend((files.len() as u32).to_be_bytes());
    let mut at = 0u64;
    for (n, d) in files {
        l.extend(at.to_be_bytes());
        l.extend((d.len() as u64).to_be_bytes());
        l.extend(4u32.to_be_bytes());
        l.extend(n.bytes().chain([0]));
        at += d.len() as u64;
    }
    let z = lz4(&l);
    let mut f = b"UnityFS\0".to_vec();
    f.extend(8u32.to_be_bytes());
    f.extend(b"5.x.x\x002021.3.5f1\0");
    f.extend([0; 8]);
    f.extend((z.len() as u32).to_be_bytes());
    f.extend((l.len() as u32).to_be_bytes());
    f.extend((0x43u32 | if tail { 0x80 } else { 0 }).to_be_bytes());
    f.resize(f.len().next_multiple_of(16), 0);
    if !tail {
        f.extend(&z);
    }
    packed.iter().for_each(|p| f.extend(p));
    if tail {
        f.extend(&z);
    }
    f
}

const LIBS: &str = r#"{"names":["UnityEngine.dll","Assembly-CSharp.dll"],"types":[2,16]}"#;
const STARTS: &str = "{\"root\":[]}\n";

fn game(name: &str) -> (PathBuf, PathBuf) {
    let d = temp(name);
    let data = d.join("Test_Data");
    fs::create_dir_all(data.join("Managed")).unwrap();
    fs::create_dir_all(data.join("StreamingAssets")).unwrap();
    fs::write(d.join("Test.exe"), "x").unwrap();
    fs::write(d.join("UnityCrashHandler64.exe"), "x").unwrap();
    fs::write(data.join("app.info"), "Author\nMade Up Game").unwrap();
    fs::write(data.join("globalgamemanagers"), scene(&[], false)).unwrap();
    fs::write(data.join("ScriptingAssemblies.json"), LIBS).unwrap();
    fs::write(data.join("RuntimeInitializeOnLoads.json"), STARTS).unwrap();
    (d, data)
}

fn open(d: &Path) -> Game {
    detect(d).unwrap()
}

#[test]
fn finds_the_game_and_says_why_not() {
    let (d, data) = game("detect");
    let g = open(&d);
    assert_eq!((g.engine, g.label.as_str(), g.name.as_str()), (Engine::Unity, "Unity 2021.3.5", "Made Up Game"));
    assert!(g.start.ends_with("Test.exe"));
    fs::remove_file(data.join("ScriptingAssemblies.json")).unwrap();
    assert!(detect(&d).unwrap_err().contains("2020.2"));
    fs::write(d.join("GameAssembly.dll"), "x").unwrap();
    assert!(detect(&d).unwrap_err().contains("IL2CPP"));
    let _ = fs::remove_dir_all(d);
}

#[test]
fn reads_text_from_every_place() {
    let (d, data) = game("text");
    let mut asset = text("dialog");
    asset.extend(text("First made up line.\r\nSecond made up line.\r\n\r\nbg_forest_01"));
    let mut mesh = vec![0; 12];
    mesh.extend(text("Sign on the wall"));
    let list = [(114, script("ServiceName Here", &["A line in the scene.", "Assets/Town.unity", "Start", "isOpen", "村の人"])), (49, asset), (102, mesh), (1, script("x", &["Name of an object"]))];
    fs::write(data.join("level0"), scene(&list, false)).unwrap();
    fs::write(data.join("sharedassets0.assets"), scene(&[(114, script("", &["With a type tree."]))], true)).unwrap();
    let inner = scene(&[(114, script("", &["Text inside a bundle, long enough to cross a block."]))], false);
    let pics = vec![0x41; 333];
    for (n, tail) in [("a.bundle", false), ("b", true)] {
        let mut t = inner.clone();
        if tail {
            let i = t.windows(6).position(|w| w == b"inside").unwrap();
            t[i..i + 6].copy_from_slice(b"beside");
        }
        fs::write(data.join("StreamingAssets").join(n), bundle(&[("CAB-1.resS", pics.clone()), ("CAB-1", t)], tail)).unwrap();
    }
    fs::write(data.join("StreamingAssets/text.json"), r#"{"id": "npc_01", "say": "From a loose file."}"#).unwrap();
    fs::write(data.join("StreamingAssets/table.csv"), "id,en\n1,\"One, two and three\"\n").unwrap();
    let found = extract(&open(&d), None).unwrap();
    let get = |s: &str| found.iter().find(|f| f.src == s).map(|f| f.skip);
    for s in ["A line in the scene.", "Start", "村の人", "First made up line.", "Second made up line.", "Sign on the wall", "With a type tree.",
        "Text inside a bundle, long enough to cross a block.", "Text beside a bundle, long enough to cross a block.", "From a loose file.", "One, two and three"] {
        assert_eq!(get(s), Some(false), "{s}");
    }
    assert_eq!(get("isOpen"), Some(true));
    for s in ["ServiceName Here", "Assets/Town.unity", "bg_forest_01", "Name of an object", "npc_01", "dialog"] {
        assert_eq!(get(s), None, "{s}");
    }
    // Всё зашифровано: говорим прямо, а не показываем пустую таблицу
    for n in ["globalgamemanagers", "level0", "sharedassets0.assets", "StreamingAssets/a.bundle", "StreamingAssets/b"] {
        fs::write(data.join(n), "UnityFSzzzzzzzzzzzzzzzzzzzz 2021.3.5f1").unwrap();
    }
    assert!(extract(&open(&d), None).unwrap_err().contains("зашифровал"));
    let _ = fs::remove_dir_all(d);
}

#[cfg(windows)]
#[test]
fn plugin_comes_and_goes_without_a_trace() {
    let (d, data) = game("install");
    let g = open(&d);
    let read = |n: &str| fs::read_to_string(data.join(n)).unwrap();
    let mut dict = Map::new();
    dict.insert("Start".into(), "Начать".into());
    for _ in 0..2 {
        unity::install(&g, &dict, true, "ru", None).unwrap();
        let (l, s): (Value, Value) = (serde_json::from_str(&read("ScriptingAssemblies.json")).unwrap(), serde_json::from_str(&read("RuntimeInitializeOnLoads.json")).unwrap());
        assert_eq!(l, json!({"names": ["UnityEngine.dll", "Assembly-CSharp.dll", "OctopusBridge.dll"], "types": [2, 16, 16]}));
        assert_eq!(s["root"].as_array().unwrap().len(), 1);
        assert!(unity::installed(&g) && d.join("ob_translation/live/dict.txt").is_file());
    }
    unity::uninstall(&g).unwrap();
    assert_eq!((read("ScriptingAssemblies.json").as_str(), read("RuntimeInitializeOnLoads.json").as_str()), (LIBS, STARTS));
    assert!(!unity::installed(&g) && !data.join("ScriptingAssemblies.json.ob_backup").exists());

    // Игру обновили поверх нашей установки: новый список автора не затираем старой копией
    unity::install(&g, &dict, false, "ru", None).unwrap();
    let new = LIBS.replace("[2,16]", "[2,16,16]").replace("Sharp.dll\"", "Sharp.dll\",\"More.dll\"");
    fs::write(data.join("ScriptingAssemblies.json"), &new).unwrap();
    unity::install(&g, &dict, false, "ru", None).unwrap();
    unity::uninstall(&g).unwrap();
    assert_eq!(read("ScriptingAssemblies.json"), new);

    // Непонятный список: игру не трогаем
    fs::write(data.join("RuntimeInitializeOnLoads.json"), "[]").unwrap();
    assert!(unity::install(&g, &dict, false, "ru", None).is_err());
    assert_eq!((read("ScriptingAssemblies.json"), read("RuntimeInitializeOnLoads.json")), (new, "[]".into()));
    assert!(!unity::installed(&g));
    let _ = fs::remove_dir_all(d);
}

/// Сам плагин: собираем проверку на C# и запускаем её рядом с заглушками Unity.
#[cfg(windows)]
#[test]
fn plugin_works() {
    use std::process::Command;
    let d = temp("hook");
    let net = Path::new(&std::env::var_os("WINDIR").unwrap()).join("Microsoft.NET/Framework64/v4.0.30319");
    let mut c = Command::new(net.join("csc.exe"));
    c.args(["/nologo", "/utf8output", &format!("/out:{}", d.join("check.exe").display())]);
    for e in fs::read_dir(env!("OB_UNITY_DIR")).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "dll")) {
        fs::copy(e.path(), d.join(e.file_name())).unwrap();
        c.arg(format!("/reference:{}", e.path().display()));
    }
    let r = c.arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("unity_hook.cs")).output().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stdout));
    let r = Command::new(d.join("check.exe")).arg(&d).output().unwrap();
    assert!(r.status.success(), "{}{}", String::from_utf8_lossy(&r.stdout), String::from_utf8_lossy(&r.stderr));
    let _ = fs::remove_dir_all(d);
}
