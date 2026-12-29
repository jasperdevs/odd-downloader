//! Programs that are started, the web, and the helpers with their updates.

pub mod app_folders;
mod clock;
mod error;
#[cfg(any(test, feature = "made-up"))]
pub mod made_up;
mod proxy;
pub mod runner;
pub mod safe_file;
pub mod signed_list;
mod stop;
pub mod tool_sources;
pub mod tool_store;
mod unpack;
pub mod web;

#[cfg(test)]
mod tests;

pub use clock::{Clock, SystemClock};
pub use error::Error;
pub use runner::{ProgramRunner, RunResult, Runner};
pub use stop::{Limited, OnStop, Stop};
pub use tool_sources::{Processor, System, Tool, ToolFile, ToolRelease, ToolSources};
pub use tool_store::{ToolProgress, ToolState, ToolStore};
pub use web::{HttpWeb, Web};
