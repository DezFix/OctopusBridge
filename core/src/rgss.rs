//! RPG Maker XP, VX и VX Ace. Данные игры не меняем: перед разделом Main в её
//! скриптах встаёт одна строка, которая загружает наш скрипт из `ob_translation`.

use crate::bridge::Session;
use crate::detect::Game;
use crate::marshal::{self, Val};
use crate::{files, mask, project, Found, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

const HOOK: &str = include_str!("../hooks/rgss_hook.rb");
const NAME: &str = "OctopusBridge";
/// Ошибка в нашем скрипте не должна мешать игре, поэтому `rescue Exception`.
const LOADER: &str = "begin\n  ob = 'ob_translation/live/hook.rb'\n  eval(File.open(ob, 'rb') { |f| f.read }, TOPLEVEL_BINDING, 'OctopusBridge') if File.exist?(ob)\nrescue Exception => e\n  File.open('ob_translation/live/error.txt', 'wb') { |f| f.write(e.class.to_s + \"\\n\" + e.backtrace.to_a[0, 5].join(\"\\n\")) } rescue nil\nend\n";

macro_rules! rx {
    ($e:expr) => {{
        static R: OnceLock<regex::Regex> = OnceLock::new();
        R.get_or_init(|| regex::Regex::new($e).unwrap())
    }};
}

// ── Архив ──

#[derive(Clone, Copy)]
pub struct Entry {
    at: u64,
    pub size: u32,
    key: u32,
    /// Где в архиве записаны имя и место файла.
    row: u64,
    name_key: u32,
}

pub struct Rgssad {
    path: PathBuf,
    version: u8,
    /// Ключ после последней записи: с него продолжится дописанное.
    key: u32,
    pub index: BTreeMap<String, Entry>,
}

fn step(k: u32) -> u32 {
    k.wrapping_mul(7).wrapping_add(3)
}

fn crypt(d: &mut [u8], mut key: u32) {
    for c in d.chunks_mut(4) {
        c.iter_mut().zip(key.to_le_bytes()).for_each(|(b, k)| *b ^= k);
        key = step(key);
    }
}

impl Rgssad {
    pub fn open(path: &Path) -> Res<Self> {
        let io = |e: std::io::Error| files::err("Не удалось открыть архив", path, e);
        let bad = || files::err("Не удалось открыть архив", path, "незнакомый формат");
        let mut f = std::io::BufReader::new(File::open(path).map_err(io)?);
        let total = f.get_ref().metadata().map_err(io)?.len();
        let mut h = [0; 8];
        f.read_exact(&mut h).map_err(io)?;
        if &h[..7] != b"RGSSAD\0" || !matches!(h[7], 1 | 3) {
            return Err(bad());
        }
        let mut a = Rgssad { path: path.into(), version: h[7], key: 0xDEAD_CAFE, index: BTreeMap::new() };
        let mut at = 8u64;
        let num = |at: &mut u64, f: &mut std::io::BufReader<File>| -> Res<u32> {
            let mut b = [0; 4];
            f.read_exact(&mut b).map_err(io)?;
            *at += 4;
            Ok(u32::from_le_bytes(b))
        };
        if a.version == 3 {
            a.key = num(&mut at, &mut f)?.wrapping_mul(9).wrapping_add(3);
        }
        while at < total {
            let row = at;
            if a.version == 3 {
                let off = num(&mut at, &mut f)? ^ a.key;
                if off == 0 {
                    break;
                }
                let (size, key, len) = (num(&mut at, &mut f)? ^ a.key, num(&mut at, &mut f)? ^ a.key, num(&mut at, &mut f)? ^ a.key);
                if len > 4096 || off as u64 + size as u64 > total {
                    return Err(bad());
                }
                let mut n = vec![0; len as usize];
                f.read_exact(&mut n).map_err(io)?;
                at += len as u64;
                n.iter_mut().enumerate().for_each(|(i, b)| *b ^= a.key.to_le_bytes()[i % 4]);
                a.index.insert(String::from_utf8_lossy(&n).replace('\\', "/"), Entry { at: off as u64, size, key, row, name_key: a.key });
            } else {
                let len = num(&mut at, &mut f)? ^ a.key;
                a.key = step(a.key);
                if len > 4096 {
                    return Err(bad());
                }
                let mut n = vec![0; len as usize];
                f.read_exact(&mut n).map_err(io)?;
                at += len as u64;
                let name_key = a.key;
                for b in &mut n {
                    *b ^= a.key as u8;
                    a.key = step(a.key);
                }
                let size = num(&mut at, &mut f)? ^ a.key;
                a.key = step(a.key);
                if at + size as u64 > total {
                    return Err(bad());
                }
                a.index.insert(String::from_utf8_lossy(&n).replace('\\', "/"), Entry { at, size, key: a.key, row, name_key });
                f.seek_relative(size as i64).map_err(io)?;
                at += size as u64;
            }
        }
        if a.index.is_empty() { Err(bad()) } else { Ok(a) }
    }

    fn find(&self, name: &str) -> Option<&Entry> {
        self.index.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|x| x.1)
    }

    pub fn read(&self, name: &str) -> Res<Vec<u8>> {
        let e = self.find(name).ok_or("Файла нет в архиве")?;
        let io = |e: std::io::Error| files::err("Не удалось прочитать архив", &self.path, e);
        let mut f = File::open(&self.path).map_err(io)?;
        f.seek(SeekFrom::Start(e.at)).map_err(io)?;
        let mut d = vec![0; e.size as usize];
        f.read_exact(&mut d).map_err(io)?;
        crypt(&mut d, e.key);
        Ok(d)
    }

    /// Какие байты поменять и что дописать, чтобы игра прочла другой файл `name`.
    /// Прежний остаётся в архиве, поэтому вернуть всё можно за мгновение.
    fn swap(&self, name: &str, mut data: Vec<u8>) -> Res<(Vec<Patch>, Vec<u8>)> {
        let e = self.find(name).ok_or("Файла нет в архиве")?;
        let end = self.path.metadata().map_err(|e| files::err("Не удалось прочитать", &self.path, e))?.len();
        let size = data.len() as u32;
        if end + data.len() as u64 > u32::MAX as u64 {
            return Err("Архив игры больше 4 ГБ, такой программа не меняет.".into());
        }
        if self.version == 3 {
            crypt(&mut data, e.key);
            let now = [(e.at as u32 ^ self.key).to_le_bytes(), (e.size ^ self.key).to_le_bytes()].concat();
            let new = [(end as u32 ^ self.key).to_le_bytes(), (size ^ self.key).to_le_bytes()].concat();
            return Ok((vec![Patch { at: e.row, now, new }], data));
        }
        // В старом формате таблицы нет: прежнюю запись переименовываем, новую ставим в конец
        let real = self.index.keys().find(|n| n.eq_ignore_ascii_case(name)).unwrap().replace('/', "\\");
        let last = real.len() - 1;
        let k = (0..last).fold(self.name_key(e), |k, _| step(k)) as u8;
        let was = real.as_bytes()[last];
        let patch = Patch { at: e.row + 4 + last as u64, now: vec![was ^ k], new: vec![b'_' ^ k] };
        let mut key = self.key;
        let mut out = (real.len() as u32 ^ key).to_le_bytes().to_vec();
        key = step(key);
        for b in real.bytes() {
            out.push(b ^ key as u8);
            key = step(key);
        }
        out.extend((size ^ key).to_le_bytes());
        key = step(key);
        crypt(&mut data, key);
        out.extend(data);
        Ok((vec![patch], out))
    }

    fn name_key(&self, e: &Entry) -> u32 {
        e.name_key
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Patch {
    at: u64,
    now: Vec<u8>,
    new: Vec<u8>,
}

/// Что изменено в архиве. Пишется раньше самой правки: даже после сбоя
/// посреди записи по этому файлу всё возвращается назад.
#[derive(Serialize, Deserialize)]
struct Note {
    pack: String,
    len: u64,
    full: u64,
    patches: Vec<Patch>,
}

fn note_path(root: &Path) -> PathBuf {
    root.join(project::DIR).join("rgss.json")
}

fn note(root: &Path) -> Option<Note> {
    serde_json::from_str(&files::read_text(&note_path(root)).ok()?).ok()
}

fn revert(root: &Path) -> Res<()> {
    let Some(n) = note(root) else { return Ok(()) };
    let p = root.join(&n.pack);
    let io = |e: std::io::Error| files::err("Не удалось вернуть архив", &p, e);
    let _open = files::unlock(&p);
    let mut f = OpenOptions::new().read(true).write(true).open(&p).map_err(io)?;
    let len = f.metadata().map_err(io)?.len();
    let same = |f: &mut File, at: u64, want: &[u8]| -> std::io::Result<bool> {
        let mut b = vec![0; want.len()];
        f.seek(SeekFrom::Start(at))?;
        f.read_exact(&mut b)?;
        Ok(b == want)
    };
    // Игру могли обновить: чужой архив не трогаем
    let mut ours = len >= n.len && len <= n.full;
    for x in &n.patches {
        ours = ours && (same(&mut f, x.at, &x.new).map_err(io)? || same(&mut f, x.at, &x.now).map_err(io)?);
    }
    if ours {
        for x in &n.patches {
            f.seek(SeekFrom::Start(x.at)).and_then(|_| f.write_all(&x.now)).map_err(io)?;
        }
        f.set_len(n.len).and_then(|_| f.sync_all()).map_err(io)?;
    }
    drop(f);
    files::remove(&note_path(root))?;
    Ok(())
}

// ── Устройство игры ──

struct Site {
    /// 1: XP, 2: VX, 3: Ace.
    version: u8,
    pack: Option<Rgssad>,
    scripts: String,
}

fn ini(root: &Path, key: &str) -> Option<String> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(root).ok()?.flatten().map(|e| e.path()).filter(|p| files::ext(p) == "ini").collect();
    all.sort_by_key(|p| !p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("game.ini")));
    all.iter().find_map(|p| {
        let t = crate::tyrano::text(&std::fs::read(p).ok()?);
        t.lines().find_map(|l| l.split_once('=').filter(|x| x.0.trim().eq_ignore_ascii_case(key)).map(|x| x.1.trim().to_string())).filter(|s| !s.is_empty())
    })
}

fn pack_path(root: &Path) -> Option<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(root).ok()?.flatten().map(|e| e.path()).filter(|p| matches!(files::ext(p).as_str(), "rgssad" | "rgss2a" | "rgss3a")).collect();
    all.sort_by_key(|p| !p.file_stem().is_some_and(|n| n.eq_ignore_ascii_case("game")));
    all.into_iter().next()
}

fn version(root: &Path) -> Option<u8> {
    if let Some(p) = pack_path(root) {
        return Some(match files::ext(&p).as_str() {
            "rgssad" => 1,
            "rgss2a" => 2,
            _ => 3,
        });
    }
    let has = |e: &str| root.join("Data").join(format!("System.{e}")).is_file() || root.join("Data").join(format!("Scripts.{e}")).is_file();
    [("rxdata", 1), ("rvdata2", 3), ("rvdata", 2)].iter().find(|x| has(x.0)).map(|x| x.1)
}

pub fn label(root: &Path) -> Option<&'static str> {
    version(root).map(|v| ["RPG Maker XP", "RPG Maker VX", "RPG Maker VX Ace"][v as usize - 1])
}

pub fn title(root: &Path) -> Option<String> {
    ini(root, "Title")
}

/// Названия переменных, предметов и героев: нужны, чтобы показать сохранение.
pub fn names(root: &Path) -> crate::saves::Names {
    let Ok(site) = Site::open(root) else { return Default::default() };
    let ext = ["rxdata", "rvdata", "rvdata2"][site.version as usize - 1];
    let read = |n: &str| site.read(root, &format!("Data/{n}.{ext}")).ok().and_then(|d| marshal::load(&d)).unwrap_or(Val::Nil);
    let rows = |n: &str| crate::saves::pairs(read(n).list().iter().map(|x| x.get("name").text()).enumerate());
    let system = read("System");
    let plain = |k: &str| crate::saves::pairs(system.get(k).list().iter().map(Val::text).enumerate());
    crate::saves::Names { vars: plain("variables"), flags: plain("switches"), items: rows("Items"), weapons: rows("Weapons"), armors: rows("Armors"), actors: rows("Actors") }
}

pub fn packs(root: &Path) -> Vec<(String, Rgssad)> {
    pack_path(root).and_then(|p| Some((p.file_name()?.to_string_lossy().into_owned(), Rgssad::open(&p).ok()?))).into_iter().collect()
}

impl Site {
    fn open(root: &Path) -> Res<Self> {
        let version = version(root).ok_or("В игре нет данных RPG Maker.")?;
        let pack = pack_path(root).map(|p| Rgssad::open(&p)).transpose()?;
        let ext = ["rxdata", "rvdata", "rvdata2"][version as usize - 1];
        let scripts = ini(root, "Scripts").map(|s| s.replace('\\', "/")).unwrap_or(format!("Data/Scripts.{ext}"));
        Ok(Site { version, pack, scripts })
    }

    /// Архив главнее папки: так же ищет файлы сам движок.
    fn read(&self, root: &Path, name: &str) -> Res<Vec<u8>> {
        if let Some(p) = self.pack.as_ref().filter(|p| p.find(name).is_some()) {
            return p.read(name);
        }
        let p = root.join(name);
        std::fs::read(&p).map_err(|e| files::err("Не удалось прочитать", &p, e))
    }

    fn data(&self, root: &Path) -> Vec<String> {
        let ext = Path::new(&self.scripts).extension().unwrap_or_default().to_string_lossy().to_lowercase();
        let packed = self.pack.iter().flat_map(|p| p.index.keys().cloned());
        let loose = files::walk(&root.join("Data")).into_iter().filter_map(|p| Some(p.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/")));
        let mut v: Vec<String> = packed.chain(loose).filter(|n| files::ext(Path::new(n)) == ext && n.to_lowercase().starts_with("data/")).collect();
        v.sort_by_key(|n| n.to_lowercase());
        v.dedup_by_key(|n| n.to_lowercase());
        v
    }
}

type Script = (i64, Vec<u8>, Vec<u8>);

fn read_scripts(d: &[u8]) -> Option<Vec<Script>> {
    marshal::load(d)?
        .list()
        .iter()
        .map(|x| match x.list() {
            [id, Val::Str(n), Val::Str(c), ..] => Some((id.int(), n.clone(), c.clone())),
            _ => None,
        })
        .collect()
}

fn unzip(d: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    let _ = flate2::read::ZlibDecoder::new(d).take(16 << 20).read_to_end(&mut out);
    out
}

/// Код игры по разделам и файлы, где он бывает в событиях. `None`: не прочитался.
pub fn sources(game: &Game) -> Vec<(String, Option<String>)> {
    let root = &game.root;
    let Ok(site) = Site::open(root) else { return vec![("Scripts".into(), None)] };
    let mut out = vec![];
    match site.read(root, &site.scripts).ok().and_then(|d| read_scripts(&d)) {
        Some(list) => {
            for (i, s) in list.iter().enumerate() {
                let t = String::from_utf8_lossy(&unzip(&s.2)).into_owned();
                // Наш загрузчик узнаём по коду, а не по имени: имя мог взять кто угодно
                if t != LOADER && !t.trim().is_empty() {
                    let name = Val::Str(s.1.clone()).text().filter(|n| !n.trim().is_empty()).unwrap_or(format!("{}", i + 1));
                    out.push((format!("Scripts: {name}"), Some(t)));
                }
            }
        }
        None => out.push((site.scripts.clone(), None)),
    }
    for n in site.data(root).into_iter().filter(|n| !n.eq_ignore_ascii_case(&site.scripts)) {
        out.push((n.clone(), site.read(root, &n).ok().map(|d| String::from_utf8_lossy(&d).into_owned())));
    }
    out
}

/// Перед каким разделом встать: после него игра уже не вернётся.
fn main_at(list: &[Script]) -> Option<usize> {
    let code: Vec<String> = list.iter().map(|s| String::from_utf8_lossy(&unzip(&s.2)).into_owned()).collect();
    let runs = rx!(r"(?m)^\s*(rgss_main\b|SceneManager\.run\b|\$scene\s*=\s*Scene_)");
    let loops = rx!(r"(?m)^\s*(rgss_main\b|SceneManager\.run\b|while\s+\$scene\b)");
    code.iter()
        .rposition(|c| runs.is_match(c) && loops.is_match(c))
        .or_else(|| list.iter().rposition(|s| s.1.eq_ignore_ascii_case(b"main")))
        .or_else(|| code.iter().rposition(|c| !c.trim().is_empty()))
}

// ── Текст ──

pub fn extract(game: &Game) -> Res<Vec<Found>> {
    let site = Site::open(&game.root)?;
    let mut out = Out::default();
    let mut names = vec![];
    let mut read = 0;
    for n in site.data(&game.root) {
        let stem = Path::new(&n).file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if matches!(stem.as_str(), "Animations" | "Tilesets" | "Areas") {
            continue;
        }
        let Some(v) = site.read(&game.root, &n).ok().and_then(|d| if n.eq_ignore_ascii_case(&site.scripts) { None } else { marshal::load(&d) }) else { continue };
        read += 1;
        let map = stem.len() >= 6 && stem.starts_with("Map") && stem[3..].bytes().all(|b| b.is_ascii_digit());
        if map {
            out.add(v.get("display_name"), "Название карты");
            for e in v.get("events").each() {
                pages(&mut out, e, &format!("Карта {}", &stem[3..]));
            }
            continue;
        }
        let place = match stem.as_str() {
            "Actors" => "Персонажи",
            "Classes" => "Классы",
            "Enemies" => "Враги",
            "Skills" => "Навыки",
            "Items" => "Предметы",
            "Weapons" => "Оружие",
            "Armors" => "Броня",
            "States" => "Состояния",
            _ => "Меню",
        };
        match stem.as_str() {
            "CommonEvents" => v.each().iter().for_each(|e| commands(&mut out, e.get("list"), "Общие события")),
            "Troops" => v.each().iter().for_each(|e| pages(&mut out, e, "Бой")),
            "MapInfos" => names.extend(v.each().iter().map(|e| e.get("name").clone())),
            "System" => {
                out.add(v.get("game_title"), "Название игры");
                out.add(v.get("currency_unit"), place);
                for k in ["elements", "skill_types", "weapon_types", "armor_types"] {
                    v.get(k).list().iter().for_each(|s| out.add(s, place));
                }
                for words in [v.get("words"), v.get("terms")] {
                    if let Val::Obj(_, list) = words {
                        for (_, x) in list {
                            out.add(x, place);
                            x.list().iter().for_each(|s| out.add(s, place));
                        }
                    }
                }
                for k in ["variables", "switches"] {
                    names.extend(v.get(k).list().iter().cloned());
                }
            }
            "Actors" | "Classes" | "Enemies" | "Skills" | "Items" | "Weapons" | "Armors" | "States" => {
                for x in v.each() {
                    for f in ["name", "nickname", "description", "message1", "message2", "message3", "message4"] {
                        out.add(x.get(f), place);
                    }
                }
            }
            _ => {}
        }
    }
    if read == 0 {
        return Err("Не удалось прочитать данные игры: возможно, они зашифрованы.".into());
    }
    if let Some(list) = site.read(&game.root, &site.scripts).ok().and_then(|d| read_scripts(&d)) {
        list.iter().filter(|s| s.1 != NAME.as_bytes()).for_each(|s| code(&mut out, &String::from_utf8_lossy(&unzip(&s.2))));
    }
    names.iter().for_each(|n| out.add(n, "Для читов"));
    Ok(out.0)
}

#[derive(Default)]
struct Out(Vec<Found>);

impl Out {
    fn text(&mut self, s: &str, place: &str) {
        let s = s.replace('\r', "").trim().to_string();
        if s.chars().any(char::is_alphabetic) {
            let skip = mask::looks_like_code(&s);
            self.0.push(Found::new(s, place).skip(skip));
        }
    }
    fn add(&mut self, v: &Val, place: &str) {
        if let Some(s) = v.text() {
            self.text(&s, place);
        }
    }
}

fn pages(out: &mut Out, ev: &Val, place: &str) {
    ev.get("pages").each().iter().for_each(|p| commands(out, p.get("list"), place));
}

fn commands(out: &mut Out, list: &Val, place: &str) {
    let list = list.list();
    let mut i = 0;
    while i < list.len() {
        let c = &list[i];
        let args = c.get("parameters").list();
        let first = args.first().unwrap_or(&Val::Nil);
        i += 1;
        match c.get("code").int() {
            // XP и VX кладут первую строку в саму команду 101, а Ace туда пишет портрет
            k @ (101 | 105) => {
                let mut say: Vec<String> = if args.len() == 1 { first.text().into_iter().collect() } else { vec![] };
                let more = k + 300;
                while let Some(n) = list.get(i).filter(|n| n.get("code").int() == more) {
                    say.extend(n.get("parameters").list().first().and_then(Val::text));
                    i += 1;
                }
                out.text(&say.join("\n"), place);
            }
            102 => first.list().iter().for_each(|s| out.add(s, &format!("{place}, выбор"))),
            320 | 324 => {
                if let Some(s) = args.get(1) {
                    out.add(s, "Персонажи");
                }
            }
            122 | 355 | 655 | 111 => {
                for s in args.iter().filter_map(Val::text) {
                    literals(&s, |t| if shown(t) { out.text(t, place) });
                }
            }
            _ => {}
        }
    }
}

/// Похоже ли на надпись. Меняется только показ, но мусор в таблице не нужен.
fn shown(s: &str) -> bool {
    let cjk = s.chars().any(mask::is_cjk);
    let code = rx!(r"^[A-Za-z]+/|[{}=;]|^\w+\(|^%\S*$|\\[Ax]").is_match(s);
    s.chars().filter(|c| c.is_alphabetic()).count() > 1 && !code && !mask::looks_like_code(s) && (cjk || s.trim().contains(' '))
}

/// Скрипты игры: словарь `Vocab` целиком, в остальном то, что похоже на фразы.
fn code(out: &mut Out, t: &str) {
    let vocab = rx!(r"(?m)^\s*module\s+Vocab\b").is_match(t);
    let mut doc = false;
    for l in t.lines() {
        if l.starts_with("=begin") {
            doc = true;
        }
        if !doc && !rx!(r"^\s*(#|raise\b|print\b|p\b|require|alias)|msgbox|\bNoMethodError\b").is_match(l) {
            let constant = rx!(r"^\s*[A-Z]\w*\s*=").is_match(l);
            literals(l, |s| {
                if shown(s) {
                    out.text(s, "Скрипты");
                } else if (vocab || constant) && mask::looks_like_word(s) {
                    out.0.push(Found::new(s.trim(), "Скрипты").skip(!vocab));
                }
            });
        }
        if l.starts_with("=end") {
            doc = false;
        }
    }
}

/// Строки в кавычках. Со вставкой `#{...}` пропускаем: целиком её на экране не будет.
fn literals(t: &str, mut f: impl FnMut(&str)) {
    for c in rx!(r##"#[^{"'].*$|"((?:[^"\\]|\\.)*)"|'((?:[^'\\]|\\.)*)'"##).captures_iter(t) {
        let s = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
        if !s.contains("#{") {
            f(&s.replace("\\n", "\n").replace("\\\"", "\"").replace("\\'", "'").replace("\\\\", "\\"));
        }
    }
}

// ── Подключение ──

pub(crate) fn live(root: &Path) -> PathBuf {
    root.join(project::DIR).join("live")
}

pub fn installed(root: &Path) -> bool {
    live(root).join("hook.rb").is_file()
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "")
}

/// Та же строка, записанная иначе: пробелы, заглавные буквы, другие числа.
fn alike(src: &str, tr: &str) -> Vec<(String, String)> {
    let k = src.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = vec![];
    if !k.contains(['\\', '%']) {
        let big = k.to_uppercase();
        if big != k && !tr.contains('\\') {
            out.push((big, tr.to_uppercase()));
        }
        let re = rx!(r"\d+");
        let a: Vec<&str> = re.find_iter(&k).map(|m| m.as_str()).collect();
        let b: Vec<&str> = re.find_iter(tr).map(|m| m.as_str()).collect();
        let once = a.iter().enumerate().all(|(i, x)| !a[..i].contains(x) && b.contains(x));
        if !a.is_empty() && a.len() == b.len() && once {
            let mut n = 0;
            let from = re.replace_all(&k, |_: &regex::Captures| { n += 1; format!("%{n}") }).into_owned();
            let to = re.replace_all(tr, |c: &regex::Captures| format!("%{}", a.iter().position(|x| *x == &c[0]).unwrap() + 1)).into_owned();
            out.push((from, to));
        }
    }
    out.push((k, tr.into()));
    out
}

fn line(src: &str, tr: &str) -> String {
    alike(src, tr).iter().map(|(a, b)| format!("T\t{}\t{}\n", esc(a), esc(b))).collect()
}

pub fn install(game: &Game, dict: &Map<String, Value>, linked: bool, target: &str) -> Res<()> {
    let root = &game.root;
    let dir = live(root);
    let cyrillic = matches!(target, "ru" | "uk" | "be" | "bg" | "sr") as u8;
    words(root, dict, linked, &[("cyrillic", &cyrillic.to_string())])?;
    files::atomic_write(&dir.join("hook.rb"), HOOK.replace("\r\n", "\n").as_bytes())?;
    put(root)
}

/// Словарь и настройки для скрипта, который общается с программой через файлы.
pub(crate) fn words(root: &Path, dict: &Map<String, Value>, linked: bool, settings: &[(&str, &str)]) -> Res<()> {
    let dir = live(root);
    // Прошлая игра могла оборваться на полуслове: старые вопросы и ответы не нужны
    for n in ["ask.json", "ask.json.tmp", "answer.txt", "error.txt", "link.txt"] {
        files::remove(&dir.join(n))?;
    }
    let mut t: String = settings.iter().map(|(k, v)| format!("S\t{}\t{}\n", esc(k), esc(v))).collect();
    // Точные переводы идут последними и перебивают догадки
    let mut all: Vec<(String, String)> = dict.iter().filter_map(|(a, b)| Some((a, b.as_str()?))).flat_map(|(a, b)| alike(a, b)).collect();
    let exact: std::collections::HashSet<String> = dict.keys().map(|k| k.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    all.sort_by_key(|x| exact.contains(&x.0));
    all.iter().for_each(|(a, b)| t += &format!("T\t{}\t{}\n", esc(a), esc(b)));
    files::atomic_write(&dir.join("dict.txt"), t.as_bytes())?;
    if linked {
        files::atomic_write(&dir.join("link.txt"), b"1")?;
    }
    Ok(())
}

/// Вставить загрузчик в скрипты игры, если его там ещё нет.
fn put(root: &Path) -> Res<()> {
    let site = Site::open(root)?;
    let mut list = read_scripts(&site.read(root, &site.scripts)?).ok_or("Скрипты игры не читаются: подключить перевод некуда.")?;
    let was = list.len();
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
    let code = z.write_all(LOADER.as_bytes()).and_then(|_| z.finish()).map_err(|e| e.to_string())?;
    if list.iter().any(|s| s.1 == NAME.as_bytes() && s.2 == code) {
        return Ok(());
    }
    // Наш раздел от прошлой версии программы убираем
    list.retain(|s| s.1 != NAME.as_bytes());
    if list.len() != was {
        uninstall_scripts(root)?;
        return put(root);
    }
    let at = main_at(&list).ok_or("В скриптах игры не найден раздел Main: подключить перевод некуда.")?;
    list.insert(at, (77_000_777, NAME.into(), code));
    let new = marshal::scripts(&list, site.version == 3);
    if read_scripts(&new).as_ref() != Some(&list) {
        return Err("Скрипты игры не читаются: подключить перевод некуда.".into());
    }
    let Some(pack) = site.pack.as_ref().filter(|p| p.find(&site.scripts).is_some()) else {
        let p = root.join(&site.scripts);
        files::backup_once(&p)?;
        return files::atomic_write(&p, &new);
    };
    revert(root)?;
    let (patches, tail) = pack.swap(&site.scripts, new.clone())?;
    let io = |e: std::io::Error| files::err("Не удалось записать", &pack.path, e);
    let len = pack.path.metadata().map_err(io)?.len();
    let n = Note { pack: pack.path.file_name().unwrap_or_default().to_string_lossy().into_owned(), len, full: len + tail.len() as u64, patches };
    files::atomic_write(&note_path(root), &serde_json::to_vec_pretty(&n).map_err(|e| e.to_string())?)?;
    let write = || -> std::io::Result<()> {
        let _open = files::unlock(&pack.path);
        let mut f = OpenOptions::new().write(true).open(&pack.path)?;
        f.seek(SeekFrom::Start(len))?;
        f.write_all(&tail)?;
        f.sync_all()?;
        // Пока имя не переписано, игра видит прежний файл
        for x in &n.patches {
            f.seek(SeekFrom::Start(x.at))?;
            f.write_all(&x.new)?;
        }
        f.sync_all()
    };
    let ok = write().map_err(io).and_then(|_| if Rgssad::open(&pack.path)?.read(&site.scripts)? == new { Ok(()) } else { Err(files::err("Не удалось записать", &pack.path, "файл записался с ошибкой")) });
    if ok.is_err() {
        revert(root)?;
    }
    ok
}

fn uninstall_scripts(root: &Path) -> Res<()> {
    revert(root)?;
    let site = Site::open(root)?;
    let p = root.join(&site.scripts);
    if files::backup_path(&p).is_file() {
        files::atomic_write(&p, &files::read_backup(&p)?)?;
        files::drop_backup(&p);
    }
    Ok(())
}

pub fn uninstall(root: &Path) -> Res<()> {
    uninstall_scripts(root)?;
    drop_words(root)
}

pub(crate) fn drop_words(root: &Path) -> Res<()> {
    let dir = live(root);
    for p in files::walk(&dir) {
        files::remove(&p)?;
    }
    let _ = std::fs::remove_dir(&dir);
    Ok(())
}

/// Почему игра молчит. Текст ошибки не показываем, только её вид.
pub fn trouble(root: &Path) -> String {
    match files::read_text(&live(root).join("error.txt")) {
        Ok(t) => format!("Скрипт перевода не запустился в этой игре: {}.", t.lines().next().unwrap_or("?")),
        Err(_) => "Игра не вышла на связь. Скорее всего, автор защитил или переделал её скрипты.".into(),
    }
}

// ── Связь через файлы ──

/// Сети в старом Ruby нет: игра кладёт вопрос в файл, мы рядом кладём ответ.
/// Возвращает, был ли вопрос.
pub fn exchange(root: &Path, s: &Session) -> bool {
    let dir = live(root);
    let ask = dir.join("ask.json");
    let Ok(d) = std::fs::read(&ask) else { return false };
    let req: Value = serde_json::from_slice(&d).or_else(|_| serde_json::from_str(&String::from_utf8_lossy(&d))).unwrap_or(json!({}));
    let r = s.rpc(&req);
    let mut t = format!("R\t{}\nW\t{}\n", r["rev"], esc(r["want"].as_str().unwrap_or("")));
    for p in r["tr"].as_array().into_iter().flatten() {
        t += &line(p[0].as_str().unwrap_or(""), p[1].as_str().unwrap_or(""));
    }
    for c in r["cmds"].as_array().into_iter().flatten().filter_map(Value::as_object) {
        t += &format!("C\t{}", esc(c.get("op").and_then(Value::as_str).unwrap_or("")));
        for (k, v) in c.iter().filter(|x| x.0 != "op") {
            let v = match v {
                Value::Bool(b) => format!("b{}", *b as u8),
                Value::Number(n) => format!("n{n}"),
                Value::String(s) => format!("s{s}"),
                _ => continue,
            };
            t += &format!("\t{}={}", esc(k), esc(&v));
        }
        t.push('\n');
    }
    // Сначала ответ, потом убираем вопрос: так игра не успеет задать новый
    files::atomic_write(&dir.join("answer.txt"), t.as_bytes()).is_ok() && files::remove(&ask).is_ok()
}

/// Слушать игру, пока сеанс не закончится.
pub fn listen(root: PathBuf, s: Arc<Session>, alive: impl Fn() -> bool) {
    while alive() {
        exchange(&root, &s);
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
}
