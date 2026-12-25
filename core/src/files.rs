//! Безопасная запись файлов игры: бэкап, запись рядом, проверка, подмена.

use crate::Res;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub fn err(what: &str, path: &Path, e: impl std::fmt::Display) -> String {
    format!("{what} {}: {e}", path.display())
}

/// Пишем во временный файл и подменяем: при сбое старый файл остаётся целым.
/// Снимает с файла пометку «только для чтения», а в конце возвращает её.
/// Игры с дисков и из старых архивов бывают такими целиком, и Windows
/// не даёт ни дописать такой файл, ни заменить его.
pub struct Unlocked(Option<PathBuf>);

pub fn unlock(path: &Path) -> Unlocked {
    let locked = fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().readonly());
    Unlocked((locked && readonly(path, false)).then(|| path.to_path_buf()))
}

impl Drop for Unlocked {
    fn drop(&mut self) {
        if let Some(p) = &self.0 {
            readonly(p, true);
        }
    }
}

fn readonly(path: &Path, on: bool) -> bool {
    fs::metadata(path).is_ok_and(|m| {
        let mut p = m.permissions();
        p.set_readonly(on);
        fs::set_permissions(path, p).is_ok()
    })
}

pub fn atomic_write(path: &Path, data: &[u8]) -> Res<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| err("Не удалось создать папку", dir, e))?;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".ob_tmp");
    let tmp: PathBuf = path.with_file_name(name);
    let write = || -> std::io::Result<()> {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        if fs::read(&tmp)? != data {
            return Err(std::io::Error::other("файл записался с ошибкой"));
        }
        let _open = unlock(path);
        fs::rename(&tmp, path)
    };
    write().map_err(|e| {
        let _ = fs::remove_file(&tmp);
        err("Не удалось записать", path, e)
    })
}

pub fn backup_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".ob_backup");
    path.with_file_name(name)
}

/// Бэкап делается один раз: повторный перевод не должен затереть оригинал.
pub fn backup_once(path: &Path) -> Res<()> {
    let bak = backup_path(path);
    if bak.exists() {
        return Ok(());
    }
    let data = fs::read(path).map_err(|e| err("Не удалось прочитать", path, e))?;
    atomic_write(&bak, &data)
}

pub fn read_backup(path: &Path) -> Res<Vec<u8>> {
    let bak = backup_path(path);
    fs::read(&bak).map_err(|e| err("Не удалось прочитать копию", &bak, e))
}

pub fn drop_backup(path: &Path) {
    let _ = fs::remove_file(backup_path(path));
}

/// Удалить файл, если он есть. Возвращает, был ли он.
pub fn remove(path: &Path) -> Res<bool> {
    match fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(err("Не удалось удалить", path, e)),
    }
}

pub fn read_text(path: &Path) -> Res<String> {
    let data = fs::read(path).map_err(|e| err("Не удалось прочитать", path, e))?;
    let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&data);
    Ok(String::from_utf8_lossy(data).into_owned())
}

/// Все файлы папки рекурсивно, без ссылок (ссылка может увести из игры).
pub fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() => stack.push(e.path()),
                Ok(t) if t.is_file() => out.push(e.path()),
                _ => {}
            }
        }
    }
    out.sort();
    out
}

pub fn ext(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
