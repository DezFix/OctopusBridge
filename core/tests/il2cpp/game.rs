//! Выдуманная игра: окно Unity, кадры и `version.dll`, которую она просит, как настоящая.

use std::ptr::null;

#[repr(C)]
struct Class {
    style: u32,
    f: unsafe extern "system" fn(isize, u32, usize, isize) -> isize,
    more: [i32; 2],
    inst: isize,
    icon: isize,
    cursor: isize,
    back: isize,
    menu: *const u16,
    name: *const u16,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(c: *const Class) -> u16;
    fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, up: isize, menu: isize, inst: isize, p: usize) -> isize;
    fn DefWindowProcW(w: isize, m: u32, a: usize, b: isize) -> isize;
    fn PeekMessageW(m: *mut [u64; 6], w: isize, a: u32, b: u32, how: u32) -> i32;
    fn DispatchMessageW(m: *const [u64; 6]) -> isize;
}
#[link(name = "version")]
extern "system" {
    fn GetFileVersionInfoSizeW(p: *const u16, h: *mut u32) -> u32;
}
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(n: *const u16) -> isize;
    fn GetProcAddress(m: isize, n: *const u8) -> usize;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn main() {
    let sleep = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
    unsafe {
        // Настоящая библиотека должна отвечать и сквозь нашу
        let n = GetFileVersionInfoSizeW(wide("C:\\Windows\\System32\\kernel32.dll").as_ptr(), &mut 0);
        std::fs::write("version.txt", n.to_string()).unwrap();
        let lib = LoadLibraryW(wide(if std::env::args().any(|a| a == "mono") { "MonoBleedingEdge\\EmbedRuntime\\mono-2.0-bdwgc.dll" } else { "GameAssembly.dll" }).as_ptr());
        let start: extern "C" fn(bool) = std::mem::transmute(GetProcAddress(lib, c"game_start".as_ptr().cast()));
        let frame: extern "C" fn(u32) = std::mem::transmute(GetProcAddress(lib, c"game_frame".as_ptr().cast()));
        let name = wide("UnityWndClass");
        RegisterClassW(&Class { style: 0, f: DefWindowProcW, more: [0; 2], inst: 0, icon: 0, cursor: 0, back: 0, menu: null(), name: name.as_ptr() });
        // Окно невидимое: проверка не должна мелькать на экране
        CreateWindowExW(0, name.as_ptr(), name.as_ptr(), 0, 0, 0, 100, 100, 0, 0, 0, 0);
        // Движок запускается не сразу
        sleep(400);
        start(std::env::args().any(|a| a == "bare"));
        for n in 0.. {
            let mut m = [0; 6];
            while PeekMessageW(&mut m, 0, 0, 0, 1) != 0 {
                DispatchMessageW(&m);
            }
            frame(n);
            if n > 4000 || std::path::Path::new("stop.txt").exists() {
                break;
            }
            sleep(16);
        }
    }
}
