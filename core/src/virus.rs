//! Проверка игры антивирусом, который уже стоит на компьютере: Защитник Windows и ClamAV.
//! Своих баз у программы нет. Файлы антивирус не удаляет: решает человек.

use crate::detect::Game;
use crate::{files, project, unity};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Virus {
    pub name: String,
    pub file: String,
    /// `false`: антивирус не узнал вирус, а только заподозрил.
    pub sure: bool,
}

impl Virus {
    fn new(name: String, file: String) -> Self {
        Virus { sure: sure(&name), name, file }
    }
}

/// По имени видно, точное это совпадение или догадка. `!ml` и `!cl` Защитник ставит, когда
/// решала обученная сеть, Wacatac и Wacapew её обычные имена, PUA это нежелательная программа.
fn sure(name: &str) -> bool {
    let n = name.to_lowercase();
    !(n.contains("!ml") || n.contains("!cl") || n.contains("/wacatac") || n.contains("/wacapew") || n.starts_with("pua") || n.starts_with("heuristics."))
}

#[derive(Debug, Default, Serialize, PartialEq)]
pub struct Answer {
    /// Кто проверил до конца. Пусто: не проверил никто, и чистой игру называть нельзя.
    pub by: Vec<&'static str>,
    pub found: Vec<Virus>,
}

/// Подпись программ игры. Пока она та же, второй раз не проверяем. Сохранения, картинки
/// и сценарии сюда не входят: их меняет сама игра и наш перевод.
pub fn sign(game: &Game) -> String {
    let mut h = Sha256::new();
    let list = if game.engine.hosted() { vec![game.start.clone()] } else { files::walk(&game.root) };
    for p in list {
        let rel = p.strip_prefix(&game.root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
        let name = rel.rsplit('/').next().unwrap_or_default().to_lowercase();
        let runs = matches!(files::ext(&p).as_str(), "exe" | "dll" | "node" | "pyd" | "scr" | "com" | "pif" | "msi" | "hta" | "bat" | "cmd" | "vbs" | "vbe" | "ps1" | "wsf" | "jse" | "lnk");
        let ours = rel.starts_with(project::DIR) || name.ends_with("_ob.exe") || name == "octopusbridge.dll" || name == "version.dll" && unity::native_is_ours(&p);
        if p != game.start && !runs || ours {
            continue;
        }
        let Ok(m) = p.metadata() else { continue };
        let time = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |t| t.as_millis());
        h.update(format!("{rel}|{}|{time}\n", m.len()));
    }
    h.finalize().iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// Проверить игру всеми антивирусами, какие нашлись. На большой игре это минуты.
pub fn scan(game: &Game) -> Answer {
    // Рядом с html лежат личные файлы человека: проверяем только саму игру
    let what = if game.engine.hosted() { &game.start } else { &game.root };
    let what = PathBuf::from(what.to_string_lossy().trim_start_matches(r"\\?\"));
    let mut a = Answer::default();
    let mut add = |by, found: Option<Vec<Virus>>| {
        let Some(list) = found else { return };
        // Первый антивирус проверил всё и промолчал: находка второго может быть ошибкой
        let alone = !a.by.is_empty() && a.found.is_empty();
        a.by.push(by);
        for mut v in list {
            v.sure &= !alone;
            if !a.found.iter().any(|x| x.file == v.file) {
                a.found.push(v);
            }
        }
    };
    if let Some(exe) = defender() {
        // Без DisableRemediation Защитник сам унёс бы файл в карантин и сломал игру при ложной тревоге
        let out = run(Command::new(exe).args(["-Scan", "-ScanType", "3", "-File"]).arg(&what).arg("-DisableRemediation"));
        add("Windows Defender", out.and_then(|(code, t)| defender_said(code, &t, &what)));
    }
    if let Some(exe) = clam() {
        let out = run(Command::new(exe).args(["--recursive", "--infected", "--no-summary", "--stdout"]).arg(&what));
        add("ClamAV", out.and_then(|(code, t)| clam_said(code, &t, &what)));
    }
    a
}

/// Ответ Защитника. Код 2 означает и находку, и сбой, поэтому находкой считаем только
/// названную угрозу. `None`: проверка не вышла.
fn defender_said(code: i32, out: &str, root: &Path) -> Option<Vec<Virus>> {
    if code == 0 {
        return Some(vec![]);
    }
    let mut list: Vec<Virus> = vec![];
    let (mut name, mut named) = (String::new(), false);
    // Подписи слева могут быть на языке Windows, а вид имени и путь к файлу всегда одни и те же
    for v in out.lines().filter_map(|l| l.split_once(" : ").or_else(|| l.split_once(": "))).map(|(_, v)| v.trim()) {
        if threat(v) {
            if named {
                list.push(Virus::new(name, String::new()));
            }
            (name, named) = (v.to_string(), true);
        } else if !name.is_empty() {
            if let Some(file) = inside(v, root) {
                list.push(Virus::new(name.clone(), file));
                named = false;
            }
        }
    }
    if named {
        list.push(Virus::new(name, String::new()));
    }
    (!list.is_empty()).then_some(list)
}

/// Имя угрозы у Microsoft: `Вид:Платформа/Имя`.
fn threat(v: &str) -> bool {
    let word = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    v.split_once(':').and_then(|(kind, rest)| Some((kind, rest.split_once('/')?))).is_some_and(|(kind, (os, name))| kind.len() > 1 && word(kind) && word(os) && !name.is_empty() && !name.contains(['/', '\\']))
}

/// Ответ ClamAV: `путь: Имя FOUND`. Код 0 чисто, 1 находка, остальное сбой.
fn clam_said(code: i32, out: &str, root: &Path) -> Option<Vec<Virus>> {
    let list: Vec<Virus> = out.lines().filter_map(|l| l.trim_end().strip_suffix(" FOUND")?.rsplit_once(": "))
        .map(|(p, name)| Virus::new(name.to_string(), inside(p, root).unwrap_or_else(|| p.to_string()))).collect();
    (code == 0 || !list.is_empty()).then_some(list)
}

/// Путь внутри игры: полный путь человеку ни к чему.
fn inside(path: &str, root: &Path) -> Option<String> {
    let root = root.to_string_lossy();
    let at = path.find(&*root)?;
    let rest = path[at + root.len()..].trim_start_matches(['\\', '/']);
    let rest = if rest.is_empty() { root.rsplit(['\\', '/']).next().unwrap_or_default() } else { rest };
    Some(rest.replace('\\', "/"))
}

#[cfg(windows)]
fn run(cmd: &mut Command) -> Option<(i32, String)> {
    use std::os::windows::process::CommandExt;
    // Без окна консоли и с пониженным приоритетом: проверка идёт, пока человек занят переводом
    read(cmd.creation_flags(0x0800_0000 | 0x0000_4000).output())
}
#[cfg(not(windows))]
fn run(cmd: &mut Command) -> Option<(i32, String)> {
    read(cmd.output())
}
fn read(o: std::io::Result<Output>) -> Option<(i32, String)> {
    let o = o.ok()?;
    Some((o.status.code()?, String::from_utf8_lossy(&o.stdout).into_owned()))
}

/// Свежий Защитник лежит в папке со своей версией, а в Program Files бывает старый.
fn defender() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("ProgramData")?).join("Microsoft/Windows Defender/Platform");
    let mut list: Vec<(Vec<u32>, PathBuf)> = std::fs::read_dir(dir).into_iter().flatten().flatten()
        .map(|e| (version(&e.file_name().to_string_lossy()), e.path().join("MpCmdRun.exe"))).filter(|(v, p)| !v.is_empty() && p.is_file()).collect();
    list.sort();
    let old = std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join("Windows Defender/MpCmdRun.exe"));
    list.pop().map(|x| x.1).or(old.filter(|p| p.is_file()))
}

fn version(name: &str) -> Vec<u32> {
    name.split(['.', '-']).map(|x| x.parse().ok()).collect::<Option<_>>().unwrap_or_default()
}

fn clam() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let own = std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join("ClamAV"));
    // Только полные пути: иначе запустился бы clamscan.exe, лежащий рядом с игрой
    own.into_iter().chain(std::env::split_paths(&path)).filter(|d| d.is_absolute()).map(|d| d.join("clamscan.exe")).find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::Engine;

    fn v(name: &str, file: &str) -> Virus {
        Virus::new(name.into(), file.into())
    }

    #[test]
    fn defender_answers() {
        let root = Path::new(r"D:\Игры\Tale");
        assert_eq!(defender_said(0, "Scanning D:\\Игры\\Tale found no threats.", root), Some(vec![]));
        let bad = "Scan starting...\r\nScan finished.\r\nScanning D:\\Игры\\Tale found 2 threats.\r\n\r\n<====LIST OF DETECTED THREATS====>\r\n---- Threat information ----\r\nThreat                  : Trojan:Win32/Test.A!ml\r\nResources               : 2 total\r\n    containerfile       : D:\\Игры\\Tale\\data\\a.zip\r\n    file                : D:\\Игры\\Tale\\data\\a.zip->b.exe\r\n----\r\nThreat                  : Virus:DOS/Test_File\r\nResources               : 1 total\r\n    file                : D:\\Игры\\Tale\\x.dll\r\n";
        assert_eq!(defender_said(2, bad, root), Some(vec![v("Trojan:Win32/Test.A!ml", "data/a.zip"), v("Trojan:Win32/Test.A!ml", "data/a.zip->b.exe"), v("Virus:DOS/Test_File", "x.dll")]));
        // Файла в ответе нет, но угроза названа: молчать о ней нельзя
        assert_eq!(defender_said(2, "Threat : Virus:DOS/Test_File", root), Some(vec![v("Virus:DOS/Test_File", "")]));
        // Тот же код 2 бывает и при сбое: это не вирус и не чистая игра
        assert_eq!(defender_said(2, "CmdTool: Failed with hr = 0x800106ba. Check C:\\Temp\\MpCmdRun.log for more information", root), None);
    }

    #[test]
    fn clam_answers() {
        let root = Path::new(r"D:\Tale");
        assert_eq!(clam_said(0, "", root), Some(vec![]));
        assert_eq!(clam_said(1, "D:\\Tale\\bin\\x.exe: Win.Test.EICAR_HDB-1 FOUND\r\n", root), Some(vec![v("Win.Test.EICAR_HDB-1", "bin/x.exe")]));
        assert_eq!(clam_said(2, "LibClamAV Error: cli_loaddbdir: No supported database files found", root), None);
    }

    #[test]
    fn guess_is_not_a_virus() {
        for n in ["Trojan:Win32/Wacatac.B!ml", "Program:Win32/Wacapew.C!ml", "Trojan:Script/Test.A!cl", "PUA:Win32/Test", "PUA.Win.Packer.Test", "Heuristics.Encrypted.Zip"] {
            assert!(!sure(n), "{n}");
        }
        for n in ["Trojan:Win32/Test.A", "Virus:DOS/Test_File", "Win.Trojan.Test-1"] {
            assert!(sure(n), "{n}");
        }
    }

    #[test]
    fn newest_defender_wins() {
        assert!(version("4.18.26110.10-0") > version("4.18.26100.4-0") && version("4.18.10.1-0") > version("4.18.9.1-0"));
        assert!(version("CurrentVersion").is_empty() && version("Temp").is_empty());
    }

    /// Живой Защитник на пустой папке с русским именем. Запуск вручную: cargo test -p ob_core real_scan -- --ignored
    #[test]
    #[ignore]
    fn real_scan() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("Проверка игры");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("Game.exe"), "MZ").unwrap();
        let a = scan(&Game { start: root.join("Game.exe"), root, engine: Engine::Rpgm, name: String::new(), label: String::new() });
        assert!(a.by.contains(&"Windows Defender") && a.found.is_empty(), "{a:?}");
    }

    #[test]
    fn sign_follows_programs_only() {
        let d = tempfile::tempdir().unwrap();
        let put = |n: &str, t: &str| {
            let p = d.path().join(n);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        };
        put("Game.exe", "MZ");
        put("index.html", "a");
        let game = Game { root: d.path().into(), start: d.path().join("Game.exe"), engine: Engine::Rpgm, name: String::new(), label: String::new() };
        let first = sign(&game);
        // Сохранения, перевод и копия программы для запуска новой проверки не просят
        for n in ["save/file1.rpgsave", "ob_translation/x.dll", "Game_ob.exe", "index.html"] {
            put(n, "new");
        }
        assert_eq!(sign(&game), first);
        put("bin/x.dll", "MZ");
        let second = sign(&game);
        assert_ne!(second, first);
        put("Game.exe", "MZ2");
        assert_ne!(sign(&game), second);
    }
}
