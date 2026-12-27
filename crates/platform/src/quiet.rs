//! "Do not disturb" of Windows, which goes along with ours: only Windows can keep its sounds to itself.
//!
//! As with the taskbar, what it was like is written down before it is changed. As long as that file is there it is ours to
//! give back: when ours is switched off, on exit, by the guard process, or on the next start.
#![allow(non_snake_case)] // for `IQuietHoursSettings`, whose names are not ours
use crate::util::{data_dir, take, thread};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::channel;
use std::sync::Mutex;
use std::time::Duration;
use windows::core::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_LOCAL_SERVER};

// Microsoft does not document it. The settings of Windows use it, and it has been the same since Windows 10.
#[interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
unsafe trait IQuietHoursSettings: IUnknown {
    fn GetUserSelectedProfile(&self, id: *mut PWSTR) -> HRESULT;
    fn SetUserSelectedProfile(&self, id: PCWSTR) -> HRESULT;
}
const SETTINGS: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);
const OFF: &str = "Microsoft.QuietHoursProfile.Unrestricted";
/// Calls, alarms and the apps that the user has let through in the settings of Windows still come.
const ON: &str = "Microsoft.QuietHoursProfile.PriorityOnly";

fn note() -> PathBuf {
    data_dir().join("quiet.txt")
}
fn settings() -> Result<IQuietHoursSettings> {
    unsafe { CoCreateInstance(&SETTINGS, None, CLSCTX_LOCAL_SERVER) }
}
fn get(s: &IQuietHoursSettings) -> Result<String> {
    unsafe {
        let mut p = PWSTR::null();
        s.GetUserSelectedProfile(&mut p).ok()?;
        Ok(take(p))
    }
}
fn put(s: &IQuietHoursSettings, id: &str) -> Result<()> {
    let id = HSTRING::from(id);
    unsafe { s.SetUserSelectedProfile(PCWSTR(id.as_ptr())).ok() }
}

/// What to change it to, if anything. `now`: how it is; `before`: how it was when we changed it, if we did.
fn change(want: bool, now: &str, before: Option<&str>) -> Option<String> {
    match (want, before) {
        // Whoever has switched it on already keeps it when ours goes off.
        (true, None) => (now == OFF).then(|| ON.into()),
        // Switched off by hand in the meantime: that is meant.
        (true, Some(_)) => None,
        (false, Some(b)) => (now == ON).then(|| b.into()),
        (false, None) => None,
    }
}
fn apply(want: bool) {
    let before = std::fs::read_to_string(note()).ok();
    if !want && before.is_none() {
        return;
    }
    let Ok(s) = settings() else { return };
    let Ok(now) = get(&s) else { return };
    let to = change(want, &now, before.as_deref());
    if want {
        if let Some(to) = to {
            if smooth_core::store::write_atomic(&note(), now.as_bytes()).is_ok() && put(&s, &to).is_err() {
                let _ = std::fs::remove_file(note());
            }
        }
    } else if to.is_none_or(|to| put(&s, &to).is_ok()) {
        let _ = std::fs::remove_file(note());
    }
}

/// Windows is asked on another thread, one thing after the other. Only the last wish counts.
static WANT: AtomicBool = AtomicBool::new(false);
static TURN: Mutex<()> = Mutex::new(());
pub fn set(on: bool) {
    WANT.store(on, SeqCst);
    thread("quiet", || {
        let _turn = TURN.lock();
        apply(WANT.load(SeqCst));
    });
}
/// Put it back as it was, but do not wait for longer than that.
pub fn give_back(time: Duration) {
    if !note().exists() && !WANT.load(SeqCst) {
        return;
    }
    WANT.store(false, SeqCst);
    let (tx, rx) = channel();
    thread("quiet", move || {
        let _turn = TURN.lock();
        apply(false);
        let _ = tx.send(());
    });
    let _ = rx.recv_timeout(time);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_what_was_changed_is_put_back() {
        assert_eq!(change(true, OFF, None).as_deref(), Some(ON));
        assert_eq!(change(false, ON, Some(OFF)).as_deref(), Some(OFF));
        const ALARMS: &str = "Microsoft.QuietHoursProfile.AlarmsOnly";
        for own in [ON, ALARMS] {
            assert_eq!(change(true, own, None), None, "switched on by the user, before ours");
            assert_eq!(change(false, own, None), None, "and so it stays");
        }
        for by_hand in [OFF, ALARMS] {
            assert_eq!(change(false, by_hand, Some(OFF)), None, "changed by the user since");
            assert_eq!(change(true, by_hand, Some(OFF)), None);
        }
    }
}
