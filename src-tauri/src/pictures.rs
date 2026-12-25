//! Pictures and scanned pages through the parts of Windows that are made for them: decoding, changing, and reading the
//! text in them. Everything happens on this computer.
use crate::error::{Error, Result};
use windows::{
    Data::Pdf::PdfDocument,
    Graphics::Imaging::{BitmapAlphaMode, BitmapBounds, BitmapDecoder, BitmapEncoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapRotation, BitmapTransform, ColorManagementMode, ExifOrientationMode},
    Media::Ocr::OcrEngine,
    Storage::Streams::{DataReader, DataWriter, IRandomAccessStream, InMemoryRandomAccessStream},
};

fn bad() -> Error {
    Error::invalid("That picture could not be read. It may be damaged, or Windows has no reader for this type.")
}
/// Windows wants its own apartment for these calls, and the callers come from many threads.
fn apart<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    std::thread::spawn(move || {
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
        let ok = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let r = f();
        if ok {
            unsafe { CoUninitialize() };
        }
        r
    })
    .join()
    .map_err(|_| Error::Other("Windows did not answer.".into()))?
}
fn stream(b: &[u8]) -> Result<InMemoryRandomAccessStream> {
    let s = InMemoryRandomAccessStream::new()?;
    let w = DataWriter::CreateDataWriter(&s)?;
    w.WriteBytes(b)?;
    w.StoreAsync()?.join()?;
    w.FlushAsync()?.join()?;
    w.DetachStream()?;
    s.Seek(0)?;
    Ok(s)
}
fn bytes(s: &InMemoryRandomAccessStream) -> Result<Vec<u8>> {
    let n = s.Size()?;
    let r = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
    r.LoadAsync(n as u32)?.join()?;
    let mut v = vec![0; n as usize];
    r.ReadBytes(&mut v)?;
    Ok(v)
}
fn decoder(s: &IRandomAccessStream) -> Result<BitmapDecoder> {
    BitmapDecoder::CreateAsync(s).and_then(|x| x.join()).map_err(|_| bad())
}

/// Width and height as the picture is shown.
pub fn size(b: Vec<u8>) -> Result<(u32, u32)> {
    apart(move || {
        let s: IRandomAccessStream = windows::core::Interface::cast(&stream(&b)?)?;
        let d = decoder(&s)?;
        Ok((d.OrientedPixelWidth()?, d.OrientedPixelHeight()?))
    })
}

#[derive(Default, Clone, Copy)]
pub struct Change {
    /// Longest side in pixels. Pictures are only made smaller by it.
    pub longest: Option<u32>,
    /// Exact width. The height follows.
    pub width: Option<u32>,
    pub quarter_turns: u32,
    /// Left, top, width and height in pixels of the original.
    pub crop: Option<[u32; 4]>,
}
/// Writes a picture again as png, jpg, bmp, tiff or gif.
pub fn convert(b: Vec<u8>, to: &str, c: Change) -> Result<Vec<u8>> {
    let to = to.to_lowercase();
    apart(move || {
        let id = match to.as_str() {
            "png" => BitmapEncoder::PngEncoderId(),
            "jpg" | "jpeg" => BitmapEncoder::JpegEncoderId(),
            "bmp" => BitmapEncoder::BmpEncoderId(),
            "tif" | "tiff" => BitmapEncoder::TiffEncoderId(),
            "gif" => BitmapEncoder::GifEncoderId(),
            _ => return Err(Error::invalid("Pictures can be written as png, jpg, bmp, tiff or gif.")),
        }?;
        let s: IRandomAccessStream = windows::core::Interface::cast(&stream(&b)?)?;
        let d = decoder(&s)?;
        // Windows scales and cuts before it turns, so the sides are those of the stored picture.
        let (w, h) = (d.PixelWidth()?, d.PixelHeight()?);
        let (ow, oh) = (d.OrientedPixelWidth()?, d.OrientedPixelHeight()?);
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 200_000_000 {
            return Err(Error::invalid("That picture is too large."));
        }
        let mut k = 1.0f64;
        if let Some(l) = c.longest {
            k = k.min(f64::from(l) / f64::from(w.max(h)));
        }
        if let Some(n) = c.width {
            k = f64::from(n.clamp(1, 20_000)) / f64::from(ow);
        }
        let (sw, sh) = (((f64::from(w) * k).round() as u32).max(1), ((f64::from(h) * k).round() as u32).max(1));
        let t = BitmapTransform::new()?;
        t.SetScaledWidth(sw)?;
        t.SetScaledHeight(sh)?;
        t.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
        let (mut fw, mut fh) = if ow == w { (sw, sh) } else { (sh, sw) };
        if let Some([x, y, cw, ch]) = c.crop {
            if ow != w || x.saturating_add(cw) > ow || y.saturating_add(ch) > oh || cw == 0 || ch == 0 {
                return Err(Error::invalid("That part lies outside the picture."));
            }
            t.SetBounds(BitmapBounds { X: x, Y: y, Width: cw, Height: ch })?;
            (fw, fh) = (cw, ch);
        }
        let p = d.GetPixelDataTransformedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Straight, &t, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::DoNotColorManage)?.join().map_err(|_| bad())?;
        let mut px = p.DetachPixelData()?.to_vec();
        if matches!(to.as_str(), "jpg" | "jpeg" | "bmp") {
            // These have no transparency. White is what people expect behind it.
            for p in px.as_chunks_mut::<4>().0 {
                let a = u32::from(p[3]);
                for v in &mut p[..3] {
                    *v = ((u32::from(*v) * a + 255 * (255 - a)) / 255) as u8;
                }
                p[3] = 255;
            }
        }
        let out = InMemoryRandomAccessStream::new()?;
        let e = BitmapEncoder::CreateAsync(id, &out)?.join()?;
        e.SetPixelData(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Straight, fw, fh, 96.0, 96.0, &px)?;
        let turn = [BitmapRotation::None, BitmapRotation::Clockwise90Degrees, BitmapRotation::Clockwise180Degrees, BitmapRotation::Clockwise270Degrees][(c.quarter_turns % 4) as usize];
        e.BitmapTransform()?.SetRotation(turn)?;
        e.FlushAsync()?.join()?;
        bytes(&out)
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
fn recognise(s: &IRandomAccessStream) -> Result<Vec<Vec<Word>>> {
    let none = || Error::NotFound("Windows has no text recognition installed. Add a language with handwriting and text recognition in the settings of Windows.".into());
    let e = OcrEngine::TryCreateFromUserProfileLanguages().map_err(|_| none())?;
    let d = decoder(s)?;
    let (w, h) = (d.PixelWidth()?, d.PixelHeight()?);
    let max = OcrEngine::MaxImageDimension()?.min(6000);
    // Small letters are recognised much better when they are enlarged.
    let k = (f64::from(max) / f64::from(w.max(h))).min(if w.max(h) < 2600 { 2.0 } else { 1.0 });
    let t = BitmapTransform::new()?;
    t.SetScaledWidth((f64::from(w) * k) as u32)?;
    t.SetScaledHeight((f64::from(h) * k) as u32)?;
    t.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    let b = d.GetSoftwareBitmapTransformedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied, &t, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::DoNotColorManage)?.join().map_err(|_| bad())?;
    let r = e.RecognizeAsync(&b)?.join()?;
    let k = k as f32;
    let mut out = vec![];
    for l in r.Lines()? {
        let mut line = vec![];
        for w in l.Words()? {
            let r = w.BoundingRect()?;
            line.push(Word { text: w.Text()?.to_string_lossy(), x: r.X / k, y: r.Y / k, w: r.Width / k, h: r.Height / k });
        }
        out.push(line);
    }
    Ok(out)
}
/// Lines of words with their places in the picture.
pub fn read(b: Vec<u8>) -> Result<Vec<Vec<Word>>> {
    apart(move || recognise(&windows::core::Interface::cast(&stream(&b)?)?))
}
pub fn lines(l: &[Vec<Word>]) -> String {
    l.iter().map(|l| l.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n")
}

/// The text on scanned pages. Returns it together with the number of pages the document has.
pub fn read_pdf(b: Vec<u8>, most: u32) -> Result<(String, u32)> {
    apart(move || {
        let s: IRandomAccessStream = windows::core::Interface::cast(&stream(&b)?)?;
        let d = PdfDocument::LoadFromStreamAsync(&s)?.join().map_err(|_| Error::invalid("That PDF could not be read. It may be encrypted."))?;
        let n = d.PageCount()?;
        let mut out = String::new();
        for i in 0..n.min(most) {
            let p = d.GetPage(i)?;
            let o = windows::Data::Pdf::PdfPageRenderOptions::new()?;
            // About 200 dots per inch.
            o.SetDestinationWidth((p.Size()?.Width * 2.1).clamp(400.0, 3000.0) as u32)?;
            let img = InMemoryRandomAccessStream::new()?;
            p.RenderWithOptionsToStreamAsync(&img, &o)?.join()?;
            let t = lines(&recognise(&windows::core::Interface::cast(&img)?)?);
            if !t.trim().is_empty() {
                out += &format!("[Page {}]\n{t}\n\n", i + 1);
            }
        }
        Ok((out, n))
    })
}

fn open_pdf(b: &[u8]) -> Result<PdfDocument> {
    let s: IRandomAccessStream = windows::core::Interface::cast(&stream(b)?)?;
    PdfDocument::LoadFromStreamAsync(&s)?.join().map_err(|_| Error::invalid("That PDF could not be read. It may be encrypted."))
}
/// Width and height of every page, in points.
pub fn pdf_sizes(b: Vec<u8>) -> Result<Vec<[f32; 2]>> {
    apart(move || {
        let d = open_pdf(&b)?;
        (0..d.PageCount()?.min(3000)).map(|i| { let s = d.GetPage(i)?.Size()?; Ok([s.Width, s.Height]) }).collect()
    })
}
/// One page as a PNG picture. Pages are counted from 0.
pub fn pdf_page(b: Vec<u8>, number: u32, width: u32) -> Result<Vec<u8>> {
    apart(move || {
        let d = open_pdf(&b)?;
        if number >= d.PageCount()? {
            return Err(Error::NotFound("The document has no such page.".into()));
        }
        let o = windows::Data::Pdf::PdfPageRenderOptions::new()?;
        o.SetDestinationWidth(width)?;
        let img = InMemoryRandomAccessStream::new()?;
        d.GetPage(number)?.RenderWithOptionsToStreamAsync(&img, &o)?.join()?;
        bytes(&img)
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    /// A small picture with four different corners.
    pub fn sample(w: u32, h: u32) -> Vec<u8> {
        let rgb: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map(move |x| [if x < w / 2 { 255 } else { 0 }, if y < h / 2 { 255 } else { 0 }, 40])).collect();
        crate::desktop::png(&rgb, w, h).unwrap()
    }
    #[test]
    fn pictures_change_type_and_size() {
        let p = sample(400, 200);
        assert_eq!(size(p.clone()).unwrap(), (400, 200));
        for (to, start) in [("jpg", &[0xFF, 0xD8][..]), ("bmp", b"BM"), ("tiff", b"II"), ("gif", b"GIF8"), ("png", b"\x89PNG")] {
            assert!(convert(p.clone(), to, Change::default()).unwrap().starts_with(start), "{to}");
        }
        let c = |c| size(convert(p.clone(), "png", c).unwrap()).unwrap();
        assert_eq!(c(Change { longest: Some(100), ..Default::default() }), (100, 50));
        assert_eq!(c(Change { width: Some(800), ..Default::default() }), (800, 400));
        assert_eq!(c(Change { quarter_turns: 1, ..Default::default() }), (200, 400));
        assert_eq!(c(Change { crop: Some([10, 10, 50, 40]), ..Default::default() }), (50, 40));
        assert!(convert(p, "png", Change { crop: Some([390, 0, 50, 40]), ..Default::default() }).is_err());
        assert!(convert(b"no picture".to_vec(), "png", Change::default()).is_err());
    }
}
