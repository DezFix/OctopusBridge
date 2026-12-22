//! Файлы игры: картинки, звук, видео. Показать, сохранить, заменить, вернуть.

use crate::detect::{Engine, Game};
use crate::rpa::Rpa;
use crate::{files, rpgm, twine, Res};
use serde::Serialize;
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
    dir: PathBuf,
    key: Option<Vec<u8>>,
    packs: Vec<(String, Rpa)>,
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
        "mp4" | "m4v" => "video/mp4",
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
        "avi" | "mpg" | "mpeg" | "wmv" => "video",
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
        let (dir, key, packs) = match game.engine {
            Engine::Rpgm => {
                let b = rpgm::base(&game.root);
                let k = find_key(&b);
                (b, k, vec![])
            }
            Engine::Renpy => {
                let d = game.root.join("game");
                let packs = files::walk(&d)
                    .into_iter()
                    .filter(|p| files::ext(p) == "rpa")
                    // Архив с защитой автора пропускаем: остальные файлы всё равно покажем
                    .filter_map(|p| Some((p.strip_prefix(&d).ok()?.to_string_lossy().replace('\\', "/"), Rpa::open(&p).ok()?)))
                    .collect();
                (d, None, packs)
            }
            Engine::Twine => (game.root.clone(), None, vec![]),
        };
        Assets { engine: game.engine, dir, key, packs }
    }

    fn shown(&self, p: &str) -> bool {
        if p.ends_with(".ob_backup") || p.ends_with(".ob_tmp") || p.contains("OctopusBridge") || p.contains("ob_octopus") {
            return false;
        }
        let top = p.split('/').next().unwrap_or("");
        match self.engine {
            Engine::Rpgm => matches!(top, "img" | "audio" | "movies" | "fonts" | "effects" | "data" | "js") && p.contains('/'),
            Engine::Renpy => !matches!(top, "saves" | "cache") && !matches!(files::ext(Path::new(p)).as_str(), "rpa" | "rpyc" | "rpymc" | "rpyb" | "py" | "pyc" | "pyo"),
            // Рядом с html могут лежать личные файлы человека
            Engine::Twine => !matches!(kind(p), "other" | "text"),
        }
    }

    pub fn list(&self) -> Vec<Item> {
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
            for (p, (_, len, _)) in &rpa.index {
                // Файл из папки главнее архива: игра возьмёт его
                if self.shown(p) && !loose.contains(&p.to_lowercase()) {
                    out.push(Item { path: p.clone(), size: *len, kind: kind(p), pack: Some(name.clone()), changed: false });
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
        let p: PathBuf = pack.unwrap_or(path).split('/').collect();
        self.dir.join(p)
    }

    pub fn read(&self, path: &str, pack: Option<&str>) -> Res<Vec<u8>> {
        if let Some(name) = pack {
            let (_, r) = self.packs.iter().find(|(n, _)| n == name).ok_or("Архив не найден.")?;
            return r.read(path);
        }
        let p = self.disk(path)?;
        let mut d = std::fs::read(&p).map_err(|e| files::err("Не удалось прочитать", &p, e))?;
        if d.starts_with(SIGN) {
            let key = self.key.as_ref().ok_or("Файл зашифрован, а ключа в игре нет.")?;
            d.drain(..16);
            xor(&mut d, key);
        }
        Ok(d)
    }

    pub fn replace(&self, path: &str, pack: Option<&str>, mut data: Vec<u8>) -> Res<()> {
        if !matches!(kind(path), "image" | "audio" | "video" | "font") {
            return Err("Заменять можно картинки, звук, видео и шрифты.".into());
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
