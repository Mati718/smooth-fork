//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::{Color, Palette};
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Used, Left }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(
    /// How the computer island tells its numbers: next to each other, or as rings in one another.
    SystemStyle { Numbers, Rings }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(
    /// What a window does when it is minimised: fly to its icon, or run into it like water down a drain.
    Minimise { Fly, Drain }
);
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    /// Processor, memory and disks in one.
    System,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    Clipboard,
    ShowDesktop,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::System,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::Clipboard,
        Island::ShowDesktop,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub system: System,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// How much the glass covers what is behind it: 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// What colours the glass: `#rrggbb`, `wallpaper`, `accent`, or nothing.
    pub tint_colour: String,
    /// How strongly, 0–1.
    pub tint_amount: f32,
    /// A soft shadow around every piece of glass.
    pub shadow: bool,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub minimise: Minimise,
    pub marquee: bool,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    /// A player that starts pauses the others.
    pub one_player: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    /// Quick notes.
    pub memos: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    /// No notifications at all.
    pub do_not_disturb: bool,
    /// They come, but without the sound of Windows.
    pub silent: bool,
    /// Let Windows show its own next to ours. If not, they are hidden as they come.
    pub windows_banners: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Ask the Claude Code on this computer how much is used, and read what the Claude app writes down.
    pub claude: bool,
    /// Read what T3 Code knows.
    pub t3: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            updates: true,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            tint_colour: String::new(),
            tint_amount: 0.4,
            shadow: false,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            minimise: Minimise::Fly,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Look {
    /// The tint when it is a colour of its own, and not one that follows something.
    pub fn own_tint(&self) -> &str {
        if self.tint_follows() {
            ""
        } else {
            &self.tint_colour
        }
    }
    pub fn tint_follows(&self) -> bool {
        matches!(self.tint_colour.as_str(), "accent" | "wallpaper")
    }
    /// The colours of everything, as chosen here. A grey wallpaper has no colour to give.
    pub fn palette(&self, dark: bool, accent: Color, wallpaper: Option<Color>) -> Palette {
        let p = Palette::new(dark, accent, self.tint);
        let colour = match self.tint_colour.as_str() {
            "accent" => Some(accent),
            "wallpaper" => wallpaper,
            hex => Color::parse(hex),
        };
        colour.map_or(p, |c| p.tinted(c, self.tint_amount))
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![System, Status, Pill, Apps, Clipboard, Ai],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            reserve_space: true,
            icon_size: 26.0,
            magnify: true,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
        }
    }
}
/// What the computer island can show, in this order; in the rings from the outside in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Cpu,
    Memory,
    Disk,
}
/// The computer island on the bar. Its panel always shows everything.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct System {
    pub cpu: bool,
    pub memory: bool,
    pub disk: bool,
    pub style: SystemStyle,
    /// The colours of the rings, `#rrggbb`; empty follows the wallpaper.
    pub cpu_colour: String,
    pub memory_colour: String,
    pub disk_colour: String,
}
impl Default for System {
    fn default() -> Self {
        Self { cpu: true, memory: true, disk: true, style: SystemStyle::Numbers, cpu_colour: String::new(), memory_colour: String::new(), disk_colour: String::new() }
    }
}
impl System {
    pub fn parts(&self) -> Vec<Part> {
        [(self.cpu, Part::Cpu), (self.memory, Part::Memory), (self.disk, Part::Disk)].into_iter().filter(|p| p.0).map(|p| p.1).collect()
    }
    /// The colour of its ring, `like` the wallpaper unless there is one of its own.
    pub fn colour(&self, p: Part, like: Color, dark: bool) -> Color {
        let own = match p {
            Part::Cpu => &self.cpu_colour,
            Part::Memory => &self.memory_colour,
            Part::Disk => &self.disk_colour,
        };
        Color::parse(own).map_or(crate::color::trio(like, dark)[p as usize], |c| crate::color::on_glass(c, dark))
    }
    /// Show a part or leave it out. The last one stays: an empty island could not be clicked.
    pub fn flip(&mut self, p: Part) {
        let was = self.clone();
        match p {
            Part::Cpu => self.cpu ^= true,
            Part::Memory => self.memory ^= true,
            Part::Disk => self.disk ^= true,
        }
        if self.parts().is_empty() {
            *self = was;
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, one_player: false, timer: true, stash: true, todo: true, memos: true, notifications: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true }
    }
}
impl Alerts {
    /// Shown without a sound, or not shown at all: one switches the other off, or what was asked for last would not happen.
    pub fn toggle_silent(&mut self) {
        self.silent ^= true;
        self.do_not_disturb &= !self.silent;
    }
    pub fn toggle_quiet(&mut self) {
        self.do_not_disturb ^= true;
        self.silent &= !self.do_not_disturb;
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, silent: false, windows_banners: false, in_pill: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { claude: true, t3: true, codex: true, sources: vec![], number: Number::Fullest, count: Count::Used, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            system: section(&t, "system"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
        };
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        if self.alerts.silent {
            // Both could be on in 0.6.0-7. The silent one was new there, so it is the one that was wanted.
            self.alerts.do_not_disturb = false;
        }
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        if self.system.parts().is_empty() {
            (self.system.cpu, self.system.memory, self.system.disk) = (true, true, true);
        }
        for c in [&mut self.system.cpu_colour, &mut self.system.memory_colour, &mut self.system.disk_colour] {
            *c = Color::parse(c).map_or(String::new(), Color::hex);
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        if !self.look.tint_follows() {
            self.look.tint_colour = Color::parse(&self.look.tint_colour).map_or(String::new(), Color::hex);
        }
        self.look.tint_amount = if self.look.tint_amount.is_finite() { self.look.tint_amount.clamp(0.0, 1.0) } else { 0.4 };
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    /// Whether what was copied has a tab among the day. With an island of its own it needs none.
    pub fn stash_in_home(&self) -> bool {
        self.home.stash && !self.bar.order.contains(&Island::Clipboard)
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn silent_and_quiet_exclude_each_other() {
        let mut a = Alerts::default();
        let now = |a: &Alerts| (a.silent, a.do_not_disturb);
        a.toggle_quiet();
        assert_eq!(now(&a), (false, true));
        a.toggle_silent();
        assert_eq!(now(&a), (true, false), "they are shown again");
        a.toggle_quiet();
        assert_eq!(now(&a), (false, true));
        a.toggle_quiet();
        assert_eq!(now(&a), (false, false), "and not back to the other one");
        let both = Config::parse("[alerts]\nsilent = true\ndo_not_disturb = true\n");
        assert_eq!(now(&both.alerts), (true, false));
        assert_eq!(now(&Config::parse("[alerts]\ndo_not_disturb = true\n").alerts), (false, true));
    }
    #[test]
    fn limits_count_up_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"left\"\n").shown(0.25)), (0.25, 0.75));
        assert_eq!((ai("[ai]\ncount = \"lots\"\n").count, Count::default()), (Count::Used, Count::Used), "also when it cannot be read");
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn glass_can_have_a_colour() {
        let look = |s: &str| Config::parse(&format!("[look]\n{s}")).look;
        let plain = look("");
        assert!(!plain.shadow && plain.tint_colour.is_empty());
        assert_eq!((look("tint_colour = \"red\"").tint_colour.as_str(), look("tint_colour = \"FF8800\"").tint_colour.as_str()), ("", "#ff8800"));
        assert_eq!((look("tint_amount = 7.0").tint_amount, look("tint_amount = nan").tint_amount), (1.0, 0.4));
        let accent = Color::parse("#4ade80").unwrap();
        let glass = |l: &Look| l.palette(true, accent, None).tint;
        assert_eq!(glass(&plain), Palette::new(true, accent, plain.tint).tint);
        assert_ne!(glass(&look("tint_colour = \"#ff0000\"")), glass(&plain));
        assert_eq!(glass(&look("tint_colour = \"accent\"")), glass(&look("tint_colour = \"#4ade80\"")));
        let wall = look("tint_colour = \"wallpaper\"");
        assert_eq!(wall.palette(true, accent, Color::parse("#ff0000")).tint, glass(&look("tint_colour = \"#ff0000\"")));
        assert_eq!(glass(&wall), glass(&plain), "a grey wallpaper leaves the glass as it is");
        assert_eq!((wall.own_tint(), look("tint_colour = \"#ff0000\"").own_tint()), ("", "#ff0000"));
    }
    #[test]
    fn the_computer_island_shows_what_was_chosen() {
        let mut s = Config::parse("[system]\ncpu = false\nstyle = \"rings\"\n").system;
        assert_eq!((s.parts(), s.style), (vec![Part::Memory, Part::Disk], SystemStyle::Rings));
        s.flip(Part::Disk);
        s.flip(Part::Memory);
        assert_eq!(s.parts(), [Part::Memory], "never nothing");
        s.flip(Part::Cpu);
        assert_eq!(s.parts(), [Part::Cpu, Part::Memory]);
        let none = Config::parse("[system]\ncpu = false\nmemory = false\ndisk = false\nstyle = \"rings\"\n").system;
        assert_eq!((none.parts().len(), none.style), (3, SystemStyle::Rings));
    }
    #[test]
    fn rings_follow_the_wallpaper_unless_told_otherwise() {
        let s = Config::parse("[system]\nmemory_colour = \"4ADE80\"\ndisk_colour = \"red\"\n").system;
        assert_eq!((s.memory_colour.as_str(), s.disk_colour.as_str()), ("#4ade80", ""));
        let (blue, red) = (Color::parse("#5080ff").unwrap(), Color::parse("#ff5050").unwrap());
        assert_ne!(s.colour(Part::Cpu, blue, true), s.colour(Part::Cpu, red, true));
        assert_eq!(s.colour(Part::Memory, blue, true), s.colour(Part::Memory, red, true));
        assert_eq!(s.colour(Part::Disk, blue, true), crate::color::trio(blue, true)[2]);
    }
    #[test]
    fn the_stash_is_in_one_place() {
        let mut c = Config::default();
        assert!(c.bar.order.contains(&Island::Clipboard) && !c.stash_in_home());
        c.bar.order.retain(|i| *i != Island::Clipboard);
        assert!(c.stash_in_home());
        c.home.stash = false;
        assert!(!c.stash_in_home());
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}
