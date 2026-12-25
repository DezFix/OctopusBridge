//! Игра с чужой кодировкой: 64- и 32-битная программа видят японскую Windows, а мы нет.
#![cfg(windows)]

use ob_core::locale;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const CODE: &str = r#"
using System; using System.IO; using System.Runtime.InteropServices;
class P {
  [DllImport("kernel32")] static extern uint GetACP();
  [DllImport("kernel32")] static extern uint GetOEMCP();
  [DllImport("kernel32", CharSet = CharSet.Unicode)] static extern int MultiByteToWideChar(uint c, uint f, byte[] s, int n, char[] w, int m);
  [DllImport("kernel32")] static extern IntPtr CreateFileA(byte[] n, uint a, uint s, IntPtr x, uint c, uint f, IntPtr t);
  [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
  static void Main(string[] a) {
    var w = new char[4];
    int n = MultiByteToWideChar(0, 0, new byte[] { 0x82, 0xa0 }, 2, w, 4);
    CloseHandle(CreateFileA(new byte[] { 0x82, 0xa0, 0x2e, 0x74, 0 }, 0x40000000, 0, IntPtr.Zero, 2, 0, IntPtr.Zero));
    var f = Path.GetFileName(Directory.GetFiles(".", "*.t")[0]);
    Console.Write(IntPtr.Size * 8 + " " + GetACP() + " " + GetOEMCP() + " " + n + " " + ((int)w[0]).ToString("x") + " " + ((int)f[0]).ToString("x") + " " + a[0]);
  }
}"#;

/// Номер сборки из ответа `ver`: «Microsoft Windows [Version 10.0.26100.1]».
fn build() -> u32 {
    let t = Command::new("cmd").args(["/c", "ver"]).output().unwrap().stdout;
    String::from_utf8_lossy(&t).split("10.0.").nth(1).and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).expect("номер сборки Windows")
}

#[test]
fn only_the_game_sees_another_windows() {
    let d = std::env::temp_dir().join(format!("ob_locale_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("p.cs"), CODE).unwrap();
    let csc = PathBuf::from(std::env::var_os("WINDIR").unwrap()).join("Microsoft.NET/Framework64/v4.0.30319/csc.exe");
    let was = locale::own();
    // Ядро 26100 (Windows 11 24H2, Server 2025) таблицы из PEB не берёт. Программа узнаёт это
    // проверкой на себе и предупреждает, а игра обязана запуститься с обычным языком
    let new = build() >= 26100;
    for bits in [64, 32] {
        let exe = d.join(format!("p{bits}.exe"));
        let kind = if bits == 64 { "x64" } else { "x86" };
        assert!(Command::new(&csc).args(["/nologo", &format!("/platform:{kind}"), &format!("/out:{}", exe.display())]).arg(d.join("p.cs")).status().unwrap().success());
        for (lang, want) in [("ja", "932 932 1 3042 3042"), ("ru", "1251 866 2 201a 201a")] {
            let dir = d.join(format!("{bits}{lang}"));
            std::fs::create_dir_all(&dir).unwrap();
            // Аргументы и папка доходят до игры как обычно
            let mut c = Command::new(&exe);
            c.arg("два слова").current_dir(&dir).stdout(Stdio::piped());
            let out = locale::spawn(&mut c, locale::page(lang).unwrap()).unwrap().wait_with_output().unwrap();
            let t = String::from_utf8_lossy(&out.stdout).into_owned();
            let usual = new && t.starts_with(&format!("{bits} {was} "));
            assert!(out.status.success() && t.ends_with("два слова") && (usual || t.starts_with(&format!("{bits} {want}"))), "{lang}: {t}");
        }
    }
    assert_eq!(locale::own(), was);
    assert!(locale::spawn(&mut Command::new(d.join("p64.exe")), 1).unwrap_err().contains("кодировки"));
    assert!(locale::spawn(&mut Command::new(d.join("нет.exe")), 932).unwrap_err().contains("не запустилась"));
    let _ = std::fs::remove_dir_all(d);
}
