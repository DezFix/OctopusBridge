//! «Почему не работает?»: что в папке игры мешает переводу. Только причины, которые
//! видно по самим файлам; остальное добавляет программа.

use crate::detect::Game;
use crate::{files, project};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Check {
    /// 0 всё хорошо, 1 может мешать, 2 мешает.
    pub level: u8,
    pub text: String,
    /// Что программа может сделать сама. Названия понимает интерфейс.
    pub fix: Option<&'static str>,
}

impl Check {
    pub fn new(level: u8, text: impl Into<String>, fix: Option<&'static str>) -> Self {
        Check { level, text: text.into(), fix }
    }
}

/// Чужие переводчики и загрузчики: два сразу спорят за одни и те же надписи.
const OTHERS: [(&str, &str); 6] = [
    ("BepInEx", "BepInEx"),
    ("MelonLoader", "MelonLoader"),
    ("AutoTranslator", "XUnity.AutoTranslator"),
    ("ReiPatcher", "ReiPatcher"),
    ("www/js/plugins/Translator.js", "Translator"),
    ("nw_mtool.exe", "MTool"),
];

pub fn others(root: &Path) -> Vec<&'static str> {
    OTHERS.iter().filter(|o| root.join(o.0).exists()).map(|o| o.1).collect()
}

/// Можно ли писать в папку игры: пробуем на своём файле, чужие не трогаем.
pub fn writable(root: &Path) -> bool {
    let p = root.join(project::DIR).join("test.tmp");
    let fresh = !root.join(project::DIR).exists();
    let ok = files::atomic_write(&p, b"ok").is_ok() && files::remove(&p).is_ok();
    if fresh {
        // Пустую папку после проверки не оставляем
        let _ = std::fs::remove_dir(root.join(project::DIR));
    }
    ok
}

/// Игру открыли прямо из архива: такая папка исчезнет вместе с переводом.
fn temporary(root: &Path) -> bool {
    let low = root.to_string_lossy().to_lowercase().replace('/', "\\");
    low.contains("\\appdata\\local\\temp\\") && ["rar$", "7z", "temp1_", ".zip"].iter().any(|m| low.contains(m))
}

pub fn folder(game: &Game) -> Vec<Check> {
    let root = &game.root;
    let mut v = vec![];
    if temporary(root) {
        v.push(Check::new(2, "Игра открыта прямо из архива. Распакуйте её в обычную папку и добавьте оттуда.", None));
    }
    v.push(if writable(root) {
        Check::new(0, "В папку игры можно записывать.", None)
    } else {
        Check::new(2, "В папку игры нельзя записывать. Переложите игру в другую папку, например на рабочий стол.", None)
    });
    let list = others(root);
    if !list.is_empty() {
        v.push(Check::new(1, format!("В игре уже стоит другая программа: {}. Вместе они могут мешать друг другу.", list.join(", ")), None));
    }
    v
}

/// Путь к игре и имя человека в отчёте не нужны.
pub fn hide(text: &str, root: &Path) -> String {
    let mut out = text.replace(&*root.to_string_lossy(), "<game>");
    if let Some(home) = std::env::var_os("USERPROFILE") {
        out = out.replace(&*home.to_string_lossy(), "<user>");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::Engine;

    #[test]
    fn finds_causes() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("Rar$EXa0.1").join("Game");
        std::fs::create_dir_all(root.join("BepInEx")).unwrap();
        let g = Game { start: root.join("Game.exe"), root: root.clone(), engine: Engine::Unity, label: String::new(), name: String::new() };
        let v = folder(&g);
        assert_eq!(v.iter().map(|c| c.level).collect::<Vec<_>>(), if temporary(&root) { vec![2, 0, 1] } else { vec![0, 1] });
        assert!(v.last().unwrap().text.contains("BepInEx") && !root.join(project::DIR).exists());
        assert!(temporary(Path::new("C:\\Users\\A\\AppData\\Local\\Temp\\Rar$EXa1.2\\Game")) && !temporary(Path::new("D:\\7z\\Game")));
        // Папки нет, и сделать её нельзя: на этом месте файл
        std::fs::write(root.join("file"), "x").unwrap();
        assert!(!writable(&root.join("file")));
        assert_eq!(hide(&format!("Не удалось записать {}: x", root.join("a").display()), &root), format!("Не удалось записать <game>{}a: x", std::path::MAIN_SEPARATOR));
    }
}
