//! Правка файлов сохранений: деньги, предметы, переменные, переключатели, герои.
//! Нужна там, где к запущенной игре не подключиться. Меняем только выбранное значение,
//! того же вида, что было, и только после копии.

use crate::detect::{Engine, Game};
use crate::{files, marshal, project, rgss, rm2k, rpgm, world, Res};
use marshal::Kind;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const BROKEN: &str = "Сохранение не читается: оно повреждено или автор его зашифровал.";

#[derive(Debug, Clone, Serialize)]
pub struct Slot {
    /// Путь от папки игры.
    pub id: String,
    /// Время записи в миллисекундах, как в JavaScript.
    pub time: u64,
    /// Файл изменила программа, и прежний можно вернуть.
    pub changed: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Field {
    /// `gold`, `item/5`, `var/12`, `actor/1/hp`: одинаково для всех движков.
    pub id: String,
    pub group: &'static str,
    pub name: String,
    pub value: Value,
}

fn field(id: String, group: &'static str, name: impl Into<String>, value: impl Into<Value>) -> Field {
    Field { id, group, name: name.into(), value: value.into() }
}

/// Названия из файлов игры: в самом сохранении есть только номера.
#[derive(Debug, Default)]
pub struct Names {
    pub vars: Vec<(usize, String)>,
    pub flags: Vec<(usize, String)>,
    pub items: Vec<(usize, String)>,
    pub weapons: Vec<(usize, String)>,
    pub armors: Vec<(usize, String)>,
    pub actors: Vec<(usize, String)>,
}

const BAGS: [(&str, &str); 3] = [("item", "items"), ("weapon", "weapons"), ("armor", "armors")];

impl Names {
    fn load(game: &Game) -> Names {
        match game.engine {
            Engine::Rpgm => {
                let v = world::names(&rpgm::base(&game.root));
                let plain = |k: &str| v[k].as_array().into_iter().flatten().enumerate().filter_map(|(i, s)| Some((i, s.as_str()?.to_string()))).filter(|x| x.0 > 0 && !x.1.is_empty()).collect();
                let rows = |k: &str| v[k].as_array().into_iter().flatten().filter_map(|x| Some((x[0].as_u64()? as usize, x[1].as_str()?.to_string()))).collect();
                Names { vars: plain("vars"), flags: plain("switches"), items: rows("items"), weapons: rows("weapons"), armors: rows("armors"), actors: rows("actors") }
            }
            Engine::Rgss => rgss::names(&game.root),
            Engine::Rm2k => rm2k::names(&game.root),
            _ => Names::default(),
        }
    }

    fn bag(&self, k: &str) -> &[(usize, String)] {
        match k {
            "item" => &self.items,
            "weapon" => &self.weapons,
            _ => &self.armors,
        }
    }
}

fn named(list: &[(usize, String)], i: usize) -> Option<&str> {
    list.iter().find(|x| x.0 == i).map(|x| x.1.as_str())
}

/// Переменные и переключатели: все с названием и все, где уже что-то записано.
fn numbered(out: &mut Vec<Field>, kind: &str, group: &'static str, names: &[(usize, String)], count: usize, get: impl Fn(usize) -> Option<Value>) {
    let blank = if kind == "flag" { json!(false) } else { json!(0) };
    let last = names.iter().map(|x| x.0 + 1).max().unwrap_or(0).max(count).min(20_000);
    let by: std::collections::HashMap<usize, &str> = names.iter().map(|x| (x.0, x.1.as_str())).collect();
    for i in 1..last {
        let v = get(i).filter(|v| !v.is_null());
        let name = by.get(&i).copied();
        if name.is_none() && v.as_ref().is_none_or(|v| *v == blank) {
            continue;
        }
        // Списки и объекты авторских скриптов показать можно, а безопасно поменять нет
        let v = v.unwrap_or(blank.clone());
        if !v.is_array() && !v.is_object() {
            out.push(field(format!("{kind}/{i}"), group, name.map_or(format!("№{i}"), |n| format!("{i}. {n}")), v));
        }
    }
}

const STATS: [(&str, &str); 5] = [("hp", "HP"), ("mp", "MP"), ("sp", "MP"), ("tp", "TP"), ("exp", "Опыт")];

enum Doc {
    /// RPG Maker MV и MZ. Второе: MZ сжимает иначе.
    Json(Box<Value>, bool),
    /// RPG Maker XP, VX и Ace.
    Ruby(Vec<u8>),
    /// RPG Maker 2000 и 2003.
    Old(rm2k::Parts),
}

fn list_of(v: &Value) -> Option<(&Vec<Value>, &'static str)> {
    // MV записывает списки обёрткой с номером
    v["@a"].as_array().map(|a| (a, "/@a")).or_else(|| v.as_array().map(|a| (a, "")))
}

impl Doc {
    fn read(d: &[u8], ext: &str) -> Option<Doc> {
        Some(match ext {
            "rpgsave" => {
                let t = lz::unpack(std::str::from_utf8(d).ok()?.trim())?;
                Doc::Json(serde_json::from_str(&t).ok()?, false)
            }
            "rmmzsave" => {
                // Каждый байт сжатых данных записан отдельной буквой
                let raw: Vec<u8> = std::str::from_utf8(d).ok()?.chars().map(|c| u8::try_from(c as u32).ok()).collect::<Option<_>>()?;
                let mut t = String::new();
                flate2::read::ZlibDecoder::new(&raw[..]).take(256 << 20).read_to_string(&mut t).ok()?;
                Doc::Json(serde_json::from_str(&t).ok()?, true)
            }
            "lsd" => Doc::Old(rm2k::Parts::read(d)?),
            _ => {
                marshal::spots(d)?;
                Doc::Ruby(d.to_vec())
            }
        })
    }

    fn bytes(&self) -> Res<Vec<u8>> {
        Ok(match self {
            Doc::Json(v, false) => lz::pack(&v.to_string()).into_bytes(),
            Doc::Json(v, true) => {
                let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::fast());
                z.write_all(v.to_string().as_bytes()).map_err(|e| e.to_string())?;
                z.finish().map_err(|e| e.to_string())?.into_iter().map(char::from).collect::<String>().into_bytes()
            }
            Doc::Ruby(d) => d.clone(),
            Doc::Old(p) => p.bytes(),
        })
    }

    fn fields(&self, n: &Names) -> Vec<Field> {
        let mut out = vec![];
        match self {
            Doc::Json(v, _) => {
                let party = &v["party"];
                if party["_gold"].is_number() {
                    out.push(field("gold".into(), "main", "Деньги", party["_gold"].clone()));
                }
                for (i, a) in list_of(&v["actors"]["_data"]).map(|x| x.0).into_iter().flatten().enumerate().filter(|x| x.1.is_object()) {
                    let who = a["_name"].as_str().filter(|s| !s.is_empty()).or(named(&n.actors, i)).unwrap_or("?").to_string();
                    for (k, t) in STATS {
                        let x = if k == "exp" { &a["_exp"][a["_classId"].to_string()] } else { &a[format!("_{k}")] };
                        if x.is_number() {
                            out.push(field(format!("actor/{i}/{k}"), "main", format!("{who}, {t}"), x.clone()));
                        }
                    }
                }
                for (k, g) in BAGS {
                    let have = &party[format!("_{g}")];
                    out.extend(n.bag(k).iter().map(|(i, t)| field(format!("{k}/{i}"), "items", t, have[i.to_string()].as_i64().unwrap_or(0))));
                }
                for (kind, group, key, names) in [("var", "vars", "variables", &n.vars), ("flag", "flags", "switches", &n.flags)] {
                    if let Some((list, _)) = list_of(&v[key]["_data"]) {
                        numbered(&mut out, kind, group, names, list.len(), |i| list.get(i).cloned());
                    }
                }
            }
            Doc::Ruby(d) => {
                let Some(r) = Ruby::new(d) else { return out };
                if let Some(v) = r.party().and_then(|p| r.value(r.var(p, "gold")?)) {
                    out.push(field("gold".into(), "main", "Деньги", v));
                }
                for (i, a) in r.actors() {
                    let who = r.var(a, "name").and_then(|s| r.value(s)).and_then(|v| v.as_str().map(String::from)).or(named(&n.actors, i).map(String::from)).unwrap_or("?".into());
                    for (k, t) in STATS {
                        if let Some(v) = r.stat(a, k).and_then(|s| r.value(s)).filter(Value::is_number) {
                            out.push(field(format!("actor/{i}/{k}"), "main", format!("{who}, {t}"), v));
                        }
                    }
                }
                for (k, g) in BAGS {
                    if let Some(have) = r.party().and_then(|p| r.var(p, g)) {
                        out.extend(n.bag(k).iter().map(|(i, t)| field(format!("{k}/{i}"), "items", t, r.at_key(have, *i as i64).and_then(|s| r.value(s)).unwrap_or(json!(0)))));
                    }
                }
                for (kind, group, class, names) in [("var", "vars", "Game_Variables", &n.vars), ("flag", "flags", "Game_Switches", &n.flags)] {
                    if let Some(list) = r.data(class) {
                        numbered(&mut out, kind, group, names, list.len(), |i| list.get(i).map(|s| r.value(*s).unwrap_or(json!([]))));
                    }
                }
            }
            Doc::Old(p) => {
                out.push(field("gold".into(), "main", "Деньги", p.gold()));
                for (i, k, v) in p.actors() {
                    let t = STATS.iter().find(|s| s.0 == k).map_or(k, |s| s.1);
                    out.push(field(format!("actor/{i}/{k}"), "main", format!("{}, {t}", named(&n.actors, i).unwrap_or("?")), v));
                }
                let have = p.items();
                out.extend(n.items.iter().map(|(i, t)| field(format!("item/{i}"), "items", t, have.iter().find(|h| h.0 == *i).map_or(0, |h| h.1))));
                let (vars, flags) = (p.vars(), p.flags());
                // В самом файле счёт с нуля, а в игре с единицы
                numbered(&mut out, "var", "vars", &n.vars, vars.len() + 1, |i| vars.get(i - 1).map(|v| json!(v)));
                numbered(&mut out, "flag", "flags", &n.flags, flags.len() + 1, |i| flags.get(i - 1).map(|v| json!(v)));
            }
        }
        out
    }

    fn set(&mut self, id: &str, new: &Value) -> Option<()> {
        let mut part = id.split('/');
        let kind = part.next()?;
        let i: usize = part.next().map_or(Some(0), |s| s.parse().ok())?;
        let stat = part.next();
        match self {
            Doc::Json(v, _) => {
                let bag = BAGS.iter().find(|b| b.0 == kind);
                if let Some((_, g)) = bag {
                    let m = v["party"].get_mut(format!("_{g}"))?.as_object_mut()?;
                    // Нулевых вещей движок не держит: иначе в сумке остаётся пустая строка
                    if new.as_i64()? == 0 { m.shift_remove(&i.to_string()); } else { m.insert(i.to_string(), new.clone()); }
                    return Some(());
                }
                match kind {
                    "gold" => *v["party"].get_mut("_gold")? = new.clone(),
                    "actor" => {
                        let at = list_of(&v["actors"]["_data"])?.1;
                        let a = v.pointer_mut(&format!("/actors/_data{at}/{i}"))?;
                        if stat? == "exp" {
                            let class = a["_classId"].to_string();
                            *a["_exp"].get_mut(class)? = new.clone();
                        } else {
                            *a.get_mut(format!("_{}", stat?))? = new.clone();
                        }
                    }
                    "var" | "flag" => {
                        let key = if kind == "var" { "variables" } else { "switches" };
                        let at = list_of(&v[key]["_data"])?.1;
                        let list = v.pointer_mut(&format!("/{key}/_data{at}"))?.as_array_mut()?;
                        if list.len() <= i {
                            list.resize(i + 1, Value::Null);
                        }
                        list[i] = new.clone();
                    }
                    _ => return None,
                }
            }
            Doc::Ruby(d) => {
                let r = Ruby::new(d)?;
                let (at, bytes) = r.change(kind, i, stat, new)?;
                d.splice(at.0..at.1, bytes);
            }
            Doc::Old(p) => p.set(kind, i, stat, new)?,
        }
        Some(())
    }
}

/// Сохранение XP, VX или Ace: значения с местами в файле.
struct Ruby<'a>(Vec<marshal::Spot>, &'a [u8]);

impl<'a> Ruby<'a> {
    fn new(d: &'a [u8]) -> Option<Self> {
        marshal::spots(d).map(|v| Ruby(v, d))
    }

    fn find(&self, class: &str) -> Option<usize> {
        self.0.iter().position(|s| matches!(&s.kind, Kind::Obj(c, _) if c == class))
    }

    fn party(&self) -> Option<usize> {
        self.find("Game_Party")
    }

    fn var(&self, i: usize, name: &str) -> Option<usize> {
        let Kind::Obj(_, v) = &self.0[i].kind else { return None };
        v.iter().find(|x| x.0 == name).map(|x| x.1)
    }

    fn data(&self, class: &str) -> Option<&Vec<usize>> {
        let Kind::List(v, _) = &self.0[self.var(self.find(class)?, "data")?].kind else { return None };
        Some(v)
    }

    fn actors(&self) -> Vec<(usize, usize)> {
        let list = self.data("Game_Actors").into_iter().flatten().enumerate();
        list.filter(|(_, a)| matches!(&self.0[**a].kind, Kind::Obj(..))).map(|(i, a)| (i, *a)).collect()
    }

    fn at_key(&self, map: usize, key: i64) -> Option<usize> {
        let Kind::Map(v, _) = &self.0[map].kind else { return None };
        v.iter().find(|p| matches!(self.0[p.0].kind, Kind::Int(k) if k == key)).map(|p| p.1)
    }

    /// В Ace опыт лежит отдельно для каждого класса.
    fn stat(&self, a: usize, k: &str) -> Option<usize> {
        let s = self.var(a, k)?;
        if !matches!(self.0[s].kind, Kind::Map(..)) {
            return Some(s);
        }
        let Kind::Int(class) = self.0[self.var(a, "class_id")?].kind else { return None };
        self.at_key(s, class)
    }

    fn value(&self, i: usize) -> Option<Value> {
        Some(match &self.0[i].kind {
            Kind::Nil => Value::Null,
            Kind::Bool(b) => json!(b),
            Kind::Int(n) => json!(n),
            Kind::Text(b) => json!(crate::tyrano::text(b)),
            _ => return None,
        })
    }

    fn change(&self, kind: &str, i: usize, stat: Option<&str>, new: &Value) -> Option<((usize, usize), Vec<u8>)> {
        let code = |v: &Value| match v {
            Value::Bool(b) => Some(vec![if *b { b'T' } else { b'F' }]),
            // Числа больше Ruby записывает другим видом
            Value::Number(n) => n.as_i64().filter(|n| (-(1 << 30)..1 << 30).contains(n)).map(|n| [vec![b'i'], marshal::int(n)].concat()),
            _ => None,
        };
        let at = match kind {
            "gold" => self.var(self.party()?, "gold")?,
            "actor" => self.stat(self.actors().into_iter().find(|a| a.0 == i)?.1, stat?)?,
            "var" | "flag" => {
                let class = if kind == "var" { "Game_Variables" } else { "Game_Switches" };
                let list = self.data(class)?;
                match list.get(i) {
                    Some(s) => *s,
                    None => {
                        // Дальше конца игра ещё не записывала: дополняем список пустыми
                        let all = &self.0[self.var(self.find(class)?, "data")?];
                        let Kind::List(_, count) = &all.kind else { return None };
                        let body = self.1.get(count.1..all.at.1)?.to_vec();
                        return Some(((count.0, all.at.1), [marshal::int(i as i64 + 1), body, vec![b'0'; i - list.len()], code(new)?].concat()));
                    }
                }
            }
            _ => {
                let (_, g) = BAGS.iter().find(|b| b.0 == kind)?;
                let map = self.var(self.party()?, g)?;
                match self.at_key(map, i as i64) {
                    Some(s) => s,
                    None => {
                        let Kind::Map(v, count) = &self.0[map].kind else { return None };
                        let pair = [vec![b'i'], marshal::int(i as i64), code(new)?].concat();
                        // Новая пара встаёт первой, сразу за числом пар
                        return Some((*count, [marshal::int(v.len() as i64 + 1), pair].concat()));
                    }
                }
            }
        };
        Some((self.0[at].at, code(new)?))
    }
}

// ── Файлы ──

fn is_save(game: &Game, p: &Path) -> bool {
    let name = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    match game.engine {
        // Общие сведения и настройки лежат рядом, но сохранениями не являются
        Engine::Rpgm => matches!(files::ext(p).as_str(), "rpgsave" | "rmmzsave") && !name.starts_with("global") && !name.starts_with("config"),
        Engine::Rgss => name.starts_with("save") && matches!(files::ext(p).as_str(), "rxdata" | "rvdata" | "rvdata2"),
        Engine::Rm2k => files::ext(p) == "lsd",
        _ => false,
    }
}

/// Умеет ли программа менять сохранения этого движка.
pub fn known(game: &Game) -> bool {
    matches!(game.engine, Engine::Rpgm | Engine::Rgss | Engine::Rm2k)
}

fn dir(root: &Path) -> PathBuf {
    root.join(project::DIR).join("edits")
}

/// Какие файлы записала программа и какая у них контрольная сумма.
#[derive(Default, Serialize, Deserialize)]
struct Note(BTreeMap<String, u32>);

fn note(root: &Path) -> Note {
    files::read_text(&dir(root).join("note.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn put_note(root: &Path, n: &Note) -> Res<()> {
    files::atomic_write(&dir(root).join("note.json"), &serde_json::to_vec_pretty(n).map_err(|e| e.to_string())?)
}

fn sum(d: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(d);
    c.sum()
}

fn spare(root: &Path, id: &str) -> PathBuf {
    dir(root).join(id.replace('/', "_"))
}

pub fn list(game: &Game) -> Vec<Slot> {
    let root = &game.root;
    let places = match game.engine {
        Engine::Rpgm => vec![rpgm::base(root).join("save"), root.join("save"), root.join("www/save")],
        _ => vec![root.clone(), root.join("Save"), root.join("Saves")],
    };
    let own = note(root);
    let mut out: BTreeMap<String, Slot> = BTreeMap::new();
    for p in places.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten().map(|e| e.path()).filter(|p| p.is_file() && is_save(game, p)) {
        let Some(id) = p.strip_prefix(root).ok().map(|r| r.to_string_lossy().replace('\\', "/")) else { continue };
        let time = p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
        let changed = own.0.get(&id).is_some_and(|s| std::fs::read(&p).is_ok_and(|d| sum(&d) == *s));
        out.insert(id.to_lowercase(), Slot { id, time, changed });
    }
    let mut v: Vec<Slot> = out.into_values().collect();
    v.sort_by_key(|s| std::cmp::Reverse(s.time));
    v
}

fn path(game: &Game, id: &str) -> Res<PathBuf> {
    // Имя приходит из окна программы: наружу из списка сохранений оно не выводит
    list(game).iter().find(|s| s.id == id).map(|s| game.root.join(&s.id)).ok_or_else(|| "Такого сохранения уже нет.".into())
}

fn load(p: &Path) -> Res<(Vec<u8>, Doc)> {
    let d = std::fs::read(p).map_err(|e| files::err("Не удалось прочитать", p, e))?;
    let doc = Doc::read(&d, &files::ext(p)).ok_or(BROKEN)?;
    Ok((d, doc))
}

pub fn open(game: &Game, id: &str) -> Res<Vec<Field>> {
    let (_, doc) = load(&path(game, id)?)?;
    let v = doc.fields(&Names::load(game));
    if v.is_empty() { Err("В этом сохранении не видно ни денег, ни переменных.".into()) } else { Ok(v) }
}

/// Записать одно значение. `old`: что видел человек. Если игра успела сохраниться
/// заново, чужое значение не затираем.
pub fn set(game: &Game, id: &str, what: &str, old: &Value, new: &Value) -> Res<()> {
    let p = path(game, id)?;
    let names = Names::load(game);
    let (was, mut doc) = load(&p)?;
    let before = doc.fields(&names);
    let now = &before.iter().find(|f| f.id == what).ok_or("Такого значения в сохранении нет.")?.value;
    if now != old {
        return Err("Игра уже записала это сохранение заново. Откройте его ещё раз.".into());
    }
    let same = match (now, new) {
        (Value::Bool(_), Value::Bool(_)) | (Value::String(_), Value::String(_)) => true,
        (Value::Number(a), Value::Number(b)) => a.is_f64() || b.is_i64() || b.is_u64(),
        _ => false,
    };
    let count = BAGS.iter().any(|b| what.starts_with(&format!("{}/", b.0)));
    if !same || (count || what == "gold") && new.as_f64().is_some_and(|n| n < 0.0) {
        return Err("Сюда нужно значение того же вида: число вместо числа.".into());
    }
    const FAIL: &str = "Такое значение в сохранение не поместится.";
    doc.set(what, new).ok_or(FAIL)?;
    let data = doc.bytes()?;
    // Читаем то, что получилось: поменяться должно только одно значение
    let after = Doc::read(&data, &files::ext(&p)).ok_or(FAIL)?.fields(&names);
    let other = |v: &[Field]| v.iter().filter(|f| f.id != what).cloned().collect::<Vec<_>>();
    if after.iter().find(|f| f.id == what).map(|f| &f.value) != Some(new) || other(&after) != other(&before) {
        return Err(FAIL.into());
    }
    let mut n = note(&game.root);
    if n.0.get(id) != Some(&sum(&was)) {
        // Копию делаем с того, что записала сама игра, а не с нашей прошлой правки
        files::atomic_write(&spare(&game.root, id), &was)?;
    }
    n.0.insert(id.into(), sum(&data));
    put_note(&game.root, &n)?;
    files::atomic_write(&p, &data)
}

/// Вернуть файл, каким его записала игра.
pub fn restore(game: &Game, id: &str) -> Res<()> {
    let p = path(game, id)?;
    let mut n = note(&game.root);
    let d = std::fs::read(&p).map_err(|e| files::err("Не удалось прочитать", &p, e))?;
    if n.0.get(id) != Some(&sum(&d)) {
        return Err("Игра уже записала это сохранение заново: возвращать старое поверх него нельзя.".into());
    }
    let b = spare(&game.root, id);
    let was = std::fs::read(&b).map_err(|e| files::err("Не удалось прочитать копию", &b, e))?;
    files::atomic_write(&p, &was)?;
    n.0.remove(id);
    put_note(&game.root, &n)?;
    files::remove(&b).map(drop)
}

/// Сжатие LZString в виде Base64: так пишет сохранения RPG Maker MV.
mod lz {
    use std::collections::HashMap;

    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    struct Bits {
        d: Vec<u8>,
        i: usize,
    }

    impl Bits {
        /// Биты идут от старшего в букве, а число собирается от младшего.
        fn take(&mut self, n: u32) -> Option<u32> {
            let mut v = 0;
            for k in 0..n {
                let b = *self.d.get(self.i / 6)?;
                v |= ((b >> (5 - self.i % 6) & 1) as u32) << k;
                self.i += 1;
            }
            Some(v)
        }
    }

    pub fn unpack(s: &str) -> Option<String> {
        let d = s.bytes().filter(|b| *b != b'=').map(|b| ABC.iter().position(|c| *c == b).map(|p| p as u8)).collect::<Option<Vec<_>>>()?;
        let mut b = Bits { d, i: 0 };
        // Словарь хранит звенья «прошлое слово и буква», иначе память росла бы квадратично
        let mut dict: Vec<Vec<u16>> = vec![vec![], vec![], vec![]];
        let first = match b.take(2)? {
            0 => b.take(8)?,
            1 => b.take(16)?,
            _ => return Some(String::new()),
        } as u16;
        dict.push(vec![first]);
        let mut w = vec![first];
        let mut out = w.clone();
        let (mut bits, mut left) = (3, 4i64);
        loop {
            let mut c = b.take(bits)? as usize;
            match c {
                0 | 1 => {
                    dict.push(vec![b.take(if c == 0 { 8 } else { 16 })? as u16]);
                    c = dict.len() - 1;
                    left -= 1;
                }
                2 => return String::from_utf16(&out).ok(),
                _ => {}
            }
            if left == 0 {
                left = 1 << bits;
                bits += 1;
            }
            let entry = match dict.get(c) {
                Some(e) => e.clone(),
                None if c == dict.len() => [&w[..], &w[..1]].concat(),
                None => return None,
            };
            out.extend(&entry);
            if out.len() > 200 << 20 {
                return None;
            }
            w.push(entry[0]);
            dict.push(w);
            w = entry;
            left -= 1;
            if left == 0 {
                left = 1 << bits;
                bits += 1;
            }
        }
    }

    pub fn pack(s: &str) -> String {
        let (mut out, mut cur, mut have) = (String::new(), 0u8, 0);
        let mut put = |v: u32, n: u32| {
            for k in 0..n {
                cur = cur << 1 | (v >> k & 1) as u8;
                have += 1;
                if have == 6 {
                    out.push(ABC[cur as usize] as char);
                    (cur, have) = (0, 0);
                }
            }
        };
        // Слово это номер прошлого слова и буква. Одиночные буквы живут отдельно
        let mut single: HashMap<u16, u32> = HashMap::new();
        let mut pairs: HashMap<(u32, u16), u32> = HashMap::new();
        let (mut next, mut bits, mut left) = (3u32, 2u32, 2i64);
        // Текущее слово: его номер, а если это буква, которую ещё не называли, сама буква
        let mut w: Option<(u32, Option<u16>)> = None;
        let mut say = |w: (u32, Option<u16>), bits: &mut u32, left: &mut i64| {
            let mut step = |bits: &mut u32| {
                *left -= 1;
                if *left == 0 {
                    *left = 1 << *bits;
                    *bits += 1;
                }
            };
            if let Some(c) = w.1 {
                let long = c > 255;
                put(long as u32, *bits);
                put(c as u32, if long { 16 } else { 8 });
                step(bits);
            } else {
                put(w.0, *bits);
            }
            step(bits);
        };
        let mut named: std::collections::HashSet<u16> = Default::default();
        for c in s.encode_utf16() {
            let fresh = !single.contains_key(&c);
            if fresh {
                single.insert(c, next);
                next += 1;
            }
            match w {
                None => {}
                Some((id, _)) if pairs.contains_key(&(id, c)) => {
                    w = Some((pairs[&(id, c)], None));
                    continue;
                }
                Some(old) => {
                    if let Some(l) = old.1 {
                        named.insert(l);
                    }
                    say(old, &mut bits, &mut left);
                    pairs.insert((old.0, c), next);
                    next += 1;
                }
            }
            w = Some((single[&c], (!named.contains(&c)).then_some(c)));
        }
        if let Some(old) = w {
            say(old, &mut bits, &mut left);
        }
        put(2, bits);
        // Последнюю букву дополняем нулями. Лишняя пустая игре не мешает
        put(0, 6);
        while out.len() % 4 != 0 {
            out.push('=');
        }
        out
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn round_trip() {
            for s in ["", "a", "aaaaaaaaaaaaaaaa", "{\"a\":1,\"б\":[true,null]}", "名前名前名前 abcabcabcabc"] {
                assert_eq!(unpack(&pack(s)).as_deref(), Some(s));
            }
            let long: String = (0..60_000u32).map(|i| char::from_u32(0x20 + i.wrapping_mul(i) % 900).unwrap()).collect();
            assert_eq!(unpack(&pack(&long)).unwrap(), long);
            // Образцы самой библиотеки LZString, с которой собраны игры на MV
            assert_eq!(unpack("BIUwNmD2A0AEDukBOYAmBCIA").as_deref(), Some("Hello, world!"));
            assert_eq!(pack("Hello, world!"), "BIUwNmD2A0AEDukBOYAmBCIA");
            assert!(unpack("***").is_none() && unpack("AAAA").is_none());
        }
    }
}

/// Пары «номер, название» без пустых.
pub(crate) fn pairs(list: impl IntoIterator<Item = (usize, Option<String>)>) -> Vec<(usize, String)> {
    list.into_iter().filter_map(|(i, s)| Some((i, s?))).filter(|x| x.0 > 0 && !x.1.trim().is_empty()).collect()
}
