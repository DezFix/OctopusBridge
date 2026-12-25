//! Запуск игры с кодировкой другой Windows. Действует только на саму игру: пока её
//! процесс создан, но ещё не начал работать, меняем в нём таблицы ANSI и OEM.
//! Windows читает их один раз при старте программы, поэтому дальше делать ничего не нужно.
//! В игру не попадает никакой код, настройки компьютера и файлы игры не меняются.
//! Окну Windows верит своему языку, поэтому заголовок может остаться из вопросов.

use crate::Res;
use std::process::{Child, Command};

/// Язык и кодировки, с которыми его Windows запускает старые программы: ANSI и OEM.
const PAGES: [(&str, u32, u32); 5] = [("ja", 932, 932), ("ru", 1251, 866), ("zh", 936, 936), ("ko", 949, 949), ("en", 1252, 437)];

pub fn page(lang: &str) -> Option<u32> {
    PAGES.iter().find(|p| p.0 == lang).map(|p| p.1)
}

/// Кодировка этой Windows: с ней старые программы работают без нас.
pub fn own() -> u32 {
    sys::own()
}

/// Запустить программу так, будто у Windows кодировка `ansi`.
pub fn spawn(cmd: &mut Command, ansi: u32) -> Res<Child> {
    let oem = PAGES.iter().find(|p| p.1 == ansi).map_or(ansi, |p| p.2);
    let read = |cp: u32| {
        let p = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32").join(format!("c_{cp}.nls"));
        // Первое слово это длина заголовка, второе сама кодировка: чужой файл в процесс не кладём
        std::fs::read(p).ok().filter(|d| d.len() > 1000 && d.len() % 2 == 0 && d[2..4] == (cp as u16).to_le_bytes())
    };
    match read(ansi).zip(read(oem)) {
        Some((a, o)) => sys::spawn(cmd, &a, &o),
        None => Err("В этой Windows нет нужной кодировки, игра с другим языком не запустится.".into()),
    }
}

#[cfg(all(windows, target_pointer_width = "64"))]
mod sys {
    use crate::Res;
    use std::ffi::c_void;
    use std::os::windows::{io::AsRawHandle, process::CommandExt};
    use std::process::{Child, Command};

    type Handle = *mut c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetACP() -> u32;
        fn VirtualAllocEx(p: Handle, at: usize, size: usize, kind: u32, access: u32) -> usize;
        fn WriteProcessMemory(p: Handle, at: usize, data: *const u8, size: usize, done: *mut usize) -> i32;
    }
    #[link(name = "ntdll")]
    extern "system" {
        fn NtQueryInformationProcess(p: Handle, what: i32, out: *mut u64, size: u32, got: *mut u32) -> i32;
        fn NtResumeProcess(p: Handle) -> i32;
    }

    pub fn own() -> u32 {
        unsafe { GetACP() }
    }

    pub fn spawn(cmd: &mut Command, ansi: &[u8], oem: &[u8]) -> Res<Child> {
        const SUSPENDED: u32 = 4;
        let mut child = cmd.creation_flags(SUSPENDED).spawn().map_err(|e| format!("Игра не запустилась: {e}"))?;
        let ok = unsafe { swap(child.as_raw_handle(), ansi, oem) };
        if ok.is_none() {
            // Недоделанный процесс так и висел бы невидимым
            let _ = child.kill();
            let _ = child.wait();
            return Err("Windows не дала сменить язык для игры.".into());
        }
        Ok(child)
    }

    /// Описание процесса (PEB) хранит адреса таблиц: ANSI, за ней OEM. У 32-битной
    /// программы описаний два, своё и для системы.
    unsafe fn swap(p: Handle, ansi: &[u8], oem: &[u8]) -> Option<()> {
        let write = |at: usize, d: &[u8]| {
            let mut n = 0;
            (WriteProcessMemory(p, at, d.as_ptr(), d.len(), &mut n) != 0 && n == d.len()).then_some(())
        };
        let put = |d: &[u8]| {
            const COMMIT: u32 = 0x3000;
            const READ_WRITE: u32 = 4;
            let at = VirtualAllocEx(p, 0, d.len(), COMMIT, READ_WRITE);
            if at == 0 { None } else { write(at, d).map(|_| at) }
        };
        let mut info = [0u64; 6];
        if NtQueryInformationProcess(p, 0, info.as_mut_ptr(), 48, std::ptr::null_mut()) < 0 || info[1] == 0 {
            return None;
        }
        let mut small = 0u64;
        if NtQueryInformationProcess(p, 26, &mut small, 8, std::ptr::null_mut()) < 0 {
            return None;
        }
        let (a, o) = (put(ansi)?, put(oem)?);
        write(info[1] as usize + 0xa0, &[a.to_le_bytes(), o.to_le_bytes()].concat())?;
        if small != 0 {
            let (a, o) = (u32::try_from(a).ok()?, u32::try_from(o).ok()?);
            write(small as usize + 0x58, &[a.to_le_bytes(), o.to_le_bytes()].concat())?;
        }
        (NtResumeProcess(p) >= 0).then_some(())
    }
}

#[cfg(not(all(windows, target_pointer_width = "64")))]
mod sys {
    use crate::Res;
    use std::process::{Child, Command};

    pub fn own() -> u32 {
        0
    }

    pub fn spawn(_: &mut Command, _: &[u8], _: &[u8]) -> Res<Child> {
        Err("Сменить язык для игры можно только в Windows.".into())
    }
}
