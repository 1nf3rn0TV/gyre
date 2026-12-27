//! Films and sounds that play inside a window, through the player that is part of Windows.

use crate::gpu::Gpu;
use anyhow::{Context, Result};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Once};
use windows::core::{implement, Interface, BSTR};
use windows::Win32::Foundation::{RECT, S_OK};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::IDXGISurface;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

#[derive(Default)]
struct News {
    ready: AtomicBool,
    failed: AtomicBool,
}

#[implement(IMFMediaEngineNotify)]
struct Ear(Arc<News>);

impl IMFMediaEngineNotify_Impl for Ear_Impl {
    fn EventNotify(&self, event: u32, _: usize, _: u32) -> windows::core::Result<()> {
        match MF_MEDIA_ENGINE_EVENT(event as i32) {
            MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => self.0.ready.store(true, Relaxed),
            MF_MEDIA_ENGINE_EVENT_ERROR => self.0.failed.store(true, Relaxed),
            _ => return Ok(()),
        }
        crate::app::wake();
        Ok(())
    }
}

pub struct Film {
    engine: IMFMediaEngine,
    news: Arc<News>,
    picture: Option<(ID3D11Texture2D, ID2D1Bitmap1, (u32, u32))>,
    /// There is a frame in the picture.
    drawn: bool,
}

impl Film {
    pub fn open(gpu: &Gpu, f: &Path) -> Result<Film> {
        static START: Once = Once::new();
        START.call_once(|| {
            let _ = unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) };
        });
        unsafe {
            // the player decodes on threads of its own with the same graphics card
            if let Ok(m) = gpu.device.cast::<ID3D11Multithread>() {
                let _ = m.SetMultithreadProtected(true);
            }
            let (mut token, mut manager) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.context("no video device")?;
            manager.ResetDevice(&gpu.device, token)?;
            let mut how = None;
            MFCreateAttributes(&mut how, 3)?;
            let how = how.context("no settings")?;
            let news = Arc::new(News::default());
            let ear: IMFMediaEngineNotify = Ear(news.clone()).into();
            how.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &ear)?;
            how.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &manager)?;
            how.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
            let factory: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let engine = factory.CreateInstance(0, &how)?;
            engine.SetPreload(MF_MEDIA_ENGINE_PRELOAD_AUTOMATIC)?;
            engine.SetSource(&BSTR::from(f.display().to_string()))?;
            Ok(Film { engine, news, picture: None, drawn: false })
        }
    }

    /// Windows has no codec for it.
    pub fn failed(&self) -> bool {
        self.news.failed.load(Relaxed)
    }
    pub fn ready(&self) -> bool {
        self.news.ready.load(Relaxed)
    }
    pub fn size(&self) -> Option<(f32, f32)> {
        let (mut w, mut h) = (0, 0);
        unsafe { self.engine.GetNativeVideoSize(Some(&mut w), Some(&mut h)).ok()? };
        (w > 0 && h > 0).then_some((w as f32, h as f32))
    }

    /// The frame that belongs on the screen now.
    pub fn frame(&mut self, gpu: &Gpu) -> Option<ID2D1Bitmap1> {
        if !self.ready() {
            return None;
        }
        let (w, h) = self.size().map(|s| (s.0 as u32, s.1 as u32))?;
        // more than the screen shows is wasted
        let k = (2560.0 / w.max(h) as f32).min(1.0);
        let to = (((w as f32 * k) as u32).max(2), ((h as f32 * k) as u32).max(2));
        if self.picture.as_ref().is_none_or(|p| p.2 != to) {
            unsafe {
                let d = D3D11_TEXTURE2D_DESC { Width: to.0, Height: to.1, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32, ..Default::default() };
                let mut t = None;
                gpu.device.CreateTexture2D(&d, None, Some(&mut t)).ok()?;
                let t = t?;
                let s: IDXGISurface = t.cast().ok()?;
                let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE }, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
                let b = gpu.d2d.CreateBitmapFromDxgiSurface(&s, Some(&p)).ok()?;
                self.picture = Some((t, b, to));
                self.drawn = false;
            }
        }
        let (t, b, _) = self.picture.as_ref()?;
        unsafe {
            // S_FALSE means the frame from before still stands
            let mut at = 0i64;
            let r = (Interface::vtable(&self.engine).OnVideoStreamTick)(Interface::as_raw(&self.engine), &mut at);
            if r == S_OK && self.engine.TransferVideoFrame(t, None, &RECT { left: 0, top: 0, right: to.0 as i32, bottom: to.1 as i32 }, None).is_ok() {
                self.drawn = true;
            }
        }
        self.drawn.then(|| b.clone())
    }

    pub fn play(&self, on: bool) {
        let _ = unsafe { if on { self.engine.Play() } else { self.engine.Pause() } };
    }
    pub fn playing(&self) -> bool {
        unsafe { !self.engine.IsPaused().as_bool() && !self.engine.IsEnded().as_bool() }
    }
    pub fn time(&self) -> f64 {
        unsafe { self.engine.GetCurrentTime() }
    }
    pub fn long(&self) -> f64 {
        Some(unsafe { self.engine.GetDuration() }).filter(|d| d.is_finite()).unwrap_or(0.0)
    }
    pub fn seek(&self, t: f64) {
        let _ = unsafe { self.engine.SetCurrentTime(t.clamp(0.0, self.long().max(0.0))) };
    }
    pub fn endless(&self, on: bool) {
        let _ = unsafe { self.engine.SetLoop(on) };
    }
    pub fn mute(&self, on: bool) {
        let _ = unsafe { self.engine.SetMuted(on) };
    }
    pub fn muted(&self) -> bool {
        unsafe { self.engine.GetMuted().as_bool() }
    }
}

impl Drop for Film {
    fn drop(&mut self) {
        let _ = unsafe { self.engine.Shutdown() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays a real film and looks at its colours. `GYRE_FILM=v.mp4 cargo test -p gyre-app plays -- --ignored`
    #[test]
    #[ignore]
    fn plays_a_film() {
        let _com = crate::shell::Com::new();
        let gpu = Gpu::new().unwrap();
        let mut f = Film::open(&gpu, Path::new(&std::env::var("GYRE_FILM").unwrap())).unwrap();
        f.mute(true);
        f.play(true);
        let mut seen = 0;
        for _ in 0..300 {
            seen += f.frame(&gpu).is_some() as u32;
            std::thread::sleep(std::time::Duration::from_millis(10));
            if seen > 20 { break; }
        }
        assert!(seen > 20 && !f.failed(), "{seen} frames, {:?}", f.size());
        assert!(f.time() > 0.0 && f.long() > f.time());
        let t = f.picture.as_ref().unwrap().0.clone();
        let (px, ..) = gpu.read(&t).unwrap();
        assert!(px.chunks_exact(4).any(|p| p[0] > 40 || p[1] > 40 || p[2] > 40), "not only black");
    }
}
