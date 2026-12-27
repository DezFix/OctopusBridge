//! Перевод с экрана: для игр, чей движок программа не знает. Снимаем окно игры,
//! читаем текст своей сетью и показываем перевод в своём прозрачном окне сверху.
//! В саму игру ничего не попадает, её файлы не меняются.

use crate::games::App;
use crate::ocr::Reader;
use base64::Engine;
use ob_core::ink::{self, Letters};
use ob_core::mask;
use ob_core::ocr::{Eye, Found, Pic};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

type Out<T> = Result<T, String>;
type Ptr = *mut c_void;

#[link(name = "user32")]
extern "system" {
    fn EnumWindows(f: unsafe extern "system" fn(Ptr, isize) -> i32, arg: isize) -> i32;
    fn IsWindow(h: Ptr) -> i32;
    fn IsWindowVisible(h: Ptr) -> i32;
    fn IsIconic(h: Ptr) -> i32;
    fn GetWindowTextW(h: Ptr, buf: *mut u16, max: i32) -> i32;
    fn GetWindowThreadProcessId(h: Ptr, pid: *mut u32) -> u32;
    fn GetClientRect(h: Ptr, r: *mut [i32; 4]) -> i32;
    fn ClientToScreen(h: Ptr, p: *mut [i32; 2]) -> i32;
    fn GetForegroundWindow() -> Ptr;
    fn GetAsyncKeyState(key: i32) -> i16;
    fn SetWindowDisplayAffinity(h: Ptr, mode: u32) -> i32;
    fn PrintWindow(h: Ptr, dc: Ptr, flags: u32) -> i32;
    fn GetDC(h: Ptr) -> Ptr;
    fn ReleaseDC(h: Ptr, dc: Ptr) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(dc: Ptr) -> Ptr;
    fn CreateCompatibleBitmap(dc: Ptr, w: i32, h: i32) -> Ptr;
    fn SelectObject(dc: Ptr, o: Ptr) -> Ptr;
    fn DeleteObject(o: Ptr) -> i32;
    fn DeleteDC(dc: Ptr) -> i32;
    fn BitBlt(to: Ptr, x: i32, y: i32, w: i32, h: i32, from: Ptr, fx: i32, fy: i32, op: u32) -> i32;
    fn GetDIBits(dc: Ptr, bmp: Ptr, from: u32, lines: u32, out: *mut u8, info: *mut u8, usage: u32) -> i32;
}
#[link(name = "dwmapi")]
extern "system" {
    fn DwmGetWindowAttribute(h: Ptr, what: u32, out: *mut u32, size: u32) -> i32;
}

const F8: i32 = 0x77;

// ── Окна ──

#[derive(Debug, Serialize)]
pub struct Window {
    id: isize,
    title: String,
}

unsafe extern "system" fn note(h: Ptr, arg: isize) -> i32 {
    let list = &mut *(arg as *mut Vec<Window>);
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    let mut cloaked = 0u32;
    // Приложения из магазина держат невидимые окна: Windows помечает их так
    DwmGetWindowAttribute(h, 14, &mut cloaked, 4);
    let mut r = [0; 4];
    GetClientRect(h, &mut r);
    if IsWindowVisible(h) == 0 || cloaked != 0 || pid == std::process::id() || r[2] < 200 && IsIconic(h) == 0 {
        return 1;
    }
    let mut b = [0u16; 200];
    let n = GetWindowTextW(h, b.as_mut_ptr(), 200);
    let title = String::from_utf16_lossy(&b[..n.max(0) as usize]).trim().to_string();
    if !title.is_empty() && title != "Program Manager" {
        list.push(Window { id: h as isize, title });
    }
    1
}

pub fn windows() -> Vec<Window> {
    let mut v: Vec<Window> = vec![];
    // SAFETY: список живёт, пока идёт перебор, а перебор кончается до выхода отсюда
    unsafe { EnumWindows(note, &mut v as *mut _ as isize) };
    v
}

/// Место окна на экране, без рамки: x, y, ширина, высота.
fn place(h: isize) -> Option<[i32; 4]> {
    let (mut r, mut p) = ([0; 4], [0; 2]);
    let ok = unsafe { GetClientRect(h as Ptr, &mut r) != 0 && ClientToScreen(h as Ptr, &mut p) != 0 };
    (ok && r[2] > 40 && r[3] > 40).then_some([p[0], p[1], r[2], r[3]])
}

// ── Снимок ──

pub struct Shot {
    w: usize,
    h: usize,
    /// Синий, зелёный, красный и лишний байт.
    px: Vec<u8>,
}

impl Shot {
    fn blank(&self) -> bool {
        self.px.chunks_exact(4).all(|p| p[..3] == self.px[..3])
    }

    fn at(&self, x: usize, y: usize) -> &[u8] {
        let i = (y.min(self.h - 1) * self.w + x.min(self.w - 1)) * 4;
        &self.px[i..i + 3]
    }

    /// Уменьшенный снимок: по нему видно, что картинка изменилась.
    fn sign(&self) -> Vec<u8> {
        const N: usize = 48;
        (0..N * N).map(|i| {
            let p = self.at((i % N * 2 + 1) * self.w / (N * 2), (i / N * 2 + 1) * self.h / (N * 2));
            ((p[0] as u32 + p[1] as u32 * 2 + p[2] as u32) / 4) as u8
        }).collect()
    }

    /// Чем закрыть оригинал и каким цветом писать. Закрываем только сами буквы, строку за строкой:
    /// картинка игры между ними остаётся на месте.
    fn patch(&self, b: &Block) -> Patch {
        let pic = Pic { w: self.w, h: self.h, px: &self.px, bgr: true };
        let all: Vec<Letters> = b.rows.iter().filter_map(|r| {
            let pad = (r[3] * 0.25).max(3.0);
            ink::letters(&pic, [r[0] - pad, r[1] - pad, r[0] + r[2] + pad, r[1] + r[3] + pad])
        }).collect();
        let ink = all.iter().max_by_key(|l| l.w).map_or([255; 3], |l| l.ink);
        // Перевод бывает длиннее оригинала, поэтому фон смотрим и чуть правее
        let (mut bad, mut n) = (0, 0);
        for l in &all {
            for y in (l.y..l.y + l.h).step_by(2) {
                for x in (l.x..(l.x + l.w * 5 / 4).min(self.w)).step_by(2) {
                    let p = if x < l.x + l.w { l.clean[(y - l.y) * l.w + x - l.x] } else { let p = self.at(x, y); [p[2], p[1], p[0]] };
                    n += 1;
                    bad += (lum(&p).abs_diff(lum(&ink)) < 80) as usize;
                }
            }
        }
        let (mut most, ink3) = (0, ink.map(i32::from));
        for l in &all {
            most = most.max((0..3).map(|c| (l.clean.iter().map(|p| p[c] as i32).sum::<i32>() / l.clean.len() as i32 - ink3[c]).abs()).max().unwrap_or(0));
        }
        Patch { faint: !all.is_empty() && most < 30, ink, halo: bad * 25 > n, erase: all.iter().map(Erase::new).collect() }
    }

    /// Отпечаток места надписи: по нему видно, что её там уже нет.
    fn print(&self, b: &Block) -> Vec<u8> {
        (0..24 * 6).map(|i| lum(self.at((b.x + b.w * ((i % 24) as f32 + 0.5) / 24.0) as usize, (b.y + b.h * ((i / 24) as f32 + 0.5) / 6.0) as usize)) as u8).collect()
    }
}

/// Экран сменился под надписью: ждать нового чтения нельзя, старый перевод висел бы на чужом месте.
fn gone(was: &[u8], now: &[u8]) -> bool {
    was.iter().zip(now).filter(|(a, b)| a.abs_diff(**b) > 40).count() * 2 > was.len()
}

fn lum(p: &[u8]) -> u32 {
    (p[0] as u32 + p[1] as u32 * 2 + p[2] as u32) / 4
}

/// Как закрыть одну надпись и чем писать поверх.
#[derive(Debug, Serialize)]
struct Patch {
    ink: [u8; 3],
    /// Без обводки буквы местами слились бы с фоном.
    halo: bool,
    erase: Vec<Erase>,
    /// Едва видна: это меню, которое игра затемнила под открытым окном. Яркий перевод поверх только мешал бы.
    #[serde(skip)]
    faint: bool,
}

/// Точки, которые закрывают старые буквы. Остальное место прозрачно, поэтому шлём только их.
#[derive(Debug, Serialize)]
struct Erase {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    /// По очереди: сколько точек пропустить и сколько закрасить.
    runs: Vec<usize>,
    /// Цвета закрашенных точек подряд, base64.
    px: String,
}

impl Erase {
    fn new(l: &Letters) -> Erase {
        let (mut runs, mut on) = (vec![0], false);
        for m in &l.mask {
            if *m != on {
                on = *m;
                runs.push(0);
            }
            *runs.last_mut().unwrap() += 1;
        }
        let px: Vec<u8> = l.clean.iter().zip(&l.mask).filter(|p| *p.1).flat_map(|p| *p.0).collect();
        Erase { x: l.x, y: l.y, w: l.w, h: l.h, runs, px: base64::engine::general_purpose::STANDARD.encode(px) }
    }
}

/// Кегль по высоте букв: «СОХРАНИТЬ» и «ещё» одного кегля разной высоты, у «ру» хвосты вниз.
fn em(text: &str, h: f32) -> f32 {
    if text.chars().any(|c| mask::is_cjk(c) || ('가'..='힣').contains(&c)) {
        return h / 0.9;
    }
    let tall = text.chars().any(|c| c.is_uppercase() || c.is_ascii_digit() || matches!(c, 'b' | 'd' | 'f' | 'h' | 'k' | 'l' | 't' | '|' | '/' | '(' | ')' | '[' | ']' | '!' | '?' | 'б' | 'й' | 'ё' | 'і' | 'ї' | 'à'..='ý'));
    let low = text.chars().any(|c| matches!(c, 'g' | 'j' | 'p' | 'q' | 'y' | ',' | ';' | '(' | ')' | '[' | ']' | '|' | 'р' | 'у' | 'ф' | 'ц' | 'щ' | 'д' | 'Ц' | 'Щ' | 'Д' | 'ç' | 'ş'));
    h / (if tall { 0.72 } else { 0.52 } + if low { 0.2 } else { 0.0 })
}

/// Перевод тот же, что и оригинал: имя, марка или каша из букв. Рисовать поверх нечего.
fn same(a: &str, b: &str) -> bool {
    let bare = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    bare(a) == bare(b)
}

/// Снять окно. Игру, которая рисует мимо Windows, снимаем прямо с экрана.
fn shoot(h: isize, [x, y, w, hh]: [i32; 4], from_screen: bool) -> Option<Shot> {
    // SAFETY: всё созданное здесь же и удаляется, буфер ровно под w на hh точек
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, hh);
        let old = SelectObject(dc, bmp);
        const COPY: u32 = 0x00cc_0020;
        // Только содержимое, вместе с тем, что рисует видеокарта
        const CLIENT_FULL: u32 = 3;
        let ok = if from_screen { BitBlt(dc, 0, 0, w, hh, screen, x, y, COPY) } else { PrintWindow(h as Ptr, dc, CLIENT_FULL) };
        SelectObject(dc, old);
        let mut px = vec![0u8; (w * hh * 4) as usize];
        let mut info = vec![];
        // Отрицательная высота: строки сверху вниз
        for n in [40, w, -hh, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
            info.extend(n.to_le_bytes());
        }
        let got = GetDIBits(dc, bmp, 0, hh as u32, px.as_mut_ptr(), info.as_mut_ptr(), 0);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        (ok != 0 && got == hh).then_some(Shot { w: w as usize, h: hh as usize, px })
    }
}

// ── Текст ──

#[derive(Debug, Clone, PartialEq)]
struct Block {
    text: String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    /// Высота одной строки.
    line: f32,
    /// Кегль оригинала.
    size: f32,
    /// Место каждой строки: слева, сверху, ширина, высота.
    rows: Vec<[f32; 4]>,
}

/// Между строками нужен пробел, но не в японском и китайском.
fn join(a: &mut String, b: &str) {
    if let (Some(x), Some(y)) = (a.chars().last(), b.chars().next()) {
        if !(mask::is_cjk(x) && mask::is_cjk(y)) {
            a.push(' ');
        }
    }
    a.push_str(b);
}

/// Строки одной реплики собираем вместе: переводить их по отдельности нельзя.
/// Пункты меню тоже стоят друг под другом, но они короткие.
fn blocks(lines: &[Found], wide: f32) -> Vec<Block> {
    let mut rows: Vec<Block> = lines.iter().map(|l| Block { text: l.text.clone(), x: l.x, y: l.y, w: l.w, h: l.h, line: l.h, size: em(&l.text, l.h), rows: vec![[l.x, l.y, l.w, l.h]] }).collect();
    rows.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut out: Vec<Block> = vec![];
    for r in rows {
        let near = out.iter_mut().rev().find(|p| {
            let gap = r.y - (p.y + p.h);
            let same = (r.line - p.line).abs() < p.line.max(r.line) * 0.45;
            let last = p.text.rsplit('\n').next().unwrap_or("");
            let long = p.w > wide * 0.35 || last.split_whitespace().count() > 5;
            same && long && gap < p.line * 0.9 && gap > -p.line * 0.5 && (r.x - p.x).abs() < p.line * 2.0
        });
        match near {
            Some(p) => {
                let right = (p.x + p.w).max(r.x + r.w);
                p.x = p.x.min(r.x);
                p.w = right - p.x;
                p.h = r.y + r.h - p.y;
                p.size = (p.size * p.rows.len() as f32 + r.size) / (p.rows.len() + 1) as f32;
                p.rows.extend(r.rows);
                p.text.push('\n');
                p.text += &r.text;
            }
            None => out.push(r),
        }
    }
    for b in &mut out {
        let mut t = String::new();
        b.text.split('\n').for_each(|l| join(&mut t, l));
        b.text = t;
    }
    // Пункты одного меню измерены с ошибкой в точку-другую: пишем их одним кеглем
    let sizes: Vec<f32> = out.iter().map(|b| b.size).collect();
    for b in &mut out {
        let mut near: Vec<f32> = sizes.iter().copied().filter(|s| (s / b.size - 1.0).abs() < 0.15).collect();
        near.sort_by(f32::total_cmp);
        b.size = near[near.len() / 2];
    }
    out
}

/// Та же надпись, прочитанная чуть иначе: на живом фоне одна буква может мигать.
fn alike(a: &str, b: &str) -> bool {
    let digits = |s: &str| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>();
    if a == b {
        return true;
    }
    // Другое число это уже другая надпись: счёт денег или здоровья
    if digits(a) != digits(b) {
        return false;
    }
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let long = a.len().max(b.len());
    if a.len().abs_diff(b.len()) * 7 > long || long > 400 {
        return false;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut left = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let next = (left + (x != y) as usize).min(row[j] + 1).min(row[j + 1] + 1);
            left = std::mem::replace(&mut row[j + 1], next);
        }
    }
    row[b.len()] * 7 <= long
}

/// Надпись стоит на прежнем месте: берём прошлое прочтение, чтобы перевод не прыгал и не менялся.
fn steady(now: &mut [Block], was: &[Block]) {
    for b in now {
        let near = |p: &&Block, k: f32| [(p.x, b.x), (p.y, b.y), (p.w, b.w), (p.h, b.h)].iter().all(|(a, c)| (a - c).abs() < b.line * k);
        if let Some(p) = was.iter().find(|p| near(p, 1.0) && alike(&p.text, &b.text)) {
            if near(&p, 0.3) { *b = p.clone() } else { b.text.clone_from(&p.text) }
        }
    }
}

// ── Работа ──

#[derive(Debug, Clone, Default, Serialize)]
pub struct State {
    on: bool,
    title: String,
    /// Сколько надписей переведено сейчас на экране.
    lines: usize,
    shown: bool,
    error: Option<String>,
}

#[derive(Default)]
pub struct Screen {
    state: Arc<Mutex<State>>,
    stop: Mutex<Option<Arc<AtomicBool>>>,
}

impl Screen {
    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    pub fn stop(&self) {
        if let Some(s) = self.stop.lock().unwrap().take() {
            s.store(true, Relaxed);
        }
        self.state.lock().unwrap().on = false;
    }

    pub fn start(&self, h: &AppHandle, app: Arc<App>, reader: &Reader, id: isize, lang: String) -> Out<()> {
        self.stop();
        if unsafe { IsWindow(id as Ptr) } == 0 {
            return Err("Этого окна уже нет. Обновите список.".into());
        }
        let eye = reader.eye(&lang)?;
        let title = windows().into_iter().find(|w| w.id == id).map(|w| w.title).unwrap_or_default();
        let stop = Arc::new(AtomicBool::new(false));
        *self.stop.lock().unwrap() = Some(stop.clone());
        *self.state.lock().unwrap() = State { on: true, title, shown: true, ..Default::default() };
        let (h, state) = (h.clone(), self.state.clone());
        std::thread::spawn(move || {
            let r = watch(&h, &app, &eye, id, &lang, &stop, &state);
            // Пока закрывались, человек мог запустить перевод другого окна
            if !stop.swap(true, Relaxed) {
                let mut s = state.lock().unwrap();
                s.on = false;
                s.error = r.err();
            }
        });
        Ok(())
    }
}

/// Прозрачное окно поверх игры. Щелчки проходят сквозь него.
fn overlay(h: &AppHandle, stop: &AtomicBool) -> Out<WebviewWindow> {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let ready = Arc::new(AtomicBool::new(false));
    let seen = ready.clone();
    // Прошлое окно закрывается не сразу, поэтому имя каждый раз новое
    let w = WebviewWindowBuilder::new(h, format!("screen-{}", N.fetch_add(1, Relaxed)), WebviewUrl::App("overlay.html".into()))
        .title("OctopusBridge")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .resizable(false)
        .visible(false)
        .on_page_load(move |_, p| {
            if p.event() == PageLoadEvent::Finished {
                seen.store(true, Relaxed);
            }
        })
        .build()
        .map_err(|e| format!("Окно перевода не открылось: {e}"))?;
    let _ = w.set_ignore_cursor_events(true);
    let start = Instant::now();
    while !ready.load(Relaxed) && start.elapsed() < Duration::from_secs(10) && !stop.load(Relaxed) {
        std::thread::sleep(Duration::from_millis(30));
    }
    Ok(w)
}

fn watch(h: &AppHandle, app: &App, eye: &Eye, id: isize, lang: &str, stop: &AtomicBool, state: &Mutex<State>) -> Out<()> {
    let w = overlay(h, stop)?;
    let r = follow(&w, app, eye, id, lang, stop, state);
    let _ = w.destroy();
    r
}

fn follow(w: &WebviewWindow, app: &App, eye: &Eye, id: isize, lang: &str, stop: &AtomicBool, state: &Mutex<State>) -> Out<()> {
    let mut known: HashMap<String, String> = HashMap::new();
    let (mut at, mut visible, mut show, mut held) = ([0; 4], false, true, false);
    let (mut last, mut done): (Vec<u8>, Vec<u8>) = (vec![], vec![]);
    let (mut looked, mut read) = (Instant::now(), Instant::now());
    let (mut from_screen, mut sent) = (false, String::new());
    let target = app.settings().target;
    let mut was: Vec<Block> = vec![];
    // Что показано сейчас и как это место выглядело в игре
    let mut shown: Vec<(Vec<u8>, Block, Value)> = vec![];
    loop {
        std::thread::sleep(Duration::from_millis(40));
        if stop.load(Relaxed) {
            return Ok(());
        }
        if unsafe { IsWindow(id as Ptr) } == 0 {
            return Err("Окно игры закрыто.".into());
        }
        let key = unsafe { GetAsyncKeyState(F8) } < 0;
        if key && !held {
            show = !show;
            state.lock().unwrap().shown = show;
        }
        held = key;
        // Перевод виден только над самой игрой, а не над чужими окнами
        let front = unsafe { GetForegroundWindow() } as isize == id && unsafe { IsIconic(id as Ptr) } == 0;
        let now = place(id).filter(|_| front && show);
        if now.is_some() != visible {
            visible = now.is_some();
            let _ = if visible { w.show() } else { w.hide() };
        }
        let Some(r) = now else { continue };
        if r != at {
            at = r;
            let _ = w.set_position(PhysicalPosition::new(r[0], r[1]));
            let _ = w.set_size(PhysicalSize::new(r[2] as u32, r[3] as u32));
            done.clear();
        }
        if looked.elapsed() < Duration::from_millis(350) {
            continue;
        }
        looked = Instant::now();
        let mut shot = shoot(id, r, from_screen);
        if !from_screen && shot.as_ref().is_none_or(Shot::blank) {
            // Своё окно со снимка экрана убираем, иначе читали бы собственный перевод
            const HIDE_FROM_SHOTS: u32 = 0x11;
            from_screen = w.hwnd().is_ok_and(|h| unsafe { SetWindowDisplayAffinity(h.0 as Ptr, HIDE_FROM_SHOTS) } != 0);
            if from_screen {
                shot = shoot(id, r, true);
            }
        }
        let Some(shot) = shot else { continue };
        let n = shown.len();
        shown.retain(|(p, b, _)| !gone(p, &shot.print(b)));
        if shown.len() < n {
            draw(w, &shown, &mut sent, state);
            done.clear();
        }
        let sign = shot.sign();
        let far = |a: &[u8], b: &[u8]| a.len() != b.len() || a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 12).count() > 6;
        let still = !far(&sign, &last);
        last = sign;
        // Текст ещё печатается: ждём, но на вечно живом фоне дольше двух секунд не стоим
        if !still && read.elapsed() < Duration::from_secs(2) {
            continue;
        }
        // Маленькая надпись снимок почти не меняет, поэтому изредка перечитываем и так
        if !far(&last, &done) && read.elapsed() < Duration::from_secs(3) {
            continue;
        }
        done.clone_from(&last);
        read = Instant::now();
        let mut list = blocks(&eye.see(&Pic { w: shot.w, h: shot.h, px: &shot.px, bgr: true })?, shot.w as f32);
        list.retain(|b| mask::worth_translating(&target, &b.text) && b.text.chars().filter(|c| c.is_alphabetic()).count() > 1);
        steady(&mut list, &was);
        was.clone_from(&list);
        let fresh: Vec<String> = list.iter().map(|b| b.text.clone()).filter(|t| !known.contains_key(t)).collect();
        if !fresh.is_empty() {
            let (got, e) = app.quick(&fresh, lang, stop);
            got.into_iter().for_each(|(i, t)| drop(known.insert(fresh[i].clone(), t)));
            state.lock().unwrap().error = e;
            if known.len() > 20_000 {
                known.clear();
            }
        }
        shown = list.into_iter().filter_map(|b| {
            let text = known.get(&b.text).filter(|t| !same(t, &b.text))?;
            let v = view(&b, text, &shot)?;
            Some((shot.print(&b), b, v))
        }).collect();
        draw(w, &shown, &mut sent, state);
    }
}

/// Одна надпись для overlay.js.
fn view(b: &Block, text: &str, shot: &Shot) -> Option<Value> {
    let patch = shot.patch(b);
    if patch.faint {
        return None;
    }
    let room = ink::room(&Pic { w: shot.w, h: shot.h, px: &shot.px, bgr: true }, [b.x, b.y, b.w, b.h]);
    Some(json!({"room": room, "x": b.x, "y": b.y, "w": b.w, "h": b.h, "size": b.size, "rows": b.rows.len(), "text": text, "patch": patch}))
}

fn draw(w: &WebviewWindow, shown: &[(Vec<u8>, Block, Value)], sent: &mut String, state: &Mutex<State>) {
    state.lock().unwrap().lines = shown.len();
    let text = json!(shown.iter().map(|s| &s.2).collect::<Vec<_>>()).to_string();
    if text != *sent {
        let _ = w.eval(format!("show({text})"));
        *sent = text;
    }
}

pub fn close(h: &AppHandle) {
    h.state::<Screen>().stop();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(t: &str, x: f32, y: f32, w: f32) -> Found {
        Found { text: t.into(), x, y, w, h: 20.0, sure: 0.9 }
    }

    #[test]
    fn lines_become_phrases() {
        let v = blocks(&[
            line("New Game", 300.0, 100.0, 90.0), line("Load", 300.0, 128.0, 40.0),
            line("The old key does not fit the", 40.0, 400.0, 500.0), line("rusty door.", 42.0, 426.0, 120.0),
        ], 640.0);
        assert_eq!(v.iter().map(|b| b.text.as_str()).collect::<Vec<_>>(), ["New Game", "Load", "The old key does not fit the rusty door."]);
        assert_eq!((v[2].x, v[2].y, v[2].w, v[2].h, v[2].line), (40.0, 400.0, 500.0, 46.0, 20.0));
        let mut s = String::from("古い");
        ["鍵", "key"].iter().for_each(|p| join(&mut s, p));
        assert_eq!(s, "古い鍵 key");
    }

    #[test]
    fn flicker_is_the_same_text() {
        assert!(alike("The old key does not fit", "The old kcy does not fit"));
        assert!(alike("古い鍵は錆びた扉に", "古い鍵は錆びた扉こ"));
        // Короткое слово, другое число и другая фраза
        assert!(!alike("Load", "Lord") && !alike("Gold in the bag 1250", "Gold in the bag 1251") && !alike("The old key does not fit", "The old key fits well now"));
        let b = |t: &str, x: f32| blocks(&[line(t, x, 50.0, 200.0)], 640.0);
        let was = b("The old key does not fit", 40.0);
        let mut now = b("The old kcy does not fit", 42.0);
        steady(&mut now, &was);
        assert_eq!(now, was, "дрожание не меняет ни текст, ни место");
        let mut now = b("The old kcy does not fit", 300.0);
        steady(&mut now, &was);
        assert_eq!(now[0].x, 300.0);
        assert!(now[0].text.contains("kcy"), "в другом месте это другая надпись");
    }

    #[test]
    fn patch_covers_only_letters() {
        // Плавный фон и белые «буквы» 60..140 на 30..50
        let (w, h) = (200, 80);
        let mut px = vec![];
        for y in 0..h {
            for x in 0..w {
                let ink = (60..140).contains(&x) && (30..50).contains(&y) && x % 10 < 5;
                let [r, g, b] = if ink { [250, 240, 230] } else { [x as u8 / 2, 60, 100 - x as u8 / 2] };
                px.extend([b, g, r, 0]);
            }
        }
        let s = Shot { w, h, px };
        assert!(!s.blank());
        let b = &blocks(&[line("mmmm", 60.0, 30.0, 80.0)], 640.0)[0];
        let p = s.patch(b);
        assert_eq!((p.ink, p.halo, p.erase.len()), ([250, 240, 230], false, 1));
        let e = &p.erase[0];
        assert_eq!(e.runs.iter().sum::<usize>(), e.w * e.h);
        let on: usize = e.runs.iter().skip(1).step_by(2).sum();
        assert!(on >= 8 * 5 * 20 && on < e.w * e.h * 3 / 4, "{on}");
        assert_eq!(base64::engine::general_purpose::STANDARD.decode(&e.px).unwrap().len(), on * 3);
        // Надпись исчезла: место стало другим. Дрожание фона не в счёт
        let other = |v: u8| Shot { w, h, px: vec![v; w * h * 4] };
        assert!(gone(&other(20).print(b), &other(200).print(b)) && !gone(&other(20).print(b), &other(40).print(b)));
        // Меню, затемнённое под открытым окном, не переводим
        let dim = Shot { w, h, px: s.px.iter().map(|v| v / 12).collect() };
        assert!(dim.patch(b).faint && !p.faint && view(b, "x", &dim).is_none());
        // На пустом снимке ничего не падает
        assert!(other(250).patch(b).erase.is_empty());
    }

    #[test]
    fn size_comes_from_letters() {
        // Кегль 100: заглавные 72 точки, строчные 52, хвост ещё 20
        for (t, h) in [("SAVE", 72.0), ("Save", 72.0), ("Empty", 92.0), ("now", 52.0), ("ура", 72.0), ("буря", 92.0), ("설정", 90.0), ("設定", 90.0)] {
            assert!((em(t, h) - 100.0).abs() < 1.0, "{t}");
        }
        assert!(same("Saver Load", "saverload!") && !same("Save", "Сохранить"));
        let mut a = [line("Save", 10.0, 10.0, 50.0), line("Load", 10.0, 60.0, 50.0), line("Quit", 10.0, 110.0, 50.0)];
        a[1].h = 21.0;
        assert!(blocks(&a, 640.0).windows(2).all(|p| p[0].size == p[1].size), "меню одним кеглем");
    }

    /// Вид перевода на своих картинках, как в `own_pictures` ядра: рядом с каждой ложится список для overlay.js.
    #[test]
    #[ignore]
    fn own_overlay() {
        let reader = Reader::new(std::env::var("OCR_DIR").unwrap().into());
        for f in std::fs::read_dir(std::env::var("OCR_PICS").unwrap()).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "rgba")) {
            let d = std::fs::read(&f).unwrap();
            let n = |i: usize| u32::from_le_bytes(d[i..i + 4].try_into().unwrap()) as usize;
            let s = Shot { w: n(0), h: n(4), px: d[8..].chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 0]).collect() };
            let eye = reader.eye(f.file_stem().unwrap().to_string_lossy().split('_').next().unwrap()).unwrap();
            let t = Instant::now();
            let list = blocks(&eye.see(&Pic { w: s.w, h: s.h, px: &s.px, bgr: true }).unwrap(), s.w as f32);
            let read = t.elapsed();
            let out: Vec<Value> = list.iter().filter_map(|b| { let mut v = view(b, &b.text, &s)?; v["src"] = json!(b.text); Some(v) }).collect();
            println!("{:?} чтение {read:?}, всё {:?}, фраз {}", f.file_stem().unwrap(), t.elapsed(), out.len());
            std::fs::write(f.with_extension("json"), json!(out).to_string()).unwrap();
        }
    }
}
