use super::stage::*;
use crate::{FetchError, Fetcher, Helpers, Wanted};
use odd_base::job::EngineOptions;
use odd_tools::{Error, Stop, Web};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

/// A web that says nothing until it is let go, and then breaks off.
#[derive(Default)]
struct SilentWeb {
    asked: AtomicUsize,
    breaks: Stop,
}

impl SilentWeb {
    fn wait<T>(&self, stop: &Stop) -> Result<T, Error> {
        self.asked.fetch_add(1, SeqCst);
        while !self.breaks.wait(Duration::from_millis(2)) {
            stop.check()?;
        }
        Err(Error::Web("No network".into()))
    }
}

impl Web for SilentWeb {
    fn redirect(&self, _: &str, stop: &Stop) -> Result<String, Error> {
        self.wait(stop)
    }

    fn bytes(&self, _: &str, stop: &Stop) -> Result<Vec<u8>, Error> {
        self.wait(stop)
    }

    fn save(&self, _: &str, _: &Path, _: &dyn Fn(u64, Option<u64>), stop: &Stop) -> Result<(), Error> {
        self.wait(stop)
    }
}

#[derive(Default)]
struct Settings(AtomicBool);

impl Wanted for Settings {
    fn is_wanted(&self) -> bool {
        self.0.load(SeqCst)
    }

    fn set_wanted(&self, wanted: bool) {
        self.0.store(wanted, SeqCst);
    }
}

struct Host {
    web: Arc<SilentWeb>,
    settings: Arc<Settings>,
    fetcher: Arc<Fetcher>,
    helpers: Helpers,
    _stage: Stage,
}

fn host() -> Host {
    let (stage, web, settings) = (Stage::new(), Arc::new(SilentWeb::default()), Arc::new(Settings::default()));
    let runner = nobody();
    let tools = stage.empty_tools(&runner, web.clone());
    let fetcher = stage.fetcher_of(&runner, tools.clone());
    let helpers = Helpers::new(tools, &fetcher, settings.clone());
    Host { web, settings, fetcher, helpers, _stage: stage }
}

impl Host {
    fn look_up(&self, link: &str, stop: &Stop) -> mpsc::Receiver<Result<(), FetchError>> {
        let (tell, answer) = mpsc::channel();
        let (fetcher, link, stop) = (self.fetcher.clone(), link.to_owned(), stop.clone());
        thread::spawn(move || tell.send(fetcher.look_up(&link, false, &EngineOptions::default(), &stop).map(|_| ())));
        answer
    }
}

#[test]
fn nothing_is_loaded_before_somebody_says_yes() {
    let host = host();
    let asked = || host.web.asked.load(SeqCst);
    host.helpers.go_on();
    let link = host.look_up("https://videos.example/one", &Stop::new());
    until(|| host.helpers.is_asking());
    thread::sleep(Duration::from_millis(50));
    assert_eq!(0, asked());
    assert!(host.helpers.hold_up_links() && link.try_recv().is_err());

    host.helpers.get();
    until(|| asked() == 1);
    assert!(host.helpers.is_getting() && !host.helpers.is_asking() && host.settings.is_wanted());

    // Canceled: the link waits for the next yes.
    host.helpers.cancel();
    until(|| host.helpers.is_asking());
    assert!(!host.helpers.did_not_work() && link.try_recv().is_err() && !host.settings.is_wanted());

    // Without a connection the link says so, instead of waiting for ever.
    host.helpers.get();
    until(|| asked() == 2);
    host.web.breaks.stop();
    assert!(link.recv_timeout(Duration::from_secs(20)).unwrap().is_err());
    until(|| host.helpers.did_not_work());
    assert!(!host.helpers.is_asking() && !host.helpers.hold_up_links());
}

#[test]
fn a_link_hears_of_it_however_quickly_the_helpers_did_not_work() {
    for _ in 0..40 {
        let host = host();
        host.web.breaks.stop();
        let links: Vec<_> =
            (0..8).map(|n| host.look_up(&format!("https://videos.example/{n}"), &Stop::new())).collect();
        until(|| host.helpers.is_asking());
        host.helpers.get();
        for link in links {
            assert!(link.recv_timeout(Duration::from_secs(5)).unwrap().is_err());
        }
    }
}

/// Somebody closes the window or takes the link away while it waits.
#[test]
fn a_link_that_is_taken_away_waits_no_more() {
    let host = host();
    let stop = Stop::new();
    let link = host.look_up("https://videos.example/one", &stop);
    until(|| host.helpers.is_asking());
    stop.stop();
    assert!(matches!(link.recv_timeout(Duration::from_secs(5)).unwrap(), Err(FetchError::Stopped)));
    until(|| !host.helpers.is_asking());
}
