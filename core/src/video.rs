//! Ролики `.ogv` (Theora). WebView2 перестал их показывать, а Godot и RPG Maker
//! VX Ace хранят видео именно так. Кадры разбираем сами и отдаём картинками,
//! звук остаётся как есть: его окно играет без нас.

use crate::Res;
use jpeg_encoder::{Encoder, ImageBuffer, JpegColorType, SamplingFactor};
use theora_rs::{th_decode_packetin, th_decode_ycbcr_out, DecoderContext, HeaderParser, ImgPlane, OggPacket, PixelFmt, YCbCrBuffer};

/// Больше кадр не разбираем: такой размер бывает только у испорченного файла.
const MAX: u32 = 8192;

fn bad(_: impl std::fmt::Debug) -> String {
    "Видео повреждено или в незнакомом формате.".into()
}

pub struct Movie {
    parser: HeaderParser,
    dec: Option<DecoderContext>,
    /// Следующий кадр, который ждёт декодер.
    next: usize,
    packets: Vec<Vec<u8>>,
    /// Звуковая дорожка отдельным файлом ogg.
    pub sound: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
}

struct Page<'a> {
    serial: u32,
    first: bool,
    glued: bool,
    lace: &'a [u8],
    body: &'a [u8],
    whole: &'a [u8],
}

/// Страницы ogg подряд. Испорченное место пропускаем до следующей страницы.
fn pages(d: &[u8]) -> impl Iterator<Item = Page<'_>> {
    let mut i = 0;
    std::iter::from_fn(move || loop {
        i += d.get(i..)?.windows(4).position(|w| w == b"OggS")?;
        let page = (|| {
            let n = *d.get(i + 26)? as usize;
            let lace = d.get(i + 27..i + 27 + n)?;
            let len: usize = lace.iter().map(|x| *x as usize).sum();
            let end = i + 27 + n + len;
            Some(Page { serial: u32::from_le_bytes(d[i + 14..i + 18].try_into().ok()?), first: d[i + 5] & 2 != 0, glued: d[i + 5] & 1 != 0, lace, body: d.get(i + 27 + n..end)?, whole: &d[i..end] })
        })();
        match page {
            Some(p) => {
                i += p.whole.len();
                return Some(p);
            }
            None => i += 4,
        }
    })
}

impl Movie {
    pub fn open(d: &[u8]) -> Res<Self> {
        let (mut video, mut audio) = (None, None);
        let (mut packets, mut sound) = (vec![], vec![]);
        let (mut cur, mut open) = (vec![], false);
        for p in pages(d) {
            if p.first {
                if p.body.starts_with(b"\x80theora") {
                    video = video.or(Some(p.serial));
                } else if p.body.starts_with(b"\x01vorbis") || p.body.starts_with(b"OpusHead") {
                    audio = audio.or(Some(p.serial));
                }
            }
            if Some(p.serial) == audio {
                sound.extend(p.whole);
            }
            if Some(p.serial) != video {
                continue;
            }
            // Начало пакета потерялось: хвост без него декодеру не нужен
            let mut lost = p.glued && !open;
            if !p.glued {
                cur.clear();
            }
            let mut at = 0;
            for &l in p.lace {
                cur.extend(&p.body[at..at + l as usize]);
                at += l as usize;
                open = l == 255;
                if !open {
                    let done = std::mem::take(&mut cur);
                    if !std::mem::take(&mut lost) {
                        packets.push(done);
                    }
                }
            }
        }
                let mut parser = HeaderParser::new();
        let mut head = 0;
        while !parser.is_ready() {
            let p = packets.get(head).ok_or("В этом файле нет видео Theora.")?;
            parser.push(&OggPacket { b_o_s: head == 0, packetno: head as i64, ..OggPacket::new(p.clone()) }).map_err(bad)?;
            head += 1;
        }
        packets.drain(..head);
        let i = &parser.info;
        if i.pic_width == 0 || i.pic_height == 0 || i.frame_width > MAX || i.frame_height > MAX || packets.is_empty() {
            return Err(bad(()));
        }
        let fps = if i.fps_numerator == 0 || i.fps_denominator == 0 { 30.0 } else { i.fps_numerator as f64 / i.fps_denominator as f64 };
        Ok(Movie { width: i.pic_width, height: i.pic_height, fps, dec: None, next: 0, packets, sound, parser })
    }

    pub fn frames(&self) -> usize {
        self.packets.len()
    }

    /// Опорный кадр: с него можно начать, не разбирая ролик сначала.
    fn key(p: &[u8]) -> bool {
        p.first().is_some_and(|b| b & 0xc0 == 0)
    }

    /// Точки кадра без полей, которые кодек добавляет по краям.
    pub fn planes(&mut self, n: usize) -> Res<[Vec<u8>; 3]> {
        let n = n.min(self.packets.len() - 1);
        let key = (0..=n).rev().find(|&i| Self::key(&self.packets[i])).unwrap_or(0);
        // Кадр уже показан: для него пакет второй раз подавать нельзя
        let again = self.next == n + 1 && self.dec.is_some();
        if !again && (self.dec.is_none() || self.next > n || self.next < key) {
            self.dec = Some(self.parser.decoder().map_err(bad)?);
            self.next = key;
        }
        let dec = self.dec.as_mut().unwrap();
        while self.next <= n {
            // Испорченный кадр не повод бросать ролик: останется предыдущий
            let _ = th_decode_packetin(dec, &OggPacket { packetno: self.next as i64 + 3, granulepos: -1, ..OggPacket::new(self.packets[self.next].clone()) });
            self.next += 1;
        }
        let f: YCbCrBuffer = th_decode_ycbcr_out(dec).map_err(bad)?;
        let i = &self.parser.info;
        let (sx, sy) = shift(i.pixel_fmt);
        let cut = |p: &ImgPlane, sx: u32, sy: u32| crop(p, (i.pic_x >> sx) as usize, (i.pic_y >> sy) as usize, (i.pic_width + (1 << sx) - 1 >> sx) as usize, (i.pic_height + (1 << sy) - 1 >> sy) as usize);
        Ok([cut(&f[0], 0, 0), cut(&f[1], sx, sy), cut(&f[2], sx, sy)])
    }

    pub fn jpeg(&mut self, n: usize) -> Res<Vec<u8>> {
        let mut p = self.planes(n)?;
        // У видео чёрный это 16, а белый 235. У картинок полный размах
        for (k, v) in p.iter_mut().enumerate() {
            let t: [u8; 256] = std::array::from_fn(|x| {
                let x = x as f32;
                (if k == 0 { (x - 16.0) * 255.0 / 219.0 } else { (x - 128.0) * 255.0 / 224.0 + 128.0 }).round().clamp(0.0, 255.0) as u8
            });
            v.iter_mut().for_each(|b| *b = t[*b as usize]);
        }
        let mut out = vec![];
        let mut e = Encoder::new(&mut out, 88);
        e.set_sampling_factor(SamplingFactor::F_2_2);
        let img = Shot { p, w: self.width as usize, h: self.height as usize, shift: shift(self.parser.info.pixel_fmt) };
        e.encode_image(img).map_err(bad)?;
        Ok(out)
    }
}

fn shift(f: PixelFmt) -> (u32, u32) {
    match f {
        PixelFmt::Pf444 => (0, 0),
        PixelFmt::Pf422 => (1, 0),
        _ => (1, 1),
    }
}

fn crop(p: &ImgPlane, x: usize, y: usize, w: usize, h: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(w * h);
    for r in y..y + h {
        let at = p.data_offset + r * p.stride as usize + x;
        out.extend(p.data.get(at..at + w).unwrap_or(&[]));
    }
    out.resize(w * h, 128);
    out
}

struct Shot {
    p: [Vec<u8>; 3],
    w: usize,
    h: usize,
    shift: (u32, u32),
}

impl ImageBuffer for Shot {
    fn get_jpeg_color_type(&self) -> JpegColorType {
        JpegColorType::Ycbcr
    }
    fn width(&self) -> u16 {
        self.w as u16
    }
    fn height(&self) -> u16 {
        self.h as u16
    }
    fn fill_buffers(&self, y: u16, b: &mut [Vec<u8>; 4]) {
        let y = y as usize;
        b[0].extend(&self.p[0][y * self.w..(y + 1) * self.w]);
        let (sx, sy) = self.shift;
        let w = self.w + (1 << sx) - 1 >> sx;
        for k in 1..3 {
            let row = &self.p[k][(y >> sy) * w..];
            b[k].extend((0..self.w).map(|x| row[x >> sx]));
        }
    }
}
