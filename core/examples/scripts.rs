//! Почему не читаются скрипты Ren'Py: только имена файлов, числа и ошибки, без текста.
//! `cargo run --release --example scripts -- <папка игры>`
fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("папка игры")).join("game");
    let mut why = std::collections::BTreeMap::<String, (usize, String)>::new();
    let mut add = |name: &str, data: &[u8]| {
        let k = match ob_renpy_rpyc::extract_rpyc_ids(data) {
            Ok(l) => format!("ok, {}", if l.is_empty() { "строк нет" } else { "строки есть" }),
            Err(e) => e.to_string(),
        };
        let v = why.entry(k).or_insert((0, format!("{name}, {} Б, начало {:02x?}", data.len(), &data[..data.len().min(46)])));
        v.0 += 1;
    };
    let script = |n: &str| n.ends_with(".rpyc") || n.ends_with(".rpymc");
    for p in ob_core::files::walk(&dir) {
        let n = p.to_string_lossy().to_string();
        if n.ends_with(".rpa") {
            match ob_core::rpa::Rpa::open(&p) {
                Ok(a) => a.index.keys().filter(|k| script(k)).for_each(|k| match a.read(k) {
                    Ok(d) => add(k, &d),
                    Err(e) => println!("архив: {e}"),
                }),
                Err(e) => println!("архив: {e}"),
            }
        } else if script(&n) {
            add(&n, &std::fs::read(&p).unwrap());
        }
    }
    println!("{why:#?}");
}
