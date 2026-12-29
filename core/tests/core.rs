//! Проверки ядра на выдуманных играх: настоящие не нужны.

use ob_core::detect::{detect, Engine};
use ob_core::project::{self, Project, Status};
use ob_core::{lang, translate, bridge, extract, mask, renpy, rpgm, twine, Found};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};

fn put(root: &Path, rel: &str, data: impl AsRef<[u8]>) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, data).unwrap();
}

/// Снимок папки: откат обязан вернуть её точь-в-точь.
fn snap(root: &Path) -> BTreeSet<(String, Vec<u8>)> {
    ob_core::files::walk(root)
        .iter()
        .map(|p| (p.strip_prefix(root).unwrap().display().to_string(), fs::read(p).unwrap()))
        .collect()
}

fn srcs(v: &[Found]) -> Vec<&str> {
    v.iter().map(|f| f.src.as_str()).collect()
}

fn round(engine: &str, src: &str, f: impl Fn(&str) -> String) -> Option<String> {
    let m = mask::mask(engine, src);
    mask::unmask(&m, &f(&m.text))
}

#[test]
fn mask_keeps_codes() {
    let same = |s: &str| s.to_string();
    for (e, s) in [
        ("rpgmaker", r"\C[2]Hello\C[0], \N[1]! Take %1 gold \I[5]"),
        ("rpgmaker", r"\n<Harold>Good morning\!"),
        ("renpy", "{b}Hi{/b}, [player.name!t]! [[ok] {{x}} & <3"),
        ("renpy", "[items[0]] is yours{w=1.0}{nw}"),
        ("twine", "  You have %1 coins & more "),
    ] {
        assert_eq!(round(e, s, same).as_deref(), Some(s), "{s}");
    }
}

#[test]
fn mask_rejects_lost_and_doubled_codes() {
    let s = r"Hi \N[1], bye";
    assert_eq!(round("rpgmaker", s, |_| "Привет, пока".into()), None);
    assert_eq!(round("rpgmaker", s, |_| "<x0/> и <x0/>".into()), None);
    assert_eq!(round("rpgmaker", s, |_| "<x7/>".into()), None);
    assert_eq!(round("rpgmaker", s, |_| "Привет, < x0 />, пока".into()).unwrap(), r"Привет, \N[1], пока");
}

#[test]
fn mask_repairs_spaces_and_joins_lines() {
    assert_eq!(round("renpy", "Hi, [name]!", |_| "Привет,<x0/> !".into()).unwrap(), "Привет, [name]!");
    assert_eq!(round("rpgmaker", r"a \C[2]key\C[0] now", |_| "этот <x0/> ключ <x1/> тут".into()).unwrap(), r"этот \C[2]ключ\C[0] тут");
    assert_eq!(round("rpgmaker", r"これは\C[2]鍵です", |_| "Это <x0/> ключ".into()).unwrap(), r"Это \C[2] ключ");
    assert_eq!(round("rpgmaker", "Heals 50 HP.", |_| "Лечит 50 <x0/>.".into()).unwrap(), "Лечит 50 HP.");
    assert!(mask::same_codes("rpgmaker", "Heals 50 HP.", "Лечит 50 ОЗ."));
    assert_eq!(mask::mask("rpgmaker", "one two\nthree").text, "one two three");
    assert_eq!(mask::mask("rpgmaker", "これは\n本です").text, "これは本です");
}

#[test]
fn glossary_terms() {
    let g = vec![("Ann".to_string(), "Аня".to_string()), ("塔".into(), "Башня".into())];
    let mut m = mask::mask("rpgmaker", r"Ann saw \C[1]Anna\C[0], Ann.");
    m.terms(&g);
    assert_eq!(m.text, "<x2/> saw <x0/>Anna<x1/>, <x3/>.");
    assert_eq!(mask::unmask(&m, "<x2/> видела <x0/>Анну<x1/>, <x3/>.").unwrap(), r"Аня видела \C[1]Анну\C[0], Аня.");
    let mut m = mask::mask("rpgmaker", "塔");
    m.terms(&g);
    assert!(m.is_empty());
    assert_eq!(mask::unmask(&m, &m.text).unwrap(), "Башня");
}

#[test]
fn code_only_is_not_sent() {
    assert!(mask::mask("rpgmaker", r"\C[2]\I[5]").is_empty());
    assert!(mask::mask("renpy", "{w}...").is_empty());
}

#[test]
fn project_keeps_edits_and_file() {
    let d = tempfile::tempdir().unwrap();
    let mut p = Project::load(d.path(), "renpy", "ru").unwrap();
    p.merge(vec![Found::new("Hello [name]", "Реплика"), Found::new("Bye", "Реплика"), Found::new("Bye", "Выбор")]);
    assert_eq!(p.entries.len(), 2);
    assert_eq!(p.edit(0, "Привет".into()).unwrap(), Status::Broken);
    assert_eq!(p.edit(0, "Привет [name]".into()).unwrap(), Status::Edited);
    assert_eq!(p.set_machine(0, "Здравствуй [name]".into()), Status::Edited);
    p.set_machine(1, "Пока".into());
    p.save(d.path()).unwrap();
    let mut q = Project::load(d.path(), "renpy", "ru").unwrap();
    assert_eq!(q.entries, p.entries);
    assert!(q.merge(vec![Found::new("Bye", "")]).is_empty());
    assert_eq!(q.dict().len(), 2);
    // Повреждённый файл не затираем пустым
    fs::write(project::path(d.path(), "ru"), "{").unwrap();
    assert!(Project::load(d.path(), "renpy", "ru").is_err());
}

fn rpg(root: &Path, www: &str) {
    put(root, "Game.exe", "");
    put(root, "unins000.exe", "");
    put(root, &format!("{www}js/{}", if www.is_empty() { "rmmz_core.js" } else { "rpg_core.js" }), "");
    put(root, &format!("{www}js/plugins.js"), "// Generated\nvar $plugins =\n[\n{\"name\":\"A\",\"status\":true,\"description\":\"a ] b\",\"parameters\":{\"x\":\"[1]\"}}\n];\n");
    let cmd = |c: i64, p: Value| json!({"code": c, "indent": 0, "parameters": p});
    put(root, &format!("{www}data/System.json"), json!({"gameTitle": "Test", "currencyUnit": "Gold", "elements": ["", "Fire"],
        "terms": {"basic": ["Level"], "commands": ["Fight", null], "params": ["Max HP"], "messages": {"actionFailure": "No effect on %1!"}}}).to_string());
    put(root, &format!("{www}data/Items.json"), json!([null, {"id": 1, "name": "Potion", "description": "Heals 50 HP.", "note": "<secret:note>"}]).to_string());
    put(root, &format!("{www}data/Map001.json"), json!({"displayName": "Village", "events": [null, {"pages": [{"list": [
        cmd(101, json!(["", 0, 0, 2, "Old man"])), cmd(401, json!(["Welcome to the"])), cmd(401, json!(["village."])),
        cmd(102, json!([["Yes", "No"], 1])), cmd(355, json!(["var x = 'hidden';"])), cmd(0, json!([]))]}]}]}).to_string());
}

#[test]
fn rpgmaker_full_cycle() {
    for www in ["", "www/"] {
        let d = tempfile::tempdir().unwrap();
        rpg(d.path(), www);
        let before = snap(d.path());
        let g = detect(d.path()).unwrap();
        assert_eq!((g.engine, g.name.as_str()), (Engine::Rpgm, "Test"));
        assert!(g.start.ends_with("Game.exe"));
        let v = extract(&g, None).unwrap();
        let s = srcs(&v);
        for want in ["Welcome to the\nvillage.", "Yes", "Old man", "Potion", "Heals 50 HP.", "Village", "Fight", "Fire", "No effect on %1!"] {
            assert!(s.contains(&want), "{want}");
        }
        assert!(!s.iter().any(|x| x.contains("hidden") || x.contains("secret")));
        let mut dict = serde_json::Map::new();
        dict.insert("Yes".into(), "Да </script>\u{2028}".into());
        rpgm::install(d.path(), &dict, Some("http://127.0.0.1:1/rpc/x"), "ru", None).unwrap();
        rpgm::install(d.path(), &dict, None, "ru", None).unwrap();
        let list = fs::read_to_string(d.path().join(format!("{www}js/plugins.js"))).unwrap();
        assert_eq!(list.matches("name:'OctopusBridge'").count(), 1);
        assert!(list.contains("a ] b"));
        rpgm::uninstall(d.path()).unwrap();
        assert_eq!(before, snap(d.path()), "откат байт в байт");
    }
}

#[test]
fn rpgmaker_glued_plugins() {
    // Автор склеил плагины в один файл: списка нет, их подключает сама страница
    let d = tempfile::tempdir().unwrap();
    rpg(d.path(), "www/");
    fs::remove_file(d.path().join("www/js/plugins.js")).unwrap();
    let page = "<title>\u{80cc}\u{666f}</title>\r\n<body>\r\n<script type=\"text/javascript\" src=\"js/rpg_core.js\"></script>\r\n<script type=\"text/javascript\" src=\"js/Glued.js\"></script>\r\n<script type=\"text/javascript\" src=\"js/main.js\"></script>\r\n</body>";
    put(d.path(), "www/index.html", page);
    let before = snap(d.path());
    let dict = serde_json::Map::new();
    for link in [Some("http://127.0.0.1:1/rpc/x"), None] {
        rpgm::install(d.path(), &dict, link, "ru", None).unwrap();
    }
    let t = fs::read_to_string(d.path().join("www/index.html")).unwrap();
    let at = |s: &str| t.find(s).unwrap();
    assert_eq!(t.matches("js/plugins/OctopusBridge.js").count(), 1);
    // Как и обычные плагины: движок уже готов, игра ещё не началась
    assert!(at("js/main.js") < at("js/plugins/OctopusBridge.js") && at("js/plugins/OctopusBridge.js") < at("</body>"));
    assert!(d.path().join("www/js/plugins/OctopusBridge.js").is_file());
    rpgm::uninstall(d.path()).unwrap();
    assert_eq!(before, snap(d.path()));
    assert!(!d.path().join("www/js/plugins").exists());
    rpgm::uninstall(d.path()).unwrap();
    // main.js в комментарии или не подключён вовсе: честный отказ, файлы целы
    for bad in ["<body><!-- <script src=\"js/main.js\"></script> --></body>", "<body></body>"] {
        put(d.path(), "www/index.html", bad);
        let before = snap(d.path());
        assert!(rpgm::install(d.path(), &dict, None, "ru", None).is_err());
        assert_eq!(before, snap(d.path()));
    }
}

#[test]
fn rpgmaker_unusual_pages() {
    let tag = |s: &str| format!("<script src=\"{s}\"></script>");
    let cycle = |root: &Path, page: &str| {
        let before = snap(root);
        rpgm::install(root, &Default::default(), None, "ru", None).unwrap();
        let t = fs::read_to_string(root.join(page)).unwrap();
        assert!(root.join(page).with_file_name("js").join("plugins/OctopusBridge.js").is_file());
        rpgm::uninstall(root).unwrap();
        assert_eq!(before, snap(root));
        t
    };
    // Список плагинов остался от автора, но страница его не загружает
    let d = tempfile::tempdir().unwrap();
    rpg(d.path(), "www/");
    let page = tag("js/rpg_core.js") + &tag("js/Glued.js") + &tag("js/main.js");
    put(d.path(), "www/index.html", &page);
    assert!(cycle(d.path(), "www/index.html").contains("OctopusBridge.js"));
    // Загружает: страницу не трогаем
    put(d.path(), "www/index.html", tag("js/rpg_core.js") + &tag("js/plugins.js") + &tag("js/main.js"));
    assert!(!cycle(d.path(), "www/index.html").contains("OctopusBridge.js"));
    // Файл есть, а списка в нём нет
    put(d.path(), "www/js/plugins.js", "eval('...')");
    assert!(cycle(d.path(), "www/index.html").contains("OctopusBridge.js"));
    // Главная страница названа иначе
    fs::remove_file(d.path().join("www/index.html")).unwrap();
    fs::remove_file(d.path().join("www/js/plugins.js")).unwrap();
    put(d.path(), "package.json", r#"{"main":"www/start.html"}"#);
    put(d.path(), "www/start.html", &page);
    assert!(cycle(d.path(), "www/start.html").contains("OctopusBridge.js"));
    // MZ загружает движок из main.js, поэтому нам нужно встать в ту же очередь
    let d = tempfile::tempdir().unwrap();
    rpg(d.path(), "");
    fs::remove_file(d.path().join("js/plugins.js")).unwrap();
    put(d.path(), "js/main.js", "const scriptUrls = [\"js/rmmz_core.js\", \"js/Glued.js\"];");
    put(d.path(), "index.html", tag("js/main.js"));
    let t = cycle(d.path(), "index.html");
    assert!(t.contains("async=false") && t.find("js/main.js").unwrap() < t.find("async=false").unwrap());
}

#[test]
fn read_only_game() {
    // Игры с дисков и из старых архивов бывают целиком «только для чтения»
    let d = tempfile::tempdir().unwrap();
    rpg(d.path(), "www/");
    let p = d.path().join("www/js/plugins.js");
    let lock = |on: bool| {
        let mut m = p.metadata().unwrap().permissions();
        m.set_readonly(on);
        fs::set_permissions(&p, m).unwrap();
    };
    lock(true);
    let before = snap(d.path());
    rpgm::install(d.path(), &Default::default(), None, "ru", None).unwrap();
    assert!(fs::read_to_string(&p).unwrap().contains("OctopusBridge"));
    rpgm::uninstall(d.path()).unwrap();
    assert_eq!(before, snap(d.path()));
    assert!(p.metadata().unwrap().permissions().readonly(), "пометка автора осталась");
    lock(false);
}

#[test]
fn twine_inside_app() {
    for dir in ["resources/app", "www", "package.nw"] {
        let d = tempfile::tempdir().unwrap();
        put(d.path(), "Story.exe", "");
        put(d.path(), &format!("{dir}/index.html"), "<html><head></head><tw-storydata name=\"Tale\" format=\"SugarCube\"><tw-passagedata name=\"A\">Hello there</tw-passagedata></tw-storydata></html>");
        for p in [d.path().to_path_buf(), d.path().join("Story.exe")] {
            let g = detect(&p).unwrap();
            assert_eq!((g.engine, g.name.as_str()), (Engine::Twine, "Tale"), "{dir}");
        }
    }
}

#[test]
fn renpy_odd_archives() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "Game.exe", "");
    fs::create_dir_all(d.path().join("renpy")).unwrap();
    // Автор дал архиву своё расширение, а в другом архиве файл не читается
    put(d.path(), "game/data.pak", rpa("a.rpy", b"label a:\n    \"Hello from the pack.\"\n"));
    let mut cut = rpa("b.rpy", b"label b:\n    \"Lost.\"\n");
    let at = cut.windows(8).position(|w| w == b"deadbeef").unwrap();
    cut[at] = b'0';
    put(d.path(), "game/cut.rpa", cut);
    put(d.path(), "game/broken.rpa", "RPA-3.0 zzz");
    put(d.path(), "game/c.rpy", "label c:\n    \"Hello from the file.\"\n");
    let g = detect(d.path()).unwrap();
    let v = extract(&g, None).unwrap();
    let s = srcs(&v);
    assert!(s.contains(&"Hello from the pack.") && s.contains(&"Hello from the file."));
}

#[test]
fn rpgmaker_broken_plugin_list_is_untouched() {
    let d = tempfile::tempdir().unwrap();
    rpg(d.path(), "");
    put(d.path(), "js/plugins.js", "// пусто");
    assert!(rpgm::install(d.path(), &Default::default(), None, "ru", None).is_err());
    assert_eq!(fs::read_to_string(d.path().join("js/plugins.js")).unwrap(), "// пусто");
    // Непонятный нам, но рабочий для игры список не мешает
    let odd = "var $plugins = getPlugins([1,2]); // \u{feff}";
    put(d.path(), "js/plugins.js", odd);
    rpgm::install(d.path(), &Default::default(), None, "ru", None).unwrap();
    rpgm::uninstall(d.path()).unwrap();
    assert_eq!(fs::read_to_string(d.path().join("js/plugins.js")).unwrap(), odd);
    // Запись первой сборки «Феникса»
    put(d.path(), "js/plugins.js.ob_backup", "var $plugins = [];");
    put(d.path(), "js/plugins.js", "var $plugins = [\n{\"name\":\"OctopusBridge\",\"status\":true}\n];");
    rpgm::uninstall(d.path()).unwrap();
    assert_eq!(fs::read_to_string(d.path().join("js/plugins.js")).unwrap(), "var $plugins = [];");
}

#[test]
fn rpgmaker_hidden_text() {
    for dir in ["package.nw/", "resources/app/www/"] {
        let d = tempfile::tempdir().unwrap();
        rpg(d.path(), dir);
        put(d.path(), &format!("{dir}js/rmmz_core.js"), "Utils.RPGMAKER_VERSION = \"1.8.0\";");
        let params = json!({"Menu Text": "Quests", "Align": "center", "File": "img/pictures/a", "Code": "return this.x;",
            "List": "[\"{\\\"title\\\":\\\"The lost ring\\\",\\\"id\\\":\\\"3\\\"}\"]"});
        put(d.path(), &format!("{dir}js/plugins.js"), format!("var $plugins =\n[\n{},\n{}\n];", json!({"name": "Q", "status": true, "parameters": params}), json!({"name": "Off", "status": false, "parameters": {"a": "Never shown text"}})));
        let c = |c: i64, p: Value| json!({"code": c, "parameters": p});
        put(d.path(), &format!("{dir}data/CommonEvents.json"), json!([null, {"id": 1, "name": "Gallery", "list": [
            c(355, json!(["$gameMessage.add('It\\'s a');"])), c(655, json!(["$gameMessage.add(\"secret door\"); play('se_1');"])),
            c(122, json!([1, 1, 0, 4, "'Red key'"])), c(356, json!(["D_TEXT こんにちは 24"])),
            c(357, json!(["Pop", "show", "key", {"text": "A new quest!", "x": "10"}])),
            c(401, json!(["【Rin】"])), c(401, json!(["Hello"])), c(401, json!(["there."]))]}]).to_string());
        put(d.path(), &format!("{dir}data/Quests.json"), json!([{"goal": "Find the ring", "icon": "ring_1"}]).to_string());
        put(d.path(), &format!("{dir}js/plugins/Q.js"), "load('data/Quests.json')");
        put(d.path(), &format!("{dir}data/QuestDraft.json"), json!([{"goal": "Author notes only"}]).to_string());
        put(d.path(), &format!("{dir}data/MapInfos.json"), json!([null, {"id": 1, "name": "Secret room"}]).to_string());
        let g = detect(d.path()).unwrap();
        assert_eq!(g.label, "RPG Maker MZ 1.8.0");
        let v = extract(&g, None).unwrap();
        let s = srcs(&v);
        for want in ["Quests", "The lost ring", "It's a", "secret door", "Red key", "こんにちは", "A new quest!", "Find the ring", "Secret room", "Gallery", "【Rin】\nHello\nthere."] {
            assert!(s.contains(&want), "{want}: {s:?}");
        }
        for no in ["Author notes only", "center", "img/pictures/a", "return this.x;", "Never shown text", "se_1", "ring_1", "key", "10"] {
            assert!(!s.contains(&no), "{no}");
        }
    }
}

#[test]
fn speaker_line_stays_apart() {
    assert_eq!(mask::mask("rpgmaker", "【Rin】\nHello\nthere.").text, "【Rin】<x0/>Hello there.");
    assert_eq!(mask::mask("rpgmaker", "\\C[2]Rin:\\C[0]\nHello").text, "Rin:<x0/>Hello");
    assert_eq!(mask::mask("rpgmaker", "Wait a moment\nplease").text, "Wait a moment please");
    assert_eq!(round("rpgmaker", "【リン】\nやあ", |_| "【Рин】 <x0/> Привет".into()).unwrap(), "【Рин】\nПривет");
}

const RPY: &str = r#"
define e = Character("Eileen")
default flag = "some_key"
label start:
    scene bg room
    "Plain narration."
    e "She said \"hi\" to [player]."
    e happy 'Single quotes work.'
    # "comment"
    menu:
        "Where to?"
        "Go home":
            jump home
    $ renpy.notify(_("Saved"))
screen s():
    text "Score" size 20
    textbutton "Close" action Hide("s")
"#;

/// Простейший архив RPA-3.0 с pickle протокола 2.
fn rpa(name: &str, data: &[u8]) -> Vec<u8> {
    let key: u32 = 0xdeadbeef;
    let mut out = vec![0u8; 51];
    let off = out.len() as u32;
    out.extend(data);
    let long = |v: u32| { let mut b = vec![0x8a, 5]; b.extend((v ^ key).to_le_bytes()); b.push(0); b };
    let mut p = b"\x80\x02}X".to_vec();
    p.extend((name.len() as u32).to_le_bytes());
    p.extend(name.as_bytes());
    p.extend(b"](");
    p.extend(long(off));
    p.extend(long(data.len() as u32));
    p.extend(b"U\x00tas.");
    let at = out.len();
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
    z.write_all(&p).unwrap();
    out.extend(z.finish().unwrap());
    let head = format!("RPA-3.0 {at:016x} {key:08x}\n");
    out[..head.len()].copy_from_slice(head.as_bytes());
    out
}

#[test]
fn renpy_full_cycle() {
    for archived in [false, true] {
        let d = tempfile::tempdir().unwrap();
        put(d.path(), "MyGame.exe", "");
        put(d.path(), "MyGame-32.exe", "");
        put(d.path(), "renpy/vc_version.py", "version = '8.3.7.25031702'");
        if archived {
            put(d.path(), "game/archive.rpa", rpa("script.rpy", RPY.as_bytes()));
        } else {
            put(d.path(), "game/script.rpy", RPY);
        }
        put(d.path(), "game/tl/french/script.rpy", "label x:\n    \"Bonjour tout le monde\"\n");
        let before = snap(d.path());
        let g = detect(d.path()).unwrap();
        assert_eq!((g.engine, g.label.as_str(), g.name.as_str()), (Engine::Renpy, "Ren'Py 8.3", "MyGame"));
        let v = extract(&g, None).unwrap();
        let s = srcs(&v);
        for want in ["Eileen", "Plain narration.", "She said \"hi\" to [player].", "Single quotes work.", "Where to?", "Go home", "Saved", "Score", "Close"] {
            assert!(s.contains(&want), "{archived} {want}: {s:?}");
        }
        assert!(!s.iter().any(|x| x.contains("comment") || x.contains("Bonjour") || x.contains("some_key")));
        renpy::install(d.path(), Some((5, "tok")), "ru", None, None).unwrap();
        put(d.path(), "game/ob_octopus.rpyc", "");
        put(d.path(), "game/__pycache__/ob_octopus_hook.cpython-39.pyc", "");
        let py = fs::read_to_string(d.path().join("game/ob_octopus_hook.py")).unwrap();
        assert!(py.contains("LINK = (5, \"tok\")") && py.contains("LANG = \"ru\""));
        renpy::uninstall(d.path()).unwrap();
        assert_eq!(before, snap(d.path()));
    }
}

const SUGAR: &str = r#"<html><head><title>T</title></head><body><tw-storydata name="My &amp; Story" format="SugarCube" format-version="2.36.1" hidden>
<script role="script" type="text/twine-javascript">var hidden = "secret js";</script>
<tw-passagedata pid="1" name="Start" tags="">You see a &lt;b&gt;red&lt;/b&gt; door.
&lt;&lt;if $gold gt 5&gt;&gt;You are rich.&lt;&lt;/if&gt;&gt;
[[Open the door|Room]] [[Leave]]
You have $gold coins.
&lt;&lt;link &quot;Take it&quot; &quot;Room&quot;&gt;&gt;&lt;&lt;set $gold += 1&gt;&gt;&lt;&lt;/link&gt;&gt;</tw-passagedata>
<tw-passagedata pid="2" name="code" tags="script">secret</tw-passagedata></tw-storydata></body></html>"#;

#[test]
fn twine_full_cycle() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "game.html", SUGAR);
    put(d.path(), "readme.html", "<html><body>Hi</body></html>");
    let g = detect(d.path()).unwrap();
    assert_eq!((g.engine, g.label.as_str(), g.name.as_str()), (Engine::Twine, "Twine, SugarCube", "My & Story"));
    let mut v = extract(&g, None).unwrap();
    v.retain(|f| !f.skip);
    assert_eq!(srcs(&v), ["You see a", "red", "door.", "You are rich.", "Open the door", "Leave", "You have", "coins.", "Take it", "Take it"]);
    let mut dict = serde_json::Map::new();
    dict.insert("Leave".into(), "Уйти".into());
    let out = twine::export(&g, &dict, "ru").unwrap();
    let html = fs::read_to_string(out).unwrap();
    assert!(html.contains("<head><script data-octopus>") && html.contains("Уйти"));
    assert_eq!(fs::read_to_string(d.path().join("game.html")).unwrap(), SUGAR);
    put(d.path(), "img/a.png", "x");
    assert!(twine::inside(d.path(), "/img/a.png").is_some());
    assert!(twine::inside(&d.path().join("img"), "../game.html").is_none());
}

#[test]
fn harlowe_pieces() {
    let t = "(set: $a to \"x (y\")You wake up.\n(if: $a is 1)[It is (print: $a) dark.]\n[[Go out->Yard]] (link: \"Look\")[Stars]";
    assert_eq!(twine::pieces(t, true), ["You wake up.", "It is", "dark.", "Go out", "Look", "Stars"]);
}

#[test]
fn detect_is_honest() {
    let d = tempfile::tempdir().unwrap();
    assert!(detect(d.path()).unwrap_err().contains("не определён"));
    put(d.path(), "Game.rgss3a", "");
    assert!(detect(d.path()).unwrap_err().contains("нет exe"));
    // Игра во вложенной папке
    let d = tempfile::tempdir().unwrap();
    rpg(&d.path().join("inner"), "");
    assert_eq!(detect(d.path()).unwrap().engine, Engine::Rpgm);
}

#[test]
fn bridge_over_http() {
    let srv = bridge::Server::start().unwrap();
    let got = Arc::new(Mutex::new(vec![]));
    let g = got.clone();
    let s = bridge::Session::new(Box::new(move |m| g.lock().unwrap().extend(m)));
    let token = srv.add(s.clone());
    let call = |tok: &str, body: &str| {
        let mut c = std::net::TcpStream::connect(("127.0.0.1", srv.port)).unwrap();
        write!(c, "POST /rpc/{tok} HTTP/1.1\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let mut r = String::new();
        c.read_to_string(&mut r).unwrap();
        let (h, b) = r.split_once("\r\n\r\n").unwrap();
        (h.contains("200 OK"), serde_json::from_str::<Value>(b).unwrap_or_default())
    };
    assert!(!s.connected());
    s.publish([("a".to_string(), "б".to_string())]);
    s.send(json!({"op": "heal"}));
    s.state("main");
    let (ok, r) = call(&token, r#"{"rev":0,"missed":["New line"],"state":{"main":{"gold":5}}}"#);
    assert!(ok);
    assert_eq!(r, json!({"tr": [["a", "б"]], "rev": 1, "cmds": [{"op": "heal"}], "want": "main"}));
    assert_eq!(*got.lock().unwrap(), ["New line"]);
    assert_eq!(s.state("main")["main"]["gold"], 5);
    // Автосохранение уходит своему получателю, в значения игры не попадает
    let kept = Arc::new(Mutex::new(vec![]));
    let k = kept.clone();
    s.on_copy(Box::new(move |c| k.lock().unwrap().push(c["map"].clone())));
    call(&token, r#"{"rev":1,"copy":{"map":3,"data":"{}"}}"#);
    assert_eq!(*kept.lock().unwrap(), [3]);
    assert!(s.state("main")["copy"].is_null());
    // Собранный текст идёт отдельно от показанного: сам он не переводится
    let told = Arc::new(Mutex::new(vec![]));
    let t = told.clone();
    s.on_told(Box::new(move |l| t.lock().unwrap().extend(l)));
    call(&token, r#"{"rev":1,"told":[["Hi there","Ann"],["Alone",""],[7],"odd"]}"#);
    assert_eq!(*told.lock().unwrap(), [("Hi there".to_string(), "Ann".to_string()), ("Alone".into(), String::new())]);
    assert_eq!(got.lock().unwrap().len(), 1);
    assert!(s.connected());
    let (_, r) = call(&token, r#"{"rev":1}"#);
    assert_eq!((r["tr"].as_array().unwrap().len(), r["cmds"].as_array().unwrap().len()), (0, 0));
    assert!(!call("wrong", "{}").0, "без ключа доступа нет");
}

#[test]
fn rpgmaker_own_languages() {
    // Игра сама подменяет реплики построчно: переводим то, что она покажет
    let d = tempfile::tempdir().unwrap();
    rpg(d.path(), "www/");
    let c = |c: i64, p: Value| json!({"code": c, "parameters": p});
    put(d.path(), "www/data/CommonEvents.json", json!([null, {"id": 1, "name": "", "list": [
        c(401, json!([r"\C[2]古い鍵を"])), c(401, json!(["見つけた。"])), c(102, json!([["はい", "未訳の行"]]))]}]).to_string());
    for (code, a, b, y) in [("zh-TW", "舊鑰匙", "找到了。", "是"), ("en-US", "You found", "the old key.", "Yes"), ("de-DE", "Du hast", "den Schluessel.", "Ja")] {
        put(d.path(), &format!("www/data/Translate-{code}.json"), json!({"古い鍵を": a, "見つけた。": b, "はい": format!("<namePop:{y} >"), "地図": format!("{y} map")}).to_string());
    }
    // Заготовка упомянута в коде, но это не текст игры
    put(d.path(), "www/js/plugins/ML.js", "save('TranslateSource')");
    put(d.path(), "www/data/TranslateSource.json", json!({"古い鍵を": "古い鍵を", "見つけた。": "", "はい": "はい", "消した": "消した行です"}).to_string());
    let g = detect(d.path()).unwrap();
    let v = extract(&g, None).unwrap();
    let s = srcs(&v);
    for want in ["\\C[2]You found\nthe old key.", "Yes", "未訳の行", "Yes map"] {
        assert!(s.contains(&want), "{want}: {s:?}");
    }
    assert!(!s.iter().any(|x| x.contains("鑰匙") || x.contains("hast") || x.contains("古い") || x.contains("消した")), "{s:?}");
    // Человек выбрал в игре другой язык. Строка сжата настоящим LZString
    put(d.path(), "www/save/config.rpgsave", LZ_DE);
    let v = extract(&g, None).unwrap();
    assert!(srcs(&v).contains(&"\\C[2]Du hast\nden Schluessel."));
    // MZ хранит настройки иначе
    std::fs::remove_file(d.path().join("www/save/config.rpgsave")).unwrap();
    use std::io::Write;
    let mut z = flate2::write::ZlibEncoder::new(vec![], Default::default());
    z.write_all(br#"{"lang":"de_DE"}"#).unwrap();
    put(d.path(), "www/save/config.rmmzsave", z.finish().unwrap().into_iter().map(char::from).collect::<String>());
    assert!(srcs(&extract(&g, None).unwrap()).contains(&"\\C[2]Du hast\nden Schluessel."));
}

#[test]
fn rpgmaker_pick_language() {
    let d = tempfile::tempdir().unwrap();
    rpg(d.path(), "www/");
    put(d.path(), "www/data/CommonEvents.json", json!([null, {"id": 1, "name": "", "list": [{"code": 401, "parameters": ["鍵を拾った"]}]}]).to_string());
    for (code, t) in [("zh-TW", "撿到鑰匙"), ("en-US", "Found a key"), ("ja-JP", "鍵を拾った。")] {
        put(d.path(), &format!("www/data/Translate-{code}.json"), json!({"鍵を拾った": t}).to_string());
    }
    let g = detect(d.path()).unwrap();
    let list = ob_core::langs(&g);
    assert_eq!(list.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Английский", "Японский", "Китайский, традиционный"]);
    // Сам выбирает английский, но готовый перевод автора важнее
    assert_eq!(lang::pick(&list, "ru").as_deref(), Some("en-us"));
    assert_eq!(lang::pick(&list, "zh").as_deref(), Some("zh-tw"));
    for (from, want) in [("en-us", "Found a key"), ("zh-tw", "撿到鑰匙")] {
        let v = extract(&g, Some(from)).unwrap();
        assert!(srcs(&v).contains(&want), "{from}");
    }
    let swap = lang::swap(&rpgm::base(d.path()), "zh-tw");
    assert_eq!(swap.len(), 3);
    assert!(swap.values().all(|v| v == "Translate-zh-TW.json"));
}

#[test]
fn twine_text_in_code() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "g.html", r#"<html><body><tw-storydata name="G" format="SugarCube" hidden><script role="script" id="twine-user-script" type="text/twine-javascript">
// "Not a comment here"
setup.say = "It\u0027s raining again"; setup.id = 'some_key'; setup.url = "https://a.b/C d";
setup.page = `<div class="Big Box"><b>Inventory</b> You carry ${n} heavy ${n > 1 ? "Old stones" : 'x'} home, dear</div>`;
</script><tw-passagedata pid="1" name="S" tags="">&lt;&lt;set $t to "Find the key"&gt;&gt;Don't go. It's late.</tw-passagedata>
<tw-passagedata pid="2" name="w" tags="widget">&lt;&lt;widget "a"&gt;&gt;Welcome here&lt;&lt;/widget&gt;&gt;</tw-passagedata></tw-storydata></body></html>"#);
    let v = extract(&detect(d.path()).unwrap(), None).unwrap();
    let s = srcs(&v);
    for want in ["Find the key", "Don't go. It's late.", "Welcome here", "It's raining again", "Inventory", "You carry", "Old stones"] {
        assert!(s.contains(&want), "{want}: {s:?}");
    }
    assert!(!s.iter().any(|x| x.contains("comment") || x.contains("some_key") || x.contains("Big Box") || x.contains("a.b") || x.contains("${")), "{s:?}");
}

#[test]
fn renpy_pick_language() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "G.exe", "");
    put(d.path(), "renpy/vc_version.py", "version = '8.3.7'");
    let dir = d.path().join("game");
    fs::create_dir_all(dir.join("tl/english")).unwrap();
    fs::create_dir_all(dir.join("tl/None")).unwrap();
    fs::write(dir.join("script.rpyc"), include_bytes!("data/main.rpyc")).unwrap();
    fs::write(dir.join("tl/english/script.rpyc"), include_bytes!("data/english.rpyc")).unwrap();
    fs::write(dir.join("tl/None/common.rpy"), "").unwrap();
    let g = detect(d.path()).unwrap();
    let list = ob_core::langs(&g);
    assert_eq!(list.iter().map(|l| l.code.as_str()).collect::<Vec<_>>(), ["", "english"]);
    assert_eq!(lang::pick(&list, "ru").as_deref(), Some("english"));
    // Служебные «e» и «madoka» остаются в списке, но помечены пропущенными
    let seen = |v: &[Found]| v.iter().filter(|f| !f.skip).map(|f| f.src.clone()).collect::<Vec<_>>();
    // Язык самой игры: реплики автора, имя из Character, строка с пометкой _()
    let v = extract(&g, Some("")).unwrap();
    assert_eq!(seen(&v), ["Мадока", "Сохранено", "Встретимся у моста", "Первая реплика", "Вторая реплика", "Да, пойдём", "Играть дальше", "Продавец"]);
    // Английский: вторую реплику автор не перевёл, берём её как есть
    let v = extract(&g, Some("english")).unwrap();
    assert_eq!(seen(&v), ["Madoka", "Сохранено", "Встретимся у моста", "First line", "Вторая реплика", "Yes, let's go", "Play on", "Продавец"]);
    // Тот же перевод в виде исходника
    fs::remove_file(dir.join("tl/english/script.rpyc")).unwrap();
    put(d.path(), "game/tl/english/script.rpy", "translate english start_aaaa:\n\n    # e \"Первая\"\n    e \"First line\"\n\ntranslate english strings:\n\n    old \"Играть дальше\"\n    new \"Play on\"\n");
    let v = extract(&g, Some("english")).unwrap();
    assert!(srcs(&v).contains(&"First line") && srcs(&v).contains(&"Play on") && !srcs(&v).contains(&"Первая реплика"));
}

#[test]
fn project_switch_language() {
    let d = tempfile::tempdir().unwrap();
    let mut p = Project::new("renpy", "ru");
    p.merge(vec![Found::new("First", "Реплика"), Found { skip: true, ..Found::new("mia", "Код") }]);
    p.set_machine(0, "Первая".into());
    p.wake(0);
    p.wake(1);
    assert_eq!((p.entries[0].status, p.entries[1].status), (Status::Done, Status::New));
    p.switch(d.path(), "english", "").unwrap();
    p.sync(vec![Found::new("最初", "Реплика")]);
    p.switch(d.path(), "", "english").unwrap();
    assert_eq!((p.entries[0].tr.as_str(), p.from.as_deref()), ("Первая", Some("english")));
    assert_eq!(Project::load(d.path(), "renpy", "ru").unwrap().from.as_deref(), Some("english"));
}

#[test]
fn project_sync() {
    let mut p = Project::new("rpgmaker", "ru");
    let f = |s: &str| Found::new(s, "Карта");
    p.merge(vec![f("Old"), f("Keep"), f("Mine"), Found::new("Live", project::PLAYED)]);
    for (i, t) in ["Старое", "Оставить", "", "Живое"].iter().enumerate() {
        p.set_machine(i, t.to_string());
    }
    p.edit(2, "Моё".into()).unwrap();
    p.version = 1;
    assert!(p.stale());
    assert_eq!(p.sync(vec![f("New"), f("Keep"), f("Keep")]), 1);
    assert!(!p.stale());
    let s: Vec<_> = p.entries.iter().map(|e| (e.src.as_str(), e.tr.as_str())).collect();
    assert_eq!(s, [("New", ""), ("Keep", "Оставить"), ("Mine", "Моё"), ("Live", "Живое")]);
    assert!((0..4).all(|i| p.find(&p.entries[i].src) == Some(i)));
}

#[test]
fn project_told() {
    let mut p = Project::new("renpy", "ru");
    p.merge(vec![Found::new("Day 5", "Реплика")]);
    let f = |s: &str| Found::new(s, project::TOLD);
    // То, что уже есть в таблице, даже с другим числом, второй раз не нужно
    assert_eq!(p.told(vec![f("Hello there").by("Ann"), f("Hello there"), f("Day 7"), f(" "), f("a_key").skip(true)]), 2);
    let i = p.find("Hello there").unwrap();
    assert_eq!((p.entries[i].who.as_str(), p.entries[i].status), ("Ann", Status::New));
    // Файлы по-прежнему не читаются: новый поиск собранное не стирает
    p.sync(vec![Found::new("Day 5", "Реплика")]);
    assert!(p.find("Hello there").is_some());
}

#[test]
fn unread_files_are_counted() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "Game.exe", "");
    fs::create_dir_all(d.path().join("renpy")).unwrap();
    put(d.path(), "game/data.rpa", rpa("a.rpy", b"label a:\n    \"Hello from the pack.\"\n"));
    put(d.path(), "game/a.rpyc", "непонятно");
    let g = detect(d.path()).unwrap();
    assert_eq!(ob_core::gaps(&g), 0, "рядом с .rpyc есть исходник");
    put(d.path(), "game/own.rpa", "RPA-9.9 zzz");
    put(d.path(), "game/b.rpyc", "непонятно");
    assert_eq!(ob_core::gaps(&g), 2);

    let d = tempfile::tempdir().unwrap();
    rpg(d.path(), "");
    let g = detect(d.path()).unwrap();
    put(d.path(), "data/Map001.json", "{}");
    assert_eq!(ob_core::gaps(&g), 0);
    put(d.path(), "data/Map001.json", "U2FsdGVk");
    put(d.path(), "data/Notes.json", "черновик автора");
    assert_eq!(ob_core::gaps(&g), 1);
    // Данные лежат под другими именами: не прочитано ничего
    fs::remove_dir_all(d.path().join("data")).unwrap();
    assert_eq!(ob_core::gaps(&g), 1);
}

/// Поддельный ИИ на 127.0.0.1: отвечает по списку моделей и чату.
fn fake_ai(answer: fn(Vec<String>) -> String) -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    use std::io::{BufRead, BufReader, Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", l.local_addr().unwrap());
    let hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let h = hits.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let (mut line, mut len) = (String::new(), 0);
            r.read_line(&mut line).unwrap();
            loop {
                let mut x = String::new();
                r.read_line(&mut x).unwrap();
                if x.trim().is_empty() { break }
                if let Some(v) = x.to_lowercase().strip_prefix("content-length:") { len = v.trim().parse().unwrap() }
            }
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            let out = if line.contains("/models") {
                json!({"data": [{"id": "models/b"}, {"id": "a"}]})
            } else {
                h.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let v: Value = serde_json::from_slice(&body).unwrap();
                let list = serde_json::from_str(v["messages"][1]["content"].as_str().unwrap()).unwrap();
                json!({"choices": [{"message": {"content": answer(list)}}]})
            }.to_string();
            write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).unwrap();
        }
    });
    (url, hits)
}

#[test]
fn local_ai() {
    // Модель думает вслух, а на списке длиннее двух строк теряет счёт
    let (url, hits) = fake_ai(|v| {
        let n = if v.len() > 2 { 1 } else { v.len() };
        format!("<think>[hm]</think>```json\n{}\n```", json!(v.iter().take(n).map(|s| format!("~{s}")).collect::<Vec<_>>()))
    });
    assert_eq!(translate::models(&url, "").unwrap(), ["a", "b"]);
    let cfg = translate::Config { provider: translate::Provider::Ai, target: "ru".into(), ai_url: url, ai_model: "a".into(), ..Default::default() };
    let texts: Vec<String> = (0..8).map(|i| format!("Line {i}")).collect();
    let got = std::sync::Mutex::new(vec![]);
    let e = translate::run("twine", &texts, &[], &cfg, &Default::default(), &|v| got.lock().unwrap().extend(v));
    assert_eq!(e, None);
    let mut got = got.into_inner().unwrap();
    got.sort();
    assert_eq!(got, (0..8).map(|i| (i, format!("~Line {i}"))).collect::<Vec<_>>());
    assert_eq!(hits.load(std::sync::atomic::Ordering::Relaxed), 7, "8 строк, 4+4, 2+2+2+2");
    // Программа не запущена: говорим об этом, а не про сеть
    let off = translate::Config { ai_url: "http://127.0.0.1:9/v1".into(), ..cfg };
    assert!(translate::run("twine", &texts, &[], &off, &Default::default(), &|_| ()).unwrap().contains("Запустите"));
    assert!(translate::local("http://192.168.1.5:11434/v1") && !translate::local("https://10x.example.com") && !translate::local("https://api.openai.com/v1"));
    assert_eq!(translate::host("https://API.x.com:8/v1"), "api.x.com:8");
}

/// LZString.compressToBase64 от настроек с языком de-DE.
const LZ_DE: &str = "N4IghgNg7mCeDOARM8AWIBcAzS8CmANCAEYDmAtgGoD2EAruXpgIwAMrRZ8N9jL7RQLAqgWSVMIQCIM4kEQhgAdqTphSeAMoAXAE5iAJngC0iAKLSQ+HgyYY2rAL5AAA";

#[test]
fn renpy_own_font() {
    // Шрифт с одной буквой «Ж» в таблице cmap
    let mut f = b"\0\x01\0\0\0\x01\0\0\0\0\0\0cmap\0\0\0\0\0\0\0\x1c\0\0\0\x24".to_vec();
    f.extend(b"\0\0\0\x01\0\x03\0\x01\0\0\0\x0c");
    for x in [4u16, 0, 0, 4, 0, 0, 0, 0x416, 0xffff, 0, 0x416, 0xffff] {
        f.extend(x.to_be_bytes());
    }
    assert_eq!((ob_core::font::covers(&f, "Ж"), ob_core::font::covers(&f, "Жя"), ob_core::font::covers(b"text", "a")), (Some(true), Some(false), None));

    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("game")).unwrap();
    std::fs::create_dir_all(d.path().join("ob_translation")).unwrap();
    std::fs::write(d.path().join("ob_translation/font.otf"), &f).unwrap();
    let hook = || std::fs::read_to_string(d.path().join("game/ob_octopus_hook.py")).unwrap();
    let copy = d.path().join("game/ob_octopus_font.otf");
    renpy::install(d.path(), None, "uk", None, Some("font.otf")).unwrap();
    assert!(copy.is_file() && hook().contains("FONT = \"ob_octopus_font.otf\"") && hook().contains("LETTERS = u\"Жяїєґ\""));
    renpy::install(d.path(), None, "ru", None, Some("off")).unwrap();
    assert!(!copy.exists() && hook().contains("FONT = \"off\""));
    // Файл пропал: ведём себя как обычно, а не роняем игру
    renpy::install(d.path(), None, "ru", None, Some("gone.ttf")).unwrap();
    assert!(hook().contains("FONT = \"\""));
}

#[test]
fn played_lines_join_their_files() {
    let mut p = Project::new("rpgmaker", "ru");
    let f = |s: &str| Found::new(s, "Меню");
    p.merge(vec![f("Day 5"), f("Sleep"), Found { skip: true, ..f("Quests") }, f("Took %1 damage"), f("\\C[2]Gate")]);
    // Другое число, заглавные буквы, слово, которое считалось ключом: новых строк нет
    let s = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(p.played(&s(&["Day %1", "SLEEP", "Quests", "Took %1 damage"])), [0, 1, 2, 3]);
    assert_eq!(p.entries.len(), 5);
    assert_eq!((p.entries[2].status, p.entries[2].place.as_str()), (Status::New, "Меню"));
    // Какое число куда, по «2 of 2» не понять: такую надпись берём отдельно
    p.merge(vec![f("Room 2 of 2")]);
    assert_eq!(p.played(&s(&["Room %1 of %2"])), [6]);
    // Код с другим числом это другой код
    assert_eq!(p.played(&s(&["\\C[3]Gate"])), [7]);
    // Перевод готов, а игра всё равно спрашивает: значит, строка и правда другая
    p.set_machine(0, "День 5".into());
    assert_eq!(p.played(&s(&["Day %1"])), [8]);
    assert_eq!(p.entries[8].place, project::PLAYED);
    // Поиск заново убирает то, что теперь есть в файлах, и строки из одних кодов
    p.merge(vec![Found::new("\\V[1]", project::PLAYED), Found::new("Only here", project::PLAYED)]);
    p.sync(vec![f("Day 5"), f("Sleep")]);
    assert_eq!(p.entries.iter().map(|e| e.src.as_str()).collect::<Vec<_>>(), ["Day 5", "Sleep", "Room %1 of %2", "\\C[3]Gate", "Only here"]);
    assert_eq!(p.entries[0].tr, "День 5");
}

#[test]
fn folds_numbers() {
    let f = mask::fold;
    assert_eq!(f("renpy", "{size=30}Day {0}{/size} [day2]"), f("renpy", "{size=30}Day  12{/size} [day2]"));
    assert_ne!(f("renpy", "{size=30}Day"), f("renpy", "{size=20}Day"));
    assert_eq!(f("godot", "Gold: %d"), f("godot", "Gold: {0}"));
    assert_eq!(f("twine", "Step %1 of %2"), f("twine", "Step 1 of 9"));
    assert!(mask::looks_like_word("Sleep") && mask::looks_like_word("SAVE!") && !mask::looks_like_word("maxHp") && !mask::looks_like_word("sleep"));
}

#[test]
fn renpy_engine_menus() {
    let d = tempfile::tempdir().unwrap();
    let w = |p: &str, t: &str| {
        let p = d.path().join(p);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, t).unwrap();
    };
    w("Tale.exe", "");
    w("renpy/common/00gui.rpy", "init python:\n    layout.QUIT = _(\"Leave the tale?\")\n    # _(\"A comment\")\n");
    w("renpy/common/00action_file.rpy", "    _(\"{#weekday}Monday\"),\n    x = _(\"{#file_time}%A, %B %d\")\n");
    w("renpy/common/00console.rpy", "    _(\"Developer help\")\n");
    w("game/script.rpy", "label start:\n    \"Hello there.\"\n");
    let g = detect(d.path()).unwrap();
    let list = extract(&g, None).unwrap();
    let has = |s: &str| list.iter().any(|f| f.src == s && !f.skip);
    assert!(has("Hello there.") && has("Leave the tale?") && has("{#weekday}Monday"), "{list:?}");
    assert!(!list.iter().any(|f| f.src.contains("Developer") || f.src.contains("%A") || f.src.contains("comment")), "{list:?}");
}

#[test]
fn plugin_code_and_single_words() {
    let d = tempfile::tempdir().unwrap();
    let w = |p: &str, t: &str| {
        let p = d.path().join(p);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, t).unwrap();
    };
    w("Game.exe", "");
    w("js/rmmz_core.js", "");
    w("data/System.json", "{\"gameTitle\":\"Tale\"}");
    w("js/plugins.js", r#"var $plugins = [{"name":"Quest","status":true,"parameters":{"mode":"Journal"}},{"name":"Off","status":false,"parameters":{}}];"#);
    w("js/plugins/Quest.js", r#"this.drawText("Quest log", 0, 0); this.addCommand('Rewards', 'ok'); load("Some file name");"#);
    w("js/plugins/Off.js", r#"this.drawText("Never shown", 0, 0);"#);
    let list = extract(&detect(d.path()).unwrap(), None).unwrap();
    let at = |s: &str| list.iter().find(|f| f.src == s).map(|f| f.skip);
    assert_eq!((at("Quest log"), at("Rewards"), at("Journal")), (Some(false), Some(false), Some(true)));
    assert_eq!((at("Never shown"), at("Some file name")), (None, None));
}

#[test]
fn twine_templates_and_hints() {
    let d = tempfile::tempdir().unwrap();
    let html = r#"<html><script>window.l10nStrings={identity:"game",savesTitle:"Saves",abort:"{identity} failed"};</script><tw-storydata name="T" format="SugarCube"><script id="twine-user-script">
      a = `Day ${n}`; b = `<b>${x} of ${y} pages read</b>`; c = "Backpack"; d = "maxHp"; s.replace(/["'`]/g, ""); e = "After the pattern";</script>
      <tw-passagedata pid="1" name="Start" tags="">&lt;span title=&quot;A rusty key&quot;&gt;Look&lt;/span&gt; around</tw-passagedata></tw-storydata></html>"#;
    std::fs::write(d.path().join("t.html"), html).unwrap();
    let list = extract(&detect(&d.path().join("t.html")).unwrap(), None).unwrap();
    let at = |s: &str| list.iter().find(|f| f.src == s).map(|f| f.skip);
    for s in ["Day %1", "%1 of %2 pages read", "Saves", "A rusty key", "After the pattern"] {
        assert_eq!(at(s), Some(false), "{s}: {list:?}");
    }
    assert_eq!((at("Backpack"), at("maxHp"), at("{identity} failed")), (Some(true), None, None));
}
