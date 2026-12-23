//! Готовые слова игр: пункты меню, которые машинный перевод без окружения путает.
//! «Save» у него бывает «Спасти», а «Load» становится «Нагрузкой».

use std::collections::HashMap;
use std::sync::OnceLock;

/// Столбцы: английский, японский, китайский, русский, украинский. Через черту варианты.
const TABLE: &str = include_str!("words.tsv");
const LANGS: [&str; 5] = ["en", "ja", "zh-CN", "ru", "uk"];

/// Пары «слово, перевод» для этого языка. Пусто: для него набора пока нет.
pub fn ready(target: &str) -> Vec<(String, String)> {
    let Some(to) = LANGS.iter().position(|l| *l == target) else { return vec![] };
    let mut out = vec![];
    for row in TABLE.lines() {
        let cells: Vec<&str> = row.split('\t').collect();
        let Some(tr) = cells.get(to).and_then(|c| c.split('|').next()) else { continue };
        // Ищем только в языках, с которых переводят игры
        for (_, cell) in cells.iter().enumerate().take(3).filter(|(i, _)| *i != to) {
            out.extend(cell.split('|').map(|w| (w.to_string(), tr.to_string())));
        }
    }
    out
}

/// Строка целиком это пункт меню. Внутри предложений слова не трогаем: там они значат другое.
pub fn find(target: &str, src: &str) -> Option<String> {
    static MAPS: OnceLock<HashMap<&str, HashMap<String, String>>> = OnceLock::new();
    let maps = MAPS.get_or_init(|| {
        LANGS.iter().map(|l| {
            let mut m = HashMap::new();
            for (a, b) in ready(l) {
                // Одно слово в двух языках: важнее первый столбец
                m.entry(a.to_lowercase()).or_insert(b);
            }
            (*l, m)
        }).collect()
    });
    let word = src.trim();
    let tr = maps.get(target)?.get(&word.to_lowercase())?;
    let letters = || word.chars().filter(|c| c.is_alphabetic());
    let shout = letters().count() > 2 && letters().all(char::is_uppercase);
    Some(if shout { tr.to_uppercase() } else { tr.clone() })
}

/// Прочитать словарь из файла: «слово = перевод» или два столбца через табуляцию.
pub fn parse(text: &str) -> Vec<(String, String)> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('\t').or_else(|| l.split_once(" = ")).or_else(|| l.split_once('=')))
        .map(|(a, b)| (a.trim().to_string(), b.trim().to_string()))
        .filter(|(a, b)| !a.is_empty() && !b.is_empty())
        .collect()
}

pub fn text(list: &[(String, String)]) -> String {
    // Табуляция, а не «=»: знак равенства бывает и в самом слове. Метка в начале нужна Блокноту и Excel
    let one = |s: &str| s.replace(['\t', '\r', '\n'], " ");
    list.iter().fold(String::from("\u{feff}"), |t, (a, b)| t + &one(a) + "\t" + &one(b) + "\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_words() {
        assert_eq!(find("ru", "New Game").as_deref(), Some("Новая игра"));
        assert_eq!(find("ru", " SAVE ").as_deref(), Some("СОХРАНИТЬ"));
        assert_eq!(find("uk", "つづきから").as_deref(), Some("Продовжити"));
        assert_eq!(find("en", "设置").as_deref(), Some("Options"));
        assert_eq!(find("ru", "Save the village"), None);
        // Для этих языков набора нет: молча подставлять чужой нельзя
        assert!(find("de", "Save").is_none() && ready("de").is_empty());
        assert!(TABLE.lines().all(|l| l.split('\t').count() == 5 && l.split('\t').all(|c| c.split('|').all(|w| !w.trim().is_empty()))));
    }

    #[test]
    fn file_round_trip() {
        let v = vec![("Anna".to_string(), "Анна".to_string()), ("a = b".into(), "в = г".into())];
        assert_eq!(parse(&text(&v)), v);
        assert_eq!(parse("# мои слова\nAnna = Анна\r\nBob=Боб\n\nпусто =\n"), vec![("Anna".into(), "Анна".into()), ("Bob".into(), "Боб".into())]);
    }
}
