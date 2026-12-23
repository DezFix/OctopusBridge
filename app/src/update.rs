//! Обновление программы: проверка, загрузка с ходом дела, перезапуск новой версией.

use crate::games::App;
use ob_core::update::{self, Release};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};

type Out<T> = Result<T, String>;

pub struct Updater {
    /// Путь узнаём при запуске: после подмены Windows может назвать уже старый файл.
    exe: PathBuf,
    found: Mutex<Option<Release>>,
    busy: AtomicBool,
    stop: AtomicBool,
    restart: AtomicBool,
}

impl Updater {
    pub fn new() -> Out<Self> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let old = exe.clone();
        std::thread::spawn(move || {
            // Прежняя версия ещё может закрываться
            for _ in 0..20 {
                if update::clean(&old) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        });
        Ok(Updater { exe, found: Mutex::default(), busy: AtomicBool::new(false), stop: AtomicBool::new(false), restart: AtomicBool::new(false) })
    }

    /// Программа закрылась и всё сохранила: запускаем новую. Не вышло, значит возвращаем прежнюю.
    pub fn relaunch(&self) {
        if self.restart.load(Relaxed) && std::process::Command::new(&self.exe).spawn().is_err() && update::undo(&self.exe).is_ok() {
            let _ = std::process::Command::new(&self.exe).spawn();
        }
    }

    fn install(&self, h: &AppHandle, app: &App, r: &Release) -> Out<()> {
        app.idle()?;
        let shown = AtomicU64::new(u64::MAX);
        update::download(r, &self.exe, &self.stop, &|n| {
            let p = n * 100 / r.size;
            if shown.swap(p, Relaxed) != p {
                let _ = h.emit_to("main", "update", p);
            }
        })?;
        // Пока качали, могла запуститься игра
        app.idle()?;
        update::swap(&self.exe)
    }
}

#[tauri::command(async)]
pub fn update_check(up: State<Updater>, handle: AppHandle, russian: bool) -> Out<Option<Value>> {
    let now = handle.package_info().version.to_string();
    let r = update::check(&now)?;
    let v = r.as_ref().map(|r| {
        json!({"version": r.version, "size": r.size, "notes": update::notes(r, &now, russian),
               "page": format!("https://github.com/DezFix/OctopusBridge/releases/tag/{}", r.tag)})
    });
    *up.found.lock().unwrap() = r;
    Ok(v)
}

/// Можно ли обновиться прямо сейчас.
#[tauri::command(async)]
pub fn update_ready(app: State<Arc<App>>) -> Out<()> {
    app.idle()
}

#[tauri::command(async)]
pub fn update_install(up: State<Updater>, app: State<Arc<App>>, handle: AppHandle) -> Out<()> {
    let r = up.found.lock().unwrap().clone().ok_or("Новой версии нет.")?;
    if up.busy.swap(true, Relaxed) {
        return Err("Обновление уже скачивается.".into());
    }
    up.stop.store(false, Relaxed);
    let done = up.install(&handle, &app, &r);
    up.busy.store(false, Relaxed);
    done?;
    up.restart.store(true, Relaxed);
    handle.exit(0);
    Ok(())
}

#[tauri::command(async)]
pub fn update_stop(up: State<Updater>) {
    up.stop.store(true, Relaxed);
}
