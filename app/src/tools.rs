//! Автокликер и запись действий: мышь и клавиши в окне игры. От движка не зависит.
//! Всё происходит, только пока впереди окно самой игры: щелчки не уходят в чужие окна,
//! а то, что человек печатает в других программах, в запись не попадает.

use crate::games::{App, Open};
use ob_core::detect::Engine;
use ob_core::{files, launch};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tauri::State;
use windows::core::{BOOL, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

type Out<T> = Result<T, String>;
type Keys = [bool; 256];

/// Клавиши управления: F6, F7 и F8 подряд, их легко запомнить.
const CLICK: i32 = 0x75;
const RECORD: i32 = 0x76;
const PLAY: i32 = 0x77;
const KEYS: [i32; 3] = [CLICK, RECORD, PLAY];
/// Дольше не пишем: забытая запись не должна расти без конца.
const LONGEST: u32 = 10 * 60 * 1000;

#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(data: *const u8, module: *const u8, flags: u32) -> i32;
}

// ── Запись ──

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Act {
    /// Доли ширины и высоты окна: игру могли передвинуть или растянуть.
    Move(f32, f32),
    /// Код клавиши Windows, кнопки мыши тоже здесь.
    Key(u8, bool),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Record {
    n: u32,
    #[serde(default)]
    name: String,
    ms: u32,
    steps: Vec<(u32, Act)>,
}

const fn mouse(k: u8) -> bool {
    matches!(k, 1 | 2 | 4 | 5 | 6)
}

/// Что можно записать и повторить. Alt и Win переключают окна, а без них повтор не уйдёт из игры.
fn wanted(k: u8) -> bool {
    const GENERIC: [u8; 3] = [0x10, 0x11, 0x12];
    const AWAY: [u8; 4] = [0x5B, 0x5C, 0xA4, 0xA5];
    k > 0 && k != 3 && k < 0xE0 && !GENERIC.contains(&k) && !AWAY.contains(&k) && ![CLICK, RECORD, PLAY].contains(&(k as i32))
}

struct Recorder {
    /// Нажатое ещё до записи: пока не отпустят, это не наше.
    before: Keys,
    held: Keys,
    pos: Option<(f32, f32)>,
    moved: u32,
    steps: Vec<(u32, Act)>,
}

impl Recorder {
    fn new(down: &Keys) -> Self {
        Self { before: *down, held: [false; 256], pos: None, moved: 0, steps: vec![] }
    }

    /// `pos` пусто, когда указатель не над игрой.
    fn tick(&mut self, ms: u32, pos: Option<(f32, f32)>, down: &Keys) {
        let press = |k: u8, s: &Self| down[k as usize] && !s.held[k as usize] && !s.before[k as usize] && (pos.is_some() || !mouse(k));
        let click = (1..7u8).any(|k| mouse(k) && (press(k, self) || self.held[k as usize] && !down[k as usize]));
        if let Some(p) = pos.filter(|p| self.pos != Some(*p) && (click || self.steps.is_empty() || ms - self.moved >= 15)) {
            self.steps.push((ms, Act::Move(p.0, p.1)));
            (self.pos, self.moved) = (Some(p), ms);
        }
        for k in (1..=255u8).filter(|k| wanted(*k)) {
            let i = k as usize;
            if press(k, self) {
                self.held[i] = true;
                self.steps.push((ms, Act::Key(k, true)));
            } else if self.held[i] && !down[i] {
                self.held[i] = false;
                self.steps.push((ms, Act::Key(k, false)));
            }
            self.before[i] &= down[i];
        }
    }

    fn end(mut self, ms: u32) -> Vec<(u32, Act)> {
        self.tick(ms, None, &[false; 256]);
        self.steps
    }
}

// ── Повтор ──

struct Player {
    rec: Arc<Record>,
    speed: f32,
    times: u32,
    from: u32,
    next: usize,
    round: u32,
}

impl Player {
    /// Что пора сделать. Пусто в ответе: запись сыграна нужное число раз.
    fn due(&mut self, ms: u32) -> Option<Vec<Act>> {
        if self.times > 0 && self.round >= self.times {
            return None;
        }
        let t = ((ms - self.from) as f32 * self.speed) as u32;
        let left = &self.rec.steps[self.next..];
        let n = left.partition_point(|s| s.0 <= t);
        let v = left[..n].iter().map(|s| s.1).collect();
        self.next += n;
        if self.next == self.rec.steps.len() && t >= self.rec.ms.max(50) {
            (self.round, self.next, self.from) = (self.round + 1, 0, ms);
        }
        Some(v)
    }
}

struct Clicker {
    next: u32,
    down: Option<(u8, u32)>,
}

impl Clicker {
    /// Кнопку держим подольше: многие игры смотрят на неё раз в кадр и мгновенное нажатие пропускают.
    fn tick(&mut self, ms: u32, key: u8, every: u32) -> Option<Act> {
        if let Some((k, till)) = self.down {
            return (ms >= till).then(|| { self.down = None; Act::Key(k, false) });
        }
        (ms >= self.next).then(|| {
            self.next = ms + every;
            self.down = Some((key, ms + (every / 2).min(40)));
            Act::Key(key, true)
        })
    }
}

// ── Настройки и записи игры ──

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    every: u32,
    key: u8,
    speed: f32,
    /// Ноль: пока не остановят.
    times: u32,
    /// Номер выбранной записи.
    pick: u32,
    /// Включён ли автокликер. Выключенный инструмент свою клавишу не занимает: она может быть нужна игре.
    click: bool,
    /// То же для записи и повтора.
    record: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self { every: 200, key: 1, speed: 1.0, times: 1, pick: 0, click: true, record: true }
    }
}

impl Config {
    /// Какие из [`KEYS`] сейчас наши.
    fn keys(&self) -> [bool; 3] {
        [self.click, self.record, self.record]
    }

    fn sane(mut self) -> Self {
        // Чаще нельзя: нажатие станет короче кадра, и игра пропустит почти все
        self.every = self.every.clamp(50, 3_600_000);
        self.speed = if self.speed.is_finite() { self.speed.clamp(0.25, 4.0) } else { 1.0 };
        self.times = self.times.min(100_000);
        if !wanted(self.key) {
            self.key = 1;
        }
        self
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Book {
    cfg: Config,
    records: Vec<Arc<Record>>,
    #[serde(skip)]
    file: PathBuf,
}

impl Book {
    fn load(file: PathBuf) -> Out<Self> {
        if !file.is_file() {
            return Ok(Self { file, ..Default::default() });
        }
        let bad = |e: String| files::err("Не удалось прочитать записи", &file, e);
        let mut b: Self = serde_json::from_slice(&std::fs::read(&file).map_err(|e| bad(e.to_string()))?).map_err(|e| bad(e.to_string()))?;
        b.cfg = b.cfg.sane();
        b.file = file;
        Ok(b)
    }

    fn save(&self) -> Out<()> {
        if let Some(d) = self.file.parent() {
            std::fs::create_dir_all(d).map_err(|e| files::err("Не удалось создать папку", d, e))?;
        }
        files::atomic_write(&self.file, &serde_json::to_vec(self).map_err(|e| e.to_string())?)
    }

    fn add(&mut self, ms: u32, steps: Vec<(u32, Act)>) -> Out<()> {
        let n = self.records.iter().map(|r| r.n).max().unwrap_or(0) + 1;
        self.records.push(Arc::new(Record { n, name: String::new(), ms, steps }));
        self.cfg.pick = n;
        self.save()
    }

    fn picked(&self) -> Option<Arc<Record>> {
        self.records.iter().find(|r| r.n == self.cfg.pick).or(self.records.last()).cloned()
    }
}

// ── Окно игры ──

/// Чьё окно считаем игрой.
struct Whose {
    roots: Vec<PathBuf>,
    /// Игра на Twine идёт в нашем же процессе, её окно узнаём по названию.
    title: Option<String>,
}

/// Лежит ли программа в папке игры. Регистр букв в путях Windows не важен.
fn inside(exe: &Path, root: &Path) -> bool {
    let low = |p: &Path| PathBuf::from(p.to_string_lossy().trim_start_matches(r"\\?\").to_lowercase());
    low(exe).starts_with(low(root))
}

impl Whose {
    fn new(g: &Open) -> Self {
        let root = &g.game.root;
        // Windows может назвать игру и по короткому пути, с которого мы её запустили
        let roots = [Some(root.clone()), root.canonicalize().ok(), launch::alias_path(root)].into_iter().flatten().collect();
        Self { roots, title: (g.game.engine == Engine::Twine).then(|| g.game.name.clone()) }
    }

    fn owns(&self, h: HWND) -> bool {
        let mut pid = 0;
        // SAFETY: буферы живут дольше вызовов, их длина передана
        unsafe {
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid == std::process::id() {
                let mut b = [0u16; 512];
                let n = GetWindowTextW(h, &mut b).max(0) as usize;
                return self.title.as_deref().is_some_and(|t| t == String::from_utf16_lossy(&b[..n]));
            }
            let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
            let (mut b, mut n) = ([0u16; 1024], 1024);
            let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
            let _ = CloseHandle(p);
            ok && self.title.is_none() && self.roots.iter().any(|r| inside(Path::new(&String::from_utf16_lossy(&b[..n as usize])), r))
        }
    }
}

/// Самое большое видимое окно игры.
fn find(whose: &Whose) -> Option<HWND> {
    unsafe extern "system" fn note(h: HWND, arg: LPARAM) -> BOOL {
        let list = &mut *(arg.0 as *mut Vec<HWND>);
        if IsWindowVisible(h).as_bool() {
            list.push(h);
        }
        true.into()
    }
    let mut list: Vec<HWND> = vec![];
    // SAFETY: список живёт, пока идёт перебор, а перебор кончается до выхода отсюда
    let _ = unsafe { EnumWindows(Some(note), LPARAM(&mut list as *mut _ as isize)) };
    list.retain(|h| whose.owns(*h));
    // Свёрнутое окно размеров не имеет, но оно лучше, чем ничего
    list.into_iter().max_by_key(|h| field(*h).map_or(0, |f| f[2] as i64 * f[3] as i64))
}

/// Вывести игру вперёд. Windows разрешает это, пока впереди наша программа, а кнопку нажали в ней.
fn go(whose: &Whose) -> Out<()> {
    let h = find(whose).ok_or("Окно игры не найдено. Запустите игру и попробуйте снова.")?;
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let _ = SetForegroundWindow(h);
    }
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(1) {
        if whose.owns(unsafe { GetForegroundWindow() }) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err("Не получилось перейти в игру. Щёлкните по её окну и нажмите там клавишу.".into())
}

/// Поле игры на экране: x, y, ширина, высота.
fn field(h: HWND) -> Option<[i32; 4]> {
    let (mut r, mut p) = (RECT::default(), POINT::default());
    let ok = unsafe { GetClientRect(h, &mut r).is_ok() && ClientToScreen(h, &mut p).as_bool() };
    (ok && r.right > 1 && r.bottom > 1).then_some([p.x, p.y, r.right, r.bottom])
}

/// Где указатель в поле игры. Пусто, если он снаружи или игру там закрыло другое окно.
fn pointer(h: HWND) -> Option<(f32, f32)> {
    let mut p = POINT::default();
    let f = field(h)?;
    // SAFETY: обычные вопросы о положении указателя и окна под ним
    let over = unsafe { GetCursorPos(&mut p).is_ok() && GetAncestor(WindowFromPoint(p), GA_ROOT) == GetAncestor(h, GA_ROOT) };
    let (x, y) = (p.x - f[0], p.y - f[1]);
    (over && x >= 0 && y >= 0 && x < f[2] && y < f[3]).then(|| (x as f32 / f[2] as f32, y as f32 / f[3] as f32))
}

fn pressed() -> Keys {
    std::array::from_fn(|k| k > 0 && k < 255 && unsafe { GetAsyncKeyState(k as i32) } < 0)
}

fn input(k: u8, down: bool) -> INPUT {
    if mouse(k) {
        let (on, off, data) = match k {
            1 => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
            2 => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
            4 => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
            _ => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, k as u32 - 4),
        };
        let mi = MOUSEINPUT { dwFlags: if down { on } else { off }, mouseData: data, ..Default::default() };
        return INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } };
    }
    // Стрелки и соседние клавиши отличаются от цифрового блока только этой пометкой
    let far = matches!(k, 0x21..=0x28 | 0x2D | 0x2E | 0x6F | 0xA3);
    let mut flags = if far { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
    if !down {
        flags |= KEYEVENTF_KEYUP;
    }
    // Часть игр читает не код клавиши, а её место на клавиатуре
    let scan = unsafe { MapVirtualKeyW(k as u32, MAPVK_VK_TO_VSC) } as u16;
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(k as u16), wScan: scan, dwFlags: flags, ..Default::default() } } }
}

// ── Работа ──

enum Mode {
    Idle,
    Click(Clicker),
    Record(Recorder),
    Play(Player),
}

#[derive(Debug, Clone, Default, Serialize)]
struct Now {
    mode: &'static str,
    ms: u32,
    round: u32,
    error: Option<String>,
}

struct Worker {
    book: Arc<Mutex<Book>>,
    now: Arc<Mutex<Now>>,
    mode: Mode,
    start: Instant,
    /// Что нажали мы сами: на остановке всё это надо отпустить.
    held: Keys,
}

impl Worker {
    fn new(book: Arc<Mutex<Book>>, now: Arc<Mutex<Now>>) -> Self {
        Self { book, now, mode: Mode::Idle, start: Instant::now(), held: [false; 256] }
    }

    fn ms(&self) -> u32 {
        self.start.elapsed().as_millis() as u32
    }

    fn act(&mut self, h: HWND, a: Act) {
        match a {
            Act::Move(x, y) => {
                if let Some(f) = field(h) {
                    let at = |v: f32, from: i32, len: i32| from + ((v * len as f32).round() as i32).clamp(0, len - 1);
                    let _ = unsafe { SetCursorPos(at(x, f[0], f[2]), at(y, f[1], f[3])) };
                }
            }
            Act::Key(k, down) => {
                // Щелчок мимо игры попал бы в чужое окно
                if down && mouse(k) && pointer(h).is_none() || !down && !self.held[k as usize] {
                    return;
                }
                self.held[k as usize] = down;
                unsafe { SendInput(&[input(k, down)], size_of::<INPUT>() as i32) };
            }
        }
    }

    fn stop(&mut self) {
        let ms = self.ms();
        for k in (1..=255u8).filter(|k| self.held[*k as usize]) {
            unsafe { SendInput(&[input(k, false)], size_of::<INPUT>() as i32) };
        }
        self.held = [false; 256];
        if let Mode::Record(r) = std::mem::replace(&mut self.mode, Mode::Idle) {
            let steps = r.end(ms);
            if !steps.is_empty() {
                if let Err(e) = self.book.lock().unwrap().add(ms, steps) {
                    self.now.lock().unwrap().error = Some(e);
                }
            }
        }
    }

    /// Нажата клавиша управления. Повторное нажатие той же останавливает.
    fn press(&mut self, key: i32) {
        let same = matches!((&self.mode, key), (Mode::Click(_), CLICK) | (Mode::Record(_), RECORD) | (Mode::Play(_), PLAY));
        self.now.lock().unwrap().error = None;
        self.stop();
        if !same {
            let next = match key {
                CLICK => Mode::Click(Clicker { next: 0, down: None }),
                RECORD => Mode::Record(Recorder::new(&pressed())),
                _ => {
                    let b = self.book.lock().unwrap();
                    match b.picked() {
                        Some(rec) => Mode::Play(Player { rec, speed: b.cfg.speed, times: b.cfg.times, from: 0, next: 0, round: 0 }),
                        None => {
                            self.now.lock().unwrap().error = Some("Записей ещё нет. Сначала нажмите в игре F7.".into());
                            Mode::Idle
                        }
                    }
                }
            };
            self.mode = next;
        }
        self.start = Instant::now();
        self.tell();
    }

    fn step(&mut self, h: HWND) {
        let ms = self.ms();
        let mut over = false;
        let acts = match &mut self.mode {
            Mode::Idle => return,
            Mode::Click(c) => {
                let (key, every) = { let b = self.book.lock().unwrap(); (b.cfg.key, b.cfg.every) };
                c.tick(ms, key, every).into_iter().collect()
            }
            Mode::Record(r) => {
                r.tick(ms, pointer(h), &pressed());
                over = ms >= LONGEST;
                vec![]
            }
            Mode::Play(p) => p.due(ms).unwrap_or_else(|| { over = true; vec![] }),
        };
        acts.into_iter().for_each(|a| self.act(h, a));
        if over {
            self.stop();
        }
        self.tell();
    }

    fn tell(&self) {
        let mut n = self.now.lock().unwrap();
        n.ms = self.ms();
        (n.mode, n.round) = match &self.mode {
            Mode::Idle => ("", 0),
            Mode::Click(_) => ("click", 0),
            Mode::Record(_) => ("record", 0),
            Mode::Play(p) => ("play", p.round + 1),
        };
    }

    fn sound(&self) {
        sound(self.on());
    }

    fn on(&self) -> bool {
        !matches!(self.mode, Mode::Idle)
    }
}

/// Короткий мягкий тон. Системный гудок звучит в полную силу и бьёт по ушам,
/// поэтому звук свой: двадцатая часть громкости, с плавным началом и концом.
fn tone(freq: f32) -> Vec<u8> {
    const RATE: u32 = 22050;
    const N: u32 = RATE * 60 / 1000;
    let mut v = b"RIFF".to_vec();
    v.extend((36 + N * 2).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16u32.to_le_bytes());
    [1u16, 1].iter().for_each(|x| v.extend(x.to_le_bytes()));
    [RATE, RATE * 2].iter().for_each(|x| v.extend(x.to_le_bytes()));
    [2u16, 16].iter().for_each(|x| v.extend(x.to_le_bytes()));
    v.extend(b"data");
    v.extend((N * 2).to_le_bytes());
    for i in 0..N {
        let t = i as f32 / N as f32;
        let a = (std::f32::consts::PI * t).sin() * (std::f32::consts::TAU * freq * i as f32 / RATE as f32).sin();
        v.extend(((a * 0.05 * 32767.0) as i16).to_le_bytes());
    }
    v
}

/// В игре нашего окна не видно, поэтому начало и конец слышно: выше, ниже.
fn sound(on: bool) {
    static TONES: OnceLock<[Vec<u8>; 2]> = OnceLock::new();
    const ASYNC_MEMORY_NODEFAULT: u32 = 1 | 4 | 2;
    let t = &TONES.get_or_init(|| [tone(330.0), tone(520.0)])[on as usize];
    // SAFETY: звук играет сам по себе, а его данные живут до конца программы
    unsafe { PlaySoundW(t.as_ptr(), std::ptr::null(), ASYNC_MEMORY_NODEFAULT) };
}

/// Клавиши заняты, только пока впереди игра: остальным программам они не мешают.
fn work(whose: &Whose, mut w: Worker, wish: &AtomicI32, stop: &AtomicBool) {
    let free = || KEYS.iter().for_each(|k| drop(unsafe { UnregisterHotKey(None, *k) }));
    let (mut seen, mut front, mut taken) = (HWND::default(), false, [false; 3]);
    while !stop.load(Relaxed) {
        let h = unsafe { GetForegroundWindow() };
        // Пока Windows переключает окна, переднего нет вовсе: ждём, чем кончится
        if h != seen && !h.is_invalid() {
            seen = h;
            front = whose.owns(h);
            if !front && w.on() {
                w.stop();
                w.tell();
                w.sound();
            }
        }
        let want = if front { w.book.lock().unwrap().cfg.keys() } else { [false; 3] };
        if want != taken {
            taken = want;
            free();
            if front {
                let busy: Vec<_> = KEYS.iter().zip(want).filter(|(k, on)| *on && unsafe { RegisterHotKey(None, **k, MOD_NOREPEAT, **k as u32) }.is_err()).map(|(k, _)| format!("F{}", k - 0x6F)).collect();
                w.now.lock().unwrap().error = (!busy.is_empty()).then(|| format!("Клавиши заняты другой программой: {}. Кнопки на этой вкладке работают и без них.", busy.join(", ")));
            }
        }
        let was = w.on();
        let mut m = MSG::default();
        while unsafe { PeekMessageW(&mut m, None, WM_HOTKEY, WM_HOTKEY, PM_REMOVE) }.as_bool() {
            if front {
                w.press(m.wParam.0 as i32);
                w.sound();
            }
        }
        let key = if front { wish.swap(0, Relaxed) } else { 0 };
        if key != 0 {
            // Кнопка начинает заново, а не останавливает. Мышь ещё едет от неё в игру, поэтому щёлкаем не сразу
            w.stop();
            w.press(key);
            if let Mode::Click(c) = &mut w.mode {
                c.next = 1500;
            }
            w.sound();
        }
        // Зависшей игре новые нажатия только мешают
        if w.on() && unsafe { IsHungAppWindow(seen) }.as_bool() {
            w.stop();
            w.tell();
            w.now.lock().unwrap().error = Some("Игра перестала отвечать, поэтому нажатия остановлены.".into());
        }
        if front {
            w.step(seen);
        }
        if was && !w.on() && front && !matches!(m.message, WM_HOTKEY) {
            w.sound();
        }
        std::thread::sleep(Duration::from_millis(if w.on() { 8 } else { 30 }));
    }
    free();
    w.stop();
}

struct Job {
    id: String,
    whose: Arc<Whose>,
    wish: Arc<AtomicI32>,
    now: Arc<Mutex<Now>>,
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

#[derive(Default)]
pub struct Tools {
    books: Mutex<HashMap<String, Arc<Mutex<Book>>>>,
    job: Mutex<Option<Job>>,
}

impl Tools {
    fn book(&self, app: &App, g: &Open, id: &str) -> Out<Arc<Mutex<Book>>> {
        let mut all = self.books.lock().unwrap();
        if let Some(b) = all.get(id) {
            return Ok(b.clone());
        }
        let b = Arc::new(Mutex::new(Book::load(app.local().join("tools").join(format!("{}.json", g.label())))?));
        all.insert(id.into(), b.clone());
        Ok(b)
    }

    /// Ждём, пока всё нажатое отпустят: иначе после закрытия программы клавиша осталась бы нажатой.
    pub fn stop(&self) {
        let job = self.job.lock().unwrap().take();
        if let Some(j) = job {
            j.stop.store(true, Relaxed);
            let _ = j.thread.join();
        }
    }
}

type A<'a> = State<'a, Arc<App>>;

#[tauri::command(async)]
pub fn tools(app: A, tools: State<Tools>, id: String) -> Out<Value> {
    let book = tools.book(&app, &*app.open(&id)?, &id)?;
    let now = tools.job.lock().unwrap().as_ref().filter(|j| j.id == id).map(|j| j.now.lock().unwrap().clone());
    let b = book.lock().unwrap();
    let list: Vec<_> = b.records.iter().map(|r| json!({"n": r.n, "name": r.name, "ms": r.ms, "steps": r.steps.len()})).collect();
    Ok(json!({"now": now.unwrap_or_default(), "cfg": b.cfg, "pick": b.picked().map(|r| r.n), "records": list}))
}

/// Следить за окном этой игры. Программа ведёт одну игру: ту, что открыли последней.
#[tauri::command(async)]
pub fn tools_on(app: A, tools: State<Tools>, id: String) -> Out<()> {
    if tools.job.lock().unwrap().as_ref().is_some_and(|j| j.id == id) {
        return Ok(());
    }
    let g = app.open(&id)?;
    let book = tools.book(&app, &g, &id)?;
    tools.stop();
    let (now, stop, wish, whose) = (Arc::new(Mutex::new(Now::default())), Arc::new(AtomicBool::new(false)), Arc::new(AtomicI32::new(0)), Arc::new(Whose::new(&g)));
    let (who, w, ask, s) = (whose.clone(), Worker::new(book, now.clone()), wish.clone(), stop.clone());
    let thread = std::thread::spawn(move || work(&who, w, &ask, &s));
    // Пока готовились, могли открыть ещё одну игру: её слежку тоже закрываем
    let old = tools.job.lock().unwrap().replace(Job { id, whose, wish, now, stop, thread });
    if let Some(j) = old {
        j.stop.store(true, Relaxed);
        let _ = j.thread.join();
    }
    Ok(())
}

/// Кнопка на вкладке: перейти в игру и начать там.
#[tauri::command(async)]
pub fn tools_go(app: A, tools: State<Tools>, id: String, what: String, n: Option<u32>) -> Out<()> {
    tools_on(app.clone(), tools.clone(), id.clone())?;
    if let Some(n) = n {
        let book = tools.book(&app, &*app.open(&id)?, &id)?;
        let mut b = book.lock().unwrap();
        b.cfg.pick = n;
        b.save()?;
    }
    let key = match what.as_str() { "click" => CLICK, "record" => RECORD, _ => PLAY };
    let (whose, wish) = tools.job.lock().unwrap().as_ref().map(|j| (j.whose.clone(), j.wish.clone())).ok_or("Программа закрывается.")?;
    go(&whose)?;
    wish.store(key, Relaxed);
    Ok(())
}

#[tauri::command(async)]
pub fn tools_set(app: A, tools: State<Tools>, id: String, cfg: Config) -> Out<()> {
    let book = tools.book(&app, &*app.open(&id)?, &id)?;
    let mut b = book.lock().unwrap();
    b.cfg = cfg.sane();
    b.save()
}

/// Новое имя записи. Без имени запись удаляется.
#[tauri::command(async)]
pub fn tools_record(app: A, tools: State<Tools>, id: String, n: u32, name: Option<String>) -> Out<()> {
    let book = tools.book(&app, &*app.open(&id)?, &id)?;
    let mut b = book.lock().unwrap();
    match name {
        Some(name) => {
            if let Some(r) = b.records.iter_mut().find(|r| r.n == n) {
                Arc::make_mut(r).name = name.trim().chars().take(60).collect();
            }
        }
        None => b.records.retain(|r| r.n != n),
    }
    b.save()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(list: &[u8]) -> Keys {
        std::array::from_fn(|k| list.contains(&(k as u8)))
    }

    #[test]
    fn recording_keeps_clicks_and_keys() {
        // Enter зажат ещё до записи, F7 её начала, Alt переключает окна: ничего из этого не пишем
        let mut r = Recorder::new(&keys(&[13]));
        r.tick(0, Some((0.5, 0.5)), &keys(&[13, 0x76]));
        r.tick(4, Some((0.51, 0.5)), &keys(&[13]));
        r.tick(8, Some((0.6, 0.5)), &keys(&[1, 0x12, 0xA4]));
        r.tick(60, Some((0.6, 0.5)), &keys(&[13]));
        // Щелчок по рамке окна не нужен, а клавиша нужна
        r.tick(90, None, &keys(&[1, 13, 0x25]));
        use Act::*;
        assert_eq!(r.end(120), [
            (0, Move(0.5, 0.5)), (8, Move(0.6, 0.5)), (8, Key(1, true)), (60, Key(1, false)),
            (60, Key(13, true)), (90, Key(0x25, true)), (120, Key(13, false)), (120, Key(0x25, false)),
        ]);
    }

    #[test]
    fn playing_repeats_and_ends() {
        use Act::*;
        let rec = Arc::new(Record { n: 1, name: String::new(), ms: 100, steps: vec![(0, Move(0.1, 0.1)), (40, Key(1, true)), (80, Key(1, false))] });
        let play = |speed, times| Player { rec: rec.clone(), speed, times, from: 0, next: 0, round: 0 };
        let mut p = play(1.0, 2);
        assert_eq!(p.due(0).unwrap(), [Move(0.1, 0.1)]);
        assert_eq!(p.due(39).unwrap(), []);
        assert_eq!(p.due(90).unwrap(), [Key(1, true), Key(1, false)]);
        assert_eq!((p.due(100).unwrap(), p.round), (vec![], 1), "пауза в конце записи тоже её часть");
        assert_eq!(p.due(145).unwrap().len(), 2);
        assert_eq!(p.due(200).unwrap().len(), 1);
        assert!(p.due(201).is_none());
        // Вдвое быстрее и без конца
        let mut p = play(2.0, 0);
        assert_eq!(p.due(20).unwrap().len(), 2);
        (1..50).for_each(|i| assert!(p.due(20 + i * 50).is_some()));
        assert!(p.round > 40);
    }

    #[test]
    fn clicker_holds_and_releases() {
        let mut c = Clicker { next: 0, down: None };
        let v: Vec<_> = (0..=210).filter_map(|ms| c.tick(ms, 1, 100).map(|a| (ms, a))).collect();
        assert_eq!(v, [(0, Act::Key(1, true)), (40, Act::Key(1, false)), (100, Act::Key(1, true)), (140, Act::Key(1, false)), (200, Act::Key(1, true))]);
    }

    /// Игра смотрит на кнопку раз в кадр: сколько нажатий за секунду она заметит.
    fn noticed(every: u32, fps: f32, shift: f32) -> usize {
        let (mut c, mut down, mut was, mut n) = (Clicker { next: 0, down: None }, false, false, 0);
        let (every, mut frame) = (Config { every, ..Default::default() }.sane().every, shift);
        for ms in (0..1000).step_by(8) {
            while frame < ms as f32 {
                n += (down && !was) as usize;
                was = down;
                frame += 1000.0 / fps;
            }
            if let Some(Act::Key(_, d)) = c.tick(ms, 1, every) {
                down = d;
            }
        }
        n
    }

    #[test]
    fn the_game_notices_every_press() {
        for fps in [60.0, 40.0, 30.0] {
            let least = |every| (0..34).map(|k| noticed(every, fps, k as f32)).min().unwrap();
            let v = [1000, 500, 200, 100, 50, 20, 2, 1].map(least);
            // Настройка быстрее не должна оказаться в игре медленнее
            assert!(v.windows(2).all(|w| w[0] <= w[1]), "кадров {fps}: {v:?}");
        }
    }

    #[test]
    fn book_survives_restart() {
        let dir = std::env::temp_dir().join(format!("ob-tools-{}", std::process::id()));
        let file = dir.join("a").join("g.json");
        let mut b = Book::load(file.clone()).unwrap();
        assert!(b.picked().is_none());
        b.add(50, vec![(0, Act::Key(1, true)), (9, Act::Move(0.25, 1.0))]).unwrap();
        b.add(70, vec![]).unwrap();
        b.cfg.every = 1;
        b.save().unwrap();
        let mut b = Book::load(file.clone()).unwrap();
        assert_eq!((b.records.len(), b.picked().unwrap().n, b.cfg.every), (2, 2, 50));
        assert_eq!(b.records[0].steps[1], (9, Act::Move(0.25, 1.0)));
        // Выбранную удалили: берём последнюю из оставшихся
        b.records.pop();
        assert_eq!(b.picked().unwrap().n, 1);
        // Испорченный файл не затираем молча
        std::fs::write(&file, "{").unwrap();
        assert!(Book::load(file).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn each_tool_owns_its_keys() {
        // Настройки прежней версии, где боксов ещё не было: оба инструмента включены
        let c: Config = serde_json::from_str(r#"{"every":100,"keys":true,"sound":false}"#).unwrap();
        assert_eq!((c.every, c.keys()), (100, [true; 3]));
        assert_eq!(Config { click: false, ..c.clone() }.keys(), [false, true, true]);
        assert_eq!(Config { record: false, ..c }.keys(), [true, false, false]);
    }

    #[test]
    fn sound_is_quiet() {
        let v = tone(520.0);
        assert_eq!((v.len(), &v[..4], &v[36..40]), (44 + 1323 * 2, &b"RIFF"[..], &b"data"[..]));
        let loud = v[44..].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs()).max().unwrap();
        assert!((800..1700).contains(&loud), "{loud}");
    }

    #[test]
    fn only_the_game_folder() {
        let root = Path::new(r"D:\Games\Rain");
        assert!(inside(Path::new(r"d:\games\rain\bin\Game.exe"), root) && inside(Path::new(r"D:\Games\Rain\g.exe"), Path::new(r"\\?\D:\Games\Rain")));
        assert!(!inside(Path::new(r"D:\Games\Rain 2\g.exe"), root) && !inside(Path::new(r"C:\Windows\explorer.exe"), root));
    }

    /// Настоящие нажатия в своём окошке: мышь и клавиатура на несколько секунд заняты.
    /// cargo test -p octopusbridge own_window -- --ignored --nocapture
    #[test]
    #[ignore]
    fn own_window() {
        use std::sync::atomic::AtomicUsize;
        use windows::core::w;
        static SEEN: [AtomicUsize; 5] = [const { AtomicUsize::new(0) }; 5];
        let seen = || SEEN.each_ref().map(|c| c.load(Relaxed));
        let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let style = WS_POPUP | WS_VISIBLE | WINDOW_STYLE(ES_MULTILINE as u32);
            let h = CreateWindowExW(WS_EX_TOPMOST, w!("EDIT"), w!("OB tools test"), style, 200, 200, 400, 300, None, None, None, None).unwrap();
            // Чужое окно рядом: щелчки в него не попадают, а щелчок человека уводит из игры
            let other = CreateWindowExW(WS_EX_TOPMOST, w!("EDIT"), w!("OB other"), style, 620, 200, 200, 300, None, None, None, None).unwrap();
            tx.send([h.0 as isize, other.0 as isize]).unwrap();
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                match m.message {
                    WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if m.hwnd == h => drop(SEEN[0].fetch_add(1, Relaxed)),
                    WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => drop(SEEN[3].fetch_add(1, Relaxed)),
                    WM_KEYDOWN if m.wParam.0 == 0x25 => drop(SEEN[1].fetch_add(1, Relaxed)),
                    WM_KEYDOWN if m.wParam.0 == CLICK as usize => drop(SEEN[4].fetch_add(1, Relaxed)),
                    WM_MOUSEMOVE => drop(SEEN[2].fetch_add(1, Relaxed)),
                    _ => {}
                }
                DispatchMessageW(&m);
            }
        });
        let [h, other] = rx.recv().unwrap().map(|h| HWND(h as *mut _));
        let mut was = POINT::default();
        let send = |k: u8, down: bool| unsafe { SendInput(&[input(k, down)], size_of::<INPUT>() as i32) };
        let tap = |k: u8| { send(k, true); std::thread::sleep(Duration::from_millis(50)); send(k, false); };
        unsafe { let _ = GetCursorPos(&mut was); let _ = SetCursorPos(300, 300); }
        wait(200);
        tap(1);
        wait(200);
        let front = unsafe { GetForegroundWindow() } == h;
        assert!(front, "окошко не вышло вперёд");
        let book = Arc::new(Mutex::new(Book { file: std::env::temp_dir().join(format!("ob-own-{}.json", std::process::id())), ..Default::default() }));
        let (now, stop) = (Arc::new(Mutex::new(Now::default())), Arc::new(AtomicBool::new(false)));
        let wish = Arc::new(AtomicI32::new(0));
        let (w, s, ask) = (Worker::new(book.clone(), now.clone()), stop.clone(), wish.clone());
        let t = std::thread::spawn(move || work(&Whose { roots: vec![], title: Some("OB tools test".into()) }, w, &ask, &s));
        wait(200);
        // Автокликер: секунда щелчков раз в 100 мс
        book.lock().unwrap().cfg.every = 100;
        let a = seen();
        tap(CLICK as u8);
        wait(1000);
        tap(CLICK as u8);
        wait(200);
        let b = seen();
        println!("щелчков {}, ошибка {:?}", b[0] - a[0], now.lock().unwrap().error);
        // Запись: путь, щелчок, стрелка
        tap(RECORD as u8);
        wait(150);
        for x in 0..20 { unsafe { let _ = SetCursorPos(300 + x * 8, 320); } wait(16); }
        tap(1);
        tap(0x25);
        wait(100);
        tap(RECORD as u8);
        wait(200);
        let rec = book.lock().unwrap().picked().expect("запись не сохранилась");
        println!("шагов {}, мс {}, клавиши {:?}", rec.steps.len(), rec.ms, rec.steps.iter().filter(|s| matches!(s.1, Act::Key(..))).collect::<Vec<_>>());
        // Повтор дважды: из другого места указатель придёт туда же
        book.lock().unwrap().cfg.times = 2;
        unsafe { let _ = SetCursorPos(500, 400); }
        wait(100);
        let c = seen();
        tap(PLAY as u8);
        wait(rec.ms as u64 * 2 + 500);
        let d = seen();
        let mut p = POINT::default();
        unsafe { let _ = GetCursorPos(&mut p); }
        println!("повтор: щелчков {}, стрелок {}, движений {}, указатель {} {}", d[0] - c[0], d[1] - c[1], d[2] - c[2], p.x, p.y);
        // Указатель над чужим окном: туда не щёлкаем. Человек ушёл в него сам: останавливаемся
        tap(CLICK as u8);
        wait(150);
        unsafe { let _ = SetCursorPos(700, 320); }
        wait(400);
        let (ran, stray) = (now.lock().unwrap().mode, seen()[3]);
        tap(1);
        wait(300);
        let (away, after) = (unsafe { GetForegroundWindow() } == other, now.lock().unwrap().mode);
        // Кнопка на вкладке: игра сама выходит вперёд и начинается щёлканье
        let k = seen();
        go(&Whose { roots: vec![], title: Some("OB tools test".into()) }).unwrap();
        wish.store(CLICK, Relaxed);
        unsafe { let _ = SetCursorPos(300, 300); }
        wait(1000);
        let early = seen()[0] - k[0];
        wait(1000);
        let button = seen()[0] - k[0];
        println!("кнопкой: сразу {early}, потом {button}");
        assert!(early == 0 && (3..=7).contains(&button));
        // Автокликер выключен: F6 достаётся игре, а F7 по-прежнему наша
        tap(CLICK as u8);
        wait(100);
        let hidden = seen()[4];
        book.lock().unwrap().cfg.click = false;
        wait(150);
        tap(CLICK as u8);
        wait(150);
        let (off, passed) = (now.lock().unwrap().mode, seen()[4]);
        tap(RECORD as u8);
        wait(150);
        let other_tool = now.lock().unwrap().mode;
        tap(RECORD as u8);
        wait(100);
        println!("F6 до выключения {hidden}, после {passed}, режим «{off}», F7 «{other_tool}»");
        assert!(hidden == 0 && passed == 1 && off.is_empty() && other_tool == "record");
        stop.store(true, Relaxed);
        t.join().unwrap();
        let stuck = pressed().iter().filter(|k| **k).count();
        unsafe { let _ = SetCursorPos(was.x, was.y); let _ = PostMessageW(Some(h), WM_CLOSE, Default::default(), Default::default()); let _ = PostMessageW(Some(other), WM_CLOSE, Default::default(), Default::default()); }
        let _ = std::fs::remove_file(&book.lock().unwrap().file);
        println!("мимо {stray}, ушли {away}, было «{ran}», стало «{after}», зажато {stuck}");
        assert!((8..=11).contains(&(b[0] - a[0])));
        assert_eq!((d[0] - c[0], d[1] - c[1]), (2, 2));
        assert!((p.x - 452).abs() <= 1 && (p.y - 320).abs() <= 1 && d[2] - c[2] > 20);
        assert!(ran == "click" && stray == 0 && away && after.is_empty() && stuck == 0);
    }
}
