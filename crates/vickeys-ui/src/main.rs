//! `vickeys-ui` — Mechvibes-style keyboard sound and lighting control panel.
//!
//! The window is a single egui application. Sound settings are written to
//! `~/.config/vickeys/sound.toml`, lighting profiles to
//! `~/.config/vickeys/config.toml`, so the daemons and the CLI share state.

mod about;
mod app;
mod keyboard;
mod lighting;
mod theme;

use app::AppState;
use eframe::egui;
use std::time::Duration;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1_000.0, 720.0])
            .with_min_inner_size([820.0, 600.0])
            .with_title("vickeys"),
        ..Default::default()
    };

    eframe::run_native(
        "vickeys",
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            cc.egui_ctx
                .request_repaint_after(Duration::from_millis(250));
            Ok(Box::new(Shell::new(cc.egui_ctx.clone())))
        }),
    )
}

struct Shell {
    state: AppState,
}

impl Shell {
    fn new(ctx: egui::Context) -> Self {
        Self {
            state: AppState::new(ctx),
        }
    }
}

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.state.show(ui);
    }
}
