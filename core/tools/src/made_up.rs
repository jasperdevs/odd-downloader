//! Stand-ins for tests: a web of our own, programs that only answer, and a clock that does not wait.

use crate::{Clock, Error, RunResult, Runner, Stop, Tool, Web, unpack};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A web of our own: answers by address.
#[derive(Default)]
pub struct FakeWeb {
    files: Mutex<HashMap<String, Vec<u8>>>,
    redirects: Mutex<HashMap<String, String>>,
    asked: Mutex<Vec<String>>,
}

impl FakeWeb {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn put(&self, address: impl Into<String>, bytes: impl Into<Vec<u8>>) {
        lock(&self.files).insert(address.into(), bytes.into());
    }

    pub fn put_redirect(&self, address: impl Into<String>, to: impl Into<String>) {
        lock(&self.redirects).insert(address.into(), to.into());
    }

    /// The addresses of files somebody wanted, in this order.
    pub fn asked(&self) -> Vec<String> {
        lock(&self.asked).clone()
    }

    fn get(&self, address: &str) -> Result<Vec<u8>, Error> {
        lock(&self.asked).push(address.to_owned());
        lock(&self.files).get(address).cloned().ok_or_else(|| Error::Web(format!("404 {address}")))
    }
}

impl Web for FakeWeb {
    fn redirect(&self, address: &str, _stop: &Stop) -> Result<String, Error> {
        lock(&self.redirects).get(address).cloned().ok_or_else(|| Error::Web("No network".into()))
    }

    fn bytes(&self, address: &str, _stop: &Stop) -> Result<Vec<u8>, Error> {
        self.get(address)
    }

    fn save(
        &self,
        address: &str,
        path: &Path,
        _progress: &dyn Fn(u64, Option<u64>),
        _stop: &Stop,
    ) -> Result<(), Error> {
        Ok(std::fs::write(path, self.get(address)?)?)
    }
}

type Answer = dyn Fn(&Path, &[String], Option<&dyn Fn(&str)>, &Stop) -> Result<RunResult, Error> + Send + Sync;

/// Programs that only answer. The test says what.
pub struct FakeRunner {
    answer: Box<Answer>,
    /// What is in a finished file is only asked when nobody said it. Most tests do not care, and get "{}".
    pub sees_probes: bool,
}

impl FakeRunner {
    pub fn new(
        answer: impl Fn(&Path, &[String], Option<&dyn Fn(&str)>, &Stop) -> Result<RunResult, Error> + Send + Sync + 'static,
    ) -> Self {
        Self { answer: Box::new(answer), sees_probes: false }
    }

    pub fn good(lines: &[&str]) -> RunResult {
        RunResult { exit_code: 0, output: lines.iter().map(|&l| l.into()).collect(), errors: vec![] }
    }

    pub fn bad(errors: &[&str]) -> RunResult {
        RunResult { exit_code: 1, output: vec![], errors: errors.iter().map(|&l| l.into()).collect() }
    }
}

impl Runner for FakeRunner {
    fn run(
        &self,
        program: &Path,
        arguments: &[String],
        on_output: Option<&dyn Fn(&str)>,
        stop: &Stop,
        _keep_output: bool,
    ) -> Result<RunResult, Error> {
        // The Mac unpacks with its own program. Here we do it.
        if program == Path::new("/usr/bin/ditto") {
            unpack::unpack(Path::new(&arguments[2]), Path::new(&arguments[3]), Tool::Deno, stop)?;
            return Ok(Self::good(&[]));
        }
        let name = program.file_name().unwrap_or_default().to_string_lossy();
        if !self.sees_probes && name.starts_with("ffprobe") {
            return Ok(Self::good(&["{}"]));
        }
        (self.answer)(program, arguments, on_output, stop)
    }
}

/// Waiting takes no time.
pub struct QuickClock;

impl Clock for QuickClock {
    fn wait(&self, _how_long: Duration, stop: &Stop) -> Result<(), Error> {
        if stop.wait(Duration::from_millis(1)) { Err(Error::Stopped) } else { Ok(()) }
    }
}

/// A new folder that goes away with this.
pub struct TemporaryFolder(PathBuf);

impl TemporaryFolder {
    #[expect(clippy::new_without_default, reason = "it makes a folder")]
    pub fn new() -> Self {
        let path = std::env::temp_dir().join(format!("odd-downloader-test-{}", crate::safe_file::random()));
        std::fs::create_dir_all(&path).expect("a folder for the test");
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TemporaryFolder {
    fn drop(&mut self) {
        // A program that has just ended can hold its files for a moment.
        for _ in 0..20 {
            if std::fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// A package with these files in it.
pub fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default()).expect("a file in the package");
        zip.write_all(bytes).expect("a file in the package");
    }
    zip.finish().expect("a package").into_inner()
}
