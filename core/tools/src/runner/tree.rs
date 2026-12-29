//! A program and everything it starts, ended together: when it is stopped, and when this program ends, however that
//! happens.

use std::io;
use std::process::{Child, Command};

#[cfg(windows)]
pub(super) use windows::Tree;

#[cfg(unix)]
pub(super) use unix::Tree;

#[cfg(windows)]
mod windows {
    use super::*;
    use std::os::windows::io::{AsHandle, AsRawHandle, FromRawHandle, OwnedHandle};
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::System::JobObjects::*;
    use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED, TerminateProcess};

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtResumeProcess(process: HANDLE) -> i32;
    }

    /// Windows ends everything in a job when its last handle is closed, and it closes the handles of a program that
    /// ends.
    pub(in crate::runner) struct Tree {
        job: Option<OwnedHandle>,
        process: OwnedHandle,
    }

    impl Tree {
        pub(in crate::runner) fn start(start: &mut Command) -> io::Result<(Child, Self)> {
            let job = job();
            // It must not start anything before it is in the job.
            let mut child = start.creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED).spawn()?;
            let process = match child.as_handle().try_clone_to_owned() {
                Ok(process) => process,
                Err(e) => {
                    _ = child.kill();
                    return Err(e);
                }
            };
            let job = job.filter(|job| {
                // SAFETY: both handles are open.
                unsafe { AssignProcessToJobObject(job.as_raw_handle(), process.as_raw_handle()) != 0 }
            });
            // SAFETY: the handle is open.
            if unsafe { NtResumeProcess(process.as_raw_handle()) } < 0 {
                _ = child.kill();
                return Err(io::Error::other("The program did not start."));
            }
            Ok((child, Self { job, process }))
        }

        pub(in crate::runner) fn kill(&self) {
            match &self.job {
                // SAFETY: the handle is open.
                Some(job) => unsafe { TerminateJobObject(job.as_raw_handle(), 1) },
                // SAFETY: the handle is open. One that has ended says no, which is fine.
                None => unsafe { TerminateProcess(self.process.as_raw_handle(), 1) },
            };
        }

        pub(in crate::runner) fn has_ended(&self) {}
    }

    fn job() -> Option<OwnedHandle> {
        // SAFETY: both may be null. The handle is new, and nobody else closes it.
        let job = unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return None;
            }
            OwnedHandle::from_raw_handle(job)
        };
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: the handle is open, and the size is that of what is given.
        let set = unsafe {
            SetInformationJobObject(
                job.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            )
        };
        (set != 0).then_some(job)
    }
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// Reads from a pipe that only this program holds. It closes when this program ends, however that happens, and then
    /// the group is ended. Linux could tell a child itself that its parent has gone, but not what the child started, and
    /// macOS could not.
    const GUARD: &str = r#"read -r _; kill -s KILL -- "-$1""#;

    pub(in crate::runner) struct Tree {
        group: i32,
        ended: AtomicBool,
        guard: std::sync::Mutex<Option<Child>>,
    }

    impl Tree {
        pub(in crate::runner) fn start(start: &mut Command) -> io::Result<(Child, Self)> {
            let child = start.process_group(0).spawn()?;
            let group = child.id() as i32;
            // In a group of its own too, so that Ctrl+C in a terminal does not end it first.
            let guard = Command::new("/bin/sh")
                .args(["-c", GUARD, "sh", &group.to_string()])
                .process_group(0)
                .current_dir("/")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            Ok((child, Self { group, ended: AtomicBool::new(false), guard: std::sync::Mutex::new(guard.ok()) }))
        }

        pub(in crate::runner) fn kill(&self) {
            // The number can belong to somebody else once it has ended.
            if !self.ended.load(Ordering::Acquire) {
                // SAFETY: only sends a signal.
                unsafe { libc::killpg(self.group, libc::SIGKILL) };
            }
        }

        /// Its number is free from now on.
        pub(in crate::runner) fn has_ended(&self) {
            self.ended.store(true, Ordering::Release);
            let guard = self.guard.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(mut guard) = guard {
                _ = guard.kill();
                _ = guard.wait();
            }
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            self.has_ended();
        }
    }
}
