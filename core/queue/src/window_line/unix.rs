//! What .NET makes of a named pipe and a named mutex here: a socket in the folder for temporary files, and a file in
//! /tmp/.dotnet that is locked as long as somebody has it.

use odd_tools::{Error, Stop};
use std::fs::{self, DirBuilder, File, OpenOptions, Permissions, TryLockError};
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

// ── Whether a window is there ────────────────────────────────

const SHARED: &str = "/tmp/.dotnet/shm";

pub(super) struct Held {
    file: File,
    path: PathBuf,
}

fn place(name: &str) -> PathBuf {
    Path::new(SHARED).join("global").join(name)
}

/// .NET takes this one while it makes such a file or takes it away.
fn turn() -> io::Result<File> {
    let turn = File::open(SHARED)?;
    turn.lock()?;
    Ok(turn)
}

fn open(path: &Path, create: bool) -> io::Result<File> {
    let mut open = OpenOptions::new();
    // Nobody can put a link in its place.
    open.read(true).write(true).create(create).truncate(false).mode(0o666).custom_flags(libc::O_NOFOLLOW);
    open.open(path)
}

pub(super) fn is_held(name: &str) -> bool {
    let Ok(_turn) = turn() else { return false };
    open(&place(name), false).is_ok_and(|file| matches!(file.try_lock(), Err(TryLockError::WouldBlock)))
}

pub(super) fn hold(name: &str) -> io::Result<Option<Held>> {
    let path = place(name);
    if let Some(folder) = path.parent() {
        DirBuilder::new().recursive(true).mode(0o777).create(folder)?;
        // Every person uses the same folders. Only who made them can say so.
        for folder in ["/tmp/.dotnet", SHARED].map(Path::new).into_iter().chain([folder]) {
            _ = fs::set_permissions(folder, Permissions::from_mode(0o777));
        }
    }
    let _turn = turn()?;
    let file = open(&path, true)?;
    match file.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Ok(None),
        Err(TryLockError::Error(e)) => return Err(e),
    }
    _ = file.set_permissions(Permissions::from_mode(0o666));
    // Its kind (0 for a mutex), the version of that, and one page of zeros in all.
    // SAFETY: only reads a number of the system.
    let page = u64::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).unwrap_or(4096);
    file.set_len(0)?;
    file.set_len(page)?;
    (&file).write_all(&[0, 1])?;
    file.lock_shared()?;
    Ok(Some(Held { file, path }))
}

impl Drop for Held {
    fn drop(&mut self) {
        let _turn = turn();
        // The last one takes it away.
        if self.file.try_lock().is_ok() {
            _ = fs::remove_file(&self.path);
        }
    }
}

// ── The pipe ─────────────────────────────────────────────────

fn address(name: &str) -> PathBuf {
    let folder = std::env::var_os("TMPDIR").filter(|folder| !folder.is_empty()).unwrap_or_else(|| "/tmp".into());
    Path::new(&folder).join(format!("CoreFxPipe_{name}"))
}

/// Where the command line knocks.
pub(super) struct Door {
    path: PathBuf,
    socket: Option<UnixListener>,
}

impl Door {
    pub fn new(name: &str) -> Self {
        Self { path: address(name), socket: None }
    }

    /// The next one that comes in.
    pub fn wait(&mut self, stop: &Stop) -> Result<Pipe, Error> {
        let socket = match self.socket.take() {
            Some(socket) => socket,
            None => {
                // One of a window that was ended by force. Only one window is there at a time.
                _ = fs::remove_file(&self.path);
                let socket = UnixListener::bind(&self.path)?;
                fs::set_permissions(&self.path, Permissions::from_mode(0o600))?;
                socket
            }
        };
        let socket = self.socket.insert(socket);
        // Nothing else wakes up who waits here. Not through the path: something can have taken that away.
        let (ours, theirs) = UnixStream::pair()?;
        let _on_stop = stop.on_stop(move || drop(theirs));
        let mut both =
            [socket.as_raw_fd(), ours.as_raw_fd()].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
        // SAFETY: both places live through the call, and so do the two that are waited for.
        while unsafe { libc::poll(both.as_mut_ptr(), 2, -1) } < 0 {
            let e = io::Error::last_os_error();
            if e.kind() != io::ErrorKind::Interrupted {
                return Err(e.into());
            }
        }
        stop.check()?;
        let (pipe, _) = socket.accept()?;
        Ok(Pipe(checked(pipe)?))
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        if self.socket.is_some() {
            _ = fs::remove_file(&self.path);
        }
    }
}

/// Only the same person.
fn checked(pipe: UnixStream) -> io::Result<UnixStream> {
    // SAFETY: only reads a number of this program.
    if other_side(&pipe)? == unsafe { libc::geteuid() } {
        Ok(pipe)
    } else {
        Err(io::ErrorKind::PermissionDenied.into())
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn other_side(pipe: &UnixStream) -> io::Result<libc::uid_t> {
    let mut who = libc::ucred { pid: 0, uid: libc::uid_t::MAX, gid: 0 };
    let mut length = size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: there is as much room as `length` says.
    let failed = unsafe {
        libc::getsockopt(pipe.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&raw mut who).cast(), &mut length)
    };
    if failed != 0 { Err(io::Error::last_os_error()) } else { Ok(who.uid) }
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn other_side(pipe: &UnixStream) -> io::Result<libc::uid_t> {
    let (mut user, mut group) = (libc::uid_t::MAX, 0);
    // SAFETY: both places live through the call.
    let failed = unsafe { libc::getpeereid(pipe.as_raw_fd(), &mut user, &mut group) };
    if failed != 0 { Err(io::Error::last_os_error()) } else { Ok(user) }
}

pub(super) struct Pipe(UnixStream);

impl Pipe {
    pub fn connect(name: &str, until: Instant, stop: &Stop) -> Result<Self, Error> {
        loop {
            stop.check()?;
            match UnixStream::connect(address(name)) {
                Ok(pipe) => return Ok(Self(checked(pipe)?)),
                // The window has only just begun.
                Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused) => {
                    if Instant::now() >= until {
                        return Err(io::Error::from(io::ErrorKind::TimedOut).into());
                    }
                    stop.wait(Duration::from_millis(5));
                }
                Err(e) => return Err(e.into()),
            }
        }
    }

    /// How many bytes came. 0 when the other side has closed it.
    pub fn read(&mut self, to: &mut [u8], until: Instant, stop: &Stop) -> Result<usize, Error> {
        self.finish(until, stop, |pipe| pipe.read(to))
    }

    pub fn write_all(&mut self, mut what: &[u8], until: Instant, stop: &Stop) -> Result<(), Error> {
        while !what.is_empty() {
            match self.finish(until, stop, |pipe| pipe.write(what))? {
                0 => return Err(io::Error::from(io::ErrorKind::WriteZero).into()),
                written => what = &what[written..],
            }
        }
        Ok(())
    }

    fn finish(
        &mut self,
        until: Instant,
        stop: &Stop,
        run: impl FnOnce(&mut UnixStream) -> io::Result<usize>,
    ) -> Result<usize, Error> {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::Error::from(io::ErrorKind::TimedOut).into());
        }
        for set in [self.0.set_read_timeout(Some(left)), self.0.set_write_timeout(Some(left))] {
            match set {
                // What macOS says when the other side has closed already. Then nothing waits any more.
                Err(e) if e.kind() == io::ErrorKind::InvalidInput => {}
                set => set?,
            }
        }
        let of_stop = self.0.try_clone()?;
        let _on_stop = stop.on_stop(move || _ = of_stop.shutdown(Shutdown::Both));
        let done = run(&mut self.0);
        stop.check()?;
        done.map_err(|e| if e.kind() == io::ErrorKind::WouldBlock { io::ErrorKind::TimedOut.into() } else { e }.into())
    }
}
