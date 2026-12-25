//! Функции движка из `GameAssembly.dll`. Имена и типы взяты из заголовка
//! `il2cpp-api-functions.h`, который Unity кладёт рядом с каждой своей версией.

use crate::win::*;
use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr::null_mut;

pub type P = *mut c_void;

macro_rules! api {
    (need { $($n:ident($($a:ty),*) $(-> $r:ty)?;)* } maybe { $($m:ident($($b:ty),*) $(-> $q:ty)?;)* }) => {
        #[derive(Clone, Copy)]
        pub struct Api {
            $(pub $n: unsafe extern "C" fn($($a),*) $(-> $r)?,)*
            $(pub $m: Option<unsafe extern "C" fn($($b),*) $(-> $q)?>,)*
        }
        impl Api {
            unsafe fn load(lib: isize) -> Result<Api, String> {
                Ok(Api {
                    $($n: match find(lib, stringify!($n)) { 0 => return Err(concat!("NoApi ", stringify!($n)).into()), p => std::mem::transmute::<usize, unsafe extern "C" fn($($a),*) $(-> $r)?>(p) },)*
                    $($m: match find(lib, stringify!($m)) { 0 => None, p => Some(std::mem::transmute::<usize, unsafe extern "C" fn($($b),*) $(-> $q)?>(p)) },)*
                })
            }
        }
    };
}

unsafe fn find(lib: isize, name: &str) -> usize {
    GetProcAddress(lib, format!("il2cpp_{name}\0").as_ptr())
}

api! {
    need {
        get_corlib() -> P;
        domain_get() -> P;
        domain_get_assemblies(P, *mut usize) -> *const P;
        assembly_get_image(P) -> P;
        image_get_name(P) -> *const c_char;
        class_from_name(P, *const c_char, *const c_char) -> P;
        class_get_name(P) -> *const c_char;
        class_get_parent(P) -> P;
        class_get_image(P) -> P;
        class_get_type(P) -> P;
        class_get_methods(P, *mut P) -> P;
        class_get_fields(P, *mut P) -> P;
        class_from_type(P) -> P;
        class_is_valuetype(P) -> bool;
        method_get_name(P) -> *const c_char;
        method_get_param_count(P) -> u32;
        method_get_param(P, u32) -> P;
        method_is_generic(P) -> bool;
        field_get_name(P) -> *const c_char;
        field_get_flags(P) -> i32;
        field_get_type(P) -> P;
        field_get_value(P, P, P);
        field_set_value(P, P, P);
        type_get_object(P) -> P;
        type_get_type(P) -> i32;
        type_get_name(P) -> *mut c_char;
        free(P);
        object_get_class(P) -> P;
        object_unbox(P) -> P;
        object_new(P) -> P;
        runtime_invoke(P, P, *mut P, *mut P) -> P;
        string_length(P) -> i32;
        string_chars(P) -> *const u16;
        string_new_utf16(*const u16, i32) -> P;
        array_length(P) -> u32;
        thread_current() -> P;
        // Номер бывает 32-битным или указателем: в 64-битной игре это одно и то же
        gchandle_new(P, bool) -> usize;
        gchandle_get_target(usize) -> P;
        gchandle_free(usize);
    }
    maybe {
        resolve_icall(*const c_char) -> P;
        array_new(P, usize) -> P;
        gc_wbarrier_set_field(P, *mut P, P);
        image_get_class_count(P) -> usize;
        image_get_class(P, usize) -> P;
        class_is_generic(P) -> bool;
        class_is_enum(P) -> bool;
        class_get_element_class(P) -> P;
        class_get_static_field_data(P) -> P;
        field_get_offset(P) -> usize;
        field_static_get_value(P, P);
        field_static_set_value(P, P);
    }
}

fn library() -> isize {
    unsafe { GetModuleHandleW(wide("GameAssembly.dll").as_ptr()) }
}

/// Готов ли движок. Основная библиотека C# появляется только при его запуске,
/// а спрашивать раньше что-то ещё опасно.
pub fn ready() -> Result<bool, String> {
    let lib = library();
    if lib == 0 {
        return Ok(false);
    }
    unsafe {
        let a = Api::load(lib)?;
        Ok(!(a.get_corlib)().is_null())
    }
}

pub fn text(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}

/// Начало данных массива: заголовок объекта, границы и длина.
const ITEMS: usize = 32;

impl Api {
    pub fn open() -> Result<Api, String> {
        unsafe {
            let a = Api::load(library())?;
            // Чужой поток: обращаться к движку из него нельзя
            if (a.thread_current)().is_null() { Err("NoThread".into()) } else { Ok(a) }
        }
    }

    pub fn images(&self) -> Vec<P> {
        unsafe {
            let mut n = 0;
            let list = (self.domain_get_assemblies)((self.domain_get)(), &mut n);
            (0..n).map(|i| (self.assembly_get_image)(*list.add(i))).filter(|p| !p.is_null()).collect()
        }
    }

    pub fn class(&self, space: &str, name: &str) -> Option<P> {
        let (s, n) = (CString::new(space).ok()?, CString::new(name).ok()?);
        self.images().into_iter().map(|i| unsafe { (self.class_from_name)(i, s.as_ptr(), n.as_ptr()) }).find(|c| !c.is_null())
    }

    pub fn parents(&self, class: P) -> impl Iterator<Item = P> + '_ {
        std::iter::successors((!class.is_null()).then_some(class), |c| Some(unsafe { (self.class_get_parent)(*c) }).filter(|p| !p.is_null()))
    }

    pub fn is(&self, class: P, want: P) -> bool {
        self.parents(class).any(|c| c == want)
    }

    pub fn type_name(&self, t: P) -> String {
        unsafe {
            let p = (self.type_get_name)(t);
            let s = text(p);
            if !p.is_null() {
                (self.free)(p.cast());
            }
            s
        }
    }

    /// Метод класса или его предка с точно такими параметрами.
    pub fn method(&self, class: P, name: &str, params: &[&str]) -> Option<P> {
        self.parents(class).find_map(|c| {
            let mut it = null_mut();
            loop {
                let m = unsafe { (self.class_get_methods)(c, &mut it) };
                if m.is_null() {
                    return None;
                }
                let same = unsafe {
                    text((self.method_get_name)(m)) == name
                        && (self.method_get_param_count)(m) as usize == params.len()
                        && !(self.method_is_generic)(m)
                        && params.iter().enumerate().all(|(i, p)| *p == "*" || self.type_name((self.method_get_param)(m, i as u32)) == *p)
                };
                if same {
                    return Some(m);
                }
            }
        })
    }

    pub fn fields(&self, class: P) -> Vec<P> {
        let (mut it, mut out) = (null_mut(), vec![]);
        loop {
            let f = unsafe { (self.class_get_fields)(class, &mut it) };
            if f.is_null() {
                return out;
            }
            out.push(f);
        }
    }

    pub fn field(&self, class: P, name: &str) -> Option<P> {
        self.parents(class).find_map(|c| self.fields(c).into_iter().find(|f| text(unsafe { (self.field_get_name)(*f) }) == name))
    }

    /// Вызвать метод. Ошибка C# остаётся внутри движка и игру не роняет.
    pub fn call(&self, m: P, obj: P, args: &mut [P]) -> Option<P> {
        let mut bad = null_mut();
        let r = unsafe { (self.runtime_invoke)(m, obj, args.as_mut_ptr(), &mut bad) };
        bad.is_null().then_some(r)
    }

    /// Встроенная функция движка. Она есть и тогда, когда её обёртку на C# вырезали.
    pub fn inner(&self, name: &str) -> Option<P> {
        let n = CString::new(name).ok()?;
        self.resolve_icall.map(|f| unsafe { f(n.as_ptr()) }).filter(|p| !p.is_null())
    }

    pub fn string(&self, s: &str) -> P {
        let w: Vec<u16> = s.encode_utf16().collect();
        unsafe { (self.string_new_utf16)(w.as_ptr(), w.len() as i32) }
    }

    pub fn read(&self, s: P) -> Option<String> {
        if s.is_null() {
            return None;
        }
        unsafe {
            let n = (self.string_length)(s).max(0) as usize;
            Some(String::from_utf16_lossy(std::slice::from_raw_parts((self.string_chars)(s), n)))
        }
    }

    pub fn unbox<T: Copy>(&self, o: P) -> Option<T> {
        if o.is_null() { None } else { Some(unsafe { *(self.object_unbox)(o).cast::<T>() }) }
    }

    /// Место элемента массива. Размер элемента знает тот, кто спрашивает.
    pub fn at(&self, array: P, i: usize, size: usize) -> Option<P> {
        if array.is_null() || i >= unsafe { (self.array_length)(array) } as usize {
            return None;
        }
        Some(unsafe { array.cast::<u8>().add(ITEMS + i * size) }.cast())
    }

    pub fn items(&self, array: P) -> Vec<P> {
        let n = if array.is_null() { 0 } else { unsafe { (self.array_length)(array) as usize } };
        (0..n).filter_map(|i| self.at(array, i, 8)).map(|p| unsafe { *p.cast::<P>() }).filter(|p| !p.is_null()).collect()
    }
}
