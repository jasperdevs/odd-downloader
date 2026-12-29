//! What the window calls. Each function reads its question and writes its answer in the order that
//! `src/OddDownloader.Core` has too. What can take long is called on a thread of its own there.

mod data;
mod downloader;
mod news;
mod settings;
mod stage;
mod terminal;
mod words;

#[cfg(test)]
mod tests;

use std::sync::{Mutex, MutexGuard, PoisonError};

/// A panic somewhere else is no reason to stop here too.
fn lock<T: ?Sized>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

use downloader::calls::*;
use settings::*;
use stage::{stage, stage_answer};
use terminal::*;
use words::*;

odd_border::engine! {
    // Words
    lists, find_links, is_video_in_list, read_time, say_time, say_size, next_time, read_numbers, read_languages,
    language_codes, check_name, make_name, check_options, extension, make_key, as_command, data_folder,
    downloads_folder, write_log, run_command,
    // The one window
    window_open, window_close,
    // Settings
    settings_open, settings_close, settings_now, settings_change, settings_choice, settings_preset,
    settings_current_preset,
    // The command in a terminal
    terminal_state, terminal_set, terminal_add_to_profile, terminal_set_unless_off, terminal_here,
    // The downloader
    open, close, forget, listen, answer_commands, stage, stage_answer,
    stop_new, stop, stop_forget,
    look_up, search, get_ready, info_read, info_forget, info_offers, info_expected, info_audio_bytes, info_part_share,
    helpers_now, helpers_do,
    tool_state, tool_is_ready, tool_can_go_back, tool_go_back, tool_update, refresh_helpers,
    followed, is_followed, follow, unfollow, look_at_followed,
    links_load, links_save,
    queue_jobs, queue_progress, queue_is_busy, queue_can_pause_all, queue_already_there, queue_is_queued,
    queue_whole, queue_make_conversion, queue_make_job, queue_make_jobs, queue_add, queue_do, queue_clear_ended,
    queue_put, queue_close, forget_done, choice,
}
