//! Обычная сборка Unity старше 2020.2: списка библиотек у неё ещё нет, поэтому просим
//! загрузить нашу `OctopusBridge.dll` сам Mono. Дальше работает уже она.
//! Имена функций из заголовков Mono `appdomain.h`, `assembly.h` и `object.h`.

use crate::api::P;
use crate::win::*;
use std::ffi::{c_char, CString};
use std::path::Path;
use std::ptr::null_mut;

fn library() -> isize {
    unsafe { GetModuleHandleW(wide("mono-2.0-bdwgc.dll").as_ptr()) }
}

macro_rules! ask {
    ($name:literal, ($($a:ty),*)) => {{
        let p = GetProcAddress(library(), concat!($name, "\0").as_ptr());
        if p == 0 {
            return Err(concat!("NoApi ", $name).into());
        }
        std::mem::transmute::<usize, unsafe extern "C" fn($($a),*) -> P>(p)
    }};
}

/// Запущен ли Mono. Спрашивать что-то ещё из чужого потока нельзя.
pub fn ready() -> Result<bool, String> {
    if library() == 0 {
        return Ok(false);
    }
    unsafe { Ok(!ask!("mono_get_root_domain", ())().is_null()) }
}

/// Только из главного потока. `false`: библиотеки самой Unity ещё не загружены, рано.
pub fn begin(dll: &Path) -> Result<bool, String> {
    let c = |s: &str| CString::new(s).map_err(|_| "BadPath".to_string());
    unsafe {
        let domain = ask!("mono_domain_get", ())();
        if domain.is_null() || ask!("mono_image_loaded", (*const c_char))(c("UnityEngine.CoreModule")?.as_ptr()).is_null() {
            return Ok(false);
        }
        // Все функции находим заранее: останавливаться на полпути хуже, чем не начинать
        let open = ask!("mono_domain_assembly_open", (P, *const c_char));
        let image = ask!("mono_assembly_get_image", (P));
        let class = ask!("mono_class_from_name", (P, *const c_char, *const c_char));
        let method = ask!("mono_class_get_method_from_name", (P, *const c_char, i32));
        let invoke = ask!("mono_runtime_invoke", (P, P, *mut P, *mut P));
        let some = |p: P, e: &str| if p.is_null() { Err(e.to_string()) } else { Ok(p) };
        let a = some(open(domain, c(&dll.to_string_lossy())?.as_ptr()), "NoAssembly")?;
        let k = some(class(some(image(a), "NoImage")?, c("")?.as_ptr(), c("OctopusBridge")?.as_ptr()), "NoClass")?;
        let m = some(method(k, c("Begin")?.as_ptr(), 0), "NoMethod")?;
        let mut wrong = null_mut();
        invoke(m, null_mut(), null_mut(), &mut wrong);
        if wrong.is_null() { Ok(true) } else { Err("MonoException".into()) }
    }
}
