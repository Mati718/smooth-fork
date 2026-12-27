//! "Do not disturb" of Windows, which goes along with ours, and the sound of its notifications, which can be switched off
//! alone: only Windows can keep its sounds to itself.
//!
//! As with the taskbar, what it was like is written down before it is changed. As long as that file is there it is ours to
//! give back: when ours is switched off, on exit, by the guard process, or on the next start.
#![allow(non_snake_case)] // for `IQuietHoursSettings`, whose names are not ours
use crate::util::{data_dir, reg_delete, reg_set_u32, reg_u32, take, thread};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::channel;
use std::sync::Mutex;
use std::time::Duration;
use windows::core::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_LOCAL_SERVER};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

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

/// "Let notifications play sounds" in the settings of Windows. It is not there until somebody changes it.
const SOUND: (&str, &str) = (r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings", "NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND");
fn sound_note() -> PathBuf {
    data_dir().join("sound.txt")
}
/// Like `change`, for the sound. Nothing written there means that it plays.
fn change_sound(silent: bool, now: Option<u32>, before: Option<&str>) -> Option<Option<u32>> {
    match (silent, before) {
        (true, None) => (now != Some(0)).then_some(Some(0)),
        (false, Some(b)) => (now == Some(0)).then(|| b.trim().parse().ok()),
        _ => None,
    }
}
fn apply_sound(silent: bool) {
    let before = std::fs::read_to_string(sound_note()).ok();
    let now = reg_u32(HKEY_CURRENT_USER, SOUND.0, SOUND.1);
    let to = change_sound(silent, now, before.as_deref());
    let write = |v: Option<u32>| match v {
        Some(v) => reg_set_u32(HKEY_CURRENT_USER, SOUND.0, SOUND.1, v).is_ok(),
        None => {
            reg_delete(HKEY_CURRENT_USER, SOUND.0, SOUND.1);
            true
        }
    };
    match to {
        Some(to) if silent => {
            let was = now.map_or(String::new(), |v| v.to_string());
            if smooth_core::store::write_atomic(&sound_note(), was.as_bytes()).is_ok() && !write(to) {
                let _ = std::fs::remove_file(sound_note());
            }
        }
        to => {
            if !silent && before.is_some() && to.is_none_or(write) {
                let _ = std::fs::remove_file(sound_note());
            }
        }
    }
}

/// Windows is asked on another thread, one thing after the other. Only the last wish counts.
static WANT: AtomicBool = AtomicBool::new(false);
static SILENT: AtomicBool = AtomicBool::new(false);
static TURN: Mutex<()> = Mutex::new(());
/// `quiet`: no notifications. `silent`: they come, but without a sound.
pub fn set(quiet: bool, silent: bool) {
    WANT.store(quiet, SeqCst);
    SILENT.store(silent, SeqCst);
    thread("quiet", || {
        let _turn = TURN.lock();
        apply_sound(SILENT.load(SeqCst));
        apply(WANT.load(SeqCst));
    });
}
/// Put it back as it was, but do not wait for longer than that.
pub fn give_back(time: Duration) {
    let ours = [note(), sound_note()].iter().any(|n| n.exists());
    if !ours && !WANT.swap(false, SeqCst) && !SILENT.swap(false, SeqCst) {
        return;
    }
    WANT.store(false, SeqCst);
    SILENT.store(false, SeqCst);
    let (tx, rx) = channel();
    thread("quiet", move || {
        let _turn = TURN.lock();
        apply_sound(false);
        apply(false);
        let _ = tx.send(());
    });
    let _ = rx.recv_timeout(time);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_sound_comes_back_as_it_was() {
        for (was, note) in [(None, ""), (Some(1), "1")] {
            assert_eq!(change_sound(true, was, None), Some(Some(0)));
            assert_eq!(change_sound(false, Some(0), Some(note)), Some(was));
        }
        assert_eq!(change_sound(true, Some(0), None), None, "switched off by the user, and so it stays");
        assert_eq!(change_sound(false, Some(0), None), None);
        assert_eq!(change_sound(false, Some(1), Some("")), None, "switched on by the user since");
        assert_eq!(change_sound(true, Some(1), Some("")), None);
    }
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
