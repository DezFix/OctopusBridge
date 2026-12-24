//! Файлы игры и события: чтение, замена, возврат. Игры выдуманные.

use ob_core::assets::Assets;
use ob_core::detect::{Engine, Game};
use ob_core::{files, world};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn put(root: &Path, rel: &str, data: impl AsRef<[u8]>) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, data).unwrap();
}

fn game(root: &Path, engine: Engine) -> Game {
    Game { root: root.into(), start: root.join("Game.exe"), engine, label: String::new(), name: String::new() }
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n0123456789abcdef";

fn locked(data: &[u8]) -> Vec<u8> {
    let mut v = b"RPGMV\0\0\0\0\x03\x01\0\0\0\0\0".to_vec();
    v.extend(data.iter().enumerate().map(|(i, b)| if i < 16 { b ^ (i as u8 * 17) } else { *b }));
    v
}

#[test]
fn theora_clip() {
    // Полсекунды красного, потом синего. Размер не кратен 16, как и у настоящих роликов
    let d = include_bytes!("data/clip.ogv");
    let mut m = ob_core::video::Movie::open(d).unwrap();
    assert_eq!((m.width, m.height, m.fps, m.frames()), (50, 34, 8.0, 8));
    assert!(m.sound.starts_with(b"OggS") && m.sound.len() < d.len());
    let mut mean = |n| m.planes(n).unwrap().map(|p| p.iter().map(|b| *b as u32).sum::<u32>() / p.len() as u32);
    // Вперёд, назад и тот же кадр ещё раз
    let list = [0, 7, 1, 1, 5, 99].map(|n| mean(n)[1] > 160);
    assert_eq!(list, [false, true, false, false, true, true]);
    let j = m.jpeg(3).unwrap();
    assert!(j.starts_with(&[0xff, 0xd8]) && j.ends_with(&[0xff, 0xd9]));
    // Испорченный файл это понятная ошибка, а не падение
    assert!(ob_core::video::Movie::open(b"not a clip").is_err());
    for i in (0..d.len()).step_by(37) {
        let mut x = d.to_vec();
        x[i] ^= 0x5a;
        if let Ok(mut m) = ob_core::video::Movie::open(&x) {
            (0..m.frames().min(20)).for_each(|n| drop(m.jpeg(n)));
        }
        drop(ob_core::video::Movie::open(&d[..i]));
    }
}

#[test]
fn encrypted_files() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    let key: String = (0..16).map(|i| format!("{:02x}", i * 17)).collect();
    put(r, "www/data/System.json", json!({"encryptionKey": key}).to_string());
    put(r, "www/js/rpg_core.js", "");
    put(r, "www/js/plugins.js", "");
    put(r, "www/img/pictures/a.rpgmvp", locked(PNG));
    put(r, "www/audio/se/b.ogg", "sound");
    put(r, "www/save/file1.rpgsave", "x");
    let a = Assets::open(&game(r, Engine::Rpgm));
    let list = a.list();
    assert_eq!(list.iter().map(|i| i.path.as_str()).collect::<Vec<_>>(), ["audio/se/b.ogg", "data/System.json", "img/pictures/a.rpgmvp", "js/plugins.js", "js/rpg_core.js"]);
    assert_eq!((list[0].kind, list[2].kind), ("audio", "image"));
    assert_eq!(a.read("img/pictures/a.rpgmvp", None).unwrap(), PNG);
    assert!(a.plain("audio/se/b.ogg", None).is_some() && a.plain("img/pictures/a.rpgmvp", None).is_none());
    assert!(a.read("../Game.exe", None).is_err() && a.read("img/../../../x", None).is_err());
    // Замена шифруется так же, как было, а возврат точен до байта
    let new = [PNG, b"new"].concat();
    a.replace("img/pictures/a.rpgmvp", None, new.clone()).unwrap();
    a.replace("img/pictures/a.rpgmvp", None, new.clone()).unwrap();
    assert_eq!(fs::read(r.join("www/img/pictures/a.rpgmvp")).unwrap(), locked(&new));
    assert_eq!(a.read("img/pictures/a.rpgmvp", None).unwrap(), new);
    assert_eq!(a.original("img/pictures/a.rpgmvp", None).unwrap(), PNG, "правим от исходной");
    assert_eq!(a.original("audio/se/b.ogg", None).unwrap(), b"sound");
    assert!(a.list()[2].changed);
    a.restore("img/pictures/a.rpgmvp").unwrap();
    assert_eq!(fs::read(r.join("www/img/pictures/a.rpgmvp")).unwrap(), locked(PNG));
    assert!(!a.list()[2].changed);
    assert!(a.replace("data/System.json", None, vec![1]).is_err() && a.restore("audio/se/b.ogg").is_err());
}

fn archive(name: &str, data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let off = 40usize;
    let mut p = vec![0x80, 2, b'}', b'X'];
    p.extend((name.len() as u32).to_le_bytes());
    p.extend(name.as_bytes());
    p.extend([b']', b'J']);
    p.extend((off as u32).to_le_bytes());
    p.push(b'J');
    p.extend((data.len() as u32).to_le_bytes());
    p.extend([0x86, b'a', b's', b'.']);
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::fast());
    z.write_all(&p).unwrap();
    let mut out = format!("RPA-3.0 {:016x} 00000000\n", off + data.len()).into_bytes();
    out.resize(off, b' ');
    out.extend(data);
    out.extend(z.finish().unwrap());
    out
}

#[test]
fn renpy_archive_files() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    put(r, "game/images.rpa", archive("images/bg.png", PNG));
    put(r, "game/gui/x.png", PNG);
    let a = Assets::open(&game(r, Engine::Renpy));
    let find = |a: &Assets| a.list().into_iter().find(|i| i.path == "images/bg.png").unwrap();
    assert_eq!((a.list().len(), find(&a).pack.as_deref()), (2, Some("images.rpa")));
    assert_eq!(a.read("images/bg.png", Some("images.rpa")).unwrap(), PNG);
    let before = fs::read(r.join("game/images.rpa")).unwrap();
    let was = a.read("images/bg.png", Some("images.rpa")).unwrap();
    a.replace("images/bg.png", Some("images.rpa"), b"new".to_vec()).unwrap();
    assert_eq!((a.original("images/bg.png", None).unwrap(), a.read("images/bg.png", None).unwrap()), (was, b"new".to_vec()));
    assert!(a.replace("../x.png", Some("images.rpa"), b"new".to_vec()).is_err());
    assert!(find(&a).pack.is_none() && find(&a).changed);
    assert_eq!(a.read("images/bg.png", None).unwrap(), b"new");
    // Возврат убирает файл из папки, и снова работает архив
    a.restore("images/bg.png").unwrap();
    assert!(!r.join("game/images/bg.png").exists() && find(&a).pack.is_some());
    assert_eq!(fs::read(r.join("game/images.rpa")).unwrap(), before);
}

#[test]
fn twine_shows_only_media() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "pic.png", PNG);
    put(d.path(), "passwords.txt", "x");
    assert_eq!(Assets::open(&game(d.path(), Engine::Twine)).list().len(), 1);
}

#[test]
fn events_edit_and_restore() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    let end = json!({"code": 0, "indent": 0, "parameters": []});
    let ev = |id: u32, x: u32| json!({"id": id, "name": "E", "x": x, "y": 0, "pages": [{"list": [end]}]});
    let map = json!({"tilesetId": 1, "width": 2, "height": 1, "data": [0], "scale": 0.5, "events": [null, ev(1, 0)]});
    put(r, "data/Map001.json", format!("\u{feff}{map}"));
    put(r, "data/MapInfos.json", json!([null, {"id": 1, "name": "A", "order": 2, "parentId": 2}, {"id": 2, "name": "B", "order": 1, "parentId": 0}]).to_string());
    put(r, "data/Tilesets.json", json!([null, {"tilesetNames": ["T"], "flags": [16]}]).to_string());
    put(r, "data/System.json", json!({"switches": ["", "S"], "variables": [""]}).to_string());
    put(r, "data/CommonEvents.json", json!([null, {"id": 1, "name": "C", "list": [end]}]).to_string());
    let was = fs::read(r.join("data/Map001.json")).unwrap();
    assert_eq!(world::maps(r).unwrap(), [json!({"id": 2, "name": "B", "depth": 0}), json!({"id": 1, "name": "A", "depth": 1})]);
    assert_eq!(world::map(r, 1).unwrap()["sheets"], json!(["T"]));
    assert_eq!(world::names(r)["commons"], json!([[1, "C", null]]));

    world::save_event(r, 1, 1, ev(1, 1)).unwrap();
    world::save_event(r, 1, 2, ev(2, 0)).unwrap();
    world::save_event(r, 1, 1, Value::Null).unwrap();
    let now = world::map(r, 1).unwrap();
    assert_eq!((&now["map"]["events"], &now["changed"], &now["map"]["scale"]), (&json!([null, null, ev(2, 0)]), &json!(true), &json!(0.5)));
    // Кривое событие уронило бы игру: такое не пишем
    for bad in [json!({"id": 2, "x": 0, "y": 0, "pages": []}), json!({"id": 2, "x": 0, "y": 0, "pages": [{"list": []}]}), ev(3, 0)] {
        assert!(world::save_event(r, 1, 2, bad).is_err());
    }
    assert!(world::save_event(r, 1, 9, ev(9, 0)).is_err() && world::save_event(r, 0, 1, Value::Null).is_err());
    world::save_event(r, 0, 1, json!({"id": 1, "name": "C2", "list": [end]})).unwrap();
    assert_eq!(world::map(r, 0).unwrap()["events"][1]["name"], "C2");
    ob_core::assets::restore(&world::file(r, 1)).unwrap();
    assert_eq!(fs::read(r.join("data/Map001.json")).unwrap(), was);
    assert!(files::read_backup(&world::file(r, 1)).is_err());
}

#[test]
fn guard_renpy_and_twine() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    let g = game(r, Engine::Renpy);
    put(r, "game/script.rpy", "label start:\n    e \"The subprocess is dead.\"\n");
    put(r, "renpy/common/x.py", "import subprocess");
    put(r, "lib/windows/tool.exe", "MZ");
    put(r, "Game.exe", "MZ");
    ob_core::renpy::install(r, Some((5000, "t")), "ru", None, None).unwrap();
    let clean = ob_core::guard::check(&g);
    assert!(clean.marks.is_empty() && clean.scripts == 1, "{:?}", clean.marks);
    put(r, "game/a.rpa", archive("mods/net.rpy", b"init python:\n    import socket\n"));
    put(r, "game/broken.rpa", "XXX");
    let got = ob_core::guard::check(&g);
    assert_eq!(got.marks.iter().map(|m| (m.kind, m.file.as_str(), m.line, m.level)).collect::<Vec<_>>(), [("net", "a.rpa: mods/net.rpy", 2, 1)]);
    assert_eq!(got.unread, 1);

    // Рядом с html лежат чужие файлы, их не трогаем и не считаем
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "story.html", "<script>new WebSocket('wss://site.example')</script>");
    put(t.path(), "private.bat", "x");
    let g = Game { start: t.path().join("story.html"), ..game(t.path(), Engine::Twine) };
    let got = ob_core::guard::check(&g);
    assert_eq!((got.marks.len(), got.marks[0].kind, got.files), (1, "net", 0));
}
