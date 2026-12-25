//! Unity поверх `il2cpp_*`. Автор мог вырезать из игры почти любой метод,
//! поэтому у каждого действия есть запасной путь, а чего нет, то пропускаем.

use crate::api::{text, Api, P};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::hint::black_box;
use std::ptr::null_mut;

/// Предмет, который сборщик мусора не уберёт, пока он нам нужен.
pub struct Keep {
    a: Api,
    h: usize,
}

impl Keep {
    pub fn get(&self) -> P {
        unsafe { (self.a.gchandle_get_target)(self.h) }
    }
}

impl Drop for Keep {
    fn drop(&mut self) {
        unsafe { (self.a.gchandle_free)(self.h) }
    }
}

#[derive(Clone, Copy)]
enum Find {
    /// Метод C# и сколько у него аргументов после типа.
    Method(P, usize),
    Inner(P),
}

pub struct Engine {
    pub a: Api,
    pub error: String,
    finders: Vec<Find>,
    cached: Option<P>,
    pub component: Option<P>,
    pub object: Option<P>,
    pub script: Option<P>,
    props: RefCell<HashMap<(usize, String), Option<P>>>,
    time: [Option<P>; 2],
    inner_time: [Option<P>; 2],
}

pub fn ptr<T>(v: &mut T) -> P {
    v as *mut T as *mut c_void
}

impl Engine {
    pub fn open() -> Result<Engine, String> {
        let a = Api::open()?;
        let base = a.class("UnityEngine", "Object").ok_or("NoUnity")?;
        let all = a.class("UnityEngine", "Resources");
        let mut finders = vec![];
        let sort = "UnityEngine.FindObjectsSortMode";
        let idle = "UnityEngine.FindObjectsInactive";
        for (class, name, args) in [
            (Some(base), "FindObjectsOfType", vec!["System.Type"]),
            (Some(base), "FindObjectsOfType", vec!["System.Type", "System.Boolean"]),
            (Some(base), "FindObjectsByType", vec!["System.Type", sort]),
            (Some(base), "FindObjectsByType", vec!["System.Type", idle, sort]),
            (all, "FindObjectsOfTypeAll", vec!["System.Type"]),
        ] {
            finders.extend(class.and_then(|c| a.method(c, name, &args)).map(|m| Find::Method(m, args.len() - 1)));
        }
        for name in [
            "UnityEngine.Object::FindObjectsOfType(System.Type,System.Boolean)",
            "UnityEngine.Object::FindObjectsByType(System.Type,UnityEngine.FindObjectsInactive,UnityEngine.FindObjectsSortMode)",
            "UnityEngine.ResourcesAPIInternal::FindObjectsOfTypeAll(System.Type)",
            "UnityEngine.Resources::FindObjectsOfTypeAll(System.Type)",
        ] {
            finders.extend(a.inner(name).map(Find::Inner));
        }
        if finders.is_empty() {
            return Err("NoFind".into());
        }
        let time = a.class("UnityEngine", "Time");
        let of = |n: &str, p: &[&str]| time.and_then(|c| a.method(c, n, p));
        Ok(Engine {
            error: String::new(),
            cached: a.field(base, "m_CachedPtr"),
            component: a.class("UnityEngine", "Component"),
            object: a.class("UnityEngine", "GameObject"),
            script: a.class("UnityEngine", "MonoBehaviour"),
            props: Default::default(),
            time: [of("get_timeScale", &[]), of("set_timeScale", &["System.Single"])],
            inner_time: [a.inner("UnityEngine.Time::get_timeScale()"), a.inner("UnityEngine.Time::set_timeScale(System.Single)")],
            finders,
            a,
        })
    }

    pub fn fail(&mut self, what: &str) {
        if self.error.is_empty() {
            self.error = what.into();
        }
    }

    pub fn keep(&self, o: P) -> Option<Keep> {
        (!o.is_null()).then(|| Keep { a: self.a, h: unsafe { (self.a.gchandle_new)(o, false) } }).filter(|k| k.h != 0)
    }

    /// Все живые предметы этого класса на сцене. Массив держит их от сборщика мусора.
    pub fn find(&mut self, class: P) -> Option<Keep> {
        let kind = unsafe { (self.a.type_get_object)((self.a.class_get_type)(class)) };
        let mut left = self.finders.len();
        while left > 0 {
            left -= 1;
            let (mut a, mut b) = (0i64, 0i64);
            let r = match self.finders[0] {
                Find::Method(m, n) => {
                    let mut args = [kind, ptr(&mut a), ptr(&mut b)];
                    self.a.call(m, null_mut(), &mut args[..n + 1])
                }
                Find::Inner(p) => {
                    // Лишние нули функции не мешают: в 64-битной Windows аргументы убирает тот, кто вызвал
                    let f: unsafe extern "C" fn(P, usize, usize) -> P = unsafe { std::mem::transmute(p) };
                    Some(unsafe { f(kind, 0, 0) })
                }
            };
            if let Some(k) = r.and_then(|r| self.keep(r)) {
                return Some(k);
            }
            // Способ не сработал: дальше пробуем следующий, а этот уходит в конец
            self.finders.rotate_left(1);
        }
        black_box(kind);
        None
    }

    /// Номер живого предмета Unity. `None`: игра его уже убрала.
    pub fn alive(&self, o: P) -> Option<usize> {
        if o.is_null() {
            return None;
        }
        let Some(f) = self.cached else { return Some(o as usize) };
        let mut p = 0usize;
        unsafe { (self.a.field_get_value)(o, f, ptr(&mut p)) };
        (p != 0).then_some(p)
    }

    pub fn class_of(&self, o: P) -> P {
        unsafe { (self.a.object_get_class)(o) }
    }

    pub fn name_of(&self, class: P) -> String {
        text(unsafe { (self.a.class_get_name)(class) })
    }

    /// Метод самого предмета, а не его предка: наследник мог его переписать.
    fn method(&self, o: P, name: &str, args: &[&str]) -> Option<P> {
        let c = self.class_of(o);
        *self.props.borrow_mut().entry((c as usize, format!("{name}({})", args.join(",")))).or_insert_with(|| self.a.method(c, name, args))
    }

    pub fn has(&self, o: P, name: &str) -> bool {
        self.method(o, &format!("get_{name}"), &[]).is_some()
    }

    pub fn get(&self, o: P, name: &str) -> Option<P> {
        self.a.call(self.method(o, &format!("get_{name}"), &[])?, o, &mut [])
    }

    pub fn value<T: Copy>(&self, o: P, name: &str) -> Option<T> {
        self.a.unbox(self.get(o, name)?)
    }

    /// `v`: сам предмет или указатель на значение.
    pub fn set(&self, o: P, name: &str, v: P) -> bool {
        self.method(o, &format!("set_{name}"), &["*"]).is_some_and(|m| self.a.call(m, o, &mut [v]).is_some())
    }

    pub fn invoke(&self, o: P, name: &str, types: &[&str], args: &mut [P]) -> Option<P> {
        self.a.call(self.method(o, name, types)?, o, args)
    }

    pub fn shared(&self, space: &str, class: &str, name: &str, types: &[&str], args: &mut [P]) -> Option<P> {
        self.a.call(self.a.method(self.a.class(space, class)?, name, types)?, null_mut(), args)
    }

    pub fn string(&self, o: P, name: &str) -> Option<String> {
        self.a.read(self.get(o, name)?)
    }

    pub fn name(&self, o: P) -> Option<String> {
        self.string(o, "name").or_else(|| {
            let p = self.a.inner("UnityEngine.Object::GetName(UnityEngine.Object)")?;
            self.a.read(unsafe { std::mem::transmute::<P, unsafe extern "C" fn(P) -> P>(p)(o) })
        })
    }

    /// Поле с предметом внутри.
    pub fn inside(&self, o: P, name: &str) -> Option<P> {
        let f = self.a.field(self.class_of(o), name)?;
        let mut p: P = null_mut();
        unsafe { (self.a.field_get_value)(o, f, ptr(&mut p)) };
        (!p.is_null()).then_some(p)
    }

    // ── Время и сцены ──

    pub fn speed(&self) -> Option<f32> {
        if let Some(r) = self.time[0].and_then(|m| self.a.call(m, null_mut(), &mut [])) {
            return self.a.unbox(r);
        }
        self.inner_time[0].map(|p| unsafe { std::mem::transmute::<P, unsafe extern "C" fn() -> f32>(p)() })
    }

    pub fn set_speed(&self, mut v: f32) {
        if let Some(m) = self.time[1] {
            self.a.call(m, null_mut(), &mut [ptr(&mut v)]);
        } else if let Some(p) = self.inner_time[1] {
            unsafe { std::mem::transmute::<P, unsafe extern "C" fn(f32)>(p)(v) }
        }
    }

    /// Игра без фокуса обычно замирает, а человек в это время смотрит в программу.
    pub fn background(&self) {
        let mut on = 1u8;
        if self.shared("UnityEngine", "Application", "set_runInBackground", &["System.Boolean"], &mut [ptr(&mut on)]).is_none() {
            if let Some(p) = self.a.inner("UnityEngine.Application::set_runInBackground(System.Boolean)") {
                unsafe { std::mem::transmute::<P, unsafe extern "C" fn(bool)>(p)(true) }
            }
        }
    }

    pub fn scene(&self) -> String {
        let read = || {
            let s = self.shared("UnityEngine.SceneManagement", "SceneManager", "GetActiveScene", &[], &mut [])?;
            if s.is_null() {
                return None;
            }
            // Внутри сцены только её номер. Методы самой сцены не зовём: у структур разные
            // версии движка ждут разный адрес, а этим функциям нужен просто номер
            let mut id: i32 = self.a.unbox(s)?;
            if let Some(m) = self.a.method(self.class_of(s), "GetNameInternal", &["System.Int32"]) {
                return self.a.read(self.a.call(m, null_mut(), &mut [ptr(&mut id)])?);
            }
            let p = self.a.inner("UnityEngine.SceneManagement.Scene::GetNameInternal(System.Int32)")?;
            self.a.read(unsafe { std::mem::transmute::<P, unsafe extern "C" fn(i32) -> P>(p)(id) })
        };
        read().unwrap_or_default()
    }

    pub fn load(&self, scene: &str) {
        let s = self.a.string(scene);
        self.shared("UnityEngine.SceneManagement", "SceneManager", "LoadScene", &["System.String"], &mut [s]);
    }

    pub fn scenes(&self) -> Vec<String> {
        let space = "UnityEngine.SceneManagement";
        let count = self.shared(space, "SceneManager", "get_sceneCountInBuildSettings", &[], &mut []).and_then(|o| self.a.unbox::<i32>(o)).or_else(|| {
            let p = self.a.inner("UnityEngine.SceneManagement.SceneManager::get_sceneCountInBuildSettings()")?;
            Some(unsafe { std::mem::transmute::<P, unsafe extern "C" fn() -> i32>(p)() })
        });
        let path = |mut i: i32| {
            let r = self.shared(space, "SceneUtility", "GetScenePathByBuildIndex", &["System.Int32"], &mut [ptr(&mut i)]).or_else(|| {
                let p = self.a.inner("UnityEngine.SceneManagement.SceneUtility::GetScenePathByBuildIndex(System.Int32)")?;
                Some(unsafe { std::mem::transmute::<P, unsafe extern "C" fn(i32) -> P>(p)(i) })
            })?;
            let s = self.a.read(r)?;
            let s = s.rsplit('/').next()?;
            Some(s.strip_suffix(".unity").unwrap_or(s).to_string())
        };
        (0..count.unwrap_or(0).clamp(0, 2000)).filter_map(path).collect()
    }
}
