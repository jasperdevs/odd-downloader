//! That nothing is lost, whoever else has the files.

use super::stage::*;
use crate::queue_control::{self as control, FIRST, PAUSE, REMOVE, RESUME, SHOW};
use crate::{DownloadQueue, OwnList, QueueRequest};
use odd_base::choices::DownloadChoice;
use odd_base::job::{Job, JobState};
use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

/// The list on the disk, as the command line has it while no window is open.
fn only_list(stage: &Stage) -> Arc<DownloadQueue> {
    DownloadQueue::only_list(stage.fetcher(&nobody()), &stage.data(), stage.options())
}

fn titles(jobs: &[Arc<Job>]) -> Vec<&str> {
    jobs.iter().map(|job| &*job.title).collect()
}

#[test]
fn the_list_of_the_window_can_be_changed_without_it() {
    let stage = Stage::new();
    let ask =
        |what, names: &[&str]| control::answer(&only_list(&stage), QueueRequest::new(what, names.iter().copied()));
    assert!(ask(SHOW, &[]).rows.is_empty());
    let jobs: Vec<_> =
        (1..=3).map(|n| only_list(&stage).make_job(&video(n), &DownloadChoice::default(), None)).collect();
    let added = control::answer(&only_list(&stage), QueueRequest::add(jobs));
    assert_eq!(["waiting"; 3][..], added.rows.iter().map(|row| &*row.state).collect::<Vec<_>>());
    assert!(only_list(&stage).is_queued(&only_list(&stage).jobs()[1].key()));

    let paused = ask(PAUSE, &["2"]).rows;
    assert_eq!((1, "paused", "Film 2"), (paused.len(), &*paused[0].state, &*paused[0].title));
    let first = ask(FIRST, &["3"]).rows;
    assert_eq!((1, "Film 3"), (first[0].number, &*first[0].title));
    assert_eq!(["9", "+1", ""][..], ask(PAUSE, &["9", "1", "+1", "", "1"]).unknown);
    assert_eq!(2, ask(RESUME, &[]).rows.len());
    assert_eq!(["Film 3", "Film 1", "Film 2"][..], titles(&only_list(&stage).jobs()));

    // The numbers are those from before.
    let id = added.rows[0].id.clone();
    let gone = ask(REMOVE, &["1", &id]).rows;
    assert_eq!([1, 2][..], gone.iter().map(|row| row.number).collect::<Vec<_>>());
    assert_eq!(["Film 2"][..], titles(&only_list(&stage).jobs()));
    assert!(ask(REMOVE, &[]).rows.is_empty());
    assert!(ask("dance", &[]).problem.unwrap().contains("does not know that yet"));
    // Several at once keep the order they were asked for in.
    let more = (4..=6).map(|n| only_list(&stage).make_job(&video(n), &DownloadChoice::default(), None)).collect();
    control::answer(&only_list(&stage), QueueRequest::add(more));
    ask(FIRST, &["4", "2"]);
    assert_eq!(["Film 6", "Film 4", "Film 2", "Film 5"][..], titles(&only_list(&stage).jobs()));
}

#[test]
fn two_at_once_do_not_share_a_folder() {
    let stage = Stage::new();
    let one = OwnList::start(&stage.data()).unwrap();
    let two = OwnList::start(&stage.data()).unwrap();
    assert_ne!(one.folder(), two.folder());
    let first = one.folder().to_owned();
    drop((one, two));
    assert_eq!(first, OwnList::start(&stage.data()).unwrap().folder());
    assert_eq!(2, OwnList::all(&stage.data()).len());
}

#[test]
fn forgetting_makes_it_come_again() {
    let stage = Stage::new();
    let own = OwnList::start(&stage.data()).unwrap();
    let runner = quick();
    let open = || DownloadQueue::new(stage.fetcher(&runner), own.folder(), stage.options());
    let queue = open();
    let job = queue.make_job(&video(1), &DownloadChoice::default(), None);
    until_ended(&queue, 1, || queue.add([job.clone()]));
    queue.close();
    drop(queue);
    // The window learns from it what is there already.
    let window = stage.queue(nobody());
    assert_eq!(None, window.already_there(&job.key()));
    window.learn_from(own.folder());
    assert!(window.already_there(&job.key()).is_some());

    OwnList::forget_all(&stage.data()).unwrap();
    assert_eq!(None, open().already_there(&job.key()));
    assert!(stage.out().join("Film 1.mp4").exists());
}

/// Another program can have a file for a moment, or for long. What is in it must still be there afterwards.
#[cfg(windows)]
#[test]
fn a_file_that_somebody_else_has_is_not_written_over() {
    use crate::{Following, OpenLink, OpenLinks};
    use odd_base::media_info::MediaInfo;
    use std::os::windows::fs::OpenOptionsExt;
    let stage = Stage::new();
    let add = |number| {
        let queue = only_list(&stage);
        queue.add([queue.make_job(&video(number), &DownloadChoice::default(), None)]);
    };
    add(1);
    let links = [OpenLink { link: "https://a.example/1".into(), ..OpenLink::default() }];
    OpenLinks::new(&stage.data()).save(&links);
    let list = MediaInfo { link: "https://a.example/list".into(), ..video(1) };
    Following::new(&stage.data()).add(&list, &DownloadChoice::default(), "x");
    let hold =
        |name: &str| fs::OpenOptions::new().read(true).write(true).share_mode(0).open(stage.data().join(name)).unwrap();

    let held = ["queue.json", "links.json", "following.json"].map(hold);
    std::thread::scope(|threads| {
        threads.spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(100));
            drop(held);
        });
        add(2);
    });
    assert_eq!(["Film 1", "Film 2"][..], titles(&only_list(&stage).jobs()));

    let held = ["queue.json", "links.json", "following.json"].map(hold);
    let (queue, open, following) = (only_list(&stage), OpenLinks::new(&stage.data()), Following::new(&stage.data()));
    assert!(queue.jobs().is_empty() && open.load().is_empty() && following.all().is_empty());
    drop(held);
    // It can be read by now, so it is kept aside before it is replaced.
    queue.add([queue.make_job(&video(3), &DownloadChoice::default(), None)]);
    open.save(&[]);
    let kept = |name: &str| fs::read_to_string(stage.data().join(name)).unwrap();
    assert!(kept("queue.json.broken").contains("Film 2"));
    assert!(kept("links.json.broken").contains("https://a.example/1"));
    assert_eq!(1, following.all().len());
}

#[test]
fn a_folder_that_can_not_be_written_stops_nothing() {
    let stage = Stage::new();
    fs::create_dir_all(stage.data().join("queue.json")).unwrap();
    let queue = stage.queue(quick());
    let ended = until_ended(&queue, 1, || queue.add([queue.make_job(&video(1), &DownloadChoice::default(), None)]));
    assert_eq!(JobState::Done, ended[0].state);
    queue.close();
}

/// Of an unknown one nothing is known, so nothing is written and nobody is told.
#[test]
fn what_changes_nothing_writes_nothing() {
    let stage = Stage::new();
    let queue = only_list(&stage);
    queue.add([queue.make_job(&video(1), &DownloadChoice::default(), None)]);
    fs::remove_file(stage.data().join("queue.json")).unwrap();
    let told = Arc::new(AtomicUsize::new(0));
    let tell = told.clone();
    queue.on_changed(Arc::new(move || _ = tell.fetch_add(1, SeqCst)));
    queue.remove("nobody");
    queue.pause("nobody");
    queue.resume("nobody");
    queue.move_to_front("nobody");
    assert_eq!(0, told.load(SeqCst));
    assert!(!stage.data().join("queue.json").exists());
}

/// Many are moved in one step. It has to come out as if they were moved one after the other.
#[test]
fn many_go_first_as_one_by_one() {
    let stage = Stage::new();
    let (one_by_one, at_once) = (only_list(&stage), only_list(&stage));
    let jobs: Vec<_> = (0..12)
        .map(|n| one_by_one.make_job(&video(n), &DownloadChoice::default(), None))
        .map(|job| Job { start_at: Some(odd_base::Moment::now()), ..job })
        .collect();
    for queue in [&one_by_one, &at_once] {
        queue.add(jobs.clone());
        [1, 2, 7].into_iter().for_each(|n: usize| queue.pause(&jobs[n].id));
    }
    for names in [&[0, 3, 11, 2, 5][..], &[4], &[7, 1], &[11, 0, 4, 9, 3, 6, 5, 8, 10]] {
        let ids: Vec<_> = names.iter().map(|n: &usize| jobs[*n].id.clone()).collect();
        ids.iter().for_each(|id| one_by_one.move_to_front(id));
        at_once.move_these_to_front(&ids);
        let seen = |queue: &DownloadQueue| -> Vec<_> {
            queue.jobs().iter().map(|job| (job.title.clone(), job.start_at.is_some())).collect()
        };
        assert_eq!(seen(&one_by_one), seen(&at_once), "{names:?}");
    }
}
