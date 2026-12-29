//! Поддельный Mono: записывает, о чём его просят, и следит, что просят из главного потока.
#![allow(clippy::missing_safety_doc)]
use std::ffi::{c_char, CStr};
use std::io::Write;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::SeqCst};

static STARTED: AtomicUsize = AtomicUsize::new(0);
static MAIN: AtomicU32 = AtomicU32::new(0);
static FRAME: AtomicU32 = AtomicU32::new(0);

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThreadId() -> u32;
}

fn log(s: String) {
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open("calls.txt").unwrap();
    writeln!(f, "{s}").unwrap();
}

unsafe fn text<'a>(p: *const c_char) -> &'a str {
    CStr::from_ptr(p).to_str().unwrap()
}

#[no_mangle]
pub unsafe extern "C" fn game_start(_: bool) {
    MAIN.store(GetCurrentThreadId(), SeqCst);
    STARTED.store(1, SeqCst);
}
#[no_mangle]
pub extern "C" fn game_frame(n: u32) {
    FRAME.store(n, SeqCst);
}
#[no_mangle]
pub extern "C" fn mono_get_root_domain() -> usize {
    STARTED.load(SeqCst)
}
/// Домен есть только у своего потока, как в настоящем Mono.
#[no_mangle]
pub unsafe extern "C" fn mono_domain_get() -> usize {
    if GetCurrentThreadId() == MAIN.load(SeqCst) { 1 } else { 0 }
}
/// Библиотеки Unity появляются не сразу.
#[no_mangle]
pub unsafe extern "C" fn mono_image_loaded(n: *const c_char) -> usize {
    (text(n) == "UnityEngine.CoreModule" && FRAME.load(SeqCst) > 60) as usize
}
#[no_mangle]
pub unsafe extern "C" fn mono_domain_assembly_open(d: usize, p: *const c_char) -> usize {
    log(format!("open {}", text(p)));
    if d == 1 && std::path::Path::new(text(p)).is_file() { 2 } else { 0 }
}
#[no_mangle]
pub extern "C" fn mono_assembly_get_image(a: usize) -> usize {
    if a == 2 { 3 } else { 0 }
}
#[no_mangle]
pub unsafe extern "C" fn mono_class_from_name(i: usize, space: *const c_char, n: *const c_char) -> usize {
    log(format!("class {}.{}", text(space), text(n)));
    if i == 3 { 4 } else { 0 }
}
#[no_mangle]
pub unsafe extern "C" fn mono_class_get_method_from_name(k: usize, n: *const c_char, args: i32) -> usize {
    log(format!("method {} {args}", text(n)));
    if k == 4 { 5 } else { 0 }
}
#[no_mangle]
pub unsafe extern "C" fn mono_runtime_invoke(m: usize, _: usize, _: usize, wrong: *mut usize) -> usize {
    log(format!("invoke {}", if m == 5 && GetCurrentThreadId() == MAIN.load(SeqCst) { "main" } else { "bad" }));
    *wrong = 0;
    0
}
