//! Шрифты: есть ли в файле буквы нужного языка.

/// Буквы, без которых текст на этом языке не прочитать.
pub fn letters(lang: &str) -> &'static str {
    match lang {
        "ru" => "Жяё",
        "uk" => "Жяїєґ",
        "be" => "Жяў",
        "kk" => "Жяәқ",
        "de" => "äß",
        "es" => "ñá",
        "pt" => "ãç",
        "fr" => "éç",
        "pl" => "łę",
        "tr" => "ğı",
        _ => "",
    }
}

fn u16at(d: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_be_bytes(d.get(i..i + 2)?.try_into().ok()?) as usize)
}

fn u32at(d: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_be_bytes(d.get(i..i + 4)?.try_into().ok()?) as usize)
}

/// Все ли буквы есть в шрифте. `None`: это не шрифт TrueType или OpenType.
pub fn covers(d: &[u8], text: &str) -> Option<bool> {
    let base = if d.starts_with(b"ttcf") { u32at(d, 12)? } else { 0 };
    if !matches!(d.get(base..base + 4)?, b"\0\x01\0\0" | b"OTTO" | b"true") {
        return None;
    }
    let cmap = (0..u16at(d, base + 4)?).map(|i| base + 12 + i * 16).find(|&r| d.get(r..r + 4) == Some(b"cmap"))?;
    let at = u32at(d, cmap + 8)?;
    let tables: Vec<usize> = (0..u16at(d, at + 2)?).filter_map(|i| Some(at + u32at(d, at + 8 + i * 8)?)).collect();
    Some(text.chars().all(|c| tables.iter().any(|&t| table_has(d, t, c as usize).unwrap_or(false))))
}

fn table_has(d: &[u8], t: usize, code: usize) -> Option<bool> {
    match u16at(d, t)? {
        4 => {
            let seg = u16at(d, t + 6)?;
            for k in (0..seg).step_by(2) {
                if u16at(d, t + 14 + k)? >= code {
                    return Some(u16at(d, t + 16 + seg + k)? <= code);
                }
            }
            Some(false)
        }
        12 => {
            for k in 0..u32at(d, t + 12)? {
                if u32at(d, t + 16 + k * 12)? <= code && code <= u32at(d, t + 20 + k * 12)? {
                    return Some(true);
                }
            }
            Some(false)
        }
        _ => None,
    }
}
