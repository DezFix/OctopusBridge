//! Замена, обмен переводом, автословарь и DeepL на выдуманных строках.

use ob_core::project::{Person, Project, Status};
use ob_core::share::{self, Plan};
use ob_core::translate::{self, Config, Provider};
use ob_core::{terms, zip, Found};
use serde_json::{json, Value};
use std::io::{Read, Write};

fn project(list: &[(&str, &str)]) -> Project {
    let mut p = Project::new("rpgmaker", "ru");
    p.merge(list.iter().map(|(s, _)| Found::new(*s, "Карта 001")).collect());
    for (s, t) in list.iter().filter(|x| !x.1.is_empty()) {
        let i = p.find(s).unwrap();
        p.set_machine(i, t.to_string());
    }
    p
}

#[test]
fn replace_everywhere() {
    let mut p = project(&[("a \\C[2]key", "\\C[2]Ключ и ключик"), ("b", "ключ"), ("c", "Замок"), ("d", "")]);
    let all = [0, 1, 2, 3, 99];
    assert_eq!(p.replace(&all, "ключ", "$1 замок", false, false, true).0.len(), 2);
    assert_eq!(p.entries[1].tr, "ключ");
    let (old, left) = p.replace(&all, "ключ", "$1", false, true, false);
    assert_eq!((old.len(), left), (2, 0));
    assert_eq!((p.entries[0].tr.as_str(), p.entries[1].tr.as_str(), p.entries[1].status), ("\\C[2]$1 и ключик", "$1", Status::Edited));
    assert_eq!(p.put_back(old), 2);
    assert_eq!((p.entries[0].tr.as_str(), p.entries[0].status), ("\\C[2]Ключ и ключик", Status::Done));
    // С учётом регистра, по одной строке и без потери кодов
    assert_eq!(p.replace(&all, "ключ", "x", true, true, true).0.len(), 1);
    assert_eq!(p.replace(&[2], "ключ", "x", false, false, true).0.len(), 0);
    assert_eq!(p.replace(&all, "\\C[2]", "", false, false, false), (vec![], 1));
    assert_eq!(p.replace(&all, "Замок", "", false, false, false).1, 1);
    assert_eq!(p.replace(&all, "", "x", false, false, false), (vec![], 0));
}

#[test]
fn exchange() {
    let d = tempfile::tempdir().unwrap();
    let list = [
        ("Hello, \"friend\";\nhow are you?", "Привет, «друг»;\nкак дела?"),
        ("=1+1 & <b>\\C[1]", "=1+1 & <b>\\C[1] «»"),
        (" edge ", " край "),
        ("bell\u{7} _x0041_", "звонок\u{7}"),
        ("Not yet", ""),
    ];
    let mut p = project(&list);
    p.edit(2, " край ".into()).unwrap();
    p.set_person(Person { name: "Ann".into(), sex: "f".into(), note: String::new() });
    p.glossary = vec![("Ann".into(), "Анна".into())];
    let pack = share::pack(&p, "Quiet Town");
    for ext in ["json", "csv", "xlsx"] {
        let f = d.path().join(format!("x.{ext}"));
        share::save(&f, &pack).unwrap();
        let got = share::load(&f).unwrap();
        assert_eq!(got.rows.iter().map(|r| (r.src.as_str(), r.tr.as_str(), r.machine)).collect::<Vec<_>>(), pack.rows.iter().map(|r| (r.src.as_str(), r.tr.as_str(), r.machine)).collect::<Vec<_>>(), "{ext}");
        // У друга игра чистая: всё встаёт на место
        let mut q = project(&list.map(|x| (x.0, "")));
        let plan = share::merge(&mut q, &got, false, false).unwrap();
        assert_eq!(plan, Plan { fresh: 4, ..Default::default() }, "{ext}");
        assert_eq!((q.entries[0].status, q.entries[2].status, q.entries[4].status), (Status::Done, Status::Edited, Status::New));
        assert_eq!((q.people.len(), q.glossary.len()), if ext == "json" { (1, 1) } else { (0, 0) });
        // Второй раз менять нечего
        assert_eq!(share::merge(&mut q, &got, true, false).unwrap(), Plan::default());
    }
    // Свои правки без спроса не заменяются, лишнее и сломанное считается отдельно
    let mut pack = pack;
    pack.rows[0].tr = "Здравствуй".into();
    pack.rows[1].tr = "без кода".into();
    pack.rows[2].tr = "грань".into();
    pack.rows[4].src = "Unknown".into();
    pack.rows[4].tr = "Неизвестно".into();
    let want = Plan { fresh: 0, changed: 1, own: 1, unknown: 1, broken: 1 };
    let was = serde_json::to_value(&p).unwrap();
    assert_eq!(share::merge(&mut p, &pack, false, true).unwrap(), want);
    assert_eq!(serde_json::to_value(&p).unwrap(), was);
    share::merge(&mut p, &pack, false, false).unwrap();
    assert_eq!((p.entries[0].tr.as_str(), p.entries[0].status, p.entries[2].tr.as_str()), ("Здравствуй", Status::Edited, " край "));
    share::merge(&mut p, &pack, true, false).unwrap();
    assert_eq!(p.entries[2].tr, "грань");
    pack.target = "de".into();
    assert!(share::merge(&mut p, &pack, true, false).is_err());
    std::fs::write(d.path().join("other.json"), "{\"rows\": []}").unwrap();
    assert!(share::load(&d.path().join("other.json")).is_err());
}

#[test]
fn tables_from_other_programs() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("a.csv");
    // Русский Excel: точка с запятой, своя кодировка, столбцы переставлены
    std::fs::write(&f, encoding_rs::WINDOWS_1251.encode("Translation;Note;Original\r\n\"Ключ; старый\";x;Old key\r\n;;Empty\r\n").0).unwrap();
    let p = share::load(&f).unwrap();
    assert_eq!((p.rows[0].src.as_str(), p.rows[0].tr.as_str(), p.rows.len()), ("Old key", "Ключ; старый", 2));
    std::fs::write(&f, "Old key\tКлюч\nDoor\tДверь").unwrap();
    assert_eq!(share::load(&f).unwrap().rows[1].tr, "Дверь");
    std::fs::write(&f, "just text").unwrap();
    assert!(share::load(&f).is_err());
    // Настоящий Excel складывает тексты в общий список и пропускает пустые ячейки
    let x = d.path().join("a.xlsx");
    let sheet = r#"<worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row><row r="2" spans="1:2"><c r="B2" s="3"/></row><row r="3"><c r="A3" t="s"><v>2</v></c><c r="B3"><v>5</v></c></row><row r="4"/></sheetData></worksheet>"#;
    std::fs::write(&x, zip::write(&[
        ("xl/workbook.xml", br#"<workbook><sheets><sheet name="Two" sheetId="7" r:id="rId9"/><sheet name="One" sheetId="1" r:id="rId1"/></sheets></workbook>"#.to_vec()),
        ("xl/_rels/workbook.xml.rels", br#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/><Relationship Target="/xl/worksheets/sheet2.xml" Id="rId9"/></Relationships>"#.to_vec()),
        ("xl/sharedStrings.xml", r#"<sst><si><t>Original</t></si><si><t>Translation</t></si><si><r><t xml:space="preserve">Old </t></r><r><rPr/><t>key</t></r><rPh sb="0"><t>zzz</t></rPh></si></sst>"#.as_bytes().to_vec()),
        ("xl/worksheets/sheet1.xml", b"<worksheet/>".to_vec()),
        ("xl/worksheets/sheet2.xml", sheet.as_bytes().to_vec()),
    ])).unwrap();
    let p = share::load(&x).unwrap();
    assert_eq!((p.rows[0].src.as_str(), p.rows[0].tr.as_str(), p.rows.len()), ("Old key", "5", 1));
    std::fs::write(&x, "не архив").unwrap();
    assert!(share::load(&x).is_err());
}

#[test]
fn names_and_terms() {
    let mut p = Project::new("rpgmaker", "ru");
    let say = |s: &str| Found::new(s, "Карта 001").by("Marsha");
    p.merge(vec![
        Found::new("Harold", "Персонажи"),
        Found::new("Moon Sword", "Оружие"),
        Found::new("A sword that shines at night.", "Оружие"),
        Found::new("New Game", "Предметы"),
        say("Did \\N[1]Harold visit Quiet Town? The road is long."),
        say("I left Quiet Town with Harold's Moon Sword."),
        say("We love Quiet Town. The Road ends here, the road is over."),
        say("アレクサンダーが来た"), say("アレクサンダーは強い"), say("また、アレクサンダーだ"),
    ]);
    let i = p.find("Harold").unwrap();
    p.set_machine(i, "Гарольд".into());
    let v = terms::find(&p);
    let at = |w: &str| v.iter().find(|t| t.word == w);
    assert_eq!(at("Harold").map(|t| (t.kind, t.n, t.tr.as_str())), Some(("name", 3, "Гарольд")));
    assert_eq!(at("Marsha").map(|t| t.kind), Some("who"));
    assert_eq!(at("Quiet Town").map(|t| (t.kind, t.n)), Some(("text", 3)));
    assert_eq!(at("Moon Sword").map(|t| t.n), Some(2));
    assert_eq!(at("アレクサンダー").map(|t| t.n), Some(3));
    assert!(["Road", "The", "Did", "New Game", "We", "A sword that shines at night."].iter().all(|w| at(w).is_none()), "{v:?}");
}

/// Маленький сервер вместо настоящего DeepL: сеть проверкам не нужна.
fn server(answers: Vec<(u16, Value)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let h = std::thread::spawn(move || {
        answers.into_iter().map(|(code, v)| {
            let (mut s, _) = l.accept().unwrap();
            let (mut got, mut b) = (vec![], [0u8; 4096]);
            loop {
                let n = s.read(&mut b).unwrap();
                got.extend(&b[..n]);
                let t = String::from_utf8_lossy(&got).into_owned();
                if let Some((h, body)) = t.split_once("\r\n\r\n") {
                    let want: usize = h.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ").map(|n| n.parse().unwrap())).unwrap_or(0);
                    if body.len() >= want || n == 0 {
                        break;
                    }
                }
            }
            let v = v.to_string();
            write!(s, "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{v}", v.len()).unwrap();
            String::from_utf8_lossy(&got).into_owned()
        }).collect()
    });
    (url, h)
}

#[test]
fn deepl() {
    let cfg = Config { provider: Provider::Deepl, source: "ja".into(), target: "ru".into(), deepl_key: " test:fx ".into(), ..Default::default() };
    let ok = json!({"translations": [{"text": "Дверь <x0/>"}, {"text": "Ключ"}]});
    let (url, h) = server(vec![(429, json!({})), (200, ok), (456, json!({})), (403, json!({})), (200, json!({"translations": []})), (200, json!({"character_count": 10, "character_limit": 500000}))]);
    assert_eq!(translate::deepl(&url, &["Door <x0/>", "Key"], &cfg).unwrap(), ["Дверь <x0/>", "Ключ"]);
    let errors: Vec<String> = (0..3).map(|_| translate::deepl(&url, &["Door", "Key"], &cfg).unwrap_err()).collect();
    assert!(errors[0].contains("лимит") && errors[1].contains("ключ") && errors[2].contains("непонятный"), "{errors:?}");
    assert_eq!(translate::deepl_usage(&url, "test:fx").unwrap(), (10, 500000));
    let asked = h.join().unwrap();
    assert!(asked[1].contains("Authorization: DeepL-Auth-Key test:fx\r\n") && asked[1].starts_with("POST /v2/translate "));
    let body: Value = serde_json::from_str(asked[1].split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(body, json!({"text": ["Door <x0/>", "Key"], "target_lang": "RU", "source_lang": "JA", "tag_handling": "xml"}));
    assert!(translate::deepl(&url, &["x"], &Config::default()).unwrap_err().contains("Вставьте ключ"));
}
