//! Проверка видео: скорость разбора и точность. Кадры сверяются с yuv420p из ffmpeg.
//! `cargo run --release --example movie -- ролик.ogv [кадры.yuv]`

fn main() {
    let mut a = std::env::args().skip(1);
    let d = std::fs::read(a.next().expect("ролик")).unwrap();
    let mut m = ob_core::video::Movie::open(&d).unwrap();
    println!("{}×{}, {:.2} кадров в секунду, кадров {}, звук {} байт", m.width, m.height, m.fps, m.frames(), m.sound.len());
    let n = m.frames().min(200);
    let t = std::time::Instant::now();
    (0..n).for_each(|i| drop(m.planes(i).unwrap()));
    let one = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
    let t = std::time::Instant::now();
    let size: usize = (0..n).map(|i| m.jpeg(i).unwrap().len()).sum();
    println!("кадр {one:.1} мс, с картинкой {:.1} мс, картинка {} КБ", t.elapsed().as_secs_f64() * 1000.0 / n as f64, size / n / 1024);
    if let Some(y) = a.next().map(|p| std::fs::read(p).unwrap()) {
        let len = y.len() / m.frames();
        let mut bad = 0;
        // Не подряд: заодно проверяем перемотку
        for i in (0..m.frames()).rev().chain(0..m.frames()) {
            bad += (m.planes(i).unwrap().concat() != y[i * len..(i + 1) * len]) as usize;
        }
        println!("кадров с отличиями: {bad} из {}", m.frames() * 2);
    }
}
