//! Interactive preview and editor for the four-zone lighting profile.

use crate::app::AppState;
use crate::havit;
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
            theme::card(&mut columns[1], |ui| self.light_settings(ui));
        });
    }

    fn lighting_preview(&mut self, ui: &mut egui::Ui) {
        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    theme::card_title(ui, "Klavye önizlemesi");
                    ui.label(theme::hint("HP Victus / OMEN · 4 RGB bölgesi"));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.backend.is_some() {
                        theme::pill(ui, "RGB erişimi var", theme::OK);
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
                        theme::pill(ui, "RGB erişimi yok", theme::WARN);
                    }
                });
            });
            let effect = &self.lighting.effect;
            let animated = EffectEngine::is_animated(effect);
            let zones = EffectEngine::sample(
                effect,
                self.preview_start.elapsed().as_secs_f32(),
                self.lighting.brightness,
            );
            ui.add_space(4.0);
            self.keyboard_visual(ui, Some(zones));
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
        ui.add(
            egui::Slider::new(&mut self.lighting.brightness, 0..=100)
                .suffix("%")
                .text("Parlaklık"),
        );
        let animated = EffectEngine::is_animated(&self.lighting.effect);
        ui.add_enabled(
            animated,
            egui::Slider::new(&mut self.lighting.fps, 1..=60)
                .suffix(" Hz")
                .text("Kare hızı"),
        );
        ui.add_space(6.0);
        if ui.add(theme::primary_button("Kaydet ve uygula")).clicked() {
            match self.save_and_apply() {
                Ok(message) => {
                    self.lighting_error = None;
                    self.set_notice(message);
                }
                Err(error) => self.lighting_error = Some(error),
            }
        }
        ui.add_space(6.0);
        let label = if self.havit_pending.is_some() {
            "Havit senkronlanıyor…"
        } else {
            "Havit ile senkronla"
        };
        if ui
            .add_enabled(
                self.havit_present && self.havit_pending.is_none(),
                egui::Button::new(label),
            )
            .clicked()
        {
            self.sync_havit();
        }
        if self.havit_present {
            ui.label(theme::hint("Efekt Havit’in yerel RGB moduna aktarılır. Bölge renkleri Havit’te tek renkte birleştirilir."));
        } else {
            ui.label(theme::hint("Uyumlu Havit USB klavye bağlı değil."));
        }
        if let Some(error) = &self.havit_error {
            ui.colored_label(theme::WARN, error);
        }
        if let Some(error) = &self.lighting_error {
            ui.colored_label(theme::DANGER, error);
        }
    }

    fn sync_havit(&mut self) {
        self.havit_error = None;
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

        let profile = self.lighting.clone();
        let ctx = self.ctx.clone();
        let (sender, receiver) = mpsc::channel();
        match thread::Builder::new()
            .name("vickeys-havit".into())
            .spawn(move || {
                let _ = sender.send(havit::apply(&profile));
                ctx.request_repaint();
            }) {
            Ok(_) => self.havit_pending = Some(receiver),
            Err(error) => self.havit_error = Some(error.to_string()),
        }
    }

    pub(crate) fn poll_havit(&mut self) {
        if self.havit_scan.elapsed() >= Duration::from_secs(2) {
            self.havit_present = havit::detected();
            self.havit_scan = Instant::now();
        }
        let Some(pending) = &self.havit_pending else {
            return;
        };
        let result = match pending.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Havit bağlantısı kesildi.".into()),
        };
        self.havit_pending = None;
        match result {
            Ok(()) => self.set_notice("Aydınlatma ayarları Havit’e aktarıldı."),
            Err(error) => self.havit_error = Some(error),
        }
    }

    fn save_and_apply(&mut self) -> Result<&'static str, String> {
        self.lighting = self.lighting.clone().normalized();
        self.lighting
            .save(&self.lighting_path)
            .map_err(|error| error.to_string())?;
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
