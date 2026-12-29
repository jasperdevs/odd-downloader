//! follow and unfollow: playlists and channels whose new videos come by themselves.

use super::{Getting, did_not_work, missing, mistake};
use crate::rows::FollowRow;
use crate::{NEW_LINE, World, the_list};
use odd_base::failure_words::{name, sentence};
use odd_commands::{Error, Run};
use odd_queue::{FetchError, Following, QueueRequest};

impl Getting<'_> {
    pub fn follow(&self) -> Result<(), Error> {
        let run = self.run;
        if self.target.file.is_some() || self.target.pipe {
            return mistake("What is followed needs a folder, not a file.");
        }
        let following = Following::new(self.world.data());
        let queue = self.list();
        for link in self.links()? {
            run.progress(0, 0, &format!("Looking at {link}"));
            match self.fetcher.look_up(&link, true, &self.options, &self.stop) {
                Ok(info) if info.is_list => {
                    let first = &info.entries[..info.entries.len().min(1)];
                    let folder = queue.make_jobs(&info, first, &self.choice).pop().map(|job| job.folder);
                    following.add(&info, &queue.whole(&self.choice), &folder.unwrap_or_default());
                }
                Ok(info) => {
                    let message = "This is one video. Only a playlist or a channel can be followed.";
                    missing(run, &link, &info.title, "no-list", message, "");
                }
                Err(FetchError::Failed(failure)) => did_not_work(run, &link, "", &failure),
                Err(e) => return Err(e.into()),
            }
        }
        if !run.has("--now") {
            return show_followed(run, &following);
        }

        run.progress(0, 0, "Looking for new videos");
        // Each list goes to the window before its videos are noted as seen. When this is stopped, or the window does not
        // answer, they come the next time.
        let mut rows = Vec::new();
        let looked = following.look_and(&self.fetcher, &queue, true, &self.stop, &mut |jobs| {
            rows.extend(the_list::ask(self.world, QueueRequest::add(jobs), &self.stop)?.rows);
            Ok(())
        });
        the_list::show(run, &rows)?;
        looked?;
        if rows.is_empty() {
            run.note("There is nothing new.");
        } else {
            self.say_when();
        }
        Ok(())
    }
}

fn show_followed(run: &Run, following: &Following) -> Result<(), Error> {
    let all = following.all();
    if all.is_empty() {
        run.note("You follow nothing yet. \"odddownloader follow LINK\" follows a playlist or a channel.");
    }
    (1..).zip(all).try_for_each(|(number, one)| {
        let row = FollowRow {
            number,
            title: one.title,
            link: one.link,
            folder: one.folder,
            looked_at: one.looked_at,
            error: one.problem.map(name),
            message: one.problem.map(sentence),
        };
        run.result(&row, |r| {
            let message = r.message.as_ref().map(|message| format!("{NEW_LINE}     {message}"));
            format!("{:3}  {}{}", r.number, r.title, message.unwrap_or_default())
        })
    })
}

pub fn unfollow(run: &Run, world: &World) -> Result<(), Error> {
    let following = Following::new(world.data());
    let all = following.all();
    for word in run.words() {
        let number = word.trim().parse::<usize>().ok().and_then(|number| number.checked_sub(1));
        match number.and_then(|at| all.get(at)).or_else(|| all.iter().find(|one| one.link == *word)) {
            None => run.fail(word, "That is not followed. \"odddownloader follow\" shows what is."),
            Some(one) => following.remove(&one.id),
        }
    }
    Ok(())
}
