//! What only the system knows: whether it is a terminal, how wide, and Ctrl+C.

use crate::stop::Stop;

#[cfg(windows)]
pub use windows::*;

#[cfg(unix)]
pub use unix::*;

#[cfg(windows)]
mod windows {
    use std::os::windows::io::{AsRawHandle, RawHandle};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    use windows_sys::Win32::System::Console::{
        CONSOLE_SCREEN_BUFFER_INFO, CTRL_C_EVENT, CTRL_SHUTDOWN_EVENT, GetConsoleMode, GetConsoleScreenBufferInfo,
        SetConsoleCtrlHandler,
    };
    use windows_sys::core::BOOL;

    use super::Stop;
    use crate::stop::lock;

    static LISTENS: Mutex<Option<Stop>> = Mutex::new(None);
    static PRESSED: AtomicBool = AtomicBool::new(false);

    /// Not `is_terminal` of the standard library: that one also says yes to the pipes of Git Bash, and C# doesn't.
    pub fn is_terminal(what: &impl AsRawHandle) -> bool {
        let mut mode = 0;
        // SAFETY: any handle may be asked, also one that is none, and `mode` outlives the call.
        unsafe { GetConsoleMode(what.as_raw_handle(), &mut mode) != 0 }
    }

    pub fn width() -> Option<usize> {
        let of = |handle: RawHandle| {
            let mut about = CONSOLE_SCREEN_BUFFER_INFO::default();
            // SAFETY: as above.
            let known = unsafe { GetConsoleScreenBufferInfo(handle, &mut about) != 0 };
            known.then(|| usize::try_from(about.srWindow.Right - about.srWindow.Left + 1).unwrap_or(0))
        };
        of(std::io::stdout().as_raw_handle())
    }

    pub fn listen(stop: &Stop) {
        *lock(&LISTENS) = Some(stop.clone());
        PRESSED.store(false, Ordering::SeqCst);
        // SAFETY: the function stays there as long as the program.
        unsafe { SetConsoleCtrlHandler(Some(pressed), 1) };
    }

    pub fn stop_listening() {
        // SAFETY: as above.
        unsafe { SetConsoleCtrlHandler(Some(pressed), 0) };
        *lock(&LISTENS) = None;
    }

    /// On a thread that Windows makes for it.
    unsafe extern "system" fn pressed(kind: u32) -> BOOL {
        if kind != CTRL_C_EVENT && kind != CTRL_SHUTDOWN_EVENT || PRESSED.swap(true, Ordering::SeqCst) {
            return 0; // Windows ends the program.
        }
        let stop = lock(&LISTENS).clone();
        stop.map_or(0, |stop| {
            stop.stop();
            1
        })
    }
}

#[cfg(unix)]
mod unix {
    use std::io::{IsTerminal, PipeWriter, Read};
    use std::os::fd::AsRawFd;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

    use super::Stop;
    use crate::stop::lock;

    const SIGNALS: [i32; 2] = [libc::SIGINT, libc::SIGTERM];
    static LISTENS: Mutex<Option<PipeWriter>> = Mutex::new(None);
    static PRESSED: AtomicBool = AtomicBool::new(false);
    /// The end of the pipe above that a signal writes to.
    static BELL: AtomicI32 = AtomicI32::new(-1);

    pub fn is_terminal(what: &impl IsTerminal) -> bool {
        what.is_terminal()
    }

    pub fn width() -> Option<usize> {
        // SAFETY: all zeros is a size, and it outlives the call.
        let (known, size) = unsafe {
            let mut size: libc::winsize = std::mem::zeroed();
            (libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut size) == 0, size)
        };
        (known && size.ws_col > 0).then(|| usize::from(size.ws_col))
    }

    pub fn listen(stop: &Stop) {
        // Hardly anything is allowed inside of a signal, so it only rings, and a thread does the rest.
        let Ok((mut reader, writer)) = std::io::pipe() else { return };
        let stop = stop.clone();
        std::thread::spawn(move || {
            if matches!(reader.read(&mut [0]), Ok(1)) {
                stop.stop();
            }
        });
        BELL.store(writer.as_raw_fd(), Ordering::SeqCst);
        *lock(&LISTENS) = Some(writer);
        PRESSED.store(false, Ordering::SeqCst);
        for signal in SIGNALS {
            // SAFETY: the function does only what is allowed inside of a signal.
            unsafe { libc::signal(signal, pressed as *const () as libc::sighandler_t) };
        }
    }

    pub fn stop_listening() {
        for signal in SIGNALS {
            // SAFETY: this is how it was before.
            unsafe { libc::signal(signal, libc::SIG_DFL) };
        }
        BELL.store(-1, Ordering::SeqCst);
        *lock(&LISTENS) = None;
    }

    extern "C" fn pressed(signal: i32) {
        // SAFETY: all three may be called inside of a signal. After the second one the system ends the program.
        unsafe {
            if PRESSED.swap(true, Ordering::SeqCst) {
                libc::signal(signal, libc::SIG_DFL);
                libc::raise(signal);
            } else {
                libc::write(BELL.load(Ordering::SeqCst), [1u8].as_ptr().cast(), 1);
            }
        }
    }
}
