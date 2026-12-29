use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::from(odd_command::run(odd_commands::typed()))
}
