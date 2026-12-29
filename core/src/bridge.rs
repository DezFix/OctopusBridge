//! Мост с игрой. Игра сама обращается к программе по 127.0.0.1 со случайным
//! ключом: отдаёт новые строки и значения, забирает переводы и команды.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Inner {
    seen: Option<Instant>,
    state: Value,
    want: String,
    cmds: Vec<Value>,
    /// Журнал новых переводов: игра помнит, до какого места дочитала.
    log: Vec<(String, String)>,
}

type OnMissed = Box<dyn Fn(Vec<String>) + Send + Sync>;
type OnCopy = Box<dyn Fn(&Value) + Send + Sync>;
/// Строка и кто её говорит.
type OnTold = Box<dyn Fn(Vec<(String, String)>) + Send + Sync>;

pub struct Session {
    inner: Mutex<Inner>,
    missed: OnMissed,
    copy: OnceLock<OnCopy>,
    told: OnceLock<OnTold>,
}

impl Session {
    pub fn new(missed: OnMissed) -> Arc<Self> {
        Arc::new(Session { inner: Mutex::default(), missed, copy: OnceLock::new(), told: OnceLock::new() })
    }

    /// Что делать с автосохранением, которое прислала игра.
    pub fn on_copy(&self, f: OnCopy) {
        let _ = self.copy.set(f);
    }

    /// Что делать с текстом, который игра собрала из своих файлов по просьбе `tell`.
    pub fn on_told(&self, f: OnTold) {
        let _ = self.told.set(f);
    }

    pub fn connected(&self) -> bool {
        self.inner.lock().unwrap().seen.is_some_and(|t| t.elapsed() < Duration::from_secs(6))
    }

    /// Выходила ли игра на связь хотя бы раз.
    pub fn met(&self) -> bool {
        self.inner.lock().unwrap().seen.is_some()
    }

    /// Команда игре. Очередь ограничена: зависшая игра не должна копить нажатия.
    pub fn send(&self, cmd: Value) {
        let mut i = self.inner.lock().unwrap();
        if i.cmds.len() < 200 {
            i.cmds.push(cmd);
        }
    }

    /// Какой раздел открыт: игра присылает только нужное.
    pub fn state(&self, want: &str) -> Value {
        let mut i = self.inner.lock().unwrap();
        i.want = want.into();
        i.state.clone()
    }

    pub fn publish(&self, list: impl IntoIterator<Item = (String, String)>) {
        self.inner.lock().unwrap().log.extend(list);
    }

    /// Один обмен с игрой.
    pub fn rpc(&self, req: &Value) -> Value {
        let missed: Vec<String> = req["missed"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str())
            .filter(|s| s.len() < 20_000)
            .take(500)
            .map(String::from)
            .collect();
        let reply = {
            let mut i = self.inner.lock().unwrap();
            i.seen = Some(Instant::now());
            if let Some(s) = req["state"].as_object() {
                if !i.state.is_object() {
                    i.state = json!({});
                }
                for (k, v) in s {
                    i.state[k] = v.clone();
                }
            }
            let rev = (req["rev"].as_u64().unwrap_or(0) as usize).min(i.log.len());
            let end = (rev + 3000).min(i.log.len());
            let tr: Vec<_> = i.log[rev..end].iter().map(|(a, b)| json!([a, b])).collect();
            json!({"tr": tr, "rev": end, "cmds": std::mem::take(&mut i.cmds), "want": i.want})
        };
        if let (Some(f), true) = (self.copy.get(), req["copy"].is_object()) {
            f(&req["copy"]);
        }
        if let (Some(f), Some(l)) = (self.told.get(), req["told"].as_array()) {
            let word = |v: &Value| v.as_str().filter(|s| s.len() < 20_000).map(String::from);
            f(l.iter().filter_map(|x| Some((word(&x[0])?, word(&x[1]).unwrap_or_default()))).collect());
        }
        if !missed.is_empty() {
            (self.missed)(missed);
        }
        reply
    }
}

#[derive(Default)]
struct Shared(RwLock<HashMap<String, Arc<Session>>>);

#[derive(Clone)]
pub struct Server {
    pub port: u16,
    shared: Arc<Shared>,
}

impl Server {
    pub fn start() -> std::io::Result<Self> {
        let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = l.local_addr()?.port();
        let shared = Arc::new(Shared::default());
        let sh = shared.clone();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let sh = sh.clone();
                std::thread::spawn(move || {
                    let _ = serve(s, &sh);
                });
            }
        });
        Ok(Server { port, shared })
    }

    pub fn add(&self, s: Arc<Session>) -> String {
        let token = token();
        self.shared.0.write().unwrap().insert(token.clone(), s);
        token
    }

    pub fn remove(&self, token: &str) {
        self.shared.0.write().unwrap().remove(token);
    }

    pub fn get(&self, token: &str) -> Option<Arc<Session>> {
        self.shared.0.read().unwrap().get(token).cloned()
    }

    pub fn url(&self, token: &str) -> String {
        format!("http://127.0.0.1:{}/rpc/{token}", self.port)
    }
}

/// 128 случайных бит. RandomState берёт зерно у системного генератора.
fn token() -> String {
    use std::hash::{BuildHasher, Hasher, RandomState};
    let r = || RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", r(), r())
}

fn serve(s: TcpStream, sh: &Shared) -> std::io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(10)))?;
    s.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut out = s.try_clone()?;
    let mut r = BufReader::new(s);
    let mut line = String::new();
    r.by_ref().take(4096).read_line(&mut line)?;
    let mut it = line.split_whitespace();
    let (method, path) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
    let (method, path) = (method.to_string(), path.to_string());
    let mut len = 0usize;
    for _ in 0..100 {
        let mut h = String::new();
        r.by_ref().take(8192).read_line(&mut h)?;
        let h = h.trim();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let session = path.strip_prefix("/rpc/").and_then(|t| sh.0.read().unwrap().get(t).cloned());
    let (code, body) = match (method.as_str(), session) {
        ("OPTIONS", _) => ("204 No Content", String::new()),
        ("POST", Some(ses)) if len <= 32 << 20 => {
            let mut b = vec![0; len];
            r.read_exact(&mut b)?;
            match serde_json::from_slice::<Value>(&b) {
                Ok(v) => ("200 OK", ses.rpc(&v).to_string()),
                Err(_) => ("400 Bad Request", String::new()),
            }
        }
        _ => ("404 Not Found", String::new()),
    };
    // Доступ разрешён всем страницам, потому что игра открыта с диска.
    // Чужую страницу остановит ключ в адресе.
    write!(
        out,
        "HTTP/1.1 {code}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\n\
         Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: *\r\nAccess-Control-Allow-Private-Network: true\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}
