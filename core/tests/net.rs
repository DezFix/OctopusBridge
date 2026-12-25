//! Живая сеть. Запуск: `cargo test --test net -- --ignored --nocapture`

use ob_core::translate::{run, Config, Provider};
use std::sync::{atomic::AtomicBool, Mutex};
use std::time::Instant;

fn check(provider: Provider, n: usize) {
    let texts: Vec<String> = (0..n).map(|i| format!(r"The guard number {i} gives you \C[2]a key\C[0] & leaves.")).collect();
    let cfg = Config { provider, source: "auto".into(), target: "ru".into(), ..Default::default() };
    let got = Mutex::new(vec![]);
    let t = Instant::now();
    let e = run("rpgmaker", &texts, &[], &cfg, &AtomicBool::new(false), &|v| got.lock().unwrap().extend(v));
    let got = got.into_inner().unwrap();
    println!("{provider:?}: {} из {n} за {:?}, ошибка: {e:?}", got.len(), t.elapsed());
    assert!(got.len() * 100 >= n * 95);
    assert!(got.iter().all(|(_, s)| s.contains(r"\C[2]") && s.contains(r"\C[0]") && s.contains(" & ") || s.contains("и")));
}

#[test]
#[ignore]
fn google() {
    check(Provider::Google, 2000);
}

#[test]
#[ignore]
fn bing() {
    check(Provider::Bing, 20);
}

#[test]
#[ignore]
fn yandex() {
    check(Provider::Yandex, 60);
}

#[test]
#[ignore]
fn auto() {
    check(Provider::Auto, 300);
}
