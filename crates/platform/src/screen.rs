//! The picture of one screen, as the graphics card has it. It stays there until somebody asks for a part of it.
//!
//! A window that is being minimised can be copied only this way: an ordinary copy of the screen waits until it is gone.
use crate::image::Pixels;
use windows::core::*;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

pub struct Eye {
    pub monitor: isize,
    dev: ID3D11Device,
    dc: ID3D11DeviceContext,
    dup: IDXGIOutputDuplication,
    /// The screen when it last changed: without news, Windows gives nothing.
    last: ID3D11Texture2D,
    size: (u32, u32),
    seen: bool,
}
// Made on one thread and used on another, never on two at once. None of these belongs to a thread.
unsafe impl Send for Eye {}

const ONE: DXGI_SAMPLE_DESC = DXGI_SAMPLE_DESC { Count: 1, Quality: 0 };

impl Eye {
    /// Takes a moment. Fails for turned screens, and when Windows or a driver does not allow it.
    pub fn open(monitor: isize) -> Result<Eye> {
        unsafe {
            let all: IDXGIFactory1 = CreateDXGIFactory1()?;
            for i in 0.. {
                let card = all.EnumAdapters1(i)?;
                for k in 0.. {
                    let Ok(out) = card.EnumOutputs(k) else { break };
                    let d = out.GetDesc()?;
                    if d.Monitor.0 as isize != monitor {
                        continue;
                    }
                    if !matches!(d.Rotation, DXGI_MODE_ROTATION_IDENTITY | DXGI_MODE_ROTATION_UNSPECIFIED) {
                        return Err(Error::empty());
                    }
                    let (mut dev, mut dc) = (None, None);
                    D3D11CreateDevice(
                        &card.cast::<IDXGIAdapter>()?,
                        D3D_DRIVER_TYPE_UNKNOWN,
                        HMODULE::default(),
                        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                        None,
                        D3D11_SDK_VERSION,
                        Some(&mut dev),
                        None,
                        Some(&mut dc),
                    )?;
                    let (Some(dev), Some(dc)) = (dev, dc) else { return Err(Error::empty()) };
                    // Others draw with it while we look.
                    let _ = dc.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
                    let dup = out.cast::<IDXGIOutput1>()?.DuplicateOutput(&dev)?;
                    let mode = dup.GetDesc().ModeDesc;
                    if mode.Format != DXGI_FORMAT_B8G8R8A8_UNORM {
                        return Err(Error::empty());
                    }
                    let last = texture(&dev, (mode.Width, mode.Height), false)?;
                    let mut eye = Eye { monitor, dev, dc, dup, last, size: (mode.Width, mode.Height), seen: false };
                    eye.look(100)?;
                    return Ok(eye);
                }
            }
            Err(Error::empty())
        }
    }
    /// The graphics card this screen hangs on, for use by several threads.
    pub fn device(&self) -> &ID3D11Device {
        &self.dev
    }
    pub fn size(&self) -> (u32, u32) {
        self.size
    }
    /// Take over what has changed since the last time.
    fn look(&mut self, wait: u32) -> Result<()> {
        unsafe {
            let (mut info, mut got) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
            match self.dup.AcquireNextFrame(wait, &mut info, &mut got) {
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(()),
                r => r?,
            }
            // Without a time only the pointer has moved.
            let done = match got {
                Some(r) if info.LastPresentTime != 0 || !self.seen => r.cast::<ID3D11Texture2D>().map(|t| {
                    self.dc.CopyResource(&self.last, &t);
                    self.seen = true;
                }),
                _ => Ok(()),
            };
            self.dup.ReleaseFrame()?;
            done
        }
    }
    /// A part of the screen, in pixels from its upper left corner: as it is now, or as it was the last time. After an
    /// error it has to be opened again.
    pub fn grab(&mut self, x: u32, y: u32, w: u32, h: u32, now: bool) -> Result<Pixels> {
        if w == 0 || h == 0 || x + w > self.size.0 || y + h > self.size.1 {
            return Err(Error::empty());
        }
        if now {
            self.look(0)?;
        }
        if !self.seen {
            return Err(Error::empty());
        }
        unsafe {
            let part = texture(&self.dev, (w, h), true)?;
            self.dc.CopySubresourceRegion(&part, 0, 0, 0, 0, &self.last, 0, Some(&D3D11_BOX { left: x, top: y, front: 0, right: x + w, bottom: y + h, back: 1 }));
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.dc.Map(&part, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let mut bgra = Vec::with_capacity((w * h * 4) as usize);
            for row in 0..h as usize {
                bgra.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add(row * m.RowPitch as usize), w as usize * 4));
            }
            self.dc.Unmap(&part, 0);
            bgra.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
            Ok(Pixels { w, h, bgra })
        }
    }
}

/// `read`: for the processor to read from.
fn texture(dev: &ID3D11Device, (w, h): (u32, u32), read: bool) -> Result<ID3D11Texture2D> {
    let mut d = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: ONE, Usage: D3D11_USAGE_DEFAULT, ..Default::default() };
    if read {
        (d.Usage, d.CPUAccessFlags) = (D3D11_USAGE_STAGING, D3D11_CPU_ACCESS_READ.0 as u32);
    }
    let mut t = None;
    unsafe { dev.CreateTexture2D(&d, None, Some(&mut t))? };
    t.ok_or(Error::empty())
}
