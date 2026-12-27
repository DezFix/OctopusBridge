//! Буквы отдельно от фона. По ним считают размер шрифта и цвет, и только их стирают под переводом:
//! картинка игры вокруг и между буквами остаётся нетронутой.

use crate::ocr::{Pic, Spot};

type Rgb = [u8; 3];

/// Кусок картинки, где буквы отмечены, а под ними достроен фон.
pub struct Letters {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
    /// Что стирать: буквы вместе с обводкой и размытым краем.
    pub mask: Vec<bool>,
    /// Картинка без букв, красный, зелёный, синий.
    pub clean: Vec<Rgb>,
    pub ink: Rgb,
    /// Место самих букв: слева, сверху, справа, снизу.
    pub tight: Spot,
    /// Рядом оказался значок другого цвета, его не трогаем.
    pub icon: bool,
}

pub(crate) fn far(a: Rgb, b: Rgb) -> i32 {
    (0..3).map(|i| a[i].abs_diff(b[i]) as i32).max().unwrap_or(0)
}

fn at(p: &Pic, x: usize, y: usize) -> Rgb {
    let i = (y * p.w + x) * 4;
    if p.bgr { [p.px[i + 2], p.px[i + 1], p.px[i]] } else { [p.px[i], p.px[i + 1], p.px[i + 2]] }
}

fn median(mut v: Vec<u8>) -> u8 {
    v.sort_unstable();
    v.get(v.len() / 2).copied().unwrap_or(0)
}

/// Соседи точки по сторонам, а с `all` и по углам.
fn around(i: usize, w: usize, h: usize, all: bool) -> impl Iterator<Item = usize> {
    let (x, y) = ((i % w) as i32, (i / w) as i32);
    const D: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
    D[..if all { 8 } else { 4 }].iter().map(move |d| (x + d.0, y + d.1))
        .filter(move |q| q.0 >= 0 && q.1 >= 0 && q.0 < w as i32 && q.1 < h as i32).map(move |q| q.1 as usize * w + q.0 as usize)
}

/// Фон это всё, куда можно дойти от края места, не перешагивая резкую границу.
/// Обводка и край буквы такую границу дают, а кнопка, лента или кусок рисунка сами выходят к краю.
fn inside(px: &[Rgb], w: usize, h: usize, step: i32) -> Vec<bool> {
    let mut on = vec![true; w * h];
    let mut todo: Vec<usize> = (0..w * h).filter(|i| i % w == 0 || i % w == w - 1 || i / w == 0 || i / w == h - 1).collect();
    todo.iter().for_each(|i| on[*i] = false);
    while let Some(i) = todo.pop() {
        for j in around(i, w, h, false) {
            if on[j] && far(px[i], px[j]) <= step {
                on[j] = false;
                todo.push(j);
            }
        }
    }
    on
}

/// Кнопка или плашка целиком внутри места: до неё от края не дойти, но она тоже фон.
/// Узнаём её так: ровное пятно занимает больше половины своего места, а в нём несколько отдельных знаков.
fn plate(px: &[Rgb], on: &mut [bool], w: usize, h: usize, step: i32) {
    let mut seen = vec![false; w * h];
    for s in 0..w * h {
        if !on[s] || seen[s] {
            continue;
        }
        seen[s] = true;
        let (mut v, mut k, mut b) = (vec![s], 0, [w, h, 0, 0]);
        while k < v.len() {
            let i = v[k];
            b = [b[0].min(i % w), b[1].min(i / w), b[2].max(i % w), b[3].max(i / w)];
            for j in around(i, w, h, false) {
                if on[j] && !seen[j] && far(px[i], px[j]) <= step {
                    seen[j] = true;
                    v.push(j);
                }
            }
            k += 1;
        }
        let (bw, bh) = (b[2] + 1 - b[0], b[3] + 1 - b[1]);
        if v.len() * 20 < bw * bh * 11 || bw * bh * 3 < w * h {
            continue;
        }
        let mut left = on.to_vec();
        v.iter().for_each(|i| left[*i] = false);
        let within = |i: usize| i % w > b[0] && i % w < b[2] && i / w > b[1] && i / w < b[3];
        let signs = pieces(&left, w, h).into_iter().filter(|q| q.len() * 250 > h * h && q.iter().all(|i| within(*i)));
        let (signs, size) = signs.fold((0, 0), |a, q| (a.0 + 1, a.1 + q.len()));
        // Жирные буквы слипаются в один-два знака. Тогда смотрим на края: у плашки они ровные.
        // У слипшегося слова просветы внутри букв тоже похожи на знаки, но места занимают мало
        let mut own = vec![false; w * h];
        v.iter().for_each(|i| own[*i] = true);
        if size * 14 > bw * bh && (signs >= 3 || signs > 0 && bw * 10 > bh * 16 && boxed(&own, w, b, 16)) {
            // Кромка самой плашки остаётся на месте вместе с ней
            for (i, on) in on.iter_mut().enumerate() {
                *on = left[i] && within(i);
            }
            return;
        }
    }
}

/// Отдельные пятна маски: точки каждого.
fn pieces(on: &[bool], w: usize, h: usize) -> Vec<Vec<usize>> {
    let (mut seen, mut out) = (vec![false; on.len()], vec![]);
    for s in 0..on.len() {
        if !on[s] || seen[s] {
            continue;
        }
        seen[s] = true;
        let (mut v, mut k) = (vec![s], 0);
        while k < v.len() {
            for j in around(v[k], w, h, true) {
                if on[j] && !seen[j] {
                    seen[j] = true;
                    v.push(j);
                }
            }
            k += 1;
        }
        out.push(v);
    }
    out
}

/// Все четыре стороны прямые. Край бывает рваным, поэтому на каждой смотрим полосу; `most` из двадцати точек должны быть на месте.
fn boxed(on: &[bool], w: usize, s: [usize; 4], most: usize) -> bool {
    let (bw, bh) = (s[2] + 1 - s[0], s[3] + 1 - s[1]);
    let deep = (bh / 6).max(1).min(bw);
    let line = |n: usize, at: &dyn Fn(usize, usize) -> usize| (0..n).filter(|i| (0..deep).any(|d| on[at(*i, d)])).count() * 20 >= n * most;
    line(bw, &|i, d| (s[1] + d) * w + s[0] + i) && line(bw, &|i, d| (s[3] - d) * w + s[0] + i)
        && line(bh, &|i, d| (s[1] + i) * w + s[0] + d) && line(bh, &|i, d| (s[1] + i) * w + s[2] - d)
}

fn span(v: &[usize], w: usize) -> [usize; 4] {
    v.iter().fold([usize::MAX, usize::MAX, 0, 0], |b, i| [b[0].min(i % w), b[1].min(i / w), b[2].max(i % w), b[3].max(i / w)])
}

/// Квадратик для галочки у края надписи: до букв просвет, а цвет тот же, поэтому узнаём по форме.
/// Сама галочка другого цвета и часто вылезает наружу, её не считаем.
fn tick_box(px: &[Rgb], ink: Rgb, w: usize, v: &[usize], all: &[[usize; 4]]) -> bool {
    let frame: Vec<usize> = v.iter().copied().filter(|i| far(px[*i], ink) < 60).collect();
    if frame.len() < 12 {
        return false;
    }
    let (s, whole) = (span(&frame, w), span(v, w));
    let (bw, bh) = (s[2] + 1 - s[0], s[3] + 1 - s[1]);
    let mut on = vec![false; px.len()];
    frame.iter().for_each(|i| on[*i] = true);
    if bh < 7 || bw * 10 < bh * 7 || bw * 10 > bh * 15 || !boxed(&on, w, s, 13) {
        return false;
    }
    let others = || all.iter().filter(|o| o[2] < whole[0] || o[0] > whole[2]);
    let gap = others().map(|o| if o[0] > whole[2] { o[0] - s[2] } else { s[0] - o[2] }).min().unwrap_or(0);
    // Между буквами просвет меньше, даже если крайняя из них «D» или «П»
    let mut row: Vec<&[usize; 4]> = others().collect();
    row.sort();
    let mut gaps: Vec<usize> = row.windows(2).map(|q| q[1][0].saturating_sub(q[0][2])).collect();
    gaps.sort_unstable();
    gap * 10 > bh * 3 && gap > gaps.get(gaps.len() / 2).copied().unwrap_or(0) * 2 && (others().all(|o| o[0] > whole[2]) || others().all(|o| o[2] < whole[0]))
}

pub fn letters(p: &Pic, s: Spot) -> Option<Letters> {
    let (x, y) = (s[0].max(0.0) as usize, s[1].max(0.0) as usize);
    let (x1, y1) = ((s[2].ceil().max(0.0) as usize).min(p.w), (s[3].ceil().max(0.0) as usize).min(p.h));
    if x1 < x + 5 || y1 < y + 5 {
        return None;
    }
    let (w, h) = (x1 - x, y1 - y);
    let px: Vec<Rgb> = (0..w * h).map(|i| at(p, x + i % w, y + i / w)).collect();
    let edge: Vec<Rgb> = (0..w * h).filter(|i| i / w == 0 || i / w == h - 1).map(|i| px[i]).collect();
    let bg = [0, 1, 2].map(|c| median(edge.iter().map(|p| p[c]).collect()));
    let mut gap: Vec<i32> = px.iter().map(|p| far(*p, bg)).collect();
    gap.sort_unstable();
    // Край сглаженной буквы это две-три ступеньки, поэтому граница впятеро мельче разницы с фоном
    let mut step = (gap[gap.len() * 19 / 20] / 5).clamp(6, 36);
    let share = |on: &[bool]| on.iter().filter(|v| **v).count() as f32 / on.len() as f32;
    // Плашку ищем при каждом шаге: иначе она одна занимает всё место и кажется рябым фоном
    let look = |step| {
        let mut on = inside(&px, w, h, step);
        plate(&px, &mut on, w, h, step);
        on
    };
    let mut on = look(step);
    // Рябой фон не пускает внутрь: шагаем шире. Размытые буквы, наоборот, пропускают: мельче
    while share(&on) > 0.6 && step < 90 {
        step = step * 4 / 3;
        on = look(step);
    }
    while share(&on) < 0.04 && step > 5 {
        step = step * 2 / 3;
        on = look(step);
    }


    // Крошки фона и значок другого цвета это не буквы
    let crumb = ((h * h) as f32 * 0.004).max(1.0) as usize;
    let mut parts = pieces(&on, w, h);
    parts.retain(|v| v.len() > crumb);
    let spans: Vec<[usize; 4]> = parts.iter().map(|v| span(v, w)).collect();
    let wide = |s: &[usize; 4]| s[2] + 1 - s[0];
    let sum: usize = spans.iter().map(wide).sum();
    // Цвет надписи выбирают сами куски, кто шире: крупный значок не перевесит тонкие буквы
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by_key(|i| std::cmp::Reverse(wide(&spans[*i])));
    order.truncate(40);
    let inks: Vec<(Rgb, usize)> = order.iter().map(|i| (piece_ink(&px, &on, &parts[*i], spans[*i], bg, w, h), wide(&spans[*i]))).collect();
    let best = |score: &dyn Fn(Rgb) -> usize| inks.iter().map(|c| (c.0, score(c.0))).fold((bg, 0), |a, b| if b.1 > a.1 { b } else { a }).0;
    let mut main = best(&|c| inks.iter().filter(|o| far(o.0, c) < 60).map(|o| o.1).sum());
    if inks.iter().filter(|o| far(o.0, main) < 60).count() < 2 {
        // Победил один кусок: это может быть лента, слитая с концом слова. Цвет букв есть и в ней, и в остальных
        main = best(&|c| order.iter().filter(|i| parts[**i].iter().filter(|p| far(px[**p], c) < 60).count() * 12 > parts[**i].len()).map(|i| wide(&spans[*i])).sum());
    }
    // Верх и низ строки: обрывок чужого рисунка над ней это не буква
    let middle = |k: usize| { let mut v: Vec<usize> = spans.iter().map(|s| s[k]).collect(); v.sort_unstable(); v.get(v.len() / 2).copied().unwrap_or(0) };
    let (top, low) = (middle(1), middle(3));
    let slack = (low - top.min(low)) / 4 + 1;
    let own: Vec<usize> = parts.iter().map(|v| v.iter().filter(|i| far(px[**i], main) < 90).count()).collect();
    let boxes: Vec<bool> = parts.iter().map(|v| tick_box(&px, main, w, v, &spans)).collect();
    // Буква на цветном пятне сливается с ним в один кусок, но своего цвета в ней много
    let odd: Vec<bool> = (0..parts.len()).map(|i| boxes[i] || own[i] * 25 < parts[i].len()).collect();
    let tall = low - top.min(low);
    let icon = spans.iter().zip(&odd).any(|q| *q.1 && (q.0[3] - q.0[1]) * 5 > tall * 2);
    // Узкая крошка далеко от остальных это край кнопки по другую сторону значка, а не буква
    let mut row: Vec<[usize; 4]> = spans.iter().zip(&odd).filter(|q| !q.1).map(|q| *q.0).collect();
    row.sort();
    let lone = |a: &[usize; 4], gap: usize| wide(a) * 3 < tall.max(3) && gap * 5 > tall * 4;
    while row.len() > 1 && lone(&row[0], row[1][0].saturating_sub(row.iter().filter(|s| s[0] < row[1][0]).map(|s| s[2]).max().unwrap_or(0))) {
        row.remove(0);
    }
    while row.len() > 1 && lone(&row[row.len() - 1], row[row.len() - 1][0].saturating_sub(row[..row.len() - 1].iter().map(|s| s[2]).max().unwrap_or(0))) {
        row.pop();
    }
    let (from, to) = (row.first().map_or(0, |s| s[0]), row.last().map_or(w, |s| s[0]));
    let keep: Vec<bool> = (0..parts.len()).map(|i| {
        let s = &spans[i];
        // Вместе с квадратиком остаётся и галочка в нём
        let within = |o: &[usize; 4]| (s[2].min(o[2]) + 1).saturating_sub(s[0].max(o[0])) * 2 > wide(s);
        !odd[i] && s[3] + slack >= top && s[1] <= low + slack
            && !spans.iter().zip(&boxes).any(|(o, b)| *b && within(o)) && s[0] >= from && s[0] <= to
    }).collect();
    let kept: usize = spans.iter().zip(&keep).filter(|q| *q.1).map(|q| wide(q.0)).sum();
    let mut near_icon = false;
    if kept < sum && kept * 5 > sum * 2 {
        near_icon = icon;
        let mut k = keep.iter();
        parts.retain(|_| *k.next().unwrap());
    }
    // От куска, слитого с рисунком, берём только саму букву с её краем
    let reach = (h / 14).max(2) as i32;
    for v in &mut parts {
        let near: Vec<usize> = v.iter().copied().filter(|i| far(px[*i], main) < 90).collect();
        if near.len() * 5 < v.len() * 2 && near.len() > crumb {
            let mut on = vec![false; w * h];
            for i in near {
                let (x, y) = ((i % w) as i32, (i / w) as i32);
                for (a, b) in (-reach..=reach).flat_map(|a| (-reach..=reach).map(move |b| (x + a, y + b))) {
                    if a >= 0 && b >= 0 && a < w as i32 && b < h as i32 {
                        on[b as usize * w + a as usize] = true;
                    }
                }
            }
            v.retain(|i| on[*i]);
        }
    }
    if parts.is_empty() {
        return None;
    }
    let mut core = vec![false; w * h];
    let (mut l, mut t, mut r, mut b) = (w, h, 0, 0);
    for &i in parts.iter().flatten() {
        core[i] = true;
        (l, t, r, b) = (l.min(i % w), t.min(i / w), r.max(i % w), b.max(i / w));
    }
    let mut mask = core.clone();
    for _ in 0..1 + (h as f32 * 0.04).round() as usize {
        let was = mask.clone();
        for i in (0..w * h).filter(|i| was[*i]) {
            around(i, w, h, true).for_each(|j| mask[j] = true);
        }
    }
    let clean = fill(&px, &mask, w, h);
    let ink = ink(&px, &core, &clean, w, h);
    Some(Letters { x, y, w, h, mask, clean, ink, tight: [(x + l) as f32, (y + t) as f32, (x + r + 1) as f32, (y + b + 1) as f32], icon: near_icon })
}

/// Фон под буквами: от краёв внутрь, каждая точка по уже известным соседям, потом сглаживаем швы.
fn fill(px: &[Rgb], mask: &[bool], w: usize, h: usize) -> Vec<Rgb> {
    let mut v: Vec<[f32; 3]> = px.iter().map(|p| p.map(f32::from)).collect();
    let mut known: Vec<bool> = mask.iter().map(|m| !m).collect();
    let holes: Vec<usize> = (0..mask.len()).filter(|i| mask[*i]).collect();
    let mut left = holes.clone();
    let mean = |v: &[[f32; 3]], known: &[bool], i: usize| {
        let (mut s, mut n) = ([0.0; 3], 0.0);
        for j in around(i, w, h, true).filter(|j| known[*j]) {
            (0..3).for_each(|c| s[c] += v[j][c]);
            n += 1.0;
        }
        (n > 0.0).then(|| s.map(|x| x / n))
    };
    while !left.is_empty() {
        let got: Vec<(usize, [f32; 3])> = left.iter().filter_map(|i| Some((*i, mean(&v, &known, *i)?))).collect();
        if got.is_empty() {
            break;
        }
        for (i, c) in got {
            v[i] = c;
            known[i] = true;
        }
        left.retain(|i| !known[*i]);
    }
    for _ in 0..10 {
        for &i in &holes {
            if let Some(c) = mean(&v, &known, i) {
                v[i] = c;
            }
        }
    }
    v.into_iter().map(|p| p.map(|c| c.round() as u8)).collect()
}

/// То же для одного куска, без остальной картинки.
fn piece_ink(px: &[Rgb], on: &[bool], v: &[usize], s: [usize; 4], bg: Rgb, w: usize, h: usize) -> Rgb {
    // Фон берём вплотную к букве: у надписи на кнопке он не тот, что за кнопкой
    let near: Vec<Rgb> = (s[1].saturating_sub(2)..(s[3] + 3).min(h)).flat_map(|y| (s[0].saturating_sub(2)..(s[2] + 3).min(w)).map(move |x| y * w + x)).filter(|i| !on[*i]).map(|i| px[i]).collect();
    let bg = if near.is_empty() { bg } else { [0, 1, 2].map(|c| median(near.iter().map(|p| p[c]).collect())) };
    // Вокруг оставляем по точке фона, иначе край буквы не считался бы краем
    let (bw, bh) = (s[2] + 3 - s[0], s[3] + 3 - s[1]);
    let (mut part, mut own) = (vec![bg; bw * bh], vec![false; bw * bh]);
    for i in v {
        let j = (i / w + 1 - s[1]) * bw + i % w + 1 - s[0];
        (part[j], own[j]) = (px[*i], true);
    }
    ink(&part, &own, &vec![bg; bw * bh], bw, bh)
}

/// Цвет букв. Обводка снаружи и тонкая, поэтому чем глубже точка, тем она важнее.
fn ink(px: &[Rgb], core: &[bool], clean: &[Rgb], w: usize, h: usize) -> Rgb {
    let mut deep: Vec<u32> = core.iter().map(|c| *c as u32).collect();
    for d in 1..6 {
        let edge: Vec<usize> = (0..deep.len()).filter(|i| deep[*i] == d && around(*i, w, h, false).all(|j| deep[j] >= d)).collect();
        edge.iter().for_each(|i| deep[*i] = d + 1);
    }
    let mut gap: Vec<i32> = (0..px.len()).filter(|i| core[*i]).map(|i| far(px[i], clean[i])).collect();
    gap.sort_unstable();
    let most = gap.get(gap.len() * 9 / 10).copied().unwrap_or(0);
    // Просвет внутри «О» закрыт со всех сторон, но цвет у него фоновый
    let good: Vec<usize> = (0..px.len()).filter(|i| core[*i] && far(px[*i], clean[*i]) * 4 >= most).collect();
    let mut bins = vec![0u32; 512];
    let bin = |p: Rgb| (p[0] as usize >> 5) << 6 | (p[1] as usize >> 5) << 3 | p[2] as usize >> 5;
    good.iter().for_each(|i| bins[bin(px[*i])] += deep[*i] * deep[*i]);
    let centre = |t: usize| [t >> 6, t >> 3 & 7, t & 7].map(|v| (v as u8) << 5 | 16);
    let best = |ok: &dyn Fn(Rgb) -> bool| (0..512).rev().filter(|b| ok(centre(*b))).max_by_key(|b| bins[*b]).unwrap_or(0);
    let mut top = best(&|_| true);
    // У тонких букв обводки больше, чем самих букв. Она стоит вплотную к фону, а сами буквы к нему не выходят
    let edge = |t: usize| {
        let (n, out) = good.iter().filter(|i| bin(px[**i]) == t).fold((1, 0), |a, i| (a.0 + 1, a.1 + (deep[*i] == 1) as usize));
        out * 100 / n
    };
    let first = centre(top);
    let inner = best(&|c| far(c, first) > 100);
    // Край сглаженных букв разбивает их цвет на оттенки, поэтому считаем вместе с соседними
    let all = |t: usize| good.iter().filter(|i| far(px[**i], centre(t)) < 60).map(|i| deep[*i] * deep[*i]).sum::<u32>();
    if all(inner) * 5 > all(top) * 2 && edge(top) > 20 && edge(inner) * 4 < edge(top) {
        top = inner;
    }
    let mean = |v: Vec<Rgb>| [0, 1, 2].map(|c| (v.iter().map(|p| p[c] as usize).sum::<usize>() / v.len().max(1)) as u8);
    let mid = mean(good.iter().map(|i| px[*i]).filter(|p| bin(*p) == top).collect());
    mean(good.iter().map(|i| px[*i]).filter(|p| far(*p, mid) < 28).collect())
}

/// Сеть иногда отмечает только середину слова. Идём в стороны, пока рядом стоят буквы того же цвета.
pub(crate) fn grow(p: &Pic, l: &Letters, s: Spot) -> Spot {
    let h = l.tight[3] - l.tight[1];
    let (gap, most) = ((h * 0.5).max(3.0) as i64, (h * 5.0) as i64);
    let (y0, y1) = (l.tight[1] as usize, (l.tight[3] as usize).min(p.h));
    let walk = |from: i64, d: i64| -> i64 {
        let (mut x, mut end, mut solid) = (from, from, 0);
        while (x - end).abs() <= gap && x >= 0 && x < p.w as i64 {
            let n = (y0..y1).filter(|y| far(at(p, x as usize, *y), l.ink) < 60).count();
            solid = if n * 4 > (y1 - y0) * 3 { solid + 1 } else { 0 };
            // Широкая сплошная полоса это рамка или пятно, а бесконечная строка это сам фон
            if solid as f32 > h * 0.9 || (x - from).abs() > most {
                return from;
            }
            if n > 0 {
                end = x;
            }
            x += d;
        }
        end
    };
    let (a, b) = (walk(s[0] as i64, -1), walk(s[2] as i64 - 1, 1));
    let pad = (h * 0.3).max(3.0);
    [if a < s[0] as i64 { (a as f32 - pad).max(0.0) } else { s[0] }, s[1], if b > s[2] as i64 - 1 { (b as f32 + pad).min(p.w as f32) } else { s[2] }, s[3]]
}

/// Сколько места слева и справа от надписи с тем же фоном: до края кнопки, значка или рисунка.
pub fn room(p: &Pic, [x, y, w, h]: [f32; 4]) -> [f32; 2] {
    let rows: Vec<usize> = (0..7).map(|i| ((y + h * i as f32 / 6.0) as usize).min(p.h - 1)).collect();
    let walk = |from: f32, d: i64| {
        // Первые точки это размытый край самих букв
        let start = (from as i64 + d * 3).clamp(0, p.w as i64 - 1);
        let (mut x, mut n) = (start, 0.0);
        while x >= 0 && x < p.w as i64 && n < w * 3.0 && rows.iter().all(|y| far(at(p, x as usize, *y), at(p, start as usize, *y)) < 40) {
            x += d;
            n += 1.0;
        }
        n
    };
    [walk(x, -1), walk(x + w - 1.0, 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Картинка 120×40: цвет каждой точки по её месту.
    fn pic(f: impl Fn(usize, usize) -> Rgb) -> Vec<u8> {
        (0..120 * 40).flat_map(|i| { let c = f(i % 120, i / 120); [c[0], c[1], c[2], 0] }).collect()
    }

    /// Выдуманные буквы: палки 3 точки шириной через каждые 8.
    fn stick(x: usize, y: usize, from: usize, to: usize) -> bool {
        (from..to).contains(&x) && (12..26).contains(&y) && (x - from) % 8 < 3
    }

    #[test]
    fn only_letters_are_erased() {
        // Светлая кнопка на чёрном, место захватило её края: за букву раньше считалась вся кнопка
        let button = |x: usize, y: usize| if (10..100).contains(&x) && (6..34).contains(&y) { [236, 230, 208] } else { [8, 8, 8] };
        let px = pic(|x, y| if stick(x, y, 40, 80) { [50, 45, 45] } else { button(x, y) });
        let l = letters(&Pic { w: 120, h: 40, px: &px, bgr: false }, [2.0, 2.0, 110.0, 38.0]).unwrap();
        assert_eq!(l.tight, [40.0, 12.0, 75.0, 26.0]);
        assert_eq!(l.ink, [50, 45, 45]);
        assert!(!l.icon);
        for i in 0..l.w * l.h {
            let (x, y) = (l.x + i % l.w, l.y + i / l.w);
            assert!(far(l.clean[i], button(x, y)) < 4, "край кнопки не размазан: {x} {y}");
            assert!(l.mask[i] || !stick(x, y, 40, 80));
        }
        assert!(l.mask.iter().filter(|m| **m).count() * 2 < l.mask.len());
        // Место для перевода кончается у края кнопки
        let [a, b] = room(&Pic { w: 120, h: 40, px: &px, bgr: false }, [40.0, 12.0, 35.0, 14.0]);
        assert_eq!((a, b), (28.0, 23.0));
    }

    #[test]
    fn icon_and_outline_are_not_the_colour() {
        // Синий значок слева, белые буквы с чёрной обводкой
        let px = pic(|x, y| {
            if (20..32).contains(&x) && (12..26).contains(&y) { return [20, 60, 220] }
            if (44..104).contains(&x) && (8..32).contains(&y) && (x - 44) % 12 < 9 {
                return if (10..30).contains(&y) && (2..7).contains(&((x - 44) % 12)) { [255; 3] } else { [0; 3] };
            }
            [150, 120, 90]
        });
        let l = letters(&Pic { w: 120, h: 40, px: &px, bgr: false }, [12.0, 2.0, 112.0, 38.0]).unwrap();
        assert_eq!(l.ink, [255; 3]);
        assert!(l.icon);
        assert_eq!(l.tight[0], 44.0);
        assert!(letters(&Pic { w: 120, h: 40, px: &[90; 120 * 40 * 4], bgr: false }, [0.0, 0.0, 100.0, 30.0]).is_none(), "на ровном месте букв нет");
    }

    #[test]
    fn thin_letters_inside_a_thick_outline() {
        // Белая палка в одну точку, вокруг неё по две чёрных: чёрного впятеро больше
        let px = pic(|x, y| match (x.wrapping_sub(20) % 6, (20..80).contains(&x) && (10..28).contains(&y)) {
            (2, true) if (12..26).contains(&y) => [255; 3],
            (0..=4, true) => [0; 3],
            _ => [150, 180, 190],
        });
        let l = letters(&Pic { w: 120, h: 40, px: &px, bgr: false }, [12.0, 4.0, 90.0, 34.0]).unwrap();
        assert_eq!(l.ink, [255; 3]);
    }

    #[test]
    fn colour_is_compared_with_the_button() {
        // Вокруг кнопки чёрное, у тёмных букв размытый край, рядом синий значок
        let px = pic(|x, y| {
            if !(4..116).contains(&x) || !(8..30).contains(&y) { return [12; 3] }
            if (8..22).contains(&x) && (11..27).contains(&y) { return [50, 110, 170] }
            if stick(x, y, 34, 90) { return if (x - 34) % 8 == 1 { [50, 45, 45] } else { [120, 115, 105] } }
            [236, 230, 208]
        });
        let l = letters(&Pic { w: 120, h: 40, px: &px, bgr: false }, [0.0, 2.0, 120.0, 36.0]).unwrap();
        assert!(l.icon && l.tight[0] == 34.0, "{:?} {:?}", l.tight, l.ink);
    }

    #[test]
    fn tick_box_stays() {
        // Квадратик того же цвета, что и буквы, с красной галочкой: по нему видно, включено ли
        let px = pic(|x, y| {
            let edge = (14..30).contains(&x) && (11..27).contains(&y) && !((17..27).contains(&x) && (14..24).contains(&y));
            if (18..33).contains(&x) && (15..20).contains(&y) { [180, 10, 30] } else if edge || stick(x, y, 44, 100) { [250; 3] } else { [100, 85, 60] }
        });
        let l = letters(&Pic { w: 120, h: 40, px: &px, bgr: false }, [8.0, 4.0, 108.0, 36.0]).unwrap();
        assert!(l.icon);
        assert_eq!((l.tight[0], l.ink), (44.0, [250; 3]));
        assert!((0..l.mask.len()).all(|i| !l.mask[i] || l.x + i % l.w > 34), "квадратик и галочка не стёрты");
    }

    #[test]
    fn ribbon_under_a_word_is_not_a_letter() {
        // Зелёная лента целиком под концом слова: своего цвета букв в ней мало, но он есть
        let ribbon = |x: usize, y: usize| (58..96).contains(&x) && (9..34).contains(&y);
        let back = |x: usize, y: usize| if ribbon(x, y) { [120, 130, 30] } else { [60, 20, 20] };
        let px = pic(|x, y| if stick(x, y, 20, 90) { [250; 3] } else { back(x, y) });
        let l = letters(&Pic { w: 120, h: 40, px: &px, bgr: false }, [10.0, 2.0, 110.0, 38.0]).unwrap();
        assert_eq!(l.ink, [250; 3]);
        assert!(l.tight[1] >= 9.0 && l.tight[3] <= 29.0, "{:?}", l.tight);
    }

    #[test]
    fn half_of_a_word_grows_to_the_whole() {
        let px = pic(|x, y| if stick(x, y, 20, 90) { [255; 3] } else if x < 60 { [60, 20, 20] } else { [90, 110, 30] });
        let p = Pic { w: 120, h: 40, px: &px, bgr: false };
        let s = [42.0, 8.0, 71.0, 30.0];
        let g = grow(&p, &letters(&p, s).unwrap(), s);
        assert!(g[0] <= 18.0 && g[0] > 10.0 && g[2] >= 87.0 && g[2] < 100.0, "{g:?}");
        assert_eq!((g[1], g[3]), (8.0, 30.0));
        // Слово найдено целиком: место не меняется
        let s = [14.0, 8.0, 96.0, 30.0];
        assert_eq!(grow(&p, &letters(&p, s).unwrap(), s), s);
    }
}
