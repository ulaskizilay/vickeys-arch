//! Interactive preview and editor for the four-zone lighting profile.

use crate::app::AppState;
use crate::external_keyboard::{self, Connection, StaticColor};
use crate::theme;
use eframe::egui::{self, RichText};
use std::sync::mpsc::{self, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};
use vickeys_core::{discover_backend, EffectEngine, EffectSpec, ProfileConfig, Rgb, WaveDirection};

const MINT: Rgb = Rgb::new(100, 229, 216);
const VIOLET: Rgb = Rgb::new(158, 123, 255);
const ROSE: Rgb = Rgb::new(255, 121, 182);
const BLUE: Rgb = Rgb::new(105, 177, 255);

type EffectPreset = (&'static str, fn() -> EffectSpec);

const EFFECTS: [EffectPreset; 7] = [
    ("Tek renk", || EffectSpec::Solid { color: VIOLET }),
    ("Bölge renkleri", || EffectSpec::Zones {
        colors: [VIOLET, BLUE, ROSE, MINT],
    }),
    ("Dalga", || EffectSpec::Wave {
        colors: vec![VIOLET, BLUE, MINT, ROSE],
        speed: 1.0,
        direction: WaveDirection::LeftToRight,
    }),
    ("Radyal", || EffectSpec::Radial {
        inner: MINT,
        outer: VIOLET,
        speed: 1.0,
        outward: true,
    }),
    ("Nefes", || EffectSpec::Breathing {
        primary: VIOLET,
        secondary: None,
        speed: 1.0,
    }),
    ("Gökkuşağı", || EffectSpec::Spectrum { speed: 1.0 }),
    ("Kapalı", || EffectSpec::Off),
];

impl AppState {
    pub(crate) fn lighting_tab(&mut self, ui: &mut egui::Ui) {
        self.lighting_preview(ui);
        ui.add_space(14.0);
        ui.columns(2, |columns| {
            theme::card(&mut columns[0], |ui| self.effect_editor(ui));
            theme::card(&mut columns[1], |ui| {
                self.light_settings(ui);
                ui.add_space(4.0);
                ui.separator();
                self.external_palette(ui);
            });
        });
    }

    pub(crate) fn lighting_toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            theme::toolbar_title(ui, "Aydınlatma");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let can_apply = self.external_pending.is_none();
                if ui
                    .add_enabled(can_apply, theme::primary_button("Kaydet ve uygula"))
                    .clicked()
                {
                    match self.save_and_apply() {
                        Ok(message) => {
                            self.lighting_error = None;
                            self.set_notice(message);
                        }
                        Err(error) => self.lighting_error = Some(error),
                    }
                }
                let palette = self.external_connection.palette();
                let color = sync_color(&self.lighting.effect, palette);
                let label = if can_apply {
                    "Harici klavyeyle eşitle"
                } else {
                    "Eşitleniyor…"
                };
                let ready = !palette.is_empty();
                let response = ui.add_enabled(
                    ready && can_apply && color.is_some(),
                    egui::Button::new(label),
                );
                let help = if ready {
                    "Eşitlemek için Tek renk modunda uyumlu bir renk seçin."
                } else {
                    "Eşitleme, RGB erişimi olan uyumlu bir harici klavye gerektirir."
                };
                if response.on_disabled_hover_text(help).clicked() {
                    if let Some(color) = color {
                        self.sync_external_keyboard(color);
                    }
                }
            });
        });
        if let Some(error) = self
            .lighting_error
            .as_ref()
            .or(self.external_error.as_ref())
        {
            ui.colored_label(theme::DANGER, error);
        } else if self.lighting != self.saved_lighting {
            ui.label(theme::hint("Kaydedilmemiş değişiklikler"));
        } else {
            self.show_notice(ui);
        }
    }

    fn lighting_preview(&mut self, ui: &mut egui::Ui) {
        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                theme::card_title(ui, "Dahili klavye önizlemesi");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.backend.is_some() {
                        ui.colored_label(theme::OK, "Donanım hazır");
                    } else {
                        if ui.small_button("Yeniden dene").clicked() {
                            match discover_backend() {
                                Ok(backend) => {
                                    self.backend = Some(backend);
                                    self.backend_error = None;
                                }
                                Err(error) => self.backend_error = Some(error.to_string()),
                            }
                        }
                        ui.colored_label(theme::WARN, "Donanıma erişilemiyor");
                    }
                });
            });
            let effect = &self.lighting.effect;
            let animated = EffectEngine::is_animated(effect);
            let show_zones = matches!(
                effect,
                EffectSpec::Zones { .. } | EffectSpec::Wave { .. } | EffectSpec::Radial { .. }
            );
            let zones = EffectEngine::sample(
                effect,
                self.preview_start.elapsed().as_secs_f32(),
                self.lighting.brightness,
            );
            ui.add_space(4.0);
            self.keyboard_visual(ui, Some(zones));
            if show_zones {
                ui.horizontal_wrapped(|ui| {
                    for (index, label) in ["Sol", "Orta", "Sağ", "WASD"].iter().enumerate() {
                        let color = zones.get(index).unwrap_or(Rgb::BLACK);
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                        ui.painter().circle_filled(
                            rect.center(),
                            4.0,
                            egui::Color32::from_rgb(color.r, color.g, color.b),
                        );
                        ui.label(theme::hint(*label));
                        ui.add_space(14.0);
                    }
                });
            }
            if let Some(error) = &self.backend_error {
                ui.colored_label(theme::WARN, error);
            }
            if animated {
                ui.ctx().request_repaint_after(Duration::from_millis(33));
            }
        });
    }

    fn effect_editor(&mut self, ui: &mut egui::Ui) {
        theme::card_title(ui, "Efekt");
        ui.horizontal_wrapped(|ui| {
            for (label, initial) in EFFECTS {
                let candidate = initial();
                let selected = std::mem::discriminant(&candidate)
                    == std::mem::discriminant(&self.lighting.effect);
                if ui
                    .add(egui::Button::new(label).selected(selected))
                    .clicked()
                    && !selected
                {
                    self.lighting.effect = candidate;
                    self.preview_start = Instant::now();
                }
            }
        });
        ui.add_space(4.0);
        match &mut self.lighting.effect {
            EffectSpec::Off => {}
            EffectSpec::Solid { color } => color_row(ui, "Renk", color),
            EffectSpec::Zones { colors } => {
                for (name, color) in ["Sol", "Orta", "Sağ", "WASD"].into_iter().zip(colors) {
                    color_row(ui, name, color);
                }
            }
            EffectSpec::Wave {
                colors,
                speed,
                direction,
            } => {
                ui.horizontal(|ui| {
                    ui.selectable_value(direction, WaveDirection::LeftToRight, "Soldan sağa");
                    ui.selectable_value(direction, WaveDirection::RightToLeft, "Sağdan sola");
                });
                speed_slider(ui, speed);
                let mut remove = None;
                for (index, color) in colors.iter_mut().enumerate() {
                    ui.push_id(index, |ui| {
                        ui.horizontal(|ui| {
                            color_row(ui, &format!("Renk {}", index + 1), color);
                            if ui.small_button("Sil").clicked() {
                                remove = Some(index);
                            }
                        })
                    });
                }
                if let Some(index) = remove {
                    colors.remove(index);
                }
                if ui.small_button("+ Renk ekle").clicked() {
                    colors.push(VIOLET);
                }
            }
            EffectSpec::Radial {
                inner,
                outer,
                speed,
                outward,
            } => {
                color_row(ui, "Merkez", inner);
                color_row(ui, "Kenar", outer);
                speed_slider(ui, speed);
                ui.checkbox(outward, "Merkezden dışa");
            }
            EffectSpec::Breathing {
                primary,
                secondary,
                speed,
            } => {
                color_row(ui, "Birincil renk", primary);
                let mut two_colors = secondary.is_some();
                if ui.checkbox(&mut two_colors, "İkinci renk").changed() {
                    *secondary = two_colors.then_some(MINT);
                }
                if let Some(color) = secondary {
                    color_row(ui, "İkincil renk", color);
                }
                speed_slider(ui, speed);
            }
            EffectSpec::Spectrum { speed } => speed_slider(ui, speed),
        }
    }

    fn light_settings(&mut self, ui: &mut egui::Ui) {
        theme::card_title(ui, "Aydınlatma ayarları");
        ui.spacing_mut().slider_width = (ui.available_width() * 0.56).min(240.0);
        ui.add(
            egui::Slider::new(&mut self.lighting.brightness, 0..=100)
                .suffix("%")
                .text("Parlaklık"),
        );
        let animated = EffectEngine::is_animated(&self.lighting.effect);
        if animated {
            ui.add(
                egui::Slider::new(&mut self.lighting.fps, 1..=60)
                    .suffix(" Hz")
                    .text("Kare hızı"),
            );
        }
    }

    fn external_palette(&mut self, ui: &mut egui::Ui) {
        theme::card_title(ui, "Harici klavye");
        match self.external_connection {
            Connection::Disconnected => {
                ui.label(theme::hint(
                    "Eşitlemek için uyumlu bir USB klavye bağlayın.",
                ));
            }
            Connection::NeedsPermission => {
                ui.colored_label(theme::WARN, "RGB erişimi yok. Klavyeyi yeniden bağlayın.");
            }
            Connection::Multiple => {
                ui.label(theme::hint(
                    "Eşitlemek istediğiniz harici klavyeyi bağlı bırakın.",
                ));
            }
            Connection::Ready(palette) => {
                let EffectSpec::Solid { color } = &mut self.lighting.effect else {
                    ui.label(theme::hint("Eşitlemek için Tek renk modunu seçin."));
                    return;
                };
                ui.label(theme::hint("Eşitlemeye uygun renkler"));
                ui.horizontal_wrapped(|ui| {
                    for &item in palette {
                        let rgb = item.rgb();
                        let active = *color == rgb;
                        let swatch = egui::Color32::from_rgb(rgb.r, rgb.g, rgb.b);
                        let button = egui::Button::new(item.label()).selected(active).stroke(
                            egui::Stroke::new(
                                if active { 2.0 } else { 1.0 },
                                swatch.gamma_multiply(0.85),
                            ),
                        );
                        if ui.add(button).clicked() {
                            *color = rgb;
                            self.external_error = None;
                        }
                    }
                });
            }
        }
    }

    fn sync_external_keyboard(&mut self, color: StaticColor) {
        self.external_error = None;
        match self.save_and_apply() {
            Ok(message) => {
                self.lighting_error = None;
                self.set_notice(message);
            }
            Err(error) => {
                self.lighting_error = Some(error);
                return;
            }
        }

        let brightness = self.lighting.brightness;
        let ctx = self.ctx.clone();
        let (sender, receiver) = mpsc::channel();
        match thread::Builder::new()
            .name("vickeys-external-rgb".into())
            .spawn(move || {
                let _ = sender.send(external_keyboard::apply_static(color, brightness));
                ctx.request_repaint();
            }) {
            Ok(_) => self.external_pending = Some(receiver),
            Err(error) => self.external_error = Some(error.to_string()),
        }
    }

    pub(crate) fn poll_external_keyboard(&mut self) {
        if self.external_scan.elapsed() >= Duration::from_secs(2) {
            let connection = external_keyboard::connection();
            if connection != self.external_connection {
                self.external_error = None;
                self.external_connection = connection;
            }
            self.external_scan = Instant::now();
        }
        let Some(pending) = &self.external_pending else {
            return;
        };
        let result = match pending.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Harici klavyeye renk gönderilemedi.".into()),
        };
        self.external_pending = None;
        match result {
            Ok(()) => self.set_notice("Harici klavyenin rengi güncellendi."),
            Err(error) => self.external_error = Some(error),
        }
    }

    fn save_and_apply(&mut self) -> Result<&'static str, String> {
        self.lighting = self.lighting.clone().normalized();
        self.lighting
            .save(&self.lighting_path)
            .map_err(|error| error.to_string())?;
        self.saved_lighting = self.lighting.clone();
        let Some(backend) = &self.backend else {
            return Ok("Profil kaydedildi. Klavyeye uygulamak için RGB erişimi gerekiyor.");
        };
        let Some(_lock) = ProfileConfig::try_lock_hardware().map_err(|error| error.to_string())?
        else {
            return Ok("Profil kaydedildi. Aydınlatma servisi profili uygulayacak.");
        };
        let zones = EffectEngine::sample(&self.lighting.effect, 0.0, self.lighting.brightness);
        backend
            .apply_zones(zones)
            .map_err(|error| format!("Profil kaydedildi ancak RGB uygulanamadı. {error}"))?;
        if EffectEngine::is_animated(&self.lighting.effect) {
            Ok("İlk kare uygulandı. Animasyon için vickeys kullanıcı servisini başlatın.")
        } else {
            Ok("Aydınlatma uygulandı.")
        }
    }
}

fn sync_color(effect: &EffectSpec, palette: &[StaticColor]) -> Option<StaticColor> {
    match effect {
        EffectSpec::Solid { color } => palette.iter().copied().find(|item| item.rgb() == *color),
        _ => None,
    }
}

fn speed_slider(ui: &mut egui::Ui, speed: &mut f32) {
    ui.add(egui::Slider::new(speed, 0.1..=5.0).text("Hız"));
}

fn color_row(ui: &mut egui::Ui, label: &str, color: &mut Rgb) {
    ui.horizontal(|ui| {
        AppState::default_color_button(ui, color);
        ui.label(label);
        ui.label(
            RichText::new(format!("#{}", color.to_hex()))
                .monospace()
                .color(theme::MUTED),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_device_palette_colors_from_solid_effects_can_be_synced() {
        let red = StaticColor::Red.rgb();
        let palette = &[StaticColor::Red, StaticColor::Blue];
        let solid = EffectSpec::Solid { color: red };
        assert!(sync_color(&solid, palette) == Some(StaticColor::Red));
        assert!(sync_color(&solid, &[]).is_none());
        assert!(sync_color(&EffectSpec::Zones { colors: [red; 4] }, palette).is_none());
        assert!(sync_color(&EffectSpec::Off, palette).is_none());
        assert!(sync_color(
            &EffectSpec::Solid {
                color: StaticColor::White.rgb()
            },
            palette
        )
        .is_none());
        assert!(sync_color(&EffectSpec::Solid { color: VIOLET }, palette).is_none());
    }
}
