use super::stage::*;
use crate::queue_control::{self as control, PAUSE, SHOW};
use crate::{DownloadQueue, QueueAnswer, QueueRequest, WindowLine};
use odd_base::choices::DownloadChoice;
use odd_base::job::JobState;
use odd_tools::Stop;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::thread;
use std::time::{Duration, Instant};

/// Does this while a window listens.
fn beside(line: &WindowLine, answer: &(dyn Fn(QueueRequest) -> QueueAnswer + Sync), work: impl FnOnce()) -> usize {
    let (stop, troubles) = (Stop::new(), AtomicUsize::new(0));
    thread::scope(|threads| {
        threads.spawn(|| line.listen(answer, &|_| _ = troubles.fetch_add(1, SeqCst), &stop));
        // Also when the work breaks off.
        struct Ends<'a>(&'a Stop);
        impl Drop for Ends<'_> {
            fn drop(&mut self) {
                self.0.stop();
            }
        }
        let _ends = Ends(&stop);
        work();
    });
    troubles.load(SeqCst)
}

#[test]
fn an_open_window_changes_its_list_itself() {
    let stage = Stage::new();
    let line = WindowLine::new(&stage.data());
    let window = DownloadQueue::only_list(stage.fetcher(&nobody()), &stage.data(), stage.options());
    let ask = |request: &QueueRequest| line.ask(request, &Stop::new());
    let show = QueueRequest::new(SHOW, [""; 0]);
    assert!(!line.is_open());
    assert_eq!(None, ask(&show).unwrap());

    let open = line.open().unwrap().unwrap();
    assert!(line.is_open());
    assert!(line.open().unwrap().is_none());
    let troubles = beside(&line, &|request| control::answer(&window, request), || {
        let jobs = (1..=3).map(|n| window.make_job(&video(n), &DownloadChoice::default(), None)).collect();
        assert_eq!(3, ask(&QueueRequest::add(jobs)).unwrap().unwrap().rows.len());
        assert_eq!(3, window.jobs().len());
        ask(&QueueRequest::new(PAUSE, [""; 0])).unwrap().unwrap();
        assert!(window.jobs().iter().all(|job| job.state == JobState::Paused));
        // One right after the other, as a script does it, and several at once.
        for n in 0..200 {
            assert_eq!(3, ask(&show).unwrap().unwrap().rows.len(), "number {n}");
        }
        thread::scope(|threads| {
            for _ in 0..8 {
                threads.spawn(|| (0..20).for_each(|_| assert_eq!(3, ask(&show).unwrap().unwrap().rows.len())));
            }
        });
    });
    assert_eq!(0, troubles);
    drop(open);
    assert!(!line.is_open());
}

/// Thousands of downloads are more than a pipe takes at once.
#[test]
fn a_long_list_comes_through() {
    let stage = Stage::new();
    let line = WindowLine::new(&stage.data());
    let _open = line.open().unwrap();
    let names: Vec<_> = (0..200_000).map(|n| format!("a name with ü and a number, {n}")).collect();
    let answer = |request: QueueRequest| QueueAnswer { unknown: request.names, ..QueueAnswer::default() };
    beside(&line, &answer, || {
        let answer = line.ask(&QueueRequest::new(SHOW, &names), &Stop::new()).unwrap().unwrap();
        assert_eq!(names, answer.unknown);
    });
}

/// A window that hangs is said, and one that makes a mistake goes on.
#[test]
fn a_window_that_does_not_answer_is_said() {
    let stage = Stage::new();
    let line = WindowLine::new(&stage.data());
    let _open = line.open().unwrap();
    let show = QueueRequest::new(SHOW, [""; 0]);
    let answer = |request: QueueRequest| {
        assert_ne!("break", request.what);
        QueueAnswer::default()
    };
    let troubles = beside(&line, &answer, || {
        let e = line.ask(&QueueRequest::new("break", [""; 0]), &Stop::new()).unwrap_err().to_string();
        assert_eq!("The window of OddDownloader is open, but does not answer. Close it, then try again.", e);
        assert!(line.ask(&show, &Stop::new()).unwrap().is_some());
    });
    assert_eq!(1, troubles);

    // Nobody listens any more. Whoever does not want to wait does not have to.
    let (stop, start) = (Stop::new(), Instant::now());
    thread::scope(|threads| {
        threads.spawn(|| {
            thread::sleep(Duration::from_millis(50));
            stop.stop();
        });
        assert!(matches!(line.ask(&show, &stop), Err(odd_tools::Error::Stopped)));
    });
    assert!(start.elapsed() < Duration::from_secs(5));
}
