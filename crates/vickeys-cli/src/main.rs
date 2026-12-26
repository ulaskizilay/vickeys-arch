//! `vickeys` CLI entrypoint.

mod doctor;
mod preview;
mod runner;

use clap::{Parser, Subcommand, ValueEnum};
use std::process::ExitCode;
use vickeys_core::{discover_backend, EffectEngine, EffectSpec, ProfileConfig, Rgb, WaveDirection};

#[derive(Parser)]
#[command(
    name = "vickeys",
    version,
    about = "HP Victus & OMEN 4-zone RGB keyboard controller for Arch Linux and CachyOS"
)]
struct Cli {
    /// Override global brightness (0..=100)
    #[arg(long, global = true, value_parser = clap::value_parser!(u8).range(0..=100))]
    brightness: Option<u8>,

    /// Preview in terminal when no hardware sysfs is present instead of failing
    #[arg(long, global = true)]
    dry_run: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check DMI board, kernel module, sysfs permissions, and active backend
    Doctor,
    /// Show the saved profile and current zone hex values
    Status,
    /// Turn all keyboard zones off
    Off,
    /// Set a single solid hex color across all four zones (e.g. 00d4ff)
    Solid { color: Rgb },
    /// Set explicit hex colors for [Left, Center, Right, WASD]
    Zones {
        left: Rgb,
        center: Rgb,
        right: Rgb,
        wasd: Rgb,
    },
    /// Run a traveling color wave across the four zones
    Wave {
        #[arg(required = true, num_args = 2..)]
        colors: Vec<Rgb>,
        #[arg(long, default_value_t = 1.0)]
        speed: f32,
        #[arg(long, value_enum, default_value_t = CliDirection::LeftToRight)]
        direction: CliDirection,
        #[arg(long)]
        fps: Option<u8>,
    },
    /// Run a radial ripple from center outward (or inward)
    Radial {
        inner: Rgb,
        outer: Rgb,
        #[arg(long, default_value_t = 1.0)]
        speed: f32,
        #[arg(long)]
        inward: bool,
        #[arg(long)]
        fps: Option<u8>,
    },
    /// Run a smooth breathing pulse
    Breathing {
        primary: Rgb,
        #[arg(long)]
        secondary: Option<Rgb>,
        #[arg(long, default_value_t = 1.0)]
        speed: f32,
        #[arg(long)]
        fps: Option<u8>,
    },
    /// Run a full-keyboard HSV rainbow cycle
    Spectrum {
        #[arg(long, default_value_t = 1.0)]
        speed: f32,
        #[arg(long)]
        fps: Option<u8>,
    },
    /// Render the active profile as a live 24-bit ANSI bar in the terminal
    Preview {
        #[arg(long, default_value_t = 3.0)]
        seconds: f32,
    },
    /// Run the foreground animation daemon loop
    Daemon,
}

#[derive(Clone, Copy, ValueEnum)]
enum CliDirection {
    LeftToRight,
    RightToLeft,
}

impl From<CliDirection> for WaveDirection {
    fn from(value: CliDirection) -> Self {
        match value {
            CliDirection::LeftToRight => Self::LeftToRight,
            CliDirection::RightToLeft => Self::RightToLeft,
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    let config_path = ProfileConfig::default_path().map_err(|e| e.to_string())?;

    match cli.command {
        Command::Doctor => {
            doctor::print_report();
            Ok(())
        }
        Command::Status => {
            let cfg = ProfileConfig::load_or_default(&config_path).map_err(|e| e.to_string())?;
            let sample = EffectEngine::sample(&cfg.effect, 0.0, cfg.brightness);
            println!("config     : {}", config_path.display());
            println!("brightness : {}%", cfg.brightness);
            println!("fps        : {}", cfg.fps);
            println!("effect     : {:?}", cfg.effect);
            println!("zones hex  : {}", sample.to_fourzone_hex());
            Ok(())
        }
        Command::Preview { seconds } => {
            let mut cfg =
                ProfileConfig::load_or_default(&config_path).map_err(|e| e.to_string())?;
            if let Some(b) = cli.brightness {
                cfg.brightness = b;
            }
            preview::preview_terminal(&cfg, seconds).map_err(|e| e.to_string())
        }
        Command::Daemon => runner::run_daemon(&config_path),
        effect_cmd => {
            let mut cfg =
                ProfileConfig::load_or_default(&config_path).map_err(|e| e.to_string())?;
            if let Some(b) = cli.brightness {
                cfg.brightness = b;
            }
            apply_effect_command(effect_cmd, &mut cfg);
            let normalized = cfg.normalized();
            normalized.save(&config_path).map_err(|e| e.to_string())?;

            let frame = EffectEngine::sample(&normalized.effect, 0.0, normalized.brightness);
            if cli.dry_run {
                println!(
                    "dry-run: saved profile, initial frame {}",
                    frame.to_fourzone_hex()
                );
                return Ok(());
            }

            let Some(_lock) = ProfileConfig::try_lock_hardware().map_err(|e| e.to_string())? else {
                println!("saved profile; the active lighting daemon will apply it");
                return Ok(());
            };
            let backend = discover_backend().map_err(|e| e.to_string())?;
            backend.apply_zones(frame).map_err(|e| e.to_string())?;
            if EffectEngine::is_animated(&normalized.effect) {
                println!(
                    "saved animated profile ({} fps); ensure `systemctl --user enable --now vickeys` is active",
                    normalized.fps
                );
            } else {
                println!("applied {}", frame.to_fourzone_hex());
            }
            Ok(())
        }
    }
}

fn apply_effect_command(cmd: Command, cfg: &mut ProfileConfig) {
    match cmd {
        Command::Off => cfg.effect = EffectSpec::Off,
        Command::Solid { color } => cfg.effect = EffectSpec::Solid { color },
        Command::Zones {
            left,
            center,
            right,
            wasd,
        } => {
            cfg.effect = EffectSpec::Zones {
                colors: [left, center, right, wasd],
            };
        }
        Command::Wave {
            colors,
            speed,
            direction,
            fps,
        } => {
            if let Some(f) = fps {
                cfg.fps = f;
            }
            cfg.effect = EffectSpec::Wave {
                colors,
                speed,
                direction: direction.into(),
            };
        }
        Command::Radial {
            inner,
            outer,
            speed,
            inward,
            fps,
        } => {
            if let Some(f) = fps {
                cfg.fps = f;
            }
            cfg.effect = EffectSpec::Radial {
                inner,
                outer,
                speed,
                outward: !inward,
            };
        }
        Command::Breathing {
            primary,
            secondary,
            speed,
            fps,
        } => {
            if let Some(f) = fps {
                cfg.fps = f;
            }
            cfg.effect = EffectSpec::Breathing {
                primary,
                secondary,
                speed,
            };
        }
        Command::Spectrum { speed, fps } => {
            if let Some(f) = fps {
                cfg.fps = f;
            }
            cfg.effect = EffectSpec::Spectrum { speed };
        }
        Command::Doctor | Command::Status | Command::Preview { .. } | Command::Daemon => {}
    }
}
