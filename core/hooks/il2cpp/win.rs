//! Функции Windows, которые нам нужны.

pub const GWLP_WNDPROC: i32 = -4;
pub const WM_DESTROY: u32 = 2;

#[link(name = "user32")]
extern "system" {
    pub fn RegisterWindowMessageW(name: *const u16) -> u32;
    pub fn IsWindow(w: isize) -> i32;
    pub fn IsWindowUnicode(w: isize) -> i32;
    pub fn GetWindowLongPtrW(w: isize, i: i32) -> isize;
    pub fn GetWindowLongPtrA(w: isize, i: i32) -> isize;
    pub fn SetWindowLongPtrW(w: isize, i: i32, v: isize) -> isize;
    pub fn SetWindowLongPtrA(w: isize, i: i32, v: isize) -> isize;
    pub fn CallWindowProcW(old: isize, w: isize, m: u32, a: usize, b: isize) -> isize;
    pub fn CallWindowProcA(old: isize, w: isize, m: u32, a: usize, b: isize) -> isize;
    pub fn PostMessageW(w: isize, m: u32, a: usize, b: isize) -> i32;
    fn EnumWindows(f: unsafe extern "system" fn(isize, isize) -> i32, v: isize) -> i32;
    fn GetWindowThreadProcessId(w: isize, pid: *mut u32) -> u32;
    fn GetClassNameW(w: isize, s: *mut u16, n: i32) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    pub fn DisableThreadLibraryCalls(m: isize) -> i32;
    pub fn GetModuleHandleW(name: *const u16) -> isize;
    pub fn GetProcAddress(m: isize, name: *const u8) -> usize;
    pub fn LoadLibraryW(name: *const u16) -> isize;
    pub fn GetSystemDirectoryW(s: *mut u16, n: u32) -> u32;
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Окно самой игры: класс у него во всех версиях Unity один.
pub fn game_window() -> isize {
    unsafe extern "system" fn each(w: isize, out: isize) -> i32 {
        let mut pid = 0;
        GetWindowThreadProcessId(w, &mut pid);
        if pid != std::process::id() {
            return 1;
        }
        let mut name = [0u16; 32];
        let n = GetClassNameW(w, name.as_mut_ptr(), 32).max(0) as usize;
        if String::from_utf16_lossy(&name[..n]) != "UnityWndClass" {
            return 1;
        }
        *(out as *mut isize) = w;
        0
    }
    let mut out = 0isize;
    unsafe { EnumWindows(each, &mut out as *mut isize as isize) };
    out
}
