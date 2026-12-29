use crate::{Error, Stop, proxy};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::{Agent, Body, http::Response};
use url::Url;

/// The web, for the helpers. Tests put their own in its place.
pub trait Web: Send + Sync {
    /// Where the address leads, without going there.
    fn redirect(&self, address: &str, stop: &Stop) -> Result<String, Error>;
    fn bytes(&self, address: &str, stop: &Stop) -> Result<Vec<u8>, Error>;
    /// Writes it to this file. `progress` gets how many bytes there are so far, and how many there will be if known.
    fn save(&self, address: &str, path: &Path, progress: &dyn Fn(u64, Option<u64>), stop: &Stop) -> Result<(), Error>;
}

/// A connection that has gone quiet for a minute is dead.
const QUIET: Duration = Duration::from_secs(60);
/// As .NET has it.
const MOST_REDIRECTS: usize = 50;

pub struct HttpWeb {
    /// How long a server may take to answer.
    pub patience: Duration,
}

impl Default for HttpWeb {
    fn default() -> Self {
        Self { patience: Duration::from_secs(60) }
    }
}

impl HttpWeb {
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks on a thread of its own, so that nobody has to wait for a server that says nothing. A thread that was left
    /// behind ends by itself, at the latest when its connection was quiet for a minute.
    fn ask<T: Send + 'static>(
        &self,
        stop: &Stop,
        work: impl FnOnce(&SyncSender<Word<T>>) -> Result<(), Error> + Send + 'static,
    ) -> Result<Answer<T>, Error> {
        stop.check()?;
        let (tell, words) = sync_channel(8);
        std::thread::Builder::new().name("web".into()).spawn(move || {
            if let Err(e) = work(&tell) {
                _ = tell.send(Word::Failed(e));
            }
        })?;
        Ok(Answer { words, until: Instant::now() + self.patience })
    }
}

enum Word<T> {
    Here(T),
    Failed(Error),
}

struct Answer<T> {
    words: Receiver<Word<T>>,
    until: Instant,
}

impl<T: Send + 'static> Answer<T> {
    /// The next word, or None when there are no more.
    fn next(&self, until: Instant, too_late: &str, stop: &Stop) -> Result<Option<T>, Error> {
        // A stop can't be put into the channel, so this looks up often enough that a cancel feels immediate.
        const LOOK: Duration = Duration::from_millis(50);
        loop {
            let left = until.saturating_duration_since(Instant::now());
            let word = self.words.recv_timeout(left.min(LOOK));
            stop.check()?;
            match word {
                Ok(Word::Here(it)) => return Ok(Some(it)),
                Ok(Word::Failed(e)) => return Err(e),
                Err(RecvTimeoutError::Disconnected) => return Ok(None),
                Err(RecvTimeoutError::Timeout) if left <= LOOK => return Err(Error::Web(too_late.into())),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    fn first(&self, stop: &Stop) -> Result<T, Error> {
        self.next(self.until, "No answer in time.", stop)?.ok_or_else(|| Error::Web("No answer.".into()))
    }
}

impl Web for HttpWeb {
    fn redirect(&self, address: &str, stop: &Stop) -> Result<String, Error> {
        let address = address.to_owned();
        let answer = self.ask(stop, move |tell| {
            let from = read_address(&address)?;
            let answer = get(&from)?;
            let status = answer.status().as_u16();
            let to = target(&from, &answer);
            let to = to.ok_or_else(|| Error::Web(format!("No redirect from {address} ({status}).")))?;
            _ = tell.send(Word::Here(to.into()));
            Ok(())
        })?;
        answer.first(stop)
    }

    fn bytes(&self, address: &str, stop: &Stop) -> Result<Vec<u8>, Error> {
        let address = address.to_owned();
        let answer = self.ask(stop, move |tell| {
            let (_, mut answer) = follow(&address)?;
            let mut bytes = Vec::new();
            answer.body_mut().as_reader().read_to_end(&mut bytes).map_err(|e| Error::Web(e.to_string()))?;
            _ = tell.send(Word::Here(bytes));
            Ok(())
        })?;
        answer.first(stop)
    }

    fn save(&self, address: &str, path: &Path, progress: &dyn Fn(u64, Option<u64>), stop: &Stop) -> Result<(), Error> {
        enum Part {
            Total(Option<u64>),
            Bytes(Vec<u8>),
        }
        let address = address.to_owned();
        let answer = self.ask(stop, move |tell| {
            let (from, answer) = follow(&address)?;
            if from.scheme() != "https" {
                return Err(Error::Web("The download left HTTPS.".into()));
            }
            let body = answer.into_body();
            // Of a compressed one the number would be about something else.
            let total = body.content_length();
            let mut body = body.into_reader();
            if tell.send(Word::Here(Part::Total(total))).is_err() {
                return Ok(());
            }
            loop {
                let mut part = vec![0; 1 << 17];
                let read = body.read(&mut part)?;
                part.truncate(read);
                // Nobody listens any more after a cancel.
                if read == 0 {
                    // An empty part says that it is whole. Without one, this thread has died.
                    _ = tell.send(Word::Here(Part::Bytes(part)));
                    return Ok(());
                }
                if tell.send(Word::Here(Part::Bytes(part))).is_err() {
                    return Ok(());
                }
            }
        })?;

        let Part::Total(total) = answer.first(stop)? else { return Err(Error::Web("No answer.".into())) };
        let mut file = File::create(path)?;
        let mut done = 0;
        loop {
            match answer.next(Instant::now() + QUIET, "The connection went quiet.", stop)? {
                Some(Part::Bytes(part)) if part.is_empty() => return Ok(()),
                Some(Part::Bytes(part)) => {
                    file.write_all(&part)?;
                    done += part.len() as u64;
                    progress(done, total);
                }
                _ => return Err(Error::Web("The download broke off.".into())),
            }
        }
    }
}

fn read_address(address: &str) -> Result<Url, Error> {
    let url = Url::parse(address).map_err(|e| Error::Web(format!("{e}: {address}")))?;
    if matches!(url.scheme(), "http" | "https") { Ok(url) } else { Err(Error::Web(format!("Not the web: {address}"))) }
}

/// Goes where the address leads, as .NET does: never from HTTPS to something else.
fn follow(address: &str) -> Result<(Url, Response<Body>), Error> {
    let mut from = read_address(address)?;
    let mut answer = get(&from)?;
    for _ in 0..MOST_REDIRECTS {
        if !matches!(answer.status().as_u16(), 300..=303 | 307 | 308) {
            break;
        }
        let Some(to) = target(&from, &answer) else { break };
        if !(to.scheme() == "https" || to.scheme() == "http" && from.scheme() == "http") {
            break;
        }
        answer = get(&to)?;
        from = to;
    }
    if answer.status().is_success() {
        return Ok((from, answer));
    }
    let status = answer.status();
    let reason = status.canonical_reason().unwrap_or_default();
    Err(Error::Web(format!("Response status code does not indicate success: {} ({reason}).", status.as_u16())))
}

fn target(from: &Url, answer: &Response<Body>) -> Option<Url> {
    from.join(answer.headers().get("location")?.to_str().ok()?).ok()
}

fn get(address: &Url) -> Result<Response<Body>, Error> {
    let agent = agent(proxy::find(address)).map_err(|e| Error::Web(e.to_string()))?;
    agent.get(address.as_str()).call().map_err(|e| Error::Web(e.to_string()))
}

/// One for each proxy, so that connections are used again.
fn agent(proxy: Option<String>) -> Result<Agent, ureq::Error> {
    static AGENTS: LazyLock<Mutex<HashMap<Option<String>, Agent>>> = LazyLock::new(Mutex::default);
    let mut agents = AGENTS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(agent) = agents.get(&proxy) {
        return Ok(agent.clone());
    }
    let connecting = Some(Duration::from_secs(20));
    let config = Agent::config_builder()
        .user_agent("OddDownloader")
        .accept("")
        .proxy(proxy.as_deref().map(ureq::Proxy::new).transpose()?)
        .http_status_as_error(false)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .timeout_resolve(connecting)
        .timeout_connect(connecting)
        .timeout_per_read(Some(QUIET))
        .timeout_per_write(Some(QUIET))
        .tls_config(tls())
        .build();
    let agent = config.new_agent();
    agents.insert(proxy, agent.clone());
    Ok(agent)
}

#[cfg(any(windows, target_vendor = "apple"))]
fn tls() -> TlsConfig {
    TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build()
}

#[cfg(not(any(windows, target_vendor = "apple")))]
fn tls() -> TlsConfig {
    // Also looks at SSL_CERT_FILE and SSL_CERT_DIR, as .NET does. What can't be read is left out.
    let found = rustls_native_certs::load_native_certs().certs;
    let roots = found.iter().map(|c| ureq::tls::Certificate::from_der(c).to_owned()).collect::<Vec<_>>();
    TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(RootCerts::from(roots))
        .unversioned_rustls_crypto_provider(std::sync::Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .build()
}
