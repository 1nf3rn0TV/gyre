//! What Windows itself can do: read odd pictures, draw PDF pages, read text, find faces, run a model.

use anyhow::{anyhow, Context, Result};
use image::{DynamicImage, RgbaImage};
use std::path::Path;
use windows::core::{Interface, GUID, HSTRING};
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;

/// Keep COM loaded for the life of the program, whatever thread asks first.
pub fn keep_com() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        let _ = CoIncrementMTAUsage();
    });
}

/// Whether this PC has an NVIDIA card, which is what CUDA needs.
pub fn nvidia() -> bool {
    // for pictures of the pages, and for tests
    std::env::var_os("GYRE_NVIDIA").map_or_else(|| nvidia_memory() > 0, |v| v == "1")
}

/// How much memory the largest NVIDIA card has. None is 0.
pub fn nvidia_memory() -> u64 {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
    static HAS: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *HAS.get_or_init(|| {
        let Ok(f) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return 0 };
        (0..).map_while(|i| unsafe { f.EnumAdapters1(i) }.ok()).filter_map(|a| unsafe { a.GetDesc1() }.ok()).filter(|d| d.VendorId == 0x10DE && d.Flags & 2 == 0).map(|d| (d.DedicatedVideoMemory as u64).max(1)).max().unwrap_or(0)
    })
}

/// The names of the graphics cards.
pub fn cards() -> Vec<String> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
    let Ok(f) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return vec![] };
    let mut v: Vec<String> = (0..).map_while(|i| unsafe { f.EnumAdapters1(i) }.ok()).filter_map(|a| unsafe { a.GetDesc1() }.ok()).filter(|d| d.Flags & 2 == 0).map(|d| String::from_utf16_lossy(&d.Description).trim_end_matches('\0').trim().to_string()).collect();
    v.dedup();
    v
}

fn factory() -> Result<IWICImagingFactory> {
    keep_com();
    Ok(unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)? })
}

/// Open a picture with Windows' own readers: HEIC, camera RAW, JPEG XR and whatever extensions are installed.
pub fn open_picture(path: &Path) -> Result<DynamicImage> {
    unsafe {
        let f = factory()?;
        let dec = f.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let frame = dec.GetFrame(0)?;
        let turn = turn_of(&frame);
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        if w == 0 || h == 0 || w as u64 * h as u64 > 400_000_000 {
            return Err(anyhow!("This picture is too large"));
        }
        let mut px = vec![0u8; w as usize * h as usize * 4];
        if in_srgb(&f, &frame, w * 4, &mut px).is_err() {
            let c = f.CreateFormatConverter()?;
            c.Initialize(&frame, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            c.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
        }
        let mut img = DynamicImage::ImageRgba8(RgbaImage::from_raw(w, h, px).context("no picture")?);
        if let Some(o) = image::metadata::Orientation::from_exif(turn) {
            img.apply_orientation(o);
        }
        if img.as_rgba8().is_some_and(|i| i.pixels().all(|p| p[3] == 255)) {
            img = DynamicImage::ImageRgb8(img.to_rgb8());
        }
        Ok(img)
    }
}

/// Every page of a file that holds several pictures.
pub fn open_frames(path: &Path) -> Result<Vec<DynamicImage>> {
    unsafe {
        let f = factory()?;
        let dec = f.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let mut out = Vec::new();
        for i in 0..dec.GetFrameCount()? {
            let frame = dec.GetFrame(i)?;
            let (mut w, mut h) = (0, 0);
            frame.GetSize(&mut w, &mut h)?;
            if w == 0 || h == 0 || w as u64 * h as u64 > 400_000_000 {
                return Err(anyhow!("This picture is too large"));
            }
            let mut px = vec![0u8; w as usize * h as usize * 4];
            let c = f.CreateFormatConverter()?;
            c.Initialize(&frame, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            c.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
            out.push(DynamicImage::ImageRgba8(RgbaImage::from_raw(w, h, px).context("no picture")?));
        }
        Ok(out)
    }
}

/// The same colours on any screen: phones save wide colours with a note that other formats lose.
unsafe fn in_srgb(f: &IWICImagingFactory, frame: &IWICBitmapFrameDecode, stride: u32, px: &mut [u8]) -> Result<()> {
    unsafe {
        let mut n = 0;
        frame.GetColorContexts(&mut [], &mut n)?;
        if n == 0 {
            return Err(anyhow!("no profile"));
        }
        let from = f.CreateColorContext()?;
        let mut list = [Some(from.clone())];
        frame.GetColorContexts(&mut list, &mut n)?;
        let to = f.CreateColorContext()?;
        to.InitializeFromExifColorSpace(1)?;
        let t = f.CreateColorTransformer()?;
        t.Initialize(frame, &from, &to, &GUID_WICPixelFormat32bppRGBA)?;
        t.CopyPixels(std::ptr::null(), stride, px)?;
    }
    Ok(())
}

unsafe fn turn_of(frame: &IWICBitmapFrameDecode) -> u8 {
    unsafe {
        let Ok(q) = frame.GetMetadataQueryReader() else { return 1 };
        let mut v = Default::default();
        if q.GetMetadataByName(windows::core::w!("System.Photo.Orientation"), &mut v).is_err() {
            return 1;
        }
        u16::try_from(&v).map_or(1, |n| n as u8)
    }
}

/// The container formats Windows may be able to write.
fn container(ext: &str) -> Option<GUID> {
    match ext {
        "heic" => Some(GUID_ContainerFormatHeif),
        "jxr" | "wdp" => Some(GUID_ContainerFormatWmp),
        _ => None,
    }
}

pub fn save_picture(img: &DynamicImage, path: &Path, ext: &str, quality: f32) -> Result<()> {
    use windows::Win32::System::Com::StructuredStorage::{IPropertyBag2, PROPBAG2};
    let kind = container(ext).ok_or_else(|| anyhow!("Windows can not write {ext}"))?;
    let rgba = img.to_rgba8();
    let bgra: Vec<u8> = rgba.pixels().flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
    let (w, h) = rgba.dimensions();
    let work = || -> windows::core::Result<()> {
        unsafe {
            let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let stream = f.CreateStream()?;
            stream.InitializeFromFilename(&HSTRING::from(path), GENERIC_WRITE.0)?;
            let enc = f.CreateEncoder(&kind, std::ptr::null())?;
            enc.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let (mut frame, mut bag): (Option<IWICBitmapFrameEncode>, Option<IPropertyBag2>) = (None, None);
            enc.CreateNewFrame(&mut frame, &mut bag)?;
            let frame = frame.ok_or_else(windows::core::Error::empty)?;
            if let Some(bag) = &bag {
                let mut name: Vec<u16> = "ImageQuality\0".encode_utf16().collect();
                let what = PROPBAG2 { pstrName: windows::core::PWSTR(name.as_mut_ptr()), ..Default::default() };
                let _ = bag.Write(1, &what, &windows::Win32::System::Variant::VARIANT::from(quality));
            }
            frame.Initialize(bag.as_ref())?;
            frame.SetSize(w, h)?;
            let mut fmt = GUID_WICPixelFormat32bppBGRA;
            frame.SetPixelFormat(&mut fmt)?;
            let bmp = f.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppBGRA, w * 4, &bgra)?;
            frame.WriteSource(&bmp, std::ptr::null())?;
            frame.Commit()?;
            enc.Commit()
        }
    };
    keep_com();
    work().map_err(|e| {
        let _ = std::fs::remove_file(path);
        if ext == "heic" { anyhow!("Windows writes HEIC only with the free HEVC add-on from the Microsoft Store") } else { anyhow!("Windows could not write this: {}", e.message()) }
    })
}

/// Whether Windows can write HEIC here. It needs an extension from the Store.
pub fn writes_heic() -> bool {
    static YES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *YES.get_or_init(|| {
        let Ok(t) = crate::Temp::new() else { return false };
        save_picture(&DynamicImage::new_rgb8(64, 64), &t.0.join("a.heic"), "heic", 0.8).is_ok()
    })
}

// ---------- pictures as Windows' newer parts want them ----------

mod rt {
    pub use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    pub use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};
}

fn bitmap(img: &RgbaImage) -> Result<rt::SoftwareBitmap> {
    let bgra: Vec<u8> = img.pixels().flat_map(|p| [p[2], p[1], p[0], 255]).collect();
    let w = rt::DataWriter::new()?;
    w.WriteBytes(&bgra)?;
    Ok(rt::SoftwareBitmap::CreateCopyFromBuffer(&w.DetachBuffer()?, rt::BitmapPixelFormat::Bgra8, img.width() as i32, img.height() as i32)?)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone)]
pub struct Word {
    pub text: String,
    pub at: Area,
}

pub fn can_read_text() -> bool {
    static YES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *YES.get_or_init(|| {
        keep_com();
        std::thread::spawn(|| windows::Media::Ocr::OcrEngine::TryCreateFromUserProfileLanguages().is_ok()).join().unwrap_or(false)
    })
}

/// Lines of words found in a picture, with where they are. Nothing leaves this PC.
pub fn read_words(img: &DynamicImage) -> Result<Vec<Vec<Word>>> {
    use windows::Media::Ocr::OcrEngine;
    keep_com();
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().context("Windows has no text recognition for your language")?;
    let max = OcrEngine::MaxImageDimension()?;
    let long = img.width().max(img.height());
    // small text reads much better when it is enlarged
    let scale = if long > max { max as f32 / long as f32 } else if long < 1000 { 2.0 } else { 1.0 };
    let (w, h) = ((img.width() as f32 * scale) as u32, (img.height() as f32 * scale) as u32);
    let sized = if scale == 1.0 { img.to_rgba8() } else { img.resize_exact(w.max(1), h.max(1), image::imageops::FilterType::CatmullRom).to_rgba8() };
    let found = engine.RecognizeAsync(&bitmap(&sized)?)?.join()?;
    let mut out = Vec::new();
    for line in found.Lines()? {
        let mut words = Vec::new();
        for word in line.Words()? {
            let r = word.BoundingRect()?;
            words.push(Word { text: word.Text()?.to_string(), at: Area { x: r.X / scale, y: r.Y / scale, w: r.Width / scale, h: r.Height / scale } });
        }
        out.push(words);
    }
    Ok(out)
}

pub fn read_text(img: &DynamicImage) -> Result<String> {
    let lines = read_words(img)?;
    Ok(lines.iter().map(|l| l.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\r\n"))
}

pub fn faces(img: &DynamicImage) -> Result<Vec<Area>> {
    use windows::Media::FaceAnalysis::FaceDetector;
    keep_com();
    let long = img.width().max(img.height()) as f32;
    let scale = (1920.0 / long).min(1.0);
    let small = img.resize_exact(((img.width() as f32 * scale) as u32).max(1), ((img.height() as f32 * scale) as u32).max(1), image::imageops::FilterType::Triangle).to_rgba8();
    let gray = rt::SoftwareBitmap::Convert(&bitmap(&small)?, rt::BitmapPixelFormat::Gray8)?;
    let found = FaceDetector::CreateAsync()?.join()?.DetectFacesAsync(&gray)?.join()?;
    let mut out = Vec::new();
    for f in found {
        let b = f.FaceBox()?;
        out.push(Area { x: b.X as f32 / scale, y: b.Y as f32 / scale, w: b.Width as f32 / scale, h: b.Height as f32 / scale });
    }
    Ok(out)
}

// ---------- PDF pages ----------

pub struct Pages(windows::Data::Pdf::PdfDocument);

impl Pages {
    pub fn open(path: &Path) -> Result<Pages> {
        Pages::from_bytes(&std::fs::read(path)?, "")
    }
    pub fn from_bytes(data: &[u8], password: &str) -> Result<Pages> {
        use windows::Data::Pdf::PdfDocument;
        keep_com();
        let s = rt::InMemoryRandomAccessStream::new()?;
        let w = rt::DataWriter::CreateDataWriter(&s)?;
        w.WriteBytes(data)?;
        w.StoreAsync()?.join()?;
        w.DetachStream()?;
        s.Seek(0)?;
        let doc = if password.is_empty() { PdfDocument::LoadFromStreamAsync(&s)?.join() } else { PdfDocument::LoadFromStreamWithPasswordAsync(&s, &HSTRING::from(password))?.join() };
        doc.map(Pages).map_err(|e| {
            // ERROR_WRONG_PASSWORD
            if e.code().0 as u32 & 0xffff == 1323 || e.code().0 as u32 & 0xffff == 86 { anyhow!("This PDF needs a password") } else { anyhow!("This PDF can not be read") }
        })
    }
    pub fn count(&self) -> u32 {
        self.0.PageCount().unwrap_or(0)
    }
    /// The size of a page in points, 72 to an inch.
    pub fn size(&self, i: u32) -> Result<(f32, f32)> {
        let s = self.0.GetPage(i)?.Size()?;
        Ok((s.Width * 0.75, s.Height * 0.75))
    }
    /// Draw a page this many pixels wide.
    pub fn draw(&self, i: u32, width: u32) -> Result<DynamicImage> {
        use windows::Data::Pdf::PdfPageRenderOptions;
        let page = self.0.GetPage(i)?;
        let o = PdfPageRenderOptions::new()?;
        o.SetDestinationWidth(width.max(1))?;
        o.SetIsIgnoringHighContrast(true)?;
        let s = rt::InMemoryRandomAccessStream::new()?;
        page.RenderWithOptionsToStreamAsync(&s, &o)?.join()?;
        let n = s.Size()? as u32;
        let r = rt::DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
        r.LoadAsync(n)?.join()?;
        let mut data = vec![0u8; n as usize];
        r.ReadBytes(&mut data)?;
        Ok(DynamicImage::ImageRgb8(image::load_from_memory(&data)?.to_rgb8()))
    }
    /// Draw a page at so many dots per inch.
    pub fn draw_at(&self, i: u32, dpi: f32) -> Result<DynamicImage> {
        let (w, h) = self.size(i)?;
        let fit = (12_000.0 / (w.max(h) / 72.0 * dpi)).min(1.0);
        self.draw(i, (w / 72.0 * dpi * fit).round() as u32)
    }
}

// ---------- models ----------

/// Run a model that takes one picture and gives back maps, on the graphics card when it can.
/// `input` is planar RGB floats, `side` pixels square. The first map comes back.
/// Free bytes on the disk of a folder.
pub fn free_space(p: &Path) -> Option<u64> {
    let p = p.ancestors().find(|p| p.is_dir())?;
    let mut n = 0;
    unsafe { windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(&HSTRING::from(p), Some(&mut n), None, None).ok()? };
    Some(n)
}

pub fn run_model(model: &Path, side: usize, input: &[f32], processor: bool) -> Result<Vec<f32>> {
    use windows::AI::MachineLearning::*;
    keep_com();
    let go = |device: LearningModelDeviceKind| -> windows::core::Result<Vec<f32>> {
        let m = LearningModel::LoadFromFilePath(&HSTRING::from(model))?;
        let first = m.InputFeatures()?.GetAt(0)?.Name()?;
        let out = m.OutputFeatures()?.GetAt(0)?.Name()?;
        let s = LearningModelSession::CreateFromModelOnDevice(&m, &LearningModelDevice::Create(device)?)?;
        let b = LearningModelBinding::CreateFromSession(&s)?;
        let t = TensorFloat::CreateFromShapeArrayAndDataArray(&[1, 3, side as i64, side as i64], input)?;
        b.Bind(&first, &t)?;
        let r = s.Evaluate(&b, &HSTRING::new())?;
        let v: TensorFloat = r.Outputs()?.Lookup(&out)?.cast()?;
        let v = v.GetAsVectorView()?;
        let mut data = vec![0f32; v.Size()? as usize];
        v.GetMany(0, &mut data)?;
        Ok(data)
    };
    (!processor)
        .then(|| go(LearningModelDeviceKind::DirectXHighPerformance).ok())
        .flatten()
        .filter(|v| v.iter().all(|x| x.is_finite()))
        .map_or_else(|| go(LearningModelDeviceKind::Cpu).map_err(|e| anyhow!("The model did not run: {}", e.message())), Ok)
}

/// The first two numbers of the version of a program or library.
pub fn version(file: &Path) -> Option<(u16, u16)> {
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO};
    let name = HSTRING::from(file.as_os_str());
    unsafe {
        let n = GetFileVersionInfoSizeW(&name, None);
        if n == 0 { return None; }
        let mut b = vec![0u8; n as usize];
        GetFileVersionInfoW(&name, None, n, b.as_mut_ptr() as _).ok()?;
        let (mut p, mut long) = (std::ptr::null_mut(), 0);
        if !VerQueryValueW(b.as_ptr() as _, windows::core::w!("\\"), &mut p, &mut long).as_bool() || (long as usize) < size_of::<VS_FIXEDFILEINFO>() { return None; }
        let v = (p as *const VS_FIXEDFILEINFO).read_unaligned().dwFileVersionMS;
        Some(((v >> 16) as u16, v as u16))
    }
}

/// Load a library and keep it, so that others that ask for it by name get this one.
pub fn preload(file: &Path) {
    if file.is_file() {
        let _ = unsafe { windows::Win32::System::LibraryLoader::LoadLibraryW(&HSTRING::from(file.as_os_str())) };
    }
}

/// The language of Windows, such as `fr-FR`.
pub fn language() -> String {
    let mut b = [0u16; 85];
    let n = unsafe { windows::Win32::Globalization::GetUserDefaultLocaleName(&mut b) } as usize;
    String::from_utf16_lossy(&b[..n.saturating_sub(1)])
}

/// A word nobody can guess, for a key.
pub fn random_word(n: usize) -> Result<String> {
    Ok(random(n)?.iter().map(|b| char::from(b"abcdefghijklmnopqrstuvwxyz234567"[*b as usize % 32])).collect())
}

/// Bytes nobody can guess.
pub fn random(n: usize) -> Result<Vec<u8>> {
    use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
    let mut b = vec![0u8; n];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok()?;
    Ok(b)
}
