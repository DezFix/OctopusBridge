//! RPG Maker MV и MZ, упакованные в один архив: `app.asar` у Electron, `package.nw`
//! или хвост exe у NW.js. Архив автора не меняем: читаем из него код и данные
//! в свою папку, а перевод подключаем так же, как к TyranoScript.

use crate::asar::Asar;
use crate::detect::Game;
use crate::pack::Pack;
use crate::zip::Zip;
use crate::{files, project, rpgm, tyrano, Res};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// Сюда попадают только код и данные: картинки и звук читаются прямо из архива.
pub const DIR: &str = "ob_translation/unpacked";
const NOTE: &str = "unpacked.txt";

/// Движок в архиве загрузится позже нас.
const WAIT: &str = include_str!("../hooks/packed.js");

pub struct Packed {
    pub path: PathBuf,
    pub pack: Pack,
    /// Путь к странице внутри архива.
    pub prefix: String,
}

fn prefix(list: &Pack) -> Option<String> {
    let name = |n: &str| ["js/rpg_core.js", "js/rmmz_core.js"].iter().find_map(|c| n.strip_suffix(c)).filter(|p| p.is_empty() || p.ends_with('/')).map(String::from);
    list.list().iter().filter_map(|(n, _)| name(n)).min_by_key(String::len)
}

/// `exe`: файл, к которому мог быть приклеен архив.
pub fn find(root: &Path, exe: &Path) -> Option<Packed> {
    if rpgm::loose(root).is_some() {
        return None;
    }
    let asar = root.join("resources/app.asar");
    if let Ok(a) = Asar::open(&asar) {
        // Рядом своя папка автора: игра запускается из неё, а не из архива
        if tyrano::foreign(&root.join("resources/app")) {
            return None;
        }
        let pack = Pack::Asar(a);
        return prefix(&pack).map(|prefix| Packed { path: asar, pack, prefix });
    }
    [root.join("package.nw"), root.join("app.nw"), exe.to_path_buf()].into_iter().filter(|p| p.is_file()).find_map(|p| {
        let pack = Pack::Zip(Zip::open(&p)?);
        prefix(&pack).map(|prefix| Packed { path: p, pack, prefix })
    })
}

impl Packed {
    fn text(&self, rel: &str) -> Option<String> {
        let d = self.pack.read(&format!("{}{rel}", self.prefix)).ok()?;
        Some(String::from_utf8_lossy(d.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&d)).into_owned())
    }

    pub fn label(&self) -> String {
        match self.text("js/rmmz_core.js") {
            Some(t) => rpgm::version("RPG Maker MZ", &t),
            None => rpgm::version("RPG Maker MV", &self.text("js/rpg_core.js").unwrap_or_default()),
        }
    }

    pub fn title(&self) -> Option<String> {
        rpgm::title(&self.text("data/System.json")?)
    }

    /// Имя архива, как его видит человек.
    pub fn name(&self, root: &Path) -> String {
        self.path.strip_prefix(root).unwrap_or(&self.path).to_string_lossy().replace('\\', "/")
    }
}

fn mark(p: &Path) -> String {
    p.metadata().map(|m| format!("{} {:?}", m.len(), m.modified().ok())).unwrap_or_default()
}

/// Достать код и данные. Второй раз ничего не делает, пока архив тот же.
pub fn unpack(game: &Game) -> Res<()> {
    let root = &game.root;
    let Some(p) = find(root, &game.start) else { return Ok(()) };
    let (dir, note, now) = (root.join(DIR), root.join(project::DIR).join(NOTE), mark(&p.path));
    if dir.is_dir() && files::read_text(&note).is_ok_and(|t| t == now) {
        return Ok(());
    }
    drop_files(root)?;
    for (n, _) in p.pack.list() {
        let Some(rel) = n.strip_prefix(&p.prefix) else { continue };
        let safe = !rel.contains(['\\', ':']) && rel.split('/').all(|s| !matches!(s, "" | "." | ".."));
        if !safe || !(rel.starts_with("js/") || rel.starts_with("data/")) {
            continue;
        }
        let to = dir.join(rel);
        let io = |e: std::io::Error| files::err("Не удалось записать", &to, e);
        // Один повреждённый файл не должен отнимать весь остальной текст
        let Ok(d) = p.pack.read(&n) else { continue };
        std::fs::create_dir_all(to.parent().unwrap_or(&dir)).map_err(io)?;
        std::fs::write(&to, d).map_err(io)?;
    }
    // Последней: недописанную копию в следующий раз сделаем заново
    files::atomic_write(&note, now.as_bytes())
}

fn drop_files(root: &Path) -> Res<()> {
    files::remove(&root.join(project::DIR).join(NOTE))?;
    let dir = root.join(DIR);
    if dir.is_dir() {
        std::fs::remove_dir_all(&dir).map_err(|e| files::err("Не удалось удалить", &dir, e))?;
    }
    Ok(())
}

pub fn install(p: &Packed, game: &Game, dict: &Map<String, Value>, link: Option<&str>, target: &str) -> Res<()> {
    let play = rpgm::fill(rpgm::PLAY, dict, link, target, &Map::new());
    let js = format!("{}\n{}", rpgm::WINDOW, WAIT.replacen("__PLAY__", &play, 1));
    match &p.pack {
        Pack::Asar(a) => tyrano::into_asar(game, a, &js),
        Pack::Zip(z) => tyrano::into_zip(game, &p.path, z, &p.prefix, &js),
        _ => Ok(()),
    }
}

pub fn installed(game: &Game) -> bool {
    tyrano::beside(&game.root)
}

pub fn uninstall(game: &Game) -> Res<()> {
    tyrano::drop_shim(&game.root)?;
    tyrano::drop_copies(game)
}
