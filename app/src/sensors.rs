//! Камера и микрофон: когда игра ими пользовалась. Windows сама ведёт такой журнал
//! для каждой программы, прав администратора он не требует. Запретить доступ
//! отсюда нельзя, можно только честно показать.

use serde::Serialize;
use std::path::PathBuf;
use windows::core::HSTRING;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{RegCloseKey, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_QWORD, RRF_RT_REG_SZ};

const LOG: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Seen {
    pub what: &'static str,
    pub exe: String,
    /// Время в миллисекундах, как в JavaScript. Конец 0: пользуется прямо сейчас.
    pub start: u64,
    pub stop: u64,
}

fn time(key: &str, name: &str) -> Option<u64> {
    let (mut v, mut size) = (0u64, 8u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), RRF_RT_REG_QWORD, None, Some(&mut v as *mut u64 as _), Some(&mut size)) };
    // Windows считает от 1601 года по 100 наносекунд
    (r == ERROR_SUCCESS).then(|| if v == 0 { 0 } else { (v / 10_000).saturating_sub(11_644_473_600_000) })
}

fn exists(key: &str) -> bool {
    let mut h = HKEY::default();
    let ok = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(key), None, KEY_READ, &mut h) } == ERROR_SUCCESS;
    if ok {
        let _ = unsafe { RegCloseKey(h) };
    }
    ok
}

/// Строка из общих настроек Windows, например номер сборки.
pub fn text(key: &str, name: &str) -> Option<String> {
    let (mut b, mut size) = ([0u16; 128], 256u32);
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(key), &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut size)) };
    (r == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&b).trim_end_matches('\0').to_string())
}

/// Спрашиваем только о программах этой игры, остальной журнал не читаем.
/// `None`: Windows такого журнала не ведёт.
pub fn seen(exes: &[PathBuf]) -> Option<Vec<Seen>> {
    look(LOG, exes)
}

fn look(log: &str, exes: &[PathBuf]) -> Option<Vec<Seen>> {
    if !exists(log) {
        return None;
    }
    let mut out = vec![];
    for (what, dir) in [("camera", "webcam"), ("mic", "microphone")] {
        for p in exes {
            let full = p.to_string_lossy().replace('/', "\\");
            let key = format!(r"{log}\{dir}\NonPackaged\{}", full.trim_start_matches(r"\\?\").replace('\\', "#"));
            if let Some(start) = time(&key, "LastUsedTimeStart").filter(|t| *t > 0) {
                out.push(Seen { what, exe: p.file_name().unwrap_or_default().to_string_lossy().into_owned(), start, stop: time(&key, "LastUsedTimeStop").unwrap_or(0) });
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Registry::{RegDeleteTreeW, RegSetKeyValueW, REG_QWORD};

    #[test]
    fn reads_only_this_game() {
        // Свой временный раздел: настоящий журнал тест не трогает
        let log = format!(r"Software\OctopusBridgeTest{}", std::process::id());
        let put = |exe: &str, name: &str, ms: u64| {
            let v = if ms == 0 { 0 } else { (ms + 11_644_473_600_000) * 10_000 };
            let key = HSTRING::from(format!(r"{log}\{exe}"));
            assert_eq!(unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &key, &HSTRING::from(name), REG_QWORD.0, Some(&v as *const u64 as _), 8) }, ERROR_SUCCESS);
        };
        assert_eq!(look(&log, &[]), None, "журнала нет, и об этом надо сказать");
        put(r"webcam\NonPackaged\C:#Games#Tale#Game.exe", "LastUsedTimeStart", 1_700_000_000_000);
        put(r"webcam\NonPackaged\C:#Games#Tale#Game.exe", "LastUsedTimeStop", 0);
        put(r"microphone\NonPackaged\C:#Other#Chat.exe", "LastUsedTimeStart", 1_700_000_000_000);
        let got = look(&log, &[r"C:/Games/Tale\Game.exe".into(), r"C:\Games\Tale\x.exe".into()]);
        let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(log.as_str())) };
        assert_eq!(got, Some(vec![Seen { what: "camera", exe: "Game.exe".into(), start: 1_700_000_000_000, stop: 0 }]));
        assert!(!exists(&log));
    }
}
