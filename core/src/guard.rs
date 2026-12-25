//! Проверка игры до запуска: что её код умеет делать с компьютером.
//! Только чтение файлов. Это поиск известных признаков, а не антивирус:
//! чего проверка не прочитала, она честно считает отдельно.

use crate::detect::{Engine, Game};
use crate::pack::Pack;
use crate::rpa::Rpa;
use crate::{asar::Asar, files, godot, gres, kirikiri, project, rgss, rpgm, tyrano, unity, wolf, zip::Zip};
use regex::Regex;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::OnceLock;

macro_rules! rx {
    ($e:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($e).unwrap())
    }};
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Mark {
    pub kind: &'static str,
    /// 3: так ведут себя вредные программы. 2: обычной игре такое не нужно.
    /// 1: встречается и в честных играх.
    pub level: u8,
    pub file: String,
    /// 0: номера строки нет, код собран.
    pub line: usize,
    pub count: usize,
    pub code: String,
    /// Похоже, это связь внутри самого компьютера, а не интернет.
    pub local: bool,
    /// Код вокруг: номер строки, текст и отмечена ли она. Пустой текст с номером 0: пропуск.
    pub near: Vec<(usize, String, bool)>,
    /// Подпись файла. По ней отметка «проверено» отличает тот же файл от подменённого.
    pub stamp: String,
}

#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub marks: Vec<Mark>,
    /// Сколько файлов с кодом прочитано и сколько прочитать не вышло.
    pub scripts: usize,
    pub unread: usize,
    /// Сколько файлов на диске просмотрено на спрятанные программы.
    pub files: usize,
}

fn level(kind: &str) -> u8 {
    match kind {
        "personal" | "auto" => 3,
        "run" | "load" | "camera" | "hidden" | "fake" => 2,
        _ => 1,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Lang {
    Js,
    Py,
    Rb,
    Gd,
    Tjs,
}

type Rules = Vec<(&'static str, Regex)>;

/// Общее для всех языков: чужие пароли и автозапуск узнаются по путям.
fn rules(lang: Lang) -> &'static Rules {
    static ALL: OnceLock<[Rules; 5]> = OnceLock::new();
    let make = |own: &[(&'static str, &str)]| {
        let common = [
            ("personal", r#"(?i)[\\/'"]Login Data\b|cookies\.sqlite|\bwallet\.dat\b|Local Storage[\\/]+leveldb|\bkey4\.db\b"#),
            ("auto", r"(?i)CurrentVersion[\\/]+Run\b|Start Menu[\\/]+Programs[\\/]+Startup|\bschtasks\b"),
        ];
        own.iter().chain(&common).map(|(k, r)| (*k, Regex::new(r).unwrap())).collect()
    };
    let all = ALL.get_or_init(|| {
        [
            make(&[
                ("run", r"\bchild_process\b|\bWScript\.|\bActiveXObject\b|\bprocess\.binding\s*\("),
                ("open", r"\bshell\.open(?:Path|Item|External)\b|\bShell\.open(?:Item|External)\b"),
                ("net", r#"\brequire\(\s*\\*['"`](?:node:)?(?:https?|http2|net|dgram|tls|ws|axios|request|got|node-fetch)\\*['"`]\s*\)|\bfetch\(\s*\\*['"`]https?:|\bnew\s+WebSocket\(|\bsendBeacon\(|\.open\(\s*\\*['"`]\w+\\*['"`]\s*,\s*\\*['"`]https?:|\$\.(?:get|post|ajax|getScript|getJSON)\(\s*\\*['"`]https?:"#),
                ("camera", r"\bgetUserMedia\b|\bgetDisplayMedia\b|\bdesktopCapturer\b"),
                ("hidden", r"\beval\(\s*(?:window\.)?(?:atob|unescape|Buffer|String\.fromCharCode)\b|\bFunction\(\s*(?:atob|unescape|Buffer)\b"),
                ("tangled", r"\b_0x[0-9a-f]{4,}\b|\beval\(function\(p,a,c,k,e"),
                ("wipe", r"\brmdirSync\b|\brmSync\b|\brimraf\b"),
            ]),
            make(&[
                ("run", r"\bos\s*\.\s*(?:system|startfile|popen\d?|spawn[lv]\w*|exec[lv]\w*)\b|\bsubprocess\s*\.|\b(?:import|from)\s+(?:subprocess|commands)\b|\bShellExecute|\bWinExec\b|\bCreateProcess"),
                ("net", r"\b(?:import|from)\s+(?:urllib\w*|httplib\w*|http\.client|requests|socket|ftplib|smtplib|websocket\w*|aiohttp)\b|\bimport_module\(\s*['\x22](?:urllib|socket|requests)|\burllib2?\.(?:request|urlopen|urlretrieve)|\burlopen\(|\brequests\.(?:get|post)\(|\bsocket\.(?:socket|create_connection)\(|\brenpy\.fetch\("),
                ("load", r"\burlretrieve\b"),
                ("camera", r"\b(?:import|from)\s+(?:cv2|pyaudio|sounddevice|picamera|pynput|pyautogui)\b|\bpygame\.camera\b|\bImageGrab\b"),
                ("hidden", r"\b(?:exec|eval)\s*\(\s*(?:zlib|base64|marshal|codecs|bytes|bytearray|compile\(\s*(?:zlib|base64)|__import__)\b|\bmarshal\.loads\b"),
                ("system", r"\bctypes\s*\.|\b(?:import|from)\s+(?:ctypes|_?winreg)\b"),
                ("wipe", r"\brmtree\("),
            ]),
            make(&[
                ("run", r#"(?:^|[^\w.:'"])(?:Kernel\.)?(?:system|spawn|exec)\s*\(?\s*["']|\bIO\.popen\b|%x[\[({]|(?:^|[=(])\s*`[^`]+`|\bShellExecute|\bWinExec\b|\bCreateProcess"#),
                ("net", r"(?i)\bNet::HTTP\b|\bTCPSocket\b|\bUDPSocket\b|\bopen-uri\b|\bwininet\b|\bwinhttp\b|\bws2_32\b|\bwsock32\b"),
                ("load", r"\bURLDownloadToFile"),
                ("camera", r"(?i)\bavicap32\b|\bwaveInOpen\b"),
                ("hidden", r"\beval\s*\(?\s*(?:Zlib|Marshal|\[|\S+\.unpack)"),
                ("wipe", r"\bFileUtils\.rm_r|\bremove_entry\b"),
            ]),
            make(&[
                ("run", r"\bOS\.(?:execute|execute_with_pipe|create_process|create_instance)\b"),
                ("open", r"\bOS\.shell_open\b"),
                ("net", r"\bHTTPRequest\b|\bHTTPClient\b|\bStreamPeerTCP\b|\bStreamPeerTLS\b|\bPacketPeerUDP\b|\bWebSocket(?:Peer|Client)\b|\bTCPServer\b|\bTCP_Server\b|\bUDPServer\b"),
                ("load", r"\bdownload_file\b"),
                ("camera", r"\bCameraServer\b|\bCameraFeed\b|\bAudioStreamMicrophone\b"),
                ("system", r"\bload_resource_pack\b"),
                ("wipe", r"\bOS\.move_to_trash\b"),
            ]),
            make(&[
                ("run", r"\bSystem\.shellExecute\b|\bcommandExecute\b"),
                ("net", r"\bHttpRequest\b|\bhttprequest\.dll\b|\bXMLHttpRequest\b"),
                ("system", r"\bWIN32OLE\b|\bwin32ole\.dll\b"),
                ("wipe", r"\bStorages\.(?:deleteFile|removeDirectory)\b"),
            ]),
        ]
    });
    &all[lang as usize]
}

/// Кусок строки вокруг находки: по нему человек поймёт, о чём речь.
fn piece(line: &str, at: usize) -> String {
    let near = |mut i: usize| {
        while !line.is_char_boundary(i) {
            i -= 1;
        }
        i
    };
    let from = near(at.saturating_sub(30));
    let s: String = line[from..].chars().take(140).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Сколько строк кода показать до находки, после неё и в скольких местах файла.
const BEFORE: usize = 8;
const AFTER: usize = 16;
const PLACES: usize = 3;

/// Код вокруг находок. Пустые строки пропускаем, длинные обрезаем.
fn around(lines: &[&str], hits: &[(usize, usize)]) -> Vec<(usize, String, bool)> {
    let full: Vec<usize> = (0..lines.len()).filter(|i| !lines[*i].trim().is_empty()).collect();
    let mut out: Vec<(usize, String, bool)> = vec![];
    let mut done = 0;
    let mut places = hits.to_vec();
    places.dedup_by_key(|h| h.0);
    let marked: Vec<usize> = places.iter().map(|h| h.0).collect();
    for (row, _) in places.iter().take(PLACES) {
        let Ok(k) = full.binary_search(row) else { continue };
        let from = k.saturating_sub(BEFORE).max(done);
        if from > done && !out.is_empty() {
            out.push((0, String::new(), false));
        }
        for &i in full.iter().take(k + AFTER + 1).skip(from) {
            // В сжатом коде вся игра бывает одной строкой: берём кусок вокруг находки
            let at = places.iter().find(|h| h.0 == i).map_or(0, |h| h.1.saturating_sub(150));
            let at = (0..=at).rev().find(|a| lines[i].is_char_boundary(*a)).unwrap_or(0);
            let cut: String = lines[i][at..].chars().take(if marked.contains(&i) { 500 } else { 160 }).collect();
            out.push((i + 1, cut.trim_end().replace('\t', "    "), marked.contains(&i)));
        }
        done = done.max(k + AFTER + 1);
    }
    // Общий отступ ничего не говорит, а место занимает
    let gap = out.iter().filter(|l| l.0 > 0).map(|l| l.1.len() - l.1.trim_start_matches(' ').len()).min().unwrap_or(0);
    out.iter_mut().filter(|l| l.0 > 0).for_each(|l| drop(l.1.drain(..gap)));
    out
}

/// Обращение к самому компьютеру, а не в интернет: так работает и наш мост.
fn local(line: &str, at: usize) -> bool {
    let near: String = line[at..].chars().take(90).collect();
    near.contains("127.0.0.1") || near.contains("//localhost")
}

#[derive(Default)]
struct Scan {
    r: Report,
}

impl Scan {
    fn mark(&mut self, kind: &'static str, file: &str, line: usize, code: String) {
        // `.rpy` и собранный из него `.rpyc` это один и тот же код
        let same = |a: &str| a.strip_suffix('c').filter(|s| s.ends_with(".rpy") || s.ends_with(".rpym") || s.ends_with(".py")).unwrap_or(a).to_string();
        if let Some(m) = self.r.marks.iter_mut().rev().find(|m| m.kind == kind && same(&m.file) == same(file)) {
            if m.file == file {
                m.count += 1;
            } else if m.line == 0 && line > 0 {
                *m = Mark { kind, level: level(kind), file: file.into(), line, count: 1, code, local: false, near: vec![], stamp: String::new() };
            }
            return;
        }
        self.r.marks.push(Mark { kind, level: level(kind), file: file.into(), line, count: 1, code, local: false, near: vec![], stamp: String::new() });
    }

    fn code(&mut self, lang: Lang, file: &str, text: &str, numbered: bool) {
        self.r.scripts += 1;
        let (mut net, mut url) = (None, None);
        let mut hits: Vec<(&'static str, usize, usize)> = vec![];
        for (n, line) in text.lines().enumerate() {
            let t = line.trim_start();
            if t.starts_with(if matches!(lang, Lang::Js | Lang::Tjs) { "//" } else { "#" }) {
                continue;
            }
            let no = if numbered { n + 1 } else { 0 };
            for (kind, rx) in rules(lang) {
                for m in rx.find_iter(line) {
                    if *kind == "net" {
                        if local(line, m.start()) {
                            continue;
                        }
                        net.get_or_insert((no, piece(line, m.start())));
                    }
                    self.mark(kind, file, no, piece(line, m.start()));
                    hits.push((kind, n, m.start()));
                }
            }
            if lang == Lang::Js && url.is_none() {
                let out = |m: &regex::Match| !local(line, m.start()) && !line[m.start()..].contains("w3.org");
                url = rx!(r#"['"`]https?://"#).find_iter(line).find(out).map(|m| (no, piece(line, m.start()), n, m.start()));
            }
        }
        // Адрес часто лежит в переменной, а запрос стоит в другой строке
        if net.is_none() && url.is_some() && rx!(r"\bfetch\(|\bXMLHttpRequest\b|\$\.ajax\(").is_match(text) {
            let (no, code, n, at) = url.unwrap();
            net = Some((no, code.clone()));
            self.mark("net", file, no, code);
            hits.push(("net", n, at));
        }
        let writes = match lang {
            Lang::Js => rx!(r"\bcreateWriteStream\b|\bwriteFile(?:Sync)?\b").is_match(text),
            Lang::Py => rx!(r#"\bopen\([^)\n]*,\s*['"][wa]b?\+?['"]"#).is_match(text),
            _ => false,
        };
        if let (Some((no, code)), true) = (net, writes) {
            self.mark("load", file, no, code);
            hits.extend(hits.iter().find(|h| h.0 == "net").map(|h| ("load", h.1, h.2)));
        }
        if hits.is_empty() {
            return;
        }
        let lines: Vec<&str> = text.lines().collect();
        let stamp = hex(Sha256::digest(text));
        let outside = rx!(r#"(?i)\b(?:https?|wss?|ftp)://([^\s"'`/:]+)"#).captures_iter(text).any(|c| !matches!(&c[1], "127.0.0.1" | "localhost"));
        let home = !outside && (text.contains("127.0.0.1") || text.contains("localhost"));
        for m in self.r.marks.iter_mut().filter(|m| m.file == file && m.near.is_empty()) {
            let places: Vec<(usize, usize)> = hits.iter().filter(|h| h.0 == m.kind).map(|h| (h.1, h.2)).collect();
            m.near = around(&lines, &places);
            m.stamp = stamp.clone();
            m.local = m.kind == "net" && home;
        }
    }

    /// Файл с кодом по его имени. `None` вместо данных: прочитать не вышло.
    fn file(&mut self, name: &str, data: Option<Vec<u8>>) {
        let e = files::ext(Path::new(name));
        let lang = match e.as_str() {
            "js" | "mjs" | "cjs" | "html" | "htm" | "ks" | "json" => Lang::Js,
            "rpy" | "rpym" | "rpyc" | "rpymc" | "py" | "pyc" | "pyo" => Lang::Py,
            "rb" | "rxdata" | "rvdata" | "rvdata2" => Lang::Rb,
            "gd" | "gdc" | "gde" | "tscn" => Lang::Gd,
            _ => return,
        };
        let Some(d) = data else { return self.r.unread += 1 };
        let mut numbered = matches!(e.as_str(), "js" | "mjs" | "cjs" | "html" | "htm" | "ks" | "rpy" | "rpym" | "py" | "rb" | "gd" | "tscn");
        let text = match e.as_str() {
            "rpyc" | "rpymc" => ob_renpy_rpyc::code(&d).ok().map(|v| v.join("\n")),
            "gdc" | "gde" => gres::code(&d).map(|(t, lines)| {
                numbered = lines;
                t
            }),
            _ => Some(tyrano::text(&d)),
        };
        match text {
            Some(t) => self.code(lang, name, &t, numbered),
            None => self.r.unread += 1,
        }
    }

    fn packed(&mut self, pack: &str, name: &str) {
        if runs(&files::ext(Path::new(name))) {
            self.mark("fake", &format!("{pack}: {name}"), 0, String::new());
        }
    }
}

/// То, что Windows запускает двойным щелчком.
fn runs(ext: &str) -> bool {
    matches!(ext, "exe" | "scr" | "com" | "pif" | "msi" | "hta") || script(ext)
}
fn script(ext: &str) -> bool {
    matches!(ext, "bat" | "cmd" | "vbs" | "vbe" | "ps1" | "wsf" | "jse" | "reg" | "lnk")
}

/// Программа Windows под чужим именем: «картинка», которая на деле exe.
fn program(p: &Path) -> bool {
    let read = || -> std::io::Result<bool> {
        let mut f = File::open(p)?;
        let mut h = [0; 64];
        f.read_exact(&mut h)?;
        if &h[..2] != b"MZ" {
            return Ok(false);
        }
        f.seek(SeekFrom::Start(u32::from_le_bytes(h[60..].try_into().unwrap()) as u64))?;
        let mut s = [0; 4];
        f.read_exact(&mut s)?;
        Ok(&s == b"PE\0\0")
    };
    read().unwrap_or(false)
}

/// Файлы на диске: лишние программы, командные файлы, программы под чужим именем.
fn disk(s: &mut Scan, game: &Game) {
    let known = rx!(r"(?i)^(?:notification_helper|nwjc?|chromedriver|payload|pythonw?|zsync(?:make)?|crashpad_handler|unitycrashhandler\d*|elevate|game(?:pro)?|config|editor|unins\w*|dxwebsetup|dxsetup|vc_?redist.*|createdump)\.exe$");
    let libs = rx!(r"(?i)^(?:rgss.*|d3d.*|libegl|libglesv2|ffmpeg.*|node|nw.*|vk_swiftshader|vulkan-1|dxcompiler|dxil|steam_api(?:64)?|sdk?encryptedappticket.*|libgcc.*|libstdc.*|libwinpthread.*|libpython.*|python\d*|librenpython|msvc.*|vcruntime.*|ucrtbase.*|api-ms.*|openal.*|soft_oal|gugurusmf.*|guruguru.*|chrome.*|natives_blob|swiftshader.*|wing|ruby.*|zlib.*)\.dll$");
    let stem = game.start.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
    for p in files::walk(&game.root) {
        let rel = p.strip_prefix(&game.root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
        if rel.starts_with(project::DIR) {
            continue;
        }
        s.r.files += 1;
        let name = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        let e = files::ext(&p);
        // Папка lib у Ren'Py это сам движок: десятки его программ и библиотек
        let engine = game.engine == Engine::Renpy && rel.starts_with("lib/") || game.engine == Engine::Unity && (rel.contains("_Data/Managed/") || rel.starts_with("MonoBleedingEdge/") || matches!(name.as_str(), "unityplayer.dll" | "gameassembly.dll" | "baselib.dll") || rel == "version.dll" && unity::native_is_ours(&p));
        match e.as_str() {
            _ if script(&e) => s.mark("script", &rel, 0, String::new()),
            "exe" => {
                let own = name.trim_end_matches(".exe").trim_end_matches("-32").trim_end_matches(".console").trim_end_matches("_ob") == stem;
                if !own && !engine && !known.is_match(&name) {
                    s.mark("exe", &rel, 0, String::new());
                }
            }
            _ if runs(&e) => s.mark("exe", &rel, 0, String::new()),
            "dll" => {
                if !engine && !libs.is_match(&name) {
                    s.mark("dll", &rel, 0, String::new());
                }
            }
            "node" | "pyd" | "so" | "ocx" | "ax" | "cpl" | "sys" | "drv" | "mui" | "ob_backup" => {}
            _ => {
                if program(&p) {
                    s.mark("fake", &rel, 0, String::new());
                }
            }
        }
    }
}

fn hex(d: impl AsRef<[u8]>) -> String {
    d.as_ref().iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// Подпись файла по его содержимому. Читаем частями: программы бывают на сотни мегабайт.
fn stamp(p: &Path) -> std::io::Result<String> {
    let (mut f, mut h, mut part) = (File::open(p)?, Sha256::new(), vec![0; 1 << 20]);
    loop {
        match f.read(&mut part)? {
            0 => return Ok(hex(h.finalize())),
            n => h.update(&part[..n]),
        }
    }
}

/// Подписи находок без кода. Архив целиком не читаем, он бывает на гигабайты: хватает размера и времени.
fn stamps(s: &mut Scan, game: &Game) {
    let mut all = None;
    for m in s.r.marks.iter_mut().filter(|m| m.stamp.is_empty()) {
        if let Ok(v) = stamp(&game.root.join(&m.file)) {
            m.stamp = v;
            continue;
        }
        let Some((pack, _)) = m.file.split_once(": ") else { continue };
        let all = all.get_or_insert_with(|| files::walk(&game.root));
        let mine = |p: &&std::path::PathBuf| p.ends_with(pack) || pack == "pck" && (files::ext(p) == "pck" || **p == game.start);
        let seen: Vec<String> = all.iter().filter(mine).filter_map(|p| p.metadata().ok()).map(|d| format!("{} {:?}", d.len(), d.modified().ok())).collect();
        if !seen.is_empty() {
            m.stamp = hex(Sha256::digest(seen.join("\n")));
        }
    }
}

/// Файлы с кодом из папки. Прочитанное из папки важнее архива.
fn folder(s: &mut Scan, dir: &Path, prefix: &str, want: impl Fn(&str) -> bool) {
    for p in files::walk(dir) {
        let rel = p.strip_prefix(dir).unwrap_or(&p).to_string_lossy().replace('\\', "/");
        if !rel.starts_with(project::DIR) && want(&rel) {
            s.file(&format!("{prefix}{rel}"), std::fs::read(&p).ok());
        }
    }
}

fn ends(name: &str, list: &[&str]) -> bool {
    list.contains(&files::ext(Path::new(name)).as_str())
}

const WEB: [&str; 6] = ["js", "mjs", "cjs", "html", "htm", "ks"];

pub fn check(game: &Game) -> Report {
    let mut s = Scan::default();
    let root = &game.root;
    match game.engine {
        // Рядом с html лежат личные файлы человека: смотрим только саму игру
        Engine::Twine => s.file(&game.start.file_name().unwrap_or_default().to_string_lossy(), std::fs::read(&game.start).ok()),
        Engine::Rpgm => {
            let b = rpgm::base(root);
            // В командах карты автор тоже может писать код
            folder(&mut s, &b, "", |n| ends(n, &WEB) || n.starts_with("data/") && ends(n, &["json"]));
        }
        Engine::Renpy => {
            let dir = root.join("game");
            let code = |n: &str| ends(n, &["rpy", "rpym", "rpyc", "rpymc", "py", "pyc", "pyo"]);
            // Эти файлы наши: перед каждым запуском программа пишет их заново
            folder(&mut s, &dir, "game/", |n| code(n) && !n.starts_with("ob_octopus") && !n.starts_with("cache/") && !n.starts_with("saves/"));
            for p in files::walk(&dir).iter().filter(|p| crate::rpa::is(p)) {
                let name = p.strip_prefix(&dir).unwrap_or(p).to_string_lossy().replace('\\', "/");
                let Ok(a) = Rpa::open(p) else {
                    s.r.unread += 1;
                    continue;
                };
                for n in a.index.keys() {
                    s.packed(&name, n);
                    if code(n) {
                        s.file(&format!("{name}: {n}"), a.read(n).ok());
                    }
                }
            }
        }
        Engine::Rgss => {
            for (name, text) in rgss::sources(game) {
                match text {
                    Some(t) => s.code(Lang::Rb, &name, &t, true),
                    None => s.r.unread += 1,
                }
            }
            folder(&mut s, root, "", |n| ends(n, &["rb"]));
        }
        Engine::Godot => match godot::open(game) {
            Ok(p) if !p.locked => {
                for n in p.index.keys() {
                    s.packed("pck", n);
                    if ends(n, &["gd", "gdc", "gde", "tscn"]) {
                        s.file(n, p.read(n).ok());
                    } else if ends(n, &["cs"]) {
                        // Игра на C#: её код лежит в библиотеке, читать её мы не умеем
                        s.r.unread += 1;
                    }
                }
            }
            _ => s.r.unread += 1,
        },
        Engine::Tyrano => {
            folder(&mut s, root, "", |n| ends(n, &WEB));
            let mut packs: Vec<(String, Pack)> = vec![];
            if let Ok(a) = Asar::open(&root.join("resources/app.asar")) {
                packs.push(("app.asar".into(), Pack::Asar(a)));
            }
            for p in [root.join("package.nw"), game.start.clone()] {
                packs.extend(Zip::open(&p).map(|z| (p.file_name().unwrap_or_default().to_string_lossy().into_owned(), Pack::Zip(z))));
            }
            for (name, p) in &packs {
                for (n, _) in p.list() {
                    s.packed(name, &n);
                    if ends(&n, &WEB) {
                        s.file(&format!("{name}: {n}"), p.read(&n).ok());
                    }
                }
            }
        }
        // Код игры скомпилирован, читать его мы не умеем: так и говорим
        Engine::Unity => s.r.unread += files::walk(root).iter().filter(|p| p.file_name().is_some_and(|n| {
            let n = n.to_string_lossy();
            n.starts_with("Assembly-") || n == "GameAssembly.dll"
        })).count(),
        // Скриптов нет совсем, остаются только файлы на диске
        Engine::Rm2k => {}
        Engine::Kirikiri => {
            let site = kirikiri::Site::open(root, &game.start);
            for (pack, n) in site.packed() {
                s.packed(&pack, &n);
            }
            for (n, t) in site.sources() {
                match t {
                    Some(t) => s.code(Lang::Tjs, &n, &t, true),
                    None => s.r.unread += 1,
                }
            }
        }
        // Скриптов у Wolf RPG нет, проверять можно только файлы
        Engine::Wolf => {
            for (name, p) in wolf::packs(root) {
                for (n, _) in Pack::Dxa(p).list() {
                    s.packed(&name, &n);
                }
            }
        }
    }
    if game.engine != Engine::Twine {
        disk(&mut s, game);
        stamps(&mut s, game);
    }
    let mut r = s.r;
    // Скачать и тут же запустить: так ведёт себя загрузчик вирусов. Поодиночке это обычное дело
    let both: Vec<String> = r.marks.iter().filter(|m| m.kind == "run" && r.marks.iter().any(|x| x.kind == "load" && x.file == m.file)).map(|m| m.file.clone()).collect();
    r.marks.iter_mut().filter(|m| matches!(m.kind, "run" | "load") && both.contains(&m.file)).for_each(|m| m.level = 3);
    // Сколько мест с одинаковым ответом, видно по счётчику, а важное идёт первым
    r.marks.sort_by(|a, b| b.level.cmp(&a.level).then_with(|| a.file.cmp(&b.file)));
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(lang: Lang, t: &str) -> Vec<&'static str> {
        let mut s = Scan::default();
        s.code(lang, "a", t, true);
        s.r.marks.iter().map(|m| m.kind).collect()
    }

    #[test]
    fn own_hooks_are_clean() {
        // Своих скриптов программа не боится: они говорят только с этим компьютером
        for (l, t) in [
            (Lang::Js, include_str!("../hooks/rpgmaker.js")),
            (Lang::Js, include_str!("../hooks/tyrano.js")),
            (Lang::Js, include_str!("../hooks/electron.js")),
            (Lang::Js, include_str!("../hooks/twine.js")),
            (Lang::Rb, include_str!("../hooks/rgss_hook.rb")),
        ] {
            assert_eq!(kinds(l, t), Vec::<&str>::new());
        }
    }

    #[test]
    fn finds_what_code_can_do() {
        for (l, t, want) in [
            (Lang::Js, "const c = require('child_process');", vec!["run"]),
            (Lang::Js, r#"{"code":355,"parameters":["require(\"child_process\").exec(x)"]}"#, vec!["run"]),
            (Lang::Js, "var u = 'https://site.example/a.exe';\nfetch(u).then(b => fs.writeFileSync('a.exe', b))", vec!["net", "load"]),
            (Lang::Js, "navigator.mediaDevices.getUserMedia({video: true})", vec!["camera"]),
            (Lang::Js, "eval(atob('eA=='))", vec!["hidden"]),
            (Lang::Js, "var x = 1; // http\n// require('child_process')\nfetch('data/Map001.json'); var ns = 'http://www.w3.org/2000/svg';", vec![]),
            (Lang::Js, "fetch('http://127.0.0.1:5000/x')", vec![]),
            (Lang::Js, "fs.writeFileSync(p, save); new XMLHttpRequest()", vec![]),
            (Lang::Py, "$ os.system('x')", vec!["run"]),
            (Lang::Py, "import urllib2\nopen('a', 'wb').write(urllib2.urlopen(u).read())", vec!["net", "load"]),
            (Lang::Py, "exec(zlib.decompress(d))", vec!["hidden"]),
            (Lang::Py, "e \"The subprocess and socket requests failed.\"\n$ system.points = 1\nimport os\nos.path.join(a, b)", vec![]),
            (Lang::Rb, "system(\"start x\")", vec!["run"]),
            (Lang::Rb, "Win32API.new('urlmon', 'URLDownloadToFileA', 'pppll', 'l')", vec!["load"]),
            (Lang::Rb, "$data_system.name\nWin32API.new('user32', 'GetAsyncKeyState', 'i', 'i')\n@system = \"x\"\n$game_system.exec\nWin32API.new('kernel32', 'GetPrivateProfileString', 'pppplp', 'l')", vec![]),
            (Lang::Gd, "OS.execute(\"x\", [])", vec!["run"]),
            (Lang::Gd, "AnimationPlayer.execute", vec![]),
            (Lang::Py, "p = 'C:/x/Google/Chrome/User Data/Default/Login Data'", vec!["personal"]),
        ] {
            assert_eq!(kinds(l, t), want, "{t}");
        }
    }

    #[test]
    fn code_around_a_finding() {
        let mut s = Scan::default();
        let far = "    x = 1\n".repeat(40);
        s.code(Lang::Py, "a", &format!("    if a:\n\n        os.system('one')\n{far}    os.system('two')\n"), true);
        let near = &s.r.marks[0].near;
        // Общий отступ убран, пустых строк нет, между двумя местами пропуск
        assert_eq!(near[..2], [(1, "if a:".to_string(), false), (3, "    os.system('one')".to_string(), true)]);
        assert_eq!(near.iter().filter(|l| l.0 == 0).count(), 1);
        assert_eq!(near.iter().filter(|l| l.2).count(), 2);
        // Код одной огромной строкой: кусок, а не вся игра
        let mut s = Scan::default();
        s.code(Lang::Js, "a", &format!("{}require('child_process').exec('calc'){}", "ж;".repeat(5000), "y;".repeat(5000)), true);
        let near = &s.r.marks[0].near;
        assert!(near.len() == 1 && near[0].1.contains("exec('calc')") && near[0].1.chars().count() <= 500);
        // Адрес лежит далеко от запроса, но других адресов в файле нет
        for (t, want) in [("new WebSocket(u)\nu = 'ws://127.0.0.1:80'", Some(true)), ("new WebSocket(u)\nu = 'wss://site.example'; v = '127.0.0.1'", Some(false))] {
            let mut s = Scan::default();
            s.code(Lang::Js, "a", t, true);
            assert_eq!(s.r.marks.iter().find(|m| m.kind == "net").map(|m| m.local), want, "{t}");
        }
    }

    #[test]
    fn stamp_follows_the_file() {
        let stamp = |t: &str| {
            let mut s = Scan::default();
            s.code(Lang::Py, "a", t, true);
            s.r.marks[0].stamp.clone()
        };
        // Отметка человека держится на этой подписи: любое изменение файла должно её менять
        let a = stamp("os.system('x')\n");
        assert!(!a.is_empty() && a == stamp("os.system('x')\n"));
        assert_ne!(a, stamp("os.system('x')\ny = 1\n"));
    }

    #[test]
    fn minified_line_is_not_excused_by_localhost() {
        let far = " ".repeat(200);
        assert_eq!(kinds(Lang::Js, &format!("fetch('https://site.example');{far}'http://127.0.0.1'")), ["net"]);
        assert!(kinds(Lang::Js, &format!("ж{far}require('child_process')")).contains(&"run"));
    }
}
