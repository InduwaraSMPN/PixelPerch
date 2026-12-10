//! Windows' quick settings, opened from the dock's battery.
//!
//! With Windows' own bar hidden, Win+A opens the panel unseen, and its link
//! opens it without focus, so a click elsewhere would not close it. So it
//! is opened by its link and then given focus; a second click closes it.

use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, GetForegroundWindow, IsWindowVisible, SetForegroundWindow};
use windows::core::BOOL;

use crate::controls::system::{open, send_keys};

const LINK: &str = "ms-actioncenter:controlcenter/&showFooter=true";
/// The window Windows shows its panel in.
const CLASS: &str = "XamlExplorerHostIslandWindow";
/// How long to wait for the panel to appear: TRIES × TRY_MS.
const TRIES: u32 = 40;
const TRY_MS: u64 = 50;

/// Whether Windows' panel has focus; looked at when the battery is pressed.
pub fn is_open() -> bool {
    is_panel(unsafe { GetForegroundWindow() })
}

/// Opens the panel, or closes it when it was open as the battery was pressed.
pub fn toggle(was_open: bool) {
    if was_open {
        // The press may already have closed it.
        if is_open() {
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
                unsafe {
                    let _ = SetForegroundWindow(HWND(h as *mut _));
                }
                return;
            }
        }
    });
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

/// Every panel window on screen now.
fn panels() -> Vec<isize> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let found = unsafe { &mut *(l.0 as *mut Vec<isize>) };
        if unsafe { IsWindowVisible(h) }.as_bool() && is_panel(h) {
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
}
