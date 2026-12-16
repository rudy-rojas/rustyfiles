//! `GetWindowLongPtrW` and its kin on every target. On 32-bit x86 (the Windows 10 LTSC 2015 build) user32 has no `...LongPtrW`
//! functions, the C headers turn them into macros for `GetWindowLongW` and the like, and the `windows` crate leaves them out. Here
//! they keep the 64-bit signatures, so the code that calls them is the same on every target.
#![allow(unused_imports, dead_code)]

#[cfg(not(target_arch = "x86"))]
pub use windows::Win32::UI::WindowsAndMessaging::{GetClassLongPtrW, GetWindowLongPtrW, SetClassLongPtrW, SetWindowLongPtrW};

#[cfg(target_arch = "x86")]
mod x86 {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GET_CLASS_LONG_INDEX, GetClassLongW, GetWindowLongW, SetClassLongW, SetWindowLongW, WINDOW_LONG_PTR_INDEX,
    };

    #[allow(non_snake_case)]
    pub unsafe fn GetWindowLongPtrW(hwnd: HWND, nindex: WINDOW_LONG_PTR_INDEX) -> isize {
        unsafe { GetWindowLongW(hwnd, nindex) as isize }
    }

    #[allow(non_snake_case)]
    pub unsafe fn SetWindowLongPtrW(hwnd: HWND, nindex: WINDOW_LONG_PTR_INDEX, dwnewlong: isize) -> isize {
        unsafe { SetWindowLongW(hwnd, nindex, dwnewlong as i32) as isize }
    }

    #[allow(non_snake_case)]
    pub unsafe fn GetClassLongPtrW(hwnd: HWND, nindex: GET_CLASS_LONG_INDEX) -> usize {
        unsafe { GetClassLongW(hwnd, nindex) as u32 as usize }
    }

    #[allow(non_snake_case)]
    pub unsafe fn SetClassLongPtrW(hwnd: HWND, nindex: GET_CLASS_LONG_INDEX, dwnewlong: isize) -> usize {
        unsafe { SetClassLongW(hwnd, nindex, dwnewlong as i32) as u32 as usize }
    }
}

#[cfg(target_arch = "x86")]
pub use x86::{GetClassLongPtrW, GetWindowLongPtrW, SetClassLongPtrW, SetWindowLongPtrW};
