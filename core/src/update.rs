//! Обновление программы из релизов GitHub: что нового, загрузка с проверкой, подмена exe.

use crate::{files, Res};
use semver::Version;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

const API: &str = "https://api.github.com/repos/DezFix/OctopusBridge/releases?per_page=30";
const FILES: &str = "https://github.com/DezFix/OctopusBridge/releases/download/";
const RAW: &str = "https://raw.githubusercontent.com/DezFix/OctopusBridge/";
/// Больше программа весить не может: защита от чужого или испорченного ответа.
const MAX: u64 = 300 << 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub version: String,
    pub tag: String,
    pub url: String,
    pub size: u64,
    pub sha: String,
    /// Описание со страницы релиза, если список изменений не скачался.
    pub body: String,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .user_agent("OctopusBridge")
        // Тесты поднимают свой сервер без шифрования
        .https_only(!cfg!(test))
        .timeout_connect(Duration::from_secs(10))
        // Общего срока нет: на медленной сети файл качается долго, важно, что он идёт
        .timeout_read(Duration::from_secs(30))
        .build()
}

fn net(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(403 | 429, _) => "GitHub просит подождать: слишком много запросов.".into(),
        ureq::Error::Status(c, _) => format!("GitHub ответил ошибкой {c}."),
        ureq::Error::Transport(t) => format!("Нет связи с GitHub: {}.", t.kind()),
    }
}

/// Самый новый релиз, если он новее `now`. «Последний» по мнению GitHub не подходит:
/// там стоит старая программа на Python, а альфы он пропускает.
pub fn newest(list: &Value, now: &str) -> Option<Release> {
    let now = Version::parse(now).ok()?;
    let one = |r: &Value| {
        if r["draft"].as_bool() == Some(true) {
            return None;
        }
        let tag = r["tag_name"].as_str()?;
        let v = Version::parse(tag.strip_prefix('v')?).ok().filter(|v| *v > now)?;
        let name = format!("OctopusBridge_{tag}.exe");
        let a = r["assets"].as_array()?.iter().find(|a| a["name"] == name.as_str())?;
        let url = a["browser_download_url"].as_str().filter(|u| u.starts_with(FILES))?;
        // Без контрольной суммы проверить файл нечем, такой релиз не предлагаем
        let sha = a["digest"].as_str()?.strip_prefix("sha256:").filter(|s| s.len() == 64)?;
        let size = a["size"].as_u64().filter(|s| (1..=MAX).contains(s))?;
        let r = Release { version: v.to_string(), tag: tag.into(), url: url.into(), size, sha: sha.to_lowercase(), body: r["body"].as_str().unwrap_or_default().into() };
        Some((v, r))
    };
    list.as_array()?.iter().filter_map(one).max_by(|a, b| a.0.cmp(&b.0)).map(|x| x.1)
}

pub fn check(now: &str) -> Res<Option<Release>> {
    let list = agent().get(API).set("Accept", "application/vnd.github+json").call().map_err(net)?;
    let list: Value = list.into_json().map_err(|_| "GitHub прислал непонятный ответ.")?;
    if !list.is_array() {
        return Err("GitHub прислал непонятный ответ.".into());
    }
    Ok(newest(&list, now))
}

/// Разделы списка изменений новее `now` и не новее `to`: человек мог пропустить несколько версий.
pub fn changes(text: &str, now: &str, to: &str) -> String {
    let (Ok(now), Ok(to)) = (Version::parse(now), Version::parse(to)) else { return String::new() };
    let mut on = false;
    let mut out = String::new();
    for l in text.lines() {
        if let Some(h) = l.strip_prefix("## ") {
            let v = h.strip_prefix('[').and_then(|h| h.split(']').next()).and_then(|v| Version::parse(v).ok());
            on = v.is_some_and(|v| v > now && v <= to);
        }
        if on {
            out.push_str(l);
            out.push('\n');
        }
    }
    out.trim().into()
}

/// Что нового, на языке программы.
pub fn notes(r: &Release, now: &str, russian: bool) -> String {
    let url = format!("{RAW}{}/{}", r.tag, if russian { "CHANGELOG.ru.md" } else { "CHANGELOG.md" });
    let text = agent().get(&url).call().ok().and_then(|a| a.into_string().ok()).unwrap_or_default();
    let s = changes(&text, now, &r.version);
    if s.is_empty() { r.body.trim().into() } else { s }
}

fn beside(exe: &Path, tail: &str) -> PathBuf {
    let mut name = exe.file_name().unwrap_or_default().to_os_string();
    name.push(tail);
    exe.with_file_name(name)
}
fn fresh(exe: &Path) -> PathBuf {
    beside(exe, ".ob_new")
}
fn old(exe: &Path) -> PathBuf {
    beside(exe, ".ob_old")
}

fn sum(mut from: impl Read, mut each: impl FnMut(&[u8]) -> Res<()>) -> Res<String> {
    let mut hash = Sha256::new();
    let mut buf = vec![0; 64 << 10];
    loop {
        let n = from.read(&mut buf).map_err(|_| "Загрузка оборвалась. Попробуйте ещё раз.")?;
        if n == 0 {
            return Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect());
        }
        hash.update(&buf[..n]);
        each(&buf[..n])?;
    }
}

/// Что скачать и с чем сверить. Без суммы сверяется только размер.
pub(crate) struct Want<'a> {
    pub url: &'a str,
    pub size: u64,
    pub sha: Option<&'a str>,
    /// Что сказать, когда сеть подвела и когда файл не тот.
    pub net: fn(ureq::Error) -> String,
    pub bad: &'a str,
}

/// Скачать файл со сверкой. Не вышло, значит на диске ничего не остаётся.
pub(crate) fn fetch(w: &Want, to: &Path, stop: &AtomicBool, progress: &dyn Fn(u64)) -> Res<()> {
    let work = || -> Res<()> {
        // Файл создаём до загрузки: о закрытой папке лучше узнать сразу
        let mut f = fs::File::create(to).map_err(|e| files::err("Не удалось записать", to, e))?;
        let from = agent().get(w.url).call().map_err(w.net)?.into_reader().take(w.size + 1);
        let mut got = 0;
        let sha = sum(from, |d| {
            if stop.load(Relaxed) {
                return Err("Загрузка отменена.".into());
            }
            f.write_all(d).map_err(|e| files::err("Не удалось записать", to, e))?;
            got += d.len() as u64;
            progress(got.min(w.size));
            Ok(())
        })?;
        f.sync_all().map_err(|e| files::err("Не удалось записать", to, e))?;
        drop(f);
        // Сверяем и то, что пришло, и то, что легло на диск
        let disk = fs::File::open(to).map_err(|e| files::err("Не удалось прочитать", to, e))?;
        if got != w.size || w.sha.is_some_and(|s| s != sha) || sum(disk, |_| Ok(()))? != sha {
            return Err(w.bad.into());
        }
        Ok(())
    };
    work().inspect_err(|_| {
        let _ = fs::remove_file(to);
    })
}

/// Скачать новую версию рядом с программой: оттуда её можно подставить одним переименованием.
pub fn download(r: &Release, exe: &Path, stop: &AtomicBool, progress: &dyn Fn(u64)) -> Res<()> {
    let w = Want { url: &r.url, size: r.size, sha: Some(&r.sha), net, bad: "Скачанный файл не совпал с выложенным. Программа не изменена." };
    fetch(&w, &fresh(exe), stop, progress)
}

/// Поставить скачанное на место программы. Работающий exe Windows удалить не даёт,
/// а переименовать даёт. Имя остаётся прежним, поэтому ярлыки не ломаются.
pub fn swap(exe: &Path) -> Res<()> {
    let (new, old) = (fresh(exe), old(exe));
    if !new.is_file() {
        return Err(files::err("Не удалось прочитать", &new, "файл не найден"));
    }
    files::remove(&old)?;
    fs::rename(exe, &old).map_err(|e| files::err("Не удалось заменить", exe, e))?;
    fs::rename(&new, exe).map_err(|e| {
        let _ = fs::rename(&old, exe);
        let _ = fs::remove_file(&new);
        files::err("Не удалось заменить", exe, e)
    })
}

/// Новая версия не запустилась: возвращаем прежнюю.
pub fn undo(exe: &Path) -> Res<()> {
    files::remove(exe)?;
    fs::rename(old(exe), exe).map_err(|e| files::err("Не удалось заменить", exe, e))
}

/// Убрать прежнюю версию. `false`: она ещё закрывается, стоит попробовать позже.
pub fn clean(exe: &Path) -> bool {
    files::remove(&fresh(exe)).is_ok() & files::remove(&old(exe)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::net::TcpListener;

    fn rel(tag: &str) -> Value {
        json!({"tag_name": tag, "draft": false, "prerelease": tag.contains('-'), "body": "b", "assets": [{
            "name": format!("OctopusBridge_{tag}.exe"), "size": 5, "digest": format!("sha256:{}", "a".repeat(64)),
            "browser_download_url": format!("{FILES}{tag}/OctopusBridge_{tag}.exe")}]})
    }
    fn pick(list: Value, now: &str) -> Option<String> {
        newest(&list, now).map(|r| r.version)
    }

    #[test]
    fn newest_release() {
        let all = json!([rel("7.36"), rel("v7.40.0"), rel("v8.0.0-alpha.9"), rel("v8.0.0-alpha.10"), rel("v8.0.0-alpha.2")]);
        assert_eq!(pick(all.clone(), "8.0.0-alpha.2").unwrap(), "8.0.0-alpha.10");
        assert_eq!(pick(all, "8.0.0-alpha.10"), None);
        assert_eq!(pick(json!([rel("v8.0.0"), rel("v8.0.0-alpha.3")]), "8.0.0-alpha.2").unwrap(), "8.0.0");
        assert_eq!(pick(json!([rel("v8.0.0-beta.1")]), "8.0.0"), None);
        assert_eq!(pick(json!([rel("v8.0.0-alpha.3.1"), rel("v8.0.0-alpha.3")]), "8.0.0-alpha.3").unwrap(), "8.0.0-alpha.3.1");
        assert_eq!(pick(json!([rel("v8.0.0-alpha.4"), rel("v8.0.0-alpha.3.1")]), "8.0.0-alpha.3.1").unwrap(), "8.0.0-alpha.4");
        // После альф идёт бета, а назад с неё никто не вернётся
        assert_eq!(pick(json!([rel("v8.0.0-alpha.5.1"), rel("v8.0.0-beta.1")]), "8.0.0-alpha.5.1").unwrap(), "8.0.0-beta.1");
        assert_eq!(pick(json!([rel("v8.0.0-alpha.9")]), "8.0.0-beta.1"), None);
        assert_eq!(pick(json!([rel("v8.0.0")]), "8.0.0-beta.1").unwrap(), "8.0.0");
        assert_eq!(pick(json!({"message": "x"}), "8.0.0"), None);
    }

    #[test]
    fn odd_releases_are_skipped() {
        let with = |f: &dyn Fn(&mut Value)| {
            let mut r = rel("v9.0.0");
            f(&mut r);
            pick(json!([r]), "8.0.0")
        };
        assert!(with(&|_| ()).is_some());
        assert!(with(&|r| r["draft"] = true.into()).is_none());
        assert!(with(&|r| r["assets"] = json!([])).is_none());
        assert!(with(&|r| r["assets"][0]["digest"] = Value::Null).is_none());
        assert!(with(&|r| r["assets"][0]["size"] = (MAX + 1).into()).is_none());
        assert!(with(&|r| r["assets"][0]["browser_download_url"] = "https://github.com/other/x/releases/download/a.exe".into()).is_none());
    }

    #[test]
    fn notes_of_missed_versions() {
        let t = "# L\n\n## [Unreleased]\n- u\n\n## [8.2.0] - d\n- c\n\n## [8.1.0] - d\r\n- b\r\n\n## [8.0.0] - d\n- a\n\n## [7.36]\n- z\n";
        assert_eq!(changes(t, "8.0.0", "8.2.0"), "## [8.2.0] - d\n- c\n\n## [8.1.0] - d\n- b");
        assert_eq!(changes(t, "8.0.0", "8.1.0"), "## [8.1.0] - d\n- b");
        assert_eq!(changes(t, "8.2.0", "8.2.0"), "");
    }

    /// Сервер на один ответ: отдаёт `send`, обещая `len` байт.
    fn serve(send: &'static [u8], len: usize) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a.exe", l.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let _ = s.read(&mut [0; 4096]);
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n");
            let _ = s.write_all(send);
        });
        url
    }
    fn hex(d: &[u8]) -> String {
        sum(d, |_| Ok(())).unwrap()
    }

    #[test]
    fn download_and_swap() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("Моя программа.exe");
        fs::write(&exe, "old").unwrap();
        let go = |url: String, stop: bool| {
            let r = Release { version: "9.0.0".into(), tag: "v9.0.0".into(), url, size: 5, sha: hex(b"fresh"), body: String::new() };
            let seen = std::cell::Cell::new(0);
            download(&r, &exe, &AtomicBool::new(stop), &|n| seen.set(n)).map(|_| seen.get())
        };
        // Подменённый, обрезанный, лишний и отменённый: на диске ничего не остаётся
        for (url, stop) in [(serve(b"wrong", 5), false), (serve(b"fre", 5), false), (serve(b"fre", 3), false), (serve(b"fresh!", 6), false), (serve(b"fresh", 5), true)] {
            assert!(go(url, stop).is_err());
            assert!(!fresh(&exe).exists());
            assert!(swap(&exe).is_err());
            assert_eq!(fs::read(&exe).unwrap(), b"old");
        }
        assert_eq!(go(serve(b"fresh", 5), false).unwrap(), 5);
        assert_eq!(fs::read(&exe).unwrap(), b"old");
        // Остаток прошлого обновления не мешает
        fs::write(old(&exe), "older").unwrap();
        swap(&exe).unwrap();
        assert_eq!((fs::read(&exe).unwrap(), fs::read(old(&exe)).unwrap()), (b"fresh".to_vec(), b"old".to_vec()));
        undo(&exe).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"old");
        assert!(!old(&exe).exists());
        fs::write(old(&exe), "x").unwrap();
        assert!(clean(&exe));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    /// Живой GitHub: `cargo test -p ob_core live_release -- --ignored`
    #[test]
    #[ignore]
    fn live_release() {
        let r = check("8.0.0-alpha.1").unwrap().unwrap();
        assert!(notes(&r, "8.0.0-alpha.1", true).starts_with("## ["));
        assert_eq!(check(&r.version).unwrap(), None);
    }
}
