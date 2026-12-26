//! Lighting tab: editor for the persisted 4-zone effect and hardware preview.

use crate::app::AppState;
use crate::theme;
use eframe::egui::{self, RichText};
use std::time::{Duration, Instant};
use vickeys_core::{discover_backend, EffectEngine, EffectSpec, Rgb, WaveDirection};

/// Effect families exposed in the editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EffectMode {
    Solid,
    Zones,
    Wave,
    Radial,
    Breathing,
    Spectrum,
}

impl EffectMode {
    const ALL: [Self; 6] = [
        Self::Solid,
        Self::Zones,
        Self::Wave,
        Self::Radial,
        Self::Breathing,
        Self::Spectrum,
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::Solid => "Tek renk",
            Self::Zones => "Bölge renkleri",
            Self::Wave => "Dalga",
            Self::Radial => "Radyal",
            Self::Breathing => "Nefes",
            Self::Spectrum => "Gökkuşağı",
        }
    }
}

impl AppState {
    /// Copies the persisted effect into the editor fields.
    pub(crate) fn load_editor_from_effect(&mut self) {
        let effect = self.lighting.effect.clone();
        self.settings_speed_from(&effect);
        match effect {
            EffectSpec::Off => {
                self.effect_mode = EffectMode::Solid;
            }
            EffectSpec::Solid { color } => {
                self.effect_mode = EffectMode::Solid;
                self.primary = color;
            }
            EffectSpec::Zones { colors } => {
                self.effect_mode = EffectMode::Zones;
                self.zone_colors = colors;
            }
            EffectSpec::Wave {
                colors,
                speed,
                direction,
            } => {
                self.effect_mode = EffectMode::Wave;
                self.speed = speed;
                self.direction = direction;
                if let Some(first) = colors.first() {
                    self.primary = *first;
                }
                if let Some(second) = colors.get(1) {
                    self.secondary = *second;
                }
            }
            EffectSpec::Radial {
                inner,
                outer,
                speed,
                outward,
            } => {
                self.effect_mode = EffectMode::Radial;
                self.primary = inner;
                self.secondary = outer;
                self.speed = speed;
                self.outward = outward;
            }
            EffectSpec::Breathing {
                primary,
                secondary,
                speed,
            } => {
                self.effect_mode = EffectMode::Breathing;
                self.primary = primary;
                self.secondary = secondary.unwrap_or(primary);
                self.speed = speed;
            }
            EffectSpec::Spectrum { speed } => {
                self.effect_mode = EffectMode::Spectrum;
                self.speed = speed;
            }
        }
    }

    fn settings_speed_from(&mut self, effect: &EffectSpec) {
        if let EffectSpec::Wave { speed, .. }
        | EffectSpec::Radial { speed, .. }
        | EffectSpec::Breathing { speed, .. }
        | EffectSpec::Spectrum { speed } = effect
        {
            self.speed = *speed;
        }
    }

    /// Effect described by the current editor fields.
    pub(crate) fn build_effect(&self) -> EffectSpec {
        match self.effect_mode {
            EffectMode::Solid => EffectSpec::Solid {
                color: self.primary,
            },
            EffectMode::Zones => EffectSpec::Zones {
                colors: self.zone_colors,
            },
            EffectMode::Wave => EffectSpec::Wave {
                colors: vec![self.primary, self.secondary],
                speed: self.speed,
                direction: self.direction,
            },
            EffectMode::Radial => EffectSpec::Radial {
                inner: self.primary,
                outer: self.secondary,
                speed: self.speed,
                outward: self.outward,
            },
            EffectMode::Breathing => EffectSpec::Breathing {
                primary: self.primary,
                secondary: Some(self.secondary),
                speed: self.speed,
            },
            EffectMode::Spectrum => EffectSpec::Spectrum { speed: self.speed },
        }
    }

    pub(crate) fn lighting_tab(&mut self, ui: &mut egui::Ui) {
        self.backend_card(ui);
        ui.add_space(14.0);

        theme::card(ui, |ui| {
            theme::card_title(ui, "Efekt");
            ui.label(theme::hint(
                "HP Victus / OMEN 4 bölgeli klavye: Sol, Orta, Sağ, WASD",
            ));
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.label("Mod");
                egui::ComboBox::from_id_salt("effect-mode")
                    .width(220.0)
                    .selected_text(self.effect_mode.label())
                    .show_ui(ui, |ui| {
                        for mode in EffectMode::ALL {
                            if ui
                                .selectable_label(self.effect_mode == mode, mode.label())
                                .clicked()
                            {
                                self.effect_mode = mode;
                            }
                        }
                    });
            });

            ui.add_space(8.0);
            match self.effect_mode {
                EffectMode::Solid | EffectMode::Spectrum => {
                    if self.effect_mode == EffectMode::Solid {
                        Self::color_row(ui, "Renk", &mut self.primary);
                    }
                }
                EffectMode::Zones => {
                    ui.horizontal(|ui| {
                        let labels = ["Sol", "Orta", "Sağ", "WASD"];
                        for (label, color) in labels.iter().zip(self.zone_colors.iter_mut()) {
                            ui.vertical(|ui| {
                                ui.label(theme::hint(*label));
                                Self::default_color_button(ui, color);
                            });
                        }
                    });
                }
                EffectMode::Wave | EffectMode::Radial | EffectMode::Breathing => {
                    Self::color_row(ui, "Birincil renk", &mut self.primary);
                    Self::color_row(ui, "İkincil renk", &mut self.secondary);
                }
            }

            if matches!(
                self.effect_mode,
                EffectMode::Wave
                    | EffectMode::Radial
                    | EffectMode::Breathing
                    | EffectMode::Spectrum
            ) {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Hız");
                    ui.add(
                        egui::Slider::new(&mut self.speed, 0.1..=5.0)
                            .step_by(0.1)
                            .show_value(true),
                    );
                });
            }
            if self.effect_mode == EffectMode::Wave {
                ui.horizontal(|ui| {
                    ui.label("Yön");
                    ui.selectable_value(
                        &mut self.direction,
                        WaveDirection::LeftToRight,
                        "Soldan sağa",
                    );
                    ui.selectable_value(
                        &mut self.direction,
                        WaveDirection::RightToLeft,
                        "Sağdan sola",
                    );
                });
            }
            if self.effect_mode == EffectMode::Radial {
                ui.checkbox(&mut self.outward, "Merkezden dışa doğru");
            }

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label("Parlaklık");
                ui.add(
                    egui::Slider::new(&mut self.lighting.brightness, 0..=100)
                        .show_value(true)
                        .suffix("%"),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Kare hızı");
                ui.add(
                    egui::Slider::new(&mut self.lighting.fps, 1..=60)
                        .show_value(true)
                        .suffix(" Hz"),
                );
            });
        });

        ui.add_space(14.0);
        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                theme::card_title(ui, "Önizleme");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Bir kez uygula").clicked() {
                        self.apply_lighting(0.0);
                    }
                    theme::toggle(ui, &mut self.live_preview);
                    ui.label("Canlı");
                });
            });
            ui.add_space(8.0);
            let elapsed = self
                .preview_start
                .map_or(0.0, |start| start.elapsed().as_secs_f32());
            let zones =
                EffectEngine::sample(&self.build_effect(), elapsed, self.lighting.brightness);
            ui.horizontal(|ui| {
                let labels = ["Sol", "Orta", "Sağ", "WASD"];
                for (index, label) in labels.iter().enumerate() {
                    ui.vertical(|ui| {
                        ui.label(theme::hint(*label));
                        let color = zones.get(index).unwrap_or(Rgb::BLACK);
                        Self::color_chip(ui, color, egui::Vec2::new(58.0, 34.0));
                    });
                }
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Kaydet").clicked() {
                    self.save_lighting();
                }
                if let Some(error) = &self.lighting_error {
                    ui.colored_label(theme::DANGER, error);
                }
            });
            ui.label(theme::hint(format!(
                "Profil dosyası: {}",
                self.lighting_path.display()
            )));
        });

        if self.live_preview {
            let start = *self.preview_start.get_or_insert_with(Instant::now);
            let elapsed = start.elapsed().as_secs_f32();
            self.apply_lighting(elapsed);
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        } else {
            self.preview_start = None;
        }
    }

    fn backend_card(&mut self, ui: &mut egui::Ui) {
        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                theme::card_title(ui, "Donanım");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Yeniden yokla").clicked() {
                        match discover_backend() {
                            Ok(backend) if backend.probe() => {
                                self.backend_error = None;
                                self.backend = Some(backend);
                            }
                            Ok(_) => {
                                self.backend = None;
                                self.backend_error = Some(
                                    "Aydınlatma arayüzü bulunamadı; vickeys-dkms modülü yüklü mü?"
                                        .to_string(),
                                );
                            }
                            Err(error) => {
                                self.backend = None;
                                self.backend_error = Some(error.to_string());
                            }
                        }
                    }
                });
            });

            match &self.backend {
                Some(backend) => {
                    ui.horizontal(|ui| {
                        theme::pill(ui, "hazır", theme::OK);
                        ui.label(theme::hint(backend.name()));
                    });
                }
                None => {
                    if let Some(error) = &self.backend_error {
                        ui.colored_label(theme::WARN, error);
                    }
                    ui.label(theme::hint(
                        "Efektleri kaydedebilirsiniz; donanım hazır olduğunda uygulanır.",
                    ));
                }
            }
        });
    }

    fn color_row(ui: &mut egui::Ui, label: &str, color: &mut Rgb) {
        ui.horizontal(|ui| {
            ui.label(label);
            Self::default_color_button(ui, color);
            ui.label(
                RichText::new(format!("#{}", color.to_hex()))
                    .monospace()
                    .size(11.0)
                    .color(theme::MUTED),
            );
        });
    }

    fn apply_lighting(&mut self, elapsed: f32) {
        self.lighting.effect = self.build_effect();
        let zones = EffectEngine::sample(&self.lighting.effect, elapsed, self.lighting.brightness);
        let result = self
            .backend
            .as_ref()
            .map(|backend| backend.apply_zones(zones));
        match result {
            Some(Ok(())) => self.lighting_error = None,
            Some(Err(error)) => self.lighting_error = Some(error.to_string()),
            None => {
                self.lighting_error = Some(
                    "Aydınlatma arayüzü yok; efekt yalnızca önizlemede gösteriliyor.".to_string(),
                );
            }
        }
    }

    fn save_lighting(&mut self) {
        self.lighting.effect = self.build_effect();
        self.lighting = self.lighting.clone().normalized();
        match self.lighting.save(&self.lighting_path) {
            Ok(()) => {
                self.lighting_error = None;
                self.set_notice("Aydınlatma profili kaydedildi.");
            }
            Err(error) => self.lighting_error = Some(error.to_string()),
        }
    }
}
