//! Файл перевода `ob_translation/<язык>.json` рядом с игрой.

use crate::{files, mask, Found, Res};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const DIR: &str = "ob_translation";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Ещё не переведено.
    #[default]
    New,
    /// Перевела машина.
    Done,
    /// Исправил человек: машина такое больше не трогает.
    Edited,
    /// Служебная строка, оставлена как есть.
    Skip,
    /// Перевод потерял коды игры, в игру не попадает.
    Broken,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub src: String,
    #[serde(default)]
    pub tr: String,
    #[serde(default)]
    pub status: Status,
    #[serde(default)]
    pub place: String,
    /// Кто говорит.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub who: String,
}

/// Карточка персонажа: от неё зависят род и обращение в переводе ИИ.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Person {
    pub name: String,
    /// `m`, `f`, `n` или пусто: неизвестно.
    pub sex: String,
    /// Своими словами: характер, на «ты» или на «вы».
    pub note: String,
}

impl Person {
    pub fn is_blank(&self) -> bool {
        self.sex.is_empty() && self.note.trim().is_empty()
    }
}

impl Entry {
    /// Годится ли перевод для игры.
    pub fn live(&self) -> bool {
        matches!(self.status, Status::Done | Status::Edited) && !self.tr.is_empty()
    }
}

/// Номер способа поиска текста. Растёт, когда поиск стал находить больше.
const SCAN: u32 = 9;
/// Откуда строка, если в файлах её не было.
pub const PLAYED: &str = "Найдено в игре";
/// Файлы не читаются, строку прислала сама игра. На экране её ещё могло не быть.
pub const TOLD: &str = "Собрано в игре";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub version: u32,
    pub engine: String,
    pub target: String,
    /// С какого языка автора переводим. `None`: человек не выбирал.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Шрифт в игре: `None` сам, если нет букв, `always`, `off` или имя своего файла.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// На каком языке автора включена сама игра. Узнаём по строкам, которые она показала.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spoken: Option<String>,
    /// О чём игра и как её переводить: видит только ИИ.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub brief: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub people: Vec<Person>,
    /// Слова только этой игры. Важнее общего словаря.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub glossary: Vec<(String, String)>,
    pub entries: Vec<Entry>,
    #[serde(skip)]
    index: HashMap<String, usize>,
    /// Те же строки в общем виде: см. `mask::fold`.
    #[serde(skip)]
    alike: HashMap<String, usize>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Stats {
    pub total: usize,
    pub done: usize,
    pub fresh: usize,
    pub skipped: usize,
    pub broken: usize,
}

pub fn path(root: &Path, target: &str) -> PathBuf {
    root.join(DIR).join(format!("{target}.json"))
}

/// Перевод, сделанный с другого языка автора: при смене языка он ждёт здесь.
pub fn parked(root: &Path, target: &str, from: &str) -> PathBuf {
    let from: String = from.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
    root.join(DIR).join(format!("{target}.from-{}.json", if from.is_empty() { "original" } else { &from }))
}

impl Project {
    /// Перейти на другой язык автора. Готовое не пропадает: лежит рядом до возврата.
    pub fn switch(&mut self, root: &Path, now: &str, to: &str) -> Res<()> {
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        files::atomic_write(&parked(root, &self.target, now), &data)?;
        let p = parked(root, &self.target, to);
        if p.exists() {
            let mut v: Project = serde_json::from_str(&files::read_text(&p)?).map_err(|e| files::err("Файл перевода повреждён", &p, e))?;
            v.reindex();
            v.font = self.font.take();
            v.spoken = self.spoken.take();
            v.brief = std::mem::take(&mut self.brief);
            v.people = std::mem::take(&mut self.people);
            *self = v;
        }
        self.from = Some(to.into());
        self.save(root)
    }

    /// Строку показала сама игра, значит, это не служебный ключ.
    pub fn wake(&mut self, i: usize) {
        if let Some(e) = self.entries.get_mut(i).filter(|e| e.status == Status::Skip) {
            e.status = Status::New;
        }
    }

    pub fn new(engine: &str, target: &str) -> Self {
        Project { version: SCAN, engine: engine.into(), target: target.into(), from: None, font: None, spoken: None, brief: String::new(), people: vec![], glossary: vec![], entries: vec![], index: HashMap::new(), alike: HashMap::new() }
    }

    /// Файла нет: пустой проект. Файл повреждён: ошибка, а не тихая потеря правок.
    pub fn load(root: &Path, engine: &str, target: &str) -> Res<Self> {
        let p = path(root, target);
        if !p.exists() {
            return Ok(Self::new(engine, target));
        }
        let mut pr: Project = serde_json::from_str(&files::read_text(&p)?)
            .map_err(|e| files::err("Файл перевода повреждён", &p, e))?;
        pr.reindex();
        Ok(pr)
    }

    pub fn save(&self, root: &Path) -> Res<()> {
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        files::atomic_write(&path(root, &self.target), &data)
    }

    fn reindex(&mut self) {
        self.index = self.entries.iter().enumerate().map(|(i, e)| (e.src.clone(), i)).collect();
        self.alike.clear();
        (0..self.entries.len()).for_each(|i| self.note(i));
    }

    fn note(&mut self, i: usize) {
        let k = mask::fold(&self.engine, &self.entries[i].src);
        // Меню часто показывает те же слова заглавными буквами
        let big = k.to_uppercase();
        if big != k {
            self.alike.entry(big).or_insert(i);
        }
        self.alike.entry(k).or_insert(i);
    }

    /// Та же надпись, записанная чуть иначе: другое число, заглавные буквы.
    pub fn known(&self, src: &str) -> Option<usize> {
        self.find(src).or_else(|| {
            let k = mask::fold(&self.engine, src);
            self.alike.get(&k).copied().filter(|&i| self.guessed(&self.entries[i].src, &k))
        })
    }

    /// Поймёт ли скрипт в игре, что перевод `file` подходит и к надписи вида `shown`.
    /// Правила те же, что в `guess` у скриптов: иначе надпись осталась бы без перевода.
    fn guessed(&self, file: &str, shown: &str) -> bool {
        let mut seen = std::collections::HashSet::new();
        let single = regex::Regex::new(r"\d+").unwrap().find_iter(file).all(|m| seen.insert(m.as_str().to_string()));
        let tags = matches!(self.engine.as_str(), "renpy" | "godot") && mask::fold(&self.engine, file) == shown;
        single && (tags || !file.contains(['%', '<', '{', '[', '\\']))
    }

    /// Строки, которые показала игра. Возвращает те, что пора перевести.
    /// Новой строка считается, только если похожей в файлах нет.
    pub fn played(&mut self, list: &[String]) -> Vec<usize> {
        let mut out = vec![];
        for s in list {
            let same = self.find(s).or_else(|| self.known(s).filter(|&i| matches!(self.entries[i].status, Status::New | Status::Skip)));
            let Some(i) = same.or_else(|| self.merge(vec![Found::new(s.as_str(), PLAYED)]).first().copied()) else { continue };
            self.wake(i);
            if self.entries[i].status == Status::New && !out.contains(&i) {
                out.push(i);
            }
        }
        out
    }

    /// Текст, который игра собрала сама. Возвращает, сколько строк добавилось.
    /// Переводить их сразу не нужно: это бывает вся игра, а перевод может быть платным.
    pub fn told(&mut self, list: Vec<Found>) -> usize {
        let mut n = 0;
        for f in list {
            if self.known(&f.src).is_none() {
                n += self.merge(vec![f]).len();
            }
        }
        n
    }

    pub fn find(&self, src: &str) -> Option<usize> {
        self.index.get(src).copied()
    }

    /// Текст искала старая версия программы: стоит поискать заново.
    pub fn stale(&self) -> bool {
        self.version < SCAN && !self.entries.is_empty()
    }

    /// Привести список к тому, что сейчас есть в файлах игры. Готовое остаётся,
    /// правки человека и найденное во время игры тоже. Возвращает число убранных.
    pub fn sync(&mut self, found: Vec<Found>) -> usize {
        let mut old: HashMap<String, Entry> = std::mem::take(&mut self.entries).into_iter().map(|e| (e.src.clone(), e)).collect();
        let order: Vec<String> = {
            let mut v: Vec<_> = self.index.drain().collect();
            v.sort_by_key(|x| x.1);
            v.into_iter().map(|x| x.0).collect()
        };
        for f in found {
            if f.src.trim().is_empty() || self.index.contains_key(&f.src) {
                continue;
            }
            let status = if f.skip { Status::Skip } else { Status::New };
            let e = match old.remove(&f.src) {
                Some(e) if e.live() || e.status == Status::Broken => Entry { place: f.place, who: f.who, ..e },
                _ => Entry { src: f.src, tr: String::new(), status, place: f.place, who: f.who },
            };
            self.index.insert(e.src.clone(), self.entries.len());
            self.entries.push(e);
        }
        self.reindex();
        for src in order {
            let keep = |e: &Entry| {
                // Найденное в игре уходит, если теперь та же надпись есть в файлах
                let extra = || mask::mask(&self.engine, &e.src).is_empty() || mask::looks_like_code(&e.src) || self.known(&e.src).is_some_and(|i| self.entries[i].live() || !e.live());
                e.status == Status::Edited || (e.place == PLAYED || e.place == TOLD) && !extra()
            };
            if let Some(e) = old.get(&src).filter(|e| keep(e)).cloned() {
                old.remove(&src);
                self.index.insert(src, self.entries.len());
                self.entries.push(e);
                self.note(self.entries.len() - 1);
            }
        }
        self.version = SCAN;
        old.len()
    }

    /// Добавить найденное. Готовые переводы и правки не трогаем.
    pub fn merge(&mut self, found: Vec<Found>) -> Vec<usize> {
        let mut added = vec![];
        for f in found {
            if f.src.trim().is_empty() || self.index.contains_key(&f.src) {
                continue;
            }
            let status = if f.skip { Status::Skip } else { Status::New };
            self.index.insert(f.src.clone(), self.entries.len());
            added.push(self.entries.len());
            self.entries.push(Entry { src: f.src, tr: String::new(), status, place: f.place, who: f.who });
            self.note(self.entries.len() - 1);
        }
        added
    }

    /// Записать машинный перевод. Ручную правку машина не перебивает.
    pub fn set_machine(&mut self, i: usize, tr: String) -> Status {
        let engine = self.engine.clone();
        let Some(e) = self.entries.get_mut(i) else { return Status::New };
        if e.status == Status::Edited {
            return e.status;
        }
        e.status = if tr.trim().is_empty() {
            Status::New
        } else if mask::same_codes(&engine, &e.src, &tr) {
            Status::Done
        } else {
            Status::Broken
        };
        e.tr = tr;
        e.status
    }

    /// Правка человека. Пустая строка возвращает «не переведено».
    pub fn edit(&mut self, i: usize, tr: String) -> Res<Status> {
        let engine = self.engine.clone();
        let e = self.entries.get_mut(i).ok_or("Нет такой строки")?;
        e.status = if tr.trim().is_empty() {
            Status::New
        } else if mask::same_codes(&engine, &e.src, &tr) {
            Status::Edited
        } else {
            Status::Broken
        };
        e.tr = tr;
        Ok(e.status)
    }

    /// Замена в переводах. Меняет только строки из `ids`, где есть `what`. Строки, которые
    /// потеряли бы коды игры, не трогает. Возвращает прежние записи и число пропущенных.
    pub fn replace(&mut self, ids: &[usize], what: &str, to: &str, case: bool, word: bool, dry: bool) -> (Vec<Entry>, usize) {
        let (mut old, mut left) = (vec![], 0);
        if what.is_empty() {
            return (old, left);
        }
        let mut rx = regex::escape(what);
        let letter = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        if word {
            // Граница слова рядом со знаком препинания не сработала бы никогда
            rx = format!("{}{rx}{}", if letter(what.chars().next()) { r"\b" } else { "" }, if letter(what.chars().last()) { r"\b" } else { "" });
        }
        let Ok(rx) = regex::RegexBuilder::new(&rx).case_insensitive(!case).build() else { return (old, left) };
        for &i in ids {
            let Some(e) = self.entries.get_mut(i).filter(|e| e.live()) else { continue };
            // Не шаблон: `$1` в новом тексте это просто знак доллара и цифра
            let new = rx.replace_all(&e.tr, regex::NoExpand(to)).into_owned();
            if new == e.tr {
                continue;
            }
            if new.trim().is_empty() || !mask::same_codes(&self.engine, &e.src, &new) {
                left += 1;
                continue;
            }
            old.push(e.clone());
            if !dry {
                e.tr = new;
                e.status = Status::Edited;
            }
        }
        (old, left)
    }

    /// Нынешний перевод этих же строк.
    pub fn pairs(&self, list: &[Entry]) -> Vec<(String, String)> {
        list.iter().filter_map(|o| self.find(&o.src)).map(|i| (self.entries[i].src.clone(), self.entries[i].tr.clone())).collect()
    }

    /// Вернуть записи, какими они были. Строки, которых уже нет, пропускаем.
    pub fn put_back(&mut self, old: Vec<Entry>) -> usize {
        let mut n = 0;
        for o in old {
            if let Some(i) = self.find(&o.src) {
                self.entries[i].tr = o.tr;
                self.entries[i].status = o.status;
                n += 1;
            }
        }
        n
    }

    /// Кто сколько говорит. Герои с карточкой остаются в списке, даже если реплик нет.
    pub fn cast(&self) -> Vec<(Person, usize)> {
        let mut n: HashMap<&str, usize> = HashMap::new();
        self.entries.iter().filter(|e| !e.who.is_empty() && e.status != Status::Skip).for_each(|e| *n.entry(&e.who).or_default() += 1);
        for p in &self.people {
            n.entry(&p.name).or_default();
        }
        let mut v: Vec<_> = n.into_iter().map(|(w, n)| (self.people.iter().find(|p| p.name == w).cloned().unwrap_or(Person { name: w.into(), ..Default::default() }), n)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.name.cmp(&b.0.name)));
        v
    }

    pub fn set_person(&mut self, p: Person) {
        self.people.retain(|x| x.name != p.name);
        if !p.is_blank() && !p.name.trim().is_empty() {
            self.people.push(p);
        }
    }

    /// Что странного в машинном переводе строки. Правку человека не проверяем.
    pub fn flaw(&self, e: &Entry) -> Option<&'static str> {
        (e.status == Status::Done).then(|| crate::check::flaw(&self.engine, &self.target, &e.src, &e.tr)).flatten()
    }

    pub fn pending(&self) -> Vec<usize> {
        (0..self.entries.len())
            .filter(|&i| matches!(self.entries[i].status, Status::New | Status::Broken))
            .collect()
    }

    pub fn stats(&self) -> Stats {
        let mut s = Stats { total: self.entries.len(), ..Default::default() };
        for e in &self.entries {
            match e.status {
                Status::Done | Status::Edited => s.done += 1,
                Status::New => s.fresh += 1,
                Status::Skip => s.skipped += 1,
                Status::Broken => s.broken += 1,
            }
        }
        s
    }

    /// Сколько строк исправил человек и сколько подозрительных: числа на фильтрах таблицы.
    /// Отдельно от `stats` и по кускам: проверка строк дорогая, а игра в это время ждёт перевод.
    pub fn counts(&self, from: usize, count: usize) -> (usize, usize) {
        self.entries.iter().skip(from).take(count).fold((0, 0), |(edited, bad), e| (edited + (e.status == Status::Edited) as usize, bad + self.flaw(e).is_some() as usize))
    }

    /// Словарь для игры: только проверенные переводы.
    pub fn dict(&self) -> serde_json::Map<String, serde_json::Value> {
        self.entries.iter().filter(|e| e.live()).map(|e| (e.src.clone(), e.tr.clone().into())).collect()
    }
}
