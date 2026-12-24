//! Собирает плагин для Unity компилятором C#, который есть в каждой Windows.
//! Готовых библиотек в репозитории нет: в игру попадает ровно то, что написано в исходнике.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=hooks/unity");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    if std::env::var("CARGO_CFG_WINDOWS").is_err() {
        // Программа работает только в Windows, но проверить код можно везде
        std::fs::write(out.join("OctopusBridge.dll"), b"").unwrap();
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
    println!("cargo:rustc-env=OB_UNITY_DIR={}", out.display());
}
