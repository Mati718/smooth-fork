//! Windows that run into their icon when they are minimised.
//!
//! Windows asks where to, and waits for the answer. That moment is the only one: the picture of the window is taken
//! from the graphics card and set in motion, and the real one is told to fold up behind it, where nobody sees it.
//! Whenever anything about it is in doubt, the window simply flies to its icon.
//!
//! On the way back there is no picture to take yet. So what lies where the window will be is kept in place, the real one
//! opens behind it, is asked for a picture, and that comes out of the icon. In the end it gives way to the real one.
//!
//! "Show desktop" minimises all of them at once. Windows begins with the active one, wherever it lies, and then every
//! program goes at its own pace: a window can be asked about before those that lie on it, and come back before them. Of
//! more than ten, some are never asked about.
use crate::win::Landing;
use smooth_compose::{Bitmap, Drain, Gfx, Picture, Stage, Still, Tools};
use smooth_core::drain::{mend, on_it, seen, Fate, Funnel};
use smooth_core::rect;
use smooth_platform::image::Pixels;
use smooth_platform::screen::Eye;
use smooth_platform::util::{self, Monitor};
use smooth_platform::wins::{self, Stand};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};
use windows::UI::Composition::ContainerVisual;

/// How long to wait before a screen that could not be looked at is tried again.
const AGAIN: Duration = Duration::from_secs(5);
/// A window that is gone keeps its place in the pile for so long: often it is known to be gone before Windows asks.
const JUST: Duration = Duration::from_millis(400);
/// A window that has just come back has nothing to show for a moment, some a little longer.
const BLANK: Duration = Duration::from_millis(35);
const PATIENCE: Duration = Duration::from_millis(120);
/// Programs fill their windows bit by bit, so more pictures follow while the first is on its way: so many, so far apart.
const MORE: (usize, Duration) = (1, Duration::from_millis(110));
/// A program that has not given a picture of its window by then is busy.
const BUSY: Duration = Duration::from_millis(400);
const FADE: Duration = Duration::from_millis(90);
/// With many windows to fold up, Windows takes so much longer to get going, in milliseconds.
const CROWD: f32 = 80.0;
/// Windows that go no further apart than this go together.
const TOGETHER: Duration = Duration::from_millis(100);

/// One screen with a bar on it.
pub struct Place {
    pub m: Monitor,
    /// Under the islands.
    pub host: ContainerVisual,
    /// Under that.
    pub floor: ContainerVisual,
    /// The windows all of this is in, from the bottom up.
    pub ours: [isize; 2],
}
impl Place {
    /// With nothing open, the window all of this is drawn in is no larger than the bar. The picture needs the whole screen, and at once.
    fn open(&self) {
        crate::win::place(self.ours[0], self.m.x, self.m.y, self.m.w, self.m.h);
    }
}
/// A window that stays on top would lie over its own picture.
fn above(ours: [isize; 2]) {
    ours.into_iter().for_each(crate::win::raise);
}
/// Next to nothing, around a point on this screen: there the real window folds up.
fn tuck((x, y): (f32, f32), m: &Monitor) -> Landing {
    let (x, y) = ((x as i32 + m.x) as i16, (y as i32 + m.y) as i16);
    [x - 2, y - 2, x + 2, y + 2]
}
/// A window on its way back.
struct Rise {
    h: isize,
    all: [i32; 4],
    funnel: Funnel,
    radius: f32,
    /// It stays on top of the others, so we have to stay above it: these windows do.
    top: Option<[isize; 2]>,
    /// The screen it is on.
    id: isize,
    /// Gone as soon as the picture lies over all of the real one.
    floor: Option<Still>,
    rx: Receiver<Pixels>,
    since: Instant,
    drain: Option<Drain>,
}

struct Known {
    h: isize,
    stand: Stand,
    /// Since when it is minimised.
    gone: Option<Instant>,
    /// With which others it went.
    round: Option<u32>,
    /// Where the real one goes, if a picture runs down in its place.
    hides: Option<Landing>,
}
/// What a screen has to be prepared with.
type Ready = (Eye, Tools);
struct State {
    gfx: Rc<Gfx>,
    places: Vec<Place>,
    up: bool,
    eyes: HashMap<isize, Eye>,
    opening: HashMap<isize, (Receiver<Option<Ready>>, Instant)>,
    stages: HashMap<isize, Stage>,
    /// The open windows and where they are, front to back.
    pile: Vec<Known>,
    /// Counts the times that windows went together, and when the last one of them did.
    round: u32,
    last: Option<Instant>,
    /// All windows go, not only those we know of.
    all: bool,
    /// The screens that have been looked at in this round. By the next window the first is on its way already.
    looked: Vec<isize>,
    running: Vec<(isize, Drain)>,
    /// How the windows lay when some of them went the last time, front to back.
    order: Vec<isize>,
    known: Vec<isize>,
    /// Those that come back together, and when the last trace of them is gone.
    rises: Vec<Rise>,
    /// Those that come back with them, but behind them, without a picture.
    unseen: Vec<isize>,
    faded: Option<Instant>,
}
thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static DESKTOP: Cell<Option<Instant>> = const { Cell::new(None) };
}
/// Our own button asks Windows to show the desktop.
pub fn all() {
    DESKTOP.set(Some(Instant::now()));
}

/// Be ready for these windows, on these screens. Without any, everything is given back.
pub fn keep(gfx: &Rc<Gfx>, places: Vec<Place>, up: bool, known: &[isize]) {
    STATE.with(|s| {
        let Ok(mut s) = s.try_borrow_mut() else { return };
        if places.is_empty() {
            // What is on its way still arrives.
            if let Some(s) = s.as_mut().filter(|s| !s.rises.is_empty() || s.running.iter().any(|(_, d)| d.until > Instant::now())) {
                (s.places, s.pile) = (vec![], vec![]);
            } else {
                *s = None;
            }
            return;
        }
        let s = s.get_or_insert_with(|| State {
            gfx: gfx.clone(),
            places: vec![],
            up,
            eyes: HashMap::new(),
            opening: HashMap::new(),
            stages: HashMap::new(),
            pile: vec![],
            round: 0,
            last: None,
            all: false,
            looked: vec![],
            running: vec![],
            order: vec![],
            known: vec![],
            rises: vec![],
            unseen: vec![],
            faded: None,
        });
        s.up = up;
        let now = Instant::now();
        s.eyes.retain(|id, _| places.iter().any(|p| p.m.id == *id));
        s.stages.retain(|id, stage| places.iter().any(|p| p.m.id == *id && stage.is_on(&p.host)));
        for (id, host) in places.iter().map(|p| (p.m.id, &p.host)) {
            if s.eyes.contains_key(&id) && s.stages.contains_key(&id) {
                continue;
            }
            match s.opening.get(&id) {
                Some((rx, since)) => match rx.try_recv() {
                    Ok(Some((eye, tools))) => {
                        s.eyes.insert(id, eye);
                        if let (false, Ok(stage)) = (s.stages.contains_key(&id), Stage::new(gfx, host, tools)) {
                            s.stages.insert(id, stage);
                        }
                        s.opening.remove(&id);
                    }
                    _ if now - *since > AGAIN => drop(s.opening.remove(&id)),
                    _ => {}
                },
                None => {
                    let (tx, rx) = channel();
                    // It takes a while, and the bar must not wait for it.
                    util::thread("eye", move || drop(tx.send(Eye::open(id).and_then(|e| Tools::new(e.device(), e.size()).map(|t| (e, t))).ok())));
                    s.opening.insert(id, (rx, now));
                }
            }
        }
        s.places = places;
        s.known = known.to_vec();
        s.note();
        // While some are going, the pile stays as it was before.
        if s.pile.iter().all(|k| k.gone.is_none()) {
            s.pile = wins::pile(known).into_iter().map(|(h, stand)| Known { h, stand, gone: None, round: None, hides: None }).collect();
        }
    });
}
/// The program ends. Left to the end of the thread, all of this would go after what it needs for that is gone, and the
/// program would crash.
pub fn end() {
    STATE.with(|s| drop(s.try_borrow_mut().ok().and_then(|mut s| s.take())));
}
/// Take away what has arrived and go on with what has not. Returns in how many milliseconds to come again.
pub fn step() -> Option<u64> {
    STATE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut()?.step()))
}
/// A window is on its way back. Returns where the real one comes from, if a picture comes out of the icon in its place.
pub fn rise(h: isize, icon: Landing) -> Option<Landing> {
    STATE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut()?.rise(h, icon)))
}
/// A window is on its way out. Returns where the real one goes meanwhile, and how many milliseconds it takes to run
/// into its icon, if it does.
pub fn start(h: isize, icon: Landing) -> Option<(Landing, u64)> {
    STATE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut()?.start(h, icon)))
}

impl State {
    /// See which windows of the pile have gone or come back. Those that went a while ago are forgotten.
    fn note(&mut self) {
        let now = Instant::now();
        for k in &mut self.pile {
            if wins::minimized(k.h) {
                k.gone = k.gone.or(Some(now));
            } else {
                (k.gone, k.round, k.hides) = (None, None, None);
            }
        }
        self.pile.retain(|k| k.gone.is_none_or(|t| now - t < JUST));
    }
    fn step(&mut self) -> Option<u64> {
        let now = Instant::now();
        self.running.retain(|(_, d)| d.until > now);
        if self.faded.is_some_and(|t| t <= now) {
            self.rises.clear();
            self.faded = None;
        }
        let known = &self.known;
        let mut mates: Vec<isize> = self.rises.iter().map(|r| r.h).chain(self.unseen.iter().copied()).collect();
        if mates.len() > 1 {
            // Those that went together come back together, also the ones that do without a picture.
            mates.extend(&self.order);
        }
        let stages = &self.stages;
        // Windows puts a window in front only some time after it has asked.
        self.rises.iter().filter_map(|r| r.top).for_each(above);
        // One picture at a time, or we would be too late for that.
        let (mut busy, mut more) = (false, false);
        self.rises.retain_mut(|r| {
            if busy {
                return true;
            }
            if let Some(d) = &r.drain {
                if let Some(p) = r.rx.try_iter().last() {
                    busy = true;
                    d.repaint(Picture { w: p.w, h: p.h, bgra: p.bgra });
                }
                return true;
            }
            let picture = match r.rx.try_recv() {
                Ok(p) => p,
                Err(std::sync::mpsc::TryRecvError::Empty) => return now - r.since < BUSY,
                _ => return false,
            };
            // It can also come back behind others. Then a picture above all of them would be wrong.
            let over = wins::pile(known).into_iter().take_while(|(h, _)| *h != r.h);
            if over.into_iter().any(|(h, s)| !mates.contains(&h) && seen(r.all, &[s.seen()]) < 0.995) {
                return false;
            }
            busy = true;
            let picture = Picture { w: picture.w, h: picture.h, bgra: picture.bgra };
            r.drain = stages.get(&r.id).and_then(|s| s.run(&r.funnel, picture, r.radius, None, true).ok());
            more |= r.drain.is_some();
            r.drain.is_some()
        });
        if more && self.rises.len() > 1 {
            // By now it is known which of them lies on which.
            for (h, _) in wins::pile(known).iter().rev() {
                self.rises.iter().filter(|r| r.h == *h).filter_map(|r| r.drain.as_ref()).for_each(Drain::raise);
            }
        }
        if self.rises.is_empty() {
            self.faded = None;
        } else if self.faded.is_none() && self.rises.iter().all(|r| r.drain.as_ref().is_some_and(|d| d.until <= now)) {
            // Only when all are there: the picture of one could lie over another that is real already.
            if let [r] = &mut self.rises[..] {
                r.floor = None;
                r.drain.iter().for_each(|d| d.fade(FADE));
                self.faded = Some(now + FADE + Duration::from_millis(20));
            } else {
                // Fading, they would shine through one another.
                self.rises.clear();
            }
        }
        if self.running.is_empty() && self.rises.is_empty() {
            self.stages.values().for_each(Stage::rest);
        }
        let waits = (!self.rises.is_empty()).then(|| now + Duration::from_millis(if busy { 1 } else { 6 }));
        let ends = self.running.iter().map(|(_, d)| d).chain(self.rises.iter().filter_map(|r| r.drain.as_ref())).map(|d| d.until).filter(|t| *t > now);
        ends.chain(waits).chain(self.faded).min().map(|t| (t - now).as_millis() as u64 + 1)
    }
    fn rise(&mut self, h: isize, icon: Landing) -> Option<Landing> {
        let fresh = self.last.is_none_or(|t| t.elapsed() > TOGETHER);
        // What is still on its way would be in the picture of the screen.
        if !self.running.is_empty() || self.faded.is_some() || fresh && !self.rises.is_empty() || self.rises.iter().any(|r| r.h == h) {
            return None;
        }
        if fresh {
            self.round += 1;
            self.looked.clear();
            self.unseen.clear();
        }
        self.last = Some(Instant::now());
        let stand = wins::stand(h)?;
        let all = stand.seen();
        let (n, f, [x, y, x2, y2]) = self.way(all, icon)?;
        let p = &self.places[n];
        let (mx, my, id) = (p.m.x, p.m.y, p.m.id);
        let hides = tuck(f.hide(), &p.m);
        // Of those that are there already, the ones that lay on it when they went. One we know nothing about does.
        let at = |h: isize| self.order.iter().position(|o| *o == h);
        let covers: Vec<[i32; 4]> = self.rises.iter().filter(|r| at(r.h).zip(at(h)).is_none_or(|(r, h)| r < h)).map(|r| r.all).collect();
        if seen(all, &covers) < 0.05 {
            // It comes back behind others, where nobody sees it.
            self.unseen.push(h);
            return Some(hides);
        }
        // The shadow of the real one must not show either, and a maximised one opens from beyond its edges.
        let maximized = wins::maximized(h);
        let edge = if maximized { p.m.w.max(p.m.h) } else { (40.0 * p.m.scale) as i32 };
        let (l, t, r, b) = ((x - edge).max(0), (y - edge).max(0), (x2 + edge).min(p.m.w), (y2 + edge).min(p.m.h));
        let now = !self.looked.contains(&id);
        let Ok(ground) = self.eyes.get_mut(&id)?.grab(l as u32, t as u32, (r - l) as u32, (b - t) as u32, now) else {
            self.eyes.remove(&id);
            return None;
        };
        if now {
            self.looked.push(id);
        }
        let floor = Still::new(&self.gfx, &p.floor, &Bitmap::new(ground.w, ground.h, ground.bgra), l as f32, t as f32).ok()?;
        p.open();

        let (tx, rx) = channel();
        let part = [x + mx, y + my, x2 + mx, y2 + my];
        util::thread("rise", move || {
            let since = Instant::now();
            let first = loop {
                std::thread::sleep(BLANK);
                match wins::picture(h, part) {
                    Some((p, drawn)) if drawn || since.elapsed() > PATIENCE => break p,
                    None if since.elapsed() > BUSY => return,
                    _ => {}
                }
            };
            if tx.send(first).is_err() {
                return;
            }
            for _ in 0..MORE.0 {
                std::thread::sleep(MORE.1);
                if wins::picture(h, part).is_some_and(|(p, drawn)| drawn && tx.send(p).is_err()) {
                    return;
                }
            }
        });
        let radius = if maximized { 0.0 } else { 8.0 * p.m.scale };
        let top = stand.top.then_some(p.ours);
        self.rises.push(Rise { h, all, funnel: f, radius, top, id, floor: Some(floor), rx, since: Instant::now(), drain: None });
        Some(hides)
    }
    /// The screen a window is on, its way into the icon, and what of it is on that screen (left, top, right, bottom).
    fn way(&self, all: [i32; 4], icon: Landing) -> Option<(usize, Funnel, [i32; 4])> {
        let [l, t, r, b] = all;
        let n = self.places.iter().position(|p| (p.m.x..p.m.x + p.m.w).contains(&((l + r) / 2)) && (p.m.y..p.m.y + p.m.h).contains(&((t + b) / 2)))?;
        let p = &self.places[n];
        let (l, t, r, b) = (l - p.m.x, t - p.m.y, r - p.m.x, b - p.m.y);
        let (x, y, x2, y2) = (l.max(0), t.max(0), r.min(p.m.w), b.min(p.m.h));
        // A little over the edge is no matter, but half a window would look odd.
        if (x2 - x) as i64 * (y2 - y) as i64 * 10 < (r - l) as i64 * (b - t) as i64 * 9 {
            return None;
        }
        let [il, it, ir, ib] = icon.map(|v| v as f32);
        let icon = rect(il - p.m.x as f32, it - p.m.y as f32, ir - il, ib - it);
        let f = Funnel::new(rect(x as f32, y as f32, (x2 - x) as f32, (y2 - y) as f32), icon, self.up)?;
        Some((n, f, [x, y, x2, y2]))
    }
    fn start(&mut self, h: isize, icon: Landing) -> Option<(Landing, u64)> {
        self.note();
        // Not while others come back. If it is one of those, its picture goes at once.
        self.rises.retain(|r| r.h != h);
        if !self.rises.is_empty() {
            return None;
        }
        self.faded = None;
        if self.last.replace(Instant::now()).is_none_or(|t| t.elapsed() > TOGETHER) {
            self.round += 1;
            self.looked.clear();
            // The others may have moved without a word.
            for k in self.pile.iter_mut().filter(|k| k.gone.is_none()) {
                k.stand = wins::stand(k.h).unwrap_or(k.stand);
            }
            self.order = self.pile.iter().map(|k| k.h).collect();
            self.all = false;
        }
        self.all |= crate::win::shows_desktop() || DESKTOP.get().is_some_and(|t| t.elapsed() < BUSY);
        let n = self.pile.iter().position(|k| k.h == h && k.round.is_none())?;
        self.pile[n].round = Some(self.round);
        let way = self.run(n, icon);
        // It takes a moment, and the next one waits for it.
        self.last = Some(Instant::now());
        let (to, time) = way?;
        self.pile[n].hides = Some(to);
        Some((to, time))
    }
    fn run(&mut self, n: usize, icon: Landing) -> Option<(Landing, u64)> {
        let stand = self.pile[n].stand;
        let (all, maximized) = stand.before(self.pile[n].h)?;
        let (at, f, [x, y, x2, y2]) = self.way(all, icon)?;
        let f = if self.all { f.later(CROWD) } else { f };
        let (p, w, h) = (&self.places[at], x2 - x, y2 - y);
        // What lies over it. Our picture is above all windows, so those must be running down as well. If all
        // of them go, the others are only slower. Otherwise ("minimise all others") what we do not know of stays.
        let front = self.pile[..n].iter().map(|k| {
            let fate = match k.round {
                Some(r) if r != self.round => Fate::Past,
                Some(_) if k.hides.is_some() => Fate::Goes,
                None if self.all => Fate::Goes,
                None if k.gone.is_some() => Fate::Past,
                _ => Fate::Stays,
            };
            (k.stand.seen(), fate)
        });
        let front: Vec<_> = front.collect();
        let over = on_it(all, &front)?;
        let covers: Vec<[i32; 4]> = over.iter().map(|i| front[*i].0).collect();
        if seen(all, &covers) < 0.05 {
            // Nobody sees it, so it goes unseen as well: behind the one that hides most of it, and to the same place.
            let i = over.into_iter().min_by(|a, b| seen(all, &[front[*a].0]).total_cmp(&seen(all, &[front[*b].0])))?;
            let to = match self.pile[i].hides {
                Some(to) => to,
                None => tuck(self.way(front[i].0, icon)?.1.hide(), &p.m),
            };
            return Some((to, f.time() as u64));
        }
        let now = !self.looked.contains(&p.m.id);
        let mut picture = match self.eyes.get_mut(&p.m.id)?.grab(x as u32, y as u32, w as u32, h as u32, now) {
            Ok(p) => p,
            Err(_) => {
                // The screen has changed under it, or somebody else has taken it. It is opened anew.
                self.eyes.remove(&p.m.id);
                return None;
            }
        };
        if now {
            self.looked.push(p.m.id);
        }
        let covers: Vec<[i32; 4]> = covers.iter().map(|c| [c[0] - p.m.x - x, c[1] - p.m.y - y, c[2] - p.m.x - x, c[3] - p.m.y - y]).collect();
        mend(&mut picture.bgra, w as usize, &covers);
        let picture = Picture { w: picture.w, h: picture.h, bgra: picture.bgra };
        let stage = self.stages.get(&p.m.id)?;
        // Behind the last of those that lay in front of it.
        let under = self.pile[..n].iter().rev().find_map(|k| self.running.iter().find(|(h, d)| *h == k.h && d.is_on(stage)));
        let d = stage.run(&f, picture, if maximized { 0.0 } else { 8.0 * p.m.scale }, under.map(|u| &u.1), false).ok()?;
        self.running.push((self.pile[n].h, d));
        p.open();
        if stand.top {
            above(p.ours);
        }
        Some((tuck(f.hide(), &p.m), f.time() as u64))
    }
}
