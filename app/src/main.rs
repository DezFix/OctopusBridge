#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Окно программы: команды для интерфейса, запуск игр, окно Twine.

mod clip;
mod games;
mod ocr;
mod page;
mod screen;
mod sensors;
mod update;

use games::{App, Look, Settings};
use ob_core::{saves::{Field, Slot}, share::Plan};
use screen::Screen;
use ob_core::project::{Person, Status};
use ob_core::translate::{self, Provider};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::ipc::Invoke;
use tauri::{Manager, State};
use tauri_plugin_opener::OpenerExt;

type Out<T> = Result<T, String>;
type A<'a> = State<'a, Arc<App>>;

#[tauri::command(async)]
fn library(app: A) -> Value {
    app.library()
}

#[tauri::command(async)]
fn add(app: A, path: String) -> Out<String> {
    app.add(&PathBuf::from(path))
}

#[tauri::command(async)]
fn forget(app: A, id: String) -> Out<()> {
    app.forget(&id)
}

#[tauri::command(async)]
fn clean(app: A) -> Out<()> {
    app.clean()
}

#[tauri::command(async)]
fn open(app: A, id: String) -> Out<Value> {
    let g = app.open(&id)?;
    Ok(json!({"name": g.game.name, "label": g.game.label, "engine": g.game.engine.key(), "root": g.game.root}))
}

#[tauri::command(async)]
fn status(app: A, id: String, want: String) -> Out<Value> {
    Ok(app.open(&id)?.status(&want))
}

/// Языки, вложенные автором, и тот, с которого переводим.
#[tauri::command(async)]
fn langs(app: A, id: String) -> Out<Value> {
    let g = app.open(&id)?;
    Ok(json!({"list": g.langs(), "from": g.from(), "font": g.font()}))
}

#[tauri::command(async)]
fn set_from(app: A, id: String, code: String) -> Out<()> {
    app.open(&id)?.set_from(&code)
}

#[tauri::command(async)]
fn set_font(app: A, id: String, mode: String, file: Option<PathBuf>) -> Out<Option<String>> {
    app.open(&id)?.set_font(&mode, file.as_deref())
}

#[tauri::command(async)]
fn scan(app: A, id: String) -> Out<usize> {
    app.open(&id)?.scan()
}

#[tauri::command(async)]
fn translate_all(app: A, id: String) -> Out<()> {
    app.open(&id)?.translate_all()
}

#[tauri::command(async)]
fn cancel(app: A, id: String) -> Out<()> {
    app.open(&id)?.cancel();
    Ok(())
}

#[tauri::command(async)]
fn rows(app: A, id: String, look: Look, from: usize, count: usize) -> Out<Value> {
    Ok(app.open(&id)?.rows(&look, from, count))
}

/// Замена в показанных строках: сколько изменится и сколько потеряло бы коды игры.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
fn replace(app: A, id: String, look: Look, what: String, to: String, case: bool, word: bool, dry: bool) -> Out<(usize, usize)> {
    app.open(&id)?.replace(&look, &what, &to, case, word, dry)
}

#[tauri::command(async)]
fn replace_undo(app: A, id: String) -> Out<usize> {
    app.open(&id)?.replace_undo()
}

/// Сколько уйдёт платному переводчику и сколько это примерно стоит.
#[tauri::command(async)]
fn cost(app: A, id: String, again: bool, who: Option<String>) -> Out<Value> {
    app.open(&id)?.cost(again, who.as_deref())
}

#[tauri::command(async)]
fn share_save(app: A, id: String, path: PathBuf) -> Out<usize> {
    app.open(&id)?.share_save(&path)
}

#[tauri::command(async)]
fn share_load(app: A, id: String, path: PathBuf, own: bool, dry: bool) -> Out<Plan> {
    app.open(&id)?.share_load(&path, own, dry)
}

/// Слова этой игры и те, что программа нашла в тексте.
#[tauri::command(async)]
fn terms(app: A, id: String) -> Out<Value> {
    Ok(app.open(&id)?.terms())
}

#[tauri::command(async)]
fn set_terms(app: A, id: String, list: Vec<(String, String)>) -> Out<()> {
    app.open(&id)?.set_terms(list)
}

/// Файлы сохранений игры.
#[tauri::command(async)]
fn slots(app: A, id: String) -> Out<Vec<Slot>> {
    Ok(app.open(&id)?.slots())
}

#[tauri::command(async)]
fn slot(app: A, id: String, slot: String) -> Out<Vec<Field>> {
    app.open(&id)?.slot(&slot)
}

#[tauri::command(async)]
fn slot_set(app: A, id: String, slot: String, what: String, old: Value, new: Value) -> Out<()> {
    app.open(&id)?.slot_set(&slot, &what, &old, &new)
}

#[tauri::command(async)]
fn slot_restore(app: A, id: String, slot: String) -> Out<()> {
    app.open(&id)?.slot_restore(&slot)
}

#[tauri::command(async)]
fn doctor(app: A, id: String) -> Out<Value> {
    app.open(&id)?.doctor()
}

#[tauri::command(async)]
fn reinstall(app: A, id: String) -> Out<()> {
    app.open(&id)?.reinstall()
}

#[tauri::command(async)]
fn set_locale(app: A, id: String, to: String) -> Out<()> {
    app.open(&id)?.set_locale(&to)
}

/// Окна, которые можно переводить с экрана.
#[tauri::command(async)]
fn screen_windows() -> Vec<screen::Window> {
    screen::windows()
}

#[tauri::command(async)]
fn screen_start(app: A, screen: State<Screen>, handle: tauri::AppHandle, window: isize, lang: String) -> Out<()> {
    screen.start(&handle, app.inner().clone(), window, lang)
}

#[tauri::command(async)]
fn screen_stop(screen: State<Screen>) {
    screen.stop()
}

#[tauri::command(async)]
fn screen_state(screen: State<Screen>) -> screen::State {
    screen.state()
}

#[tauri::command(async)]
fn edit(app: A, id: String, row: usize, text: String) -> Out<Status> {
    app.open(&id)?.edit(row, text)
}

#[tauri::command(async)]
fn translate_row(app: A, id: String, row: usize) -> Out<()> {
    app.open(&id)?.translate_row(row)
}

/// Перевести заново подозрительные строки или все реплики одного героя.
#[tauri::command(async)]
fn translate_again(app: A, id: String, who: Option<String>) -> Out<usize> {
    app.open(&id)?.translate_again(who.as_deref())
}

/// Герои игры, их карточки и указания для ИИ.
#[tauri::command(async)]
fn cast(app: A, id: String) -> Out<Value> {
    Ok(app.open(&id)?.cast())
}

#[tauri::command(async)]
fn set_person(app: A, id: String, person: Person) -> Out<()> {
    app.open(&id)?.set_person(person)
}

#[tauri::command(async)]
fn set_brief(app: A, id: String, text: String) -> Out<()> {
    app.open(&id)?.set_brief(text)
}

#[tauri::command(async)]
fn memory_size(app: A) -> usize {
    app.memory(|m| m.len())
}

#[tauri::command(async)]
fn memory_clear(app: A) -> Out<()> {
    app.memory(|m| m.clear())
}

#[tauri::command(async)]
fn play(app: A, handle: tauri::AppHandle, id: String) -> Out<()> {
    app.open(&id)?.play(&handle)
}

#[tauri::command(async)]
fn cheat(app: A, id: String, cmd: Value) -> Out<()> {
    app.open(&id)?.cheat(cmd)
}

#[tauri::command(async)]
fn set_shown(app: A, id: String, on: bool) -> Out<()> {
    app.open(&id)?.set_shown(on)
}

#[tauri::command(async)]
fn set_mouse(app: A, id: String, on: bool) -> Out<()> {
    app.open(&id)?.set_mouse(on)
}

/// Готовые слова меню для языка перевода.
#[tauri::command(async)]
fn ready_words(target: String) -> Vec<(String, String)> {
    ob_core::words::ready(&target)
}

#[tauri::command(async)]
fn words_load(path: PathBuf) -> Out<Vec<(String, String)>> {
    let list = ob_core::words::parse(&ob_core::files::read_text(&path)?);
    if list.is_empty() { Err("В файле нет пар «слово = перевод».".into()) } else { Ok(list) }
}

#[tauri::command(async)]
fn words_save(path: PathBuf, list: Vec<(String, String)>) -> Out<()> {
    ob_core::files::atomic_write(&path, ob_core::words::text(&list).as_bytes())
}

#[tauri::command(async)]
fn export(app: A, id: String) -> Out<String> {
    app.open(&id)?.export()
}

#[tauri::command(async)]
fn saves(app: A, id: String) -> Out<Vec<String>> {
    Ok(app.open(&id)?.saves())
}

#[tauri::command(async)]
fn save_restore(app: A, id: String, name: String) -> Out<()> {
    app.open(&id)?.save_restore(&name)
}

#[tauri::command(async)]
fn show_folder(app: A, handle: tauri::AppHandle, id: String) -> Out<()> {
    let g = app.open(&id)?;
    handle.opener().reveal_item_in_dir(&g.game.start).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn counts(app: A, id: String) -> Out<(usize, usize)> {
    Ok(app.open(&id)?.counts())
}

#[tauri::command(async)]
fn places(app: A, id: String) -> Out<Vec<(String, usize, usize)>> {
    Ok(app.open(&id)?.places())
}

#[tauri::command(async)]
fn lookup(app: A, id: String, list: Vec<String>) -> Out<Vec<Option<String>>> {
    Ok(app.open(&id)?.lookup(&list))
}

#[tauri::command(async)]
fn files(app: A, id: String) -> Out<Vec<ob_core::assets::Item>> {
    Ok(app.open(&id)?.files())
}

/// Начало текстового файла: огромный целиком окно не потянет.
#[tauri::command(async)]
fn file_text(app: A, id: String, path: String, pack: Option<String>) -> Out<String> {
    let mut d = app.open(&id)?.assets().read(&path, pack.as_deref())?;
    d.truncate(200_000);
    Ok(String::from_utf8_lossy(&d).into_owned())
}

#[tauri::command(async)]
fn files_save(app: A, id: String, items: Vec<(String, Option<String>)>, to: PathBuf) -> Out<usize> {
    app.open(&id)?.files_save(&items, &to)
}

#[tauri::command(async)]
fn file_replace(app: A, id: String, path: String, pack: Option<String>, from: PathBuf) -> Out<()> {
    let d = std::fs::read(&from).map_err(|e| format!("Не удалось прочитать {}: {e}", from.display()))?;
    app.open(&id)?.assets().replace(&path, pack.as_deref(), d)
}

#[tauri::command(async)]
fn file_restore(app: A, id: String, path: String) -> Out<()> {
    app.open(&id)?.assets().restore(&path)
}

#[tauri::command(async)]
fn movie(app: A, id: String, path: String, pack: Option<String>) -> Out<Value> {
    let m = app.open(&id)?.movie(&path, pack.as_deref(), true)?;
    let m = m.lock().unwrap();
    Ok(json!({"w": m.width, "h": m.height, "fps": m.fps, "frames": m.frames(), "sound": !m.sound.is_empty()}))
}

#[tauri::command(async)]
fn file_open(app: A, handle: tauri::AppHandle, id: String, path: String, pack: Option<String>) -> Out<()> {
    let p = app.open(&id)?.outside(&path, pack.as_deref())?;
    handle.opener().open_path(p.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn file_show(app: A, handle: tauri::AppHandle, id: String, path: String, pack: Option<String>) -> Out<()> {
    let p = app.open(&id)?.assets().on_disk(&path, pack.as_deref());
    handle.opener().reveal_item_in_dir(p).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn maps(app: A, id: String) -> Out<Vec<Value>> {
    app.open(&id)?.maps()
}

#[tauri::command(async)]
fn map(app: A, id: String, map: u32) -> Out<Value> {
    app.open(&id)?.map(map)
}

#[tauri::command(async)]
fn names(app: A, id: String) -> Out<Value> {
    app.open(&id)?.names()
}

#[tauri::command(async)]
fn event_save(app: A, id: String, map: u32, index: usize, event: Value) -> Out<()> {
    app.open(&id)?.event_save(map, index, event)
}

#[tauri::command(async)]
fn event_restore(app: A, id: String, map: u32) -> Out<()> {
    app.open(&id)?.event_restore(map)
}

/// Языки, с которых Windows умеет читать картинки: код и название.
#[tauri::command(async)]
fn ocr_langs() -> Vec<(String, String)> {
    ocr::langs()
}

/// Где в Windows добавляют языки.
#[tauri::command(async)]
fn ocr_setup(handle: tauri::AppHandle) -> Out<()> {
    handle.opener().open_url("ms-settings:regionlanguage", None::<&str>).map_err(|e| e.to_string())
}

fn raw<'a>(r: &'a tauri::ipc::Request) -> Out<&'a [u8]> {
    match r.body() {
        tauri::ipc::InvokeBody::Raw(d) => Ok(d),
        _ => Err("Картинка не дошла до программы.".into()),
    }
}

fn head(r: &tauri::ipc::Request, name: &str) -> String {
    r.headers().get(name).and_then(|v| v.to_str().ok()).map(page::decode).unwrap_or_default()
}

/// Прочитать текст с картинки. Сама картинка приходит телом запроса.
#[tauri::command(async)]
fn ocr(request: tauri::ipc::Request) -> Out<Vec<ocr::Line>> {
    ocr::read(raw(&request)?, &head(&request, "x-lang"))
}

#[tauri::command(async)]
fn phrases(app: A, id: String, list: Vec<String>) -> Out<(Vec<Option<String>>, Option<String>)> {
    app.open(&id)?.phrases(&list)
}

/// Записать в игру перерисованную картинку.
#[tauri::command(async)]
fn picture_save(app: A, request: tauri::ipc::Request) -> Out<()> {
    let pack = Some(head(&request, "x-pack")).filter(|p| !p.is_empty());
    app.open(&head(&request, "x-id"))?.assets().replace(&head(&request, "x-path"), pack.as_deref(), raw(&request)?.to_vec())
}

#[tauri::command(async)]
fn guard(app: A, id: String, again: bool) -> Out<std::sync::Arc<ob_core::guard::Report>> {
    Ok(app.open(&id)?.guard(again))
}

/// Страница Windows с доступом к камере или микрофону. Обычные программы там
/// выключаются только все сразу, поэтому решает человек.
#[tauri::command(async)]
fn sensor_setup(handle: tauri::AppHandle, what: String) -> Out<()> {
    let page = if what == "camera" { "ms-settings:privacy-webcam" } else { "ms-settings:privacy-microphone" };
    handle.opener().open_url(page, None::<&str>).map_err(|e| e.to_string())
}

/// Текст из буфера обмена. Браузерный способ каждый раз спрашивает разрешение.
#[tauri::command(async)]
fn paste() -> String {
    clip::text().unwrap_or_default()
}

#[tauri::command(async)]
fn settings(app: A) -> Value {
    let mut v = serde_json::to_value(app.settings()).unwrap_or_default();
    // Сам ключ интерфейсу не отдаём, только есть он или нет
    v["has_key"] = games::ai_key(&app.settings().ai_url).is_some().into();
    v["has_deepl"] = games::ai_key(games::DEEPL).is_some().into();
    v["spent"] = json!(translate::spent());
    v
}

#[tauri::command(async)]
fn set_settings(app: A, value: Settings) -> Out<()> {
    app.set_settings(value)
}

#[tauri::command(async)]
fn set_key(app: A, key: String, deepl: bool) -> Out<()> {
    let url = if deepl { games::DEEPL.to_string() } else { app.settings().ai_url };
    games::set_ai_key(&url, key.trim())
}

#[tauri::command(async)]
fn ai_models(app: A) -> Out<Vec<String>> {
    let url = app.settings().ai_url;
    translate::models(&url, &games::ai_key(&url).unwrap_or_default())
}

/// Проверка переводчика на безобидной строке.
#[tauri::command(async)]
fn check(app: A, provider: Provider) -> Out<String> {
    let mut cfg = app.config();
    cfg.provider = provider;
    let got = std::sync::Mutex::new(String::new());
    let e = translate::run("twine", &["The door is open.".into()], &[], &cfg, &Default::default(), &|v| {
        if let Some((_, s)) = v.into_iter().next() {
            *got.lock().unwrap() = s;
        }
    });
    let s = got.into_inner().unwrap();
    if s.is_empty() { Err(e.unwrap_or_else(|| "Переводчик не ответил.".into())) } else { Ok(s) }
}

/// Окно игры это чужой код: командами программы ему пользоваться нельзя.
fn main_only(commands: impl Fn(Invoke<tauri::Wry>) -> bool) -> impl Fn(Invoke<tauri::Wry>) -> bool {
    move |invoke| {
        if invoke.message.webview_ref().label() != "main" {
            invoke.resolver.reject("Нет доступа");
            return true;
        }
        commands(invoke)
    }
}

fn main() {
    // Проверка смены языка: программа запускает сама себя и смотрит, что вышло
    if std::env::args().nth(1).as_deref() == Some(games::ASK_PAGE) {
        std::process::exit(ob_core::locale::own() as i32);
    }
    let commands = main_only(tauri::generate_handler![
        library, add, forget, clean, open, status, langs, set_from, set_font, scan, translate_all, cancel, rows, edit, translate_row, translate_again, cast, set_person, set_brief, memory_size, memory_clear, play, cheat,
        set_shown, set_mouse, ready_words, words_load, words_save, export, saves, save_restore, show_folder, settings, set_settings, set_key, ai_models, check,
        places, counts, lookup, files, file_text, files_save, file_replace, file_restore, file_show, maps, map, names, event_save, event_restore, paste,
        ocr_langs, ocr_setup, ocr, phrases, picture_save, movie, file_open, guard, sensor_setup,
        replace, replace_undo, cost, share_save, share_load, terms, set_terms, slots, slot, slot_set, slot_restore, doctor, reinstall, set_locale,
        screen_windows, screen_start, screen_stop, screen_state,
        update::update_check, update::update_ready, update::update_install, update::update_stop
    ]);
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let app_state = App::new(app.path().app_config_dir()?, app.path().app_local_data_dir()?)?;
            app.manage(app_state);
            app.manage(update::Updater::new()?);
            app.manage(Screen::default());
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol("obgame", |ctx, req, answer| {
            let app = ctx.app_handle().state::<Arc<App>>().inner().clone();
            let label = ctx.webview_label().to_string();
            std::thread::spawn(move || answer.respond(page::serve(&app, &label, &req)));
        })
        .register_asynchronous_uri_scheme_protocol("obfile", |ctx, req, answer| {
            let app = ctx.app_handle().state::<Arc<App>>().inner().clone();
            let main = ctx.webview_label() == "main";
            std::thread::spawn(move || answer.respond(page::asset(&app, main, &req)));
        })
        .invoke_handler(commands)
        .on_window_event(|w, e| {
            if matches!(e, tauri::WindowEvent::Destroyed) {
                if w.label() == "main" {
                    screen::close(w.app_handle());
                    w.app_handle().exit(0);
                } else {
                    w.state::<Arc<App>>().window_closed(w.label());
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("Не удалось запустить программу")
        .run(|h, e| {
            if let tauri::RunEvent::Exit = e {
                h.state::<Arc<App>>().shutdown();
                h.state::<update::Updater>().relaunch();
            }
        });
}
