//! What the person has chosen, and what the window and the command line share.

pub mod as_command;
pub mod clock;
mod file_text;
mod local_time;
pub mod log;
pub mod preferences;
pub mod preset;
mod read_json;
mod same_name;
pub mod setting_names;
mod settings;
pub mod terminal_command;

#[cfg(test)]
mod tests;

pub use log::Log;
pub use preferences::{Preferences, SoundChoice};
pub use preset::Preset;
pub use same_name::same_name;
pub use setting_names::SettingName;
pub use settings::{Listener, Settings};
pub use terminal_command::TerminalCommand;
