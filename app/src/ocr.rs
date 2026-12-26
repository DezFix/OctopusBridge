//! Чтение текста с картинок: загрузка языков и одна открытая сеть на всю программу.

use ob_core::ocr::{self, Eye, Found, Pic};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, State};

type Out<T> = Result<T, String>;

pub struct Reader {
    dir: PathBuf,
    /// Последний язык остаётся открытым: на каждую картинку сеть заново не читаем.
    eye: Mutex<Option<(String, Arc<Eye>)>>,
    busy: AtomicBool,
    stop: AtomicBool,
}

impl Reader {
    pub fn new(dir: PathBuf) -> Arc<Reader> {
        Arc::new(Reader { dir, eye: Mutex::default(), busy: AtomicBool::new(false), stop: AtomicBool::new(false) })
    }

    pub fn eye(&self, lang: &str) -> Out<Arc<Eye>> {
        let mut now = self.eye.lock().unwrap();
        if let Some((l, e)) = &*now {
            if l == lang {
                return Ok(e.clone());
            }
        }
        // Прежний язык отпускаем до загрузки нового: вместе они занимают вдвое больше памяти
        *now = None;
        let e = Arc::new(Eye::open(&self.dir, lang)?);
        *now = Some((lang.into(), e.clone()));
        Ok(e)
    }
}

/// Языки и сколько байт для каждого ещё скачать.
#[tauri::command(async)]
pub fn ocr_langs(r: State<Arc<Reader>>) -> Vec<(&'static str, u64)> {
    ocr::langs(&r.dir)
}

#[tauri::command(async)]
pub fn ocr_get(r: State<Arc<Reader>>, handle: AppHandle, lang: String) -> Out<()> {
    if r.busy.swap(true, Relaxed) {
        return Err("Другой язык уже скачивается.".into());
    }
    r.stop.store(false, Relaxed);
    let all = ocr::langs(&r.dir).into_iter().find(|l| l.0 == lang).map_or(0, |l| l.1).max(1);
    let shown = AtomicU64::new(u64::MAX);
    let done = ocr::download(&r.dir, &lang, &r.stop, &|n| {
        let p = (n * 100 / all).min(100);
        if shown.swap(p, Relaxed) != p {
            let _ = handle.emit_to("main", "ocr", p);
        }
    });
    r.busy.store(false, Relaxed);
    done
}

#[tauri::command(async)]
pub fn ocr_stop(r: State<Arc<Reader>>) {
    r.stop.store(true, Relaxed);
}

/// Прочитать текст с картинки. Точки приходят телом запроса, по четыре байта, размер в заголовках.
#[tauri::command(async)]
pub fn ocr(r: State<Arc<Reader>>, request: tauri::ipc::Request) -> Out<Vec<Found>> {
    let n = |k| crate::head(&request, k).parse::<usize>().unwrap_or(0);
    let (w, h, px) = (n("x-w"), n("x-h"), crate::raw(&request)?);
    if w.checked_mul(h).and_then(|n| n.checked_mul(4)) != Some(px.len()) {
        return Err("Картинка не дошла до программы.".into());
    }
    r.eye(&crate::head(&request, "x-lang"))?.see(&Pic { w, h, px, bgr: false })
}
