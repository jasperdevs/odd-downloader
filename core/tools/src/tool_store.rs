use crate::unpack::unpack;
use crate::{Clock, Error, Runner, Stop, SystemClock, Tool, ToolFile, ToolRelease, ToolSources, Web, clock, safe_file};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError, RwLock};
use std::time::{Duration, SystemTime};

/// What is known about one helper. Written next to it as state.json. What an older version did not write gets its
/// usual value.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ToolState {
    pub current: Option<String>,
    /// The version before, kept until the new one has proved itself and after that until the next.
    pub previous: Option<String>,
    /// True once the current version has done real work.
    pub proven: bool,
    /// Versions that were tried and did not work here. They are not fetched again.
    #[serde(deserialize_with = "read_list")]
    pub bad: Vec<String>,
    #[serde(serialize_with = "write_time", deserialize_with = "read_time")]
    pub checked_at: Option<SystemTime>,
    #[serde(serialize_with = "write_time", deserialize_with = "read_time")]
    pub installed_at: Option<SystemTime>,
}

fn read_list<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<String>, D::Error> {
    Ok(Option::deserialize(from)?.unwrap_or_default())
}

fn write_time<S: Serializer>(time: &Option<SystemTime>, to: S) -> Result<S::Ok, S::Error> {
    time.map(clock::write).serialize(to)
}

fn read_time<'de, D: Deserializer<'de>>(from: D) -> Result<Option<SystemTime>, D::Error> {
    let text = Option::<String>::deserialize(from)?;
    text.map(|t| clock::read(&t).ok_or_else(|| serde::de::Error::custom("Not a time."))).transpose()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolProgress {
    pub tool: Tool,
    pub bytes: u64,
    pub total: Option<u64>,
    pub unpacking: bool,
}

/// Gets a helper that is missing.
pub type Supply = Arc<dyn Fn(Tool, &Stop) -> Result<(), Error> + Send + Sync>;
type Listener = Arc<dyn Fn(Tool) + Send + Sync>;

/// Keeps the helpers: each version in its own folder, checked before it is unpacked and tried before it is used.
/// The one that worked last stays until a newer one has worked.
pub struct ToolStore {
    folder: PathBuf,
    sources: ToolSources,
    web: Arc<dyn Web>,
    runner: Arc<dyn Runner>,
    clock: Arc<dyn Clock>,
    turns: [Turn; Tool::ALL.len()],
    files: Mutex<()>,
    supply: RwLock<Option<Supply>>,
    changed: RwLock<Vec<Listener>>,
}

impl ToolStore {
    pub fn new(folder: impl Into<PathBuf>, sources: ToolSources, web: Arc<dyn Web>, runner: Arc<dyn Runner>) -> Self {
        Self {
            folder: folder.into(),
            sources,
            web,
            runner,
            clock: Arc::new(SystemClock),
            turns: Default::default(),
            files: Mutex::new(()),
            supply: RwLock::default(),
            changed: RwLock::default(),
        }
    }

    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Calls this on any thread when a helper was installed, updated or put back.
    pub fn on_changed(&self, listener: impl Fn(Tool) + Send + Sync + 'static) {
        self.changed.write().unwrap_or_else(PoisonError::into_inner).push(Arc::new(listener));
    }

    fn tell_changed(&self, tool: Tool) {
        // Not while it is locked: a listener may ask for something here.
        let all = self.changed.read().unwrap_or_else(PoisonError::into_inner).clone();
        for listener in all {
            listener(tool);
        }
    }

    /// Who gets a helper that is missing, for those who ask first. Without it, [`Self::need`] does it at once.
    pub fn set_supply(&self, supply: Option<Supply>) {
        *self.supply.write().unwrap_or_else(PoisonError::into_inner) = supply;
    }

    pub fn state(&self, tool: Tool) -> ToolState {
        let _one = self.files.lock().unwrap_or_else(PoisonError::into_inner);
        let path = self.state_path(tool);
        for turn in 1.. {
            match fs::read(&path) {
                Ok(text) => {
                    let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&text);
                    return serde_json::from_slice::<Option<ToolState>>(text).ok().flatten().unwrap_or_default();
                }
                Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => break,
                // The window or a command line may be writing it right now.
                Err(_) if turn < 10 => std::thread::sleep(Duration::from_millis(10)),
                Err(_) => break,
            }
        }
        ToolState::default()
    }

    /// The program to start, or None when it is not there.
    pub fn program(&self, tool: Tool) -> Option<PathBuf> {
        self.find_version(tool, self.state(tool).current.as_deref())
    }

    pub fn is_ready(&self, tool: Tool) -> bool {
        self.program(tool).is_some()
    }

    /// True when it is time to look for a new version again.
    pub fn is_due(&self, tool: Tool) -> bool {
        let state = self.state(tool);
        if state.current.is_none() {
            return true;
        }
        // Sites change every week, so yt-dlp is looked at every day. The others hardly matter by the month.
        let hours = match tool {
            Tool::YtDlp => 20,
            Tool::Deno => 14 * 24,
            Tool::Ffmpeg => 90 * 24,
        };
        let since = state.checked_at.and_then(|last| self.clock.now().duration_since(last).ok());
        // A time that is still to come is wrong.
        since.is_none_or(|since| since > Duration::from_secs(hours * 3600))
    }

    /// Makes sure the helper is there. Looks nowhere when it already is.
    pub fn need(&self, tool: Tool, progress: &dyn Fn(ToolProgress), stop: &Stop) -> Result<PathBuf, Error> {
        if let Some(ready) = self.program(tool) {
            return Ok(ready);
        }
        let supply = self.supply.read().unwrap_or_else(PoisonError::into_inner).clone();
        match supply {
            Some(supply) => supply(tool, stop)?,
            None => _ = self.get(tool, false, progress, stop, true)?,
        }
        self.program(tool).ok_or_else(|| Error::tool(format!("{tool:?} is not there after it was installed.")))
    }

    /// Gets the newest version. Returns true when there was one and it works.
    pub fn update(&self, tool: Tool, daily: bool, progress: &dyn Fn(ToolProgress), stop: &Stop) -> Result<bool, Error> {
        self.get(tool, daily, progress, stop, false)
    }

    /// The same, but does nothing when there is one by the time it is its turn.
    pub fn install_if_missing(&self, tool: Tool, progress: &dyn Fn(ToolProgress), stop: &Stop) -> Result<bool, Error> {
        self.get(tool, false, progress, stop, true)
    }

    fn get(
        &self,
        tool: Tool,
        daily: bool,
        progress: &dyn Fn(ToolProgress),
        stop: &Stop,
        only_if_missing: bool,
    ) -> Result<bool, Error> {
        let _turn = self.turns[tool as usize].take(stop)?;
        let _alone = self.lock(tool, stop)?;
        if only_if_missing && self.is_ready(tool) {
            return Ok(false);
        }

        let release = self.sources.latest(tool, daily, stop)?;
        let version = release.version.clone();
        let state = self.state(tool);
        // The one that is there and works.
        let installed = state.current.clone().filter(|c| self.find_version(tool, Some(c)).is_some());
        if let Some(current) = &installed
            && (version == *current || state.bad.contains(&version) || is_older(tool, &version, current))
        {
            self.save(tool, &ToolState { checked_at: Some(self.clock.now()), ..state })?;
            return Ok(false);
        }

        let made = self.install(&release, progress, stop)?;
        if let Err(e) = self.try_it(tool, &made, stop) {
            if e.is_stopped() {
                return Err(e);
            }
            delete_folder(&self.version_folder(tool, &version)?);
            // The first one has nothing to fall back to, and may work the next time.
            if installed.is_some() {
                let bad = with_bad(&state.bad, &version);
                self.save(tool, &ToolState { bad, checked_at: Some(self.clock.now()), ..state })?;
            }
            let message = format!("{tool:?} {version} does not start here.");
            return Err(Error::Tool { message, inner: Some(e.to_string()) });
        }

        let now = Some(self.clock.now());
        let previous = match installed {
            // One that never worked is not worth going back to.
            Some(_) if !state.proven && state.previous.is_some() => state.previous,
            installed => installed,
        };
        let state = ToolState {
            current: Some(version),
            previous,
            proven: false,
            bad: state.bad,
            checked_at: now,
            installed_at: now,
        };
        self.save(tool, &state)?;
        self.clean_up(tool);
        self.tell_changed(tool);
        Ok(true)
    }

    /// The window and a command line can want the same helper at the same moment. The second one waits, and then has it.
    /// The system lets go of the file when a program ends, however it ends.
    fn lock(&self, tool: Tool, stop: &Stop) -> Result<File, Error> {
        let home = self.folder.join(tool.folder());
        fs::create_dir_all(&home)?;
        let path = home.join("installing");
        loop {
            if let Some(file) = lock_file(&path)? {
                return Ok(file);
            }
            if stop.wait(Duration::from_millis(200)) {
                return Err(Error::Stopped);
            }
        }
    }

    /// The current version has done its work, so it is the one to go back to from now on.
    pub fn prove(&self, tool: Tool) -> Result<(), Error> {
        let state = self.state(tool);
        if state.current.is_some() && !state.proven {
            self.save(tool, &ToolState { proven: true, ..state })?;
        }
        Ok(())
    }

    pub fn can_go_back(&self, tool: Tool) -> bool {
        self.previous_program(tool).is_some()
    }

    /// The program of the version before, to see whether that one still works.
    pub fn previous_program(&self, tool: Tool) -> Option<PathBuf> {
        self.find_version(tool, self.state(tool).previous.as_deref())
    }

    /// Goes back to the version before, and does not take the current one again.
    pub fn go_back(&self, tool: Tool) -> Result<bool, Error> {
        let state = self.state(tool);
        if self.find_version(tool, state.previous.as_deref()).is_none() {
            return Ok(false);
        }
        let bad = match &state.current {
            Some(current) => with_bad(&state.bad, current),
            None => state.bad,
        };
        let installed_at = Some(self.clock.now());
        let checked_at = state.checked_at;
        self.save(
            tool,
            &ToolState { current: state.previous, previous: None, proven: true, bad, checked_at, installed_at },
        )?;
        self.tell_changed(tool);
        Ok(true)
    }

    fn install(&self, release: &ToolRelease, progress: &dyn Fn(ToolProgress), stop: &Stop) -> Result<PathBuf, Error> {
        let tool = release.tool;
        let target = self.version_folder(tool, &release.version)?;
        let work = Work(self.folder.join(tool.folder()).join(format!("new-{}", &safe_file::random()[..8])));
        let unpacked = work.0.join("files");
        fs::create_dir_all(&unpacked)?;
        let mut before = 0;
        for (i, file) in release.files.iter().enumerate() {
            let package = work.0.join(format!("package{i}.zip"));
            let tell = |done, total: Option<u64>| {
                progress(ToolProgress {
                    tool,
                    bytes: before + done,
                    total: total.map(|t| before + t),
                    unpacking: false,
                });
            };
            self.save_checked(file, &package, &tell, stop)?;
            before += fs::metadata(&package)?.len();
            progress(ToolProgress { tool, bytes: before, total: Some(before), unpacking: true });
            self.unpack(&package, &unpacked, tool, stop)?;
            fs::remove_file(&package)?;
        }

        if find(tool, &unpacked).is_none() {
            return Err(Error::tool(format!("{tool:?} {} does not have the program in it.", release.version)));
        }
        delete_folder(&target);
        move_folder(&unpacked, &target, stop)?;
        find(tool, &target).ok_or_else(|| Error::tool(format!("{tool:?} is not there after it was installed.")))
    }

    fn save_checked(
        &self,
        file: &ToolFile,
        path: &Path,
        progress: &dyn Fn(u64, Option<u64>),
        stop: &Stop,
    ) -> Result<(), Error> {
        if !file.address.starts_with("https://") {
            return Err(Error::tool(format!("Not HTTPS: {}", file.address)));
        }
        let get = || {
            self.web.save(&file.address, path, progress, stop)?;
            if hash_of_file(path, stop)?.eq_ignore_ascii_case(&file.hash) {
                return Ok(());
            }
            Err(Error::tool(format!("The download does not match its checksum: {}", file.address)))
        };
        for turn in 1..3 {
            match get() {
                Err(Error::Web(_) | Error::Tool { .. }) if !stop.is_stopped() => {
                    self.clock.wait(Duration::from_secs(turn * 2), stop)?;
                }
                end => return end,
            }
        }
        get()
    }

    fn unpack(&self, package: &Path, target: &Path, tool: Tool, stop: &Stop) -> Result<(), Error> {
        if cfg!(target_vendor = "apple") {
            // The Mac's own tool keeps the links inside a framework.
            let text = |path: &Path| path.to_string_lossy().into_owned();
            let arguments = ["-x".into(), "-k".into(), text(package), text(target)];
            let result = self.runner.run(Path::new("/usr/bin/ditto"), &arguments, None, stop, true)?;
            if result.exit_code != 0 {
                return Err(Error::tool(format!("ditto: {}", result.errors.join(" "))));
            }
        } else {
            unpack(package, target, tool, stop)?;
        }
        #[cfg(unix)]
        make_runnable(tool, target)?;
        Ok(())
    }

    fn try_it(&self, tool: Tool, program: &Path, stop: &Stop) -> Result<(), Error> {
        let question: &[&str] = match tool {
            Tool::YtDlp => &["--ignore-config", "--version"],
            Tool::Ffmpeg => &["-version"],
            Tool::Deno => &["--version"],
        };
        let question: Vec<_> = question.iter().map(|&q| q.to_owned()).collect();
        // The first start is slow on a Mac and with a virus scanner, which both read every file.
        let limit = stop.within(Duration::from_secs(180));
        let result = match self.runner.run(program, &question, None, &limit, true) {
            Err(Error::Stopped) if !stop.is_stopped() => {
                return Err(Error::tool(format!("{} did not answer.", program.display())));
            }
            result => result?,
        };
        if result.exit_code != 0 || result.output.is_empty() {
            let last = &result.errors[result.errors.len().saturating_sub(3)..];
            let message = format!("{} ended with {}: {}", program.display(), result.exit_code, last.join(" "));
            return Err(Error::tool(message));
        }
        Ok(())
    }

    /// Removes versions nobody needs any more, and leftovers of an install that was cut off.
    fn clean_up(&self, tool: Tool) {
        let state = self.state(tool);
        let Ok(places) = fs::read_dir(self.folder.join(tool.folder())) else { return };
        for place in places.flatten().filter(|p| p.path().is_dir()) {
            let name = place.file_name();
            if ![&state.current, &state.previous].into_iter().flatten().any(|v| name == v.as_str()) {
                delete_folder(&place.path());
            }
        }
    }

    fn version_folder(&self, tool: Tool, version: &str) -> Result<PathBuf, Error> {
        Ok(self.folder.join(tool.folder()).join(safe_version(version)?))
    }

    fn find_version(&self, tool: Tool, version: Option<&str>) -> Option<PathBuf> {
        find(tool, &self.version_folder(tool, version?).ok()?)
    }

    fn state_path(&self, tool: Tool) -> PathBuf {
        self.folder.join(tool.folder()).join("state.json")
    }

    fn save(&self, tool: Tool, state: &ToolState) -> Result<(), Error> {
        let mut text = serde_json::to_string_pretty(state).map_err(io::Error::from)?;
        // As .NET writes it. Inside of a text there is never a real new line.
        if cfg!(windows) {
            text = text.replace('\n', "\r\n");
        }
        let _one = self.files.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(safe_file::write_text(&self.state_path(tool), &text)?)
    }
}

/// Lets one at a time do something, and the others wait or stop waiting.
#[derive(Default)]
struct Turn {
    taken: Mutex<bool>,
    free: Condvar,
}

struct Taken<'a>(&'a Turn);

impl Turn {
    fn take(&self, stop: &Stop) -> Result<Taken<'_>, Error> {
        let mut taken = self.taken.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            stop.check()?;
            if !*taken {
                *taken = true;
                return Ok(Taken(self));
            }
            let waited = self.free.wait_timeout(taken, Duration::from_millis(50));
            taken = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
    }
}

impl Drop for Taken<'_> {
    fn drop(&mut self) {
        *self.0.taken.lock().unwrap_or_else(PoisonError::into_inner) = false;
        self.0.free.notify_one();
    }
}

/// The folder of an install, which goes away however it ends.
struct Work(PathBuf);

impl Drop for Work {
    fn drop(&mut self) {
        delete_folder(&self.0);
    }
}

/// None when somebody else has it. It works together with the lock that .NET takes.
#[cfg(windows)]
fn lock_file(path: &Path) -> io::Result<Option<File>> {
    use std::os::windows::fs::OpenOptionsExt;
    match OpenOptions::new().read(true).write(true).create(true).truncate(false).share_mode(0).open(path) {
        Ok(file) => Ok(Some(file)),
        // ERROR_SHARING_VIOLATION and ERROR_LOCK_VIOLATION.
        Err(e) if matches!(e.raw_os_error(), Some(32 | 33)) => Ok(None),
        Err(e) => Err(e),
    }
}

#[cfg(unix)]
fn lock_file(path: &Path) -> io::Result<Option<File>> {
    let file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)?;
    match file.try_lock() {
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        // A disk that knows no locks is used without one, as in .NET.
        _ => Ok(Some(file)),
    }
}

fn hash_of_file(path: &Path, stop: &Stop) -> Result<String, Error> {
    let mut file = File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 1 << 18];
    loop {
        stop.check()?;
        let read = file.read(&mut buffer)?;
        if read == 0 {
            return Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect());
        }
        hash.update(&buffer[..read]);
    }
}

/// A virus scanner that is still reading the new files keeps the folder from being renamed for a moment.
fn move_folder(from: &Path, to: &Path, stop: &Stop) -> Result<(), Error> {
    for turn in 1..12 {
        // .NET never moves over something that is there, not even over an empty folder.
        let moved = if to.exists() { Err(io::ErrorKind::AlreadyExists.into()) } else { fs::rename(from, to) };
        if moved.is_ok() {
            return Ok(());
        }
        if stop.wait(Duration::from_millis(250 * turn)) {
            return Err(Error::Stopped);
        }
    }
    Ok(fs::rename(from, to)?)
}

#[cfg(unix)]
fn make_runnable(tool: Tool, target: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if let Some(program) = find(tool, target) {
        fs::set_permissions(program, fs::Permissions::from_mode(0o755))?;
    }
    if tool == Tool::Ffmpeg {
        for file in fs::read_dir(target)?.flatten() {
            if file.file_name().to_string_lossy().starts_with("ff") && file.path().is_file() {
                fs::set_permissions(file.path(), fs::Permissions::from_mode(0o700))?;
            }
        }
    }
    Ok(())
}

fn find(tool: Tool, place: &Path) -> Option<PathBuf> {
    let names: &[&str] = match tool {
        Tool::YtDlp => &[
            "yt-dlp.exe",
            "yt-dlp_x86.exe",
            "yt-dlp_arm64.exe",
            "yt-dlp_macos",
            "yt-dlp_linux",
            "yt-dlp_linux_aarch64",
            "yt-dlp_musllinux",
            "yt-dlp_musllinux_aarch64",
            "yt-dlp",
        ],
        Tool::Ffmpeg => &["ffmpeg.exe", "ffmpeg"],
        Tool::Deno => &["deno.exe", "deno"],
    };
    names.iter().map(|name| place.join(name)).find(|path| path.is_file())
}

/// A daily yt-dlp is newer than the monthly one, and must not be replaced by it.
pub(crate) fn is_older(tool: Tool, offered: &str, current: &str) -> bool {
    /// Two to four numbers. One that is missing is less than 0.
    fn numbers(version: &str) -> Option<[i32; 4]> {
        let mut numbers = [-1; 4];
        let parts: Vec<_> = version.split('.').collect();
        for (i, part) in parts.iter().enumerate() {
            *numbers.get_mut(i)? = part.parse().ok().filter(|n| *n >= 0)?;
        }
        (parts.len() >= 2).then_some(numbers)
    }
    tool != Tool::Ffmpeg && numbers(offered).zip(numbers(current)).is_some_and(|(a, b)| a < b)
}

pub(crate) fn safe_version(version: &str) -> Result<String, Error> {
    let safe: String = version.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')).collect();
    let safe = safe.trim_matches('.');
    if safe.is_empty() || safe.len() > 60 {
        return Err(Error::tool(format!("Not a version: {version}")));
    }
    Ok(safe.to_owned())
}

/// The last nine and this one.
fn with_bad(bad: &[String], version: &str) -> Vec<String> {
    let mut all = bad[bad.len().saturating_sub(9)..].to_vec();
    all.push(version.to_owned());
    all
}

fn delete_folder(path: &Path) {
    // A version that is still running stays until the next time.
    _ = fs::remove_dir_all(path);
}
