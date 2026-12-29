//! OctopusBridge для Unity IL2CPP, а в обычных играх старше 2020.2 только загрузчик
//! нашей библиотеки C# (`mono.rs`). Игра загружает нас сама как
//! `version.dll` из своей папки. Файлы игры не меняются, сети нет: с программой
//! говорим через файлы рядом с игрой. Чужая память наугад не читается: всё идёт
//! через функции `il2cpp_*`, которые движок сам отдаёт наружу.
#![allow(clippy::missing_safety_doc)]

mod api;
mod cheats;
mod engine;
mod link;
mod mono;
mod proxy;
mod screen;
mod win;
mod words;

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::SeqCst};
use std::time::{Duration, Instant};
use win::*;

/// Всё, что живёт в главном потоке игры.
struct App {
    e: engine::Engine,
    w: words::Words,
    s: screen::Screen,
    c: cheats::Cheats,
    l: link::Link,
    start: Instant,
    dir: PathBuf,
    told: bool,
}

impl App {
    fn open(dir: PathBuf) -> Result<App, String> {
        let e = engine::Engine::open()?;
        let w = words::Words::load(&dir)?;
        let on = dir.join("link.txt").is_file();
        if on {
            e.background();
        }
        Ok(App { s: screen::Screen::new(&e), c: cheats::Cheats::default(), l: link::Link::new(dir.clone(), on), e, w, start: Instant::now(), dir, told: false })
    }

    fn step(&mut self) {
        let now = self.start.elapsed().as_secs_f64();
        self.w.on = self.l.on;
        self.s.step(&mut self.e, &mut self.w, now);
        self.c.step(&self.e);
        if self.l.on {
            self.l.step(now, &mut self.e, &mut self.w, &mut self.c, &self.s);
        }
        if !self.told && !self.e.error.is_empty() {
            self.told = true;
            tell(&self.dir, &self.e.error);
        }
    }
}

/// Только вид ошибки: в тексте может оказаться строка игры.
fn tell(dir: &std::path::Path, what: &str) {
    let _ = std::fs::write(dir.join("error.txt"), what);
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}
static OLD: AtomicIsize = AtomicIsize::new(0);
static MSG: AtomicU32 = AtomicU32::new(0);
/// Прошлый шаг ещё не закончен: новых не шлём, чтобы не забить очередь окна.
static BUSY: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);

/// Как собрана игра. У обычной сборки C# здесь путь к нашей библиотеке.
#[derive(Clone)]
enum Kind {
    Il2cpp,
    Mono(PathBuf),
}

/// Папка обмена, если рядом действительно наша игра. Из той же папки
/// `version.dll` берут и другие программы, например обработчик сбоев.
fn home() -> Option<(PathBuf, Kind)> {
    let exe = std::env::current_exe().ok()?;
    let root = exe.parent()?;
    let dir = root.join("ob_translation").join("live");
    let name = exe.file_stem()?.to_string_lossy();
    if !dir.join("dict.txt").is_file() || name.starts_with("UnityCrashHandler") {
        return None;
    }
    if root.join("GameAssembly.dll").is_file() {
        return Some((dir, Kind::Il2cpp));
    }
    let dll = root.join(format!("{name}_Data")).join("Managed").join("OctopusBridge.dll");
    dll.is_file().then_some((dir, Kind::Mono(dll)))
}

/// Ждёт, пока движок будет готов, и дальше только будит главный поток.
fn watch(dir: PathBuf, kind: Kind) {
    let msg = unsafe { RegisterWindowMessageW(wide("OctopusBridge.Step").as_ptr()) };
    MSG.store(msg, SeqCst);
    let mut window = 0;
    while !STOP.load(SeqCst) {
        std::thread::sleep(Duration::from_millis(if window == 0 { 250 } else { 30 }));
        if window != 0 && unsafe { IsWindow(window) } == 0 {
            window = 0;
            BUSY.store(false, SeqCst);
        }
        if window == 0 {
            let ready = match kind {
                Kind::Il2cpp => api::ready(),
                Kind::Mono(_) => mono::ready(),
            };
            match ready {
                Ok(true) => {}
                Ok(false) => continue,
                Err(e) => return tell(&dir, &e),
            }
            let found = game_window();
            if found == 0 {
                continue;
            }
            // Движку даём закончить запуск: первые кадры всё равно заставка
            std::thread::sleep(Duration::from_millis(700));
            unsafe {
                let uni = IsWindowUnicode(found) != 0;
                let own = step as *const () as isize;
                let old = if uni { GetWindowLongPtrW(found, GWLP_WNDPROC) } else { GetWindowLongPtrA(found, GWLP_WNDPROC) };
                if old == 0 {
                    return tell(&dir, "NoWindow");
                }
                if old != own {
                    // Запомнить до замены: сообщения окну могут прийти в тот же миг
                    OLD.store(old, SeqCst);
                    if uni { SetWindowLongPtrW(found, GWLP_WNDPROC, own) } else { SetWindowLongPtrA(found, GWLP_WNDPROC, own) };
                }
            }
            window = found;
        }
        if !BUSY.swap(true, SeqCst) && unsafe { PostMessageW(window, msg, 0, 0) } == 0 {
            BUSY.store(false, SeqCst);
        }
    }
}

/// Окно игры принадлежит её главному потоку, а обращаться к движку можно только из него.
unsafe extern "system" fn step(w: isize, m: u32, a: usize, b: isize) -> isize {
    if m == MSG.load(SeqCst) && m != 0 {
        // Последний шаг мог остаться в очереди окна: второй запуск завёл бы в игре вторую копию
        if STOP.load(SeqCst) {
            return 0;
        }
        let r = std::panic::catch_unwind(|| {
            APP.with(|x| {
                // Окно с вопросом внутри нашего же шага: второй шаг поверх первого не нужен
                let Ok(mut x) = x.try_borrow_mut() else { return };
                if x.is_none() {
                    let Some((dir, kind)) = home() else { return STOP.store(true, SeqCst) };
                    if let Kind::Mono(dll) = kind {
                        match mono::begin(&dll) {
                            Ok(false) => return,
                            Ok(true) => {}
                            Err(e) => tell(&dir, &e),
                        }
                        // Дальше библиотека живёт сама, будить поток больше незачем
                        return STOP.store(true, SeqCst);
                    }
                    match App::open(dir.clone()) {
                        Ok(app) => *x = Some(app),
                        Err(e) => {
                            tell(&dir, &e);
                            return STOP.store(true, SeqCst);
                        }
                    }
                }
                if let Some(app) = x.as_mut() {
                    app.step();
                }
            })
        });
        if r.is_err() {
            // Свой сбой не должен мешать игре: молча выходим из неё
            STOP.store(true, SeqCst);
            if let Some((d, _)) = home() {
                tell(&d, "Panic");
            }
        }
        BUSY.store(false, SeqCst);
        return 0;
    }
    if m == WM_DESTROY {
        STOP.store(true, SeqCst);
    }
    let old = OLD.load(SeqCst);
    if IsWindowUnicode(w) != 0 { CallWindowProcW(old, w, m, a, b) } else { CallWindowProcA(old, w, m, a, b) }
}

#[no_mangle]
unsafe extern "system" fn DllMain(me: isize, why: u32, _: usize) -> i32 {
    if why == 1 {
        DisableThreadLibraryCalls(me);
        if let Some((dir, kind)) = home() {
            // Ждать здесь ничего нельзя, поэтому вся работа в отдельном потоке
            let _ = std::thread::Builder::new().name("OctopusBridge".into()).spawn(move || watch(dir, kind));
        }
    }
    1
}
