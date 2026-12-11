//! Windows' quick settings, opened from the dock's battery.
//!
//! With Windows' own bar hidden, Win+A opens the panel unseen, and its link
//! opens it without focus, so a click elsewhere would not close it. So it
//! is opened by its link and then given focus; a second click closes it.

use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible, SetForegroundWindow,
};
use windows::core::BOOL;

use crate::controls::system::{open, send_keys};

const LINK: &str = "ms-actioncenter:controlcenter/&showFooter=true";
/// The window Windows shows its panel in.
const CLASS: &str = "XamlExplorerHostIslandWindow";
/// How long to wait for the panel to appear: TRIES × TRY_MS.
const TRIES: u32 = 40;
const TRY_MS: u64 = 50;

/// Whether Windows' panel is on screen; looked at when the battery is pressed.
pub fn is_open() -> bool {
    !panels().is_empty()
}

/// Opens the panel, or closes it when it was open as the battery was pressed.
pub fn toggle(was_open: bool) {
    if was_open {
        // The press may already have closed it.
        // Esc only when the panel took the keyboard: anything else in
        // front would get it instead.
        if let Some(&h) = panels().first()
            && focus(h)
        {
            send_keys(&[VK_ESCAPE.0]);
        }
        return;
    }
    let before = panels();
    open(LINK);
    std::thread::spawn(move || {
        for _ in 0..TRIES {
            std::thread::sleep(Duration::from_millis(TRY_MS));
            if let Some(h) = pick_new(&before, &panels()) {
                let _ = focus(h);
                return;
            }
        }
    });
}

/// Gives `h` the keyboard, and says whether it is now in front. Windows lets
/// only the app in front pass it on, so this joins that app's input for the
/// moment it takes.
fn focus(handle: isize) -> bool {
    let h = HWND(handle as *mut _);
    unsafe {
        let front = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let me = GetCurrentThreadId();
        let joined = front != 0 && front != me && AttachThreadInput(me, front, true).as_bool();
        let _ = BringWindowToTop(h);
        let _ = SetForegroundWindow(h);
        if joined {
            let _ = AttachThreadInput(me, front, false);
        }
        esc_is_safe(GetForegroundWindow().0 as isize, handle)
    }
}

/// Whether a key sent now reaches the panel and not some other window.
fn esc_is_safe(front: isize, panel: isize) -> bool {
    front != 0 && front == panel
}

/// The panel that has just appeared: shown now but not before.
fn pick_new(before: &[isize], now: &[isize]) -> Option<isize> {
    now.iter().copied().find(|h| !before.contains(h))
}

fn is_panel(h: HWND) -> bool {
    if h.is_invalid() {
        return false;
    }
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut buf) };
    n > 0 && String::from_utf16_lossy(&buf[..n as usize]) == CLASS
}

/// Windows keeps the closed panel's window, hidden this way.
fn cloaked(h: HWND) -> bool {
    let mut v = 0u32;
    let r = unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&mut v as *mut u32).cast(), size_of::<u32>() as u32) };
    r.is_ok() && v != 0
}

/// Every panel window on screen now.
fn panels() -> Vec<isize> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let found = unsafe { &mut *(l.0 as *mut Vec<isize>) };
        if unsafe { IsWindowVisible(h) }.as_bool() && is_panel(h) && !cloaked(h) {
            found.push(h.0 as isize);
        }
        BOOL(1)
    }
    let mut found: Vec<isize> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut found as *mut Vec<isize> as isize));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_to_focus_is_the_one_that_just_appeared() {
        assert_eq!(pick_new(&[], &[]), None);
        assert_eq!(pick_new(&[], &[7]), Some(7));
        assert_eq!(pick_new(&[7], &[7]), None);
        assert_eq!(pick_new(&[7], &[7, 9]), Some(9));
    }

    /// Opens Windows' panel on screen and closes it; prints counts only.
    #[test]
    #[ignore]
    fn live_quick_panel_opens_focused_and_closes() {
        assert!(!is_open(), "the panel must start closed");
        toggle(false);
        std::thread::sleep(Duration::from_millis(2500));
        let open = panels();
        let front = unsafe { GetForegroundWindow() }.0 as isize;
        println!("open={} front_is_panel={}", open.len(), open.contains(&front));
        toggle(true);
        std::thread::sleep(Duration::from_millis(1000));
        println!("open_after_close={}", panels().len());
    }

    #[test]
    fn esc_is_sent_only_when_the_panel_is_in_front() {
        assert!(esc_is_safe(5, 5));
        assert!(!esc_is_safe(3, 5), "another app in front would get the Esc");
        assert!(!esc_is_safe(0, 5), "nothing in front");
    }
}
