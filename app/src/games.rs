//! Библиотека игр и всё, что происходит с открытой игрой.

use ob_core::bridge::{Server, Session};
use ob_core::detect::{detect, Engine, Game};
use ob_core::memory::{self, Memory};
use ob_core::project::{Entry, Person, Project, Stats, Status};
use ob_core::translate::{self, Config, Provider};
use ob_core::assets::{self, Assets};
use ob_core::lang::{self, Own};
use ob_core::tongues::{self, Tongues};
use ob_core::video::Movie;
use ob_core::doctor::{self, Check};
use ob_core::saves;
use ob_core::share::{self, Pack, Plan};
use ob_core::terms::{self, Term};
use ob_core::{files, font, godot, guard, kirikiri, packed, launch, locale, mask, renpy, rgss, rm2k, rpgm, twine, tyrano, unity, unreal, virus, wolf, world, Found};
use crate::sensors;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use ob_core::copies;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::{mpsc, Arc, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{WebviewUrl, WebviewWindowBuilder};

type Out<T> = Result<T, String>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub provider: Provider,
    pub source: String,
    pub target: String,
    pub ai_url: String,
    pub ai_model: String,
    /// Настройки сохранены уже после появления режима «Авто».
    pub auto_known: bool,
    pub glossary: Vec<(String, String)>,
    /// Пункты меню из готового набора.
    pub ready_words: bool,
    /// Открывать игры в окне, если движок это позволяет.
    pub windowed: bool,
    /// Искать новую версию программы при запуске.
    pub updates: bool,
    /// Брать переводы из других игр.
    pub memory: bool,
    /// Цена миллиона токенов в долларах, отправка и ответ. Ключ: сервер и модель.
    pub ai_prices: HashMap<String, (f64, f64)>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            provider: Provider::Auto,
            source: "auto".into(),
            target: "ru".into(),
            ai_url: "https://api.deepseek.com/v1".into(),
            ai_model: "deepseek-chat".into(),
            auto_known: true,
            glossary: vec![],
            ready_words: true,
            windowed: true,
            updates: true,
            memory: true,
            ai_prices: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Item {
    game: Game,
    /// Название на языке перевода.
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    stats: Stats2,
    /// Перевод убран из игры по просьбе человека.
    #[serde(default)]
    hidden: bool,
    /// Мышь в играх на Wolf RPG.
    #[serde(default)]
    mouse: bool,
    /// Автосохранения в играх на RPG Maker MV и MZ.
    #[serde(default)]
    auto: bool,
    /// Язык Windows, который увидит игра: пусто сам, `off` как есть, иначе код языка.
    #[serde(default)]
    locale: String,
}

/// Счётчики для главного меню, чтобы не читать файлы всех игр.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
struct Stats2 {
    total: usize,
    done: usize,
    skipped: usize,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    settings: Settings,
    games: Vec<Item>,
}

pub struct App {
    file: PathBuf,
    local: PathBuf,
    saved: Mutex<Saved>,
    open: Mutex<HashMap<String, Arc<Open>>>,
    server: Server,
    /// Память переводов нынешнего языка.
    memory: Mutex<Option<(String, Memory)>>,
}

fn key_entry(url: &str) -> Out<keyring::Entry> {
    keyring::Entry::new("OctopusBridge", &format!("ai:{}", translate::host(url))).map_err(|e| e.to_string())
}

/// Под этим адресом лежит ключ DeepL: у платного и бесплатного он один.
pub const DEEPL: &str = "https://api.deepl.com";

/// Ключ именно этого сервиса: ключ от одного нельзя отправить другому.
pub fn ai_key(url: &str) -> Option<String> {
    key_entry(url).ok()?.get_password().ok()
}

/// Первые сборки хранили один ключ на всех. Отдаём его выбранному сервису.
fn move_old_key(url: &str) {
    let Ok(old) = keyring::Entry::new("OctopusBridge", "ai") else { return };
    if let Ok(k) = old.get_password() {
        if ai_key(url).is_some() || set_ai_key(url, &k).is_ok() {
            let _ = old.delete_credential();
        }
    }
}

/// Ключ лежит в хранилище паролей Windows, а не в файле настроек.
pub fn set_ai_key(url: &str, k: &str) -> Out<()> {
    let e = key_entry(url)?;
    if k.is_empty() {
        match e.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    } else {
        e.set_password(k).map_err(|e| e.to_string())
    }
}

/// Игра удалена. Если не видно всего диска, его просто отключили, и игра на месте.
fn gone(start: &Path) -> bool {
    !start.exists() && start.ancestors().last().is_some_and(Path::exists)
}

impl App {
    pub fn new(config: PathBuf, local: PathBuf) -> Out<Arc<Self>> {
        let file = config.join("settings.json");
        let mut saved = match files::read_text(&file) {
            Ok(t) => serde_json::from_str(&t).unwrap_or_else(|_| {
                // Испорченные настройки откладываем в сторону, а не теряем
                let _ = std::fs::rename(&file, file.with_extension("broken.json"));
                Saved::default()
            }),
            Err(_) => Saved::default(),
        };
        if !saved.settings.auto_known {
            // «Авто» перебирает и прежний выбор тоже. ИИ человек выбрал сам, его не трогаем
            if saved.settings.provider != Provider::Ai {
                saved.settings.provider = Provider::Auto;
            }
            saved.settings.auto_known = true;
        }
        move_old_key(&saved.settings.ai_url);
        let server = Server::start().map_err(|e| e.to_string())?;
        Ok(Arc::new(App { file, local, saved: Mutex::new(saved), open: Mutex::default(), server, memory: Mutex::default() }))
    }

    fn change<T>(&self, f: impl FnOnce(&mut Saved) -> T) -> Out<T> {
        let mut s = self.saved.lock().unwrap();
        let r = f(&mut s);
        files::atomic_write(&self.file, &serde_json::to_vec_pretty(&*s).map_err(|e| e.to_string())?)?;
        Ok(r)
    }

    pub fn settings(&self) -> Settings {
        self.saved.lock().unwrap().settings.clone()
    }

    pub fn set_settings(&self, v: Settings) -> Out<()> {
        if self.settings().target != v.target {
            // У каждого языка свой файл: открытые игры надо перечитать
            let mut open = self.open.lock().unwrap();
            if open.values().any(|g| g.busy.load(Relaxed) || g.live().is_some()) {
                return Err("Закройте игру и дождитесь конца перевода, чтобы сменить язык.".into());
            }
            open.clear();
        }
        self.change(|s| s.settings = v)
    }

    pub fn memory<T>(&self, f: impl FnOnce(&mut Memory) -> T) -> T {
        let target = self.settings().target;
        let mut m = self.memory.lock().unwrap();
        if m.as_ref().is_none_or(|x| x.0 != target) {
            *m = Some((target.clone(), Memory::load(&self.local.join("memory"), &target)));
        }
        f(&mut m.as_mut().unwrap().1)
    }

    pub fn config(&self) -> Config {
        let s = self.settings();
        Config {
            ai_key: if s.provider == Provider::Ai { ai_key(&s.ai_url).unwrap_or_default() } else { String::new() },
            deepl_key: if s.provider == Provider::Deepl { ai_key(DEEPL).unwrap_or_default() } else { String::new() },
            provider: s.provider,
            source: s.source,
            target: s.target,
            ai_url: s.ai_url,
            ai_model: s.ai_model,
            glossary: s.glossary,
            ready: s.ready_words,
            ..Default::default()
        }
    }

    /// Перевод строк, которые не относятся ни к одной игре в списке: надписи с экрана.
    pub fn quick(&self, texts: &[String], source: &str, cancel: &AtomicBool) -> (Vec<(usize, String)>, Option<String>) {
        let cfg = Config { source: source.into(), ..self.config() };
        let got = Mutex::new(vec![]);
        let e = translate::run("twine", texts, &[], &cfg, cancel, &|v| got.lock().unwrap().extend(v));
        (got.into_inner().unwrap(), e)
    }

    /// Папка программы для своих данных.
    pub fn local(&self) -> &Path {
        &self.local
    }

    pub fn library(&self) -> Value {
        let list = self.saved.lock().unwrap().games.clone();
        list.iter()
            .map(|i| {
                json!({"id": i.game.start, "name": i.title.as_ref().unwrap_or(&i.game.name), "label": i.game.label, "engine": i.game.engine,
                       "stats": i.stats, "missing": !i.game.start.is_file(), "gone": gone(&i.game.start)})
            })
            .collect()
    }

    pub fn add(&self, path: &Path) -> Out<String> {
        let game = detect(path)?;
        let id = game.start.display().to_string();
        self.change(|s| {
            let old = s.games.iter().position(|i| i.game.start == game.start).map(|p| s.games.remove(p));
            let (stats, hidden, title, mouse, auto, locale) = old.map(|o| (o.stats, o.hidden, o.title, o.mouse, o.auto, o.locale)).unwrap_or_default();
            s.games.insert(0, Item { game, title, stats, hidden, mouse, auto, locale });
        })?;
        Ok(id)
    }

    /// Убрать из списка. Файлы игры и перевод остаются на месте.
    pub fn forget(&self, id: &str) -> Out<()> {
        if let Some(g) = self.open.lock().unwrap().get(id) {
            if g.busy.load(Relaxed) || g.live().is_some() {
                return Err("Сначала закройте игру и остановите перевод.".into());
            }
        }
        self.open.lock().unwrap().remove(id);
        self.change(|s| s.games.retain(|i| i.game.start != Path::new(id)))
    }

    /// Убрать из списка все игры, которых больше нет на диске.
    pub fn clean(&self) -> Out<()> {
        self.open.lock().unwrap().retain(|id, g| g.busy.load(Relaxed) || g.live().is_some() || !gone(Path::new(id)));
        self.change(|s| s.games.retain(|i| !gone(&i.game.start)))
    }

    pub fn open(self: &Arc<Self>, id: &str) -> Out<Arc<Open>> {
        let mut open = self.open.lock().unwrap();
        if let Some(g) = open.get(id) {
            return Ok(g.clone());
        }
        let (item, target) = {
            let s = self.saved.lock().unwrap();
            let i = s.games.iter().find(|i| i.game.start == Path::new(id)).cloned();
            (i.ok_or("Игры нет в списке.")?, s.settings.target.clone())
        };
        if !item.game.start.is_file() {
            return Err("Игра перемещена или удалена. Добавьте её заново.".into());
        }
        let project = Project::load(&item.game.root, item.game.engine.key(), &target)?;
        let g = Arc::new(Open {
            window: format!("game-{:016x}", hash(id)),
            game: item.game,
            project: Mutex::new(project),
            hidden: AtomicBool::new(item.hidden),
            mouse: AtomicBool::new(item.mouse),
            auto: AtomicBool::new(item.auto),
            locale: Mutex::new(item.locale),
            undo: Mutex::default(),
            met: AtomicU8::new(NEVER),
            app: Arc::downgrade(self),
            live: Mutex::default(),
            error: Mutex::default(),
            busy: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            assets: Mutex::default(),
            langs: OnceLock::new(), tongues: OnceLock::new(), guard: Mutex::new(None), movie: Mutex::new(None), exes: OnceLock::new(),
        });
        open.insert(id.into(), g.clone());
        Ok(g)
    }

    pub fn by_window(&self, label: &str) -> Option<(Arc<Open>, Arc<Session>)> {
        let g = self.open.lock().unwrap().values().find(|g| g.window == label)?.clone();
        let s = g.live()?;
        Some((g, s))
    }

    pub fn window_closed(&self, label: &str) {
        if let Some((g, _)) = self.by_window(label) {
            g.finish();
        }
    }

    /// Обновление перезапускает программу: посреди игры или перевода это нельзя.
    pub fn idle(&self) -> Out<()> {
        if self.open.lock().unwrap().values().any(|g| g.busy.load(Relaxed) || g.live().is_some()) {
            return Err("Сначала закройте игру и дождитесь конца перевода.".into());
        }
        Ok(())
    }

    /// Программу закрывают: сохраняем переводы и убираем из игр адрес моста.
    pub fn shutdown(&self) {
        let all: Vec<_> = self.open.lock().unwrap().values().cloned().collect();
        for g in all {
            g.cancel();
            if g.busy.load(Relaxed) || g.live().is_some() {
                let _ = g.save();
            }
            g.finish();
        }
    }
}

/// Имя папки профиля. Обычный Hasher не обещает одинаковый результат в новых версиях.
fn hash(s: &str) -> u64 {
    s.to_lowercase().bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

/// «Карта 012, выбор» и «Карта 012» это одно место.
fn group(place: &str) -> &str {
    place.split(", ").next().unwrap_or(place)
}

/// Какие строки таблицы показаны: поиск, отбор и место.
#[derive(Debug, Default, Deserialize)]
pub struct Look {
    query: String,
    filter: String,
    place: String,
}

impl Look {
    fn at(&self, p: &Project, e: &Entry) -> bool {
        let q = self.query.trim().to_lowercase();
        let ok = match self.filter.as_str() {
            "new" => matches!(e.status, Status::New | Status::Broken),
            "done" => matches!(e.status, Status::Done | Status::Edited),
            "edited" => e.status == Status::Edited,
            "skip" => e.status == Status::Skip,
            "bad" => p.flaw(e).is_some(),
            _ => true,
        };
        ok && (self.place.is_empty() || group(&e.place) == self.place) && (q.is_empty() || e.src.to_lowercase().contains(&q) || e.tr.to_lowercase().contains(&q))
    }
}

/// Насколько верим переводчику: платный не должен брать из памяти работу бесплатного.
fn rank(p: Provider) -> u8 {
    if matches!(p, Provider::Ai | Provider::Deepl) { memory::AI } else { memory::FREE }
}

/// Какой перевод из памяти годится для реплики героя `w`.
fn least(cfg: &Config, w: &str) -> u8 {
    // Перевод без карточки героя или указаний хуже нового: берём только правки человека
    if cfg.provider == Provider::Ai && (!cfg.brief.is_empty() || cfg.people.iter().any(|p| p.name == w)) { memory::HUMAN } else { rank(cfg.provider) }
}

pub fn price_key(s: &Settings) -> String {
    format!("{} {}", translate::host(&s.ai_url), s.ai_model)
}

const NO_LOCALE: &str = "Эта Windows не даёт сменить язык для одной игры. Игра запустится как обычно, вместо букв могут быть значки.";
/// С этим словом программа не открывает окно, а только говорит, какую кодировку видит.
pub const ASK_PAGE: &str = "--ob-code-page";

/// Сработает ли смена языка на этой Windows. Проверяем на себе, а не на игре.
fn locale_works() -> bool {
    static OK: OnceLock<bool> = OnceLock::new();
    *OK.get_or_init(|| {
        let to = if locale::own() == 932 { 1251 } else { 932 };
        let run = || -> Option<i32> { locale::spawn(std::process::Command::new(std::env::current_exe().ok()?).arg(ASK_PAGE), to).ok()?.wait().ok()?.code() };
        run() == Some(to as i32)
    })
}

fn windows_version() -> String {
    let key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    sensors::text(key, "CurrentBuildNumber").unwrap_or_default()
}

fn translate_name(p: &Project, v: &mut Value) {
    if let Some(e) = v.as_str().and_then(|s| p.find(s.trim())).map(|i| &p.entries[i]).filter(|e| e.live()) {
        *v = e.tr.clone().into();
    }
}

/// Чем кончился последний запуск: игру не запускали, ждём, вышла на связь, промолчала.
const NEVER: u8 = 0;
const WAITS: u8 = 1;
const MET: u8 = 2;
const SILENT: u8 = 3;

struct Live {
    token: String,
    session: Arc<Session>,
}

pub struct Open {
    pub game: Game,
    window: String,
    project: Mutex<Project>,
    hidden: AtomicBool,
    mouse: AtomicBool,
    auto: AtomicBool,
    locale: Mutex<String>,
    /// Строки до последней замены.
    undo: Mutex<Vec<Entry>>,
    met: AtomicU8,
    app: Weak<App>,
    live: Mutex<Option<Live>>,
    error: Mutex<Option<String>>,
    busy: AtomicBool,
    cancel: AtomicBool,
    assets: Mutex<Option<Arc<Assets>>>,
    /// Языки, вложенные автором. Считаем один раз: у Ren'Py ради них читаются архивы.
    langs: OnceLock<Vec<Own>>,
    /// Те из них, что лежат в файлах автора мимо движка.
    tongues: OnceLock<Tongues>,
    guard: Mutex<Option<Arc<Guard>>>,
    /// Ролик, который сейчас смотрят: кадры в нём идут подряд, открывать заново дорого.
    movie: Mutex<Option<(String, Arc<Mutex<Movie>>)>>,
    /// Программы игры: по ним ищем записи в журнале камеры и микрофона.
    exes: OnceLock<Vec<PathBuf>>,
}

/// Ответ проверки перед запуском.
#[derive(serde::Serialize)]
pub struct Guard {
    sign: String,
    rules: u32,
    /// Пусто, если антивирус эти же программы уже проверил, а изменились только наши правила.
    #[serde(flatten)]
    answer: Option<virus::Answer>,
    marks: Vec<guard::Mark>,
}

impl Open {
    fn app(&self) -> Out<Arc<App>> {
        self.app.upgrade().ok_or_else(|| "Программа закрывается.".into())
    }

    /// Имя игры для окна и файлов: из одних латинских букв и цифр.
    pub fn label(&self) -> &str {
        &self.window
    }

    fn live(&self) -> Option<Arc<Session>> {
        self.live.lock().unwrap().as_ref().map(|l| l.session.clone())
    }

    pub fn status(&self, want: &str) -> Value {
        let (stats, title, stale) = {
            let p = self.project.lock().unwrap();
            (p.stats(), self.title(&p), p.stale())
        };
        let live = self.live();
        json!({
            "title": title, "stale": stale, "service": translate::used(),
            "stats": stats, "busy": self.busy.load(Relaxed), "error": *self.error.lock().unwrap(),
            "hidden": self.hidden.load(Relaxed), "mouse": self.mouse.load(Relaxed), "auto": self.auto.load(Relaxed), "locale": *self.locale.lock().unwrap(), "undo": self.undo.lock().unwrap().len(), "running": live.is_some(),
            "connected": live.as_ref().is_some_and(|s| s.connected()),
            "sensors": self.sensors(),
            "state": live.map(|s| s.state(want))
        })
    }

    /// Проверка игры антивирусом и поиск самых опасных признаков в её коде.
    /// `known` и `rules`: подпись и правила прошлой проверки. Если всё то же, ответа нет: он уже известен.
    pub fn guard(&self, known: &str, rules: u32, again: bool) -> Option<Arc<Guard>> {
        // Замок держим всю проверку: игру могли закрыть и открыть снова, а вторая такая же ни к чему
        let mut g = self.guard.lock().unwrap();
        let sign = virus::sign(&self.game);
        if sign == known && rules == guard::RULES {
            return None;
        }
        if let Some(old) = g.as_ref().filter(|x| !again && x.sign == sign && x.answer.as_ref().is_some_and(|a| !a.by.is_empty())) {
            return Some(old.clone());
        }
        // Остальное встречается и у честных игр, беспокоить этим человека незачем
        let marks = guard::told(guard::check(&self.game).marks);
        let rules = guard::RULES;
        if sign == known {
            return Some(Arc::new(Guard { sign, rules, answer: None, marks }));
        }
        Some(g.insert(Arc::new(Guard { sign, rules, answer: Some(virus::scan(&self.game)), marks })).clone())
    }

    fn sensors(&self) -> Option<Vec<sensors::Seen>> {
        // Игра на Twine идёт в нашем же окне, своей программы у неё нет
        if self.game.engine.hosted() {
            return None;
        }
        let exes = self.exes.get_or_init(|| {
            let mut v: Vec<PathBuf> = files::walk(&self.game.root).into_iter().filter(|p| files::ext(p) == "exe").collect();
            // Для части игр программа запускает копию exe, а она появится только при запуске
            let copy = self.game.start.with_file_name(format!("{}_ob.exe", self.game.start.file_stem().unwrap_or_default().to_string_lossy()));
            // Windows может записать игру и под коротким путём, с которого мы её запустили
            let alias = launch::alias_path(&self.game.root).map(|a| a.join(self.game.start.strip_prefix(&self.game.root).unwrap_or(&self.game.start)));
            for p in [self.game.start.clone(), copy].into_iter().chain(alias) {
                if !v.contains(&p) {
                    v.push(p);
                }
            }
            v
        });
        sensors::seen(exes)
    }

    fn title(&self, p: &Project) -> Option<String> {
        p.find(&self.game.name).map(|i| &p.entries[i]).filter(|e| e.live()).map(|e| e.tr.clone())
    }

    fn save(&self) -> Out<()> {
        let (stats, title) = {
            let p = self.project.lock().unwrap();
            p.save(&self.game.root)?;
            (p.stats(), self.title(&p))
        };
        let Stats { total, done, skipped, .. } = stats;
        self.app()?.change(|s| {
            if let Some(i) = s.games.iter_mut().find(|i| i.game.start == self.game.start) {
                i.stats = Stats2 { total, done, skipped };
                i.title = title;
            }
        })
    }

    pub fn langs(&self) -> &[Own] {
        self.langs.get_or_init(|| ob_core::langs(&self.game))
    }

    /// С какого языка автора переводим. `None`: в игре он один.
    pub fn from(&self) -> Option<String> {
        let list = self.langs();
        if list.len() < 2 {
            return None;
        }
        let p = self.project.lock().unwrap();
        p.from.clone().filter(|f| list.iter().any(|o| o.code == *f)).or_else(|| lang::pick(list, &p.target))
    }

    fn tongues(&self) -> &Tongues {
        self.tongues.get_or_init(|| ob_core::tongues(&self.game))
    }

    /// Выбранный язык и тот, на котором, скорее всего, включена игра.
    /// `None`: языки ведёт сам движок, и он переключит их без нас.
    fn heard(&self) -> Option<(String, String)> {
        let from = tongues::plain(&self.from()?);
        let codes = self.tongues().codes();
        if !codes.contains(&from) {
            return None;
        }
        let known = self.project.lock().unwrap().spoken.clone();
        // Пока игру не запускали, считаем, что она на английском: так чаще всего
        let now = known.or_else(|| codes.into_iter().find(|c| c == "en")).unwrap_or_else(|| from.clone());
        // Игра и так на языке перевода: работу автора своей не подменяем
        let done = now == tongues::plain(&self.project.lock().unwrap().target);
        Some(if done { (from.clone(), from) } else { (from, now) })
    }

    /// Строки языка, на котором включена игра, и что показать вместо них.
    fn same(&self) -> Vec<(String, String)> {
        let Some((from, now)) = self.heard() else { return vec![] };
        let p = self.project.lock().unwrap();
        let ready = from == tongues::plain(&p.target);
        let show = |to: &str| {
            let tr = p.find(to).map(|i| &p.entries[i]).filter(|e| e.live()).map(|e| e.tr.clone());
            tr.or_else(|| ready.then(|| to.to_string()))
        };
        self.tongues().same(&now, &from).into_iter().filter_map(|(s, to)| Some((s.to_string(), show(to)?))).collect()
    }

    /// Узнать в показанных строках язык автора. Известные строки меняем на те же,
    /// но на выбранном языке: переводить их второй раз незачем.
    fn recognise(&self, list: Vec<String>) -> Vec<String> {
        let Some((from, now)) = self.heard() else { return list };
        let t = self.tongues();
        let was = self.project.lock().unwrap().spoken.clone();
        let now = match t.heard(&list).filter(|c| Some(c) != was.as_ref() && *c != from) {
            Some(c) => {
                self.project.lock().unwrap().spoken = Some(c);
                if let Some(s) = self.live() {
                    s.publish(self.same());
                }
                self.heard().map_or(now, |x| x.1)
            }
            None => now,
        };
        let same = t.same(&now, &from);
        list.into_iter().map(|s| same.get(s.as_str()).map_or(s, |to| to.to_string())).collect()
    }

    pub fn set_from(&self, to: &str) -> Out<()> {
        if self.live().is_some() {
            return Err("Сначала закройте игру.".into());
        }
        if !self.langs().iter().any(|o| o.code == to) {
            return Err("Такого языка в игре нет.".into());
        }
        let now = self.from().unwrap_or_default();
        if now == to {
            return Ok(());
        }
        if self.busy.swap(true, Relaxed) {
            return Err("Сначала остановите перевод.".into());
        }
        let work = || {
            self.project.lock().unwrap().switch(&self.game.root, &now, to)?;
            self.scan()?;
            self.apply_quietly()
        };
        let r = work();
        self.busy.store(false, Relaxed);
        r
    }

    pub fn font(&self) -> Option<String> {
        self.project.lock().unwrap().font.clone()
    }

    /// Чем рисовать перевод. `file`: свой шрифт, копия ляжет рядом с переводом.
    /// Возвращает предупреждение, если в нём нет нужных букв.
    pub fn set_font(&self, mode: &str, file: Option<&Path>) -> Out<Option<String>> {
        if self.live().is_some() {
            return Err("Сначала закройте игру.".into());
        }
        let mut warn = None;
        let font = match file {
            Some(p) => {
                let d = std::fs::read(p).map_err(|e| format!("Не удалось прочитать {}: {e}", p.display()))?;
                let target = self.project.lock().unwrap().target.clone();
                if !font::covers(&d, "A").ok_or("Это не шрифт TTF или OTF.")? || !font::covers(&d, font::letters(&target)).unwrap_or(false) {
                    warn = Some("В этом шрифте нет части букв языка перевода. Вместо них в игре будут пустые квадраты.".to_string());
                }
                let ext = Some(files::ext(p)).filter(|e| matches!(e.as_str(), "ttf" | "otf" | "ttc")).unwrap_or("ttf".into());
                let name = format!("font.{ext}");
                files::atomic_write(&self.game.root.join(ob_core::project::DIR).join(&name), &d)?;
                Some(name)
            }
            None => Some(mode.to_string()).filter(|m| matches!(m.as_str(), "always" | "off")),
        };
        self.project.lock().unwrap().font = font;
        self.save()?;
        self.apply_quietly()?;
        Ok(warn)
    }

    pub fn scan(&self) -> Out<usize> {
        let found = ob_core::extract(&self.game, self.from().as_deref())?;
        let target = self.app()?.settings().target;
        // Название видно в списке игр, даже если в самой игре оно другое
        let name = Found::new(self.game.name.as_str(), "Название игры");
        let found = found.into_iter().chain([name]).map(|f| Found { skip: f.skip || !mask::worth_translating(&target, &f.src), ..f }).collect();
        let n = {
            let mut p = self.project.lock().unwrap();
            if p.stale() {
                // Старый способ поиска: лишние строки уйдут, прежний файл сохраняем рядом
                files::backup_once(&ob_core::project::path(&self.game.root, &p.target))?;
            }
            p.sync(found);
            p.stats().total
        };
        self.save()?;
        Ok(n)
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Relaxed);
    }

    /// Перевести строки и сразу показать их в игре, если она запущена.
    /// `again`: перевод уже есть, но не понравился. Память тогда не спрашиваем,
    /// а новый ответ берём, только если он не хуже прежнего.
    fn translate(&self, ids: Vec<usize>, again: bool) -> Out<Option<String>> {
        let app = self.app()?;
        let mut cfg = app.config();
        let on = app.settings().memory;
        let (mut texts, mut who): (Vec<String>, Vec<String>) = {
            let p = self.project.lock().unwrap();
            cfg.brief.clone_from(&p.brief);
            cfg.people.clone_from(&p.people);
            cfg.glossary = share::glossary(&p.glossary, &cfg.glossary);
            ids.iter().map(|&i| (p.entries[i].src.clone(), p.entries[i].who.clone())).unzip()
        };
        cfg.again = again;
        let rank = rank(cfg.provider);
        if on && !again {
            let known: Vec<Option<String>> = app.memory(|m| texts.iter().zip(&who).map(|(t, w)| m.get(self.game.engine.key(), t, least(&cfg, w))).collect());
            let mut fresh = vec![];
            {
                let mut p = self.project.lock().unwrap();
                for (t, tr) in texts.iter().zip(&known) {
                    let Some((i, tr)) = p.find(t).zip(tr.clone()) else { continue };
                    if p.set_machine(i, tr) == Status::Done {
                        fresh.push((t.clone(), p.entries[i].tr.clone()));
                    }
                }
            }
            self.publish(fresh);
            let left: Vec<bool> = known.iter().map(Option::is_none).collect();
            let mut it = left.iter();
            texts.retain(|_| *it.next().unwrap());
            let mut it = left.iter();
            who.retain(|_| *it.next().unwrap());
        }
        let saved = Mutex::new(Instant::now());
        let e = translate::run(self.game.engine.key(), &texts, &who, &cfg, &self.cancel, &|got| {
            let (mut fresh, mut good) = (vec![], vec![]);
            {
                let mut p = self.project.lock().unwrap();
                for (k, tr) in got {
                    // Пока шёл запрос, список могли собрать заново: ищем по тексту
                    let Some(i) = p.find(&texts[k]) else { continue };
                    if again && p.entries[i].live() {
                        let new = Entry { tr: tr.clone(), status: Status::Done, ..p.entries[i].clone() };
                        let worse = !mask::same_codes(&p.engine, &new.src, &tr) || p.flaw(&new).is_some() && p.flaw(&p.entries[i]).is_none();
                        if worse {
                            continue;
                        }
                    }
                    if p.set_machine(i, tr) == Status::Done {
                        let e = &p.entries[i];
                        if p.flaw(e).is_none() {
                            good.push((e.src.clone(), e.tr.clone()));
                        }
                        fresh.push((e.src.clone(), e.tr.clone()));
                    }
                }
            }
            if on {
                app.memory(|m| good.iter().for_each(|(s, t)| m.put(s, t, rank)));
            }
            self.publish(fresh);
            let mut t = saved.lock().unwrap();
            if t.elapsed() > Duration::from_secs(3) {
                *t = Instant::now();
                let _ = self.save();
            }
        });
        self.save()?;
        // Без памяти игра всё равно переведена, из-за неё работу не отменяем
        let lost = app.memory(|m| m.flush()).err();
        Ok(e.or(lost))
    }

    fn publish(&self, list: Vec<(String, String)>) {
        if self.hidden.load(Relaxed) || list.is_empty() {
            return;
        }
        let Some(s) = self.live() else { return };
        let mut more = vec![];
        if let Some((from, now)) = self.heard() {
            let fresh: HashMap<&str, &str> = list.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
            more.extend(self.tongues().same(&now, &from).into_iter().filter_map(|(s, to)| Some((s.to_string(), fresh.get(to)?.to_string()))));
        }
        s.publish(list.into_iter().chain(more));
    }

    pub fn translate_all(self: &Arc<Self>) -> Out<()> {
        self.start(|g| {
            // Файлы могли обновиться вместе с игрой, поэтому ищем текст каждый раз
            let scan = g.scan();
            let ids = g.project.lock().unwrap().pending();
            if ids.is_empty() {
                scan?;
            }
            let e = g.translate(ids, false)?;
            g.set_shown(true)?;
            Ok(e)
        })
    }

    /// Долгая работа в фоне: одна на игру.
    fn start(self: &Arc<Self>, work: impl FnOnce(&Arc<Self>) -> Out<Option<String>> + Send + 'static) -> Out<()> {
        if self.busy.swap(true, Relaxed) {
            return Ok(());
        }
        self.cancel.store(false, Relaxed);
        *self.error.lock().unwrap() = None;
        let g = self.clone();
        std::thread::spawn(move || {
            let r = work(&g);
            *g.error.lock().unwrap() = r.unwrap_or_else(Some);
            g.busy.store(false, Relaxed);
        });
        Ok(())
    }

    /// Подозрительные строки или машинные реплики одного героя.
    fn again_ids(&self, who: Option<&str>) -> Vec<usize> {
        let p = self.project.lock().unwrap();
        let pick = |e: &Entry| e.status == Status::Done && who.map_or_else(|| p.flaw(e).is_some(), |w| e.who == w);
        (0..p.entries.len()).filter(|&i| pick(&p.entries[i])).collect()
    }

    /// Во что обойдётся перевод. `again`: то же, что переведёт `translate_again`.
    pub fn cost(&self, again: bool, who: Option<&str>) -> Out<Value> {
        let app = self.app()?;
        let mut cfg = app.config();
        let ids = if again { self.again_ids(who) } else { self.project.lock().unwrap().pending() };
        let (texts, names): (Vec<String>, Vec<String>) = {
            let p = self.project.lock().unwrap();
            cfg.brief.clone_from(&p.brief);
            cfg.people.clone_from(&p.people);
            cfg.glossary = share::glossary(&p.glossary, &cfg.glossary);
            ids.iter().map(|&i| (p.entries[i].src.clone(), p.entries[i].who.clone())).unzip()
        };
        let s = app.settings();
        // Готовое из памяти переводчику не уйдёт
        let known: Vec<bool> = if s.memory && !again { app.memory(|m| texts.iter().zip(&names).map(|(t, w)| m.get(self.game.engine.key(), t, least(&cfg, w)).is_some()).collect()) } else { vec![false; texts.len()] };
        let (texts, names): (Vec<String>, Vec<String>) = texts.into_iter().zip(names).zip(known).filter(|x| !x.1).map(|x| x.0).unzip();
        let c = translate::cost(self.game.engine.key(), &texts, &names, &cfg);
        let own = s.ai_prices.get(&price_key(&s)).copied();
        let price = if s.provider == Provider::Ai { own.or_else(|| translate::price(&s.ai_url, &s.ai_model)) } else { None };
        let usage = if s.provider == Provider::Deepl { translate::deepl_usage("", &cfg.deepl_key).ok() } else { None };
        Ok(json!({"cost": c, "price": price, "usage": usage, "free": s.provider == Provider::Ai && translate::local(&s.ai_url)}))
    }

    // ── Замена ──

    /// Заменить в переводе показанных строк. `dry`: только посчитать.
    #[allow(clippy::too_many_arguments)]
    pub fn replace(&self, look: &Look, what: &str, to: &str, case: bool, word: bool, dry: bool) -> Out<(usize, usize)> {
        if !dry && self.busy.load(Relaxed) {
            return Err("Сначала остановите перевод.".into());
        }
        let (old, left, pairs) = {
            let mut p = self.project.lock().unwrap();
            let ids: Vec<usize> = (0..p.entries.len()).filter(|&i| look.at(&p, &p.entries[i])).collect();
            let (old, left) = p.replace(&ids, what, to, case, word, dry);
            let pairs = if dry { vec![] } else { p.pairs(&old) };
            (old, left, pairs)
        };
        let n = old.len();
        if !dry && n > 0 {
            *self.undo.lock().unwrap() = old;
            self.edited(pairs)?;
        }
        Ok((n, left))
    }

    pub fn replace_undo(&self) -> Out<usize> {
        let old = std::mem::take(&mut *self.undo.lock().unwrap());
        let (n, pairs) = {
            let mut p = self.project.lock().unwrap();
            let pairs: Vec<_> = old.iter().map(|e| (e.src.clone(), e.tr.clone())).collect();
            (p.put_back(old), pairs)
        };
        self.edited(pairs)?;
        Ok(n)
    }

    /// Человек поправил строки: сохранить, запомнить и показать в игре.
    fn edited(&self, pairs: Vec<(String, String)>) -> Out<()> {
        self.save()?;
        let app = self.app()?;
        if app.settings().memory {
            // Правка уже сохранена в самой игре, поэтому отказ памяти её не отменяет
            let _ = app.memory(|m| {
                pairs.iter().for_each(|(s, t)| m.put(s, t, memory::HUMAN));
                m.flush()
            });
        }
        self.publish(pairs);
        self.apply_quietly()
    }

    // ── Обмен переводом ──

    pub fn share_save(&self, to: &Path) -> Out<usize> {
        let pack = share::pack(&self.project.lock().unwrap(), &self.game.name);
        let n = pack.rows.iter().filter(|r| !r.tr.is_empty()).count();
        if n == 0 {
            return Err("Сохранять пока нечего: в игре нет готового перевода.".into());
        }
        share::save(to, &pack)?;
        Ok(n)
    }

    /// `own`: заменять и правки человека. `dry`: только посчитать, что изменится.
    pub fn share_load(&self, from: &Path, own: bool, dry: bool) -> Out<Plan> {
        if !dry && self.busy.load(Relaxed) {
            return Err("Сначала остановите перевод.".into());
        }
        let pack: Pack = share::load(from)?;
        let (plan, pairs) = {
            let mut p = self.project.lock().unwrap();
            let plan = share::merge(&mut p, &pack, own, dry)?;
            let pairs = if dry { vec![] } else { pack.rows.iter().filter_map(|r| p.find(&r.src)).map(|i| &p.entries[i]).filter(|e| e.live()).map(|e| (e.src.clone(), e.tr.clone())).collect() };
            (plan, pairs)
        };
        if !dry {
            // Чужой перевод в память не кладём: за его качество человек не ручался
            self.save()?;
            self.publish(pairs);
            self.apply_quietly()?;
        }
        Ok(plan)
    }

    // ── Слова этой игры ──

    pub fn terms(&self) -> Value {
        let p = self.project.lock().unwrap();
        let found: Vec<Term> = terms::find(&p);
        json!({"own": p.glossary, "found": found})
    }

    pub fn set_terms(&self, list: Vec<(String, String)>) -> Out<()> {
        self.project.lock().unwrap().glossary = list;
        self.save()
    }

    // ── Файлы сохранений ──

    pub fn slots(&self) -> Vec<saves::Slot> {
        saves::list(&self.game)
    }

    pub fn slot(&self, slot: &str) -> Out<Vec<saves::Field>> {
        let mut v = saves::open(&self.game, slot)?;
        let p = self.project.lock().unwrap();
        for f in &mut v {
            // «12. Название» и «Имя, HP»: переводим только само название
            let (no, rest) = f.name.split_once(". ").filter(|x| x.0.bytes().all(|b| b.is_ascii_digit())).map_or(("", f.name.as_str()), |(a, _)| f.name.split_at(a.len() + 2));
            let (name, stat) = if f.id.starts_with("actor/") { rest.rfind(", ").map_or((rest, ""), |i| rest.split_at(i)) } else { (rest, "") };
            if let Some(e) = p.find(name.trim()).map(|i| &p.entries[i]).filter(|e| e.live()) {
                f.name = format!("{no}{}{stat}", e.tr);
            }
        }
        Ok(v)
    }

    pub fn slot_set(&self, slot: &str, what: &str, old: &Value, new: &Value) -> Out<()> {
        saves::set(&self.game, slot, what, old, new)
    }

    pub fn slot_restore(&self, slot: &str) -> Out<()> {
        saves::restore(&self.game, slot)
    }

    // ── Почему не работает ──

    /// Записать перевод в игру ещё раз.
    pub fn reinstall(&self) -> Out<()> {
        if self.live().is_some() {
            return Err("Сначала закройте игру.".into());
        }
        self.install(None)
    }

    pub fn doctor(&self) -> Out<Value> {
        let app = self.app()?;
        let mut v = doctor::folder(&self.game);
        let (stats, stale) = {
            let p = self.project.lock().unwrap();
            (p.stats(), p.stale())
        };
        let engine = self.game.engine;
        let text = stats.total - stats.skipped;
        v.push(match text {
            0 => Check::new(2, "В файлах игры не нашлось текста. Возможно, автор его зашифровал.", Some("scan")),
            _ if stale => Check::new(1, "Текст искала старая версия программы, новая найдёт больше.", Some("scan")),
            n => Check::new(0, format!("Текст в игре найден, строк: {n}."), None),
        });
        match ob_core::gaps(&self.game) {
            0 => {}
            n if engine == Engine::Godot => v.push(Check::new(1, format!("Не прочитано файлов с текстом: {n}. Он переведётся по ходу игры."), None)),
            n => v.push(Check::new(1, format!("Не прочитано файлов с текстом: {n}. Запустите игру отсюда: она соберёт его сама, строки появятся в таблице."), Some("play"))),
        }
        if text > 0 && stats.done == 0 {
            v.push(Check::new(2, "Игра ещё не переведена.", Some("translate")));
        } else if stats.fresh > 0 {
            v.push(Check::new(1, format!("Строк без перевода: {}.", stats.fresh), Some("translate")));
        }
        if stats.broken > 0 {
            v.push(Check::new(1, format!("Строк с потерянными кодами: {}. В игру они не попадают.", stats.broken), Some("broken")));
        }
        if stats.done > 0 {
            let hidden = self.hidden.load(Relaxed);
            v.push(match engine {
                _ if hidden => Check::new(2, "Перевод убран из игры.", Some("show")),
                Engine::Twine | Engine::Qsp => Check::new(0, "Перевод готов: программа подставит его сама.", None),
                _ if self.installed() => Check::new(0, "Перевод записан в игру.", None),
                _ => Check::new(2, "Перевода в игре нет: его могли стереть обновление игры или проверка файлов.", Some("install")),
            });
        }
        if self.font().as_deref() == Some("off") {
            v.push(Check::new(1, "Замена шрифта выключена: если букв языка перевода в игре нет, вместо них будут квадраты.", Some("font")));
        }
        if !engine.silent() {
            v.push(match self.met.load(Relaxed) {
                MET => Check::new(0, "В прошлый раз игра вышла на связь.", None),
                SILENT => Check::new(2, self.trouble(), None),
                WAITS => Check::new(1, "Игра запущена, но на связь ещё не вышла.", None),
                _ => Check::new(1, "Игру ещё не запускали из программы. Перевод на ходу и читы работают, только если запустить её отсюда.", Some("play")),
            });
            let files = matches!(engine, Engine::Rgss | Engine::Unity | Engine::Twine | Engine::Qsp);
            if !files && std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], app.server.port).into(), Duration::from_secs(2)).is_err() {
                v.push(Check::new(2, "Игра не сможет связаться с программой: связь внутри компьютера закрыта. Обычно это антивирус или брандмауэр.", None));
            }
        }
        if let Some(page) = self.code_page() {
            v.push(if locale_works() { Check::new(0, format!("Игра получит кодировку {page}, как в Windows на её языке."), None) } else { Check::new(1, NO_LOCALE, None) });
        }
        let last = self.error.lock().unwrap().clone().map(|e| doctor::hide(&e, &self.game.root));
        v.sort_by_key(|c| std::cmp::Reverse(c.level));
        // Только числа и устройство: ни текста игры, ни путей в отчёте нет
        Ok(json!({"checks": v, "error": last, "facts": {
            "version": env!("CARGO_PKG_VERSION"), "windows": windows_version(), "engine": self.game.label, "stats": stats, "provider": app.settings().provider,
            "target": app.settings().target, "codepage": locale::own(), "locale": *self.locale.lock().unwrap(), "ascii": !launch::needs_alias(&self.game.root),
            "others": doctor::others(&self.game.root), "met": self.met.load(Relaxed)
        }}))
    }

    fn trouble(&self) -> String {
        match self.game.engine {
            Engine::Tyrano => tyrano::trouble(&self.game),
            Engine::Rpgm if packed::find(&self.game.root, &self.game.start).is_some_and(|p| files::ext(&p.path) == "asar") => tyrano::SHUT.into(),
            Engine::Rgss => rgss::trouble(&self.game.root),
            Engine::Unity => unity::trouble(&self.game.root),
            Engine::Godot => godot::trouble(&self.game.root),
            _ => "Игра не вышла на связь. Возможно, она запускает другой exe: добавьте в программу его.".into(),
        }
    }

    // ── Язык Windows для игры ──

    pub fn set_locale(&self, to: &str) -> Out<()> {
        if !matches!(to, "" | "off") && locale::page(to).is_none() {
            return Err("Такого языка программа не знает.".into());
        }
        *self.locale.lock().unwrap() = to.into();
        self.app()?.change(|s| {
            if let Some(i) = s.games.iter_mut().find(|i| i.game.start == self.game.start) {
                i.locale = to.into();
            }
        })
    }

    /// С какой кодировкой запускать игру. `None`: как обычно.
    fn code_page(&self) -> Option<u32> {
        let want = self.locale.lock().unwrap().clone();
        let page = match want.as_str() {
            "off" => None,
            "" => match self.game.engine {
                Engine::Rm2k => {
                    let target = self.project.lock().unwrap().target.clone();
                    rm2k::codepage(&self.game.root, (!self.shown_dict().is_empty()).then_some(target.as_str()))
                }
                // Имена файлов и меню такие игры читают в кодировке японской Windows
                Engine::Kirikiri => self.project.lock().unwrap().entries.iter().any(|e| e.src.chars().any(|c| matches!(c as u32, 0x3041..=0x30fa))).then_some(932),
                _ => None,
            },
            l => locale::page(l),
        };
        page.filter(|p| *p != locale::own())
    }

    /// Прежний перевод остаётся в игре, пока не готов новый. Правки человека не трогаем.
    pub fn translate_again(self: &Arc<Self>, who: Option<&str>) -> Out<usize> {
        if self.busy.load(Relaxed) {
            return Err("Сначала остановите перевод.".into());
        }
        let ids = self.again_ids(who);
        let n = ids.len();
        if n > 0 {
            self.start(move |g| {
                let e = g.translate(ids, true)?;
                g.apply_quietly()?;
                Ok(e)
            })?;
        }
        Ok(n)
    }

    pub fn cast(&self) -> Value {
        let p = self.project.lock().unwrap();
        let list: Vec<Value> = p.cast().into_iter().map(|(h, n)| json!({"name": h.name, "sex": h.sex, "note": h.note, "n": n, "tr": p.find(&h.name).map(|i| &p.entries[i].tr)})).collect();
        json!({"brief": p.brief, "list": list})
    }

    pub fn set_person(&self, v: Person) -> Out<()> {
        self.project.lock().unwrap().set_person(v);
        self.save()
    }

    pub fn set_brief(&self, text: String) -> Out<()> {
        self.project.lock().unwrap().brief = text.trim().into();
        self.save()
    }

    pub fn translate_row(&self, row: usize) -> Out<()> {
        {
            let mut p = self.project.lock().unwrap();
            let e = p.entries.get_mut(row).ok_or("Нет такой строки")?;
            if e.status != Status::Done {
                e.status = Status::New;
            }
        }
        if !self.busy.load(Relaxed) {
            self.cancel.store(false, Relaxed);
        }
        if let Some(e) = self.translate(vec![row], true)? {
            return Err(e);
        }
        self.apply_quietly()
    }

    pub fn rows(&self, look: &Look, from: usize, count: usize) -> Value {
        let p = self.project.lock().unwrap();
        let mut total = 0;
        let mut rows = vec![];
        for (i, e) in p.entries.iter().enumerate() {
            if !look.at(&p, e) {
                continue;
            }
            if total >= from && rows.len() < count {
                rows.push(json!({"i": i, "src": e.src, "tr": e.tr, "status": e.status, "place": e.place, "who": e.who, "flaw": p.flaw(e)}));
            }
            total += 1;
        }
        json!({"total": total, "rows": rows})
    }

    /// Исправленные и подозрительные строки.
    pub fn counts(&self) -> (usize, usize) {
        const PART: usize = 2000;
        let total = self.project.lock().unwrap().entries.len();
        (0..total).step_by(PART).fold((0, 0), |sum, from| {
            let n = self.project.lock().unwrap().counts(from, PART);
            (sum.0 + n.0, sum.1 + n.1)
        })
    }

    /// Где в игре лежит текст: место, сколько строк, сколько готово.
    pub fn places(&self) -> Vec<(String, usize, usize)> {
        let p = self.project.lock().unwrap();
        let mut at: HashMap<&str, usize> = HashMap::new();
        let mut out: Vec<(String, usize, usize)> = vec![];
        for e in p.entries.iter().filter(|e| e.status != Status::Skip) {
            let g = group(&e.place);
            let i = *at.entry(g).or_insert_with(|| {
                out.push((g.into(), 0, 0));
                out.len() - 1
            });
            out[i].1 += 1;
            out[i].2 += matches!(e.status, Status::Done | Status::Edited) as usize;
        }
        out
    }

    /// Перевод строк, показанных в другом месте программы: в событиях, в названиях.
    pub fn lookup(&self, list: &[String]) -> Vec<Option<String>> {
        let p = self.project.lock().unwrap();
        list.iter().map(|s| p.find(s.trim()).map(|i| &p.entries[i]).filter(|e| e.live()).map(|e| e.tr.clone())).collect()
    }

    /// Перевод надписей с картинок. Знакомые строки берём из перевода игры, чтобы
    /// кнопка на картинке и та же кнопка в тексте назывались одинаково.
    pub fn phrases(&self, list: &[String]) -> Out<(Vec<Option<String>>, Option<String>)> {
        let mut out = self.lookup(list);
        let left: Vec<usize> = (0..list.len()).filter(|&i| out[i].is_none()).collect();
        if left.is_empty() {
            return Ok((out, None));
        }
        let mut cfg = self.app()?.config();
        {
            let p = self.project.lock().unwrap();
            cfg.target.clone_from(&p.target);
            cfg.glossary = share::glossary(&p.glossary, &cfg.glossary);
        }
        let texts: Vec<String> = left.iter().map(|&i| list[i].clone()).collect();
        let got = Mutex::new(vec![]);
        // «twine»: на картинке кодов движка не бывает
        let e = translate::run("twine", &texts, &[], &cfg, &AtomicBool::new(false), &|v| got.lock().unwrap().extend(v));
        got.into_inner().unwrap().into_iter().for_each(|(k, t)| out[left[k]] = Some(t));
        Ok((out, e))
    }

    // ── Файлы игры ──

    pub fn assets(&self) -> Arc<Assets> {
        self.assets.lock().unwrap().get_or_insert_with(|| Arc::new(Assets::open(&self.game))).clone()
    }

    pub fn files(&self) -> Vec<assets::Item> {
        // Список просят заново: игру могли обновить вместе с архивами
        *self.assets.lock().unwrap() = None;
        *self.movie.lock().unwrap() = None;
        self.assets().list()
    }

    /// Разобранный ролик. `keep`: его смотрят, а не рисуют для него плитку.
    pub fn movie(&self, path: &str, pack: Option<&str>, keep: bool) -> Out<Arc<Mutex<Movie>>> {
        let key = format!("{}|{path}", pack.unwrap_or_default());
        if let Some((_, m)) = self.movie.lock().unwrap().as_ref().filter(|x| x.0 == key) {
            return Ok(m.clone());
        }
        let m = Arc::new(Mutex::new(Movie::open(&self.assets().read(path, pack)?)?));
        if keep {
            *self.movie.lock().unwrap() = Some((key, m.clone()));
        }
        Ok(m)
    }

    /// Файл, который откроет плеер человека. Из архива достаём копию во временную папку.
    pub fn outside(&self, path: &str, pack: Option<&str>) -> Out<PathBuf> {
        if !matches!(assets::kind(path), "video" | "audio") {
            return Err("Так можно открыть только видео и звук.".into());
        }
        let a = self.assets();
        if let Some(p) = a.plain(path, pack) {
            return Ok(p);
        }
        // Имя всегда одно: копии роликов не копятся
        let p = std::env::temp_dir().join("OctopusBridge").join(format!("video-{}.{}", std::process::id(), assets::real_ext(path)));
        files::atomic_write(&p, &a.read(path, pack)?).map_err(|_| "Прошлый ролик ещё открыт в плеере. Закройте его и попробуйте снова.")?;
        Ok(p)
    }

    /// Сохранить копии файлов в папку человека, уже расшифрованными.
    pub fn files_save(&self, items: &[(String, Option<String>)], to: &Path) -> Out<usize> {
        let a = self.assets();
        let one = items.len() == 1 && !to.is_dir();
        for (path, pack) in items {
            let d = a.read(path, pack.as_deref())?;
            let mut p = if one { to.to_path_buf() } else { to.join(path) };
            if !one {
                p.set_extension(assets::real_ext(path));
            }
            files::atomic_write(&p, &d)?;
        }
        Ok(items.len())
    }

    // ── Карты и события ──

    fn base(&self) -> Out<PathBuf> {
        if self.game.engine == Engine::Rpgm { Ok(rpgm::base(&self.game.root)) } else { Err("Карты есть только в играх на RPG Maker.".into()) }
    }

    pub fn maps(&self) -> Out<Vec<Value>> {
        let mut v = world::maps(&self.base()?)?;
        let p = self.project.lock().unwrap();
        v.iter_mut().for_each(|m| translate_name(&p, &mut m["name"]));
        Ok(v)
    }

    pub fn map(&self, id: u32) -> Out<Value> {
        world::map(&self.base()?, id)
    }

    pub fn names(&self) -> Out<Value> {
        let mut v = world::names(&self.base()?);
        let p = self.project.lock().unwrap();
        for list in v.as_object_mut().into_iter().flat_map(|o| o.values_mut()).filter_map(|l| l.as_array_mut()) {
            for x in list {
                translate_name(&p, if x.is_array() { &mut x[1] } else { x });
            }
        }
        Ok(v)
    }

    pub fn event_save(&self, map: u32, index: usize, ev: Value) -> Out<()> {
        if packed::find(&self.game.root, &self.game.start).is_some() {
            return Err("Игра упакована в один архив, менять события в ней программа не умеет.".into());
        }
        world::save_event(&self.base()?, map, index, ev)
    }

    pub fn event_restore(&self, map: u32) -> Out<()> {
        assets::restore(&world::file(&self.base()?, map))
    }

    pub fn edit(&self, row: usize, text: String) -> Out<Status> {
        let (st, pair) = {
            let mut p = self.project.lock().unwrap();
            let st = p.edit(row, text)?;
            let e = &p.entries[row];
            (st, e.live().then(|| (e.src.clone(), e.tr.clone())))
        };
        self.edited(pair.into_iter().collect())?;
        Ok(st)
    }

    /// Обновить уже стоящий в игре перевод. Сам он при этом не появляется.
    fn apply_quietly(&self) -> Out<()> {
        if self.live().is_none() && self.installed() { self.install(None) } else { Ok(()) }
    }

    fn installed(&self) -> bool {
        match self.game.engine {
            Engine::Rpgm => rpgm::base(&self.game.root).join("js/plugins/OctopusBridge.js").is_file() || packed::installed(&self.game),
            Engine::Renpy => self.game.root.join("game/ob_octopus.rpy").is_file(),
            Engine::Godot => godot::installed(&self.game.root),
            Engine::Tyrano => tyrano::installed(&self.game),
            Engine::Wolf => wolf::installed(&self.game.root),
            Engine::Rgss => rgss::installed(&self.game.root),
            Engine::Unity => unity::installed(&self.game),
            Engine::Rm2k => rm2k::installed(&self.game.root),
            Engine::Kirikiri => kirikiri::installed(&self.game.root),
            Engine::Unreal => unreal::installed(&self.game.root),
            Engine::Twine | Engine::Qsp => false,
        }
    }

    pub fn target(&self) -> String {
        self.project.lock().unwrap().target.clone()
    }

    pub fn shown_dict(&self) -> Map<String, Value> {
        if self.hidden.load(Relaxed) { Map::new() } else { self.project.lock().unwrap().dict() }
    }

    /// Поставить скрипт в игру или убрать его, если показывать нечего.
    fn install(&self, token: Option<&str>) -> Out<()> {
        let root = &self.game.root;
        let app = self.app()?;
        let dict = self.shown_dict();
        // Перевод мог сделать сам автор: тогда своих строк нет, а показывать есть что
        let keep = token.is_some() || !dict.is_empty() || !self.hidden.load(Relaxed) && !self.same().is_empty();
        match self.game.engine {
            Engine::Twine | Engine::Qsp => Ok(()),
            Engine::Rpgm if keep => {
                let lang = self.project.lock().unwrap().target.clone();
                if let Some(p) = packed::find(root, &self.game.start) {
                    return packed::install(&p, &self.game, &dict, token.map(|t| app.server.url(t)).as_deref(), &lang);
                }
                rpgm::install(root, &dict, token.map(|t| app.server.url(t)).as_deref(), &lang, self.from().as_deref())
            }
            Engine::Rpgm if packed::installed(&self.game) => packed::uninstall(&self.game),
            Engine::Rpgm if packed::find(root, &self.game.start).is_some() => Ok(()),
            Engine::Rpgm => rpgm::uninstall(root),
            Engine::Renpy | Engine::Godot if keep => {
                let lang = if dict.is_empty() && self.hidden.load(Relaxed) { String::new() } else { self.project.lock().unwrap().target.clone() };
                let font = self.font();
                if self.game.engine == Engine::Godot {
                    return godot::install(&self.game, token.map(|t| app.server.url(t)).as_deref(), &lang, self.from().as_deref(), font.as_deref(), &self.same());
                }
                renpy::install(root, token.map(|t| (app.server.port, t)), &lang, self.from().as_deref(), font.as_deref())
            }
            Engine::Renpy => renpy::uninstall(root),
            Engine::Godot => godot::uninstall(root),
            Engine::Tyrano if keep => {
                let lang = self.project.lock().unwrap().target.clone();
                tyrano::install(&self.game, &dict, token.map(|t| app.server.url(t)).as_deref(), &lang)
            }
            Engine::Tyrano => tyrano::uninstall(&self.game),
            // Скрипта в этих играх нет, перевод лежит в самих файлах
            Engine::Wolf if !dict.is_empty() || self.mouse.load(Relaxed) => wolf::install(&self.game, &dict, self.mouse.load(Relaxed)),
            Engine::Wolf => wolf::uninstall(root),
            Engine::Rgss if keep => {
                let lang = self.project.lock().unwrap().target.clone();
                rgss::install(&self.game, &dict, token.is_some(), &lang)
            }
            Engine::Rgss => rgss::uninstall(root),
            Engine::Unity if keep => {
                let lang = self.project.lock().unwrap().target.clone();
                unity::install(&self.game, &dict, token.is_some(), &lang, self.font().as_deref())
            }
            Engine::Unity => unity::uninstall(&self.game),
            Engine::Rm2k if !dict.is_empty() => {
                let lang = self.project.lock().unwrap().target.clone();
                rm2k::install(&self.game, &dict, &lang)
            }
            Engine::Rm2k => rm2k::uninstall(root),
            Engine::Kirikiri if !dict.is_empty() => kirikiri::install(&self.game, &dict),
            Engine::Kirikiri => kirikiri::uninstall(root),
            Engine::Unreal if !dict.is_empty() => unreal::install(&self.game, &dict, self.from().as_deref()),
            Engine::Unreal => unreal::uninstall(root),
        }
    }

    /// Мышь в игре на Wolf RPG: движок умеет её сам, нужно только включить.
    pub fn set_mouse(&self, on: bool) -> Out<()> {
        if self.live().is_some() {
            return Err("Сначала закройте игру: пока она запущена, её файлы заняты.".into());
        }
        let was = self.mouse.swap(on, Relaxed);
        if let Err(e) = self.install(None) {
            self.mouse.store(was, Relaxed);
            return Err(e);
        }
        self.app()?.change(|s| {
            if let Some(i) = s.games.iter_mut().find(|i| i.game.start == self.game.start) {
                i.mouse = on;
            }
        })
    }

    /// Автосохранения. Идущая игра узнаёт об этом сразу.
    pub fn set_auto(&self, on: bool) -> Out<()> {
        self.app()?.change(|s| {
            if let Some(i) = s.games.iter_mut().find(|i| i.game.start == self.game.start) {
                i.auto = on;
            }
        })?;
        self.auto.store(on, Relaxed);
        if let Some(s) = self.live() {
            s.send(json!({"op": "auto", "value": on}));
        }
        Ok(())
    }

    pub fn copies(&self) -> Vec<copies::Copy> {
        copies::list(&self.game.root)
    }

    pub fn copy_back(&self, id: &str) -> Out<()> {
        self.cheat(json!({"op": "back", "data": copies::data(&self.game.root, id)?}))
    }

    pub fn set_shown(&self, on: bool) -> Out<()> {
        self.hidden.store(!on, Relaxed);
        let token = self.live.lock().unwrap().as_ref().map(|l| l.token.clone());
        // Файлы этих игр заняты, пока они запущены: перевод обновится после выхода
        let busy = token.is_some() && (self.game.engine.silent() || matches!(self.game.engine, Engine::Tyrano | Engine::Rgss | Engine::Unity));
        if !busy {
            self.install(token.as_deref())?;
        }
        self.app()?.change(|s| {
            if let Some(i) = s.games.iter_mut().find(|i| i.game.start == self.game.start) {
                i.hidden = !on;
            }
        })
    }

    pub fn play(self: &Arc<Self>, h: &tauri::AppHandle) -> Out<()> {
        let app = self.app()?;
        let (tx, rx) = mpsc::channel::<Vec<String>>();
        let token = {
            let mut live = self.live.lock().unwrap();
            if live.is_some() {
                return Err("Игра уже запущена.".into());
            }
            let tx = Mutex::new(tx);
            let session = Session::new(Box::new(move |m| {
                let _ = tx.lock().unwrap().send(m);
            }));
            if self.game.engine == Engine::Rpgm {
                let g = Arc::downgrade(self);
                session.on_copy(Box::new(move |c| {
                    if let Some(g) = g.upgrade() {
                        if let Err(e) = copies::keep(&g.game.root, c) {
                            *g.error.lock().unwrap() = Some(e);
                        }
                    }
                }));
                if self.auto.load(Relaxed) {
                    session.send(json!({"op": "auto", "value": true}));
                }
            }
            if matches!(self.game.engine, Engine::Renpy | Engine::Rpgm) {
                let g = Arc::downgrade(self);
                session.on_told(Box::new(move |l| {
                    if let Some(g) = g.upgrade() {
                        g.told(l);
                    }
                }));
                // Файлы читаются долго, а игра ждать не должна
                let (g, s) = (self.clone(), session.clone());
                std::thread::spawn(move || {
                    if ob_core::gaps(&g.game) > 0 {
                        s.send(json!({"op": "tell"}));
                    }
                });
            }
            let token = app.server.add(session.clone());
            *live = Some(Live { token: token.clone(), session });
            token
        };
        let g = self.clone();
        std::thread::spawn(move || g.catch(rx));
        let started = if self.game.engine.hosted() { self.window(h, &app) } else { self.process(&token) };
        if started.is_err() {
            self.finish();
        }
        started
    }

    fn process(self: &Arc<Self>, token: &str) -> Out<()> {
        self.install(Some(token))?;
        let (exe, args) = if matches!(self.game.engine, Engine::Tyrano | Engine::Rpgm) { tyrano::launch(&self.game) } else { (self.game.start.clone(), vec![]) };
        let root = &self.game.root;
        let (mut exe, mut dir) = (exe, root.clone());
        if matches!(self.game.engine, Engine::Wolf | Engine::Rm2k) && launch::needs_alias(root) {
            match launch::alias(root) {
                Ok(a) => {
                    exe = a.join(exe.strip_prefix(root).unwrap_or(&exe));
                    dir = a;
                }
                // Новые версии движка такие пути понимают, поэтому игру всё равно запускаем
                Err(e) => *self.error.lock().unwrap() = Some(e),
            }
        }
        launch::restore(root)?;
        let mut cmd = std::process::Command::new(exe);
        cmd.args(args).current_dir(dir).env_remove(launch::WINDOWED);
        if self.game.engine == Engine::Unreal {
            // Переведён один язык игры, а сама она могла бы открыться на другом
            if let Some(c) = self.from().or_else(|| self.langs().first().map(|l| l.code.clone())) {
                cmd.arg(format!("-culture={c}"));
            }
        }
        if self.app()?.settings().windowed {
            match self.game.engine {
                Engine::Wolf => launch::windowed(root)?,
                Engine::Godot => drop(cmd.arg("--windowed")),
                // Первое слово включает отладку, если это TestPlay, поэтому пишем другое
                Engine::Rm2k => drop(cmd.args(["NormalPlay", "ShowTitle", "Window"])),
                Engine::Unity => drop(cmd.args(["-screen-fullscreen", "0"])),
                Engine::Unreal => drop(cmd.arg("-windowed")),
                _ => drop(cmd.env(launch::WINDOWED, "1")),
            }
        }
        let page = self.code_page();
        if page.is_some() && !locale_works() {
            *self.error.lock().unwrap() = Some(NO_LOCALE.into());
        }
        let mut child = match page.filter(|_| locale_works()) {
            Some(p) => locale::spawn(&mut cmd, p)?,
            None => cmd.spawn().map_err(|e| format!("Игра не запустилась: {e}"))?,
        };
        self.met.store(WAITS, Relaxed);
        if matches!(self.game.engine, Engine::Rgss | Engine::Unity) {
            if let Some(s) = self.live() {
                let (g, root) = (self.clone(), self.game.root.clone());
                std::thread::spawn(move || rgss::listen(root, s.clone(), || g.live().is_some_and(|l| Arc::ptr_eq(&l, &s))));
            }
        }
        if !self.game.engine.hosted() && !self.game.engine.silent() {
            // Скрипт для этих движков работает не в каждой игре: говорим об этом прямо
            let (g, session) = (self.clone(), self.live());
            std::thread::spawn(move || {
                let Some(s) = session else { return };
                let mine = || g.live().is_some_and(|l| Arc::ptr_eq(&l, &s));
                let mut told = false;
                for sec in 0.. {
                    std::thread::sleep(Duration::from_secs(1));
                    if s.met() || !mine() {
                        if s.met() {
                            g.met.store(MET, Relaxed);
                        }
                        break;
                    }
                    if sec == 25 {
                        g.met.store(SILENT, Relaxed);
                        *g.error.lock().unwrap() = Some(g.trouble());
                        told = true;
                    }
                }
                // Игра просто долго грузилась: жалоба больше не нужна
                if told && s.met() {
                    *g.error.lock().unwrap() = None;
                }
            });
        }
        let g = self.clone();
        std::thread::spawn(move || {
            let start = Instant::now();
            let _ = child.wait();
            // Steam и похожие запускают игру через помощника: он сразу выходит,
            // а сама игра появляется позже. Даём ей время выйти на связь.
            // Игра без нашего скрипта на связь не выходит никогда, её не ждём.
            while !g.game.engine.silent() && start.elapsed() < Duration::from_secs(45) && g.live().is_some_and(|s| !s.met()) {
                std::thread::sleep(Duration::from_millis(500));
            }
            while g.live().is_some_and(|s| s.connected()) {
                std::thread::sleep(Duration::from_secs(1));
            }
            g.finish();
        });
        Ok(())
    }

    fn window(&self, h: &tauri::AppHandle, app: &App) -> Out<()> {
        // Свой профиль у каждой игры, иначе сохранения разных игр перемешаются
        let profile = app.local.join("twine").join(&self.window);
        WebviewWindowBuilder::new(h, &self.window, WebviewUrl::CustomProtocol("obgame://localhost/".parse().unwrap()))
            .title(&self.game.name)
            .inner_size(1200.0, 800.0)
            .data_directory(profile)
            .on_navigation(|u| {
                let own = matches!(u.scheme(), "about" | "blob" | "data") || matches!(u.host_str(), Some("obgame.localhost"));
                if !own && matches!(u.scheme(), "http" | "https") {
                    let _ = tauri_plugin_opener::open_url(u.as_str(), None::<&str>);
                }
                own
            })
            .build()
            .map(|_| ())
            .map_err(|e| format!("Окно игры не открылось: {e}"))
    }

    /// Игра закрыта: убираем адрес моста, перевод оставляем.
    fn finish(&self) {
        let Some(l) = self.live.lock().unwrap().take() else { return };
        if let Some(app) = self.app.upgrade() {
            app.server.remove(&l.token);
        }
        if matches!(self.game.engine, Engine::Wolf | Engine::Rm2k) {
            launch::drop_alias(&self.game.root);
        }
        if let Err(e) = launch::restore(&self.game.root).and_then(|_| self.install(None)) {
            *self.error.lock().unwrap() = Some(e);
        }
    }

    /// Текст из файлов, которые прочитала только сама игра. В таблицу, но не переводчику.
    fn told(&self, list: Vec<(String, String)>) {
        let Ok(app) = self.app() else { return };
        let (target, engine) = (app.settings().target, self.game.engine.key());
        let found = list.into_iter().map(|(s, who)| {
            let skip = mask::looks_like_code(&s) || !mask::worth_translating(&target, &mask::strip(engine, &s));
            let who = mask::name(engine, &who);
            Found::new(s, ob_core::project::TOLD).skip(skip).by(who)
        });
        let n = self.project.lock().unwrap().told(found.collect());
        if n > 0 {
            if let Err(e) = self.save() {
                *self.error.lock().unwrap() = Some(e);
            }
        }
    }

    /// Строки, которых не оказалось в файлах: переводим, пока человек играет.
    fn catch(&self, rx: mpsc::Receiver<Vec<String>>) {
        let mut tried = HashSet::new();
        while let Ok(mut list) = rx.recv() {
            std::thread::sleep(Duration::from_millis(60));
            list.extend(rx.try_iter().flatten());
            let Ok(app) = self.app() else { return };
            if self.hidden.load(Relaxed) {
                continue;
            }
            let mut list = self.recognise(list);
            let target = app.settings().target;
            // Смотрим на текст без кодов: в `[name]` и `{b}` переводить нечего
            let engine = self.game.engine.key();
            list.retain(|s| mask::worth_translating(&target, &mask::strip(engine, s)) && !mask::looks_like_code(s) && tried.insert(s.clone()));
            let ids = self.project.lock().unwrap().played(&list);
            if !ids.is_empty() {
                if !self.busy.load(Relaxed) {
                    self.cancel.store(false, Relaxed);
                }
                match self.translate(ids, false) {
                    Ok(e) => *self.error.lock().unwrap() = e,
                    Err(e) => *self.error.lock().unwrap() = Some(e),
                }
            }
        }
    }

    pub fn cheat(&self, mut cmd: Value) -> Out<()> {
        let s = self.live().filter(|s| s.connected()).ok_or("Игра не на связи.")?;
        if cmd["op"] == "dump" {
            let t = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            cmd["id"] = t.to_string().into();
        }
        s.send(cmd);
        Ok(())
    }

    pub fn export(&self) -> Out<String> {
        let p = self.project.lock().unwrap();
        Ok(twine::export(&self.game, &p.dict(), &p.target)?.display().to_string())
    }

    fn saves_dir(&self) -> PathBuf {
        self.game.root.join(ob_core::project::DIR).join("saves")
    }

    /// Страница прислала свои сохранения: кладём копию рядом с игрой.
    pub fn keep_dump(&self, req: &Value) {
        let d = &req["state"]["dump"];
        let Some(id) = d["id"].as_str().filter(|s| s.bytes().all(|b| b.is_ascii_digit()) && !s.is_empty()) else { return };
        let p = self.saves_dir().join(format!("{id}.json"));
        if let Err(e) = files::atomic_write(&p, d["data"].to_string().as_bytes()) {
            *self.error.lock().unwrap() = Some(e);
        }
    }

    pub fn saves(&self) -> Vec<String> {
        let mut v: Vec<String> = files::walk(&self.saves_dir())
            .iter()
            .filter(|p| files::ext(p) == "json")
            .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
            .collect();
        v.sort();
        v.reverse();
        v
    }

    pub fn save_restore(&self, name: &str) -> Out<()> {
        if !self.saves().iter().any(|s| s == name) {
            return Err("Такой копии нет.".into());
        }
        let t = files::read_text(&self.saves_dir().join(format!("{name}.json")))?;
        let data: Map<String, Value> = serde_json::from_str(&t).map_err(|_| "Копия повреждена.")?;
        self.cheat(json!({"op": "restore", "data": data}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_deleted_games_are_gone() {
        let here = std::env::current_exe().unwrap();
        assert!(!gone(&here));
        assert!(gone(&here.with_file_name("no such game.exe")));
        // Флешку вынули: игры на ней не удалены
        let free = (b'A'..=b'Z').map(|c| PathBuf::from(format!("{}:\\", c as char))).find(|p| !p.exists()).unwrap();
        assert!(!gone(&free.join("Game").join("game.exe")));
    }
}
