//! A named pipe that only this person can use, and a named mutex that says whether a window is there. As .NET makes them
//! with `PipeOptions.CurrentUserOnly` and `new Mutex(false, name)`.

use odd_tools::{Error, Stop};
use std::fs::OpenOptions;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_PIPE_BUSY,
    ERROR_PIPE_CONNECTED, GetLastError, HANDLE, INVALID_HANDLE_VALUE, LocalFree, WAIT_OBJECT_0,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo, SDDL_REVISION_1,
    SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::{
    EqualSid, GetTokenInformation, OWNER_SECURITY_INFORMATION, PSID, SECURITY_ATTRIBUTES, TOKEN_OWNER, TOKEN_QUERY,
    TokenOwner,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX, ReadFile, SECURITY_IDENTIFICATION, SYNCHRONIZE, WriteFile,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
    PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, GetCurrentProcess, INFINITE, OpenMutexW, OpenProcessToken, SetEvent,
    WaitForMultipleObjects,
};

fn wide(text: &str) -> Vec<u16> {
    std::ffi::OsStr::new(text).encode_wide().chain([0]).collect()
}

/// Takes a handle that Windows has just made, or says why there is none.
fn own(handle: HANDLE) -> io::Result<OwnedHandle> {
    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: it is a good one, and nobody else has it.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

// ── Whether a window is there ────────────────────────────────

/// The mutex goes when the last program that has it ends, however it ends.
pub(super) struct Held(#[expect(dead_code, reason = "it only has to be there")] OwnedHandle);

pub(super) fn is_held(name: &str) -> bool {
    let name = wide(name);
    // SAFETY: the text ends with a zero and lives through the call.
    match own(unsafe { OpenMutexW(SYNCHRONIZE, 0, name.as_ptr()) }) {
        Ok(_) => true,
        // It is there, but of somebody with more rights.
        Err(e) => e.raw_os_error() == Some(ERROR_ACCESS_DENIED as i32),
    }
}

pub(super) fn hold(name: &str) -> io::Result<Option<Held>> {
    let name = wide(name);
    // SAFETY: the text ends with a zero and lives through the call. The error is read before anything else can set one.
    let (handle, error) = unsafe { (CreateMutexW(null(), 0, name.as_ptr()), GetLastError()) };
    if handle.is_null() {
        return if error == ERROR_ACCESS_DENIED { Ok(None) } else { Err(io::Error::from_raw_os_error(error as i32)) };
    }
    let handle = own(handle)?;
    Ok((error != ERROR_ALREADY_EXISTS).then_some(Held(handle)))
}

// ── Who may use the pipe ─────────────────────────────────────

/// Whoever owns what this program makes: the person, or the administrators when it was started as one.
struct Owner(Vec<u64>);

impl Owner {
    fn of_this_program() -> io::Result<Self> {
        let mut token = null_mut();
        // SAFETY: the place lives through the call, and the handle of this process is always valid.
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let token = own(token)?;
        // An SID has at most 68 bytes. As u64, so that the pointer in front of it stands where it has to.
        let mut room = vec![0u64; 32];
        let (mut used, length) = (0, (room.len() * 8) as u32);
        // SAFETY: there is as much room as `length` says.
        let told = unsafe {
            GetTokenInformation(token.as_raw_handle(), TokenOwner, room.as_mut_ptr().cast(), length, &mut used)
        };
        if told == 0 { Err(io::Error::last_os_error()) } else { Ok(Self(room)) }
    }

    fn sid(&self) -> PSID {
        // SAFETY: Windows has put a TOKEN_OWNER at the start, and there is more than enough room for one.
        unsafe { (*self.0.as_ptr().cast::<TOKEN_OWNER>()).Owner }
    }

    /// As a text such as "S-1-5-21-…".
    fn name(&self) -> io::Result<String> {
        let mut text = null_mut();
        // SAFETY: the SID lives in `self`, and Windows gives a text that ends with a zero.
        unsafe {
            if ConvertSidToStringSidW(self.sid(), &mut text) == 0 {
                return Err(io::Error::last_os_error());
            }
            let length = (0..).take_while(|&at| *text.add(at) != 0).count();
            let name = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
            LocalFree(text.cast());
            Ok(name)
        }
    }

    fn owns(&self, pipe: &OwnedHandle) -> io::Result<bool> {
        let (mut owner, mut about) = (null_mut(), null_mut());
        // SAFETY: the places live through the call. `owner` points into `about`, which goes only after the last look.
        unsafe {
            let error = GetSecurityInfo(
                pipe.as_raw_handle(),
                SE_KERNEL_OBJECT,
                OWNER_SECURITY_INFORMATION,
                &mut owner,
                null_mut(),
                null_mut(),
                null_mut(),
                &mut about,
            );
            if error != 0 {
                return Err(io::Error::from_raw_os_error(error as i32));
            }
            let is_same = !owner.is_null() && EqualSid(owner, self.sid()) != 0;
            LocalFree(about);
            Ok(is_same)
        }
    }
}

// ── The pipe ─────────────────────────────────────────────────

/// Where the command line knocks.
pub(super) struct Door {
    name: Vec<u16>,
    next: Option<Pipe>,
}

impl Door {
    pub fn new(name: &str) -> Self {
        Self { name: wide(&address(name)), next: None }
    }

    /// The next one that comes in.
    pub fn wait(&mut self, stop: &Stop) -> Result<Pipe, Error> {
        let pipe = match self.next.take() {
            Some(pipe) => pipe,
            None => self.make()?,
        };
        pipe.finish(None, stop, |overlapped| {
            // SAFETY: `finish` waits until Windows no longer needs what is given here.
            unsafe { ConnectNamedPipe(pipe.0.as_raw_handle(), overlapped) }
        })?;
        // Before this one is over, so that a second command right after the first always finds somebody.
        self.next = Some(self.make()?);
        Ok(pipe)
    }

    fn make(&self) -> io::Result<Pipe> {
        /// What `PipeAccessRights.FullControl` is.
        const ALL: u32 = 0x1F019F;
        let owner = Owner::of_this_program()?.name()?;
        let rights = wide(&format!("O:{owner}D:(A;;{ALL:#x};;;{owner})"));
        let mut about = null_mut();
        // SAFETY: every text ends with a zero and lives through the calls, and `about` is freed only after the last one.
        unsafe {
            let made = ConvertStringSecurityDescriptorToSecurityDescriptorW(
                rights.as_ptr(),
                SDDL_REVISION_1,
                &mut about,
                null_mut(),
            );
            if made == 0 {
                return Err(io::Error::last_os_error());
            }
            let security = SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: about,
                bInheritHandle: 0,
            };
            let pipe = own(CreateNamedPipeW(
                self.name.as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                0,
                0,
                0,
                &security,
            ));
            LocalFree(about);
            pipe.map(Pipe)
        }
    }
}

fn address(name: &str) -> String {
    format!(r"\\.\pipe\{name}")
}

fn new_event() -> io::Result<OwnedHandle> {
    // SAFETY: Windows takes null for what nobody wants to say.
    own(unsafe { CreateEventW(null(), 1, 0, null()) })
}

pub(super) struct Pipe(OwnedHandle);

impl Pipe {
    pub fn connect(name: &str, until: Instant, stop: &Stop) -> Result<Self, Error> {
        let mut open = OpenOptions::new();
        open.read(true).write(true).share_mode(0).custom_flags(FILE_FLAG_OVERLAPPED);
        // Whoever is on the other side can see who asks, but not act for them.
        open.security_qos_flags(SECURITY_IDENTIFICATION);
        let pipe = loop {
            stop.check()?;
            match open.open(address(name)) {
                Ok(pipe) => break OwnedHandle::from(pipe),
                // The window has only just begun, or talks to somebody else.
                Err(e) if e.kind() == io::ErrorKind::NotFound || is(&e, ERROR_PIPE_BUSY) => {
                    if Instant::now() >= until {
                        return Err(io::Error::from(io::ErrorKind::TimedOut).into());
                    }
                    stop.wait(Duration::from_millis(5));
                }
                Err(e) => return Err(e.into()),
            }
        };
        if !Owner::of_this_program()?.owns(&pipe)? {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied).into());
        }
        Ok(Self(pipe))
    }

    /// How many bytes came. 0 when the other side has closed it.
    pub fn read(&mut self, to: &mut [u8], until: Instant, stop: &Stop) -> Result<usize, Error> {
        let length = u32::try_from(to.len()).unwrap_or(u32::MAX);
        let read = self.finish(Some(until), stop, |overlapped| {
            // SAFETY: `to` has this length, and `finish` waits until Windows no longer needs it.
            unsafe { ReadFile(self.0.as_raw_handle(), to.as_mut_ptr(), length, null_mut(), overlapped) }
        });
        match read {
            Err(Error::Io(e)) if is(&e, ERROR_BROKEN_PIPE) => Ok(0),
            read => read,
        }
    }

    pub fn write_all(&mut self, mut what: &[u8], until: Instant, stop: &Stop) -> Result<(), Error> {
        while !what.is_empty() {
            let length = u32::try_from(what.len()).unwrap_or(u32::MAX);
            let written = self.finish(Some(until), stop, |overlapped| {
                // SAFETY: `what` has this length, and `finish` waits until Windows no longer needs it.
                unsafe { WriteFile(self.0.as_raw_handle(), what.as_ptr(), length, null_mut(), overlapped) }
            })?;
            what = &what[written..];
        }
        Ok(())
    }

    /// Begins something and waits for its end, or takes it back. After this Windows needs nothing of it any more.
    fn finish(
        &self,
        until: Option<Instant>,
        stop: &Stop,
        begin: impl FnOnce(*mut OVERLAPPED) -> i32,
    ) -> Result<usize, Error> {
        stop.check()?;
        let (done, stopped) = (new_event()?, Arc::new(new_event()?));
        let mut overlapped = OVERLAPPED { hEvent: done.as_raw_handle(), ..Default::default() };
        // SAFETY: only reads a number of this thread.
        let error = if begin(&mut overlapped) == 0 { unsafe { GetLastError() } } else { 0 };
        match error {
            0 | ERROR_IO_PENDING => {}
            ERROR_PIPE_CONNECTED => return Ok(0),
            error => return Err(io::Error::from_raw_os_error(error as i32).into()),
        }

        let of_stop = stopped.clone();
        let _on_stop = stop.on_stop(move || {
            // SAFETY: the event is there as long as this is.
            unsafe { SetEvent(of_stop.as_raw_handle()) };
        });
        let left = until.map_or(INFINITE, |until| {
            let left = until.saturating_duration_since(Instant::now()).as_millis();
            u32::try_from(left).unwrap_or(INFINITE - 1)
        });
        let both = [done.as_raw_handle(), stopped.as_raw_handle()];
        let mut count = 0;
        // SAFETY: both events are there, `overlapped` stays in its place, and the last call returns only when it is over.
        let (in_time, good) = unsafe {
            let in_time = WaitForMultipleObjects(2, both.as_ptr(), 0, left) == WAIT_OBJECT_0;
            if !in_time {
                CancelIoEx(self.0.as_raw_handle(), &overlapped);
            }
            (in_time, GetOverlappedResult(self.0.as_raw_handle(), &overlapped, &mut count, 1) != 0)
        };
        if good {
            return Ok(count as usize);
        }
        let e = io::Error::last_os_error();
        stop.check()?;
        Err(if in_time { e } else { io::ErrorKind::TimedOut.into() }.into())
    }
}

fn is(e: &io::Error, code: u32) -> bool {
    e.raw_os_error() == Some(code as i32)
}
