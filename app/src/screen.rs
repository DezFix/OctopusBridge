//! Перевод с экрана: для игр, чей движок программа не знает. Снимаем окно игры,
//! читаем текст средствами Windows и показываем перевод в своём прозрачном окне сверху.
//! В саму игру ничего не попадает, её файлы не меняются.

use crate::games::App;
use crate::ocr;
use ob_core::mask;
use serde::Serialize;
use serde_json::json;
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

    /// Файл BMP. Мелкую картинку старой игры увеличиваем: так Windows читает её лучше.
    fn bmp(&self) -> (Vec<u8>, usize) {
        let k = if self.w < 700 { 3 } else if self.w < 1100 { 2 } else { 1 };
        let (w, h) = (self.w * k, self.h * k);
        let mut out = b"BM".to_vec();
        for n in [54 + w * h * 4, 0, 54, 40, w, h, 1 | 32 << 16, 0, w * h * 4, 0, 0, 0, 0] {
            out.extend((n as u32).to_le_bytes());
        }
        for y in (0..h).rev() {
            for x in 0..w {
                out.extend(self.at(x / k, y / k));
                out.push(255);
            }
        }
        (out, k)
    }

    /// Цвет вокруг надписи: им закрываем оригинал.
    fn around(&self, b: &Block) -> [u8; 3] {
        let (x, y, w, h) = (b.x as usize, b.y as usize, b.w as usize, b.h as usize);
        let mut all: Vec<&[u8]> = (0..24).flat_map(|i| [self.at(x + w * i / 24, y.saturating_sub(3)), self.at(x + w * i / 24, y + h + 3)]).collect();
        // Середина, а не среднее: одна яркая точка фон не меняет
        all.sort_by_key(|p| p[0] as u32 + p[1] as u32 * 2 + p[2] as u32);
        let p = all[all.len() / 2];
        [p[2], p[1], p[0]]
    }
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

/// Слова Windows отдаёт по одному, а в японском ещё и по знаку.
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
fn blocks(lines: &[ocr::Line], wide: f32) -> Vec<Block> {
    let mut rows: Vec<Block> = lines.iter().filter_map(|l| {
        let mut b = Block { text: String::new(), x: f32::MAX, y: f32::MAX, w: 0.0, h: 0.0, line: 0.0 };
        let (mut right, mut low) = (0f32, 0f32);
        for w in l {
            let (t, x, y, ww, h) = w.parts();
            join(&mut b.text, t);
            b.x = b.x.min(x);
            b.y = b.y.min(y);
            right = right.max(x + ww);
            low = low.max(y + h);
        }
        (b.w, b.h, b.line) = (right - b.x, low - b.y, low - b.y);
        (!b.text.trim().is_empty()).then_some(b)
    }).collect();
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

/// Язык переводчика по языку чтения Windows.
fn source(tag: &str) -> &str {
    if tag.starts_with("zh") { "zh-CN" } else { tag.split('-').next().unwrap_or("auto") }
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

    pub fn start(&self, h: &AppHandle, app: Arc<App>, id: isize, lang: String) -> Out<()> {
        self.stop();
        if unsafe { IsWindow(id as Ptr) } == 0 {
            return Err("Этого окна уже нет. Обновите список.".into());
        }
        if !ocr::langs().iter().any(|l| l.0 == lang) {
            return Err("Windows не умеет читать этот язык: его нужно добавить в параметрах.".into());
        }
        let title = windows().into_iter().find(|w| w.id == id).map(|w| w.title).unwrap_or_default();
        let stop = Arc::new(AtomicBool::new(false));
        *self.stop.lock().unwrap() = Some(stop.clone());
        *self.state.lock().unwrap() = State { on: true, title, shown: true, ..Default::default() };
        let (h, state) = (h.clone(), self.state.clone());
        std::thread::spawn(move || {
            let r = watch(&h, &app, id, &lang, &stop, &state);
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

fn watch(h: &AppHandle, app: &App, id: isize, lang: &str, stop: &AtomicBool, state: &Mutex<State>) -> Out<()> {
    let w = overlay(h, stop)?;
    let r = follow(&w, app, id, lang, stop, state);
    let _ = w.destroy();
    r
}

fn follow(w: &WebviewWindow, app: &App, id: isize, lang: &str, stop: &AtomicBool, state: &Mutex<State>) -> Out<()> {
    let mut known: HashMap<String, String> = HashMap::new();
    let (mut at, mut visible, mut show, mut held) = ([0; 4], false, true, false);
    let (mut last, mut done): (Vec<u8>, Vec<u8>) = (vec![], vec![]);
    let (mut looked, mut read) = (Instant::now(), Instant::now());
    let (mut from_screen, mut sent) = (false, String::new());
    let target = app.settings().target;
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
        let (bmp, k) = shot.bmp();
        let mut list = blocks(&ocr::read(&bmp, lang)?, (shot.w * k) as f32);
        for b in &mut list {
            for v in [&mut b.x, &mut b.y, &mut b.w, &mut b.h, &mut b.line] {
                *v /= k as f32;
            }
        }
        list.retain(|b| mask::worth_translating(&target, &b.text) && b.text.chars().filter(|c| c.is_alphabetic()).count() > 1);
        let fresh: Vec<String> = list.iter().map(|b| b.text.clone()).filter(|t| !known.contains_key(t)).collect();
        if !fresh.is_empty() {
            let (got, e) = app.quick(&fresh, source(lang), stop);
            got.into_iter().for_each(|(i, t)| drop(known.insert(fresh[i].clone(), t)));
            state.lock().unwrap().error = e;
            if known.len() > 20_000 {
                known.clear();
            }
        }
        let boxes: Vec<_> = list.iter().filter_map(|b| {
            let bg = shot.around(b);
            Some(json!({"x": b.x, "y": b.y, "w": b.w, "h": b.h, "line": b.line, "text": known.get(&b.text)?, "bg": bg}))
        }).collect();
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

    fn line(t: &str, x: f32, y: f32, w: f32) -> ocr::Line {
        let n = t.split(' ').count() as f32;
        t.split(' ').enumerate().map(|(i, s)| ocr::Word::new(s, x + w / n * i as f32, y, w / n, 20.0)).collect()
    }

    #[test]
    fn lines_become_phrases() {
        let v = blocks(&[
            line("New Game", 300.0, 100.0, 90.0), line("Load", 300.0, 128.0, 40.0),
            line("The old key does not fit the", 40.0, 400.0, 500.0), line("rusty door.", 42.0, 426.0, 120.0),
        ], 640.0);
        assert_eq!(v.iter().map(|b| b.text.as_str()).collect::<Vec<_>>(), ["New Game", "Load", "The old key does not fit the rusty door."]);
        assert_eq!((v[2].x, v[2].y, v[2].w, v[2].h, v[2].line), (40.0, 400.0, 500.0, 46.0, 20.0));
        let mut s = String::from("古");
        ["い", "鍵", "key"].iter().for_each(|p| join(&mut s, p));
        assert_eq!(s, "古い鍵 key");
        assert_eq!((source("ja"), source("en-US"), source("zh-Hans-CN")), ("ja", "en", "zh-CN"));
    }

    #[test]
    fn picture_for_windows() {
        let s = Shot { w: 2, h: 2, px: vec![1, 2, 3, 0, 4, 5, 6, 0, 7, 8, 9, 0, 10, 11, 12, 0] };
        let (b, k) = s.bmp();
        assert_eq!((k, b.len()), (3, 54 + 6 * 6 * 4));
        // Строки в BMP идут снизу вверх
        assert_eq!((&b[54..58], &b[b.len() - 4..]), (&[7, 8, 9, 255][..], &[4, 5, 6, 255][..]));
        assert!(!s.blank() && Shot { px: vec![5; 16], ..s }.blank());
    }
}
