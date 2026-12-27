//! Draws a window running into its icon. The picture is cut into strips, and the compositor moves each of them.
use crate::glass::{fade, span};
use crate::{Bitmap, Gfx, Layer};
use smooth_shapes::drain::{Funnel, BACK};
use smooth_shapes::rect;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// How often each strip is told where to be. In between it goes straight.
const KEYS: usize = 26;

pub struct Drain {
    host: ContainerVisual,
    visual: ContainerVisual,
    picture: Layer,
    radius: f32,
    pub until: Instant,
}
impl Drain {
    /// `radius`: of the corners of the window. All in pixels of `host`. `under`: behind this one, or above all.
    /// `back`: out of the icon instead of into it. It then stays until it is dropped.
    pub fn new(gfx: &Rc<Gfx>, host: &ContainerVisual, f: &Funnel, b: &Bitmap, radius: f32, under: Option<&Drain>, back: bool) -> Result<Drain> {
        let c = &gfx.compositor;
        let (w, h) = (b.w as f32, b.h as f32);
        let picture = gfx.layer()?;
        picture.paint(w, h, 1.0, |p| p.image(b, rect(0.0, 0.0, w, h), radius, 1.0))?;
        let surface = picture.brush().Surface()?;
        let visual = c.CreateContainerVisual()?;
        let (all, line) = (visual.Children()?, c.CreateLinearEasingFunction()?);
        let n = ((h / 5.0) as usize).clamp(24, 200);
        let step = h / n as f32;
        let ms = if back { BACK } else { f.time() };
        let time = span(Duration::from_secs_f32(ms / 1000.0));
        for i in 0..n {
            let (from, to) = (i as f32 * step, (i + 1) as f32 * step);
            let brush = c.CreateSurfaceBrushWithSurface(&surface)?;
            brush.SetStretch(CompositionStretch::None)?;
            brush.SetHorizontalAlignmentRatio(0.0)?;
            brush.SetVerticalAlignmentRatio(0.0)?;
            brush.SetOffset(Vector2 { X: 0.0, Y: -from })?;
            let v = c.CreateSpriteVisual()?;
            v.SetBrush(&brush)?;
            // A little over the next one, or gaps would shine through.
            v.SetSize(Vector2 { X: w, Y: step + 1.0 })?;
            let (place, size) = (c.CreateVector3KeyFrameAnimation()?, c.CreateVector3KeyFrameAnimation()?);
            for k in 0..=KEYS {
                let at = k as f32 / KEYS as f32;
                let r = f.strip(from, to, if back { f.back(at * ms) } else { at * ms });
                place.InsertKeyFrameWithEasingFunction(at, Vector3 { X: r.x, Y: r.y, Z: 0.0 }, &line)?;
                size.InsertKeyFrameWithEasingFunction(at, Vector3 { X: r.w / w, Y: r.h / step, Z: 1.0 }, &line)?;
            }
            place.SetDuration(time)?;
            size.SetDuration(time)?;
            v.StartAnimation(h!("Offset"), &place)?;
            v.StartAnimation(h!("Scale"), &size)?;
            all.InsertAtTop(&v)?;
        }
        match under {
            Some(d) => host.Children()?.InsertBelow(&visual, &d.visual)?,
            None => host.Children()?.InsertAtTop(&visual)?,
        }
        Ok(Drain { host: host.clone(), visual, picture, radius, until: Instant::now() + Duration::from_secs_f32(ms / 1000.0 + 0.02) })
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
impl Drain {
    pub fn is_on(&self, host: &ContainerVisual) -> bool {
        self.host == *host
    }
    /// Another picture of the same size, while it runs.
    pub fn repaint(&self, b: &Bitmap) {
        let (w, h) = (b.w as f32, b.h as f32);
        let _ = self.picture.paint(w, h, 1.0, |p| p.image(b, rect(0.0, 0.0, w, h), self.radius, 1.0));
    }
    pub fn fade(&self, time: Duration) {
        let _ = fade(&self.visual, Some(1.0), 0.0, time, Duration::ZERO);
    }
}
impl Drop for Drain {
    fn drop(&mut self) {
        let _ = self.host.Children().and_then(|c| c.Remove(&self.visual));
    }
}
