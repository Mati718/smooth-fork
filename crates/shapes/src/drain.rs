//! A window that runs into its icon like water down a drain: where each part of it is, and when.
#[cfg(test)]
use crate::rect;
use crate::Rect;

/// How long all of it takes, in milliseconds. A large window takes a little longer, see `late`.
const TIME: f32 = 520.0;
/// The funnel forms between these two. It must not hurry: behind it Windows folds up the real window.
const FORM: (f32, f32) = (50.0, 240.0);
/// From here on everything runs down it. By then there is nothing left behind that could show.
const FALL: f32 = 190.0;

/// How long a window takes to come back out, in milliseconds.
pub const BACK: f32 = 360.0;

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Funnel {
    window: Rect,
    icon: Rect,
    /// The icon is above the window, with the bar at the top.
    up: bool,
    /// From the far edge of the window to the icon.
    way: f32,
    /// How much later all of it begins: Windows needs more time to get a large window going.
    late: f32,
}

/// Where windows go on a screen without a bar (left, top, right, bottom): over the edge the bar is at elsewhere.
pub fn edge([l, t, r, b]: [i32; 4], top: bool) -> [i32; 4] {
    let (x, y) = ((l + r) / 2, if top { t } else { b - 6 });
    [x - 20, y, x + 20, y + 6]
}

/// The funnel at one moment. A line of the window `d` from its far edge is at `d + shift`, but no further than `last`.
/// There the window has narrowed towards the icon by `smooth(line / way) * formed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub window: Rect,
    pub icon: Rect,
    pub up: bool,
    pub way: f32,
    pub shift: f32,
    pub last: f32,
    pub formed: f32,
}

impl Funnel {
    /// `None` when there is no way to run: the icon has to lie beyond the far edge of the window.
    pub fn new(window: Rect, icon: Rect, up: bool) -> Option<Funnel> {
        let way = if up { window.bottom() - icon.y - icon.h * 0.4 } else { icon.y + icon.h * 0.6 - window.y };
        (window.w >= 80.0 && window.h >= 60.0 && way >= window.h * 0.5).then_some(Funnel { window, icon, up, way, late: 30.0 + 40.0 * (window.w * window.h / 3.0e6).min(1.0) })
    }
    /// The same, but all of it begins so many milliseconds later.
    pub fn later(self, ms: f32) -> Funnel {
        Funnel { late: self.late + ms, ..self }
    }
    /// How long it takes, in milliseconds.
    pub fn time(&self) -> f32 {
        TIME + self.late
    }
    /// The way back out of the icon is the same, only quicker: how far it is on the way in, so long after it began.
    pub fn back(&self, ms: f32) -> f32 {
        self.time() - (ms / BACK).clamp(0.0, 1.0) * (TIME - FORM.0)
    }
    fn formed(&self, ms: f32) -> f32 {
        smooth((ms - self.late - FORM.0) / (FORM.1 - FORM.0))
    }
    /// The point on its far edge where the real window can fold up unseen.
    pub fn hide(&self) -> (f32, f32) {
        (self.window.cx(), if self.up { self.window.bottom() - 3.0 } else { self.window.y + 3.0 })
    }
    /// Where all of it is after so many milliseconds.
    pub fn pose(&self, ms: f32) -> Pose {
        let formed = self.formed(ms);
        let fall = ((ms - self.late - FALL) / (TIME - FALL)).clamp(0.0, 1.0).powf(1.7);
        // A window can reach past its icon. That part is drawn back while the funnel forms.
        let last = self.way + (self.window.h - self.way).max(0.0) * (1.0 - formed);
        Pose { window: self.window, icon: self.icon, up: self.up, way: self.way, shift: fall * self.way, last, formed }
    }
}

/// What the graphics card does with a pose, the other way round.
#[cfg(test)]
impl Funnel {
    /// How far a line has come that began `d` from the far edge.
    fn line(&self, d: f32, ms: f32) -> f32 {
        let p = self.pose(ms);
        (d + p.shift).min(p.last)
    }
    /// The left edge and the width of the funnel at a distance from the far edge.
    fn width(&self, d: f32, ms: f32) -> (f32, f32) {
        let k = smooth(d / self.way) * self.pose(ms).formed;
        (self.window.x + (self.icon.x - self.window.x) * k, self.window.w + (self.icon.w - self.window.w) * k)
    }
    /// Where the part between two heights of the window is after so many milliseconds.
    fn strip(&self, from: f32, to: f32, ms: f32) -> Rect {
        let (a, b) = if self.up { (self.window.h - to, self.window.h - from) } else { (from, to) };
        let (a, b) = (self.line(a, ms), self.line(b, ms));
        let (x, w) = self.width((a + b) / 2.0, ms);
        rect(x, if self.up { self.window.bottom() - b } else { self.window.y + a }, w, b - a)
    }
}

/// How much of an area can be seen when these lie over it, from 0 to 1. Each is left, top, right, bottom.
pub fn seen(area: [i32; 4], over: &[[i32; 4]]) -> f32 {
    let cut = |lo: usize| {
        let mut v: Vec<i32> = over.iter().flat_map(|o| [o[lo], o[lo + 2]]).chain([area[lo], area[lo + 2]]).map(|v| v.clamp(area[lo], area[lo + 2])).collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    let (xs, ys) = (cut(0), cut(1));
    let mut open = 0i64;
    for y in ys.windows(2) {
        for x in xs.windows(2) {
            if !over.iter().any(|o| o[0] <= x[0] && o[2] >= x[1] && o[1] <= y[0] && o[3] >= y[1]) {
                open += (x[1] - x[0]) as i64 * (y[1] - y[0]) as i64;
            }
        }
    }
    let all = (area[2] - area[0]) as i64 * (area[3] - area[1]) as i64;
    if all <= 0 {
        0.0
    } else {
        open as f32 / all as f32
    }
}

/// What becomes of a window that lies in front of one that is about to run down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fate {
    /// It was gone before, and is not in the picture.
    Past,
    /// It runs down as well, or is about to.
    Goes,
    /// It stays, or flies to its icon behind our pictures.
    Stays,
}
/// Which of the windows in front lie on this one and have to be painted over in its picture. `None` when one of them
/// does not run down: a picture is above all windows, so it would lie over that one.
pub fn on_it(area: [i32; 4], front: &[([i32; 4], Fate)]) -> Option<Vec<usize>> {
    let lie = front.iter().enumerate().filter(|(_, (a, fate))| *fate != Fate::Past && seen(area, &[*a]) <= 0.995);
    lie.map(|(i, (_, fate))| (*fate == Fate::Goes).then_some(i)).collect()
}

/// In the picture of a window, paint over what belongs to those that lay on top of it. What was under them nobody
/// knows, so each row gets the colour of the rest of it. `over` counts from the corner of the picture.
pub fn mend(bgra: &mut [u8], w: usize, over: &[[i32; 4]]) {
    let h = bgra.len() / 4 / w.max(1);
    let clamp = |v: i32, to: usize| v.clamp(0, to as i32) as usize;
    let over: Vec<[usize; 4]> = over.iter().map(|o| [clamp(o[0], w), clamp(o[1], h), clamp(o[2], w), clamp(o[3], h)]).filter(|o| o[0] < o[2] && o[1] < o[3]).collect();
    let (Some(top), Some(bottom)) = (over.iter().map(|o| o[1]).min(), over.iter().map(|o| o[3]).max()) else { return };
    let on = |y: usize| over.iter().filter(move |o| (o[1]..o[3]).contains(&y));
    let colour = |y: usize| {
        let (mut sum, mut n) = ([0u32; 3], 0);
        for x in (0..w).step_by(4).filter(|x| !on(y).any(|o| (o[0]..o[2]).contains(x))) {
            let i = (y * w + x) * 4;
            (0..3).for_each(|c| sum[c] += bgra[i + c] as u32);
            n += 1;
        }
        // A sliver at the edge is mostly frame.
        (n * 4 >= w as u32 / 12 && n > 0).then(|| sum.map(|s| (s / n) as u8))
    };
    let (from, to) = (top.saturating_sub(1), (bottom + 1).min(h));
    let mut rows: Vec<Option<[u8; 3]>> = (from..to).map(colour).collect();
    // A row that is covered from end to end looks like the last one that is not.
    for i in 1..rows.len() {
        rows[i] = rows[i].or(rows[i - 1]);
    }
    for i in (1..rows.len()).rev() {
        rows[i - 1] = rows[i - 1].or(rows[i]);
    }
    for y in top..bottom {
        let [b, g, r] = rows[y - from].unwrap_or([128; 3]);
        for o in on(y) {
            bgra[(y * w + o[0]) * 4..(y * w + o[2]) * 4].as_chunks_mut().0.fill([b, g, r, 255]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_can_be_seen_of_a_window() {
        let a = [0, 0, 100, 100];
        assert_eq!(seen(a, &[]), 1.0);
        assert_eq!(seen(a, &[[-10, -10, 200, 200]]), 0.0);
        assert_eq!(seen(a, &[[50, 50, 200, 200]]), 0.75);
        assert_eq!(seen(a, &[[0, 0, 60, 100], [40, 0, 100, 100]]), 0.0, "two together");
        assert_eq!(seen(a, &[[0, 0, 60, 100], [40, 0, 80, 100]]), 0.2, "what both cover counts once");
        assert_eq!(seen(a, &[[300, 0, 400, 100]]), 1.0);
        assert_eq!(seen([5, 5, 5, 5], &[]), 0.0);
    }
    #[test]
    fn a_window_runs_down_only_if_those_on_it_do() {
        let (a, on, off) = ([0, 0, 100, 100], [50, 50, 200, 200], [100, 0, 200, 100]);
        assert_eq!(on_it(a, &[]), Some(vec![]));
        assert_eq!(on_it(a, &[(off, Fate::Goes), (on, Fate::Goes), (a, Fate::Goes)]), Some(vec![1, 2]));
        assert_eq!(on_it(a, &[(on, Fate::Goes), (on, Fate::Stays)]), None);
        assert_eq!(on_it(a, &[(off, Fate::Stays), (on, Fate::Past)]), Some(vec![]), "neither is in the way");
    }
    #[test]
    fn a_picture_loses_what_lay_on_the_window() {
        let (w, h) = (40, 6);
        let mut p: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map(move |x| if x >= 20 && y >= 2 || y == 4 { [9, 9, 9, 255] } else { [y as u8 * 10, 50, 60, 255] })).collect();
        mend(&mut p, w, &[[20, 2, 99, 99], [-5, 4, 60, 5]]);
        for y in 0..h {
            for x in 0..w {
                let of = if y == 4 { 3 } else { y };
                assert_eq!(p[(y * w + x) * 4..][..4], [of as u8 * 10, 50, 60, 255], "{x}, {y}");
            }
        }
        let was = p.clone();
        mend(&mut p, w, &[[50, 0, 60, 6]]);
        assert_eq!(p, was, "one beside it changes nothing");
        mend(&mut p, w, &[[-1, -1, 99, 99]]);
    }
    fn all() -> Vec<Funnel> {
        let mut v = vec![];
        for w in [rect(0.0, 58.0, 2560.0, 1382.0), rect(700.0, 260.0, 1100.0, 760.0), rect(40.0, 100.0, 400.0, 300.0)] {
            for x in [10.0, 1250.0, 2500.0] {
                v.push(Funnel::new(w, rect(x, 1392.0, 38.0, 34.0), false).unwrap());
                v.push(Funnel::new(rect(w.x, 1440.0 - w.bottom(), w.w, w.h), rect(x, 14.0, 38.0, 34.0), true).unwrap());
            }
        }
        v
    }
    #[test]
    fn it_begins_as_the_window_and_ends_in_the_icon() {
        for f in all() {
            assert_eq!(f.strip(0.0, f.window.h, 0.0), f.window);
            for k in 0..10 {
                let (a, b) = (f.window.h * k as f32 / 10.0, f.window.h * (k + 1) as f32 / 10.0);
                let r = f.strip(a, b, f.time());
                assert!(r.h < 0.01 && (r.x - f.icon.x).abs() < 0.5 && (r.w - f.icon.w).abs() < 0.5, "{r:?}");
                assert!(r.y >= f.icon.y - 1.0 && r.y <= f.icon.bottom() + 1.0, "{r:?}");
            }
        }
    }
    #[test]
    fn it_can_wait_a_little() {
        for f in all() {
            let g = f.later(80.0);
            assert_eq!(g.time(), f.time() + 80.0);
            assert_eq!(g.strip(0.0, f.window.h, 80.0), f.window, "until then nothing moves");
            assert_eq!(g.strip(10.0, 20.0, 380.0), f.strip(10.0, 20.0, 300.0));
        }
    }
    #[test]
    fn it_comes_back_the_way_it_went() {
        for f in all() {
            assert!(f.strip(0.0, f.window.h, f.back(0.0)).h < 0.01, "it begins in the icon");
            assert_eq!(f.strip(0.0, f.window.h, f.back(BACK)), f.window);
            assert!((0..36).all(|k| f.back(k as f32 * 10.0) > f.back(k as f32 * 10.0 + 10.0)));
        }
    }
    #[test]
    fn strips_stay_together() {
        for f in all() {
            for ms in (0..=f.time() as i32).step_by(20) {
                let mut last: Option<Rect> = None;
                for k in 0..50 {
                    let r = f.strip(f.window.h * k as f32 / 50.0, f.window.h * (k + 1) as f32 / 50.0, ms as f32);
                    assert!(r.h >= 0.0 && last.is_none_or(|l| (l.bottom() - r.y).abs() < 0.1), "at {ms}: {last:?} {r:?}");
                    last = Some(r);
                }
            }
        }
    }
    /// Measured: how large the real window still is, so long after Windows was answered.
    const REAL: [(f32, f32); 7] = [(0.0, 1.0), (35.0, 0.96), (75.0, 0.86), (113.0, 0.62), (150.0, 0.32), (185.0, 0.11), (195.0, 0.03)];
    #[test]
    fn the_real_window_never_shows_behind_it() {
        for f in all() {
            for (ms, k) in REAL.map(|(ms, k)| (ms + f.late, k)) {
                let (cx, h) = (f.window.cx(), f.window.h * k);
                for n in 1..=20 {
                    let d = h * n as f32 / 20.0;
                    let (x, w) = f.width(d, ms);
                    assert!(x <= cx - f.window.w * k / 2.0 + 0.5 && x + w >= cx + f.window.w * k / 2.0 - 0.5, "{:?} at {ms}, {d} down", f.window);
                }
                assert!(f.line(0.0, ms) < 3.0, "its far edge stays until then");
            }
        }
    }
    #[test]
    fn a_window_can_leave_over_the_edge() {
        let (l, t, r, b) = (-1920, 182, 0, 1262);
        assert_eq!((edge([l, t, r, b], true), edge([l, t, r, b], false)), ([-980, 182, -940, 188], [-980, 1256, -940, 1262]));
        for top in [true, false] {
            let [x, y, x2, y2] = edge([0, 0, 1920, 1080], top).map(|v| v as f32);
            for w in [rect(0.0, 0.0, 1920.0, 1080.0), rect(500.0, 300.0, 900.0, 600.0)] {
                assert!(Funnel::new(w, rect(x, y, x2 - x, y2 - y), top).is_some());
            }
        }
    }
    #[test]
    fn an_icon_beside_the_window_is_no_drain() {
        assert_eq!(Funnel::new(rect(0.0, 900.0, 800.0, 500.0), rect(100.0, 920.0, 38.0, 34.0), false), None);
        assert_eq!(Funnel::new(rect(0.0, 0.0, 60.0, 500.0), rect(100.0, 1392.0, 38.0, 34.0), false), None);
    }
}
