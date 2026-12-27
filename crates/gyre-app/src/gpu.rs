//! Direct3D: one device for everything, one full-screen triangle, one pixel shader per skin.

use anyhow::{anyhow, Context, Result};
use gyre_skin::{Skin, MAX_VARS};
use gyre_wheel::{Wheel, MAX_SLICES};
use windows::core::{s, Interface};
use windows::Win32::Foundation::{HMODULE, RECT};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::Fxc::{D3DCompile, D3DCOMPILE_OPTIMIZATION_LEVEL1};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGIFactory2, IDXGISurface};

/// Everything a skin reads each frame. The order matches `GyreFrame` in `prelude.glsl`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Frame {
    pub view: [f32; 4],
    pub wheel: [f32; 4],
    pub mouse: [f32; 4],
    pub misc: [f32; 4],
    /// The outer ring: its middle angle, how many blades it is bent from, how many it shows, how far it is open.
    pub fan: [f32; 4],
    /// The skin's own twist and opening turn.
    pub shape: [f32; 4],
    pub slice: [[f32; 4]; MAX_SLICES],
    pub var: [[f32; 4]; MAX_VARS],
}

/// What is behind the wheel and how much of the target it fills.
#[derive(Clone, Copy, PartialEq)]
pub enum Behind {
    /// Only the wheel, for the window over the desktop.
    Desktop,
    /// The skin's own `ground`, shown up to this distance from the centre.
    Ground { reveal: f32 },
    /// A picture of a desktop, shown up to this distance from the centre.
    Picture { reveal: f32 },
    /// A small rounded square with the wheel in it. Half its side, in pixels.
    Thumb {
        half: f32,
        /// How far it has faded away, from 0 to 1.
        gone: f32,
    },
}

impl Frame {
    /// Only the ground, without a wheel. It bends this much around the pointer.
    pub fn alone(&mut self, bend: f32, at: (f32, f32)) {
        self.wheel[2] = 0.0;
        self.shape[2] = bend;
        self.mouse = [at.0, at.1, 0.0, 0.0];
    }
    pub fn new(skin: &Skin, w: &Wheel, centre: (f32, f32), size: (u32, u32), radius: f32, time: f32, behind: Behind) -> Frame {
        let mut slice = [[0.0; 4]; MAX_SLICES];
        for (o, h) in slice.iter_mut().zip(&w.heat) {
            o[0] = h.x.clamp(-0.1, 1.25);
        }
        for (o, h) in slice.iter_mut().zip(&w.fan.heat) {
            o[2] = h.x.clamp(-0.1, 1.25);
        }
        let f = &w.fan;
        let fan = if f.of.is_some() { [f.middle(w.count, w.twist), f.sides() as f32, f.count as f32, f.open.x.clamp(0.0, 1.2)] } else { [0.0, 8.0, 0.0, 0.0] };
        let misc = match behind {
            Behind::Desktop => [1.0, 0.0, 0.0, 0.0],
            Behind::Ground { reveal } => [0.0, 1.0, 0.0, reveal],
            Behind::Picture { reveal } => [1.0, 1.0, 0.0, reveal],
            Behind::Thumb { half, gone } => [0.0, 1.0, half, gone],
        };
        Frame {
            view: [centre.0, centre.1, size.0 as f32, size.1 as f32],
            wheel: [radius, time, w.open.x.max(0.02), w.count.max(1) as f32],
            mouse: [w.mouse[0].x, w.mouse[1].x, w.mouse_on.x.clamp(0.0, 1.0), w.progress.x.clamp(0.0, 1.0)],
            misc,
            fan,
            shape: [skin.shape.twist, skin.shape.open_turn, 0.0, 0.0],
            slice,
            var: skin.uniforms(),
        }
    }
}

pub struct Gpu {
    pub device: ID3D11Device,
    pub ctx: ID3D11DeviceContext,
    pub dxgi: IDXGIDevice,
    pub factory: IDXGIFactory2,
    pub d2d: ID2D1DeviceContext,
    /// Lines with round ends.
    pub round: ID2D1StrokeStyle,
    vs: ID3D11VertexShader,
    constants: ID3D11Buffer,
    sampler: ID3D11SamplerState,
    blend: ID3D11BlendState,
    raster: ID3D11RasterizerState,
}

/// Something to draw on: a window's next picture, or a picture kept in memory.
#[derive(Clone)]
pub struct Canvas {
    pub rtv: ID3D11RenderTargetView,
    pub bitmap: ID2D1Bitmap1,
    pub size: (u32, u32),
}

impl Canvas {
    pub fn on(gpu: &Gpu, texture: &ID3D11Texture2D) -> Result<Canvas> {
        unsafe {
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut desc);
            let mut rtv = None;
            gpu.device.CreateRenderTargetView(texture, None, Some(&mut rtv))?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let bitmap = gpu.d2d.CreateBitmapFromDxgiSurface(&texture.cast::<IDXGISurface>()?, Some(&props))?;
            Ok(Canvas { rtv: rtv.context("no render target")?, bitmap, size: (desc.Width, desc.Height) })
        }
    }
}

const VERTEX: &str = "float4 main(uint i : SV_VertexID) : SV_Position { return float4(float2(i & 1, i >> 1) * 4.0 - 1.0, 0.0, 1.0); }";

pub fn compile(source: &str, entry: &str, target: &str) -> Result<Vec<u8>> {
    let (entry, target) = (format!("{entry}\0"), format!("{target}\0"));
    let (mut code, mut errors) = (None, None);
    unsafe {
        let r = D3DCompile(
            source.as_ptr() as _,
            source.len(),
            s!("skin"),
            None,
            None,
            windows::core::PCSTR(entry.as_ptr()),
            windows::core::PCSTR(target.as_ptr()),
            D3DCOMPILE_OPTIMIZATION_LEVEL1,
            0,
            &mut code,
            Some(&mut errors),
        );
        let bytes = |b: &ID3DBlob| std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()).to_vec();
        match (r, code) {
            (Ok(()), Some(c)) => Ok(bytes(&c)),
            (r, _) => {
                let text = errors.as_ref().map(|e| String::from_utf8_lossy(&bytes(e)).trim_end_matches('\0').to_string());
                let first = text.and_then(|t| t.lines().find(|l| l.contains("error")).map(str::to_string));
                Err(anyhow!(first.unwrap_or_else(|| format!("{r:?}"))))
            }
        }
    }
}

impl Gpu {
    pub fn new() -> Result<Gpu> {
        unsafe {
            let (mut device, mut ctx) = (None, None);
            // tests can ask for the software renderer, which is all that build servers have
            let all = [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP];
            let soft = cfg!(test) && std::env::var_os("GYRE_WARP").is_some();
            // not every driver can decode films
            let kinds = all.into_iter().skip(soft as usize).flat_map(|d| [(d, D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT), (d, D3D11_CREATE_DEVICE_BGRA_SUPPORT)]);
            for (driver, flags) in kinds {
                let r = D3D11CreateDevice(
                    None,
                    driver,
                    HMODULE::default(),
                    flags,
                    Some(&[D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0]),
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    None,
                    Some(&mut ctx),
                );
                if r.is_ok() {
                    break;
                }
            }
            let device = device.context("this PC has no Direct3D 11")?;
            let ctx = ctx.context("no device context")?;
            let dxgi: IDXGIDevice = device.cast()?;
            let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let d2d = D2D1CreateDevice(&dxgi, None)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            d2d.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let cap = D2D1_CAP_STYLE_ROUND;
            let style = D2D1_STROKE_STYLE_PROPERTIES { startCap: cap, endCap: cap, dashCap: cap, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, ..Default::default() };
            let round = d2d.GetFactory()?.CreateStrokeStyle(&style, None)?;

            let mut vs = None;
            device.CreateVertexShader(&compile(VERTEX, "main", "vs_5_0")?, None, Some(&mut vs))?;
            let mut constants = None;
            device.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: size_of::<Frame>() as u32,
                    Usage: D3D11_USAGE_DYNAMIC,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut constants),
            )?;
            let clamp = D3D11_TEXTURE_ADDRESS_CLAMP;
            let mut sampler = None;
            device.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: clamp,
                    AddressV: clamp,
                    AddressW: clamp,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                },
                Some(&mut sampler),
            )?;
            let mut b = D3D11_BLEND_DESC::default();
            b.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            let mut blend = None;
            device.CreateBlendState(&b, Some(&mut blend))?;
            let mut raster = None;
            device.CreateRasterizerState(
                &D3D11_RASTERIZER_DESC {
                    FillMode: D3D11_FILL_SOLID,
                    CullMode: D3D11_CULL_NONE,
                    ScissorEnable: true.into(),
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                Some(&mut raster),
            )?;
            Ok(Gpu {
                device,
                ctx,
                dxgi,
                factory,
                d2d,
                round,
                vs: vs.context("vertex shader")?,
                constants: constants.context("constant buffer")?,
                sampler: sampler.context("sampler")?,
                blend: blend.context("blend")?,
                raster: raster.context("raster")?,
            })
        }
    }

    pub fn program(&self, code: &[u8]) -> Result<ID3D11PixelShader> {
        let mut ps = None;
        unsafe { self.device.CreatePixelShader(code, None, Some(&mut ps))? };
        ps.context("pixel shader")
    }

    pub fn texture(&self, w: u32, h: u32) -> Result<ID3D11Texture2D> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            ..Default::default()
        };
        let mut t = None;
        unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut t))? };
        t.context("texture")
    }

    /// A picture with all its smaller copies, so blurring it by any amount costs the same.
    pub fn picture(&self, bgra: &[u8], w: u32, h: u32) -> Result<ID3D11ShaderResourceView> {
        if bgra.len() < (w * h * 4) as usize || w == 0 || h == 0 {
            return Err(anyhow!("picture has the wrong size"));
        }
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 0,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
            ..Default::default()
        };
        unsafe {
            let (mut t, mut srv) = (None, None);
            self.device.CreateTexture2D(&desc, None, Some(&mut t))?;
            let t = t.context("texture")?;
            self.ctx.UpdateSubresource(&t, 0, None, bgra.as_ptr() as _, w * 4, 0);
            self.device.CreateShaderResourceView(&t, None, Some(&mut srv))?;
            let srv = srv.context("view")?;
            self.ctx.GenerateMips(&srv);
            Ok(srv)
        }
    }

    pub fn clear(&self, c: &Canvas, rgba: [f32; 4]) {
        unsafe { self.ctx.ClearRenderTargetView(&c.rtv, &rgba) };
    }

    /// A skin in a small square, kept as a picture.
    pub fn small(&self, skin: &Skin, ps: &ID3D11PixelShader, w: &Wheel, side: u32) -> Result<ID2D1Bitmap1> {
        let t = self.texture(side, side)?;
        let c = Canvas::on(self, &t)?;
        self.clear(&c, [0.0; 4]);
        let half = side as f32 / 2.0;
        self.draw(&c, ps, &Frame::new(skin, w, (half, half), c.size, half * 0.72, 11.0, Behind::Thumb { half, gone: 0.0 }), None, None);
        // the same memory again, this time to read from
        let props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
        Ok(unsafe { self.d2d.CreateBitmapFromDxgiSurface(&t.cast::<IDXGISurface>()?, Some(&props))? })
    }

    /// Draw a skin. `only` limits it to a part of the target.
    pub fn draw(&self, c: &Canvas, ps: &ID3D11PixelShader, f: &Frame, behind: Option<&ID3D11ShaderResourceView>, only: Option<RECT>) {
        unsafe {
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            if self.ctx.Map(&self.constants, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut m)).is_err() {
                return;
            }
            (m.pData as *mut Frame).write_unaligned(*f);
            self.ctx.Unmap(&self.constants, 0);
            let (w, h) = c.size;
            let all = RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 };
            self.ctx.OMSetRenderTargets(Some(&[Some(c.rtv.clone())]), None);
            self.ctx.OMSetBlendState(&self.blend, None, u32::MAX);
            self.ctx.RSSetState(&self.raster);
            self.ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w as f32, Height: h as f32, MaxDepth: 1.0, ..Default::default() }]));
            self.ctx.RSSetScissorRects(Some(&[only.unwrap_or(all)]));
            self.ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.ctx.IASetInputLayout(None);
            self.ctx.VSSetShader(&self.vs, None);
            self.ctx.PSSetShader(ps, None);
            self.ctx.PSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
            self.ctx.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            self.ctx.PSSetShaderResources(0, Some(&[behind.cloned()]));
            self.ctx.Draw(3, 0);
            self.ctx.OMSetRenderTargets(None, None);
            self.ctx.PSSetShaderResources(0, Some(&[None]));
        }
    }

    /// How long the graphics card needs for one million pixels of this skin, in milliseconds.
    /// It starts with a tiny picture, so a hopeless skin is caught before it can freeze the screen.
    pub fn cost(&self, skin: &Skin, ps: &ID3D11PixelShader) -> Result<f32> {
        let mut per_million = 0.0;
        let mut w = Wheel::new(8, skin.shape.twist);
        w.still = true;
        w.step(0.01, 0.0, 0.7);
        let grey = self.picture(&[90u8; 16 * 16 * 4], 16, 16)?;
        for side in [48u32, 192, 512] {
            let c = Canvas::on(self, &self.texture(side, side)?)?;
            let half = side as f32 / 2.0;
            let f = Frame::new(skin, &w, (half, half), c.size, half / 1.2, 12.0, Behind::Desktop);
            let ms = self.time(3, || self.draw(&c, ps, &f, Some(&grey), None))?;
            per_million = ms * 1.0e6 / (side * side) as f32;
            // small pictures always look slow per pixel, so be forgiving until the last one
            let limit = match side { 48 => 4000.0, 192 => 200.0, _ => f32::MAX };
            if per_million > limit {
                break;
            }
        }
        Ok(per_million)
    }

    fn time(&self, runs: usize, draw: impl Fn()) -> Result<f32> {
        unsafe {
            let query = |kind| -> Result<ID3D11Query> {
                let mut q = None;
                self.device.CreateQuery(&D3D11_QUERY_DESC { Query: kind, MiscFlags: 0 }, Some(&mut q))?;
                q.context("query")
            };
            let (span, a, b) = (query(D3D11_QUERY_TIMESTAMP_DISJOINT)?, query(D3D11_QUERY_TIMESTAMP)?, query(D3D11_QUERY_TIMESTAMP)?);
            draw();
            self.ctx.Begin(&span);
            self.ctx.End(&a);
            for _ in 0..runs {
                draw();
            }
            self.ctx.End(&b);
            self.ctx.End(&span);
            self.ctx.Flush();
            let wait = |q: &ID3D11Query, out: *mut core::ffi::c_void, n: u32| -> Result<()> {
                let t0 = std::time::Instant::now();
                let raw = Interface::as_raw(&self.ctx);
                loop {
                    // GetData returns S_FALSE while the answer is not there yet, which the safe wrapper hides
                    let hr = (Interface::vtable(&self.ctx).GetData)(raw, Interface::as_raw(q), out, n, 0);
                    if hr.0 == 0 {
                        return Ok(());
                    }
                    hr.ok()?;
                    if t0.elapsed().as_secs() > 4 {
                        return Err(anyhow!("the graphics card did not answer"));
                    }
                    std::thread::yield_now();
                }
            };
            let mut d = D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default();
            let (mut t0, mut t1) = (0u64, 0u64);
            wait(&span, &mut d as *mut _ as _, size_of_val(&d) as u32)?;
            wait(&a, &mut t0 as *mut _ as _, 8)?;
            wait(&b, &mut t1 as *mut _ as _, 8)?;
            Ok((t1.saturating_sub(t0)) as f32 / d.Frequency.max(1) as f32 * 1000.0 / runs as f32)
        }
    }

    /// Read a picture back, as RGBA rows.
    pub fn read(&self, t: &ID3D11Texture2D) -> Result<(Vec<u8>, u32, u32)> {
        unsafe {
            let mut d = D3D11_TEXTURE2D_DESC::default();
            t.GetDesc(&mut d);
            let copy = D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0, ..d };
            let mut s = None;
            self.device.CreateTexture2D(&copy, None, Some(&mut s))?;
            let s = s.context("copy")?;
            self.ctx.CopyResource(&s, t);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&s, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let mut out = Vec::with_capacity((d.Width * d.Height * 4) as usize);
            for y in 0..d.Height {
                let row = std::slice::from_raw_parts((m.pData as *const u8).add((y * m.RowPitch) as usize), (d.Width * 4) as usize);
                out.extend(row.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]));
            }
            self.ctx.Unmap(&s, 0);
            Ok((out, d.Width, d.Height))
        }
    }

    pub fn lost(&self) -> bool {
        unsafe { self.device.GetDeviceRemovedReason().is_err() }
    }
}
