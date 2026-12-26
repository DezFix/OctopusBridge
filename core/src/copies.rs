//! Автосохранения: копии, которые игра присылает сама. Лежат рядом с переводом,
//! поэтому сохранения игрока не трогают и не занимают места в меню игры.

use crate::{files, project, Res};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Сколько копий храним: старые уходят сами.
pub const KEEP: usize = 20;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Copy {
    /// Время в миллисекундах, оно же имя файла.
    #[serde(default)]
    pub id: String,
    pub place: String,
    pub gold: i64,
    pub level: i64,
}

fn dir(root: &Path) -> PathBuf {
    root.join(project::DIR).join("autosaves")
}

fn names(root: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir(root))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".save").map(String::from))
        .filter(|n| n.len() == 13 && n.bytes().all(|b| b.is_ascii_digit()))
        .collect();
    v.sort();
    v.reverse();
    v
}

/// Первая строка файла это описание, дальше само сохранение: ради списка большие файлы целиком не читаем.
pub fn keep(root: &Path, copy: &Value) -> Res<()> {
    let data = copy["data"].as_str().filter(|s| !s.is_empty()).ok_or("Игра не отдала сохранение: автор сохраняет её по-своему.")?;
    let about = Copy { id: String::new(), place: copy["place"].as_str().unwrap_or("").chars().take(200).collect(), gold: copy["gold"].as_i64().unwrap_or(0), level: copy["level"].as_i64().unwrap_or(0) };
    let mut out = serde_json::to_vec(&about).map_err(|e| e.to_string())?;
    out.push(b'\n');
    out.extend(data.as_bytes());
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    // Две копии за одну миллисекунду не должны затереть друг друга
    let id = names(root).first().and_then(|n| n.parse::<u64>().ok()).map_or(now, |last| now.max(last + 1));
    files::atomic_write(&dir(root).join(format!("{id}.save")), &out)?;
    for old in names(root).into_iter().skip(KEEP) {
        let _ = std::fs::remove_file(dir(root).join(format!("{old}.save")));
    }
    Ok(())
}

pub fn list(root: &Path) -> Vec<Copy> {
    names(root)
        .into_iter()
        .filter_map(|id| {
            let f = std::fs::File::open(dir(root).join(format!("{id}.save"))).ok()?;
            let mut line = String::new();
            BufReader::new(f).take(4096).read_line(&mut line).ok()?;
            Some(Copy { id, ..serde_json::from_str(&line).ok()? })
        })
        .collect()
}

pub fn data(root: &Path, id: &str) -> Res<String> {
    // Имя приходит из окна программы: наружу из списка копий оно не выводит
    if !names(root).iter().any(|n| n == id) {
        return Err("Такой копии нет.".into());
    }
    let t = files::read_text(&dir(root).join(format!("{id}.save")))?;
    t.split_once('\n').map(|(_, d)| d.to_string()).filter(|d| serde_json::from_str::<serde::de::IgnoredAny>(d).is_ok()).ok_or_else(|| "Копия повреждена.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn copies_are_kept_and_old_ones_leave() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path();
        assert!(list(root).is_empty());
        for i in 0..KEEP + 3 {
            keep(root, &json!({"data": format!("{{\"n\":{i}}}"), "place": "Маяк", "gold": i, "level": 2})).unwrap();
        }
        let l = list(root);
        assert_eq!((l.len(), l[0].gold, l[0].level, l[0].place.as_str()), (KEEP, KEEP as i64 + 2, 2, "Маяк"));
        assert_eq!(data(root, &l[0].id).unwrap(), format!("{{\"n\":{}}}", KEEP + 2));
        // Чужие имена и испорченный файл
        assert!(data(root, "../../x").is_err());
        assert!(keep(root, &json!({"failed": true})).is_err());
        std::fs::write(dir(root).join(format!("{}.save", l[1].id)), "{\"place\":\"\",\"gold\":0,\"level\":0}\n{\"n\":").unwrap();
        assert!(data(root, &l[1].id).is_err());
    }
}
