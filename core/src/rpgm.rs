//! RPG Maker MV и MZ: извлечение из `data/*.json` и установка плагина.
//! Файлы `data` не меняем: плагин подменяет текст в момент показа.

use crate::detect::Game;
use crate::lang::Lang;
use crate::{files, mask, Found, Res};
use serde_json::Value;
use std::path::{Path, PathBuf};

macro_rules! rx {
    ($e:expr) => {{
        static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        R.get_or_init(|| regex::Regex::new($e).unwrap())
    }};
}

const PLUGIN: &str = "OctopusBridge";
const HOOK: &str = concat!(include_str!("../hooks/window.js"), "\n", include_str!("../hooks/rpgmaker.js"));
pub(crate) const WINDOW: &str = include_str!("../hooks/window.js");
pub(crate) const PLAY: &str = include_str!("../hooks/rpgmaker.js");

/// Где лежат `js` и `data`. MV кладёт их в `www`, MZ в корень,
/// а сборки на NW.js и Electron ещё и в свою папку.
pub fn loose(root: &Path) -> Option<PathBuf> {
    ["", "www", "package.nw", "package.nw/www", "resources/app", "resources/app/www"]
        .iter()
        .map(|d| if d.is_empty() { root.to_path_buf() } else { root.join(d) })
        .find(|d| d.join("js/rmmz_core.js").is_file() || d.join("js/rpg_core.js").is_file())
}

/// Папка с кодом и данными. У игры в архиве это их копия, см. `packed`.
pub fn base(root: &Path) -> PathBuf {
    let copy = || Some(root.join(crate::packed::DIR)).filter(|d| d.is_dir());
    loose(root).or_else(copy).unwrap_or_else(|| root.to_path_buf())
}

pub(crate) fn title(system: &str) -> Option<String> {
    let v: Value = serde_json::from_str(system).ok()?;
    v["gameTitle"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

pub(crate) fn version(name: &str, core: &str) -> String {
    rx!(r#"RPGMAKER_VERSION\s*=\s*["']([\d.]+)["']"#).captures(core).map_or(name.into(), |c| format!("{name} {}", &c[1]))
}

/// «RPG Maker MV 1.6.2»: версия записана в ядре движка.
pub fn label(base: &Path) -> String {
    let mz = base.join("js/rmmz_core.js");
    let (name, file) = if mz.is_file() { ("RPG Maker MZ", mz) } else { ("RPG Maker MV", base.join("js/rpg_core.js")) };
    version(name, &files::read_text(&file).unwrap_or_default())
}

#[derive(Default)]
struct Out(Vec<Found>, Lang, String, Vec<String>);

/// Имена героев по номерам: в репликах их пишут кодом `\N[1]`.
fn heroes(data: &Path) -> Vec<String> {
    let v: Value = files::read_text(&data.join("Actors.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    arr(&v).map(|a| a["name"].as_str().unwrap_or_default().to_string()).collect()
}

impl Out {
    /// Имя говорящего без кодов.
    fn hero(&self, s: &str) -> String {
        let s = rx!(r"(?i)\\n\[(\d+)\]").replace_all(s, |c: &regex::Captures| c[1].parse().ok().and_then(|i: usize| self.3.get(i).cloned()).unwrap_or_default());
        mask::name("rpgmaker", &s)
    }

    fn add(&mut self, v: &Value, place: &str) {
        if let Some(s) = v.as_str() {
            self.text(s, place);
        }
    }

    fn text(&mut self, s: &str, place: &str) {
        let shown = self.1.shown(s);
        self.push(shown.as_deref().unwrap_or(s), place);
    }

    /// Реплика из нескольких строк. Свои словари игр подменяют каждую отдельно.
    fn lines(&mut self, lines: &[&str], place: &str) {
        let shown: Vec<String> = lines.iter().map(|l| self.1.shown(l).unwrap_or_else(|| l.to_string())).collect();
        self.push(&shown.join("\n"), place);
    }

    fn push(&mut self, s: &str, place: &str) {
        let s = norm(s);
        // Имя внутри реплики: \n<Имя>, так его пишут популярные плагины
        if let Some(c) = name_box().captures(&s) {
            self.0.push(Found::new(c[1].trim(), "Имя"));
        }
        if s.chars().any(char::is_alphabetic) {
            let skip = mask::looks_like_code(&s);
            let who = if place == "Имя" { "" } else { self.2.as_str() };
            self.0.push(Found::new(s, place).skip(skip).by(who));
        }
    }
}

fn name_box() -> &'static regex::Regex {
    rx!(r"(?i)\\n[a-z]?<([^<>\\]+)>")
}

fn cjk(s: &str) -> bool {
    s.chars().any(mask::is_cjk)
}

/// Похоже ли значение из плагина или скрипта на надпись. В игре мы меняем
/// только показ, поэтому лишняя строка не навредит, но замусорит таблицу.
fn plugin_text(s: &str, key: &str) -> bool {
    let s = s.trim();
    if s.len() < 2 || s.chars().count() > 1500 || !s.chars().any(char::is_alphabetic) || mask::looks_like_code(s) {
        return false;
    }
    if rx!(r"(?i)^(true|false|null|none|undefined|on|off|auto|left|right|center)$|\$game|\$data|=>|===|&&|\|\||\bfunction\b|\breturn\b|\bthis\.|\);|^rgba?\(|^eval\b").is_match(s) {
        return false;
    }
    let word = rx!(r"(?i)text|name|label|title|command|message|desc|term|format|word|caption|help|vocab");
    cjk(s) || s.contains(char::is_whitespace) || (word.is_match(key) && s.starts_with(char::is_uppercase))
}

/// Строки внутри значения: плагины хранят списки и структуры как JSON в строке.
fn leaves(out: &mut Out, v: &Value, key: &str, place: &str) {
    match v {
        Value::String(s) => {
            let t = s.trim();
            if t.starts_with(['[', '{', '"']) {
                if let Ok(inner) = serde_json::from_str::<Value>(t) {
                    return leaves(out, &inner, key, place);
                }
            }
            if plugin_text(s, key) {
                out.text(s, place);
            } else if mask::looks_like_word(s) {
                // Одно слово бывает и ключом: переведём, только если игра его покажет
                out.0.push(Found::new(norm(s), place).skip(true));
            }
        }
        Value::Array(a) => a.iter().for_each(|x| leaves(out, x, key, place)),
        Value::Object(o) => o.iter().for_each(|(k, x)| leaves(out, x, k, place)),
        _ => {}
    }
}

/// Надписи в скриптах событий: `$gameMessage.add("...")` и подобное.
fn script(out: &mut Out, code: &str, place: &str) {
    for c in rx!(r#""((?:[^"\\\n]|\\.)*)"|'((?:[^'\\\n]|\\.)*)'|`((?:[^`\\$]|\\.)*)`"#).captures_iter(code) {
        let raw = c.get(1).or(c.get(2)).or(c.get(3)).map_or("", |m| m.as_str());
        let s = unquote(raw);
        if plugin_text(&s, "") {
            out.text(&s, place);
        }
    }
}

fn unquote(raw: &str) -> String {
    raw.replace("\\n", "\n").replace("\\\"", "\"").replace("\\'", "'").replace("\\\\", "\\")
}

/// Тот же вид строки, в котором её ищет плагин.
fn norm(s: &str) -> String {
    s.replace('\r', "").trim().to_string()
}

const TABLES: [&str; 11] = ["Actors", "Classes", "Skills", "Items", "Weapons", "Armors", "Enemies", "States", "System", "CommonEvents", "Troops"];

fn is_map(name: &str) -> bool {
    name.len() == 6 && name.starts_with("Map") && name[3..].bytes().all(|b| b.is_ascii_digit())
}

/// Карты и таблицы, которые не читаются. Без папки `data` не прочитано ничего.
pub fn gaps(game: &Game) -> usize {
    let data = base(&game.root).join("data");
    let list: Vec<PathBuf> = files::walk(&data)
        .into_iter()
        .filter(|p| files::ext(p) == "json" && p.parent() == Some(&data))
        .filter(|p| p.file_stem().is_some_and(|n| is_map(&n.to_string_lossy()) || TABLES.contains(&&*n.to_string_lossy())))
        .collect();
    if list.is_empty() {
        return 1;
    }
    list.iter().filter(|p| files::read_text(p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).is_none()).count()
}

pub fn extract(game: &Game, from: Option<&str>) -> Res<Vec<Found>> {
    let data = base(&game.root).join("data");
    if !data.is_dir() {
        return Err("В игре нет папки data.".into());
    }
    let root = base(&game.root);
    let mut out = Out(vec![], Lang::load(&root, from), String::new(), heroes(&data));
    let code = code(&root);
    let mut names = Out::default();
    let mut maps = 0;
    for p in files::walk(&data) {
        let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if files::ext(&p) != "json" || p.parent() != Some(&data) || out.1.files.contains(&p) {
            continue;
        }
        let is_map = is_map(&name);
        let known = is_map || TABLES.contains(&name.as_str());
        // Анимации и тайлы это только имена файлов
        if matches!(name.as_str(), "Animations" | "Tilesets") {
            continue;
        }
        // Черновики и отчёты автора игра не открывает: их имён нет в её коде
        let stem = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '_' || c == '-');
        if !known && name != "MapInfos" && !code.contains(stem) {
            continue;
        }
        let v: Value = match serde_json::from_str(&files::read_text(&p)?) {
            Ok(v) => v,
            // Один битый файл не повод бросать всю игру
            Err(_) => continue,
        };
        if is_map {
            maps += 1;
            out.add(&v["displayName"], "Название карты");
            for ev in arr(&v["events"]) {
                pages(&mut out, ev, &format!("Карта {}", &name[3..]));
            }
        } else if known {
            database(&mut out, &name, &v);
            service(&mut names, &name, &v);
        } else if name == "MapInfos" {
            service(&mut names, &name, &v);
        } else if !out.1.draft(&v) {
            // Свои данные плагинов: задания, бестиарии, письма
            leaves(&mut out, &v, "", "Данные плагинов");
        }
    }
    plugins(&mut out, &game.root);
    let rest: Vec<String> = out.1.rest().map(String::from).collect();
    rest.iter().for_each(|s| out.push(s, "Словарь игры"));
    out.0.append(&mut names.0);
    if maps == 0 && out.0.is_empty() {
        return Err("Не удалось прочитать данные игры: возможно, они зашифрованы.".into());
    }
    Ok(out.0)
}

/// Весь код игры одной строкой, без ядра движка.
fn code(base: &Path) -> String {
    let js = base.join("js");
    files::walk(&js)
        .iter()
        .filter(|p| files::ext(p) == "js" && !p.ends_with("OctopusBridge.js"))
        .filter(|p| !p.strip_prefix(&js).is_ok_and(|r| r.starts_with("libs")))
        .filter_map(|p| files::read_text(p).ok())
        .collect()
}

/// Названия, которых нет в самой игре, но они видны в читах и на карте.
fn service(out: &mut Out, name: &str, v: &Value) {
    let place = "Для читов";
    match name {
        "System" => ["variables", "switches"].iter().for_each(|k| arr(&v[*k]).for_each(|s| out.add(s, place))),
        "MapInfos" | "CommonEvents" => arr(v).for_each(|e| out.add(&e["name"], place)),
        _ => {}
    }
}

/// Настройки включённых плагинов: пункты меню, подписи, сообщения.
fn plugins(out: &mut Out, root: &Path) {
    let Some(list) = list_path(root).and_then(|p| files::read_text(&p).ok()).and_then(|t| parse_list(&t)) else { return };
    for p in list.iter().filter(|p| p["status"] == true) {
        leaves(out, &p["parameters"], "", "Плагины");
        // Надписи, вписанные прямо в код плагина: берём только то, что он рисует
        let Some(t) = p["name"].as_str().and_then(|n| files::read_text(&base(root).join("js/plugins").join(format!("{n}.js"))).ok()) else { continue };
        for c in rx!(r#"(?:\b(?:drawText|drawTextEx|addCommand|setText|PIXI\.Text)|\$gameMessage\.add)\(\s*(?:"((?:[^"\\\n]|\\.)*)"|'((?:[^'\\\n]|\\.)*)')\s*[,)]"#).captures_iter(&t) {
            let s = unquote(c.get(1).or(c.get(2)).map_or("", |m| m.as_str()));
            if plugin_text(&s, "text") {
                out.text(&s, "Плагины");
            }
        }
    }
}

fn arr(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

fn pages(out: &mut Out, ev: &Value, place: &str) {
    for p in arr(&ev["pages"]) {
        commands(out, &p["list"], place);
    }
}

fn database(out: &mut Out, name: &str, v: &Value) {
    let fields: &[&str] = match name {
        "Actors" => &["name", "nickname", "profile"],
        "Classes" | "Enemies" => &["name"],
        "Skills" => &["name", "description", "message1", "message2"],
        "Items" | "Weapons" | "Armors" => &["name", "description"],
        "States" => &["name", "message1", "message2", "message3", "message4"],
        _ => &[],
    };
    let place = match name {
        "Actors" => "Персонажи",
        "Classes" => "Классы",
        "Enemies" => "Враги",
        "Skills" => "Навыки",
        "Items" => "Предметы",
        "Weapons" => "Оружие",
        "Armors" => "Броня",
        "States" => "Состояния",
        _ => "Меню",
    };
    match name {
        "CommonEvents" => arr(v).for_each(|e| commands(out, &e["list"], "Общие события")),
        "Troops" => arr(v).for_each(|e| pages(out, e, "Бой")),
        "System" => {
            out.add(&v["gameTitle"], "Название игры");
            out.add(&v["currencyUnit"], place);
            for k in ["elements", "skillTypes", "weaponTypes", "armorTypes", "equipTypes"] {
                arr(&v[k]).for_each(|s| out.add(s, place));
            }
            for k in ["basic", "commands", "params"] {
                arr(&v["terms"][k]).for_each(|s| out.add(s, place));
            }
            for s in v["terms"]["messages"].as_object().into_iter().flat_map(|m| m.values()) {
                out.add(s, "Сообщения");
            }
        }
        _ => {
            for row in arr(v) {
                for f in fields {
                    out.add(&row[*f], place);
                }
            }
        }
    }
}

/// Реплика это несколько команд 401 подряд: собираем её целиком,
/// иначе переводчик получает обрывки фраз.
fn commands(out: &mut Out, list: &Value, place: &str) {
    let cmds: Vec<&Value> = arr(list).collect();
    let code = |i: usize| cmds.get(i).and_then(|c| c["code"].as_i64()).unwrap_or(0);
    let mut i = 0;
    while i < cmds.len() {
        let p = &cmds[i]["parameters"];
        match code(i) {
            c @ (401 | 405) => {
                let mut lines = vec![];
                while code(i) == c {
                    lines.push(cmds[i]["parameters"][0].as_str().unwrap_or_default());
                    i += 1;
                }
                out.lines(&lines, place);
                continue;
            }
            101 => {
                out.add(&p[4], "Имя");
                // MZ пишет говорящего в самой команде, у MV этого поля нет
                let name = p[4].as_str().map(|s| out.1.shown(s).unwrap_or_else(|| s.into())).unwrap_or_default();
                let mut lines = vec![];
                while code(i + 1) == 401 {
                    i += 1;
                    lines.push(cmds[i]["parameters"][0].as_str().unwrap_or_default());
                }
                out.2 = out.hero(&name);
                if !lines.is_empty() {
                    out.lines(&lines, place);
                }
                out.2.clear();
            }
            102 => arr(&p[0]).for_each(|s| out.add(s, &format!("{place}, выбор"))),
            320 | 324 | 325 => out.add(&p[1], "Персонажи"),
            // Присвоить переменной строку можно только скриптом
            122 if p[3] == 4 => script(out, p[4].as_str().unwrap_or_default(), place),
            355 => {
                let mut code_text = p[0].as_str().unwrap_or_default().to_string();
                while code(i + 1) == 655 {
                    i += 1;
                    code_text.push('\n');
                    code_text.push_str(cmds[i]["parameters"][0].as_str().unwrap_or_default());
                }
                script(out, &code_text, place);
            }
            // MV: команда плагина одной строкой, надписи среди слов
            356 => {
                for w in p[0].as_str().unwrap_or_default().split_whitespace().skip(1).filter(|w| cjk(w)) {
                    out.text(w, "Плагины");
                }
            }
            // MZ: у команды плагина именованные значения
            357 => leaves(out, &p[3], "", "Плагины"),
            _ => {}
        }
        i += 1;
    }
}

fn list_path(root: &Path) -> Option<PathBuf> {
    Some(base(root).join("js/plugins.js")).filter(|p| p.is_file())
}

/// Список плагинов. Нужен только для чтения надписей: сам файл не переписываем.
fn parse_list(t: &str) -> Option<Vec<Value>> {
    let a = t.find("$plugins").and_then(|i| t[i..].find('[').map(|j| i + j))?;
    if let Some(Ok(v)) = serde_json::Deserializer::from_str(&t[a..]).into_iter::<Vec<Value>>().next() {
        return Some(v);
    }
    // Правленные руками списки бывают с лишней запятой в конце
    let b = t.rfind(']').filter(|b| *b > a)? + 1;
    serde_json::from_str(&rx!(r",(\s*\])$").replace(&t[a..b], "$1")).ok()
}

const OPEN: &str = "\n/*OctopusBridge*/";
const CLOSE: &str = "/*OctopusBridge end*/";

/// Дописываем в конец `plugins.js` свой кусок и ничего больше не трогаем:
/// при откате файл возвращается байт в байт. Заодно выключаем плагины
/// старой версии программы, иначе они переводили бы игру вместе с нами.
fn edit_list(p: &Path, on: bool) -> Res<()> {
    let mut t = std::fs::read(p).map_err(|e| files::err("Не удалось прочитать", p, e))?;
    let was = t.clone();
    if find(&t, "{\"name\":\"OctopusBridge\"").is_some() {
        // Первая сборка вписывала плагин в сам список, берём оригинал из копии
        t = files::read_backup(p)?;
    }
    cut(&mut t, OPEN, CLOSE);
    if on {
        if find(&t, "$plugins").is_none() {
            return Err("В js/plugins.js нет списка плагинов, файл не тронут.".into());
        }
        files::backup_once(p)?;
        let add = format!(
            "{OPEN};$plugins.forEach(function(p){{if(p.name==='octopus_ob'||p.name==='ob_runtime')p.status=false;}});\
             $plugins.push({{name:'{PLUGIN}',status:true,description:'',parameters:{{}}}});{CLOSE}"
        );
        t.extend(add.as_bytes());
    }
    if t == was { Ok(()) } else { files::atomic_write(p, &t) }
}

fn find(t: &[u8], s: &str) -> Option<usize> {
    t.windows(s.len()).position(|w| w == s.as_bytes())
}

/// Убрать свой кусок вместе с метками.
fn cut(t: &mut Vec<u8>, open: &str, close: &str) {
    if let (Some(a), Some(b)) = (find(t, open), find(t, close)) {
        if a < b {
            t.drain(a..b + close.len());
        }
    }
}

const PAGE_OPEN: &str = "<!--OctopusBridge-->";
const PAGE_CLOSE: &str = "<!--OctopusBridge end-->";

/// Авторы MV иногда склеивают все плагины в один файл, и списка в игре нет.
/// Тогда нас подключает сама страница, сразу после `main.js`: движок уже
/// загружен, а игра начнётся только по готовности страницы. У MZ движок
/// загружает сам `main.js`, поэтому встаём последними в его же очередь.
fn edit_page(p: &Path, on: bool) -> Res<()> {
    let mut t = std::fs::read(p).map_err(|e| files::err("Не удалось прочитать", p, e))?;
    let was = t.clone();
    cut(&mut t, PAGE_OPEN, PAGE_CLOSE);
    if on {
        static R: std::sync::OnceLock<regex::bytes::Regex> = std::sync::OnceLock::new();
        let r = R.get_or_init(|| {
            regex::bytes::Regex::new(r#"(?is-u)<!--.*?-->|<script\b[^>]*\bsrc\s*=\s*["']?(?:\./)?js/(rpg_core|main)\.js\b[^>]*>\s*</script\s*>"#).unwrap()
        });
        let mz = p.with_file_name("js").join("rmmz_core.js").is_file();
        let mut core = mz;
        let mut at = None;
        for c in r.captures_iter(&t) {
            match c.get(1).map(|m| m.as_bytes().eq_ignore_ascii_case(b"main")) {
                Some(true) if core => at = Some(c.get(0).unwrap().end()),
                Some(false) => core = true,
                _ => {}
            }
        }
        let at = at.ok_or(NOWHERE)?;
        files::backup_once(p)?;
        let tag = if mz {
            format!("<script>(function(){{var s=document.createElement('script');s.src='js/plugins/{PLUGIN}.js';s.async=false;(document.body||document.head).appendChild(s);}})();</script>")
        } else {
            format!("<script type=\"text/javascript\" src=\"js/plugins/{PLUGIN}.js\"></script>")
        };
        let add = format!("{PAGE_OPEN}{tag}{PAGE_CLOSE}");
        t.splice(at..at, add.into_bytes());
    }
    if t == was { Ok(()) } else { files::atomic_write(p, &t) }
}

/// Страница игры. Её имя записано в `package.json`, обычно это `index.html`.
fn page_path(root: &Path) -> PathBuf {
    let base = base(root);
    let own = [root, &base].iter().find_map(|d| {
        let v: Value = serde_json::from_str(&files::read_text(&d.join("package.json")).ok()?).ok()?;
        let main = v["main"].as_str()?.split(['?', '#']).next()?.trim_start_matches("./");
        let p = d.join(main);
        (matches!(files::ext(&p).as_str(), "html" | "htm") && p.is_file() && p.parent() == Some(&base)).then_some(p)
    });
    own.unwrap_or_else(|| base.join("index.html"))
}

/// Загружает ли игра `plugins.js`: он мог остаться от автора без дела.
fn list_used(page: &Path) -> bool {
    let Ok(t) = files::read_text(page) else { return true };
    let main = files::read_text(&page.with_file_name("js").join("main.js")).unwrap_or_default();
    rx!(r"(?s)<!--.*?-->").replace_all(&t, "").contains("plugins.js") || main.contains("plugins.js")
}

const NOWHERE: &str = "В игре нет js/plugins.js, а её страница устроена необычно: подключить перевод некуда.";

pub(crate) fn fill(hook: &str, dict: &serde_json::Map<String, Value>, link: Option<&str>, target: &str, swap: &impl serde::Serialize) -> String {
    hook.replacen("__SWAP__", &serde_json::to_string(swap).unwrap(), 1)
        .replacen("__LINK__", &serde_json::to_string(&link).unwrap(), 1)
        .replacen("__LANG__", &format!("\"{target}\""), 1)
        .replacen("__DICT__", &script_json(dict), 1)
}

/// Поставить плагин. `link`: адрес моста, если игру запускает программа.
pub fn install(root: &Path, dict: &serde_json::Map<String, Value>, link: Option<&str>, target: &str, from: Option<&str>) -> Res<()> {
    let swap = from.map(|f| crate::lang::swap(&base(root), f)).unwrap_or_default();
    let js = fill(HOOK, dict, link, target, &swap);
    let hook = base(root).join("js/plugins").join(format!("{PLUGIN}.js"));
    let page = page_path(root);
    let list = list_path(root);
    if list.is_none() && !page.is_file() {
        return Err(NOWHERE.into());
    }
    let good = |p: &PathBuf| list_used(&page) && std::fs::read(p).is_ok_and(|t| find(&t, "$plugins").is_some());
    // Сначала сам плагин, потом запись о нём: иначе игра упадёт на недостающем файле
    files::atomic_write(&hook, js.as_bytes())?;
    let done = match &list {
        Some(p) if good(p) || !page.is_file() => edit_list(p, true),
        // Необычную страницу не поняли: остаётся обычный способ
        Some(p) => edit_page(&page, true).or_else(|_| edit_list(p, true)),
        None => edit_page(&page, true),
    };
    done.inspect_err(|_| drop_hook(&hook))
}

pub fn uninstall(root: &Path) -> Res<()> {
    let page = page_path(root);
    let list = list_path(root);
    if let Some(p) = &list {
        edit_list(p, false)?;
    }
    if page.is_file() {
        edit_page(&page, false)?;
    }
    let hook = base(root).join("js/plugins").join(format!("{PLUGIN}.js"));
    files::remove(&hook)?;
    drop_hook(&hook);
    list.iter().chain([&page]).for_each(|p| files::drop_backup(p));
    Ok(())
}

/// Папку `plugins` могли создать мы сами. Непустую система удалить не даст.
fn drop_hook(hook: &Path) {
    let _ = std::fs::remove_file(hook);
    let _ = hook.parent().map(std::fs::remove_dir);
}

/// JSON, безопасный внутри скрипта: старые движки спотыкаются об U+2028.
pub fn script_json(v: &serde_json::Map<String, Value>) -> String {
    serde_json::to_string(v)
        .unwrap()
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
        .replace("</", "<\\/")
}
