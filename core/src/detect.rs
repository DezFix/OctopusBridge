//! Определение движка по устройству папки, а не по имени exe.

use crate::{files, Res};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Engine {
    #[serde(rename = "renpy")]
    Renpy,
    #[serde(rename = "rpgmaker")]
    Rpgm,
    #[serde(rename = "godot")]
    Godot,
    #[serde(rename = "twine")]
    Twine,
    /// TyranoScript, TyranoBuilder и AjinSyoujyo.
    #[serde(rename = "tyrano")]
    Tyrano,
    #[serde(rename = "wolf")]
    Wolf,
    /// RPG Maker XP, VX и VX Ace.
    #[serde(rename = "rgss")]
    Rgss,
    #[serde(rename = "unity")]
    Unity,
    /// RPG Maker 2000 и 2003.
    #[serde(rename = "rm2k")]
    Rm2k,
    #[serde(rename = "kirikiri")]
    Kirikiri,
    #[serde(rename = "qsp")]
    Qsp,
    /// Unreal Engine 4 и 5.
    #[serde(rename = "unreal")]
    Unreal,
}

impl Engine {
    pub fn key(self) -> &'static str {
        match self {
            Engine::Renpy => "renpy",
            Engine::Rpgm => "rpgmaker",
            Engine::Godot => "godot",
            Engine::Twine => "twine",
            Engine::Tyrano => "tyrano",
            Engine::Wolf => "wolf",
            Engine::Rgss => "rgss",
            Engine::Unity => "unity",
            Engine::Rm2k => "rm2k",
            Engine::Kirikiri => "kirikiri",
            Engine::Qsp => "qsp",
            Engine::Unreal => "unreal",
        }
    }

    /// Игра идёт в нашем окне: своей программы у неё нет, а рядом могут лежать личные файлы.
    pub fn hosted(self) -> bool {
        matches!(self, Engine::Twine | Engine::Qsp)
    }

    /// Своего скрипта в такой игре нет: на связь она не выходит, а перевод лежит в файлах.
    pub fn silent(self) -> bool {
        matches!(self, Engine::Wolf | Engine::Rm2k | Engine::Kirikiri | Engine::Unreal)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Game {
    pub root: PathBuf,
    /// exe, а для Twine и QSP сам файл игры.
    pub start: PathBuf,
    pub engine: Engine,
    pub label: String,
    pub name: String,
}

pub fn detect(path: &Path) -> Res<Game> {
    if path.is_file() && matches!(files::ext(path).as_str(), "html" | "htm") {
        return twine(path).ok_or_else(|| "Это не игра на Twine: в файле нет её истории.".to_string());
    }
    if path.is_file() && crate::qsp::is_game(path) {
        return qsp(path);
    }
    let dir = if path.is_file() { path.parent().unwrap_or(path) } else { path };
    if !dir.is_dir() {
        return Err(format!("Папка не найдена: {}", dir.display()));
    }
    // Игру часто кладут в папку внутри папки: заглядываем на уровень глубже.
    let mut dirs = vec![dir.to_path_buf()];
    if path.is_dir() {
        let mut inner: Vec<_> = fs::read_dir(dir)
            .map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect())
            .unwrap_or_default();
        inner.sort();
        dirs.extend(inner);
    }
    let picked = path.is_file().then_some(path);
    // Сама игра на Unreal лежит на три папки глубже, чем её корень
    if let Some(root) = picked.and_then(crate::unreal::top) {
        dirs.insert(0, root.to_path_buf());
    }
    let mut reason = None;
    for d in &dirs {
        match folder(d, picked) {
            Ok(Some(g)) => return Ok(g),
            Err(e) if reason.is_none() => reason = Some(e),
            _ => {}
        }
    }
    Err(reason.unwrap_or_else(|| "Движок не определён. Поддерживаются Ren'Py, RPG Maker, Wolf RPG, TyranoScript, Kirikiri, Godot, Unity, Unreal, Twine, QSP.".into()))
}

fn folder(d: &Path, picked: Option<&Path>) -> Res<Option<Game>> {
    let game = |engine, label: String, start: PathBuf, name: String| {
        Ok(Some(Game { root: d.to_path_buf(), start, engine, label, name }))
    };
    if d.join("renpy").is_dir() && d.join("game").is_dir() {
        let start = exe(d, picked).ok_or("В папке игры Ren'Py нет exe.")?;
        let label = match renpy_version(d) {
            Some(v) => format!("Ren'Py {v}"),
            None => "Ren'Py".into(),
        };
        let name = start.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        return game(Engine::Renpy, label, start, name);
    }
    if let Some(base) = crate::rpgm::loose(d) {
        let start = exe(d, picked).ok_or("В папке игры RPG Maker нет exe.")?;
        let title = files::read_text(&base.join("data/System.json"))
            .ok()
            .and_then(|t| crate::rpgm::title(&t))
            .unwrap_or_else(|| folder_name(d));
        return game(Engine::Rpgm, crate::rpgm::label(&base), start, title);
    }
    if let Some(label) = crate::rgss::label(d) {
        let start = exe(d, picked).ok_or("В папке игры RPG Maker нет exe.")?;
        return game(Engine::Rgss, label.into(), start, crate::rgss::title(d).unwrap_or_else(|| folder_name(d)));
    }
    if crate::rm2k::is_game(d) {
        let start = exe(d, picked).ok_or("В папке игры RPG Maker нет exe.")?;
        return game(Engine::Rm2k, crate::rm2k::label(d), start, crate::rm2k::title(d).unwrap_or_else(|| folder_name(d)));
    }
    if crate::wolf::is_game(d) {
        let start = exe(d, picked).ok_or("В папке игры Wolf RPG нет exe.")?;
        return game(Engine::Wolf, "Wolf RPG Editor".into(), start, crate::wolf::title(d).unwrap_or_else(|| folder_name(d)));
    }
    let kirikiri = |start: PathBuf| {
        let name = crate::kirikiri::Site::open(d, &start).title().unwrap_or_else(|| folder_name(d));
        game(Engine::Kirikiri, "Kirikiri".into(), start, name)
    };
    if crate::kirikiri::is_game(d) {
        return kirikiri(exe(d, picked).ok_or("В папке игры Kirikiri нет exe.")?);
    }
    if let Some(data) = crate::unity::data_dir(d, picked) {
        // Имя папки с данными всегда совпадает с именем exe: рядом бывают и другие программы
        let own = d.join(data.file_name().unwrap_or_default().to_string_lossy().replace("_Data", ".exe"));
        let start = Some(own).filter(|p| p.is_file()).or_else(|| exe(d, picked)).ok_or("В папке игры на Unity нет exe.")?;
        if let Some(e) = crate::unity::blocked(d, &data) {
            return Err(e.into());
        }
        let label = crate::unity::version(&data).map_or("Unity".into(), |v| format!("Unity {v}")) + if crate::unity::il2cpp(d) { " IL2CPP" } else { "" };
        return game(Engine::Unity, label, start, crate::unity::title(&data).unwrap_or_else(|| folder_name(d)));
    }
    if crate::unreal::is_game(d) {
        let start = picked.filter(|p| files::ext(p) == "exe" && p.starts_with(d)).map(Path::to_path_buf).or_else(|| exe(d, None)).or_else(|| crate::unreal::program(d)).ok_or("В папке игры на Unreal нет exe.")?;
        if let Some(e) = crate::unreal::blocked(d) {
            return Err(e.into());
        }
        let label = crate::unreal::version(d).map_or("Unreal Engine".into(), |v| format!("Unreal Engine {v}"));
        return game(Engine::Unreal, label, start, crate::unreal::title(d).unwrap_or_else(|| folder_name(d)));
    }
    if let Some(start) = exe(d, picked) {
        if let Some(site) = crate::tyrano::find(d, Some(&start)) {
            let name = site.title().unwrap_or_else(|| folder_name(d));
            return game(Engine::Tyrano, site.label(), start, name);
        }
        if let Some(p) = crate::packed::find(d, &start) {
            return game(Engine::Rpgm, p.label(), start, p.title().unwrap_or_else(|| folder_name(d)));
        }
        if let Some(r) = crate::godot::about(&start) {
            let (label, name) = r?;
            let name = name.unwrap_or_else(|| start.file_stem().unwrap_or_default().to_string_lossy().into_owned());
            return game(Engine::Godot, label, start, name);
        }
        if crate::kirikiri::inside(&start) {
            return kirikiri(start);
        }
    }
    if d.join("resources/app.asar").is_file() || d.join("package.nw").is_file() {
        return Err("Файлы игры упакованы в один архив. Такие игры пока не поддерживаются.".into());
    }
    // Частей у игры бывает несколько, главная обычно самая большая
    let mut parts: Vec<_> = fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| crate::qsp::is_game(p)).collect();
    parts.sort_by_key(|p| (std::cmp::Reverse(p.metadata().map_or(0, |m| m.len())), p.clone()));
    if let Some(p) = parts.first() {
        return parts.iter().find_map(|p| qsp(p).ok()).map_or_else(|| qsp(p), Ok).map(Some);
    }
    // Рядом с exe страница лежит в папке приложения
    Ok(["", "www", "app", "package.nw", "resources/app", "resources/app/www"].iter().find_map(|sub| {
        let d = if sub.is_empty() { d.to_path_buf() } else { d.join(sub) };
        let mut html: Vec<_> = fs::read_dir(d).ok()?.flatten().map(|e| e.path()).filter(|p| matches!(files::ext(p).as_str(), "html" | "htm")).collect();
        html.sort();
        html.iter().find_map(|p| twine(p))
    }))
}

fn folder_name(d: &Path) -> String {
    d.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Выбранный exe, иначе самый похожий на игру.
fn exe(d: &Path, picked: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = picked.filter(|p| files::ext(p) == "exe" && p.parent() == Some(d)) {
        return Some(p.to_path_buf());
    }
    let mut all: Vec<PathBuf> = fs::read_dir(d).ok()?.flatten().map(|e| e.path()).filter(|p| files::ext(p) == "exe").collect();
    all.sort();
    let rank = |p: &PathBuf| {
        let n = p.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
        let helper = ["unins", "crash", "notification", "python", "setup", "config", "console", "vc_redist", "dxweb", "_ob"];
        if helper.iter().any(|h| n.contains(h)) {
            3
        } else if n.ends_with("-32") {
            2
        } else if n == "game" || n == "nw" || n == "rpg_rt" {
            0
        } else {
            1
        }
    };
    all.into_iter().min_by_key(rank)
}

fn renpy_version(d: &Path) -> Option<String> {
    let pick = |rel: &str, rx: &str| {
        let t = files::read_text(&d.join(rel)).ok()?;
        let c = regex::Regex::new(rx).ok()?.captures(&t)?;
        Some(format!("{}.{}", &c[1], &c[2]))
    };
    pick("renpy/vc_version.py", r#"version\s*=\s*u?['"](\d+)\.(\d+)"#)
        .or_else(|| pick("game/script_version.txt", r"\((\d+),\s*(\d+)"))
        .or_else(|| pick("renpy/__init__.py", r"version_tuple\s*=\s*\(\s*(\d+),\s*(\d+)"))
}

fn qsp(p: &Path) -> Res<Game> {
    let d = fs::read(p).map_err(|e| files::err("Не удалось прочитать", p, e))?;
    crate::qsp::parse(&d)?;
    Ok(Game {
        root: p.parent().unwrap_or(p).to_path_buf(),
        start: p.to_path_buf(),
        engine: Engine::Qsp,
        label: "QSP".into(),
        name: p.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
    })
}

fn twine(p: &Path) -> Option<Game> {
    let t = files::read_text(p).ok()?;
    let label = crate::twine::format(&t)?;
    Some(Game {
        root: p.parent()?.to_path_buf(),
        start: p.to_path_buf(),
        engine: Engine::Twine,
        label,
        name: crate::twine::title(&t).unwrap_or_else(|| p.file_stem().unwrap_or_default().to_string_lossy().into_owned()),
    })
}
