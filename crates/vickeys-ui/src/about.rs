//! About tab: versions, file locations, and project links.

use crate::app::{soundpack_dir, AppState};
use crate::theme;
use eframe::egui::{self, RichText};
use vickeys_sound::daemon_pid_path;

impl AppState {
    pub(crate) fn about_tab(&mut self, ui: &mut egui::Ui) {
        theme::card(ui, |ui| {
            ui.label(RichText::new("vickeys").size(30.0).strong());
            ui.label(
                RichText::new(format!("Sürüm {}", env!("CARGO_PKG_VERSION")))
                    .size(12.5)
                    .color(theme::MUTED),
            );
            ui.add_space(10.0);
            ui.label(
                "HP Victus / OMEN klavyeleri için Mechvibes tarzı tuş sesleri ve 4 bölgeli RGB \
                 aydınlatma denetimi. Tamamı Rust ile yazıldı; tarayıcı veya Electron katmanı yok.",
            );
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                theme::pill(ui, "vickeys-core", theme::ACCENT);
                theme::pill(ui, "vickeys-cli", theme::ACCENT);
                theme::pill(ui, "vickeys-sound", theme::ACCENT);
                theme::pill(ui, "vickeys-ui", theme::ACCENT);
            });
        });

        ui.add_space(14.0);
        theme::card(ui, |ui| {
            theme::card_title(ui, "Dosya konumları");
            ui.add_space(8.0);
            location(
                ui,
                "Ses ayarları",
                &self.settings_path.display().to_string(),
            );
            location(
                ui,
                "Aydınlatma profili",
                &self.lighting_path.display().to_string(),
            );
            location(ui, "Ses paketleri", &soundpack_dir().display().to_string());
            location(
                ui,
                "Arka plan servisi PID",
                &daemon_pid_path().display().to_string(),
            );
        });

        ui.add_space(14.0);
        theme::card(ui, |ui| {
            theme::card_title(ui, "Bağlantılar");
            ui.add_space(6.0);
            ui.hyperlink_to(
                "Depo (GitHub)",
                "https://github.com/ulaskizilay/vickeys-arch",
            );
            ui.hyperlink_to("Belgeler", "https://ulaskizilay.github.io/vickeys-arch/");
        });

        ui.add_space(14.0);
        theme::card(ui, |ui| {
            theme::card_title(ui, "Nasıl çalışır");
            ui.add_space(6.0);
            ui.label("• Tuşlar /dev/input/event* üzerinden evdev ile okunur; input grubu gerekir.");
            ui.label(
                "• Ses, cpal üzerinden sabit tamponlu bir mikserle çalınır; tuş anında gecikme olmaz.",
            );
            ui.label(
                "• Mechvibes V2 paketleri tek OGG dosyasını milisaniye aralıklarıyla dilimler.",
            );
            ui.label(
                "• vickeys-soundd arka planda çalışır ve sound.toml değişince kendini yeniler.",
            );
            ui.label("• Aydınlatma, vickeys-dkms veya hp-wmi sysfs arayüzüne 4 bölge rengi yazar.");
        });

        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.label(theme::hint("Lisans: MIT"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(theme::hint("Ulas Kizilay"));
            });
        });
    }
}

fn location(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.5));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .monospace()
                    .size(11.0)
                    .color(theme::MUTED),
            );
        });
    });
}
