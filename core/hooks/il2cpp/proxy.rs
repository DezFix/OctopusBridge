//! Настоящая `version.dll`: всё, что у неё просят, передаём системной библиотеке.

use crate::win::*;
use std::sync::OnceLock;

fn real(name: &'static str) -> usize {
    static LIB: OnceLock<isize> = OnceLock::new();
    let lib = *LIB.get_or_init(|| unsafe {
        let mut b = [0u16; 300];
        let n = GetSystemDirectoryW(b.as_mut_ptr(), 260) as usize;
        LoadLibraryW(wide(&format!("{}\\version.dll", String::from_utf16_lossy(&b[..n]))).as_ptr())
    });
    if lib == 0 { 0 } else { unsafe { GetProcAddress(lib, format!("{name}\0").as_ptr()) } }
}

macro_rules! pass {
    ($($name:ident($($a:ident),*);)*) => { $(
        #[no_mangle]
        pub unsafe extern "system" fn $name($($a: usize),*) -> usize {
            static F: OnceLock<usize> = OnceLock::new();
            let f = *F.get_or_init(|| real(stringify!($name)));
            if f == 0 {
                return 0;
            }
            let f: unsafe extern "system" fn($(pass!(@ $a)),*) -> usize = std::mem::transmute(f);
            f($($a),*)
        }
    )* };
    (@ $a:ident) => { usize };
}

// Все аргументы это числа и указатели, в 64-битной Windows они передаются одинаково
pass! {
    GetFileVersionInfoA(a, b, c, d);
    GetFileVersionInfoW(a, b, c, d);
    GetFileVersionInfoByHandle(a, b, c, d);
    GetFileVersionInfoExA(a, b, c, d, e);
    GetFileVersionInfoExW(a, b, c, d, e);
    GetFileVersionInfoSizeA(a, b);
    GetFileVersionInfoSizeW(a, b);
    GetFileVersionInfoSizeExA(a, b, c);
    GetFileVersionInfoSizeExW(a, b, c);
    VerFindFileA(a, b, c, d, e, f, g, h);
    VerFindFileW(a, b, c, d, e, f, g, h);
    VerInstallFileA(a, b, c, d, e, f, g, h);
    VerInstallFileW(a, b, c, d, e, f, g, h);
    VerLanguageNameA(a, b, c);
    VerLanguageNameW(a, b, c);
    VerQueryValueA(a, b, c, d);
    VerQueryValueW(a, b, c, d);
}
