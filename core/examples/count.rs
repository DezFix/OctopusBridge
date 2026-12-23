//! Сколько текста найдено в игре: только числа, без самого текста.
//! `cargo run --example count -- <папка игры> [файл для списка строк]`

fn main() {
    let mut args = std::env::args().skip(1);
    let g = ob_core::detect::detect(std::path::Path::new(&args.next().expect("папка игры"))).expect("движок");
    let t = std::time::Instant::now();
    let found = {
        let list = ob_core::langs(&g);
        let from = ob_core::lang::pick(&list, "ru");
        println!("языки автора: {:?}, берём {from:?}", list.iter().map(|l| (&l.code, l.now)).collect::<Vec<_>>());
        ob_core::extract(&g, from.as_deref())
    }.expect("текст");
    let mut places = std::collections::BTreeMap::<String, usize>::new();
    let mut seen = std::collections::HashSet::new();
    for f in &found {
        if seen.insert(&f.src) {
            *places.entry(f.place.replace(|c: char| c.is_ascii_digit(), "")).or_default() += 1;
        }
    }
    println!("{}: {} строк за {:?}\n{places:#?}", g.label, seen.len(), t.elapsed());
    if let Some(p) = args.next() {
        std::fs::write(p, serde_json::to_vec(&found.iter().map(|f| &f.src).collect::<Vec<_>>()).unwrap()).unwrap();
    }
}
