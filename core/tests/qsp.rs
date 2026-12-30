//! Игры QSP: чтение файлов, текст, старые команды. Все игры здесь выдуманные.

use ob_core::detect::{detect, Engine};
use ob_core::qsp::{self, Act, Loc};
use std::collections::HashSet;
use std::fs;

fn loc(name: &str, text: &str, code: &str, acts: &[(&str, &str)]) -> Loc {
    let acts = acts.iter().map(|(n, c)| Act { image: String::new(), name: n.to_string(), code: c.to_string() }).collect();
    Loc { name: name.into(), text: text.into(), code: code.into(), acts }
}

/// Прежний вид файла: сначала число мест, по двадцать действий у каждого, байт на букву.
fn old(locs: &[Loc], wide: bool) -> Vec<u8> {
    let mut rows = vec![(locs.len().to_string(), false)];
    rows.extend((0..29).map(|_| (String::new(), false)));
    for l in locs {
        rows.extend([&l.name, &l.text, &l.code].map(|s| (s.clone(), true)));
        for i in 0..20 {
            let a = l.acts.get(i);
            rows.push((a.map_or(String::new(), |a| a.name.clone()), true));
            rows.push((a.map_or(String::new(), |a| a.code.clone()), true));
        }
    }
    let mut out = vec![];
    for (s, shift) in rows {
        let by = if shift { 5 } else { 0 };
        if wide {
            out.extend((s + "\u{0}").encode_utf16().filter(|c| *c != 0).flat_map(|c| c.wrapping_sub(by).to_le_bytes()));
            out.extend([13, 0, 10, 0]);
        } else {
            out.extend(encoding_rs::WINDOWS_1251.encode(&s).0.iter().map(|c| c.wrapping_sub(by as u8)));
            out.extend([13, 10]);
        }
    }
    out
}

#[test]
fn reads_every_kind_of_file() {
    let locs = [loc("start", "Тёплый вечер.\r\nQuiet 漢", "x = 5", &[("Go north", "gt 'shop'"), ("Wait", "x += 1")]), loc("shop", "", "*pl 'Open'", &[])];
    assert_eq!(qsp::parse(&qsp::write(&locs)).unwrap(), locs);
    assert_eq!(qsp::parse(&old(&locs, true)).unwrap(), locs);
    let mut plain = locs.clone();
    plain[0].text = "Тёплый вечер.\r\nQuiet".into();
    assert_eq!(qsp::parse(&old(&plain, false)).unwrap(), plain);
    // Обрезанный или чужой файл это ошибка, а не паника
    let d = qsp::write(&locs);
    for n in [0, 1, 2, 7, d.len() / 2] {
        assert!(qsp::parse(&d[..n]).is_err(), "{n}");
    }
    assert!(qsp::parse(b"MZ\x90 not a game").is_err());
}

#[test]
fn found_by_file_and_folder() {
    let d = tempfile::tempdir().unwrap();
    let (game, part) = (d.path().join("Harbor.qsp"), d.path().join("a-lib.qsp"));
    fs::write(&game, qsp::write(&[loc("start", "A long description of the harbor.", "inclib 'a-lib.qsp'", &[])])).unwrap();
    fs::write(&part, qsp::write(&[loc("lib", "", "", &[])])).unwrap();
    for p in [d.path(), &game] {
        let g = detect(p).unwrap();
        assert_eq!((g.engine, g.name.as_str(), g.start == game), (Engine::Qsp, "Harbor", true));
    }
    fs::write(&game, "junk").unwrap();
    assert!(detect(&game).unwrap_err().contains("QSP"));
}

fn texts(l: Loc) -> (HashSet<String>, HashSet<String>) {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("g.qsp"), qsp::write(&[l])).unwrap();
    let all = qsp::extract(&detect(d.path()).unwrap()).unwrap();
    let (skip, live): (Vec<_>, Vec<_>) = all.into_iter().partition(|f| f.skip);
    (live.into_iter().map(|f| f.src).collect(), skip.into_iter().map(|f| f.src).collect())
}

#[test]
fn text_without_names_of_the_game() {
    let code = "! 'Old note'\r\nusehtml = 1\r\n$name = 'Anna'\r\n*pl '<b>Good morning</b>, <<$name>>! You have <<coins>> coins.'\r\nif $place = 'forest': gt 'Dark cave'\r\nact 'Open the door':\r\n  play 'door creak.mp3'\r\n  gs 'open door', 'The hinge squeaks'\r\nend\r\naddobj 'Rusty key', 'key pic'\r\nif instr($name, 'nna') > 0: msg 'It''s late'\r\ndynamic '*pl \"Inner words\"'\r\n$bag['left pocket'] = 'Red apple'\r\nview 'big map'\r\n$onobjsel = 'use thing'";
    let (live, skip) = texts(loc("start", "The road ends here.\r\n\r\nWind blows.", code, &[("Look around", "*pl 'Nothing new'")]));
    for s in ["The road ends here.", "Wind blows.", "Look around", "Nothing new", "Anna", "Good morning", ", %1! You have %2 coins.", "Open the door", "The hinge squeaks", "Rusty key", "It's late", "Inner words", "Red apple"] {
        assert!(live.contains(s), "нет «{s}»: {live:?}");
    }
    for s in ["forest", "Dark cave", "door creak.mp3", "open door", "key pic", "nna", "left pocket", "big map", "use thing", "Old note"] {
        assert!(!live.contains(s), "лишнее «{s}»");
    }
    assert!(skip.contains("Dark cave") && !skip.contains("Old note"));
}

#[test]
fn parts_only_of_this_game() {
    let d = tempfile::tempdir().unwrap();
    let w = |n: &str, l: Loc| fs::write(d.path().join(n), qsp::write(&[l])).unwrap();
    w("main.qsp", loc("start", "A very long first page of the main story, longer than any other.", "inclib 'part.qsp' & inclib 'main.qsp'", &[]));
    w("part.qsp", loc("part", "Second chapter", "mood = 1", &[]));
    w("alien.qsp", loc("x", "Alien words", "", &[]));
    let g = detect(d.path()).unwrap();
    let all: Vec<_> = qsp::extract(&g).unwrap().into_iter().filter(|f| !f.skip).map(|f| f.src).collect();
    assert_eq!(all, ["A very long first page of the main story, longer than any other.", "Second chapter"]);
    assert!(qsp::names(&qsp::load(&g).unwrap(), &Default::default()).contains(&"mood".to_string()));
}

/// В новом движке место начала поиска стоит последним.
#[test]
fn old_search_order_is_fixed() {
    let new = |s: &str| qsp::parse(&qsp::modern(&qsp::write(&[loc("a", "", s, &[])]), &Default::default()).unwrap()).unwrap()[0].code.clone();
    assert_eq!(new("x = instr(1, $a, 'b, c') + 2"), "x = instr($a, 'b, c', 1) + 2");
    assert_eq!(new("if arrpos(0,'$s','q') >= 0: y=1"), "if arrpos('$s', 'q', 0) >= 0: y=1");
    assert_eq!(new("x = instr(n+1, $a, $mid(1, $b, 2))"), "x = instr($a, $mid(1, $b, 2), n+1)");
    for same in ["instr($a, 'b', 1)", "instr($a, 'b')", "arrpos('s', 5, 1)", "*pl 'instr(1, $a, $b)'"] {
        assert_eq!(new(same), same);
    }
}

#[test]
fn window_gets_only_our_files() {
    for n in ["", "qsp.js", "wasm-engine.modern.js", "qsp-api-BaudLGE0.js", "qsp-engine.wasm"] {
        assert!(!qsp::part(n).unwrap().1.is_empty());
    }
    assert!(qsp::part("../README.md").is_none());
    assert!(!qsp::RULES.contains("http") && !qsp::RULES.contains("'unsafe-eval'"));
}

/// Прежний движок кончал команду в конце строки, новый ждёт скобку ниже и теряет `end`.
#[test]
fn forgotten_bracket_does_not_eat_the_block() {
    let new = |s: &str| qsp::parse(&qsp::modern(&qsp::write(&[loc("a", "", s, &[])]), &Default::default()).unwrap()).unwrap()[0].code.clone();
    assert_eq!(new("x=1\r\nif x=1:\r\nif x=2: y=(3\r\n*pl 'a ('\r\nend"), "x=1\r\nif x=1:\r\nif x=2: y=(3)\r\n*pl 'a ('\r\nend");
    assert_eq!(new("if x=1:\r\ny[(3 = 4 & ! note (\r\nend"), "if x=1:\r\ny[(3 = 4)] & ! note (\r\nend");
    assert_eq!(new("act 'q':\r\nif (x=1 and (y=2):\r\n*pl 'a'\r\nend\r\nend"), "act 'q':\r\nif (x=1 and (y=2)):\r\n*pl 'a'\r\nend\r\nend");
    assert_eq!(new("dynamic {if x=1:\r\ny=(3\r\nend}"), "dynamic {if x=1:\r\ny=(3)\r\nend}");
    // Перенос внутри скобок в новых играх законный, а без `end` вовсе скобки ни при чём
    for same in ["if x=1:\r\ny=(3 +\r\n4)\r\nend", "y=(3 +\r\n4)", "if x=1:\r\n*pl 'a'", "if x=1:\r\n! it (\r\nend & y=(3)", "if x=1: y=2 else y=3"] {
        assert_eq!(new(same), same);
    }
}

/// Замечание сразу за двоеточием прежний движок считал командой, а новый ждёт за ним блок.
#[test]
fn condition_with_only_a_note() {
    let new = |s: &str| qsp::parse(&qsp::modern(&qsp::write(&[loc("a", "", s, &[])]), &Default::default()).unwrap()).unwrap()[0].code.clone();
    assert_eq!(new("if x=1:! note, 1: (2\r\nif y=2:\r\n*pl 'a'\r\nend"), "if x=1:&! note, 1: (2\r\nif y=2:\r\n*pl 'a'\r\nend");
    assert_eq!(new("if x=1: ! note\r\nif x=2: y=(3\r\nact 'q':\r\nend"), "if x=1:& ! note\r\nif x=2: y=(3)\r\nact 'q':\r\nend");
    // Блок с замечанием в первой строке новый движок понимает и сам
    for same in ["if x=1: ! note\r\n*pl 'a'\r\nend", "if x=1:\r\n! note\r\nend"] {
        assert_eq!(new(same), same);
    }
}

/// `$week` и `week` раньше были двумя переменными: название дня и его номер.
#[test]
fn text_and_number_under_one_name() {
    let code = "week = 1\r\nif week = 1: $week = 'Monday'\r\n*pl '<<$week>> <<week + 1>> $weekend'\r\n$Week[2] += 'x'\r\nkillvar 'week'\r\n$name = 'Anna'\r\nn = arrsize('$week')\r\n$new = 'a' & new = 'b' & new = 5\r\n$args[0] = 'q' & args[0] = 1 & $high = 'a' & pl '<a href=\"exec:high=1 & gt ''b''\">'";
    let locs = [loc("a", "Today is <<$week>>", code, &[("<<$week>>", "set $week = 'x' & set week = 2")])];
    let old = qsp::old(&locs);
    assert_eq!(old.twins, HashSet::from(["WEEK".to_string(), "HIGH".to_string()]));
    let l = qsp::parse(&qsp::modern(&qsp::write(&locs), &old).unwrap()).unwrap().remove(0);
    assert_eq!((l.text.as_str(), l.acts[0].name.as_str(), l.acts[0].code.as_str()), ("Today is <<$week__ob>>", "<<$week__ob>>", "set $week__ob = 'x' & set week = 2"));
    let same = code.replace("$week", "$week__ob").replace("$week__obend", "$weekend").replace("$Week", "$Week__ob").replace("$high", "$high__ob").replace("killvar 'week'", "killvar 'week' & killvar '$week__ob'");
    assert_eq!(l.code, same);
    let n = qsp::names(&locs, &old);
    assert!(n.contains(&"week".to_string()) && n.contains(&"week__ob".to_string()) && !n.contains(&"name__ob".to_string()));
}

/// Число, которому ещё ничего не присвоено, прежний движок показывал нулём.
#[test]
fn empty_number_is_zero() {
    let new = |s: &str| {
        let l = [loc("a", "<<coins>> left", s, &[])];
        let l = qsp::parse(&qsp::modern(&qsp::write(&l), &qsp::old(&l)).unwrap()).unwrap().remove(0);
        (l.text, l.code)
    };
    let (text, code) = new("n = 1\r\nx = dyneval('RESULT = <<q[''<<$id>>'']>>') & *pl '<<$name>> <<n + 1>> <<rnd>>'");
    assert_eq!(text, "<<iif(len(coins),coins,0)>> left");
    assert_eq!(code, "n = 1\r\nx = dyneval('RESULT = <<iif(len(q[''<<$id>>'']),q[''<<$id>>''],0)>>') & *pl '<<$name>> <<n + 1>> <<rnd>>'");
    // Новая игра хранит в обычном имени и строку, пустое место там бывает нужно
    assert_eq!(new("title = ''").0, "<<coins>> left");
}
