//! Подозрительные переводы: непереведённое, зацикленное, мусор вместо ответа.
//! Это догадка, а не приговор: строка остаётся в игре, пока человек не решит иначе.

use crate::mask;

fn foreign(c: char) -> bool {
    matches!(c as u32, 0x3041..=0x3096 | 0x30a1..=0x30fa | 0x3400..=0x9fff | 0xac00..=0xd7a3)
}

/// Чем плох перевод. `None`: ничего странного не видно.
pub fn flaw(engine: &str, target: &str, src: &str, tr: &str) -> Option<&'static str> {
    let (a, b) = (mask::strip(engine, src), mask::strip(engine, tr));
    let (a, b) = (a.trim(), b.trim());
    let words = |s: &str| s.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| w.chars().any(char::is_alphabetic)).map(str::to_lowercase).collect::<Vec<_>>();
    let (wa, wb) = (words(a), words(b));
    if wa.is_empty() {
        return None;
    }
    let east = matches!(target, "ja" | "ko") || target.starts_with("zh");
    if !east && b.chars().filter(|c| foreign(*c)).count() > 1 {
        return Some("Остались иероглифы");
    }
    // Имя или одно слово часто и должно остаться как есть
    if wa.len() > 2 && a.to_lowercase() == b.to_lowercase() {
        return Some("Не переведено");
    }
    if matches!(target, "ru" | "uk" | "be" | "kk") && wb.len() > 3 {
        let latin = wb.iter().filter(|w| w.chars().all(|c| c.is_ascii())).count();
        if latin * 3 > wb.len() * 2 {
            return Some("Не переведено");
        }
    }
    if junk(a, b) {
        return Some("Лишнее в ответе");
    }
    if loops(&wb) > loops(&wa).max(3) {
        return Some("Повторы");
    }
    // Иероглиф занимает место двух-трёх букв
    let size = |s: &str| s.chars().filter(|c| !c.is_whitespace()).map(|c| if foreign(c) { 5 } else { 2 }).sum::<usize>() / 2;
    let (la, lb) = (size(a), size(b));
    if lb > la * 4 + 40 {
        return Some("Слишком длинно");
    }
    if la > 40 && lb * 5 < la {
        return Some("Слишком коротко");
    }
    None
}

/// Кусок разметки или пояснение от себя вместо самого перевода.
fn junk(a: &str, b: &str) -> bool {
    let low = b.to_lowercase();
    ["<x0", "</x", "&lt;", "&quot;", "&#39;", "```", "[\"", "\"]", "{\"", "here is the translation", "вот перевод", "as an ai", "i can't assist", "i cannot"]
        .iter()
        .any(|m| low.contains(m) && !a.to_lowercase().contains(m))
}

/// Сколько раз подряд повторяется кусок до четырёх слов.
fn loops(w: &[String]) -> usize {
    let mut best = 1;
    for n in 1..=4 {
        let mut run = 1;
        let mut i = n;
        while i + n <= w.len() {
            if w[i..i + n] == w[i - n..i] {
                run += 1;
                best = best.max(run);
                i += n;
            } else {
                run = 1;
                i += 1;
            }
        }
    }
    best
}
