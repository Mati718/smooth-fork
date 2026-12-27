//! Draws windows running into their icons, or back out of them. One picture for all of a screen lies under the islands.
//! While something runs, the graphics card works out for every pixel of it which part of which window is there, so the
//! edges are smooth. A thread of its own does that, in step with the screen. The rest of the time there is nothing.
use crate::{Bitmap, Gfx, Layer};
use smooth_shapes::drain::{Funnel, BACK};
use smooth_shapes::rect;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::{CloseHandle, FreeLibrary, HANDLE};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, WaitForSingleObject, THREAD_PRIORITY_ABOVE_NORMAL};
use windows::Win32::System::WinRT::Composition::ICompositorInterop;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// What `Pose` says, the other way round: from a point on the screen to the point of the window that is there.
const SHADER: &str = r"
cbuffer C : register(b0) {
    float4 win;         // left, top, width, height
    float2 icon;        // left, width
    float2 size;        // of the screen
    float way, shift, last, formed;
    float up, radius, alpha, spare;
};
Texture2D picture : register(t0);
SamplerState soft : register(s0);
struct V { float4 p : SV_Position; float2 at : AT; };

V vs(uint i : SV_VertexID) {
    float x = i & 1 ? max(win.x + win.z, icon.x + icon.y) + 2 : min(win.x, icon.x) - 2;
    float d = i & 2 ? min(shift + win.w, last) + 2 : shift - 2;
    V v;
    v.at = float2(x, up ? win.y + win.w - d : win.y + d);
    v.p = float4(v.at / size * float2(2, -2) + float2(-1, 1), 0, 1);
    return v;
}
// From the edge, where this is 0, in pixels of the screen, however steep it is.
float pixels(float v) {
    return v / max(length(float2(ddx(v), ddy(v))), 0.0001);
}
float4 ps(V v) : SV_Target {
    float d = up ? win.y + win.w - v.at.y : v.at.y - win.y;
    float k = smoothstep(0, 1, d / way) * formed;
    float left = lerp(win.x, icon.x, k), width = lerp(win.z, icon.y, k);
    float2 at = float2((v.at.x - left) / width * win.z, up ? win.w - (d - shift) : d - shift);
    // Beyond the straight part of each side; the edge itself is a radius further out.
    float2 q = abs(at - win.zw / 2) - (win.zw / 2 - radius);
    float corner = pixels(length(max(q, 0)) - radius);
    float side = max(pixels(q.x - radius), q.y - radius);
    float inside = saturate(0.5 - (q.x > 0 && q.y > 0 ? corner : side)) * saturate(last + 0.5 - d) * alpha;
    return float4(picture.Sample(soft, at / win.zw).rgb, 1) * inside;
}
";

#[repr(C)]
#[derive(Clone, Copy)]
struct Numbers {
    window: [f32; 4],
    icon: [f32; 2],
    size: [f32; 2],
    way: f32,
    shift: f32,
    last: f32,
    formed: f32,
    up: f32,
    radius: f32,
    alpha: f32,
    spare: f32,
}

/// Pixels in rows from the top, blue first.
pub struct Picture {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
}
struct Item {
    id: u64,
    funnel: Funnel,
    back: bool,
    radius: f32,
    /// Not yet with the graphics card.
    fresh: Option<Picture>,
    view: Option<ID3D11ShaderResourceView>,
    /// It begins when it is first shown.
    since: Option<Instant>,
    fade: Option<(Instant, Duration)>,
}
#[derive(Default)]
struct Scene {
    /// From the bottom up.
    items: Vec<Item>,
    next: u64,
    over: bool,
    broken: bool,
}
#[derive(Default)]
struct Link {
    scene: Mutex<Scene>,
    news: Condvar,
}
impl Link {
    fn scene(&self) -> MutexGuard<'_, Scene> {
        self.scene.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// How long the memory for the picture is kept when nothing runs.
const KEEP: Duration = Duration::from_millis(700);
const FLAGS: DXGI_SWAP_CHAIN_FLAG = DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT;
/// The picture while it is not needed.
const NOTHING: (u32, u32) = (8, 8);

/// What a stage needs of the graphics card. Made on any thread, as it takes a moment.
pub struct Tools {
    dev: ID3D11Device,
    dc: ID3D11DeviceContext,
    chain: IDXGISwapChain2,
    ready: HANDLE,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    numbers: ID3D11Buffer,
    soft: ID3D11SamplerState,
    blend: ID3D11BlendState,
    raster: ID3D11RasterizerState,
    size: (u32, u32),
}
// None of these belongs to a thread, and the device is told that several use it.
unsafe impl Send for Tools {}
impl Drop for Tools {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.ready) };
    }
}

fn compile(entry: PCSTR, target: PCSTR) -> Result<Vec<u8>> {
    type Blob = *mut Option<ID3DBlob>;
    type Compile = unsafe extern "system" fn(*const c_void, usize, PCSTR, *const c_void, *const c_void, PCSTR, PCSTR, u32, u32, Blob, Blob) -> HRESULT;
    const BEST: u32 = 1 << 15;
    unsafe {
        // Needed for a moment only, so it is not loaded with the program.
        let lib = LoadLibraryExW(w!("d3dcompiler_47.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        let none = std::ptr::null();
        let mut code: Option<ID3DBlob> = None;
        let made = GetProcAddress(lib, s!("D3DCompile")).ok_or_else(Error::from_thread).and_then(|f| {
            let f: Compile = std::mem::transmute(f);
            f(SHADER.as_ptr() as _, SHADER.len(), PCSTR::null(), none, none, entry, target, BEST, 0, &mut code, std::ptr::null_mut()).ok()
        });
        // What it gave belongs to the library, so it goes first.
        let made = made.and_then(|_| code.take().ok_or(Error::empty())).map(|b| std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()).to_vec());
        let _ = FreeLibrary(lib);
        made
    }
}

impl Tools {
    /// `size`: of the screen. The device has to be ready for use by several threads.
    pub fn new(dev: &ID3D11Device, size: (u32, u32)) -> Result<Tools> {
        unsafe {
            let (mut vs, mut ps, mut numbers, mut soft, mut blend, mut raster) = (None, None, None, None, None, None);
            dev.CreateVertexShader(&compile(s!("vs"), s!("vs_4_0"))?, None, Some(&mut vs))?;
            dev.CreatePixelShader(&compile(s!("ps"), s!("ps_4_0"))?, None, Some(&mut ps))?;
            let d = D3D11_BUFFER_DESC { ByteWidth: size_of::<Numbers>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            dev.CreateBuffer(&d, None, Some(&mut numbers))?;
            // In the neck of the funnel a window is a hundred times narrower, but as high as before.
            let edge = D3D11_TEXTURE_ADDRESS_CLAMP;
            let d = D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_ANISOTROPIC, AddressU: edge, AddressV: edge, AddressW: edge, MaxAnisotropy: 16, MaxLOD: f32::MAX, ..Default::default() };
            dev.CreateSamplerState(&d, Some(&mut soft))?;
            let mut d = D3D11_BLEND_DESC::default();
            d.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            dev.CreateBlendState(&d, Some(&mut blend))?;
            dev.CreateRasterizerState(&D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, DepthClipEnable: true.into(), ..Default::default() }, Some(&mut raster))?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: NOTHING.0,
                Height: NOTHING.1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: FLAGS.0 as u32,
                ..Default::default()
            };
            let maker: IDXGIFactory2 = dev.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
            let chain: IDXGISwapChain2 = maker.CreateSwapChainForComposition(dev, &desc, None)?.cast()?;
            chain.SetMaximumFrameLatency(1)?;
            let all = (vs, ps, numbers, soft, blend, raster);
            let (Some(vs), Some(ps), Some(numbers), Some(soft), Some(blend), Some(raster)) = all else { return Err(Error::empty()) };
            let ready = chain.GetFrameLatencyWaitableObject();
            Ok(Tools { dc: dev.GetImmediateContext()?, dev: dev.clone(), chain, ready, vs, ps, numbers, soft, blend, raster, size })
        }
    }
    fn target(&self) -> Result<ID3D11RenderTargetView> {
        unsafe {
            let mut v = None;
            self.dev.CreateRenderTargetView(&self.chain.GetBuffer::<ID3D11Texture2D>(0)?, None, Some(&mut v))?;
            v.ok_or(Error::empty())
        }
    }
    fn resize(&self, (w, h): (u32, u32)) -> Result<()> {
        unsafe {
            self.dc.ClearState();
            self.chain.ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, FLAGS)
        }
    }
    /// With smaller copies of it, for where it gets narrow.
    fn upload(&self, p: &Picture) -> Result<ID3D11ShaderResourceView> {
        unsafe {
            let d = D3D11_TEXTURE2D_DESC {
                Width: p.w,
                Height: p.h,
                MipLevels: 0,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
                MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
                ..Default::default()
            };
            let (mut t, mut v) = (None, None);
            self.dev.CreateTexture2D(&d, None, Some(&mut t))?;
            let t = t.ok_or(Error::empty())?;
            self.dc.UpdateSubresource(&t, 0, None, p.bgra.as_ptr() as *const c_void, p.w * 4, 0);
            self.dev.CreateShaderResourceView(&t, None, Some(&mut v))?;
            let v = v.ok_or(Error::empty())?;
            self.dc.GenerateMips(&v);
            Ok(v)
        }
    }
    fn draw(&self, target: &ID3D11RenderTargetView, all: &[(Numbers, ID3D11ShaderResourceView)]) -> Result<()> {
        unsafe {
            let (dc, (w, h)) = (&self.dc, self.size);
            dc.ClearRenderTargetView(target, &[0.0; 4]);
            dc.OMSetRenderTargets(Some(&[Some(target.clone())]), None);
            dc.OMSetBlendState(&self.blend, None, u32::MAX);
            dc.RSSetState(&self.raster);
            dc.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w as f32, Height: h as f32, MaxDepth: 1.0, ..Default::default() }]));
            dc.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            dc.VSSetShader(&self.vs, None);
            dc.PSSetShader(&self.ps, None);
            dc.VSSetConstantBuffers(0, Some(&[Some(self.numbers.clone())]));
            dc.PSSetConstantBuffers(0, Some(&[Some(self.numbers.clone())]));
            dc.PSSetSamplers(0, Some(&[Some(self.soft.clone())]));
            for (n, view) in all {
                dc.UpdateSubresource(&self.numbers, 0, None, n as *const _ as _, 0, 0);
                dc.PSSetShaderResources(0, Some(&[Some(view.clone())]));
                dc.Draw(4, 0);
            }
            dc.PSSetShaderResources(0, Some(&[None]));
            self.chain.Present(1, DXGI_PRESENT(0)).ok()
        }
    }
    /// Until the stage is gone, or something about the graphics card has changed.
    fn play(&self, link: &Link) -> Result<()> {
        let mut target = None;
        loop {
            let mut s = link.scene();
            while s.items.is_empty() && !s.over {
                if target.is_none() {
                    s = link.news.wait(s).unwrap_or_else(|e| e.into_inner());
                    continue;
                }
                let (now, late) = link.news.wait_timeout(s, KEEP).unwrap_or_else(|e| e.into_inner());
                s = now;
                if late.timed_out() && s.items.is_empty() {
                    target = None;
                    self.resize(NOTHING)?;
                    // The driver would keep what it has used, some 10 MB for each window.
                    unsafe {
                        self.dc.Flush();
                        self.dev.cast::<IDXGIDevice3>()?.Trim();
                    }
                }
            }
            if s.over {
                return Ok(());
            }
            drop(s);
            let t = match target.take() {
                Some(t) => t,
                None => {
                    self.resize(self.size)?;
                    self.target()?
                }
            };
            // Until nothing is left, and that has been shown as well.
            loop {
                unsafe { WaitForSingleObject(self.ready, 100) };
                let fresh: Vec<_> = link.scene().items.iter_mut().filter_map(|i| Some((i.id, i.fresh.take()?))).collect();
                for (id, p) in fresh {
                    let v = self.upload(&p)?;
                    link.scene().items.iter_mut().filter(|i| i.id == id).for_each(|i| i.view = Some(v.clone()));
                }
                let now = Instant::now();
                let all: Vec<_> = link.scene().items.iter_mut().filter_map(|i| Some((i.view.clone()?, i.numbers(now, self.size)))).map(|(v, n)| (n, v)).collect();
                self.draw(&t, &all)?;
                if all.is_empty() && link.scene().items.is_empty() {
                    break;
                }
            }
            target = Some(t);
        }
    }
}
impl Item {
    fn numbers(&mut self, now: Instant, size: (u32, u32)) -> Numbers {
        let ms = (now - *self.since.get_or_insert(now)).as_secs_f32() * 1000.0;
        let p = self.funnel.pose(if self.back { self.funnel.back(ms) } else { ms });
        let alpha = self.fade.map_or(1.0, |(since, time)| 1.0 - (now.saturating_duration_since(since).as_secs_f32() / time.as_secs_f32()).min(1.0));
        Numbers {
            window: [p.window.x, p.window.y, p.window.w, p.window.h],
            icon: [p.icon.x, p.icon.w],
            size: [size.0 as f32, size.1 as f32],
            way: p.way,
            shift: p.shift,
            last: p.last,
            formed: p.formed,
            up: p.up as u8 as f32,
            radius: self.radius,
            alpha,
            spare: 0.0,
        }
    }
}

/// Where the windows of one screen run.
pub struct Stage {
    host: ContainerVisual,
    visual: SpriteVisual,
    link: Arc<Link>,
    thread: Option<JoinHandle<()>>,
}
impl Stage {
    pub fn new(gfx: &Rc<Gfx>, host: &ContainerVisual, tools: Tools) -> Result<Stage> {
        let c = &gfx.compositor;
        let surface = unsafe { c.cast::<ICompositorInterop>()?.CreateCompositionSurfaceForSwapChain(&tools.chain)? };
        let brush = c.CreateSurfaceBrushWithSurface(&surface)?;
        brush.SetStretch(CompositionStretch::None)?;
        brush.SetHorizontalAlignmentRatio(0.0)?;
        brush.SetVerticalAlignmentRatio(0.0)?;
        let visual = c.CreateSpriteVisual()?;
        visual.SetBrush(&brush)?;
        visual.SetSize(Vector2 { X: tools.size.0 as f32, Y: tools.size.1 as f32 })?;
        visual.SetIsVisible(false)?;
        host.Children()?.InsertAtTop(&visual)?;
        let link = Arc::new(Link::default());
        let theirs = link.clone();
        let run = move || {
            let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) };
            let end = tools.play(&theirs);
            let mut s = theirs.scene();
            s.broken = end.is_err();
            s.items.clear();
        };
        let thread = std::thread::Builder::new().name("drain".into()).stack_size(512 * 1024).spawn(run).map_err(|_| Error::empty())?;
        Ok(Stage { host: host.clone(), visual, link, thread: Some(thread) })
    }
    /// Can it still be used, and there?
    pub fn is_on(&self, host: &ContainerVisual) -> bool {
        self.host == *host && !self.link.scene().broken
    }
    /// Let a window run. The funnel and `radius`, of its corners, are in pixels of the screen. `under`: behind this one,
    /// or above all. `back`: out of the icon instead of into it. It then stays until it is dropped.
    pub fn run(&self, funnel: &Funnel, p: Picture, radius: f32, under: Option<&Drain>, back: bool) -> Result<Drain> {
        let mut s = self.link.scene();
        if s.broken {
            return Err(Error::empty());
        }
        self.visual.SetIsVisible(true)?;
        s.next += 1;
        let id = s.next;
        let at = under.and_then(|u| s.items.iter().position(|i| i.id == u.id)).unwrap_or(s.items.len());
        s.items.insert(at, Item { id, funnel: *funnel, back, radius, fresh: Some(p), view: None, since: None, fade: None });
        drop(s);
        self.link.news.notify_one();
        let ms = if back { BACK } else { funnel.time() };
        // Its first picture takes a moment.
        Ok(Drain { id, link: self.link.clone(), until: Instant::now() + Duration::from_secs_f32(ms / 1000.0) + Duration::from_millis(30) })
    }
    /// Nothing runs, and what was there has had time to go.
    pub fn rest(&self) {
        if self.link.scene().items.is_empty() {
            let _ = self.visual.SetIsVisible(false);
        }
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        {
            let mut s = self.link.scene();
            s.over = true;
            s.items.clear();
        }
        self.link.news.notify_one();
        // It has at most one more picture to show. The program must not end in the middle of that.
        let _ = self.thread.take().map(JoinHandle::join);
        let _ = self.host.Children().and_then(|c| c.Remove(&self.visual));
    }
}

/// A window that runs. It is gone when this is dropped.
pub struct Drain {
    id: u64,
    link: Arc<Link>,
    pub until: Instant,
}
impl Drain {
    fn with(&self, f: impl FnOnce(&mut Item)) {
        if let Some(i) = self.link.scene().items.iter_mut().find(|i| i.id == self.id) {
            f(i);
        }
    }
    pub fn is_on(&self, stage: &Stage) -> bool {
        Arc::ptr_eq(&self.link, &stage.link)
    }
    /// Another picture of the same size, while it runs.
    pub fn repaint(&self, p: Picture) {
        self.with(|i| i.fresh = Some(p));
    }
    pub fn fade(&self, time: Duration) {
        self.with(|i| i.fade = Some((Instant::now(), time)));
    }
    /// Above all the others.
    pub fn raise(&self) {
        let mut s = self.link.scene();
        if let Some(at) = s.items.iter().position(|i| i.id == self.id) {
            let i = s.items.remove(at);
            s.items.push(i);
        }
    }
}
impl Drop for Drain {
    fn drop(&mut self) {
        self.link.scene().items.retain(|i| i.id != self.id);
    }
}

/// A piece of the screen as it was. What happens under it stays unseen.
pub struct Still {
    host: ContainerVisual,
    visual: SpriteVisual,
    _picture: Layer,
}
impl Still {
    pub fn new(gfx: &Rc<Gfx>, host: &ContainerVisual, b: &Bitmap, x: f32, y: f32) -> Result<Still> {
        let (w, h) = (b.w as f32, b.h as f32);
        let picture = gfx.layer()?;
        picture.paint(w, h, 1.0, |p| p.image(b, rect(0.0, 0.0, w, h), 0.0, 1.0))?;
        let visual = gfx.compositor.CreateSpriteVisual()?;
        visual.SetBrush(picture.brush())?;
        visual.SetSize(Vector2 { X: w, Y: h })?;
        visual.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;
        host.Children()?.InsertAtTop(&visual)?;
        Ok(Still { host: host.clone(), visual, _picture: picture })
    }
}
impl Drop for Still {
    fn drop(&mut self) {
        let _ = self.host.Children().and_then(|c| c.Remove(&self.visual));
    }
}
