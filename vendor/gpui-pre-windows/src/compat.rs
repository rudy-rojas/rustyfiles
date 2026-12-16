//! rustyfiles fork: the Windows functions newer than Windows 10 build 10240 (LTSC 2015) that this crate calls, looked up when
//! they are first needed instead of imported by name. A program that imports a function its Windows lacks does not start at all
//! ("The procedure entry point GetDpiForWindow could not be located in user32.dll"), so each one here has a stand-in made of
//! functions build 10240 has.

use std::sync::OnceLock;

use windows::{
    Win32::{
        Foundation::HWND,
        Graphics::Gdi::{GetDC, GetDeviceCaps, LOGPIXELSY, MONITOR_DEFAULTTONEAREST, MonitorFromWindow, ReleaseDC},
        System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW},
        UI::{
            HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
            WindowsAndMessaging::{GetSystemMetrics, SYSTEM_METRICS_INDEX},
        },
    },
    core::{PCSTR, PCWSTR},
};

/// The address of `name` in `dll` (loaded if it is not yet), `None` when this Windows does not have it.
pub fn proc_address(dll: PCWSTR, name: PCSTR) -> Option<unsafe extern "system" fn() -> isize> {
    unsafe {
        let module = GetModuleHandleW(dll).or_else(|_| LoadLibraryW(dll)).ok()?;
        GetProcAddress(module, name)
    }
}

/// Declares `fn $name() -> Option<$ty>`: the function, looked up once.
macro_rules! lazy_fn {
    ($name:ident, $dll:literal, $sym:literal, $ty:ty) => {
        fn $name() -> Option<$ty> {
            static F: OnceLock<Option<usize>> = OnceLock::new();
            let addr = *F.get_or_init(|| {
                proc_address(windows::core::w!($dll), windows::core::s!($sym)).map(|f| f as usize)
            });
            // SAFETY: the address is the named export, whose signature is `$ty`.
            addr.map(|a| unsafe { std::mem::transmute::<usize, $ty>(a) })
        }
    };
}

lazy_fn!(get_dpi_for_window_fn, "user32.dll", "GetDpiForWindow", unsafe extern "system" fn(HWND) -> u32);
lazy_fn!(
    get_system_metrics_for_dpi_fn,
    "user32.dll",
    "GetSystemMetricsForDpi",
    unsafe extern "system" fn(SYSTEM_METRICS_INDEX, u32) -> i32
);

/// The DPI the whole screen was set up with (96 at 100 %), from the screen's device context.
pub fn system_dpi() -> u32 {
    static DPI: OnceLock<u32> = OnceLock::new();
    *DPI.get_or_init(|| unsafe {
        let dc = GetDC(None);
        let dpi = GetDeviceCaps(Some(dc), LOGPIXELSY);
        ReleaseDC(None, dc);
        if dpi > 0 { dpi as u32 } else { 96 }
    })
}

/// `GetDpiForWindow` (Windows 10 1607). Before it: the effective DPI of the monitor the window is on (Windows 8.1's
/// `GetDpiForMonitor`), which is what a per-monitor aware window gets there.
pub fn get_dpi_for_window(hwnd: HWND) -> u32 {
    if let Some(f) = get_dpi_for_window_fn() {
        return unsafe { f(hwnd) };
    }
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    let (mut x, mut y) = (0u32, 0u32);
    if unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) }.is_ok() && y > 0 {
        return y;
    }
    system_dpi()
}

/// `GetSystemMetricsForDpi` (Windows 10 1607). Before it: the metric for the system DPI, scaled to `dpi`.
pub fn get_system_metrics_for_dpi(index: SYSTEM_METRICS_INDEX, dpi: u32) -> i32 {
    if let Some(f) = get_system_metrics_for_dpi_fn() {
        return unsafe { f(index, dpi) };
    }
    let value = unsafe { GetSystemMetrics(index) };
    (value as i64 * dpi as i64 / system_dpi().max(1) as i64) as i32
}
