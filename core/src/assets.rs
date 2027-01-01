//! Файлы игры: картинки, звук, видео. Показать, сохранить, заменить, вернуть.

use crate::detect::{Engine, Game};
use crate::pck::Pck;
use crate::pack::Pack;
use crate::rpa::Rpa;
use crate::{files, godot, gres, rgss, rpgm, twine, tyrano, wolf, Res};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const SIGN: &[u8; 16] = b"RPGMV\0\0\0\0\x03\x01\0\0\0\0\0";
/// Пометка вместо копии: такого файла в папке не было, он лежал в архиве.
const NONE: &[u8] = b"OctopusBridge: no file";

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Item {
    pub path: String,
    pub size: u64,
    pub kind: &'static str,
    /// Архив, в котором лежит файл.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pack: Option<String>,
    /// Заменён через программу, исходный сохранён рядом.
    pub changed: bool,
}

pub struct Assets {
    engine: Engine,
    root: PathBuf,
    dir: PathBuf,
    key: Option<Vec<u8>>,
    packs: Vec<(String, Pack)>,
    /// Где в архиве начинается сама игра.
    inner: String,
    godot: Option<Godot>,
}

/// Архив Godot и имена файлов, какими их знал автор.
struct Godot {
    pack: String,
    pck: Pck,
    names: BTreeMap<String, String>,
}

/// Настоящее расширение: игры на RPG Maker прячут png и ogg под своими именами.
pub fn real_ext(path: &str) -> String {
    let e = files::ext(Path::new(path));
    match e.as_str() {
        "rpgmvp" => "png".into(),
        "rpgmvo" => "ogg".into(),
        "rpgmvm" => "m4a".into(),
        _ => e.strip_suffix('_').unwrap_or(&e).into(),
    }
}

pub fn mime(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "mp3" => "audio/mpeg",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        "flac" => "audio/flac",
        "mp4" | "m4v" | "mov" => "video/mp4",
        "webm" | "mkv" => "video/webm",
        "ogv" => "video/ogg",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        _ => return None,
    })
}

pub fn kind(path: &str) -> &'static str {
    let e = real_ext(path);
    match e.as_str() {
        "avi" | "mpg" | "mpeg" | "wmv" | "flv" => "video",
        "rpy" | "txt" | "md" | "csv" | "yaml" | "yml" | "xml" | "ini" | "json" | "js" | "css" | "html" | "htm" | "rpym" => "text",
        _ => mime(&e).and_then(|m| m.split('/').next()).unwrap_or("other"),
    }
}

fn xor(data: &mut [u8], key: &[u8]) {
    data.iter_mut().zip(key).for_each(|(b, k)| *b ^= k);
}

/// Ключ лежит в настройках игры, а у старых сборок в её коде.
fn find_key(base: &Path) -> Option<Vec<u8>> {
    let from = |p: &str, rx: &str| {
        let t = files::read_text(&base.join(p)).ok()?;
        Some(regex::Regex::new(rx).ok()?.captures(&t)?[1].to_string())
    };
    let hex = from("data/System.json", r#""encryptionKey"\s*:\s*"([0-9a-fA-F]{32})""#)
        .or_else(|| from("js/rpg_core.js", r#"encryptionKey["'=\s:]+([0-9a-fA-F]{32})"#))?;
    (0..16).map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()).collect()
}

impl Assets {
    pub fn open(game: &Game) -> Self {
        let mut inner = String::new();
        let (dir, key, packs) = match game.engine {
            Engine::Rpgm => {
                let b = rpgm::base(&game.root);
                let k = find_key(&b);
                let packed = crate::packed::find(&game.root, &game.start);
                inner = packed.as_ref().map(|p| p.prefix.clone()).unwrap_or_default();
                (b, k, packed.map(|p| (p.name(&game.root), p.pack)).into_iter().collect())
            }
            Engine::Renpy => {
                let d = game.root.join("game");
                let packs = files::walk(&d)
                    .into_iter()
                    .filter(|p| crate::rpa::is(p))
                    // Архив с защитой автора пропускаем: остальные файлы всё равно покажем
                    .filter_map(|p| Some((p.strip_prefix(&d).ok()?.to_string_lossy().replace('\\', "/"), Pack::Rpa(Rpa::open(&p).ok()?))))
                    .collect();
                (d, None, packs)
            }
            Engine::Rgss => (game.root.clone(), None, rgss::packs(&game.root).into_iter().map(|(n, p)| (n, Pack::Rgss(p))).collect()),
            Engine::Wolf => (game.root.clone(), None, wolf::packs(&game.root).into_iter().map(|(n, p)| (n, Pack::Dxa(p))).collect()),
            Engine::Tyrano => match tyrano::find(&game.root, Some(&game.start)) {
                Some(s) => {
                    inner = s.prefix.clone();
                    let name = |p: &Path| p.strip_prefix(&game.root).unwrap_or(p).to_string_lossy().replace('\\', "/");
                    let mut packs = vec![];
                    packs.extend(s.asar.map(|a| ("resources/app.asar".to_string(), Pack::Asar(a))));
                    if let tyrano::Kind::Zip(p) = &s.kind {
                        packs.extend(s.zip.map(|z| (name(p), Pack::Zip(z))));
                    }
                    let dir = match &s.kind {
                        tyrano::Kind::Folder(d) => d.clone(),
                        tyrano::Kind::Patched => game.root.join("resources/app/override"),
                        _ => game.root.clone(),
                    };
                    (dir, None, packs)
                }
                None => (game.root.clone(), None, vec![]),
            },
            Engine::Godot | Engine::Twine | Engine::Unity | Engine::Rm2k | Engine::Kirikiri | Engine::Qsp | Engine::Unreal => (game.root.clone(), None, vec![]),
        };
        let godot = (game.engine == Engine::Godot).then(|| {
            let pck = godot::open(game).ok()?;
            let pack = godot::find_pack(&game.start)?.file_name()?.to_string_lossy().into_owned();
            Some(Godot { names: godot::names(&pck), pack, pck })
        });
        Assets { engine: game.engine, root: game.root.clone(), dir, key, packs, inner, godot: godot.flatten() }
    }

    fn shown(&self, p: &str) -> bool {
        if p.ends_with(".ob_backup") || p.ends_with(".ob_tmp") || p.contains("OctopusBridge") || p.contains("ob_octopus") {
            return false;
        }
        let top = p.split('/').next().unwrap_or("");
        match self.engine {
            Engine::Rpgm => matches!(top, "img" | "audio" | "movies" | "fonts" | "effects" | "data" | "js") && p.contains('/'),
            Engine::Renpy => !matches!(top, "saves" | "cache") && !matches!(files::ext(Path::new(p)).as_str(), "rpa" | "rpyc" | "rpymc" | "rpyb" | "py" | "pyc" | "pyo"),
            // Сцены и скрипты показать нечем
            Engine::Godot => !matches!(kind(p), "other"),
            Engine::Rgss => matches!(top.to_lowercase().as_str(), "graphics" | "audio" | "fonts" | "movies") && p.contains('/'),
            Engine::Wolf => !matches!(kind(p), "other" | "text") && (p.starts_with("Data/") || files::ext(Path::new(p)) == "ttf"),
            Engine::Tyrano => top == "data" && !matches!(files::ext(Path::new(p)).as_str(), "ks" | "tjs"),
            // Рядом с html могут лежать личные файлы человека
            Engine::Twine | Engine::Unity | Engine::Rm2k | Engine::Kirikiri | Engine::Qsp | Engine::Unreal => !matches!(kind(p), "other" | "text"),
        }
    }

    pub fn list(&self) -> Vec<Item> {
        if let Some(g) = &self.godot {
            let size = |real: &String| g.pck.index.get(real).map_or(0, |e| e.size);
            let mut out: Vec<Item> = g.names.iter().filter(|(n, _)| self.shown(n)).map(|(n, real)| Item { path: n.clone(), size: size(real), kind: kind(n), pack: Some(g.pack.clone()), changed: false }).collect();
            // Ролики и картинки автор иногда кладёт рядом с игрой, мимо архива
            for p in files::walk(&self.dir) {
                let rel = p.strip_prefix(&self.dir).unwrap_or(&p).to_string_lossy().replace('\\', "/");
                if self.shown(&rel) && kind(&rel) != "text" && !rel.starts_with(crate::project::DIR) {
                    out.push(Item { size: p.metadata().map_or(0, |m| m.len()), kind: kind(&rel), path: rel, pack: None, changed: files::backup_path(&p).exists() });
                }
            }
            return out;
        }
        let mut out = vec![];
        for p in files::walk(&self.dir) {
            let Ok(rel) = p.strip_prefix(&self.dir) else { continue };
            let rel = rel.to_string_lossy().replace('\\', "/");
            if !self.shown(&rel) {
                continue;
            }
            let kind = kind(&rel);
            let size = p.metadata().map(|m| m.len()).unwrap_or(0);
            // У списка плагинов тоже есть копия, но её держит перевод
            let changed = !rel.starts_with("js/") && files::backup_path(&p).exists();
            out.push(Item { path: rel, size, kind, pack: None, changed });
        }
        let loose: std::collections::HashSet<String> = out.iter().map(|i| i.path.to_lowercase()).collect();
        for (name, rpa) in &self.packs {
            for (p, size) in rpa.list() {
                let Some(p) = p.strip_prefix(&self.inner) else { continue };
                let p = self.lift(name) + p;
                // Файл из папки главнее архива: игра возьмёт его
                if self.shown(&p) && !loose.contains(&p.to_lowercase()) {
                    out.push(Item { kind: kind(&p), path: p, size, pack: Some(name.clone()), changed: false });
                }
            }
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        out
    }

    /// Обычный файл на диске, который можно отдавать кусками.
    pub fn plain(&self, path: &str, pack: Option<&str>) -> Option<PathBuf> {
        if pack.is_some() || files::ext(Path::new(path)) != real_ext(path) {
            return None;
        }
        twine::inside(&self.dir, path)
    }

    pub fn disk(&self, path: &str) -> Res<PathBuf> {
        twine::inside(&self.dir, path).ok_or_else(|| "Файл не найден.".into())
    }

    /// Что показать в проводнике: сам файл или его архив.
    pub fn on_disk(&self, path: &str, pack: Option<&str>) -> PathBuf {
        if let Some(pack) = pack.filter(|_| self.godot.is_some()) {
            return self.dir.join(pack);
        }
        let p: PathBuf = pack.unwrap_or(path).split('/').collect();
        if pack.is_some() && matches!(self.engine, Engine::Tyrano | Engine::Rpgm) { self.root.join(p) } else { self.dir.join(p) }
    }

    /// Архив Wolf это бывшая папка: показываем файлы так, будто она на месте.
    fn lift(&self, pack: &str) -> String {
        if self.engine == Engine::Wolf { pack.trim_end_matches(".wolf").to_string() + "/" } else { String::new() }
    }

    pub fn read(&self, path: &str, pack: Option<&str>) -> Res<Vec<u8>> {
        if let Some(g) = self.godot.as_ref().filter(|_| pack.is_some()) {
            let real = g.names.get(path).ok_or("Файл не найден.")?;
            return unwrap(real, g.pck.read(real)?);
        }
        if let Some(name) = pack {
            let (_, r) = self.packs.iter().find(|(n, _)| n == name).ok_or("Архив не найден.")?;
            let path = path.strip_prefix(&self.lift(name)).unwrap_or(path);
            let mut d = r.read(&format!("{}{path}", self.inner))?;
            if self.engine == Engine::Rpgm {
                self.open_up(&mut d)?;
            }
            return Ok(d);
        }
        let p = self.disk(path)?;
        let mut d = std::fs::read(&p).map_err(|e| files::err("Не удалось прочитать", &p, e))?;
        self.open_up(&mut d)?;
        Ok(d)
    }

    /// Каким файл был до замены: переведённую картинку правим от исходной.
    pub fn original(&self, path: &str, pack: Option<&str>) -> Res<Vec<u8>> {
        let bak = twine::inside(&self.dir, path).filter(|p| pack.is_none() && files::backup_path(p).is_file());
        let Some(p) = bak else { return self.read(path, pack) };
        let mut d = files::read_backup(&p)?;
        if d == NONE {
            let name = self.packs.iter().find(|(_, r)| r.list().iter().any(|(n, _)| n == path)).ok_or("Файл не найден.")?.0.clone();
            return self.read(path, Some(&name));
        }
        self.open_up(&mut d)?;
        Ok(d)
    }

    fn open_up(&self, d: &mut Vec<u8>) -> Res<()> {
        if d.starts_with(SIGN) {
            let key = self.key.as_ref().ok_or("Файл зашифрован, а ключа в игре нет.")?;
            d.drain(..16);
            xor(d, key);
        }
        Ok(())
    }

    pub fn replace(&self, path: &str, pack: Option<&str>, mut data: Vec<u8>) -> Res<()> {
        if !matches!(kind(path), "image" | "audio" | "video" | "font") {
            return Err("Заменять можно картинки, звук, видео и шрифты.".into());
        }
        if self.engine == Engine::Godot && pack.is_some() {
            return Err("Файлы Godot лежат в одном архиве, менять их программа не умеет.".into());
        }
        if pack.is_some() && self.engine != Engine::Renpy {
            return Err("Этот файл лежит в архиве игры, менять его программа не умеет.".into());
        }
        if data.is_empty() {
            return Err("Выбранный файл пустой.".into());
        }
        if pack.is_some() {
            // Архив не трогаем: Ren'Py сначала смотрит в папку
            if path.split('/').any(|s| s == ".." || s.contains(':')) {
                return Err("Недопустимое имя файла.".into());
            }
            let p = self.dir.join(path);
            files::atomic_write(&files::backup_path(&p), NONE)?;
            return files::atomic_write(&p, &data);
        }
        let p = self.disk(path)?;
        let old = std::fs::read(&p).map_err(|e| files::err("Не удалось прочитать", &p, e))?;
        if old.starts_with(SIGN) {
            let key = self.key.as_ref().ok_or("Файл зашифрован, а ключа в игре нет.")?;
            xor(&mut data, key);
            data.splice(0..0, SIGN.iter().copied());
        }
        files::backup_once(&p)?;
        files::atomic_write(&p, &data)
    }

    pub fn restore(&self, path: &str) -> Res<()> {
        restore(&self.disk(path)?)
    }
}

/// Godot при сборке игры прячет картинки и звук в свои форматы. Достаём обратно.
fn unwrap(name: &str, d: Vec<u8>) -> Res<Vec<u8>> {
    let find = |sign: &[u8]| d.windows(sign.len()).take(256).position(|w| w == sign);
    match files::ext(Path::new(name)).as_str() {
        "ctex" | "stex" => {
            if let Some(i) = find(b"\x89PNG\r\n") {
                let end = d[i..].windows(4).position(|w| w == b"IEND").map_or(d.len(), |e| (i + e + 8).min(d.len()));
                return Ok(d[i..end].to_vec());
            }
            if let Some(i) = find(b"RIFF").filter(|i| d.get(i + 8..i + 12) == Some(b"WEBP")) {
                let len = u32::from_le_bytes(d[i + 4..i + 8].try_into().unwrap()) as usize + 8;
                return Ok(d[i..(i + len).min(d.len())].to_vec());
            }
            Err("Картинка сжата для видеокарты, открыть её программа не умеет.".into())
        }
        "oggstr" | "mp3str" | "fontdata" | "oggvorbisstr" | "sample" => sound(&gres::parse(&d)?).ok_or_else(|| "Такой звук программа открыть не умеет.".into()),
        _ => Ok(d),
    }
}

fn sound(parts: &[gres::Part]) -> Option<Vec<u8>> {
    use gres::Var;
    if let Some(p) = parts.iter().find(|p| p.kind == "OggPacketSequence") {
        return ogg(p);
    }
    let p = parts.last()?;
    let Var::Bytes(data) = p.get("data")? else { return None };
    if !matches!(p.kind.as_str(), "AudioStreamSample" | "AudioStreamWAV") {
        return Some(data.clone());
    }
    let int = |k: &str, no: i64| p.get(k).and_then(Var::int).unwrap_or(no);
    // 0: 8 бит со знаком, 1: 16 бит, остальное сжато
    let wide = match int("format", 0) {
        0 => 1u32,
        1 => 2,
        _ => return None,
    };
    let (rate, ch) = (int("mix_rate", 44100) as u32, if p.get("stereo") == Some(&Var::Bool(true)) { 2u32 } else { 1 });
    let mut out = b"RIFF".to_vec();
    out.extend((36 + data.len() as u32).to_le_bytes());
    out.extend(b"WAVEfmt \x10\0\0\0\x01\0");
    out.extend((ch as u16).to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * ch * wide).to_le_bytes());
    out.extend(((ch * wide) as u16).to_le_bytes());
    out.extend((wide as u16 * 8).to_le_bytes());
    out.extend(b"data");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data.iter().map(|b| if wide == 1 { b ^ 0x80 } else { *b }));
    Some(out)
}

/// Godot 4 разбирает ogg на пакеты. Собираем из них обычный файл.
fn ogg(p: &gres::Part) -> Option<Vec<u8>> {
    use gres::Var;
    let (Var::List(pages), Var::Ints(at)) = (p.get("packet_data")?, p.get("granule_positions")?) else { return None };
    let (mut out, mut n) = (vec![], 0u32);
    for (i, page) in pages.iter().enumerate() {
        let Var::List(packets) = page else { return None };
        let (mut lace, mut body) = (vec![], vec![]);
        for b in packets {
            let Var::Bytes(b) = b else { return None };
            lace.extend(std::iter::repeat_n(255u8, b.len() / 255));
            lace.push((b.len() % 255) as u8);
            body.extend(b);
        }
        // В одной странице не больше 255 отрезков, длинный пакет переходит дальше
        let (mut from, mut glued) = (0, false);
        let chunks: Vec<&[u8]> = lace.chunks(255).collect();
        for (k, l) in chunks.iter().enumerate() {
            let len: usize = l.iter().map(|x| *x as usize).sum();
            let last = i + 1 == pages.len() && k + 1 == chunks.len();
            let start = out.len();
            out.extend(b"OggS\0");
            out.push(glued as u8 | if n == 0 { 2 } else { 0 } | if last { 4 } else { 0 });
            out.extend(at.get(i).copied().unwrap_or(0).to_le_bytes());
            out.extend(1u32.to_le_bytes());
            out.extend(n.to_le_bytes());
            out.extend([0; 4]);
            out.push(l.len() as u8);
            out.extend(*l);
            out.extend(&body[from..from + len]);
            let sum = out[start..].iter().fold(0u32, |c, b| (0..8).fold(c ^ (*b as u32) << 24, |c, _| if c >> 31 != 0 { c << 1 ^ 0x04c1_1db7 } else { c << 1 }));
            out[start + 22..start + 26].copy_from_slice(&sum.to_le_bytes());
            glued = l.last() == Some(&255);
            from += len;
            n += 1;
        }
    }
    (n > 0).then_some(out)
}

/// Вернуть файл, каким он был до первой правки.
pub fn restore(p: &Path) -> Res<()> {
    let old = files::read_backup(p)?;
    if old == NONE {
        files::remove(p)?;
    } else {
        files::atomic_write(p, &old)?;
    }
    files::drop_backup(p);
    Ok(())
}
