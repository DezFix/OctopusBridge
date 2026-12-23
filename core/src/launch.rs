//! Запуск игры: окно вместо полного экрана и папки с буквами, которых движок не понимает.

use crate::{files, project, Res};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

/// Переменная для скриптов внутри игр: человек просил открыть игру в окне.
/// Файлы игры из-за этого не меняются, а без программы игра ведёт себя как раньше.
pub const WINDOWED: &str = "OCTOPUS_WINDOWED";

// ── Короткий путь ──

/// Старый Wolf RPG рассчитан на японскую Windows: русские буквы в пути он читает
/// как иероглифы и не находит свои файлы. Такой игре даём второе имя папки
/// из одних латинских букв. Сама папка остаётся на месте.
pub fn needs_alias(root: &Path) -> bool {
    !root.to_string_lossy().is_ascii()
}

pub fn alias_path(root: &Path) -> Option<PathBuf> {
    let base = ["ProgramData", "PUBLIC"].iter().filter_map(std::env::var_os).map(PathBuf::from).find(|p| p.is_dir() && !needs_alias(p))?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    root.hash(&mut h);
    Some(base.join("OctopusBridge").join("run").join(format!("{:016x}", h.finish())))
}

#[cfg(windows)]
pub fn alias(root: &Path) -> Res<PathBuf> {
    use std::os::windows::process::CommandExt;
    const FAIL: &str = "Не получилось подготовить короткий путь к игре. Переложите её в папку, где в пути только английские буквы.";
    let link = alias_path(root).ok_or(FAIL)?;
    drop_alias(root);
    std::fs::create_dir_all(link.parent().unwrap()).map_err(|_| FAIL)?;
    // Соединение папок, а не символьная ссылка: оно не требует прав администратора.
    // Пути идут через переменные, чтобы cmd не разбирал в них спецсимволы
    let _ = std::process::Command::new("cmd")
        .raw_arg("/d /c mklink /J \"%OB_LINK%\" \"%OB_DIR%\"")
        .env("OB_LINK", &link)
        .env("OB_DIR", root)
        .creation_flags(0x0800_0000)
        .output();
    match (link.canonicalize(), root.canonicalize()) {
        (Ok(a), Ok(b)) if a == b => Ok(link),
        _ => Err(FAIL.into()),
    }
}

/// Убираем только второе имя: `remove_dir` не заходит внутрь и не тронет папку с файлами.
pub fn drop_alias(root: &Path) {
    if let Some(p) = alias_path(root).filter(|p| p.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink())) {
        let _ = std::fs::remove_dir(p);
    }
}

// ── Окно у Wolf RPG ──

const KEY: &[u8] = b"WindowModeFlag=";

fn note_path(root: &Path) -> PathBuf {
    root.join(project::DIR).join("window.txt")
}

/// Поменять число в `Game.ini`. Остальное не трогаем: файл бывает в японской кодировке.
/// Возвращает прежнее значение, если оно было другим.
fn swap(root: &Path, to: &str) -> Res<Option<String>> {
    let p = root.join("Game.ini");
    let Ok(t) = std::fs::read(&p) else { return Ok(None) };
    let start = t.windows(KEY.len()).enumerate().find(|(i, w)| *w == KEY && (*i == 0 || t[i - 1] == b'\n')).map(|(i, _)| i + KEY.len());
    // Нет строки: игра и сама открывается в окне
    let Some(a) = start else { return Ok(None) };
    let b = a + t[a..].iter().position(|c| matches!(c, b'\r' | b'\n')).unwrap_or(t.len() - a);
    let was = String::from_utf8_lossy(&t[a..b]).trim().to_string();
    if was == to {
        return Ok(None);
    }
    let mut new = t[..a].to_vec();
    new.extend(to.bytes());
    new.extend(&t[b..]);
    files::atomic_write(&p, &new)?;
    if std::fs::read(&p).ok().as_deref() != Some(&new) {
        return Err("Не удалось записать настройку окна в Game.ini.".into());
    }
    Ok(Some(was))
}

/// Открыть в окне. Прежнюю настройку помним и возвращаем после выхода из игры.
pub fn windowed(root: &Path) -> Res<()> {
    restore(root)?;
    let p = root.join("Game.ini");
    let Ok(t) = std::fs::read(&p) else { return Ok(()) };
    // Сначала запись о прежнем значении: программу могут закрыть в любой момент
    let text = String::from_utf8_lossy(&t);
    let Some(was) = text.lines().find_map(|l| l.strip_prefix("WindowModeFlag=")).map(|v| v.trim().to_string()).filter(|v| v != "1") else { return Ok(()) };
    files::atomic_write(&note_path(root), was.as_bytes())?;
    swap(root, "1").map(drop)
}

/// Вернуть настройку автора или человека.
pub fn restore(root: &Path) -> Res<()> {
    let p = note_path(root);
    if let Ok(was) = files::read_text(&p) {
        swap(root, was.trim())?;
        files::remove(&p)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ob_launch_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[cfg(windows)]
    #[test]
    fn short_path_leads_to_the_same_files() {
        let d = temp("загрузки & 100% 町");
        std::fs::write(d.join("Game.dat"), "x").unwrap();
        assert!(needs_alias(&d) && !needs_alias(Path::new("D:\\Games")));
        let a = alias(&d).unwrap();
        assert!(!needs_alias(&a));
        std::fs::write(a.join("Save.sav"), "y").unwrap();
        assert!(a.join("Game.dat").is_file() && d.join("Save.sav").is_file());
        // Остался от прошлого раза: делаем заново, а не ругаемся
        assert_eq!(alias(&d).unwrap(), a);
        drop_alias(&d);
        assert!(!a.exists() && d.join("Game.dat").is_file() && d.join("Save.sav").is_file());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn window_setting_comes_back() {
        let d = temp("ini");
        let p = d.join("Game.ini");
        // Байты не из UTF-8: файл пишет японская программа
        let ini = b"Start=0\r\nWindowModeFlag=0\r\nProxy=\x83\x65\r\n".to_vec();
        std::fs::write(&p, &ini).unwrap();
        windowed(&d).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"Start=0\r\nWindowModeFlag=1\r\nProxy=\x83\x65\r\n");
        // Программу закрыли раньше игры: второй запуск не забывает настройку
        windowed(&d).unwrap();
        restore(&d).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), ini);
        restore(&d).unwrap();
        for same in ["Start=0\r\n", "WindowModeFlag=1"] {
            std::fs::write(&p, same).unwrap();
            windowed(&d).unwrap();
            restore(&d).unwrap();
            assert_eq!(std::fs::read_to_string(&p).unwrap(), same);
        }
        std::fs::remove_file(&p).unwrap();
        windowed(&d).unwrap();
        let _ = std::fs::remove_dir_all(d);
    }
}
