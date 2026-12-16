//! The DPI functions of Windows 10 1607 / 1703, with the same signatures as in `windows::Win32::UI::HiDpi`, looked up when first
//! called instead of imported by name: an import Windows 10 build 10240 (LTSC 2015) lacks stops the program from starting at all.
//! Where Windows has them they are called as they are; before 1607 each has a stand-in made of what build 10240 has (Windows 8.1's
//! per-monitor DPI functions). The process is per-monitor aware there through its manifest (`true/pm`), and a thread has no DPI
//! awareness of its own, so setting a thread's awareness does nothing and answers "nothing was set".
#![allow(non_snake_case, dead_code)]

use std::sync::OnceLock;

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{GetDC, GetDeviceCaps, LOGPIXELSY, MONITOR_DEFAULTTONEAREST, MonitorFromWindow, ReleaseDC};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT, GetDpiForMonitor, MDT_EFFECTIVE_DPI, PROCESS_PER_MONITOR_DPI_AWARE, SetProcessDpiAwareness};
use windows::core::{BOOL, PCSTR};

fn user32(name: PCSTR, slot: &'static OnceLock<usize>) -> Option<usize> {
    let addr = *slot.get_or_init(|| unsafe {
        GetModuleHandleW(windows::core::w!("user32.dll")).ok().and_then(|m| GetProcAddress(m, name)).map_or(0, |f| f as usize)
    });
    (addr != 0).then_some(addr)
}

macro_rules! user32_fn {
    ($sym:literal, $ty:ty) => {{
        static SLOT: OnceLock<usize> = OnceLock::new();
        // SAFETY: the address is user32's export of that name, whose signature is `$ty`.
        user32(windows::core::s!($sym), &SLOT).map(|a| unsafe { std::mem::transmute::<usize, $ty>(a) })
    }};
}

fn screen_dpi() -> u32 {
    static DPI: OnceLock<u32> = OnceLock::new();
    *DPI.get_or_init(|| unsafe {
        let dc = GetDC(None);
        let dpi = GetDeviceCaps(Some(dc), LOGPIXELSY);
        ReleaseDC(None, dc);
        if dpi > 0 { dpi as u32 } else { 96 }
    })
}

pub unsafe fn GetDpiForWindow(hwnd: HWND) -> u32 {
    if let Some(f) = user32_fn!("GetDpiForWindow", unsafe extern "system" fn(HWND) -> u32) {
        return unsafe { f(hwnd) };
    }
    let (mut x, mut y) = (0u32, 0u32);
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    if unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) }.is_ok() && y > 0 { y } else { screen_dpi() }
}

pub unsafe fn GetDpiForSystem() -> u32 {
    match user32_fn!("GetDpiForSystem", unsafe extern "system" fn() -> u32) {
        Some(f) => unsafe { f() },
        None => screen_dpi(),
    }
}

pub unsafe fn SetThreadDpiAwarenessContext(context: DPI_AWARENESS_CONTEXT) -> DPI_AWARENESS_CONTEXT {
    match user32_fn!("SetThreadDpiAwarenessContext", unsafe extern "system" fn(DPI_AWARENESS_CONTEXT) -> DPI_AWARENESS_CONTEXT) {
        Some(f) => unsafe { f(context) },
        None => DPI_AWARENESS_CONTEXT::default(),
    }
}

pub unsafe fn GetThreadDpiAwarenessContext() -> DPI_AWARENESS_CONTEXT {
    match user32_fn!("GetThreadDpiAwarenessContext", unsafe extern "system" fn() -> DPI_AWARENESS_CONTEXT) {
        Some(f) => unsafe { f() },
        None => DPI_AWARENESS_CONTEXT::default(),
    }
}

pub unsafe fn GetWindowDpiAwarenessContext(hwnd: HWND) -> DPI_AWARENESS_CONTEXT {
    match user32_fn!("GetWindowDpiAwarenessContext", unsafe extern "system" fn(HWND) -> DPI_AWARENESS_CONTEXT) {
        Some(f) => unsafe { f(hwnd) },
        None => DPI_AWARENESS_CONTEXT::default(),
    }
}

pub unsafe fn AreDpiAwarenessContextsEqual(a: DPI_AWARENESS_CONTEXT, b: DPI_AWARENESS_CONTEXT) -> BOOL {
    match user32_fn!("AreDpiAwarenessContextsEqual", unsafe extern "system" fn(DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT) -> BOOL) {
        Some(f) => unsafe { f(a, b) },
        None => BOOL::from(a == b),
    }
}

/// Before 1703: Windows 8.1's per-monitor awareness (v1), the newest one there is.
pub unsafe fn SetProcessDpiAwarenessContext(context: DPI_AWARENESS_CONTEXT) -> windows::core::Result<()> {
    match user32_fn!("SetProcessDpiAwarenessContext", unsafe extern "system" fn(DPI_AWARENESS_CONTEXT) -> BOOL) {
        Some(f) => unsafe { f(context) }.ok(),
        None => unsafe { SetProcessDpiAwareness(PROCESS_PER_MONITOR_DPI_AWARE) },
    }
}
