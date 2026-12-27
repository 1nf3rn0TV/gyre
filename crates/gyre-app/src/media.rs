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
    /// Sound that comes from an address of its own. The picture follows it.
    sound: Option<IMFMediaEngine>,
    news: Arc<News>,
    picture: Option<(ID3D11Texture2D, ID2D1Bitmap1, (u32, u32))>,
    /// There is a frame in the picture.
    drawn: bool,
    /// The person wants it to play, whether it can right now or not.
    on: bool,
    speed: f64,
    /// One of the two waits for the other: 1 is the sound, -1 the picture.
    held: i8,
}

impl Film {
    pub fn open(gpu: &Gpu, f: &Path) -> Result<Film> {
        Film::from(gpu, &f.display().to_string(), None)
    }

    /// From a file or an address, with the sound from another one.
    pub fn from(gpu: &Gpu, at: &str, sound: Option<&str>) -> Result<Film> {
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
            let news = Arc::new(News::default());
            let factory: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let make = |at: &str, news: Arc<News>, sees: bool| -> Result<IMFMediaEngine> {
                let mut how = None;
                MFCreateAttributes(&mut how, 3)?;
                let how = how.context("no settings")?;
                let ear: IMFMediaEngineNotify = Ear(news).into();
                how.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &ear)?;
                if sees {
                    how.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &manager)?;
                    how.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
                }
                let e = factory.CreateInstance(if sees { 0 } else { MF_MEDIA_ENGINE_AUDIOONLY.0 as u32 }, &how)?;
                e.SetPreload(MF_MEDIA_ENGINE_PRELOAD_AUTOMATIC)?;
                e.SetSource(&BSTR::from(at))?;
                Ok(e)
            };
            let engine = make(at, news.clone(), true)?;
            let sound = sound.map(|s| make(s, Arc::new(News::default()), false)).transpose()?;
            Ok(Film { engine, sound, news, picture: None, drawn: false, on: false, speed: 1.0, held: 0 })
        }
    }

    /// Seconds the sound is ahead of the picture.
    #[cfg(test)]
    pub fn apart(&self) -> Option<f64> {
        self.sound.as_ref().map(|s| unsafe { s.GetCurrentTime() } - self.time())
    }

    fn both(&self) -> impl Iterator<Item = &IMFMediaEngine> {
        std::iter::once(&self.engine).chain(&self.sound)
    }

    /// Keep picture and sound together when they come from two places.
    fn follow(&mut self) {
        let Some(s) = &self.sound else { return };
        let e = &self.engine;
        unsafe {
            // 3 and up: there is enough to go on
            let ready = |x: &IMFMediaEngine| x.GetReadyState() >= 3 || x.IsEnded().as_bool();
            let go = self.on && ready(e) && ready(s);
            let off = s.GetCurrentTime() - e.GetCurrentTime();
            let calm = !e.IsSeeking().as_bool() && !s.IsSeeking().as_bool() && !e.IsEnded().as_bool() && !s.IsEnded().as_bool();
            // far apart: the one in front stands still until the other is there
            self.held = if !calm { 0 } else if self.held == 0 && off.abs() > 0.22 { off.signum() as i8 } else if off * (self.held as f64) < 0.07 { 0 } else { self.held };
            for (x, side) in [(e, -1), (s, 1)] {
                if x.IsEnded().as_bool() { continue; }
                let go = go && self.held != side;
                if go == x.IsPaused().as_bool() { let _ = if go { x.Play() } else { x.Pause() }; }
            }
            if !go || !calm { return; }
            // a picture that is a little late runs a little faster, which nobody sees
            let want = self.speed * if off.abs() < 0.03 { 1.0 } else { 1.0 + (off * 0.6).clamp(-0.12, 0.12) };
            if (e.GetPlaybackRate() - want).abs() > 0.004 { let _ = e.SetPlaybackRate(want); }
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
        self.follow();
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

    pub fn play(&mut self, on: bool) {
        self.on = on;
        if self.sound.is_some() && self.ready() { return self.follow(); }
        self.both().for_each(|e| { let _ = unsafe { if on { e.Play() } else { e.Pause() } }; });
    }
    pub fn playing(&self) -> bool {
        self.on && !self.ended()
    }
    pub fn ended(&self) -> bool {
        unsafe { self.engine.IsEnded().as_bool() }
    }
    /// It wants to go on but waits for the network.
    pub fn waits(&self) -> bool {
        self.on && self.ready() && !self.ended() && self.both().any(|e| unsafe { e.GetReadyState() } < 3)
    }
    pub fn time(&self) -> f64 {
        unsafe { self.engine.GetCurrentTime() }
    }
    /// Not on its way to another place.
    pub fn settled(&self) -> bool {
        !self.both().any(|e| unsafe { e.IsSeeking().as_bool() })
    }
    /// 0 for a live stream.
    pub fn long(&self) -> f64 {
        Some(unsafe { self.engine.GetDuration() }).filter(|d| d.is_finite() && *d < 1e7).unwrap_or(0.0)
    }
    pub fn seek(&mut self, t: f64) {
        let t = t.clamp(0.0, self.long().max(0.0));
        self.both().for_each(|e| { let _ = unsafe { e.SetCurrentTime(t) }; });
    }
    pub fn endless(&self, on: bool) {
        self.both().for_each(|e| { let _ = unsafe { e.SetLoop(on) }; });
    }
    pub fn mute(&self, on: bool) {
        self.both().for_each(|e| { let _ = unsafe { e.SetMuted(on) }; });
    }
    pub fn muted(&self) -> bool {
        unsafe { self.engine.GetMuted().as_bool() }
    }
    pub fn loud(&self, v: f64) {
        self.both().for_each(|e| { let _ = unsafe { e.SetVolume(v.clamp(0.0, 1.0)) }; });
    }
    pub fn pace(&self) -> f64 {
        self.speed
    }
    pub fn speed(&mut self, v: f64) {
        self.speed = v;
        self.both().for_each(|e| unsafe { let _ = e.SetDefaultPlaybackRate(v); let _ = e.SetPlaybackRate(v); });
    }

    /// The sound tracks inside the file, by name, and the one in use.
    pub fn tracks(&self) -> (Vec<(u32, String)>, usize) {
        let Ok(e) = self.engine.cast::<IMFMediaEngineEx>() else { return (vec![], 0) };
        let text = |i: u32, k: &windows::core::GUID| unsafe { e.GetStreamAttribute(i, k) }.ok().map(|v| v.to_string()).filter(|t| !t.is_empty() && t != "und");
        let mut all = vec![];
        let mut at = 0;
        for i in 0..unsafe { e.GetNumberOfStreams() }.unwrap_or(0).min(64) {
            let kind = unsafe { e.GetStreamAttribute(i, &MF_MT_MAJOR_TYPE) }.ok().and_then(|v| unsafe { windows::Win32::System::Com::StructuredStorage::PropVariantToGUID(&v) }.ok());
            if kind != Some(MFMediaType_Audio) { continue; }
            if unsafe { e.GetStreamSelection(i) }.is_ok_and(|s| s.as_bool()) { at = all.len(); }
            all.push((i, text(i, &MF_SD_STREAM_NAME).or(text(i, &MF_SD_LANGUAGE)).unwrap_or_else(|| format!("{}", all.len() + 1))));
        }
        (all, at)
    }
    pub fn track(&self, all: &[(u32, String)], at: usize) {
        let Ok(e) = self.engine.cast::<IMFMediaEngineEx>() else { return };
        for (i, (n, _)) in all.iter().enumerate() { let _ = unsafe { e.SetStreamSelection(*n, i == at) }; }
        let _ = unsafe { e.ApplyStreamSelections() };
    }
}

impl Drop for Film {
    fn drop(&mut self) {
        self.both().for_each(|e| { let _ = unsafe { e.Shutdown() }; });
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
        let mut f = Film::from(&gpu, &std::env::var("GYRE_FILM").unwrap(), std::env::var("GYRE_SOUND").ok().as_deref()).unwrap();
        f.mute(true);
        f.play(true);
        let mut seen = 0;
        for _ in 0..1500 {
            seen += f.frame(&gpu).is_some() as u32;
            std::thread::sleep(std::time::Duration::from_millis(10));
            if seen > 20 || f.failed() { break; }
        }
        println!("{seen} frames, {:?}, {:.1} of {:.1} s, sound {}", f.size(), f.time(), f.long(), unsafe { f.engine.HasAudio().as_bool() });
        assert!(seen > 20 && !f.failed(), "{seen} frames, {:?}", f.size());
        assert!(f.time() > 0.0 && f.long() > f.time());
        let t = f.picture.as_ref().unwrap().0.clone();
        let (px, ..) = gpu.read(&t).unwrap();
        assert!(px.chunks_exact(4).any(|p| p[0] > 40 || p[1] > 40 || p[2] > 40), "not only black");
    }
}
