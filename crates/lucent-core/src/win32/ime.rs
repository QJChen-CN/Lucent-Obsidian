//! The foreground app's input method (IME): switched on, and composing (中 / かな / 한글) or typing Latin (英).
//!
//! Read through the compatibility IME window Windows gives the foreground window (`ImmGetDefaultIMEWnd` +
//! `WM_IME_CONTROL`), which answers for TSF IMEs too (Microsoft Pinyin in Chrome, Explorer, …).

use serde::Serialize;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::Ime::ImmGetDefaultIMEWnd;
use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, SMTO_ABORTIFHUNG};

const WM_IME_CONTROL: u32 = 0x0283;
const IMC_GETCONVERSIONMODE: usize = 0x0001;
const IMC_SETCONVERSIONMODE: usize = 0x0002;
const IMC_GETOPENSTATUS: usize = 0x0005;
/// `IME_CMODE_NATIVE`: composing in the IME (中), not the layout's Latin characters (英).
const IME_CMODE_NATIVE: usize = 0x0001;

/// Where the foreground window's IME stands.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImeState {
    /// The IME is on for the foreground app.
    pub open: bool,
    /// Composing (中 / かな / 한글) rather than typing the layout's Latin characters.
    pub native: bool,
    /// The input language's ISO code ("ZHO", "JPN", "ENG"…), as the keyboard tile shows it.
    pub layout: String,
}

fn ime_window(hwnd: HWND) -> Option<HWND> {
    let ime = unsafe { ImmGetDefaultIMEWnd(hwnd) };
    (!ime.0.is_null()).then_some(ime)
}

/// The window to ask: the last one that was not Lucent's own (clicking the dock must not make the tile, or the
/// switch it asks for, forget the app the user was in).
fn foreground() -> HWND {
    HWND(super::last_external_foreground() as *mut core::ffi::c_void)
}

/// One `WM_IME_CONTROL` question to an IME window: its answer, or None when the window did not answer in 80 ms.
fn ask(ime: HWND, what: usize) -> Option<usize> {
    let mut out = 0usize;
    let sent = unsafe { SendMessageTimeoutW(ime, WM_IME_CONTROL, WPARAM(what), LPARAM(0), SMTO_ABORTIFHUNG, 80, Some(&mut out)) };
    (sent.0 != 0).then_some(out)
}

/// The foreground app's IME, None when it has none (an English-only layout, or the desktop).
pub fn state() -> Option<ImeState> {
    let fg = foreground();
    if fg.0.is_null() {
        return None;
    }
    let ime = ime_window(fg)?;
    let open = ask(ime, IMC_GETOPENSTATUS)? != 0;
    let mode = ask(ime, IMC_GETCONVERSIONMODE)?;
    Some(ImeState { open, native: mode & IME_CMODE_NATIVE != 0, layout: super::telemetry::keyboard_layout() })
}

/// Switch the foreground app's IME between composing (中) and Latin (英).
pub fn set_native(on: bool) -> Result<(), String> {
    let fg = foreground();
    let ime = ime_window(fg).ok_or("no IME under the foreground window")?;
    let mode = ask(ime, IMC_GETCONVERSIONMODE).ok_or("the IME did not answer")?;
    let mode = if on { mode | IME_CMODE_NATIVE } else { mode & !IME_CMODE_NATIVE };
    let mut out = 0usize;
    let sent = unsafe { SendMessageTimeoutW(ime, WM_IME_CONTROL, WPARAM(IMC_SETCONVERSIONMODE), LPARAM(mode as isize), SMTO_ABORTIFHUNG, 80, Some(&mut out)) };
    if sent.0 == 0 {
        return Err("the IME did not take the mode".into());
    }
    Ok(())
}
