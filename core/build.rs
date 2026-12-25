//! Собирает плагины для Unity: обычный компилятором C#, который есть в каждой Windows,
//! а плагин для IL2CPP тем же компилятором Rust, что и саму программу.
//! Готовых библиотек в репозитории нет: в игру попадает ровно то, что написано в исходнике.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=hooks/unity");
    println!("cargo:rerun-if-changed=hooks/il2cpp");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let native = out.join("native");
    std::fs::create_dir_all(&native).unwrap();
    if std::env::var("CARGO_CFG_WINDOWS").is_err() {
        // Программа работает только в Windows, но проверить код можно везде
        std::fs::write(out.join("OctopusBridge.dll"), b"").unwrap();
        std::fs::write(native.join("version.dll"), b"").unwrap();
        return;
    }
    let net = Path::new(&std::env::var_os("WINDIR").expect("WINDIR")).join("Microsoft.NET/Framework64/v4.0.30319");
    let build = |src: &str, name: &str, define: &str, refs: &[&str]| {
        let mut c = Command::new(net.join("csc.exe"));
        c.args(["/nologo", "/noconfig", "/nostdlib", "/target:library", "/optimize", "/utf8output", "/warnaserror"]);
        c.arg(format!("/define:{define}")).arg(format!("/reference:{}", net.join("mscorlib.dll").display()));
        c.arg(format!("/out:{}", out.join(name).display()));
        c.args(refs.iter().map(|r| format!("/reference:{}", out.join(r).display())));
        let r = c.arg(Path::new("hooks").join("unity").join(src)).output().expect("не найден компилятор C# из .NET Framework");
        assert!(r.status.success(), "{name}: {}", String::from_utf8_lossy(&r.stdout));
    };
    let (core, font, canvas, ui, tmp) = ("UnityEngine.CoreModule.dll", "UnityEngine.TextRenderingModule.dll", "UnityEngine.UIModule.dll", "UnityEngine.UI.dll", "Unity.TextMeshPro.dll");
    build("stubs.cs", core, "CORE", &[]);
    build("stubs.cs", font, "FONT", &[core]);
    build("stubs.cs", canvas, "CANVAS", &[core]);
    build("stubs.cs", ui, "UI", &[core, font, canvas]);
    build("stubs.cs", tmp, "TMP", &[core, font, ui]);
    build("OctopusBridge.cs", "OctopusBridge.dll", "HOOK", &[core, font, canvas, ui, tmp]);
    let mut c = Command::new(std::env::var_os("RUSTC").expect("RUSTC"));
    c.args(["--edition", "2021", "--crate-type", "cdylib", "--crate-name", "version", "-D", "warnings", "-C", "opt-level=s", "-C", "strip=symbols"]);
    // Рантайм C внутри: на компьютере игрока его может не быть
    c.args(["-C", "target-feature=+crt-static", "--target", "x86_64-pc-windows-msvc"]);
    let r = c.arg("-o").arg(native.join("version.dll")).arg(Path::new("hooks").join("il2cpp").join("lib.rs")).output().unwrap();
    assert!(r.status.success(), "version.dll: {}", String::from_utf8_lossy(&r.stderr));
    println!("cargo:rustc-env=OB_UNITY_DIR={}", out.display());
}
