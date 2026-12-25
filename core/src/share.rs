//! Обмен переводом: один файл программы, таблица Excel или CSV.
//! Файлов игры внутри нет, только строки и их перевод.

use crate::project::{Person, Project, Status};
use crate::{files, mask, zip, Res};
use serde::{Deserialize, Serialize};
use std::path::Path;

macro_rules! rx {
    ($e:expr) => {{
        static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        R.get_or_init(|| regex::Regex::new($e).unwrap())
    }};
}

/// По этой пометке свой файл отличается от любого другого JSON.
const MARK: &str = "octopusbridge-translation";
const HEAD: [&str; 5] = ["Original", "Translation", "Place", "Speaker", "Status"];

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Row {
    pub src: String,
    pub tr: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub place: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub who: String,
    /// Перевела машина, человек не проверял.
    pub machine: bool,
}

/// Перевод, который можно отдать другому человеку.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Pack {
    pub format: String,
    pub game: String,
    pub engine: String,
    pub target: String,
    pub brief: String,
    pub people: Vec<Person>,
    pub glossary: Vec<(String, String)>,
    pub rows: Vec<Row>,
}

/// Чем закончится загрузка. Сначала показываем человеку, потом меняем.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Plan {
    /// Строка была без перевода.
    pub fresh: usize,
    /// Заменится машинный перевод.
    pub changed: usize,
    /// Заменятся правки человека.
    pub own: usize,
    /// В игре таких строк нет.
    pub unknown: usize,
    /// В переводе не хватает кодов игры.
    pub broken: usize,
}

pub fn pack(p: &Project, game: &str) -> Pack {
    let rows = p.entries.iter().filter(|e| e.status != Status::Skip).map(|e| Row {
        src: e.src.clone(),
        tr: if e.live() { e.tr.clone() } else { String::new() },
        place: e.place.clone(),
        who: e.who.clone(),
        machine: e.live() && e.status == Status::Done,
    });
    Pack { format: MARK.into(), game: game.into(), engine: p.engine.clone(), target: p.target.clone(), brief: p.brief.clone(), people: p.people.clone(), glossary: p.glossary.clone(), rows: rows.collect() }
}

pub fn save(path: &Path, pack: &Pack) -> Res<()> {
    let data = match files::ext(path).as_str() {
        "xlsx" => xlsx(&table(pack)),
        "csv" => csv(&table(pack)).into_bytes(),
        _ => serde_json::to_vec_pretty(pack).map_err(|e| e.to_string())?,
    };
    files::atomic_write(path, &data)
}

pub fn load(path: &Path) -> Res<Pack> {
    let rows = match files::ext(path).as_str() {
        "xlsx" => read_xlsx(path)?,
        "csv" | "tsv" | "txt" => read_csv(&decode(&std::fs::read(path).map_err(|e| files::err("Не удалось прочитать", path, e))?)),
        _ => {
            let p: Pack = serde_json::from_str(&files::read_text(path)?).map_err(|_| "Это не файл перевода OctopusBridge.")?;
            return if p.format == MARK { Ok(p) } else { Err("Это не файл перевода OctopusBridge.".into()) };
        }
    };
    from_table(rows)
}

/// Записать чужой перевод в проект. `own`: заменять ли правки человека.
/// `dry`: только посчитать.
pub fn merge(p: &mut Project, pack: &Pack, own: bool, dry: bool) -> Res<Plan> {
    if !pack.target.is_empty() && pack.target != p.target {
        return Err(format!("Этот перевод на другой язык: {}.", pack.target));
    }
    let mut plan = Plan::default();
    for r in pack.rows.iter().filter(|r| !r.tr.trim().is_empty()) {
        // Excel меняет переносы строк, а люди добавляют пробелы по краям
        let src = r.src.replace("\r\n", "\n");
        let Some(i) = p.find(&r.src).or_else(|| p.find(&src)).or_else(|| p.find(src.trim())) else {
            plan.unknown += 1;
            continue;
        };
        let tr = r.tr.replace("\r\n", "\n");
        let e = &p.entries[i];
        if e.live() && e.tr == tr {
            continue;
        }
        if !mask::same_codes(&p.engine, &e.src, &tr) {
            plan.broken += 1;
            continue;
        }
        if e.status == Status::Edited {
            plan.own += 1;
            if !own {
                continue;
            }
        } else if e.live() {
            plan.changed += 1;
        } else {
            plan.fresh += 1;
        }
        if !dry {
            // Машинный перевод так и остаётся машинным, если он встал на пустое место
            let machine = r.machine && !e.live();
            p.entries[i].tr = tr;
            p.entries[i].status = if machine { Status::Done } else { Status::Edited };
        }
    }
    if !dry {
        if p.brief.trim().is_empty() {
            p.brief.clone_from(&pack.brief);
        }
        for x in &pack.people {
            if !p.people.iter().any(|y| y.name == x.name) {
                p.set_person(x.clone());
            }
        }
        for (a, b) in &pack.glossary {
            if !p.glossary.iter().any(|x| x.0 == *a) {
                p.glossary.push((a.clone(), b.clone()));
            }
        }
    }
    Ok(plan)
}

// ── Таблица ──

type Rows = Vec<Vec<String>>;

fn table(p: &Pack) -> Rows {
    let head = HEAD.iter().map(|s| s.to_string()).collect();
    let row = |r: &Row| vec![r.src.clone(), r.tr.clone(), r.place.clone(), r.who.clone(), if r.tr.is_empty() { "" } else if r.machine { "machine" } else { "checked" }.into()];
    std::iter::once(head).chain(p.rows.iter().map(row)).collect()
}

fn from_table(rows: Rows) -> Res<Pack> {
    let mut it = rows.into_iter().peekable();
    // Столбцы могли переставить или убрать, поэтому ищем их по названию
    let head: Vec<String> = it.peek().map(|h| h.iter().map(|s| s.trim().to_lowercase()).collect()).unwrap_or_default();
    let col = |k: usize| head.iter().position(|h| *h == HEAD[k].to_lowercase());
    let at = [col(0), col(1), col(4)];
    let at = if let [Some(a), Some(b), s] = at {
        it.next();
        (a, b, s)
    } else {
        (0, 1, None)
    };
    let cell = |r: &[String], i: usize| r.get(i).cloned().unwrap_or_default();
    let rows: Vec<Row> = it
        .map(|r| Row { src: cell(&r, at.0), tr: cell(&r, at.1), machine: at.2.is_some_and(|i| cell(&r, i).trim() == "machine"), ..Default::default() })
        .filter(|r| !r.src.trim().is_empty())
        .collect();
    if rows.iter().all(|r| r.tr.trim().is_empty()) {
        return Err("В таблице нет перевода. Оригинал должен стоять в первом столбце, перевод во втором.".into());
    }
    Ok(Pack { rows, ..Default::default() })
}

/// Excel сохраняет CSV в кодировке своей Windows, остальные в UTF-8.
fn decode(d: &[u8]) -> String {
    let (enc, d) = encoding_rs::Encoding::for_bom(d).map_or((encoding_rs::UTF_8, d), |(e, n)| (e, &d[n..]));
    match enc.decode_without_bom_handling_and_without_replacement(d) {
        Some(s) => s.into_owned(),
        None => encoding_rs::WINDOWS_1251.decode(d).0.into_owned(),
    }
}

fn csv(rows: &Rows) -> String {
    let one = |s: &String| if s.contains([',', '"', '\n', '\r', ';', '\t']) || s.trim() != s { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.clone() };
    // Метка в начале нужна Excel: без неё он не узнает UTF-8
    rows.iter().fold(String::from("\u{feff}"), |t, r| t + &r.iter().map(one).collect::<Vec<_>>().join(",") + "\r\n")
}

fn read_csv(s: &str) -> Rows {
    // Разделитель зависит от страны: смотрим на первую строку вне кавычек
    let mut quoted = false;
    let first: String = s.chars().take_while(|c| { quoted ^= *c == '"'; quoted || *c != '\n' }).collect();
    let mut inside = false;
    let bare: String = first.chars().filter(|c| { inside ^= *c == '"'; !inside }).collect();
    let sep = ['\t', ';', ','].into_iter().max_by_key(|c| bare.matches(*c).count()).unwrap();
    let (mut rows, mut row, mut cell) = (vec![], vec![], String::new());
    let mut it = s.chars().peekable();
    let mut quoted = false;
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                it.next();
                cell.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() => quoted = true,
            c if quoted => cell.push(c),
            c if c == sep => row.push(std::mem::take(&mut cell)),
            '\r' if it.peek() == Some(&'\n') => {}
            '\n' => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

// ── Excel ──

fn xml(s: &str) -> String {
    // Такая запись в самом тексте значила бы для Excel код символа
    let s = rx!(r"_(x[0-9A-Fa-f]{4}_)").replace_all(s, "_x005F_$1");
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out += "&amp;",
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            '"' => out += "&quot;",
            '\n' => out += "&#10;",
            '\t' => out.push(c),
            // Такие символы XML не допускает, у Excel для них своя запись
            c if (c as u32) < 0x20 => out += &format!("_x{:04X}_", c as u32),
            c => out.push(c),
        }
    }
    out
}

fn xlsx(rows: &Rows) -> Vec<u8> {
    let mut sheet = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews><cols><col min=\"1\" max=\"2\" width=\"60\" customWidth=\"1\"/><col min=\"3\" max=\"5\" width=\"18\" customWidth=\"1\"/></cols><sheetData>");
    for (n, r) in rows.iter().enumerate() {
        sheet += &format!("<row r=\"{}\">", n + 1);
        for (k, c) in r.iter().enumerate().filter(|c| !c.1.is_empty()) {
            // Строкой, а не числом и не формулой: «=1+1» из игры Excel считать не станет
            sheet += &format!("<c r=\"{}{}\" t=\"inlineStr\" s=\"1\"><is><t xml:space=\"preserve\">{}</t></is></c>", (b'A' + k as u8) as char, n + 1, xml(c));
        }
        sheet += "</row>";
    }
    sheet += "</sheetData></worksheet>";
    let head = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";
    let main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let own = "http://schemas.openxmlformats.org/package/2006/relationships";
    let kind = "application/vnd.openxmlformats-officedocument.spreadsheetml";
    zip::write(&[
        ("[Content_Types].xml", format!("{head}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"{kind}.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"{kind}.worksheet+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"{kind}.styles+xml\"/></Types>").into_bytes()),
        ("_rels/.rels", format!("{head}<Relationships xmlns=\"{own}\"><Relationship Id=\"rId1\" Type=\"{rel}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>").into_bytes()),
        ("xl/workbook.xml", format!("{head}<workbook xmlns=\"{main}\" xmlns:r=\"{rel}\"><sheets><sheet name=\"Translation\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>").into_bytes()),
        ("xl/_rels/workbook.xml.rels", format!("{head}<Relationships xmlns=\"{own}\"><Relationship Id=\"rId1\" Type=\"{rel}/worksheet\" Target=\"worksheets/sheet1.xml\"/><Relationship Id=\"rId2\" Type=\"{rel}/styles\" Target=\"styles.xml\"/></Relationships>").into_bytes()),
        ("xl/styles.xml", format!("{head}<styleSheet xmlns=\"{main}\"><fonts count=\"1\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts><fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills><borders count=\"1\"><border/></borders><cellStyleXfs count=\"1\"><xf/></cellStyleXfs><cellXfs count=\"2\"><xf xfId=\"0\"/><xf xfId=\"0\" numFmtId=\"49\" applyNumberFormat=\"1\" applyAlignment=\"1\"><alignment vertical=\"top\" wrapText=\"1\"/></xf></cellXfs></styleSheet>").into_bytes()),
        ("xl/worksheets/sheet1.xml", sheet.into_bytes()),
    ])
}

/// Текст ячейки: все куски `<t>` подряд, без подсказок чтения над иероглифами.
fn plain(s: &str) -> String {
    let s = rx!(r"(?s)<(?:\w+:)?rPh\b.*?</(?:\w+:)?rPh>").replace_all(s, "");
    let t: String = rx!(r"(?s)<(?:\w+:)?t(?:\s[^>]*)?>(.*?)</(?:\w+:)?t>").captures_iter(&s).map(|c| mask::unescape(&c[1])).collect();
    rx!(r"_x([0-9A-Fa-f]{4})_").replace_all(&t, |c: &regex::Captures| u32::from_str_radix(&c[1], 16).ok().and_then(char::from_u32).map(String::from).unwrap_or_default()).replace("\r\n", "\n")
}

fn read_xlsx(path: &Path) -> Res<Rows> {
    const BAD: &str = "Таблица не читается. Сохраните её в Excel ещё раз, в формате xlsx.";
    let z = zip::Zip::open(path).ok_or(BAD)?;
    let text = |n: &str| z.read(n).ok().map(|d| String::from_utf8_lossy(&d).into_owned());
    let shared: Vec<String> = text("xl/sharedStrings.xml").map(|t| rx!(r"(?s)<(?:\w+:)?si\b[^>]*?(?:/>|>(.*?)</(?:\w+:)?si>)").captures_iter(&t).map(|c| c.get(1).map_or(String::new(), |m| plain(m.as_str()))).collect()).unwrap_or_default();
    // Первый лист книги: порядок в архиве с порядком вкладок не связан
    let first = text("xl/workbook.xml").zip(text("xl/_rels/workbook.xml.rels")).and_then(|(b, r)| {
        let id = rx!(r#"<(?:\w+:)?sheet\b[^>]*?\br:id="([^"]+)""#).captures(&b)?[1].to_string();
        let rel = rx!(r"<Relationship\b[^>]*>").find_iter(&r).find(|m| m.as_str().contains(&format!("Id=\"{id}\"")))?;
        let to = rx!(r#"Target="([^"]+)""#).captures(rel.as_str())?[1].to_string();
        Some(to.strip_prefix('/').map(String::from).unwrap_or(format!("xl/{to}")))
    });
    let sheet = first.and_then(|n| text(&n)).or_else(|| text("xl/worksheets/sheet1.xml")).ok_or(BAD)?;
    let mut rows = vec![];
    for r in rx!(r"(?s)<(?:\w+:)?row\b[^>]*?(?:/>|>(.*?)</(?:\w+:)?row>)").captures_iter(&sheet) {
        let mut row: Vec<String> = vec![];
        for c in rx!(r"(?s)<(?:\w+:)?c\b([^>]*?)(?:/>|>(.*?)</(?:\w+:)?c>)").captures_iter(r.get(1).map_or("", |m| m.as_str())) {
            let (attr, body) = (&c[1], c.get(2).map_or("", |m| m.as_str()));
            // Пустые ячейки Excel пропускает, поэтому столбец берём из адреса
            let at = rx!(r#"\br="([A-Z]+)\d+""#).captures(attr).map_or(row.len(), |a| a[1].bytes().fold(0, |n, b| n * 26 + (b - b'A') as usize + 1) - 1);
            if at > 50 {
                continue;
            }
            let v = rx!(r"(?s)<(?:\w+:)?v(?:\s[^>]*)?>(.*?)</(?:\w+:)?v>").captures(body).map(|v| mask::unescape(&v[1]));
            let s = match v {
                Some(v) if attr.contains("t=\"s\"") => v.trim().parse::<usize>().ok().and_then(|i| shared.get(i)).cloned().unwrap_or_default(),
                Some(v) => v,
                None => plain(body),
            };
            row.resize(row.len().max(at + 1), String::new());
            row[at] = s;
        }
        rows.push(row);
    }
    Ok(rows)
}

/// Слова одной игры важнее общих.
pub fn glossary(own: &[(String, String)], all: &[(String, String)]) -> Vec<(String, String)> {
    let mut v = own.to_vec();
    v.extend(all.iter().filter(|(a, _)| !own.iter().any(|x| x.0.trim() == a.trim())).cloned());
    v
}
