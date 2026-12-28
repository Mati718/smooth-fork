//! What the pill and the clock open: the music, and the day with its timer, things kept and calendar.
use super::bar::{greeting, music_color, volume_slider};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::date::{clock, countdown, minutes};
use smooth_core::i18n::{capital, long_date, tr, weekday_short};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};
use smooth_platform::media::{Button, Cmd, Player};

const W: f32 = 456.0;
const PAD: f32 = 18.0;
const LIST: f32 = 186.0;

fn tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    [(st.cfg.stash_in_home(), Tab::Stash), (h.todo, Tab::Todo), (h.memos, Tab::Memos), (h.notifications, Tab::Notes)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
/// The tab on show; the chosen one may have been switched off.
pub fn tab(st: &State) -> Option<Tab> {
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied())
}
/// Where the tab on show is among the others.
pub fn place(st: &State) -> usize {
    let on = tab(st);
    tabs(st).iter().position(|t| Some(*t) == on).unwrap_or(0)
}
fn weeks(st: &State) -> usize {
    if !st.month {
        return 1;
    }
    let first = smooth_core::date::Date::new(st.day.y, st.day.m, 1);
    let start = first.week_start(st.cfg.general.week_starts_monday);
    ((first.days() - start.days()) as usize + first.month_len() as usize).div_ceil(7)
}
fn agenda_height(st: &State) -> f32 {
    let n = st.agenda(st.day).len();
    if n == 0 {
        40.0
    } else {
        n.min(4) as f32 * 40.0
    }
}

fn height(st: &State, lists: bool) -> f32 {
    let h = &st.cfg.home;
    let mut y = PAD + 50.0 + 12.0;
    if h.timer {
        y += 52.0 + 10.0;
    }
    if lists {
        y += 36.0 + 10.0 + LIST + 10.0;
    }
    if h.calendar {
        y += 34.0 + 22.0 + weeks(st) as f32 * 40.0 + 8.0 + agenda_height(st) + 8.0 + 40.0 + PAD - 4.0;
    }
    y
}
/// The lists make room for the whole month on a screen too low for both.
fn lists(st: &State, ctx: Ctx) -> Option<Tab> {
    tab(st).filter(|_| !(st.cfg.home.calendar && st.month) || height(st, true) <= ctx.h - 24.0)
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    (W, height(st, lists(st, ctx).is_some()).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let h = &st.cfg.home;
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(50.0);
    a.cut_top(12.0);
    // The sign ends where the cards do, not the room around it.
    head.w += 8.0;
    let set = head.cut_right(36.0);
    ui.icon_button(set.center(34.0, 34.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.p.fill(b, 15.0, c.accent.alpha(0.18));
        ui.p.icon(g::DOWNLOAD, b, 14.0, c.accent);
        ui.spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 15.0, Act::Open(What::Update));
        head.cut_right(8.0);
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 30.0, 600) + 6.0;
    ui.right(&time, head.cut_right(w), 30.0, 600, c.text);
    head.cut_right(10.0);
    ui.text(&greeting(st), rect(head.x, head.y + 2.0, head.w, 26.0), 19.0, 600, c.text);
    ui.text(&capital(&long_date(st.today())), rect(head.x, head.y + 28.0, head.w, 18.0), 12.5, 400, c.dim);

    if h.timer {
        timer(ui, a.cut_top(52.0));
        a.cut_top(10.0);
    }
    if let Some(on) = lists(st, ui.ctx) {
        let items: Vec<_> = tabs(st)
            .into_iter()
            .map(|t| {
                let (name, n) = match t {
                    Tab::Stash => (tr("Stash"), 0),
                    Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count()),
                    Tab::Memos => (tr("Quick notes"), 0),
                    Tab::Notes => (tr("Notifications"), st.unread()),
                };
                (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
            })
            .collect();
        ui.segments(a.cut_top(36.0), &items);
        a.cut_top(10.0);
        let mut list = a.cut_top(LIST);
        ui.out.fold = Some((list.y - 5.0, list.bottom() + 5.0));
        a.cut_top(10.0);
        if on == Tab::Todo {
            ui.field(list.cut_bottom(36.0), Field::Todo, tr("Add a to-do"), Some(g::ADD), 13.0);
            list.cut_bottom(6.0);
        }
        if on == Tab::Memos {
            let (hint, glyph) = if st.memos.open.is_some() { (tr("Change the note"), g::EDIT) } else { (tr("Write a note"), g::ADD) };
            ui.field(list.cut_bottom(36.0), Field::Memo, hint, Some(glyph), 13.0);
            list.cut_bottom(6.0);
        }
        let rows = rows(st, on);
        if rows == 0 {
            match on {
                Tab::Stash => ui.empty(list, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you")),
                Tab::Todo => ui.empty(list, g::TODO, tr("All done"), tr("Write down what you must not forget")),
                Tab::Memos => ui.empty(list, g::NOTE, tr("No notes yet"), tr("They stay here until you delete them")),
                Tab::Notes if st.notes_denied => {
                    ui.empty(rect(list.x, list.y, list.w, list.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
                    let b = rect(list.cx() - 80.0, list.bottom() - 44.0, 160.0, 32.0);
                    ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
                }
                Tab::Notes => ui.empty(list, g::BELL, tr("No notifications"), tr("Enjoy the quiet")),
            }
        } else {
            let total = match on {
                Tab::Todo => rows as f32 * ROW,
                Tab::Memos => st.memos.list.iter().map(|m| memo_height(ui, &m.text, list.w)).sum(),
                Tab::Stash => rows as f32 * STASH + 34.0,
                Tab::Notes => rows as f32 * NOTE + 34.0,
            };
            ui.out.body = Some((list, total));
        }
    }
    if h.calendar {
        calendar(ui, a);
    }
}

const EDGE: f32 = 14.0;
const CARD: f32 = 140.0;
/// One of several players.
const SOURCE: f32 = 48.0;
/// The players to choose from. One alone is the card already.
fn sources(st: &State) -> &[Player] {
    if st.players.len() > 1 {
        &st.players[..st.players.len().min(5)]
    } else {
        &[]
    }
}
fn several_play(st: &State) -> bool {
    sources(st).iter().filter(|p| p.playing).count() > 1
}
/// The line above them is there for the button that stops them all.
fn heading(st: &State) -> f32 {
    if several_play(st) {
        36.0
    } else {
        0.0
    }
}
fn source(ui: &mut Ui, mut r: Rect, p: &Player) {
    let (st, c) = (ui.st, ui.c);
    r.h -= 4.0;
    ui.p.fill(r, 14.0, if p.current { c.accent.alpha(0.22) } else { c.card });
    let id = st.player_app(p);
    let app = st.app_name(&id);
    let title = if p.title.is_empty() { &app } else { &p.title };
    let s = ui.spot(r, &format!("{app}: {title}"), 14.0, Act::Media(Cmd::Follow(p.key)));
    s.role = Role::Radio(p.current);
    let mut a = r.inset(9.0, 0.0);
    ui.picture(&IconRef::App(id), a.cut_left(26.0).center(26.0, 26.0));
    a.cut_left(11.0);
    if p.can_play_pause {
        let k = a.cut_right(28.0).center(28.0, 28.0);
        ui.p.circle(k.cx(), k.cy(), 14.0, if p.playing { c.text } else { c.track });
        let ink = if !p.playing {
            c.text
        } else if c.dark {
            smooth_core::color::rgb(0x111114)
        } else {
            smooth_core::color::Color::WHITE
        };
        ui.p.icon(if p.playing { g::PAUSE } else { g::PLAY }, k, 12.0, ink);
        let (word, button) = if p.playing { (tr("Pause"), Button::Pause) } else { (tr("Play"), Button::Play) };
        ui.spot(k, &format!("{word}: {app}"), 14.0, Act::Media(Cmd::Preview(p.key, button)));
        a.cut_right(10.0);
    }
    ui.text(title, rect(a.x, a.y + 5.0, a.w, 18.0), 13.0, 600, c.text);
    let sub = if p.artist.is_empty() || p.title.is_empty() { app.clone() } else { format!("{app} · {}", p.artist) };
    ui.text(&sub, rect(a.x, a.y + 22.0, a.w, 16.0), 11.5, 400, c.dim);
}
/// The timer has the pill to itself while it runs, so it comes along.
pub fn music_size(st: &State) -> (f32, f32) {
    let list = sources(st).len();
    (W, EDGE * 2.0 + CARD + 10.0 + if list > 0 { heading(st) + list as f32 * SOURCE + 6.0 } else { 0.0 } + 38.0 + if st.timer.is_some() { 62.0 } else { 0.0 })
}
pub fn music(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area().inset(EDGE, EDGE);
    let card = a.cut_top(CARD);
    if st.track.is_some() {
        media(ui, card);
    } else {
        ui.card(card);
        ui.empty(card, g::PLAY, tr("Nothing is playing"), tr("Start something and it shows up here"));
    }
    a.cut_top(10.0);
    if several_play(st) {
        let mut h = a.cut_top(heading(st));
        h.h -= 8.0;
        let label = tr("Pause all");
        let w = ui.p.measure(label, 13.0, 600) + 46.0;
        ui.button(h.cut_right(w), Some(g::PAUSE), label, Kind::Normal, Act::Media(Cmd::PauseAll));
        h.cut_left(4.0);
        ui.text(tr("Playing now"), h, 12.5, 600, ui.c.dim);
    }
    for p in sources(st) {
        source(ui, a.cut_top(SOURCE), p);
    }
    if !sources(st).is_empty() {
        a.cut_top(6.0);
    }
    volume_slider(ui, a.cut_top(38.0));
    if st.timer.is_some() {
        a.cut_top(10.0);
        timer(ui, a.cut_top(52.0));
    }
}

fn player_target(st: &State, source: &str) -> Option<Act> {
    if source.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    if let Some(id) = smooth_core::tasks::media_owner(source, windows) {
        return Some(Act::App(id.to_owned()));
    }
    let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
    let idx = smooth_core::tasks::match_app(source, source, &apps)?;
    Some(Act::Launch(st.apps[idx].id.clone()))
}

fn media(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = music_color(st);
    let open = player_target(st, &t.app);
    ui.p.fill_gradient(r, 18.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.07))], true);
    let mut a = r.inset(12.0, 12.0);
    let cover = a.cut_left(a.h);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 13.0, 1.0),
        None => {
            ui.p.fill(cover, 13.0, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0, 44.0));
        }
    }
    if let Some(act) = &open {
        let s = ui.spot(cover, tr("Open"), 13.0, act.clone());
        s.detail = t.title.clone();
    }
    a.cut_left(14.0);
    let top = a.cut_top(40.0);
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), 14.5, 600, c.text);
    ui.text(artist, rect(top.x, top.y + 20.0, top.w, 18.0), 12.5, 400, c.dim);
    if let Some(act) = open {
        let tw = ui.p.measure(&t.title, 14.5, 600).max(ui.p.measure(artist, 12.5, 400));
        let hit = rect(top.x - 4.0, top.y, (tw + 8.0).min(top.w + 4.0), top.h);
        let s = ui.spot(hit, tr("Open"), 8.0, act);
        s.detail = t.title.clone();
    }
    let mut keys = a.cut_bottom(32.0);
    let now = t.now();
    if t.duration > 0.0 {
        let line = rect(a.x, a.cy() - 7.0, a.w, 14.0);
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
        if t.can_seek {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, tint.mix(c.text, 0.3));
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
        let w = 56.0;
        ui.text(&countdown(now as i64), keys.cut_left(w), 11.5, 400, c.dim);
        ui.right(&countdown(t.duration as i64), keys.cut_right(w), 11.5, 400, c.dim);
    }
    transport_keys(ui, keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
}

pub(super) fn transport_keys(
    ui: &mut Ui,
    keys: Rect,
    playing: bool,
    prev: Option<smooth_platform::media::Cmd>,
    toggle: Option<smooth_platform::media::Cmd>,
    next: Option<smooth_platform::media::Cmd>,
) {
    let c = ui.c;
    let m = keys.center(128.0, 32.0);
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| rect(m.x + x, m.y, 32.0, 32.0));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
        let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { smooth_core::color::Color::WHITE };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(9.0, 9.0);
    if let Some(t) = &st.timer {
        let left = t.left().as_secs_f32();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, left / t.total.max(1) as f32, c.accent, c.track);
        a.cut_left(10.0);
        ui.text(&countdown(left.ceil() as i64), a.cut_left(86.0), 20.0, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("End"), Act::TimerStop);
        a.cut_right(4.0);
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(a.cut_right(34.0), gl, l, Act::TimerPause);
        ui.text(if t.focus { tr("Focus: alerts are quiet") } else { tr("Timer") }, a, 12.5, 400, c.dim);
        return;
    }
    let focus = a.cut_right(118.0);
    let m = st.cfg.home.focus_minutes;
    ui.button(focus, Some(g::FOCUS), &format!("{} {m}", tr("Focus")), Kind::Primary, Act::Focus);
    a.cut_right(6.0);
    for n in [15, 5] {
        ui.button(a.cut_right(if n > 9 { 62.0 } else { 55.0 }), None, &format!("{n} {}", tr("min")), Kind::Normal, Act::Timer(n * 60)).label = format!("{} {n} {}", tr("Timer"), tr("min"));
        a.cut_right(6.0);
    }
    ui.spot(a, tr("Set a timer"), 10.0, Act::Field(Field::Timer)).role = Role::Field;
    ui.p.icon(g::TIMER, a.cut_left(20.0), 15.0, c.dim);
    a.cut_left(6.0);
    ui.edit(a, Field::Timer, tr("Timer: 1h 30…"), 13.0);
}

fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Stash => st.stash.items.len(),
        Tab::Todo => st.todos.len(),
        Tab::Memos => st.memos.list.len(),
        Tab::Notes => st.notes.len(),
    }
}
const STASH: f32 = 46.0;
const ROW: f32 = 36.0;
const NOTE: f32 = 62.0;
/// Beside the text of a quick note: a little air, and its two buttons.
const MEMO: (f32, f32) = (10.0, 68.0);
/// A quick note is shown whole, however many lines it takes.
fn memo_height(ui: &Ui, text: &str, w: f32) -> f32 {
    (ui.p.height(text, 13.0, 400, w - MEMO.0 - MEMO.1).ceil() + 18.0).max(ROW)
}
pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} {}", s / 60, tr("min")),
        3600..=86399 => format!("{} {}", s / 3600, tr("h")),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days"),
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = tab(st) else { return };
    let mut a = ui.p.area();
    match t {
        Tab::Stash => {
            for i in &st.stash.items {
                let mut r = a.cut_top(STASH);
                let hit = rect(r.x, r.y + 1.0, r.w, r.h - 2.0);
                let title = super::clips::title(i);
                let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
                let s = ui.spot(hit, &format!("{}: {title}", tr("Copy")), 12.0, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(i.id);
                r.cut_left(8.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                let when = ago(st, i.at);
                let w = if i.pinned { ui.p.measure(&when, 11.5, 400) + 6.0 } else { 58.0 };
                ui.right(&when, r.cut_right(w), 11.5, 400, c.faint);
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(18.0), 12.0, c.accent);
                }
                r.cut_right(8.0);
                if sub.is_empty() {
                    ui.text(&title, r, 13.0, 400, c.text);
                } else {
                    ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text);
                    ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.dim);
                }
            }
            let [more, clear] = a.center(a.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
            ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
            ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::StashClear);
        }
        Tab::Todo => {
            for (i, t) in st.todos.iter().enumerate() {
                let mut r = a.cut_top(ROW);
                let hit = rect(r.x, r.y + 1.0, r.w, r.h - 2.0);
                let s = ui.spot(hit, &t.text, 10.0, Act::TodoDone(i));
                s.role = Role::Toggle(t.done);
                r.cut_left(8.0);
                let b = r.cut_left(20.0).center(18.0, 18.0);
                if t.done {
                    ui.p.fill(b, 6.0, c.accent);
                    ui.p.icon(g::CHECK, b, 11.0, c.on_accent);
                } else {
                    ui.p.stroke(b, 6.0, 1.6, c.faint);
                }
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
                ui.text(&t.text, r, 13.0, 400, if t.done { c.faint } else { c.text });
            }
        }
        Tab::Memos => {
            for m in &st.memos.list {
                let mut r = a.cut_top(memo_height(ui, &m.text, a.w));
                let hit = rect(r.x, r.y + 1.0, r.w, r.h - 2.0);
                if st.memos.open == Some(m.id) {
                    ui.p.fill(hit, 10.0, c.accent.alpha(0.18));
                }
                ui.spot(hit, &m.text, 10.0, Act::MemoEdit(m.id)).tip = Some(tr("Change the note").into());
                r.cut_left(MEMO.0);
                let mut keys = r.cut_right(MEMO.1);
                keys.h = ROW;
                ui.icon_button(keys.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::MemoDelete(m.id));
                ui.icon_button(keys.cut_right(30.0).center(26.0, 26.0), g::COPY, tr("Copy"), Act::MemoCopy(m.id));
                ui.para(&m.text, rect(r.x, r.y + 9.0, r.w, r.h - 9.0), 13.0, c.text);
            }
        }
        Tab::Notes => {
            for n in &st.notes {
                let mut r = a.cut_top(NOTE);
                let hit = rect(r.x, r.y + 1.0, r.w, r.h - 2.0);
                ui.spot(hit, &format!("{}: {}. {}", n.app, n.title, n.body), 12.0, Act::NoteOpen(n.id));
                r.cut_left(8.0);
                ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                ui.right(&ago(st, n.at), rect(r.right() - 60.0, r.y + 8.0, 56.0, 16.0), 11.5, 400, c.faint);
                ui.text(&n.title, rect(r.x, r.y + 6.0, r.w - 64.0, 20.0), 13.0, 600, c.text);
                let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
                ui.p.text(&body, rect(r.x, r.y + 25.0, r.w, 32.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
            }
            ui.button(a.center(170.0, 28.0), None, tr("Clear everything"), Kind::Quiet, Act::NotesClear);
        }
    }
}

fn calendar(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let monday = st.cfg.general.week_starts_monday;
    let today = st.today();
    let mut head = a.cut_top(34.0);
    head.w += 8.0;
    let step = |n: i64| Act::Day(if st.month { st.day.add_months(n as i32) } else { st.day.add(n * 7) });
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), step(-1));
    let whole = tr("Whole month");
    let grow = ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), if st.month { g::SHRINK } else { g::GROW }, whole, Act::Month);
    grow.role = Role::Toggle(st.month);
    grow.tip = Some(if st.month { tr("One week") } else { whole }.into());
    if st.day != today {
        ui.button(head.cut_right(68.0).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let title = smooth_core::i18n::month_year(st.day);
    let w = ui.p.measure(&title, 14.0, 600) + 6.0;
    let t = head.cut_left(w);
    ui.spot(t.inset(-4.0, 3.0), whole, 9.0, Act::Month).role = Role::Toggle(st.month);
    ui.text(&title, t, 14.0, 600, c.text);

    let first = if st.month { smooth_core::date::Date::new(st.day.y, st.day.m, 1) } else { st.day }.week_start(monday);
    let names = a.cut_top(22.0).columns(7, 4.0);
    for (i, r) in names.into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 11.5, 400, c.faint);
    }
    for week in 0..weeks(st) {
        for (i, r) in a.cut_top(40.0).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            let q = r.center(36.0, 36.0);
            if on {
                ui.p.fill(q, 12.0, c.accent);
            } else if d == today {
                ui.p.stroke(q, 12.0, 1.5, c.accent);
            }
            let col = if on {
                c.on_accent
            } else if st.month && d.m != st.day.m {
                c.faint
            } else {
                c.text
            };
            ui.center(&d.d.to_string(), rect(q.x, q.y - 1.0, q.w, q.h - 4.0), 13.5, 600, col);
            for k in 0..st.agenda(d).len().min(3) {
                let n = st.agenda(d).len().min(3) as f32;
                ui.p.circle(q.cx() + (k as f32 - (n - 1.0) / 2.0) * 5.0, q.bottom() - 6.5, 1.7, if on { c.on_accent } else { c.accent });
            }
            ui.spot(q, &long_date(d), 12.0, Act::Day(d)).role = Role::Radio(on);
        }
    }
    a.cut_top(8.0);
    let list = st.agenda(st.day);
    if list.is_empty() {
        ui.text(tr("Nothing planned"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.dim);
    }
    for (i, (start, end, title, place, own)) in list.iter().take(4).enumerate() {
        let mut r = a.cut_top(40.0).inset(0.0, 2.0);
        ui.p.fill(r, 11.0, c.card);
        let all_day = end - start >= 86400 || minutes(*start) == 0 && (own.is_some() || end > start && minutes(*end) == 0);
        let past = if all_day { st.day < today } else { *end.max(start) < st.now };
        ui.p.fill(rect(r.x + 7.0, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { c.accent });
        r.cut_left(18.0);
        let when = if all_day { tr("All day").to_string() } else { clock(minutes(*start), st.h24()) };
        ui.text(&when, r.cut_left(62.0), 12.5, 600, c.dim);
        if let Some(k) = own {
            ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(*k));
        }
        if i == 3 && list.len() > 4 {
            ui.right(&format!("+{}", list.len() - 4), r.cut_right(34.0).inset(6.0, 0.0), 12.0, 600, c.dim);
        }
        let w = ui.p.measure(title, 13.0, 400).min(r.w);
        ui.text(title, r, 13.0, 400, if past { c.dim } else { c.text });
        if !place.is_empty() && r.w - w > 60.0 {
            ui.text(place, rect(r.x + w + 10.0, r.y, r.w - w - 18.0, r.h), 12.0, 400, c.faint);
        }
    }
    a.cut_top(8.0);
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(a.cut_top(40.0), Field::Agenda, hint, Some(g::ADD), 13.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_month_fits_any_screen() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        // Six weeks, the most there can be.
        st.day = smooth_core::date::Date::new(2026, 8, 31);
        st.cfg.general.week_starts_monday = true;
        let ctx = |h| Ctx { apps: 10, monitor: 1, w: 1920.0, h };
        let week = size(&st, ctx(1080.0)).1;
        assert!(lists(&st, ctx(720.0)).is_some(), "one week leaves the lists where they are");
        st.month = true;
        assert_eq!(weeks(&st), 6);
        assert_eq!(size(&st, ctx(1080.0)).1, week + 200.0, "room for both");
        assert!(lists(&st, ctx(1080.0)).is_some());
        for h in [720.0, 768.0] {
            assert!(lists(&st, ctx(h)).is_none());
            assert_eq!(size(&st, ctx(h)).1, height(&st, false), "nothing is cut off");
        }
    }
}
