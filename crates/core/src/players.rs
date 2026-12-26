//! Which player has just started, so that the others can fall silent.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Player<'a> {
    pub app: &'a str,
    pub title: &'a str,
    pub playing: bool,
}

/// The place in `now` of the player that was not playing `before`.
///
/// Players have no lasting identity: Windows hands out new ones whenever any app comes or goes. So an app counts
/// as started only when more of its players play than before, and another song in the same player does not.
pub fn started(before: &[Player], now: &[Player]) -> Option<usize> {
    // The very first look says nothing about who came last.
    if before.is_empty() {
        return None;
    }
    let count = |list: &[Player], app: &str| list.iter().filter(|p| p.playing && p.app == app).count();
    let rose = |p: &Player| p.playing && count(now, p.app) > count(before, p.app);
    let same = |p: &Player| before.iter().any(|b| b.playing && b.app == p.app && b.title == p.title);
    now.iter().position(|p| rose(p) && !same(p)).or_else(|| now.iter().rposition(rose))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(app: &'static str, title: &'static str, playing: bool) -> Player<'static> {
        Player { app, title, playing }
    }
    #[test]
    fn the_one_that_starts_is_found() {
        let before = [p("Spotify", "a", true), p("Brave", "v", false)];
        assert_eq!(started(&before, &[p("Spotify", "a", true), p("Brave", "v", true)]), Some(1));
        assert_eq!(started(&before, &[p("Vlc", "film", true), p("Spotify", "a", true), p("Brave", "v", false)]), Some(0), "a program that was not there");
        let two = [p("Brave", "v", true), p("Brave", "w", false)];
        assert_eq!(started(&two, &[p("Brave", "v", true), p("Brave", "w", true)]), Some(1), "two in one browser");
        assert_eq!(started(&two, &[p("Brave", "w", true), p("Brave", "v", true)]), Some(0), "in any order");
    }
    #[test]
    fn nothing_else_counts_as_a_start() {
        let both = [p("Spotify", "a", true), p("Brave", "v", true)];
        assert_eq!(started(&both, &both), None);
        assert_eq!(started(&both, &[p("Spotify", "b", true), p("Brave", "v", true)]), None, "the next song");
        assert_eq!(started(&both, &[p("Brave", "v", true), p("Spotify", "a", true)]), None, "another order");
        assert_eq!(started(&both, &[p("Spotify", "a", false), p("Brave", "v", true)]), None, "one stops");
        assert_eq!(started(&both, &[p("Spotify", "a", true), p("Brave", "v", true), p("Vlc", "film", false)]), None, "one opens, silent");
        assert_eq!(started(&[], &both), None, "the first look");
    }
}
