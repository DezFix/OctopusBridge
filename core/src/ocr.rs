//! Чтение текста с картинки без Windows: одна сеть находит строки, вторая читает их.
//! Модели PP-OCRv5 (Apache-2.0) лежат отдельными файлами и скачиваются по просьбе человека.

use crate::ink;
use crate::update::{fetch, Want};
use crate::{files, Res};
use rten::{Model, RunOptions, ThreadPool};
use rten_tensor::prelude::*;
use rten_tensor::{NdTensor, Tensor};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

// ── Языки ──

/// Файлы одной сети. Версия выкладки записана точно: подменить их незаметно нельзя.
struct Pack {
    name: &'static str,
    rev: &'static str,
    size: u64,
    sha: &'static str,
    /// Размер списка знаков.
    about: u64,
}

const FIND: Pack = Pack { name: "PP-OCRv5_mobile_det", rev: "e6f4fa85f00e168c862bc462aebca69eef9b3d3d", size: 4826518, sha: "a431985659dc921974177a95adcfbb90fd9e51989a5e04d70d0b75f597b6e61d", about: 0 };
const EAST: Pack = Pack { name: "PP-OCRv5_mobile_rec", rev: "ed152b8b495f84de93cda5709d768548a9127622", size: 16534782, sha: "da72dc72ca4dc220df0dfde68c1dedc31c58d3e76a25871122e5056227d50092", about: 148345 };
const KOREAN: Pack = Pack { name: "korean_PP-OCRv5_mobile_rec", rev: "5c6f574b8e2230adf4287b33e736d71b9fabd28e", size: 13418787, sha: "92f0b7785e64fc9090106a241cf4c1eb97472824558272751b88a2a4476d3a08", about: 96039 };
const LATIN: Pack = Pack { name: "latin_PP-OCRv5_mobile_rec", rev: "89d3a50e2c27e2e7cceeab0e944c25c807d5db4f", size: 8042023, sha: "7888113072263cb471b93f66dd5e2ad70548dc526fa1ace760d0d973dd121498", about: 6817 };
const SLAVIC: Pack = Pack { name: "eslav_PP-OCRv5_mobile_rec", rev: "9a32171fc5718746875e1a261818884517975013", size: 7887627, sha: "b3018ef2b09a0250b6e0c8e871c927098363e5fd4df890cc68e8358eb0aaf1bd", about: 4538 };
const CYRILLIC: Pack = Pack { name: "cyrillic_PP-OCRv5_mobile_rec", rev: "2cef88145434beb8afa9dd82d77d799eb1ad7b29", size: 8048799, sha: "5371ee1ddaa7983cc62d0818d99e982b6804638c85e4f960d59a574094e172e5", about: 6991 };
const THAI: Pack = Pack { name: "th_PP-OCRv5_mobile_rec", rev: "1d4adbbafb1034a2fd6618498575b81ea7b69f69", size: 7891015, sha: "27618be66018f8598ac0a526a593f9f1cebf794e7eded93428e8fb016e537f5f", about: 4667 };
const HINDI: Pack = Pack { name: "devanagari_PP-OCRv5_mobile_rec", rev: "251aec19e36739540d35e2cc943f6aa7503b98e5", size: 7912311, sha: "cb789212ce96c69d3e74728ae4309d179281d68cb3945d0616b67cafab41c986", about: 5027 };

/// Код языка, он же для переводчиков, и сеть, которая его читает.
const LANGS: [(&str, &Pack); 22] = [
    ("ja", &EAST), ("en", &LATIN), ("zh-CN", &EAST), ("zh-TW", &EAST), ("ko", &KOREAN), ("ru", &SLAVIC), ("uk", &SLAVIC), ("be", &SLAVIC), ("bg", &CYRILLIC),
    ("de", &LATIN), ("fr", &LATIN), ("es", &LATIN), ("pt", &LATIN), ("it", &LATIN), ("pl", &LATIN), ("tr", &LATIN), ("cs", &LATIN), ("hu", &LATIN), ("ro", &LATIN), ("id", &LATIN),
    ("th", &THAI), ("hi", &HINDI),
];

/// Чего не хватает: имя на диске, имя на сервере, размер и сумма.
type Missing = (PathBuf, &'static str, u64, Option<&'static str>);

impl Pack {
    fn file(&self, dir: &Path, ext: &str) -> PathBuf {
        dir.join(format!("{}.{ext}", self.name))
    }

    fn missing(&self, dir: &Path) -> Vec<Missing> {
        let mut v = vec![(self.file(dir, "onnx"), "inference.onnx", self.size, Some(self.sha))];
        if self.about > 0 {
            v.push((self.file(dir, "yml"), "inference.yml", self.about, None));
        }
        v.retain(|f| fs::metadata(&f.0).map_or(true, |m| m.len() != f.2));
        v
    }
}

fn pack(lang: &str) -> Res<&'static Pack> {
    LANGS.iter().find(|l| l.0 == lang).map(|l| l.1).ok_or_else(|| "Этот язык программа читать не умеет.".into())
}

/// Языки и сколько байт для каждого ещё скачать.
pub fn langs(dir: &Path) -> Vec<(&'static str, u64)> {
    let left = |p: &Pack| p.missing(dir).iter().map(|f| f.2).sum::<u64>();
    let find = left(&FIND);
    LANGS.iter().map(|(l, p)| (*l, find + left(p))).collect()
}

/// Скачать то, чего не хватает для языка.
pub fn download(dir: &Path, lang: &str, stop: &AtomicBool, progress: &dyn Fn(u64)) -> Res<()> {
    let p = pack(lang)?;
    fs::create_dir_all(dir).map_err(|e| files::err("Не удалось записать", dir, e))?;
    let mut done = 0;
    for p in [&FIND, p] {
        for (to, name, size, sha) in p.missing(dir) {
            let url = format!("https://huggingface.co/PaddlePaddle/{}_onnx/resolve/{}/{name}", p.name, p.rev);
            let w = Want { url: &url, size, sha, net: |e| crate::translate::net("Hugging Face", e), bad: "Скачанный файл не совпал с выложенным. Попробуйте ещё раз." };
            let part = to.with_extension("part");
            fetch(&w, &part, stop, &|n| progress(done + n))?;
            files::remove(&to)?;
            fs::rename(&part, &to).map_err(|e| files::err("Не удалось записать", &to, e))?;
            done += size;
        }
    }
    Ok(())
}

// ── Чтение ──

/// Прочитанная строка и её место в точках картинки.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Found {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Уверенность сети, от 0 до 1.
    pub sure: f32,
}

/// Картинка по четыре байта на точку, последний не важен.
pub struct Pic<'a> {
    pub w: usize,
    pub h: usize,
    pub px: &'a [u8],
    /// Сначала синий, как в снимке окна Windows. Иначе сначала красный.
    pub bgr: bool,
}

pub struct Eye {
    find: Model,
    read: Model,
    signs: Vec<String>,
    /// Половина ядер: остальное нужно самой игре.
    pool: Arc<ThreadPool>,
}

/// Место строки: левый верхний и правый нижний угол.
pub type Spot = [f32; 4];

/// До какой длинной стороны уменьшать картинку для поиска. Мелко видны крупные надписи целиком, крупно видны мелкие:
/// один размер терял либо то, либо другое.
const SHORT: f32 = 736.0;
const LONG: std::ops::RangeInclusive<f32> = 960.0..=1280.0;
const TALL: usize = 48;

impl Eye {
    pub fn open(dir: &Path, lang: &str) -> Res<Eye> {
        let p = pack(lang)?;
        if !FIND.missing(dir).is_empty() || !p.missing(dir).is_empty() {
            return Err("Этот язык ещё не скачан.".into());
        }
        // Испорченное убираем сразу: тогда программа снова предложит скачать
        let bad = |p: &Pack| {
            let _ = ["onnx", "yml"].map(|e| fs::remove_file(p.file(dir, e)));
            "Файл языка повреждён. Скачайте его ещё раз.".to_string()
        };
        let model = |p: &Pack| Model::load_file(p.file(dir, "onnx")).map_err(|_| bad(p));
        let signs = signs(&files::read_text(&p.file(dir, "yml"))?);
        let half = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4);
        let eye = Eye { find: model(&FIND)?, read: model(p)?, signs, pool: Arc::new(ThreadPool::with_num_threads(half)) };
        // Список знаков от другой сети превратил бы текст в кашу: сверяем на пустой строке
        let (shape, _) = eye.run(&eye.read, vec![0.0; 3 * TALL * 160], [1, 3, TALL, 160]).map_err(|_| bad(p))?;
        if shape.last() != Some(&(eye.signs.len() + 2)) {
            return Err(bad(p));
        }
        Ok(eye)
    }

    pub fn see(&self, p: &Pic) -> Res<Vec<Found>> {
        if p.w < 8 || p.h < 8 || p.px.len() < p.w * p.h * 4 {
            return Ok(vec![]);
        }
        let mut out = vec![];
        let mut all = self.spots(p, SHORT)?;
        all.extend(self.spots(p, (p.w.max(p.h) as f32).clamp(*LONG.start(), *LONG.end()))?);
        for s in glue(all) {
            let (text, sure, tight) = self.whole(p, s)?;
            let text = text.trim();
            if sure > 0.7 && !text.is_empty() {
                let [x0, y0, x1, y1] = tight;
                out.push(Found { text: text.into(), x: x0, y: y0, w: x1 - x0, h: y1 - y0, sure });
            }
        }
        Ok(out)
    }

    /// Прочитать строку и найти место самих букв. Обрывок слова дополняем, значок рядом с надписью отрезаем.
    fn whole(&self, p: &Pic, s: Spot) -> Res<(String, f32, Spot)> {
        let first = self.line(p, s)?;
        // Сеть бывает скупа: край места проходит прямо по буквам, а меряем мы от фона
        let wide = |s: Spot| {
            let pad = (s[3] - s[1]) * 0.2;
            [(s[0] - pad).max(0.0), (s[1] - pad).max(0.0), (s[2] + pad).min(p.w as f32), (s[3] + pad).min(p.h as f32)]
        };
        let Some(mut l) = ink::letters(p, wide(s)) else { return Ok((first.0, first.1, s)) };
        let was = l.tight;
        let mut to = ink::grow(p, &l, s);
        if to != s {
            let Some(n) = ink::letters(p, wide(to)) else { return Ok((first.0, first.1, was)) };
            l = n;
        }
        // Значок или чужая надпись попали в то же место: оставляем только свои буквы
        let high = l.tight[3] - l.tight[1];
        let cut = l.icon || l.tight[0] - to[0] > high || to[2] - l.tight[2] > high;
        if cut {
            let pad = high * 0.25;
            to = [(l.tight[0] - pad).max(0.0), to[1], (l.tight[2] + pad).min(p.w as f32), to[3]];
        }
        if to != s {
            // Новое место берём, только если читается оно не хуже. Без лишнего пропасть мог только край прежней строки
            let (t, sure) = self.line(p, to)?;
            let (new, old) = (t.trim(), first.0.trim());
            let n = new.chars().count();
            let fits = n >= old.chars().count() || cut && n > 1 && (old.ends_with(new) || old.starts_with(new));
            if sure + 0.05 > first.1 && n > 0 && fits {
                return Ok((t, sure, l.tight));
            }
        }
        Ok((first.0, first.1, was))
    }

    fn spots(&self, p: &Pic, long: f32) -> Res<Vec<Spot>> {
        // Старые игры мельче 960 точек: увеличиваем, но не больше чем втрое
        let k = (long / p.w.max(p.h) as f32).min(3.0);
        let round = |n: usize| ((n as f32 * k / 32.0).round() as usize).max(1) * 32;
        let (w, h) = (round(p.w), round(p.h));
        const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
        const DEV: [f32; 3] = [0.229, 0.224, 0.225];
        let t = scaled(p, [0.0, 0.0, p.w as f32, p.h as f32], w, h, w, |c, v| (v / 255.0 - MEAN[c]) / DEV[c]);
        let map = self.run(&self.find, t, [1, 3, h, w])?;
        let (kx, ky) = (p.w as f32 / w as f32, p.h as f32 / h as f32);
        Ok(islands(&map.1, w, h).into_iter().map(|[a, b, c, d]| {
            [(a * kx).max(0.0), (b * ky).max(0.0), (c * kx).min(p.w as f32), (d * ky).min(p.h as f32)]
        }).collect())
    }

    fn line(&self, p: &Pic, s: Spot) -> Res<(String, f32)> {
        let w = ((s[2] - s[0]) / (s[3] - s[1]).max(1.0) * TALL as f32).ceil().clamp(16.0, 3200.0) as usize;
        // Очень короткую строку сеть читает хуже, поэтому справа оставляем пустое место
        let full = w.max(160).div_ceil(8) * 8;
        let t = scaled(p, s, w, TALL, full, |_, v| v / 127.5 - 1.0);
        let (shape, v) = self.run(&self.read, t, [1, 3, TALL, full])?;
        Ok(spell(&v, *shape.last().unwrap_or(&1), &self.signs))
    }

    fn run(&self, m: &Model, data: Vec<f32>, shape: [usize; 4]) -> Res<(Vec<usize>, Vec<f32>)> {
        let bad = |e: String| format!("Распознавание не сработало: {e}");
        let t = NdTensor::from_data(shape, data);
        let o = RunOptions::default().with_thread_pool(Some(self.pool.clone()));
        let out: Tensor<f32> = m.run_one(t.view().into(), Some(o)).map_err(|e| bad(e.to_string()))?.try_into().map_err(|_| bad("output".into()))?;
        Ok((out.shape().to_vec(), out.to_vec()))
    }
}

/// Кусок картинки в нужном размере, по цветам отдельно, в порядке BGR: так учили сеть.
/// При уменьшении точки усредняются, иначе тонкие буквы рвутся.
fn scaled(p: &Pic, [x0, y0, x1, y1]: Spot, w: usize, h: usize, full: usize, f: impl Fn(usize, f32) -> f32) -> Vec<f32> {
    let side = |a: f32, b: f32, n: usize, max: usize| -> Vec<Vec<(usize, f32)>> {
        let k = (b - a) / n as f32;
        let r = k.max(1.0);
        (0..n).map(|i| {
            let c = a + (i as f32 + 0.5) * k - 0.5;
            let mut v: Vec<(usize, f32)> = ((c - r).ceil() as i64..=(c + r).floor() as i64)
                .map(|j| (j.clamp(0, max as i64 - 1) as usize, 1.0 - (j as f32 - c).abs() / r)).filter(|p| p.1 > 0.0).collect();
            let sum: f32 = v.iter().map(|p| p.1).sum();
            v.iter_mut().for_each(|p| p.1 /= sum);
            v
        }).collect()
    };
    let (cols, rows) = (side(x0, x1, w, p.w), side(y0, y1, h, p.h));
    let mut out = vec![0.0; full * h * 3];
    let top = rows.first().map_or(0, |r| r.iter().map(|p| p.0).min().unwrap_or(0));
    let low = rows.last().map_or(0, |r| r.iter().map(|p| p.0).max().unwrap_or(0));
    // Сначала по ширине, потом по высоте: вдвое меньше работы
    let mut mid = vec![0f32; w * 3 * (low + 1 - top)];
    for y in top..=low {
        let src = &p.px[y * p.w * 4..(y + 1) * p.w * 4];
        let dst = &mut mid[(y - top) * w * 3..(y - top + 1) * w * 3];
        for (x, c) in cols.iter().enumerate() {
            for &(j, k) in c {
                for i in 0..3 {
                    dst[x * 3 + i] += src[j * 4 + i] as f32 * k;
                }
            }
        }
    }
    let mut line = vec![0f32; w * 3];
    for (y, r) in rows.iter().enumerate() {
        line.fill(0.0);
        for &(j, k) in r {
            let src = &mid[(j - top) * w * 3..(j - top + 1) * w * 3];
            line.iter_mut().zip(src).for_each(|(a, b)| *a += b * k);
        }
        for c in 0..3 {
            let dst = &mut out[c * full * h + y * full..][..w];
            for (x, d) in dst.iter_mut().enumerate() {
                *d = f(c, line[x * 3 + if p.bgr { c } else { 2 - c }]);
            }
        }
    }
    out
}

/// Сеть отметила середину каждой строки. Собираем соседние точки в пятна и возвращаем им полный размер.
fn islands(map: &[f32], w: usize, h: usize) -> Vec<Spot> {
    let mut seen = vec![false; w * h];
    let (mut out, mut todo) = (vec![], vec![]);
    for start in 0..(w * h).min(map.len()) {
        if seen[start] || map[start] < 0.2 {
            continue;
        }
        seen[start] = true;
        todo.push(start);
        let (mut x0, mut y0, mut x1, mut y1, mut sum, mut n) = (w, h, 0, 0, 0.0, 0usize);
        while let Some(i) = todo.pop() {
            let (x, y) = (i % w, i / w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            sum += map[i];
            n += 1;
            let mut go = |j: usize| {
                if !seen[j] && map[j] >= 0.2 {
                    seen[j] = true;
                    todo.push(j);
                }
            };
            if x > 0 { go(i - 1) }
            if x + 1 < w { go(i + 1) }
            if y > 0 { go(i - w) }
            if y + 1 < h { go(i + w) }
        }
        let (bw, bh) = ((x1 + 1 - x0) as f32, (y1 + 1 - y0) as f32);
        if n < 12 || bh < 3.0 || sum / (n as f32) < 0.5 {
            continue;
        }
        // Середина уже буквы: столько же отступа добавляли, когда учили сеть
        let pad = bw * bh * 1.5 / (2.0 * (bw + bh));
        out.push([x0 as f32 - pad, y0 as f32 - pad, x1 as f32 + 1.0 + pad, y1 as f32 + 1.0 + pad]);
    }
    out
}

/// Одну строку сеть иногда находит кусками: «Save» и «game» или слово без длинного тире.
/// Читать их надо вместе, иначе теряется то, что между ними.
fn glue(mut v: Vec<Spot>) -> Vec<Spot> {
    // Две строки в одном пятне читать нельзя. Если они нашлись и по отдельности, общее пятно лишнее
    let both = |a: &Spot, b: &Spot, i: usize| (a[i + 2].min(b[i + 2]) - a[i].max(b[i])).max(0.0);
    let all = v.clone();
    v.retain(|p| !all.iter().any(|q| {
        let (w, h) = (q[2] - q[0], q[3] - q[1]);
        p[3] - p[1] > h * 1.6 && w * 2.0 > p[2] - p[0] && both(p, q, 0) * both(p, q, 1) > w * h * 0.7
    }));
    v.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut out: Vec<Spot> = vec![];
    for s in v {
        let tall = s[3] - s[1];
        let near = out.iter_mut().find(|p| {
            let (t, both) = (p[3] - p[1], p[3].min(s[3]) - p[1].max(s[1]));
            t.max(tall) < t.min(tall) * 1.6 && both > t.min(tall) * 0.6 && s[0] - p[2] < t.min(tall) * 1.3
        });
        match near {
            Some(p) => *p = [p[0], p[1].min(s[1]), p[2].max(s[2]), p[3].max(s[3])],
            None => out.push(s),
        }
    }
    // Обрывок, целиком лежащий в найденной строке, повторил бы её конец
    let area = |p: &Spot| (p[2] - p[0]) * (p[3] - p[1]);
    let all = out.clone();
    out.retain(|p| !all.iter().any(|q| area(q) > area(p) && both(p, q, 0) * both(p, q, 1) > area(p) * 0.6));
    out.sort_by(|a, b| a[1].total_cmp(&b[1]));
    out
}

/// Ответ сети по столбцам: нулевой знак значит «ничего», повтор подряд это один знак.
fn spell(v: &[f32], n: usize, signs: &[String]) -> (String, f32) {
    let (mut out, mut last, mut sum, mut k) = (String::new(), 0, 0.0, 0);
    for col in v.chunks_exact(n.max(1)) {
        let (i, p) = col.iter().enumerate().fold((0, 0f32), |a, (i, p)| if *p > a.1 { (i, *p) } else { a });
        if i != 0 && i != last {
            // После всех знаков словаря идёт пробел
            out.push_str(signs.get(i - 1).map_or(" ", String::as_str));
            sum += p;
            k += 1;
        }
        last = i;
    }
    (out, if k > 0 { sum / k as f32 } else { 0.0 })
}

/// Знаки языка из описания модели. Весь YAML не нужен: это простой список в самом конце.
fn signs(about: &str) -> Vec<String> {
    about.lines().skip_while(|l| l.trim() != "character_dict:").skip(1).map_while(|l| l.trim_end_matches('\r').trim_start_matches(' ').strip_prefix("- ")).map(|s| {
        if let Some(s) = s.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
            s.replace("''", "'")
        } else if let Some(s) = s.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
            match s.strip_prefix("\\u").or(s.strip_prefix("\\x")).or(s.strip_prefix("\\U")).and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32) {
                Some(c) => c.to_string(),
                None => s.replace("\\\"", "\"").replace("\\\\", "\\"),
            }
        } else {
            s.to_string()
        }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_from_columns() {
        let s = signs("PostProcess:\n  name: CTC\n  character_dict:\n  - '!'\n  - ''''\n  - '\"'\n  - \"\\u3042\"\n  - a\n  - \u{3000}\n");
        assert_eq!(s, ["!", "'", "\"", "あ", "a", "\u{3000}"]);
        // Знаков 6, ещё «ничего» в начале и пробел в конце
        let col = |i: usize| (0..8).map(move |k| if k == i { 0.9 } else { 0.0 });
        let v: Vec<f32> = [5, 5, 0, 5, 7, 0, 4, 4, 1].into_iter().flat_map(col).collect();
        let (t, sure) = spell(&v, 8, &s);
        assert_eq!(t, "aa あ!");
        assert!((sure - 0.9).abs() < 0.001);
        assert_eq!(spell(&[], 8, &s), (String::new(), 0.0));
        assert!(signs("").is_empty());
    }

    #[test]
    fn pieces_become_lines() {
        // Одно ясное пятно, одно слабое, одно крошечное
        let (w, h) = (64, 32);
        let mut m = vec![0.0; w * h];
        let mut put = |x: usize, y: usize, bw: usize, bh: usize, v: f32| (y..y + bh).for_each(|y| m[y * w + x..y * w + x + bw].fill(v));
        put(4, 4, 20, 6, 0.9);
        put(4, 20, 20, 6, 0.3);
        put(50, 4, 2, 2, 0.9);
        let v = islands(&m, w, h);
        assert_eq!(v.len(), 1);
        assert!(v[0][0] < 4.0 && v[0][1] < 4.0 && v[0][2] > 24.0 && v[0][3] > 10.0);
        // Рядом в строке это одна строка, через широкий просвет или ниже уже другая
        let g = glue(vec![[60.0, 11.0, 90.0, 31.0], [10.0, 10.0, 50.0, 30.0], [160.0, 10.0, 200.0, 30.0], [10.0, 40.0, 50.0, 60.0],
            // То же самое, найденное во втором размере: кусок строки и две строки одним пятном
            [40.0, 10.0, 90.0, 30.0], [8.0, 8.0, 52.0, 62.0], [180.0, 18.0, 198.0, 29.0]]);
        assert_eq!(g, [[10.0, 10.0, 90.0, 31.0], [160.0, 10.0, 200.0, 30.0], [10.0, 40.0, 50.0, 60.0]]);
    }

    #[test]
    fn picture_is_scaled() {
        // Синий и красный не путаются
        let px = [100u8, 50, 20, 0].repeat(64);
        for (bgr, want) in [(true, [100.0, 50.0, 20.0]), (false, [20.0, 50.0, 100.0])] {
            let v = scaled(&Pic { w: 8, h: 8, px: &px, bgr }, [0.0, 0.0, 8.0, 4.0], 4, 2, 6, |_, v| v);
            // Два лишних столбца справа остаются пустыми
            assert_eq!(v.len(), 6 * 2 * 3);
            for c in 0..3 {
                assert!((v[c * 12] - want[c]).abs() < 0.01 && (v[c * 12 + 3] - want[c]).abs() < 0.01 && v[c * 12 + 5] == 0.0);
            }
        }
    }

    #[test]
    fn languages_on_disk() {
        let d = tempfile::tempdir().unwrap();
        let left = |l: &str| langs(d.path()).into_iter().find(|x| x.0 == l).unwrap().1;
        assert_eq!(left("ja"), FIND.size + EAST.size + EAST.about);
        assert!(Eye::open(d.path(), "ja").is_err_and(|e| e.contains("не скачан")));
        assert!(Eye::open(d.path(), "xx").is_err());
        let put = |f: PathBuf, n: u64| fs::File::create(f).unwrap().set_len(n).unwrap();
        put(FIND.file(d.path(), "onnx"), FIND.size);
        assert_eq!(left("ja"), EAST.size + EAST.about);
        // Обрывок считается нескачанным
        put(EAST.file(d.path(), "onnx"), 5);
        assert_eq!(left("zh-TW"), EAST.size + EAST.about);
        put(EAST.file(d.path(), "onnx"), EAST.size);
        put(EAST.file(d.path(), "yml"), EAST.about);
        assert_eq!((left("ja"), left("ko")), (0, KOREAN.size + KOREAN.about));
        // Нужного размера, но испорченный файл не роняет программу
        assert!(Eye::open(d.path(), "ja").is_err());
        assert!(left("ja") > 0, "испорченное можно скачать заново");
        assert!(LANGS.iter().map(|l| l.1).chain([&FIND]).all(|p| p.sha.len() == 64 && p.rev.len() == 40));
    }

    /// Скачанные сети и свои картинки: `OCR_DIR=… OCR_PICS=… cargo test --release -p ob_core own_pictures -- --ignored --nocapture`.
    /// Картинка: ширина и высота по четыре байта, дальше точки. Имя начинается с кода языка.
    #[test]
    #[ignore]
    fn own_pictures() {
        let dir = PathBuf::from(std::env::var("OCR_DIR").unwrap());
        let mut pics: Vec<_> = fs::read_dir(std::env::var("OCR_PICS").unwrap()).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "rgba")).collect();
        pics.sort();
        for f in pics {
            let (d, name) = (fs::read(&f).unwrap(), f.file_stem().unwrap().to_string_lossy().to_string());
            let n = |i: usize| u32::from_le_bytes(d[i..i + 4].try_into().unwrap()) as usize;
            let eye = Eye::open(&dir, name.split('_').next().unwrap()).unwrap();
            let p = Pic { w: n(0), h: n(4), px: &d[8..], bgr: false };
            // Первый снимок дольше: сеть только разворачивается в памяти
            eye.see(&p).unwrap();
            let t = std::time::Instant::now();
            let v = eye.see(&p).unwrap();
            println!("== {name} {}x{} {} мс", n(0), n(4), t.elapsed().as_millis());
            v.iter().for_each(|f| println!("  {:.2} [{} {} {}x{}] {}", f.sure, f.x, f.y, f.w, f.h, f.text));
        }
    }
}
