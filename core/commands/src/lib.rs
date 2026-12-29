//! How commands of the Odd apps read, look, and end. After Odd.Commands of OddSuite.
//!
//! ```
//! use odd_commands::{Command, CommandLine, Opt};
//!
//! let program = CommandLine::new("oddzip", "opens and makes archives.", [
//!     Command::new("pack FILE...", "Packs files and folders.", |run| {
//!         for file in run.files(0)? {
//!             run.write_line(&file);
//!         }
//!         Ok(())
//!     })
//!     .options([Opt::OUTPUT, Opt::new("--split SIZE", "cut into parts, such as 100MB")])
//!     .examples(["pack holiday -o holiday.zip"]),
//! ]);
//! // A program ends with: ExitCode::from(program.run(&odd_commands::typed()))
//! # let (terminal, written) = odd_commands::Terminal::made(None, "", false);
//! # assert_eq!(program.run_in(&["pack".into(), "a.txt".into()], &terminal), 0);
//! # assert_eq!(written.out(), "a.txt\n");
//! ```

mod command;
mod completions;
pub mod files;
mod help;
pub mod json;
mod line;
pub mod on_path;
mod quoting;
mod run;
mod stop;
mod system;
mod terminal;
mod text;
mod word;

pub use command::{Command, Error, Opt};
pub use help::markdown;
pub use line::{CommandLine, typed};
pub use quoting::line as quote;
pub use quoting::line_for as quote_for;
pub use run::Run;
pub use stop::{Stop, Stopped};
pub use terminal::{Output, Terminal, Written};
