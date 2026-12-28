//! A window's picture: a swap chain that DirectComposition puts on the screen, see-through parts included.

use crate::gpu::{Canvas, Gpu};
use anyhow::{Context, Result};
use windows::core::Interface;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows_numerics::Matrix3x2;

pub struct Surface {
    swap: IDXGISwapChain2,
    canvas: Option<Canvas>,
    /// Signalled when the next frame should be started. Waiting on it keeps the wheel at most one frame behind the hand.
    pub ready: HANDLE,
    pub size: (u32, u32),
    comp: IDCompositionDevice,
    _target: IDCompositionTarget,
    visual: IDCompositionVisual,
    veil: Option<IDCompositionEffectGroup>,
}

impl Surface {
    pub fn new(gpu: &Gpu, hwnd: HWND, w: u32, h: u32) -> Result<Surface> {
        let (w, h) = (w.max(1), h.max(1));
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: w,
            Height: h,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            Flags: DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32,
            ..Default::default()
        };
        unsafe {
            let swap: IDXGISwapChain2 = gpu.factory.CreateSwapChainForComposition(&gpu.dxgi, &desc, None)?.cast()?;
            swap.SetMaximumFrameLatency(1)?;
            let ready = swap.GetFrameLatencyWaitableObject();
            let comp: IDCompositionDevice = DCompositionCreateDevice(&gpu.dxgi)?;
            let target = comp.CreateTargetForHwnd(hwnd, true)?;
            let visual = comp.CreateVisual()?;
            visual.SetContent(&swap)?;
            target.SetRoot(&visual)?;
            comp.Commit()?;
            Ok(Surface { swap, canvas: None, ready, size: (w, h), comp, _target: target, visual, veil: None })
        }
    }

    pub fn resize(&mut self, gpu: &Gpu, w: u32, h: u32) -> Result<()> {
        let (w, h) = (w.max(1), h.max(1));
        if (w, h) == self.size {
            return Ok(());
        }
        self.canvas = None;
        unsafe {
            gpu.d2d.SetTarget(None);
            gpu.ctx.ClearState();
            gpu.ctx.Flush();
            self.swap.ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT)?;
        }
        self.size = (w, h);
        Ok(())
    }

    pub fn canvas(&mut self, gpu: &Gpu) -> Result<&Canvas> {
        if self.canvas.is_none() {
            let back: ID3D11Texture2D = unsafe { self.swap.GetBuffer(0)? };
            self.canvas = Some(Canvas::on(gpu, &back)?);
        }
        self.canvas.as_ref().context("canvas")
    }

    pub fn texture(&self) -> Result<ID3D11Texture2D> {
        Ok(unsafe { self.swap.GetBuffer(0)? })
    }

    /// Show the whole picture smaller, turned, lower or fainter. Takes effect with the next picture.
    pub fn pose(&mut self, scale: f32, turn: f32, down: f32, solid: f32) -> Result<()> {
        let (cx, cy) = (self.size.0 as f32 / 2.0, self.size.1 as f32 / 2.0);
        let (s, c) = (turn.sin() * scale, turn.cos() * scale);
        // around its middle
        let m = Matrix3x2 { M11: c, M12: s, M21: -s, M22: c, M31: cx - cx * c + cy * s, M32: cy - cx * s - cy * c + down };
        unsafe {
            self.visual.SetTransform2(&m)?;
            if self.veil.is_none() {
                if solid >= 1.0 { return Ok(()); }
                let g = self.comp.CreateEffectGroup()?;
                self.visual.SetEffect(&g)?;
                self.veil = Some(g);
            }
            if let Some(g) = &self.veil { g.SetOpacity2(solid.clamp(0.0, 1.0))?; }
        }
        Ok(())
    }

    /// Windows itself moves the whole picture sideways and fades it, along this curve from 0 to 1. So it stays smooth
    /// whatever this app is busy with. It begins with the next picture.
    pub fn slide(&mut self, across: (f32, f32), solid: (f32, f32), secs: f32, curve: impl Fn(f32) -> f32) -> Result<()> {
        const N: usize = 16;
        let track = |(from, to): (f32, f32)| -> Result<IDCompositionAnimation> {
            unsafe {
                let a = self.comp.CreateAnimation()?;
                let of = |u: f32| from + (to - from) * curve(u.clamp(0.0, 1.0));
                let long = secs / N as f32;
                for i in 0..N {
                    let (u, step) = (i as f32 / N as f32, 1.0 / N as f32);
                    // a cubic through both ends of this piece, with the slope that the curve has there
                    let slope = |u: f32| { let (a, b) = ((u - 0.002).max(0.0), (u + 0.002).min(1.0)); (of(b) - of(a)) / (b - a) * step };
                    let (p, q, m, n) = (of(u), of(u + step), slope(u), slope(u + step));
                    let (two, three) = (3.0 * (q - p) - 2.0 * m - n, 2.0 * (p - q) + m + n);
                    a.AddCubic((i as f32 * long) as f64, p, m / long, two / (long * long), three / (long * long * long))?;
                }
                a.End(secs as f64, of(1.0))?;
                Ok(a)
            }
        };
        let (x, o) = (track(across)?, track(solid)?);
        unsafe {
            if self.veil.is_none() {
                let g = self.comp.CreateEffectGroup()?;
                self.visual.SetEffect(&g)?;
                self.veil = Some(g);
            }
            self.visual.SetOffsetX(&x)?;
            if let Some(g) = &self.veil { g.SetOpacity(&o)?; }
        }
        Ok(())
    }

    /// Fade even a resting window, without waiting for another rendered frame.
    pub fn fade_out(&mut self, secs: f32) -> Result<()> {
        self.slide((0.0, 0.0), (1.0, 0.0), secs, |u| u * u * (3.0 - 2.0 * u))?;
        unsafe { self.comp.Commit()?; }
        Ok(())
    }

    pub fn present(&self) -> Result<()> {
        unsafe {
            self.swap.Present(1, DXGI_PRESENT(0)).ok()?;
            self.comp.Commit()?;
        }
        Ok(())
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.ready) };
    }
}
