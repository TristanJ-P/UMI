//! Print to the console that started the program, on Windows.
//!
//! The release window is a Windows "GUI" program, so Windows gives it no
//! console. When someone runs `umi-window.exe --smoke` from a terminal, the
//! PASS and FAIL lines would vanish. `attach_parent_console` joins the
//! terminal that started the program, if there is one, so the lines show.
//!
//! When output is already sent to a file or a pipe, nothing changes. On other
//! systems this does nothing. This crate is the only place the window build
//! needs `unsafe`, for two Windows calls: `GetStdHandle` and `AttachConsole`.
//! The window itself keeps `forbid(unsafe_code)`.

#![deny(unsafe_code)]

/// Join the parent process's console when standard output goes nowhere.
///
/// Returns true when a console was joined.
pub fn attach_parent_console() -> bool {
    os::attach()
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod os {
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::Console::{
        AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE,
    };

    pub(crate) fn attach() -> bool {
        // SAFETY: both calls take plain values and return plain values. No
        // pointer is passed in, and the handle is only compared, never used.
        let out = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
        if !out.is_null() && out != INVALID_HANDLE_VALUE {
            return false;
        }
        // SAFETY: AttachConsole takes a process id constant and returns a BOOL.
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) != 0 }
    }
}

#[cfg(not(windows))]
mod os {
    pub(crate) fn attach() -> bool {
        false
    }
}
