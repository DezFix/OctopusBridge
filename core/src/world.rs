//! Карты и события RPG Maker прямо из файлов: игра для этого не нужна.

use crate::{files, Res};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

fn load(p: &Path) -> Res<Value> {
    serde_json::from_str(&files::read_text(p)?).map_err(|e| files::err("Файл повреждён", p, e))
}

fn data(base: &Path, name: &str) -> PathBuf {
    base.join("data").join(name)
}

/// Файл карты, а для номера 0 общие события.
pub fn file(base: &Path, map: u32) -> PathBuf {
    data(base, &if map == 0 { "CommonEvents.json".into() } else { format!("Map{map:03}.json") })
}

/// Карты в том же порядке и с той же вложенностью, что у автора игры.
pub fn maps(base: &Path) -> Res<Vec<Value>> {
    let v = load(&data(base, "MapInfos.json"))?;
    let mut list: Vec<&Value> = v.as_array().into_iter().flatten().filter(|m| m["id"].is_u64()).collect();
    list.sort_by_key(|m| m["order"].as_u64().unwrap_or(0));
    let parent = |id: u64| list.iter().find(|m| m["id"] == id).and_then(|m| m["parentId"].as_u64()).unwrap_or(0);
    Ok(list
        .iter()
        .map(|m| {
            let (mut depth, mut up) = (0, m["parentId"].as_u64().unwrap_or(0));
            while up != 0 && depth < 12 {
                depth += 1;
                up = parent(up);
            }
            json!({"id": m["id"], "name": m["name"], "depth": depth})
        })
        .collect())
}

pub fn map(base: &Path, id: u32) -> Res<Value> {
    let p = file(base, id);
    let m = load(&p)?;
    let changed = files::backup_path(&p).exists();
    if id == 0 {
        return Ok(json!({"events": m, "changed": changed}));
    }
    let sets = load(&data(base, "Tilesets.json")).unwrap_or_default();
    let set = &sets[m["tilesetId"].as_u64().unwrap_or(0) as usize];
    let sys = load(&data(base, "System.json")).unwrap_or_default();
    Ok(json!({"map": m, "sheets": set["tilesetNames"], "flags": set["flags"], "tile": sys["tileSize"].as_u64().unwrap_or(48), "changed": changed}))
}

/// Названия всего, на что ссылаются события: переключатели, предметы, навыки.
pub fn names(base: &Path) -> Value {
    let sys = load(&data(base, "System.json")).unwrap_or_default();
    let mut out = Map::new();
    out.insert("switches".into(), sys["switches"].clone());
    out.insert("vars".into(), sys["variables"].clone());
    out.insert("etypes".into(), sys["equipTypes"].clone());
    for (key, name) in [
        ("items", "Items"), ("weapons", "Weapons"), ("armors", "Armors"), ("skills", "Skills"), ("states", "States"), ("actors", "Actors"),
        ("classes", "Classes"), ("troops", "Troops"), ("commons", "CommonEvents"), ("anims", "Animations"),
    ] {
        let v = load(&data(base, &format!("{name}.json"))).unwrap_or_default();
        let list: Vec<Value> = v
            .as_array()
            .into_iter()
            .flatten()
            .filter(|x| x["id"].is_u64() && x["name"].as_str().is_some_and(|s| !s.is_empty()))
            .map(|x| json!([x["id"], x["name"], x["etypeId"]]))
            .collect();
        out.insert(key.into(), list.into());
    }
    out.into()
}

/// Список команд обязан кончаться пустой: иначе игра выйдет за его край и упадёт.
fn list_ok(v: &Value) -> bool {
    v.as_array().is_some_and(|l| {
        l.last().is_some_and(|c| c["code"] == 0) && l.iter().all(|c| c["code"].is_u64() && c["indent"].is_u64() && c["parameters"].is_array())
    })
}

/// Записать событие в файл игры. `null` удаляет событие с карты.
pub fn save_event(base: &Path, map: u32, index: usize, ev: Value) -> Res<()> {
    let ok = match map {
        0 => ev["id"] == index && list_ok(&ev["list"]),
        _ => ev.is_null() || (ev["id"] == index && ev["x"].is_u64() && ev["y"].is_u64() && ev["pages"].as_array().is_some_and(|p| !p.is_empty() && p.iter().all(|p| list_ok(&p["list"])))),
    };
    if !ok || index == 0 {
        return Err("Событие собрано неверно, файл игры не изменён.".into());
    }
    let p = file(base, map);
    let mut m = load(&p)?;
    let list = if map == 0 { m.as_array_mut() } else { m["events"].as_array_mut() }.ok_or("В файле нет списка событий.")?;
    // Новое событие может встать только сразу за последним
    if index > list.len() || (map == 0 && index == list.len()) {
        return Err("Нет события с таким номером.".into());
    }
    if index == list.len() {
        list.push(ev);
    } else {
        list[index] = ev;
    }
    files::backup_once(&p)?;
    files::atomic_write(&p, &serde_json::to_vec(&m).map_err(|e| e.to_string())?)
}
