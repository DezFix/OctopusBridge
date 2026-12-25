//! Качество перевода: кто говорит, карточки героев, память, подозрительные строки.

use ob_core::check::flaw;
use ob_core::detect::detect;
use ob_core::memory::{Memory, AI, FREE, HUMAN};
use ob_core::project::{Person, Project, Status};
use ob_core::translate::{self, Config, Provider};
use ob_core::{extract, mask, Found};
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};

fn put(root: &Path, rel: &str, data: impl AsRef<[u8]>) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, data).unwrap();
}

fn who<'a>(v: &'a [Found], src: &str) -> &'a str {
    &v.iter().find(|f| f.src == src).unwrap_or_else(|| panic!("нет строки {src}")).who
}

#[test]
fn name_inside_the_line() {
    for (e, s, want) in [
        ("rpgmaker", "\\n<Harold>Good morning", Some("Harold")),
        ("rgss", "【Гарольд】\nДоброе утро", Some("Гарольд")),
        ("rgss", "\\C[2]Harold:\\C[0]\nGood morning", Some("Harold")),
        ("wolf", "@1\nHarold:\nGood morning", Some("Harold")),
        ("rgss", "\\N[1]:\nGood morning", None),
        ("rgss", "Good morning.\nHow are you?", None),
        ("rgss", "Harold:", None),
    ] {
        assert_eq!(mask::who(e, s).as_deref(), want, "{s}");
    }
}

#[test]
fn rpgmaker_speakers() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    put(r, "Game.exe", "");
    put(r, "js/rmmz_core.js", "");
    put(r, "data/System.json", r#"{"gameTitle":"T"}"#);
    put(r, "data/Actors.json", r#"[null,{"id":1,"name":"Harold"}]"#);
    let cmd = |code: i32, p: &str| format!(r#"{{"code":{code},"parameters":{p}}}"#);
    let list = [cmd(101, r#"["",0,0,2,"Marsha"]"#), cmd(401, r#"["I am tired."]"#), cmd(101, r#"["",0,0,2,"\\N[1]"]"#), cmd(401, r#"["Me too."]"#), cmd(101, r#"["",0,0,2]"#), cmd(401, r#"["It is dark."]"#), cmd(102, r#"[["Go home"]]"#)].join(",");
    put(r, "data/Map001.json", format!(r#"{{"displayName":"","events":[null,{{"pages":[{{"list":[{list}]}}]}}]}}"#));
    let v = extract(&detect(r).unwrap(), None).unwrap();
    assert_eq!(["I am tired.", "Me too.", "It is dark.", "Go home", "Marsha"].map(|s| who(&v, s)), ["Marsha", "Harold", "", "", ""]);
}

#[test]
fn renpy_speakers() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "Game.exe", "");
    fs::create_dir_all(d.path().join("renpy")).unwrap();
    put(d.path(), "game/script.rpyc", include_bytes!("data/cast.rpyc"));
    let v = extract(&detect(d.path()).unwrap(), None).unwrap();
    // Переменная из define, та же из блока python, имя в кавычках, рассказчик, реплика с эмоцией
    assert_eq!(["Hello there", "Good day", "Buy something", "It was dark", "I am so glad"].map(|s| who(&v, s)), ["Eileen", "Lucy", "Trader", "", "Eileen"]);
}

/// Отвечает «Перевод N» и запоминает, что у него спросили.
fn fake_ai() -> (String, Arc<Mutex<Vec<serde_json::Value>>>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", l.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(vec![]));
    let log = seen.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let (mut buf, mut b) = (vec![], [0; 4096]);
            let body = loop {
                let n = s.read(&mut b).unwrap();
                buf.extend(&b[..n]);
                let t = String::from_utf8_lossy(&buf).into_owned();
                if let Some((h, body)) = t.split_once("\r\n\r\n") {
                    let len: usize = h.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|x| x.trim().parse().unwrap())).unwrap_or(0);
                    if body.len() >= len {
                        break body.to_string();
                    }
                }
                assert!(n > 0);
            };
            let v: serde_json::Value = serde_json::from_str(&body).unwrap();
            let ask: Vec<serde_json::Value> = serde_json::from_str(v["messages"][1]["content"].as_str().unwrap()).unwrap();
            let out: Vec<String> = (0..ask.len()).map(|i| format!("Перевод {i}")).collect();
            log.lock().unwrap().push(v);
            let r = serde_json::json!({"choices": [{"message": {"content": serde_json::to_string(&out).unwrap()}}]}).to_string();
            write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{r}", r.len()).unwrap();
        }
    });
    (url, seen)
}

#[test]
fn ai_knows_the_speaker() {
    let (url, seen) = fake_ai();
    let person = |name: &str, sex: &str, note: &str| Person { name: name.into(), sex: sex.into(), note: note.into() };
    let cfg = Config {
        provider: Provider::Ai, target: "ru".into(), ai_url: url, ai_model: "m".into(), brief: "Тёмная сказка".into(),
        glossary: vec![("Harbor".into(), "Гавань".into()), ("Dragon".into(), "Дракон".into())],
        people: vec![person("Marsha", "f", "на «ты»"), person("Bob", "m", ""), person("Eve", "", "")],
        ..Default::default()
    };
    let texts = ["I am tired.".to_string(), "Go to the harbor.".into()];
    let got = Mutex::new(vec![]);
    let e = translate::run("twine", &texts, &["Marsha".into(), String::new()], &cfg, &Default::default(), &|v| got.lock().unwrap().extend(v));
    assert_eq!((e, got.into_inner().unwrap().len()), (None, 2));
    let v = seen.lock().unwrap().remove(0);
    let (sys, ask) = (v["messages"][0]["content"].as_str().unwrap(), v["messages"][1]["content"].as_str().unwrap());
    assert_eq!(ask, r#"[{"who":"Marsha","text":"I am tired."},"Go to the harbor."]"#);
    assert!(sys.contains("Marsha (female, на «ты»)") && sys.contains("Тёмная сказка") && sys.contains("Harbor = Гавань"), "{sys}");
    // Чего нет в этих строках, то не отправляем
    assert!(!sys.contains("Bob") && !sys.contains("Eve") && !sys.contains("Dragon"), "{sys}");
}

#[test]
fn project_keeps_cards() {
    let d = tempfile::tempdir().unwrap();
    let mut p = Project::new("twine", "ru");
    p.sync(vec![Found::new("Hi", "a").by("Ann"), Found::new("Bye", "a").by("Ann"), Found::new("Yes", "a").by("Bob"), Found::new("Dark", "a")]);
    p.set_person(Person { name: "Bob".into(), sex: "m".into(), note: String::new() });
    p.set_machine(0, "Привет".into());
    p.brief = "Сказка".into();
    p.save(d.path()).unwrap();
    let mut p = Project::load(d.path(), "twine", "ru").unwrap();
    let list = |p: &Project| p.cast().into_iter().map(|(h, n)| (h.name, h.sex, n)).collect::<Vec<_>>();
    assert_eq!(list(&p), [("Ann".into(), "".into(), 2), ("Bob".into(), "m".to_string(), 1)]);
    // Игру обновили: говорящий поменялся, перевод и карточки на месте
    p.sync(vec![Found::new("Hi", "a").by("Kate")]);
    assert_eq!((p.entries[0].who.as_str(), p.entries[0].status, p.brief.as_str()), ("Kate", Status::Done, "Сказка"));
    assert_eq!(list(&p), [("Kate".into(), "".into(), 1), ("Bob".into(), "m".to_string(), 0)]);
    p.set_person(Person { name: "Bob".into(), ..Default::default() });
    assert!(p.people.is_empty(), "пустая карточка не нужна");
}

#[test]
fn memory_prefers_better_translation() {
    let d = tempfile::tempdir().unwrap();
    let mut m = Memory::load(d.path(), "ru");
    m.put("Hello", "Привет", FREE);
    m.put("Hello", "Здравствуй", HUMAN);
    m.put("Hello", "Хелло", AI);
    m.put(r"Take \C[2]it", r"Возьми \C[2]это", AI);
    m.flush().unwrap();
    // Обрыв посреди записи не портит ни прежнее, ни следующее
    let f = d.path().join("ru.jsonl");
    let mut t = fs::read(&f).unwrap();
    t.extend(b"\n{\"s\":\"Cut");
    fs::write(&f, t).unwrap();
    let mut m = Memory::load(d.path(), "ru");
    m.put("Bye", "Пока", FREE);
    m.flush().unwrap();
    let mut m = Memory::load(d.path(), "ru");
    assert_eq!(m.len(), 3);
    assert_eq!(m.get("twine", "Hello", HUMAN).as_deref(), Some("Здравствуй"));
    assert_eq!(m.get("twine", "Bye", FREE).as_deref(), Some("Пока"));
    assert_eq!(m.get("twine", "Bye", AI), None, "для ИИ бесплатный перевод слишком плох");
    assert_eq!(m.get("rpgmaker", r"Take \C[2]it", AI).as_deref(), Some(r"Возьми \C[2]это"));
    assert!(Memory::load(d.path(), "de").is_empty());
    m.clear().unwrap();
    assert!(Memory::load(d.path(), "ru").is_empty());
}

#[test]
fn finds_bad_translations() {
    let long = "The old keeper of the lighthouse walked slowly down the stairs and looked at the sea.";
    for (src, tr, want) in [
        ("The door is open now", "The door is open now", Some("Не переведено")),
        ("The door is open and the cat ran away", "Дверь is open and the cat ran away", Some("Не переведено")),
        ("古い鍵を見つけた", "Нашёл 古い鍵", Some("Остались иероглифы")),
        ("I will not go", "Я не не не не не не пойду", Some("Повторы")),
        ("I will not go", "не пойду, не пойду, не пойду, не пойду, не пойду", Some("Повторы")),
        ("Take the key", "[\"Возьми ключ\"]", Some("Лишнее в ответе")),
        ("Take the key", "Вот перевод: Возьми ключ", Some("Лишнее в ответе")),
        (long, "Смотритель.", Some("Слишком коротко")),
        ("Yes", "Старый смотритель маяка медленно спустился по лестнице и посмотрел на море.", Some("Слишком длинно")),
        // Обычное
        (long, "Старый смотритель маяка медленно спустился по лестнице и посмотрел на море.", None),
        ("Harold", "Harold", None),
        ("New York", "New York", None),
        ("No, no, no, no, no!", "Нет, нет, нет, нет, нет!", None),
        ("Open Discord", "Открыть Discord", None),
        ("はい", "Да, конечно", None),
        ("古い鍵を見つけた", "Нашёл старый ключ", None),
        (r"\C[2]\N[1]\C[0]", r"\C[2]\N[1]\C[0]", None),
    ] {
        assert_eq!(flaw("rpgmaker", "ru", src, tr), want, "{src} -> {tr}");
    }
    assert_eq!(flaw("twine", "ja", "Take the key", "古い鍵を取る"), None);
    let mut p = Project::new("twine", "ru");
    p.sync(vec![Found::new("The door is open now", "a")]);
    p.set_machine(0, "The door is open now".into());
    assert!(p.flaw(&p.entries[0]).is_some());
    assert_eq!((p.counts(0, 9), p.counts(1, 9)), ((0, 1), (0, 0)));
    p.edit(0, "The door is open now".into()).unwrap();
    assert!(p.flaw(&p.entries[0]).is_none(), "человек так решил сам");
    assert_eq!(p.counts(0, 9), (1, 0));
}
