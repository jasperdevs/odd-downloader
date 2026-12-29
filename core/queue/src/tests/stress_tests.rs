use super::stage::*;
use crate::{DownloadQueue, lock};
use odd_base::choices::DownloadChoice;
use odd_base::job::{Job, JobState};
use odd_tools::Error;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Numbers that look like chance, and are the same every time.
struct Chance(u64);

impl Chance {
    fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % most as u64) as usize
    }
}

/// Many at once press every button there is. Nothing hangs, nothing runs twice, and nothing is lost.
#[test]
fn many_hands_at_once() {
    const HANDS: i32 = 12;
    const TURNS: i32 = 150;
    let stage = Stage::new();
    let running = Arc::new(Mutex::new(HashSet::<PathBuf>::new()));
    let (most, runs) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (now, high, count) = (running.clone(), most.clone(), runs.clone());
    let queue = stage.queue_with(
        runner(move |_, args, say, stop| {
            let folder = work(args).to_owned();
            {
                let mut now = lock(&now);
                assert!(now.insert(folder.clone()), "one that runs twice");
                high.fetch_max(now.len(), SeqCst);
            }
            let turn = count.fetch_add(1, SeqCst);
            let stopped = stop.wait(Duration::from_millis(turn as u64 % 4));
            let result = if stopped {
                Err(Error::Stopped)
            } else if turn % 7 == 0 {
                Ok(odd_tools::made_up::FakeRunner::bad(&["ERROR: [x] a: Private video"]))
            } else {
                Ok(deliver(args, say))
            };
            lock(&now).remove(&folder);
            result
        }),
        4,
    );
    // A listener that asks at once would hang if something was still locked.
    let weak = Arc::downgrade(&queue);
    queue.on_changed(Arc::new(move || {
        _ = weak.upgrade().map(|queue| queue.jobs().len() + usize::from(queue.is_busy()))
    }));
    let ended = Arc::new(Mutex::new(HashMap::<String, usize>::new()));
    let (counts, weak) = (ended.clone(), Arc::downgrade(&queue));
    queue.on_ended(Arc::new(move |job: &Job| {
        *lock(&counts).entry(job.id.clone()).or_default() += 1;
        _ = weak.upgrade().map(|queue| queue.already_there(&job.key()));
    }));

    let (added, removed) = (Mutex::new(HashSet::new()), Mutex::new(HashSet::new()));
    std::thread::scope(|threads| {
        for hand in 0..HANDS {
            let (queue, added, removed) = (&queue, &added, &removed);
            threads.spawn(move || {
                let mut chance = Chance(hand as u64 + 1);
                for turn in 0..TURNS {
                    let jobs = queue.jobs();
                    let id = if jobs.is_empty() { String::new() } else { jobs[chance.below(jobs.len())].id.clone() };
                    match chance.below(12) {
                        0..=3 => {
                            let job = queue.make_job(&video(hand * TURNS + turn), &DownloadChoice::default(), None);
                            lock(added).insert(job.id.clone());
                            queue.add([job]);
                        }
                        4 | 5 => queue.pause(&id),
                        6 | 7 => queue.resume(&id),
                        8 => {
                            lock(removed).insert(id.clone());
                            queue.remove(&id);
                        }
                        9 => queue.move_to_front(&id),
                        10 if turn % 5 == 0 => queue.pause_all(),
                        10 => queue.resume_all(),
                        // Whatever this takes away has ended, and that is counted.
                        _ => queue.clear_ended(turn % 2 == 0, None),
                    }
                }
            });
        }
    });
    // Whatever was paused goes on, and all of it ends.
    until(|| {
        queue.resume_all();
        queue.jobs().iter().all(|job| matches!(job.state, JobState::Done | JobState::Failed))
    });
    until(|| !queue.is_busy() && lock(&running).is_empty());
    let there: HashSet<_> = queue.jobs().iter().map(|job| job.id.clone()).collect();
    assert_eq!(queue.jobs().len(), there.len(), "one that is there twice");
    let removed = lock(&removed);
    for id in lock(&added).iter() {
        assert!(there.contains(id) || removed.contains(id) || lock(&ended).contains_key(id), "one is lost");
    }
    assert!(most.load(SeqCst) <= 4, "{}", most.load(SeqCst));
    assert!(runs.load(SeqCst) > 100);

    queue.close();
    let on_disk = DownloadQueue::only_list(stage.fetcher(&nobody()), &stage.data(), stage.options());
    assert_eq!(queue.jobs(), on_disk.jobs());
}

/// The app can be closed at any moment. What was running waits, and nothing is written any more.
#[test]
fn closing_in_the_middle_keeps_everything() {
    for round in 0..15 {
        let stage = Stage::new();
        let queue = stage.queue_with(
            runner(
                |_, args, say, stop| {
                    if stop.wait(Duration::from_millis(2)) { Err(Error::Stopped) } else { Ok(deliver(args, say)) }
                },
            ),
            3,
        );
        let jobs: Vec<_> = (0..20).map(|n| queue.make_job(&video(n), &DownloadChoice::default(), None)).collect();
        queue.add(jobs);
        std::thread::sleep(Duration::from_millis(round * 2));
        queue.close();
        let next = DownloadQueue::only_list(stage.fetcher(&nobody()), &stage.data(), stage.options());
        let states: Vec<_> = next.jobs().iter().map(|job| job.state).collect();
        assert_eq!(20, states.len());
        assert!(states.iter().all(|state| matches!(state, JobState::Done | JobState::Waiting)), "{states:?}");
        let done = states.iter().filter(|state| **state == JobState::Done).count();
        assert_eq!(done, std::fs::read_dir(stage.out()).map_or(0, |files| files.count()));
    }
}
