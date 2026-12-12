//! Dedicated `vickeys-daemon` binary entrypoint.

#[path = "../runner.rs"]
mod runner;

use std::process::ExitCode;
use vickeys_core::ProfileConfig;

fn main() -> ExitCode {
    let config_path = match ProfileConfig::default_path() {
        Ok(path) => path,
        Err(err) => {
            eprintln!("vickeys-daemon config error: {err}");
            return ExitCode::FAILURE;
        }
    };

    match runner::run_daemon(&config_path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("vickeys-daemon failed: {err}");
            ExitCode::FAILURE
        }
    }
}
