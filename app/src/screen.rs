//! Перевод с экрана: для игр, чей движок программа не знает. Снимаем окно игры,
//! читаем текст своей сетью и показываем перевод в своём прозрачном окне сверху.
//! В саму игру ничего не попадает, её файлы не меняются.

use crate::games::App;
use crate::ocr::Reader;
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

    /// Чем закрыть оригинал и каким цветом писать. Фон под буквами достраиваем по краям надписи:
    /// ровная плашка сидела бы на картинке игры заплаткой.
    fn patch(&self, b: &Block) -> Patch {
        let pad = (b.line * 0.22).max(3.0);
        let (x0, y0) = ((b.x - pad).max(0.0), (b.y - pad).max(0.0));
        let (x1, y1) = ((b.x + b.w + pad).min(self.w as f32), (b.y + b.h + pad).min(self.h as f32));
        let (w, h) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
        let (gw, gh) = (((w / 8.0) as usize).clamp(2, 120), ((h / 6.0) as usize).clamp(2, 40));
        // Середина, а не среднее: соседняя буква или линия рамки цвет не портит
        let side = |x: f32, y: f32, out: (f32, f32)| -> [f32; 3] {
            let mut v: Vec<&[u8]> = (0..15).map(|i| {
                let (along, away) = ((i % 5) as f32 * 2.0 - 4.0, (i / 5) as f32 + 1.0);
                let at = |v: f32, o: f32, max: usize| (v + if o == 0.0 { along } else { o * away }).clamp(0.0, max as f32 - 1.0) as usize;
                self.at(at(x, out.0, self.w), at(y, out.1, self.h))
            }).collect();
            v.sort_by_key(|p| lum(p));
            [2, 1, 0].map(|i| v[7][i] as f32)
        };
        let (cx, cy) = (|i: usize| (i as f32 + 0.5) / gw as f32 * w, |j: usize| (j as f32 + 0.5) / gh as f32 * h);
        let rows: Vec<_> = (0..gw).map(|i| (side(x0 + cx(i), y0, (0.0, -1.0)), side(x0 + cx(i), y1, (0.0, 1.0)))).collect();
        let cols: Vec<_> = (0..gh).map(|j| (side(x0, y0 + cy(j), (-1.0, 0.0)), side(x1, y0 + cy(j), (1.0, 0.0)))).collect();
        let mut px = Vec::with_capacity(gw * gh);
        for (j, (l, r)) in cols.iter().enumerate() {
            for (i, (t, d)) in rows.iter().enumerate() {
                // Чем ближе край, тем он важнее
                let near = [(l, 1.0 / cx(i)), (r, 1.0 / (w - cx(i))), (t, 1.0 / cy(j)), (d, 1.0 / (h - cy(j)))];
                let sum: f32 = near.iter().map(|n| n.1).sum();
                px.push([0, 1, 2].map(|c| (near.iter().map(|n| n.0[c] * n.1).sum::<f32>() / sum) as u8));
            }
        }
        let ink = self.ink(b, |x, y| px[((y - y0) / h * gh as f32).clamp(0.0, gh as f32 - 1.0) as usize * gw + ((x - x0) / w * gw as f32).clamp(0.0, gw as f32 - 1.0) as usize]);
        Patch { x: x0, y: y0, w, h, gw, gh, px, ink }
    }

    /// Цвет букв: самый частый среди точек, дальше всего ушедших от фона.
    fn ink(&self, b: &Block, bg: impl Fn(f32, f32) -> [u8; 3]) -> [u8; 3] {
        let far = |p: [u8; 3], q: [u8; 3]| (0..3).map(|i| p[i].abs_diff(q[i]) as u32).sum::<u32>();
        let step = ((b.w * b.h / 6000.0).sqrt() as usize).max(1);
        let mut all = vec![];
        for y in (b.y as usize..(b.y + b.h) as usize).step_by(step) {
            for x in (b.x as usize..(b.x + b.w) as usize).step_by(step) {
                let (p, back) = (self.at(x, y), bg(x as f32, y as f32));
                let p = [p[2], p[1], p[0]];
                all.push((far(p, back), p, back));
            }
        }
        let most = all.iter().map(|a| a.0).max().unwrap_or(0);
        let mut bins: HashMap<[u8; 3], (u32, [u32; 3], u32)> = HashMap::new();
        for (_, p, back) in all.iter().filter(|a| a.0 * 5 >= most * 3) {
            let e = bins.entry(p.map(|v| v >> 5)).or_default();
            e.0 += 1;
            (0..3).for_each(|i| e.1[i] += p[i] as u32);
            e.2 += lum(back);
        }
        // Среди равных берём меньший ключ: порядок в таблице случайный, а цвет мигать не должен
        let Some((_, (n, sum, back))) = bins.into_iter().max_by_key(|(k, v)| (v.0, std::cmp::Reverse(*k))) else { return [255; 3] };
        let (c, back) = (sum.map(|v| (v / n) as u8), back / n);
        if lum(&c).abs_diff(back) >= 70 { c } else if back > 130 { [17; 3] } else { [255; 3] }
    }
}

fn lum(p: &[u8]) -> u32 {
    (p[0] as u32 + p[1] as u32 * 2 + p[2] as u32) / 4
}

/// Заплатка по цвету картинки: сетка gw на gh, окно перевода плавно растянет её на w на h.
#[derive(Debug, Serialize)]
struct Patch {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    gw: usize,
    gh: usize,
    px: Vec<[u8; 3]>,
    ink: [u8; 3],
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
    let mut rows: Vec<Block> = lines.iter().map(|l| Block { text: l.text.clone(), x: l.x, y: l.y, w: l.w, h: l.h, line: l.h }).collect();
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
        let boxes: Vec<Value> = list.iter().filter_map(|b| Some(json!({"x": b.x, "y": b.y, "w": b.w, "h": b.h, "line": b.line, "text": known.get(&b.text)?, "patch": shot.patch(b)}))).collect();
        state.lock().unwrap().lines = boxes.len();
        let text = json!(boxes).to_string();
        if text != sent {
            let _ = w.eval(format!("show({text})"));
            sent = text;
        }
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
    fn patch_continues_the_picture() {
        // Плавный фон слева направо и белые «буквы» 60..140 на 30..50
        let (w, h) = (200, 80);
        let back = |x: usize| [x as u8, 60, 200 - x as u8];
        let mut px = vec![];
        for y in 0..h {
            for x in 0..w {
                let ink = (60..140).contains(&x) && (30..50).contains(&y) && x % 10 < 5;
                let [r, g, b] = if ink { [250, 240, 230] } else { back(x) };
                px.extend([b, g, r, 0]);
            }
        }
        let s = Shot { w, h, px };
        assert!(!s.blank());
        let p = s.patch(&Block { text: "x".into(), x: 60.0, y: 30.0, w: 80.0, h: 20.0, line: 20.0 });
        assert_eq!(p.px.len(), p.gw * p.gh);
        for (i, c) in p.px.iter().enumerate() {
            let want = back((p.x + ((i % p.gw) as f32 + 0.5) * p.w / p.gw as f32) as usize);
            assert!((0..3).all(|k| c[k].abs_diff(want[k]) < 14), "{c:?} вместо {want:?}");
        }
        assert_eq!(p.ink, [250, 240, 230]);
        // У края окна и на пустом снимке ничего не падает, а буквы видно
        let s = Shot { w: 60, h: 30, px: vec![250; 60 * 30 * 4] };
        assert_eq!(s.patch(&Block { text: "x".into(), x: 0.0, y: 0.0, w: 60.0, h: 30.0, line: 30.0 }).ink, [17; 3]);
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
            let out: Vec<Value> = list.iter().map(|b| json!({"x": b.x, "y": b.y, "w": b.w, "h": b.h, "line": b.line, "src": b.text, "patch": s.patch(b)})).collect();
            println!("{:?} чтение {read:?}, всё {:?}, фраз {}", f.file_stem().unwrap(), t.elapsed(), out.len());
            std::fs::write(f.with_extension("json"), json!(out).to_string()).unwrap();
        }
    }
}
