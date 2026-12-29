//! `odddownloader` in a terminal. The program itself is only a line in `main.rs`, so that tests can call all of it.

mod commands;
mod getting;
mod paths;
pub mod rows;
mod target;
mod teller;
mod the_app;
mod the_list;
mod world;

pub use commands::{commands, run_in};
pub use the_app::answer;
pub use world::World;

use odd_commands::{Run, Terminal};
use odd_tools::Stop;

/// Runs what was typed in the real terminal, and gives the exit code.
pub fn run(typed: Vec<String>) -> u8 {
    let typed = without_cli(typed);
    run_in(&World::real(), &typed, &Terminal::new())
}

/// On Linux and macOS the command was the app itself, with this word first, and its scripts in ~/.local/bin still say it.
fn without_cli(mut typed: Vec<String>) -> Vec<String> {
    if cfg!(unix) && typed.first().is_some_and(|first| first == "cli") {
        typed.remove(0);
    }
    typed
}

/// `Environment.NewLine`, for a result of several lines.
const NEW_LINE: &str = if cfg!(windows) { "\r\n" } else { "\n" };

/// Ctrl+C, in the form that the engine takes. Whatever it has started is ended by it.
fn stop_of(run: &Run) -> Stop {
    let stop = Stop::new();
    let of_engine = stop.clone();
    run.stop().on_stop(move || of_engine.stop());
    stop
}
