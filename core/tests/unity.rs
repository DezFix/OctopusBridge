//! Unity на выдуманной игре: чтение файлов, установка плагина и его работа.

use ob_core::detect::{detect, Engine, Game};
use ob_core::bridge::Session;
use ob_core::{extract, rgss, unity};
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[allow(dead_code)]
#[path = "../hooks/il2cpp/words.rs"]
mod words;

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
    assert!(detect(&d).unwrap_err().contains("2018"));
    // Старше 2020.2: списков ещё нет, но Mono и библиотеки уже нужные
    let mono = d.join("MonoBleedingEdge/EmbedRuntime/mono-2.0-bdwgc.dll");
    fs::create_dir_all(mono.parent().unwrap()).unwrap();
    fs::write(data.join("Managed/UnityEngine.CoreModule.dll"), "x").unwrap();
    fs::write(&mono, pe(0x14c)).unwrap();
    assert!(detect(&d).unwrap_err().contains("32"));
    fs::write(&mono, pe(0x8664)).unwrap();
    assert_eq!(open(&d).label, "Unity 2021.3.5");
    // В сборке IL2CPP этих списков нет, она подключается иначе
    fs::write(d.join("GameAssembly.dll"), pe(0x8664)).unwrap();
    assert_eq!(open(&d).label, "Unity 2021.3.5 IL2CPP");
    fs::write(d.join("GameAssembly.dll"), pe(0x14c)).unwrap();
    assert!(detect(&d).unwrap_err().contains("32"));
    fs::write(d.join("GameAssembly.dll"), pe(0x8664)).unwrap();
    fs::create_dir(d.join("EasyAntiCheat")).unwrap();
    assert!(detect(&d).unwrap_err().contains("античит"));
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

// ── IL2CPP ──

/// Начало программы для Windows: по нему видно, 32 бита в ней или 64.
fn pe(machine: u16) -> Vec<u8> {
    let mut d = b"MZ".to_vec();
    d.resize(64, 0);
    d[60] = 64;
    d.extend(b"PE\0\0");
    d.extend(machine.to_le_bytes());
    d
}

fn il2cpp(name: &str) -> (PathBuf, PathBuf) {
    let (d, data) = game(name);
    fs::remove_dir_all(data.join("Managed")).unwrap();
    fs::remove_file(data.join("ScriptingAssemblies.json")).unwrap();
    fs::write(d.join("GameAssembly.dll"), pe(0x8664)).unwrap();
    fs::create_dir_all(data.join("il2cpp_data/Metadata")).unwrap();
    (d, data)
}

/// `global-metadata.dat` со строками из кода. `counted`: рядом с каждым размером ещё и
/// количество, `long`: в таблице есть длина строки.
fn metadata(list: &[&str], counted: bool, long: bool) -> Vec<u8> {
    let (mut table, mut text) = (vec![], vec![]);
    for s in list {
        if long {
            table.push(s.len() as u32);
        }
        table.push(text.len() as u32);
        text.extend(s.as_bytes());
    }
    let (size, at) = (table.len() as u32 * 4, 256);
    let mut head = vec![0xFAB1_1BAFu32, 29, at, size];
    if counted {
        head.push(table.len() as u32);
    }
    head.extend([at + size, text.len() as u32]);
    if counted {
        head.push(text.len() as u32);
    }
    head.resize(64, 0);
    head.extend(table);
    head.iter().flat_map(|n| n.to_le_bytes()).chain(text).collect()
}

#[test]
fn il2cpp_text_from_code() {
    let (d, data) = il2cpp("meta");
    fs::write(data.join("level0"), scene(&[(114, script("x", &["A line in the scene."]))], false)).unwrap();
    let p = data.join("il2cpp_data/Metadata/global-metadata.dat");
    let lines = ["Cannot open the file now", "", "Привет из кода игры", "村の人"];
    for (counted, long) in [(false, true), (false, false), (true, false), (true, true)] {
        fs::write(&p, metadata(&lines, counted, long)).unwrap();
        let found = extract(&open(&d), None).unwrap();
        let get = |s: &str| found.iter().find(|f| f.src == s).map(|f| f.skip);
        assert_eq!((get(lines[0]), get(lines[2]), get(lines[3]), get("A line in the scene.")), (Some(true), Some(false), Some(false), Some(false)), "{counted} {long}");
    }
    // Зашифрованный или оборванный файл не мешает прочитать остальное
    let whole = metadata(&lines, false, true);
    for bad in [&b"zzzzzzzzzzzzzzzzzzzzzzzz"[..], &whole[..270], &whole[..10], &[]] {
        fs::write(&p, bad).unwrap();
        assert_eq!(extract(&open(&d), None).unwrap().len(), 1);
    }
    let _ = fs::remove_dir_all(d);
}

#[cfg(windows)]
#[test]
fn il2cpp_plugin_comes_and_goes() {
    let (d, _) = il2cpp("native");
    let g = open(&d);
    let p = d.join("version.dll");
    for _ in 0..2 {
        unity::install(&g, &Map::new(), false, "ru", None).unwrap();
        assert!(unity::installed(&g) && unity::native_is_ours(&p));
        // Свою же библиотеку проверка игры подозрительной не считает
        assert!(!guard_sees(&g, "version.dll"));
    }
    unity::uninstall(&g).unwrap();
    assert!(!p.exists() && !unity::installed(&g) && !d.join("ob_translation/live").exists());
    // Чужой загрузчик под тем же именем: не затираем и не удаляем
    fs::write(&p, "someone else").unwrap();
    assert!(unity::install(&g, &Map::new(), false, "ru", None).unwrap_err().contains("version.dll"));
    unity::uninstall(&g).unwrap();
    assert_eq!(fs::read(&p).unwrap(), b"someone else");
    assert!(guard_sees(&g, "version.dll") && !guard_sees(&g, "GameAssembly.dll"));
    let _ = fs::remove_dir_all(d);
}

/// Плагин целиком: выдуманная игра загружает его сама, а мы отвечаем ему как программа.
#[cfg(windows)]
fn il2cpp_run(bare: bool) {
    use std::collections::HashMap;
    use std::process::Command;
    use std::time::{Duration, Instant};
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/il2cpp");
    let tools = temp(if bare { "il2cpp_bare" } else { "il2cpp_whole" });
    let build = |file: &str, out: &str, kind: &str| {
        let rustc = std::env::var_os("RUSTC").unwrap_or("rustc".into());
        let r = Command::new(rustc).args(["--edition", "2021", "--target", "x86_64-pc-windows-msvc", "--crate-type", kind, "--crate-name", "made_up", "-o"]).arg(tools.join(out)).arg(src.join(file)).output().unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    };
    build("engine.rs", "GameAssembly.dll", "cdylib");
    build("game.rs", "Test.exe", "bin");
    let (d, _) = il2cpp(if bare { "run_bare" } else { "run" });
    for n in ["GameAssembly.dll", "Test.exe"] {
        fs::copy(tools.join(n), d.join(n)).unwrap();
    }
    let g = open(&d);
    let line = "Hello there, traveler";
    let dict = json!({"Start the game": "Начать эту замечательную игру", "Day %1": "День %1", line: "Привет тебе, о путник"});
    unity::install(&g, dict.as_object().unwrap(), true, "ru", None).unwrap();
    let missed = Arc::new(Mutex::new(vec![]));
    let m = missed.clone();
    let s = Session::new(Box::new(move |l| m.lock().unwrap().extend(l)));
    let mut child = Command::new(&g.start).current_dir(&d).args(bare.then_some("bare")).spawn().unwrap();
    let screen = || -> HashMap<String, String> { fs::read_to_string(d.join("screen.txt")).unwrap_or_default().lines().filter_map(|l| l.split_once('=')).map(|(a, b)| (a.into(), b.into())).collect() };
    let log = || fs::read_to_string(d.join("screen.txt")).unwrap_or_default().lines().filter_map(|l| l.strip_prefix("log=")).map(String::from).collect::<Vec<_>>();
    let wait = |what: &str, ok: &dyn Fn() -> bool| {
        let start = Instant::now();
        while !ok() {
            let wrong = fs::read_to_string(d.join("wrong.txt")).unwrap_or_default();
            let error = fs::read_to_string(d.join("ob_translation/live/error.txt")).unwrap_or_default();
            if start.elapsed() > Duration::from_secs(20) || !wrong.is_empty() {
                let _ = fs::write(d.join("stop.txt"), "");
                panic!("{what} (bare {bare}): {wrong} {error} {:?} {}", screen(), s.state(""));
            }
            rgss::exchange(&d, &s);
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let shows = |k: &str, v: &str| screen().get(k).is_some_and(|x| x == v);

    // Перевод: пробелы автора, числа, печать по букве, шрифты
    wait("кнопка", &|| shows("button", "  Начать эту замечательную игру "));
    wait("число", &|| shows("day", "День 5"));
    wait("реплика", &|| shows("typing", "Привет тебе, о путник"));
    assert!(shows("button font", "Arial") && shows("button fit", "1 20 12"), "{:?}", screen());
    let l = log();
    assert!(l.contains(&"spare true".into()) && l.contains(&"background true".into()), "{l:?}");
    assert!(l.iter().any(|x| x.starts_with("При") && x.chars().count() < 12), "по букве: {l:?}");
    assert!(fs::read_to_string(d.join("version.txt")).unwrap().parse::<u32>().unwrap() > 0);

    // Незнакомая строка уходит в программу, перевод приходит на ходу
    wait("новая строка", &|| missed.lock().unwrap().contains(&"Unknown line %1".to_string()));
    assert_eq!(missed.lock().unwrap().len(), 1, "{:?}", missed.lock().unwrap());
    s.publish([("Unknown line %1".to_string(), "Незнакомая строка %1".to_string())]);
    wait("ответ", &|| shows("fresh", "Незнакомая строка 12"));

    // Значения
    let var = |list: &str, id: &str| s.state(list)[list].as_array().and_then(|l| l.iter().find(|x| x["id"] == id).cloned()).unwrap_or(Value::Null);
    wait("значения", &|| var("vars", "Hero.gold")["value"] == 100);
    wait("переключатели", &|| var("flags", "Hero.alive")["value"] == true);
    let v = |id: &str| var("vars", id);
    assert_eq!((v("Hero.hp")["value"].clone(), v("Hero.nick")["value"].clone(), v("Hero.stats.Power")["value"].clone()), (json!(7.5), json!("Neo"), json!(9_000_000_000u64)));
    assert_eq!((v("Hero.bag[1]")["value"].clone(), v("Hero.bag[2]"), v("Hero.slots[2]")["value"].clone()), (json!(22), Value::Null, json!(3)));
    assert_eq!((v("GameState.score")["value"].clone(), v("GameState.MAX"), v("NeverUsed.secret")), (json!(1.5), Value::Null, Value::Null));
    assert_eq!((v("Hero.gold")["player"].clone(), v("Hero.gold")["name"].clone()), (json!(true), json!("Bob · Hero.gold")));
    for (id, x) in [("Hero.gold", json!(777)), ("Hero.hp", json!(99.5)), ("Hero.nick", json!("Ива")), ("Hero.stats.Power", json!(5)), ("Hero.bag[1]", json!(8)), ("GameState.score", json!(2.25)), ("Hero.tiny", json!(6)), ("Hero.alive", json!(false))] {
        s.send(json!({"op": "set", "id": id, "value": x}));
    }
    wait("правка", &|| shows("alive", "0"));
    let now = screen();
    let want = [("gold", "777"), ("hp", "99.5"), ("nick", "Ива"), ("power", "5"), ("bag", "11 8 33"), ("score", "2.25"), ("tiny", "abcd00000006")];
    for (k, x) in want {
        assert_eq!(now[k], x, "{k}");
    }
    // Не помещается: значение остаётся прежним
    s.send(json!({"op": "set", "id": "Hero.tiny", "value": 70000}));
    s.send(json!({"op": "set", "id": "Hero.gold", "value": 5}));
    wait("граница", &|| shows("gold", "5"));
    assert!(shows("tiny", "abcd00000006"));

    // Время и сцены
    s.send(json!({"op": "speed", "value": 3}));
    wait("скорость", &|| shows("time", "3"));
    s.send(json!({"op": "pause", "value": true}));
    wait("пауза", &|| shows("time", "0"));
    s.send(json!({"op": "pause", "value": false}));
    s.send(json!({"op": "speed", "value": 1}));
    wait("обычная скорость", &|| shows("time", "1"));
    wait("сцена", &|| s.state("main")["main"]["scene"] == "Town");
    assert_eq!(s.state("main")["main"]["error"], "");
    if !bare {
        wait("список сцен", &|| s.state("rooms")["rooms"] == json!(["Town", "Forest"]));
    }
    s.send(json!({"op": "goto", "id": "Forest"}));
    wait("переход", &|| shows("scene", "Forest"));
    // Обход повторяется, а предметы не копятся
    s.state("vars");
    let held = screen()["handles"].parse::<usize>().unwrap();
    let end = Instant::now() + Duration::from_secs(4);
    wait("время", &|| Instant::now() > end);
    assert!(screen()["handles"].parse::<usize>().unwrap() <= held + 5, "{held} {:?}", screen()["handles"]);

    assert!(child.try_wait().unwrap().is_none(), "игра закрылась сама");
    fs::write(d.join("stop.txt"), "").unwrap();
    assert!(child.wait().unwrap().success());
    assert!(!d.join("wrong.txt").exists());
    unity::uninstall(&g).unwrap();
    assert!(!d.join("version.dll").exists());
    let _ = fs::remove_dir_all(d);
    let _ = fs::remove_dir_all(tools);
}

#[cfg(windows)]
#[test]
fn il2cpp_plugin_works() {
    il2cpp_run(false);
}

/// Автор вырезал из игры почти все методы: остаются встроенные функции движка.
#[cfg(windows)]
#[test]
fn il2cpp_plugin_works_in_a_stripped_game() {
    il2cpp_run(true);
}

/// Обычная игра старше 2020.2: поддельный Mono записывает, о чём его попросил загрузчик.
#[test]
fn old_unity_plugin_works() {
    use std::process::Command;
    use std::time::{Duration, Instant};
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/il2cpp");
    let tools = temp("old_tools");
    for (file, out, kind) in [("mono.rs", "mono-2.0-bdwgc.dll", "cdylib"), ("game.rs", "Test.exe", "bin")] {
        let rustc = std::env::var_os("RUSTC").unwrap_or("rustc".into());
        let r = Command::new(rustc).args(["--edition", "2021", "--target", "x86_64-pc-windows-msvc", "--crate-type", kind, "--crate-name", "made_up", "-o"]).arg(tools.join(out)).arg(src.join(file)).output().unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    }
    let (d, data) = game("old_run");
    for n in ["ScriptingAssemblies.json", "RuntimeInitializeOnLoads.json"] {
        fs::remove_file(data.join(n)).unwrap();
    }
    fs::create_dir_all(d.join("MonoBleedingEdge/EmbedRuntime")).unwrap();
    fs::write(data.join("Managed/UnityEngine.CoreModule.dll"), "x").unwrap();
    fs::copy(tools.join("mono-2.0-bdwgc.dll"), d.join("MonoBleedingEdge/EmbedRuntime/mono-2.0-bdwgc.dll")).unwrap();
    fs::copy(tools.join("Test.exe"), d.join("Test.exe")).unwrap();
    let g = open(&d);
    // Чужой загрузчик под тем же именем не затираем
    fs::write(d.join("version.dll"), "mods").unwrap();
    assert!(unity::install(&g, &Map::new(), true, "ru", None).is_err() && !unity::installed(&g));
    fs::remove_file(d.join("version.dll")).unwrap();
    unity::install(&g, &Map::new(), true, "ru", None).unwrap();
    assert!(unity::installed(&g) && data.join("Managed/OctopusBridge.dll").is_file());
    let mut child = Command::new(&g.start).current_dir(&d).arg("mono").spawn().unwrap();
    let calls = || fs::read_to_string(d.join("calls.txt")).unwrap_or_default();
    let start = Instant::now();
    while !calls().contains("invoke") && start.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(20));
    }
    // Второй раз запускаться нечему
    std::thread::sleep(Duration::from_millis(500));
    fs::write(d.join("stop.txt"), "").unwrap();
    assert!(child.wait().unwrap().success());
    let c = calls();
    let list: Vec<&str> = c.lines().collect();
    assert!(list.len() == 4 && list[0].starts_with("open ") && list[0].ends_with("Managed\\OctopusBridge.dll"), "{list:?}");
    assert_eq!(list[1..], ["class .OctopusBridge", "method Begin 0", "invoke main"]);
    assert!(!d.join("ob_translation/live/error.txt").exists());
    assert!(fs::read_to_string(d.join("version.txt")).unwrap().parse::<u32>().unwrap() > 0);
    unity::uninstall(&g).unwrap();
    assert!(!d.join("version.dll").exists() && !data.join("Managed/OctopusBridge.dll").exists() && !unity::installed(&g));
    let _ = fs::remove_dir_all(d);
    let _ = fs::remove_dir_all(tools);
}

fn guard_sees(g: &Game, name: &str) -> bool {
    serde_json::to_string(&ob_core::guard::check(g)).unwrap().contains(name)
}

#[test]
fn il2cpp_dictionary() {
    let d = temp("words");
    fs::write(d.join("dict.txt"), "S\tfont\tauto\nT\tA \\\\ B\tА \\\\ Б\nT\tLevel %1 of %2\tУровень %1 из %2\nT\tHello there friend\tПривет, <b>старый</b> друг\nT\tHelp me\tПомоги\n").unwrap();
    let mut w = words::Words::load(&d).unwrap();
    w.on = true;
    assert_eq!((w.conf("font"), w.conf("none"), w.count()), ("auto", "", 4));
    assert_eq!(w.find("\n A \\ B "), Some("\n А \\ Б ".into()));
    assert_eq!(w.find("Level 12 of 3"), Some("Уровень 12 из 3".into()));
    assert_eq!((w.find("Other"), w.find("  ")), (None, None));
    // Начало общее для двух реплик: не гадаем. Дальше показываем такую же часть
    assert_eq!((w.part("H"), w.part("Hel"), w.part("Hello z")), (None, None, None));
    assert_eq!(w.part("Hello there friend").as_deref(), Some("Привет, <b>старый</b> друг"));
    let p = w.part("Hello th").unwrap();
    assert!(p.starts_with("Привет") && p.matches('<').count() == p.matches('>').count(), "{p}");
    // Свой перевод, повторы и числа без букв в программу не уходят
    for s in ["Помоги", "New 1", "New 2", "123", "New 1"] {
        w.miss(s);
    }
    assert_eq!(w.missed, ["New %1"]);
    assert!(words::Words::load(&d.join("none")).is_err());
    let _ = fs::remove_dir_all(d);
}
