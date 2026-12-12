//! Live 24-bit ANSI terminal preview for 4-zone keyboard effects.

use std::io::{self, Write};
use std::thread;
use std::time::{Duration, Instant};
use vickeys_core::{EffectEngine, ProfileConfig};

/// Renders a live 24-bit ANSI terminal preview of `config` for `seconds`.
pub fn preview_terminal(config: &ProfileConfig, seconds: f32) -> io::Result<()> {
    let total = seconds.clamp(0.5, 30.0);
    let step = Duration::from_millis(50);
    let start = Instant::now();
    let mut stdout = io::stdout().lock();

    while start.elapsed().as_secs_f32() < total {
        let elapsed = start.elapsed().as_secs_f32();
        let zones = EffectEngine::sample(&config.effect, elapsed, config.brightness);
        let [left, center, right, wasd] = zones.0;
        write!(
            stdout,
            "\r[WASD \x1b[48;2;{};{};{}m    \x1b[0m] [L \x1b[48;2;{};{};{}m      \x1b[0m] [C \x1b[48;2;{};{};{}m      \x1b[0m] [R \x1b[48;2;{};{};{}m      \x1b[0m]",
            wasd.r, wasd.g, wasd.b,
            left.r, left.g, left.b,
            center.r, center.g, center.b,
            right.r, right.g, right.b,
        )?;
        stdout.flush()?;
        thread::sleep(step);
    }
    writeln!(stdout)?;
    Ok(())
}
