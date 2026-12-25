//! Чтение текста с картинок средствами самой Windows: без сети и без ИИ.

use serde::Serialize;
use windows::core::HSTRING;
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};

/// Слово и его место: x, y, ширина, высота.
#[derive(Debug, Serialize)]
pub struct Word(String, f32, f32, f32, f32);
pub type Line = Vec<Word>;

impl Word {
    pub fn parts(&self) -> (&str, f32, f32, f32, f32) {
        (&self.0, self.1, self.2, self.3, self.4)
    }

    #[cfg(test)]
    pub fn new(t: &str, x: f32, y: f32, w: f32, h: f32) -> Word {
        Word(t.into(), x, y, w, h)
    }
}

pub fn langs() -> Vec<(String, String)> {
    let list = || -> windows::core::Result<Vec<(String, String)>> {
        OcrEngine::AvailableRecognizerLanguages()?.into_iter().map(|l| Ok((l.LanguageTag()?.to_string(), l.DisplayName()?.to_string()))).collect()
    };
    list().unwrap_or_default()
}

/// Картинка PNG или BMP.
pub fn read(png: &[u8], lang: &str) -> Result<Vec<Line>, String> {
    let run = || -> windows::core::Result<Option<Vec<Line>>> {
        let l = Language::CreateLanguage(&HSTRING::from(lang))?;
        if !OcrEngine::IsLanguageSupported(&l)? {
            return Ok(None);
        }
        let engine = OcrEngine::TryCreateFromLanguage(&l)?;
        let stream = InMemoryRandomAccessStream::new()?;
        let w = DataWriter::CreateDataWriter(&stream)?;
        w.WriteBytes(png)?;
        w.StoreAsync()?.join()?;
        w.DetachStream()?;
        stream.Seek(0)?;
        let bmp = BitmapDecoder::CreateAsync(&stream)?.join()?.GetSoftwareBitmapConvertedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied)?.join()?;
        let mut out = vec![];
        for line in engine.RecognizeAsync(&bmp)?.join()?.Lines()? {
            let mut words = vec![];
            for w in line.Words()? {
                let r = w.BoundingRect()?;
                words.push(Word(w.Text()?.to_string(), r.X, r.Y, r.Width, r.Height));
            }
            out.push(words);
        }
        Ok(Some(out))
    };
    run()
        .map_err(|e| format!("Windows не прочитала картинку: {}", e.code()))?
        .ok_or_else(|| "Windows не умеет читать этот язык: его нужно добавить в параметрах.".into())
}

#[cfg(test)]
mod tests {
    #[test]
    fn broken_picture_is_an_error() {
        // Языка на сервере сборки может не быть, но падать программа не должна
        assert!(super::read(b"not a picture", "en-US").is_err());
        assert!(super::read(b"", "xx").is_err());
    }
}
