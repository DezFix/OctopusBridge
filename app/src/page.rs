//! Страница Twine или QSP для отдельного окна: файлы игры и мост по одному адресу.

use crate::games::{App, Open};
use ob_core::detect::Engine;
use ob_core::{assets, files, qsp, twine};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use tauri::http::{header, Request, Response, StatusCode};

const CHUNK: u64 = 4 << 20;

fn answer(code: StatusCode, mime: &str, body: Vec<u8>) -> Response<Vec<u8>> {
    Response::builder()
        .status(code)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, "no-store")
        .body(body)
        .unwrap()
}

pub fn serve(app: &App, label: &str, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let none = || answer(StatusCode::NOT_FOUND, "text/plain", vec![]);
    let Some((g, session)) = app.by_window(label) else { return none() };
    let path = decode(req.uri().path());
    if path == "/__ob/rpc" {
        let v = serde_json::from_slice(req.body()).unwrap_or_default();
        let r = session.rpc(&v);
        g.keep_dump(&v);
        return answer(StatusCode::OK, "application/json", r.to_string().into_bytes());
    }
    if g.game.engine == Engine::Qsp {
        if let Some(r) = host(&g, &path) {
            return r;
        }
    }
    let start = g.game.start.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if path == "/" || path == format!("/{start}") {
        return match files::read_text(&g.game.start) {
            Ok(t) => answer(StatusCode::OK, "text/html; charset=utf-8", twine::inject(&t, &g.shown_dict(), Some("/__ob/rpc")).into_bytes()),
            Err(e) => answer(StatusCode::INTERNAL_SERVER_ERROR, "text/plain; charset=utf-8", e.into_bytes()),
        };
    }
    let Some(p) = twine::inside(&g.game.root, &path) else { return none() };
    // Только то, из чего бывают игры: рядом с html могут лежать личные файлы
    let Some(mime) = assets::mime(&files::ext(&p)) else { return none() };
    let range = req.headers().get(header::RANGE).and_then(|h| h.to_str().ok());
    file(&p, mime, range).unwrap_or_else(|_| none())
}

/// Окно для игр QSP: страница и движок наши, от игры только её файлы.
fn host(g: &Open, path: &str) -> Option<Response<Vec<u8>>> {
    let name = if path == "/" { "" } else { path.strip_prefix("/__ob/")? };
    let none = || answer(StatusCode::NOT_FOUND, "text/plain", vec![]);
    let all = || qsp::load(&g.game).map(|l| (qsp::old(&l), l)).unwrap_or_default();
    let read = |p: &std::path::Path| std::fs::read(p).ok().and_then(|d| qsp::modern(&d, &all().0).ok());
    let mut r = if let Some(rel) = name.strip_prefix("part/") {
        // Без имени это сама игра, с именем её часть
        let p = if rel.is_empty() { Some(g.game.start.clone()) } else { twine::inside(&g.game.root, rel).filter(|p| qsp::is_game(p)) };
        p.and_then(|p| read(&p)).map_or_else(none, |d| answer(StatusCode::OK, "application/octet-stream", d))
    } else if name == "hook.js" {
        let (old, locs) = all();
        let names = qsp::names(&locs, &old);
        let js = format!("window.obGame={};\n{}", serde_json::json!({"names": names, "lang": g.target()}), twine::script(&g.shown_dict(), Some("/__ob/rpc")));
        answer(StatusCode::OK, "text/javascript; charset=utf-8", js.into_bytes())
    } else {
        qsp::part(name).map_or_else(none, |(mime, d)| answer(StatusCode::OK, mime, d.to_vec()))
    };
    r.headers_mut().insert(header::CONTENT_SECURITY_POLICY, qsp::RULES.parse().unwrap());
    Some(r)
}

/// Картинка, звук или видео для вкладки файлов: /игра/архив/путь.
pub fn asset(app: &std::sync::Arc<App>, main: bool, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let none = || answer(StatusCode::NOT_FOUND, "text/plain", vec![]);
    let parts: Vec<String> = req.uri().path().trim_start_matches('/').splitn(3, '/').map(decode).collect();
    // Окно с игрой это чужой код, ему файлы других игр не отдаём
    let ([id, pack, path], true) = (parts.as_slice(), main) else { return none() };
    let query = |k: &str| req.uri().query().unwrap_or("").split('&').find_map(|x| x.strip_prefix(k)?.strip_prefix('=').map(String::from));
    let orig = query("orig").is_some_and(|v| v == "1");
    let Ok(g) = app.open(id) else { return none() };
    let a = g.assets();
    let pack = (pack != "-").then_some(pack.as_str());
    let Some(mime) = assets::mime(&assets::real_ext(path)) else { return none() };
    let range = req.headers().get(header::RANGE).and_then(|h| h.to_str().ok());
    // Ролик, который окно играть не умеет: кадр картинкой или одна звуковая дорожка
    if let Some(n) = query("frame") {
        let keep = query("tile").is_none();
        let shot = g.movie(path, pack, keep).and_then(|m| m.lock().unwrap().jpeg(n.parse().unwrap_or(0)));
        return shot.map_or_else(|_| none(), |d| answer(StatusCode::OK, "image/jpeg", d));
    }
    if query("sound").is_some() {
        return g.movie(path, pack, true).map_or_else(|_| none(), |m| part(m.lock().unwrap().sound.clone(), "audio/ogg", range));
    }
    if let Some(p) = a.plain(path, pack).filter(|_| !orig) {
        return file(&p, mime, range).unwrap_or_else(|_| none());
    }
    let Ok(d) = (if orig { a.original(path, pack) } else { a.read(path, pack) }) else { return none() };
    let mut r = part(d, mime, range);
    if orig {
        // Иначе окно не даст прочитать точки картинки, а без них её не перерисовать
        r.headers_mut().insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*".parse().unwrap());
    }
    r
}

/// Данные из памяти целиком или куском, который просит проигрыватель.
fn part(d: Vec<u8>, mime: &str, range: Option<&str>) -> Response<Vec<u8>> {
    let len = d.len() as u64;
    let (code, body, at) = match range.and_then(|r| parse(r, len)) {
        Some((a, b)) => (StatusCode::PARTIAL_CONTENT, d[a as usize..=b as usize].to_vec(), Some(format!("bytes {a}-{b}/{len}"))),
        None => (StatusCode::OK, d, None),
    };
    let mut r = answer(code, mime, body);
    r.headers_mut().insert(header::ACCEPT_RANGES, "bytes".parse().unwrap());
    if let Some(at) = at {
        r.headers_mut().insert(header::CONTENT_RANGE, at.parse().unwrap());
    }
    r
}

fn file(p: &std::path::Path, mime: &str, range: Option<&str>) -> std::io::Result<Response<Vec<u8>>> {
    let mut f = File::open(p)?;
    let len = f.metadata()?.len();
    let Some((a, b)) = range.and_then(|r| parse(r, len)) else {
        let mut v = vec![];
        f.read_to_end(&mut v)?;
        let mut r = answer(StatusCode::OK, mime, v);
        r.headers_mut().insert(header::ACCEPT_RANGES, "bytes".parse().unwrap());
        return Ok(r);
    };
    f.seek(SeekFrom::Start(a))?;
    let mut v = vec![];
    f.take(b - a + 1).read_to_end(&mut v)?;
    let mut r = answer(StatusCode::PARTIAL_CONTENT, mime, v);
    r.headers_mut().insert(header::ACCEPT_RANGES, "bytes".parse().unwrap());
    r.headers_mut().insert(header::CONTENT_RANGE, format!("bytes {a}-{b}/{len}").parse().unwrap());
    Ok(r)
}

/// Кусок видео. Ограничиваем размер, чтобы длинный ролик не ушёл в память целиком.
fn parse(r: &str, len: u64) -> Option<(u64, u64)> {
    let (a, b) = r.strip_prefix("bytes=")?.split(',').next()?.split_once('-')?;
    let (a, b) = if a.is_empty() {
        (len.saturating_sub(b.parse().ok()?), len.checked_sub(1)?)
    } else {
        let a: u64 = a.parse().ok()?;
        (a, b.parse().unwrap_or(u64::MAX).min(len.checked_sub(1)?).min(a.saturating_add(CHUNK - 1)))
    };
    (a <= b && b < len).then_some((a, b))
}

pub fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok());
        if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn ranges_and_names() {
        assert_eq!(super::parse("bytes=0-", 100), Some((0, 99)));
        assert_eq!(super::parse("bytes=10-19", 100), Some((10, 19)));
        assert_eq!(super::parse("bytes=-10", 100), Some((90, 99)));
        assert_eq!(super::parse("bytes=100-", 100), None);
        assert_eq!(super::parse("bytes=0-", 0), None);
        assert_eq!(super::decode("/a%20b/%D0%96.png%"), "/a b/Ж.png%");
    }
}
