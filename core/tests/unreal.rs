//! Unreal Engine на выдуманных архивах. Собирает их сам тест, а не код программы.

use ob_core::detect::{detect, Engine, Game};
use ob_core::{extract, files, gaps, langs, mask, unreal};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

fn put(root: &Path, name: &str, data: impl AsRef<[u8]>) {
    let p = root.join(name);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, data).unwrap();
}
fn snap(root: &Path) -> HashMap<PathBuf, Vec<u8>> {
    files::walk(root).into_iter().map(|p| (p.clone(), fs::read(p).unwrap())).collect()
}
fn dict(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}
fn text(s: &str) -> Vec<u8> {
    if s.is_empty() {
        return vec![0; 4];
    }
    if s.is_ascii() {
        return [&(s.len() as i32 + 1).to_le_bytes()[..], s.as_bytes(), &[0]].concat();
    }
    let w: Vec<u16> = s.encode_utf16().chain([0]).collect();
    [(-(w.len() as i32)).to_le_bytes().to_vec(), w.iter().flat_map(|c| c.to_le_bytes()).collect()].concat()
}

const LOCRES: [u8; 16] = [0x0E, 0x14, 0x74, 0x75, 0x67, 0x4A, 0x03, 0xFC, 0x4A, 0x15, 0x90, 0x9D, 0xC3, 0x37, 0x7F, 0x1B];
const LOCMETA: [u8; 16] = [0x4F, 0xEE, 0x4C, 0xA1, 0x68, 0x48, 0x55, 0x83, 0x6C, 0x4C, 0x46, 0xBD, 0x70, 0xDA, 0x50, 0x7C];

/// (группа, ключ, номер строки).
type Use = (&'static str, &'static str, u32);

fn locres(version: u8, lines: &[&str], uses: &[Use]) -> Vec<u8> {
    let mut body = vec![];
    if version >= 2 {
        body.extend((uses.len() as u32).to_le_bytes());
    }
    let mut groups: Vec<&str> = uses.iter().map(|u| u.0).collect();
    groups.dedup();
    body.extend((groups.len() as u32).to_le_bytes());
    for g in groups {
        let own: Vec<&Use> = uses.iter().filter(|u| u.0 == g).collect();
        if version >= 2 {
            body.extend(77u32.to_le_bytes());
        }
        body.extend(text(g));
        body.extend((own.len() as u32).to_le_bytes());
        for (_, key, i) in own {
            if version >= 2 {
                body.extend(88u32.to_le_bytes());
            }
            body.extend(text(key));
            body.extend(99u32.to_le_bytes());
            body.extend(if version >= 1 { i.to_le_bytes().to_vec() } else { text(lines[*i as usize]) });
        }
    }
    if version == 0 {
        return body;
    }
    let mut out = LOCRES.to_vec();
    out.push(version);
    out.extend((25 + body.len() as u64).to_le_bytes());
    out.extend(body);
    out.extend((lines.len() as u32).to_le_bytes());
    for (i, l) in lines.iter().enumerate() {
        out.extend(text(l));
        if version >= 2 {
            out.extend((uses.iter().filter(|u| u.2 == i as u32).count() as u32).to_le_bytes());
        }
    }
    out
}

/// Строки файла перевода по порядку: читает сам тест.
fn lines(d: &[u8]) -> Vec<String> {
    let num = |at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap());
    let mut at = u64::from_le_bytes(d[17..25].try_into().unwrap()) as usize;
    let n = num(at);
    at += 4;
    (0..n)
        .map(|_| {
            let len = num(at) as i32;
            at += 4;
            let s = if len >= 0 {
                at += len as usize;
                String::from_utf8(d[at - len as usize..at].to_vec()).unwrap()
            } else {
                let size = len.unsigned_abs() as usize * 2;
                at += size;
                String::from_utf16(&d[at - size..at].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).unwrap()
            };
            at += if d[16] >= 2 { 4 } else { 0 };
            s.trim_end_matches('\0').to_string()
        })
        .collect()
}

fn sha1(d: &[u8]) -> Vec<u8> {
    // Сумма проверена отдельно на известных примерах, здесь её берём из готового архива
    let p = unreal::pack(&[("a".into(), d.to_vec())], unreal::Version { major: 3, early: false });
    p[28..48].to_vec()
}

#[derive(Clone, Copy, PartialEq)]
enum How {
    Plain,
    Zlib,
    Oodle,
    Secret,
}

/// Архив, как его пишет движок. Сжатые файлы режутся на куски по 64 байта.
fn pak(major: u32, early: bool, how: How, mount: &str, list: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut index, mut short) = (b"some other data".to_vec(), vec![], vec![]);
    let mut at_short = vec![];
    for (name, d) in list {
        let offset = out.len() as u64;
        let parts: Vec<Vec<u8>> = match how {
            How::Plain | How::Secret => vec![],
            _ => d
                .chunks(64)
                .map(|c| {
                    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
                    z.write_all(c).unwrap();
                    z.finish().unwrap()
                })
                .collect(),
        };
        let packed = if parts.is_empty() { d.clone() } else { parts.concat() };
        // Новые архивы называют способы сжатия сами, у старых номера постоянные
        let method: u32 = match how {
            How::Plain | How::Secret => 0,
            How::Zlib if major >= 8 => 2,
            How::Zlib => 1,
            _ => if major >= 8 { 1 } else { 4 },
        };
        let head = 24 + if early { 1 } else { 4 } + 20 + if method > 0 { 4 + 16 * parts.len() as u64 } else { 0 } + 5;
        let record = |offset: u64, base: u64| {
            let mut r: Vec<u8> = [offset, packed.len() as u64, d.len() as u64].iter().flat_map(|n| n.to_le_bytes()).collect();
            r.extend(if early { vec![method as u8] } else { method.to_le_bytes().to_vec() });
            r.extend(sha1(&packed));
            if method > 0 {
                r.extend((parts.len() as u32).to_le_bytes());
                let mut at = head + if major < 5 { base } else { 0 };
                for p in &parts {
                    r.extend(at.to_le_bytes());
                    at += p.len() as u64;
                    r.extend(at.to_le_bytes());
                }
            }
            r.push((how == How::Secret) as u8);
            r.extend(if method > 0 { 64u32 } else { 0 }.to_le_bytes());
            r
        };
        out.extend(record(0, offset));
        out.extend(&packed);
        index.extend(text(name));
        index.extend(record(offset, offset));
        at_short.push(short.len() as u32);
        let mut bits = 0b111u32 << 29 | method << 23 | ((how == How::Secret) as u32) << 22 | (parts.len() as u32) << 6;
        if method > 0 {
            bits |= 0x3f;
        }
        short.extend(bits.to_le_bytes());
        if method > 0 {
            short.extend(64u32.to_le_bytes());
        }
        short.extend((offset as u32).to_le_bytes());
        short.extend((d.len() as u32).to_le_bytes());
        if method > 0 {
            short.extend((packed.len() as u32).to_le_bytes());
            if parts.len() > 1 {
                parts.iter().for_each(|p| short.extend((p.len() as u32).to_le_bytes()));
            }
        }
    }
    let count = (list.len() as u32).to_le_bytes();
    let mut head = [text(mount), count.to_vec()].concat();
    if major < 10 {
        head.extend(index);
    } else {
        let mut tree = count.to_vec();
        for ((name, _), at) in list.iter().zip(&at_short) {
            let (dir, file) = name.rsplit_once('/').unwrap();
            tree.extend([text(&format!("{dir}/")), 1u32.to_le_bytes().to_vec(), text(file), at.to_le_bytes().to_vec()].concat());
        }
        let at = out.len() as u64;
        out.extend(&tree);
        head.extend([0; 12]);
        head.extend([&1u32.to_le_bytes()[..], &at.to_le_bytes(), &(tree.len() as u64).to_le_bytes(), &[0; 20]].concat());
        head.extend((short.len() as u32).to_le_bytes());
        head.extend(short);
        head.extend([0; 4]);
    }
    let at = out.len() as u64;
    out.extend(&head);
    if major >= 7 {
        out.extend([0; 16]);
    }
    if major >= 4 {
        out.push(0);
    }
    out.extend([&0x5A6F12E1u32.to_le_bytes()[..], &major.to_le_bytes(), &at.to_le_bytes(), &(head.len() as u64).to_le_bytes(), &sha1(&head)].concat());
    if major == 9 {
        out.push(0);
    }
    if major >= 8 {
        for n in &["Oodle", "Zlib", "", "", ""][..if early { 4 } else { 5 }] {
            let mut b = n.as_bytes().to_vec();
            b.resize(32, 0);
            out.extend(b);
        }
    }
    out
}

const EN: &str = "Harbor/Content/Localization/Game/en/Game.locres";
const DE: &str = "Harbor/Content/Localization/Game/de/Game.locres";
const LINES: [&str; 5] = ["Open the old door", "You have {Coins} coins", "First line\r\nSecond line", "Привет, <Red>мир</>", "T_Door_01"];
const USES: [Use; 6] = [("", "k1", 0), ("", "k2", 1), ("Menu", "k3", 2), ("Menu", "k4", 0), ("0123456789ABCDEF0123456789ABCDEF", "k5", 3), ("0123456789ABCDEF0123456789ABCDEF", "k6", 4)];

fn stuff(version: u8) -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (EN, locres(version, &LINES, &USES)),
        (DE, locres(version, &["Alte Tür"], &[("", "k1", 0)])),
        ("Harbor/Content/Localization/Game/Game.locmeta", [&LOCMETA[..], &[0], &text("en"), &text("en/Game.locres")].concat()),
        ("Engine/Content/Localization/Engine/en/Engine.locres", locres(version, &["Engine words"], &[("", "e", 0)])),
        ("Harbor/Content/Maps/Start.umap", b"map".to_vec()),
    ]
}

fn game(data: Vec<u8>) -> (tempfile::TempDir, Game) {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "Harbor.exe", "MZ");
    let name: Vec<u8> = "++UE4+Release-4.27".encode_utf16().flat_map(u16::to_le_bytes).collect();
    put(t.path(), "Harbor/Binaries/Win64/Harbor-Win64-Shipping.exe", [b"MZ".to_vec(), vec![7; 9000], name].concat());
    put(t.path(), "Harbor/Content/Paks/Harbor-WindowsNoEditor.pak", data);
    let g = detect(t.path()).unwrap();
    (t, g)
}

fn ours(r: &Path) -> PathBuf {
    r.join("Harbor/Content/Paks/OctopusBridge_999_P.pak")
}

#[test]
fn finds_the_game() {
    let (t, g) = game(pak(11, false, How::Zlib, "../../../", &stuff(3)));
    assert_eq!((g.engine, g.label.as_str(), g.name.as_str()), (Engine::Unreal, "Unreal Engine 4.27", "Harbor"));
    assert_eq!(g.start, t.path().join("Harbor.exe"));
    let deep = t.path().join("Harbor/Binaries/Win64/Harbor-Win64-Shipping.exe");
    let d = detect(&deep).unwrap();
    assert_eq!((d.root.as_path(), d.start), (t.path(), deep));
    let l = langs(&g);
    assert_eq!(l.iter().map(|l| (l.code.as_str(), l.now)).collect::<Vec<_>>(), [("de", false), ("en", true)]);
    assert_eq!(gaps(&g), 0);
}

#[test]
fn every_version_reads_and_translates() {
    for (major, early) in [(3, false), (4, false), (5, false), (7, false), (8, true), (8, false), (9, false), (10, false), (11, false), (12, false)] {
        for how in [How::Plain, How::Zlib] {
            for version in [1, 2, 3] {
                let (t, g) = game(pak(major, early, how, "../../../", &stuff(version)));
                let was = snap(t.path());
                let all = extract(&g, None).unwrap();
                let got: Vec<(&str, &str, bool)> = all.iter().map(|f| (f.src.as_str(), f.place.as_str(), f.skip)).collect();
                let want = [
                    (LINES[0], "Game", false),
                    (LINES[1], "Game", false),
                    ("First line\nSecond line", "Game: Menu", false),
                    (LINES[0], "Game: Menu", false),
                    (LINES[3], "Game", false),
                    (LINES[4], "Game", true),
                ];
                assert_eq!(got, want, "{major} {version}");
                let tr = dict(json!({"Open the old door": "Открой старую дверь", "First line\nSecond line": "Раз\nДва", "You have {Coins} coins": "Coins: {Coins}"}));
                unreal::install(&g, &tr, None).unwrap();
                assert!(unreal::installed(t.path()));
                let p = unreal::Pak::open(&ours(t.path())).unwrap();
                assert_eq!(p.version.major, match major { 9 | 10 => 8, 12 => 11, v => v });
                assert_eq!(p.version.early, early);
                assert_eq!(p.names().collect::<Vec<_>>(), [EN]);
                let new = p.read(EN).unwrap();
                assert_eq!(lines(&new), ["Открой старую дверь", "Coins: {Coins}", "Раз\r\nДва", LINES[3], LINES[4]]);
                // Всё до строк осталось байт в байт: по этим суммам движок ищет ключи
                let old = locres(version, &LINES, &USES);
                let body = u64::from_le_bytes(old[17..25].try_into().unwrap()) as usize;
                assert_eq!(new[..body], old[..body]);
                // Повторный поиск видит игру, а не наш перевод
                assert_eq!(extract(&g, None).unwrap(), all);
                unreal::uninstall(t.path()).unwrap();
                assert_eq!(snap(t.path()), was, "{major}: следы после удаления");
            }
        }
    }
}

#[test]
fn oldest_text_file() {
    let (t, g) = game(pak(4, false, How::Plain, "../../../Harbor/", &[("Content/Localization/Game/en/Game.locres", locres(0, &["One", "Two"], &[("", "a", 0), ("", "b", 1)]))]));
    assert_eq!(extract(&g, None).unwrap().iter().map(|f| f.src.as_str()).collect::<Vec<_>>(), ["One", "Two"]);
    unreal::install(&g, &dict(json!({"One": "Один"})), None).unwrap();
    let new = unreal::Pak::open(&ours(t.path())).unwrap().read(EN).unwrap();
    assert_eq!(new, locres(0, &["Один", "Two"], &[("", "a", 0), ("", "b", 1)]));
}

#[test]
fn chosen_language_and_patches() {
    let (t, g) = game(pak(11, false, How::Zlib, "../../../", &stuff(3)));
    assert_eq!(extract(&g, Some("de")).unwrap()[0].src, "Alte Tür");
    unreal::install(&g, &dict(json!({"Alte Tür": "Старая дверь"})), Some("de")).unwrap();
    assert_eq!(unreal::Pak::open(&ours(t.path())).unwrap().names().collect::<Vec<_>>(), [DE]);
    // Смена языка не оставляет прежний
    unreal::install(&g, &dict(json!({"Open the old door": "Дверь"})), Some("en")).unwrap();
    assert_eq!(unreal::Pak::open(&ours(t.path())).unwrap().names().collect::<Vec<_>>(), [EN]);
    // Заплатка автора важнее, и десятая новее второй
    for (n, s) in [("Harbor_2_P.pak", "Second"), ("Harbor_10_P.pak", "Tenth")] {
        put(t.path(), &format!("Harbor/Content/Paks/{n}"), pak(11, false, How::Plain, "../../../", &[(EN, locres(3, &[s], &[("", "k1", 0)]))]));
    }
    assert_eq!(extract(&g, Some("en")).unwrap()[0].src, "Tenth");
    // Переводить больше нечего: нашего архива быть не должно
    unreal::install(&g, &dict(json!({"Nothing": "Ничего"})), Some("en")).unwrap();
    assert!(!unreal::installed(t.path()));
}

#[test]
fn says_why_not() {
    let why = |d| extract(&game(d).1, None).unwrap_err();
    assert!(why(pak(11, false, How::Oodle, "../../../", &stuff(3))).contains("Oodle"));
    assert!(why(pak(7, false, How::Oodle, "../../../", &stuff(3))).contains("Oodle"));
    assert!(why(pak(8, false, How::Secret, "../../../", &stuff(3))).contains("зашифровал"));
    assert!(why(pak(11, false, How::Plain, "../../../", &[("Harbor/Content/a.uasset", vec![1])])).contains("нет файлов перевода"));
    for major in [11, 12] {
        let mut locked = pak(major, false, How::Plain, "../../../", &stuff(3));
        let n = locked.len();
        locked[n - 221 + 16] = 1;
        assert!(why(locked).contains("зашифровал"), "{major}");
    }
    assert!(why(b"not a pak".to_vec()).contains("незнаком"));
    let (t, _) = game(pak(11, false, How::Plain, "../../../", &stuff(3)));
    put(t.path(), "Harbor/Content/Paks/Harbor-WindowsNoEditor.sig", "x");
    assert!(detect(t.path()).unwrap_err().contains("подписаны"));
    fs::create_dir(t.path().join("EasyAntiCheat")).unwrap();
    assert!(detect(t.path()).unwrap_err().contains("античит"));
}

#[test]
fn damaged_files_do_not_crash() {
    for (major, how) in [(4, How::Zlib), (11, How::Zlib), (11, How::Plain)] {
        let good = pak(major, false, how, "../../../", &stuff(3));
        let (t, g) = game(good.clone());
        let p = t.path().join("Harbor/Content/Paks/Harbor-WindowsNoEditor.pak");
        for i in (0..good.len()).step_by(29) {
            let mut bad = good.clone();
            bad[i] ^= 0xff;
            fs::write(&p, &bad).unwrap();
            let _ = extract(&g, None);
            fs::write(&p, &good[..i]).unwrap();
            let _ = extract(&g, None);
        }
    }
}

#[test]
fn codes_survive() {
    for (s, words) in [("You have {Coins} coins", "You have coins"), ("<Red>Stop</> now", "Stop now"), ("{N} {N}|plural(one=day,other=days) left", "left"), ("Get <img id=\"key\"/> now", "Get now"), ("One\nTwo", "OneTwo"), ("50% sure", "50% sure")] {
        assert_eq!(mask::strip("unreal", s).split_whitespace().collect::<Vec<_>>().join(" "), words);
        let m = mask::mask("unreal", s);
        assert_eq!(mask::unmask(&m, &m.text).as_deref(), Some(s));
    }
}
