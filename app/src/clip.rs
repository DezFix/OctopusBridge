//! Чтение текста из буфера обмена Windows.

use std::ffi::c_void;

#[link(name = "user32")]
extern "system" {
    fn OpenClipboard(owner: *mut c_void) -> i32;
    fn CloseClipboard() -> i32;
    fn GetClipboardData(format: u32) -> *mut c_void;
}
#[link(name = "kernel32")]
extern "system" {
    fn GlobalLock(h: *mut c_void) -> *mut c_void;
    fn GlobalUnlock(h: *mut c_void) -> i32;
    fn GlobalSize(h: *mut c_void) -> usize;
}

const UNICODE_TEXT: u32 = 13;

pub fn text() -> Option<String> {
    // SAFETY: буфер открыт нами, память заперта на время чтения и не длиннее GlobalSize
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let h = GetClipboardData(UNICODE_TEXT);
        let p = if h.is_null() { h } else { GlobalLock(h) };
        let out = (!p.is_null()).then(|| {
            let s = std::slice::from_raw_parts(p as *const u16, GlobalSize(h) / 2);
            let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
            let t = String::from_utf16_lossy(&s[..end]);
            GlobalUnlock(h);
            t
        });
        CloseClipboard();
        out
    }
}
