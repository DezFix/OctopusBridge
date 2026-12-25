//! RPG Maker 2000/2003 и Kirikiri на выдуманных играх.

use ob_core::detect::{detect, Engine, Game};
use ob_core::{extract, files, kirikiri::{self, Xp3}, mask, rm2k};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

fn put(root: &Path, name: &str, data: impl AsRef<[u8]>) {
    let p = root.join(name);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, data).unwrap();
}
fn snap(root: &Path) -> HashMap<PathBuf, Vec<u8>> {
    files::walk(root).into_iter().filter(|p| !p.to_string_lossy().contains("ob_translation")).map(|p| (p.clone(), fs::read(p).unwrap())).collect()
}
fn dict(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}
fn srcs(g: &Game) -> Vec<String> {
    extract(g, None).unwrap().into_iter().filter(|f| !f.skip).map(|f| f.src).collect()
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
fn set(parts: &[Vec<u8>]) -> Vec<u8> {
    [parts.concat(), vec![0]].concat()
}
fn list(items: &[Vec<u8>]) -> Vec<u8> {
    [num(items.len()), items.iter().enumerate().flat_map(|(i, d)| [num(i + 1), d.clone()].concat()).collect()].concat()
}
fn cmd(code: usize, s: impl AsRef<[u8]>, args: &[usize]) -> Vec<u8> {
    [num(code), num(0), raw(s), num(args.len()), args.iter().flat_map(|a| num(*a)).collect()].concat()
}
fn code(id: usize, cmds: &[Vec<u8>]) -> Vec<u8> {
    let d = [cmds.concat(), vec![0; 4]].concat();
    [part(id - 1, num(d.len())), part(id, d)].concat()
}

/// Маленькая игра: герой, предмет, термины и карта с одним событием.
fn game(root: &Path, enc: &'static encoding_rs::Encoding, t: [&str; 6]) {
    let e = |s: &str| enc.encode(s).0.into_owned();
    let [hero, item, start, a, b, yes] = t.map(e);
    let base = [
        raw("LcfDataBase"),
        part(0x0b, list(&[set(&[part(1, &hero), part(7, num(300))])])),
        part(0x0d, list(&[set(&[part(1, &item), part(5, num(1))])])),
        part(0x15, set(&[part(0x72, &start), part(0x80, "Lv")])),
        part(0x17, list(&[set(&[part(1, "SWITCH_ONE")])])),
        part(0x1d, set(&[part(2, num(1))])),
    ]
    .concat();
    let event = code(0x34, &[
        cmd(12410, "author note", &[]),
        cmd(12010, &hero, &[5, 1, 1, 0, 0, 0]),
        cmd(10110, &a, &[]),
        cmd(20110, &b, &[]),
        cmd(10140, "x/y", &[1]),
        cmd(20140, &yes, &[0]),
        cmd(11110, "face01", &[1, 2, 3, 70000]),
    ]);
    let map = [raw("LcfMapUnit"), part(1, num(1)), part(0x51, list(&[set(&[part(1, "EV0001"), part(5, list(&[set(&[part(0x21, num(3)), event])]))])])), vec![0]].concat();
    put(root, "RPG_RT.exe", "MZ");
    put(root, "RPG_RT.ldb", base);
    put(root, "RPG_RT.lmt", raw("LcfMapTree"));
    put(root, "RPG_RT.ini", e("[RPG_RT]\r\nGameTitle=Quiet Town\r\nMapEditMode=2\r\n"));
    put(root, "Map0012.lmu", map);
}

#[test]
fn rm2k_latin() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    game(r, encoding_rs::WINDOWS_1252, ["Alex", "Old key", "New game", "I found\\! an old key", "behind the door.", "Take it"]);
    let g = detect(r).unwrap();
    assert_eq!((g.engine, g.label.as_str(), g.name.as_str()), (Engine::Rm2k, "RPG Maker 2003", "Quiet Town"));
    let all = extract(&g, None).unwrap();
    let say = "I found\\! an old key\nbehind the door.";
    assert_eq!(srcs(&g).iter().map(String::as_str).collect::<std::collections::HashSet<_>>(), ["Alex", "Old key", "New game", say, "Take it"].into());
    assert_eq!(all.iter().find(|f| f.src == "Take it").unwrap().place, "Карта 012, выбор");
    assert!(all.iter().any(|f| f.src == "Lv" && f.skip));
    // Латинскую игру с русским переводом нужно запускать как русскую на любой Windows
    assert_eq!((rm2k::codepage(r, None), rm2k::codepage(r, Some("ru"))), (Some(1252), Some(1251)));
    let was = snap(r);
    let long = "Я нашёл\\! за дверью старый ржавый ключ, и мне кажется, что он подходит к тому самому сундуку, который мы вчера видели в подвале старого дома на самом краю города, где уже давно никто не живёт, кроме сов и мышей";
    let tr = dict(json!({ say: long, "Alex": "Алекс", "Old key": "Старый ключ", "New game": "Новая игра", "Take it": "Взять" }));
    rm2k::install(&g, &tr, "ru").unwrap();
    assert!(rm2k::installed(r));
    let map = fs::read(r.join("Map0012.lmu")).unwrap();
    let has = |d: &[u8], s: &str| d.windows(s.chars().count()).any(|w| *w == *encoding_rs::WINDOWS_1251.encode(s).0);
    assert!(has(&map, "Взять") && has(&map, "Алекс") && has(&map, "author note") && has(&map, "x/y"));
    assert!(has(&fs::read(r.join("RPG_RT.ldb")).unwrap(), "Старый ключ"));
    // Повторно берётся исходный текст, а не свой же перевод
    assert!(srcs(&g).contains(&say.to_string()));
    // То, что записано, читается как обычная игра: окна не длиннее четырёх строк по 50 клеток
    let d2 = tempfile::tempdir().unwrap();
    for (p, b) in snap(r).iter().filter(|p| !p.0.to_string_lossy().ends_with("ob_backup")) {
        put(d2.path(), p.file_name().unwrap().to_str().unwrap(), b);
    }
    let again = srcs(&detect(d2.path()).unwrap());
    let boxes: Vec<&String> = again.iter().filter(|s| s.contains('\n') || s.starts_with("кроме")).collect();
    assert_eq!(boxes.len(), 2, "{again:?}");
    assert!(boxes.iter().all(|b| b.lines().count() <= 4 && b.lines().all(|l| l.chars().count() <= 52)));
    assert_eq!(boxes.iter().map(|b| b.replace('\n', " ")).collect::<Vec<_>>().join(" "), long);
    rm2k::uninstall(r).unwrap();
    assert_eq!(was, snap(r));
}

#[test]
fn rm2k_japanese() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    game(r, encoding_rs::SHIFT_JIS, ["アレックス", "古い鍵", "ニューゲーム", "\\N[1]は古い鍵を", "見つけた。", "はい"]);
    let g = detect(r).unwrap();
    assert_eq!(rm2k::codepage(r, Some("ru")), Some(932));
    assert!(srcs(&g).contains(&"\\N[1]は古い鍵を\n見つけた。".to_string()));
    let was = snap(r);
    rm2k::install(&g, &dict(json!({ "はい": "Да, «ёж»" })), "ru").unwrap();
    // Кодировка остаётся японской: иначе пропали бы картинки и непереведённое
    let now = fs::read(r.join("Map0012.lmu")).unwrap();
    let want = encoding_rs::SHIFT_JIS.encode("Да, \"ёж\"").0.into_owned();
    assert!(now.windows(want.len()).any(|w| w == want));
    // Игру обновили поверх перевода: новый файл не затираем старой копией
    let fresh = was[&r.join("Map0012.lmu")].iter().chain(b"\x01").copied().collect::<Vec<u8>>();
    put(r, "Map0012.lmu", &fresh);
    rm2k::uninstall(r).unwrap();
    assert_eq!(fs::read(r.join("Map0012.lmu")).unwrap(), fresh);
    assert!(files::walk(r).iter().all(|p| files::ext(p) != "ob_backup"));
}

#[test]
fn rm2k_locked() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    game(r, encoding_rs::WINDOWS_1252, ["Alex", "Old key", "New game", "Hi there", "you", "Take it"]);
    put(r, "RPG_RT.ldb", raw("LcfDataXXXX"));
    let g = detect(r).unwrap();
    let was = snap(r);
    assert!(extract(&g, None).unwrap_err().contains("зашифровал"));
    assert!(rm2k::install(&g, &dict(json!({"Alex": "Алекс"})), "ru").is_err());
    assert_eq!(was, snap(r));
    let m = mask::mask("rm2k", "\\C[2]Hero\\C[0] took %S damage$A");
    assert!(!m.text.contains(['\\', '%', '$']), "{}", m.text);
}

// ── Kirikiri ──

const INIT: &str = "useArchiveIfExists(\"patch.xp3\");\nfor(var i = 2; ; i++) { if(Storages.isExistentStorage(System.exePath + \"patch\" + i + \".xp3\")) x(); else break; }\n";
const CONFIG: &str = ";System.title = \"静かな町\";\n;global.ignoreCR = true;\n;marginL = 8;\n;marginR = 8;\n;mw = 640-32;   // width\n;defaultFontSize = 24;\n";
const KS: &str = "; заметка\n[macro name=\"lr\"][l][r][endmacro]\n*start|第一章\n[cm]\n【アリス】\n\t「古い[ruby text=\"かぎ\"]鍵を[font color=0xff0000]見つけた[resetfont]。」[l]もう夜だ。[lr]\n@bgm storage=\"night\"\n[name text=\"ボブ\"]帰ろう。[p]\n誰もいない。\n[link target=*a]はい[endlink][r]\n[button graphic=\"yes\" text=\"もう 一度\"]\n[iscript]\nvar a = \"触るな\";\n[endscript]\n";

fn adler(d: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for x in d {
        a = (a + *x as u32) % 65521;
        b = (b + a) % 65521;
    }
    b << 16 | a
}
/// Архив без сжатия, а `key` портит данные так же, как это делают плагины защиты.
fn xp3(base: &[u8], list: &[(&str, Vec<u8>)], key: u8) -> Vec<u8> {
    let chunk = |n: &str, d: Vec<u8>| [n.as_bytes().to_vec(), (d.len() as u64).to_le_bytes().to_vec(), d].concat();
    let mut out = [b"XP3\r\n \n\x1a\x8b\x67\x01".to_vec(), vec![0; 8]].concat();
    let mut index = vec![];
    for (n, d) in list {
        let len = (d.len() as u64).to_le_bytes().to_vec();
        let name: Vec<u8> = n.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let info = [vec![0; 4], len.clone(), len.clone(), ((name.len() / 2) as u16).to_le_bytes().to_vec(), name].concat();
        let segm = [vec![0; 4], (out.len() as u64).to_le_bytes().to_vec(), len.clone(), len].concat();
        index.extend(chunk("File", [chunk("info", info), chunk("segm", segm), chunk("adlr", adler(d).to_le_bytes().to_vec())].concat()));
        out.extend(d.iter().map(|b| b ^ key));
    }
    let at = (out.len() as u64).to_le_bytes();
    out[11..19].copy_from_slice(&at);
    out.push(0);
    out.extend((index.len() as u64).to_le_bytes());
    out.extend(index);
    [base.to_vec(), out].concat()
}
fn sjis(s: &str) -> Vec<u8> {
    encoding_rs::SHIFT_JIS.encode(s).0.into_owned()
}
fn kag(init: &str) -> Vec<(&'static str, Vec<u8>)> {
    vec![("startup.tjs", sjis("Scripts.execStorage(\"system/Initialize.tjs\");")), ("system/Initialize.tjs", sjis(init)), ("system/Config.tjs", sjis(CONFIG)), ("scenario/First.ks", sjis(KS))]
}
fn patch(p: &Path) -> String {
    let d = Xp3::open(p).unwrap().unwrap().read("first.ks").unwrap();
    assert_eq!(d[..2], [0xff, 0xfe]);
    encoding_rs::UTF_16LE.decode(&d).0.into_owned()
}

#[test]
fn kirikiri() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    put(r, "game.exe", "MZ");
    put(r, "data.xp3", xp3(b"", &kag(INIT), 0));
    let g = detect(r).unwrap();
    assert_eq!((g.engine, g.name.as_str()), (Engine::Kirikiri, "静かな町"));
    let all = extract(&g, None).unwrap();
    let say = "「古い鍵を[font color=0xff0000]見つけた[resetfont]。」";
    let list: Vec<_> = all.iter().map(|f| (f.src.as_str(), f.who.as_str(), f.skip)).collect();
    assert_eq!(list, [("第一章", "", false), ("アリス", "", false), (say, "アリス", false), ("もう夜だ。", "アリス", false), ("ボブ", "", true), ("帰ろう。", "ボブ", false), ("誰もいない。", "", false), ("はい", "", false), ("もう 一度", "", false)]);
    let was = snap(r);
    let long = "Никого здесь нет, и только ветер гуляет по пустым комнатам старого дома, где когда-то жила большая семья";
    let tr = dict(json!({ say: "«Я нашла [font color=0xff0000]старый[resetfont] ключ»", "第一章": "Глава первая", "誰もいない。": long, "はい": "Да [нет", "もう 一度": "Ещё \"раз\"", "もう夜だ。": "*Уже ночь" }));
    kirikiri::install(&g, &tr).unwrap();
    assert!(kirikiri::installed(r));
    let t = patch(&r.join("patch.xp3"));
    assert!(t.contains("*start|Глава первая\n") && t.contains("【アリス】\n\t«Я нашла [font color=0xff0000]старый[resetfont] ключ»[l]"), "{t}");
    assert!(t.contains("text=\"Ещё 'раз'\"") && t.contains("Да [[нет[endlink]") && t.contains("var a = \"触るな\";") && t.contains("[name text=\"ボブ\"]"), "{t}");
    // Движок режет слова посередине, поэтому переносы ставим сами
    let line = t.lines().find(|l| l.contains("Никого")).unwrap();
    assert!(line.matches("[r]").count() >= 3 && line.replace("[r]", " ") == long && line.split("[r]").all(|l| l.chars().count() <= 28), "{line}");
    assert_eq!(t.lines().count(), KS.lines().count(), "номера строк те же");
    // Свой архив за игру не принимаем
    assert_eq!(extract(&g, None).unwrap().len(), all.len());
    kirikiri::install(&g, &tr).unwrap();
    assert!(!r.join("patch2.xp3").exists());
    kirikiri::uninstall(r).unwrap();
    assert_eq!(was, snap(r));
}

#[test]
fn kirikiri_patches() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    // Архив внутри exe, а рядом заплатка автора: она главнее
    let exe = xp3(&[b"MZ".to_vec(), vec![0; 62]].concat(), &kag(INIT), 0);
    put(r, "game.exe", exe);
    assert_eq!(detect(r).unwrap().engine, Engine::Kirikiri);
    put(r, "patch.xp3", xp3(b"", &[("first.ks", sjis("新しい朝だ。[p]\n"))], 0));
    let g = detect(r).unwrap();
    assert_eq!(srcs(&g), ["新しい朝だ。"]);
    let was = snap(r);
    let tr = dict(json!({ "新しい朝だ。": "Новое утро." }));
    kirikiri::install(&g, &tr).unwrap();
    assert_eq!(patch(&r.join("patch2.xp3")), "Новое утро.[p]\n");
    // На место нашего архива положили чужой: его не трогаем
    let other = xp3(b"", &[("a.ks", sjis("別の話。\n"))], 0);
    put(r, "patch2.xp3", &other);
    kirikiri::uninstall(r).unwrap();
    assert_eq!(fs::read(r.join("patch2.xp3")).unwrap(), other);
    fs::remove_file(r.join("patch2.xp3")).unwrap();
    assert_eq!(was, snap(r));
}

#[test]
fn kirikiri_refuses_honestly() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    put(r, "game.exe", "MZ");
    put(r, "data.xp3", xp3(b"", &kag(INIT), 0x5a));
    let g = detect(r).unwrap();
    assert!(extract(&g, None).unwrap_err().contains("зашифровал"));
    // Текст перемешан самим движком: это тоже решение автора
    put(r, "data.xp3", xp3(b"", &[("first.ks", b"\xfe\xfe\x01\xff\xfeabcd".to_vec())], 0));
    assert!(extract(&g, None).unwrap_err().contains("зашифровал"));
    // Игра не ищет заплатки: вставить перевод некуда
    put(r, "data.xp3", xp3(b"", &kag("var a = 1;"), 0));
    let was = snap(r);
    assert!(kirikiri::install(&g, &dict(json!({"はい": "Да"}))).unwrap_err().contains("архивы"));
    assert_eq!(was, snap(r));
    // Битый архив это ошибка, а не падение
    let mut bad = xp3(b"", &kag(INIT), 0);
    let n = bad.len();
    bad.truncate(n - 40);
    put(r, "data.xp3", bad);
    assert!(extract(&g, None).is_err());
}

#[test]
fn guard_reads_kirikiri() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    put(r, "game.exe", "MZ");
    put(r, "data.xp3", xp3(b"", &[("startup.tjs", b"// System.shellExecute(1)\nSystem.shellExecute(\"a.exe\");\n".to_vec()), ("x.exe", b"MZ".to_vec())], 0));
    let rep = ob_core::guard::check(&detect(r).unwrap());
    assert!(rep.marks.iter().any(|m| m.kind == "run" && m.line == 2 && m.count == 1));
    assert!(rep.marks.iter().any(|m| m.kind == "fake"));
}
