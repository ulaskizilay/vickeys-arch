//! Input device status, permission guidance, and the on-screen keyboard.

use crate::app::AppState;
use crate::theme;
use eframe::egui::{self, Align2, CornerRadius, FontId, Pos2, Rect, RichText, Stroke, Vec2};
use std::collections::HashSet;
use vickeys_core::{Rgb, ZoneColors};
use vickeys_sound::KEY_TABLE;

/// One key cell: DOM code and relative width.
const ROWS: &[&[(&str, f32)]] = &[
    &[
        ("Escape", 1.2),
        ("F1", 1.0),
        ("F2", 1.0),
        ("F3", 1.0),
        ("F4", 1.0),
        ("F5", 1.0),
        ("F6", 1.0),
        ("F7", 1.0),
        ("F8", 1.0),
        ("F9", 1.0),
        ("F10", 1.0),
        ("F11", 1.0),
        ("F12", 1.0),
        ("Delete", 1.8),
    ],
    &[
        ("Backquote", 1.0),
        ("Digit1", 1.0),
        ("Digit2", 1.0),
        ("Digit3", 1.0),
        ("Digit4", 1.0),
        ("Digit5", 1.0),
        ("Digit6", 1.0),
        ("Digit7", 1.0),
        ("Digit8", 1.0),
        ("Digit9", 1.0),
        ("Digit0", 1.0),
        ("Minus", 1.0),
        ("Equal", 1.0),
        ("Backspace", 2.0),
    ],
    &[
        ("Tab", 1.5),
        ("KeyQ", 1.0),
        ("KeyW", 1.0),
        ("KeyE", 1.0),
        ("KeyR", 1.0),
        ("KeyT", 1.0),
        ("KeyY", 1.0),
        ("KeyU", 1.0),
        ("KeyI", 1.0),
        ("KeyO", 1.0),
        ("KeyP", 1.0),
        ("BracketLeft", 1.0),
        ("BracketRight", 1.0),
        ("Backslash", 1.8),
    ],
    &[
        ("CapsLock", 1.8),
        ("KeyA", 1.0),
        ("KeyS", 1.0),
        ("KeyD", 1.0),
        ("KeyF", 1.0),
        ("KeyG", 1.0),
        ("KeyH", 1.0),
        ("KeyJ", 1.0),
        ("KeyK", 1.0),
        ("KeyL", 1.0),
        ("Semicolon", 1.0),
        ("Quote", 1.0),
        ("Enter", 2.2),
    ],
    &[
        ("ShiftLeft", 2.3),
        ("KeyZ", 1.0),
        ("KeyX", 1.0),
        ("KeyC", 1.0),
        ("KeyV", 1.0),
        ("KeyB", 1.0),
        ("KeyN", 1.0),
        ("KeyM", 1.0),
        ("Comma", 1.0),
        ("Period", 1.0),
        ("Slash", 1.0),
        ("ShiftRight", 2.5),
    ],
    &[
        ("ControlLeft", 1.4),
        ("MetaLeft", 1.2),
        ("AltLeft", 1.2),
        ("Space", 6.0),
        ("AltRight", 1.2),
        ("ControlRight", 1.4),
        ("ArrowLeft", 0.85),
        ("ArrowUp", 0.85),
        ("ArrowDown", 0.85),
        ("ArrowRight", 0.85),
    ],
];

const NUMPAD: &[&[&str]] = &[
    &["Home", "End", "PageUp", "PageDown"],
    &[
        "NumLock",
        "NumpadDivide",
        "NumpadMultiply",
        "NumpadSubtract",
    ],
    &["Numpad7", "Numpad8", "Numpad9", "NumpadAdd"],
    &["Numpad4", "Numpad5", "Numpad6", "NumpadAdd"],
    &["Numpad1", "Numpad2", "Numpad3", "NumpadEnter"],
    &["Numpad0", "Numpad0", "NumpadDecimal", "NumpadEnter"],
];

impl AppState {
    pub(crate) fn keyboard_tab(&mut self, ui: &mut egui::Ui) {
        let status = self.listener.as_ref().map(|listener| listener.status());

        if self.daemon_pid.is_some() {
            ui.horizontal_wrapped(|ui| {
                theme::pill(ui, "vickeys-soundd etkin", theme::OK);
                ui.label(theme::hint(
                    "Tuşlar servis tarafından okunuyor; bu sekme yalnızca durumu gösterir.",
                ));
            });
            ui.add_space(12.0);
        }

        if let Some(status) = &status {
            if status.permission_denied() {
                self.permission_card(ui);
                ui.add_space(14.0);
            }
        }

        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                theme::card_title(ui, "Giriş aygıtları");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.listener.is_none() && ui.button("Dinleyiciyi başlat").clicked() {
                        self.start_listener();
                    }
                });
            });
            ui.label(theme::hint(
                "Tuşlar doğrudan /dev/input/event* üzerinden okunur",
            ));
            ui.add_space(10.0);

            match &status {
                Some(status) if status.is_listening() => {
                    for device in &status.devices {
                        ui.horizontal(|ui| {
                            theme::pill(ui, "okunuyor", theme::OK);
                            ui.label(&device.name);
                            ui.label(
                                RichText::new(device.path.display().to_string())
                                    .monospace()
                                    .size(11.0)
                                    .color(theme::MUTED),
                            );
                        });
                    }
                }
                Some(status) if !status.errors.is_empty() => {
                    ui.label("Klavye aygıtı açılamadı:");
                    for error in status.errors.iter().take(4) {
                        ui.label(
                            RichText::new(error)
                                .monospace()
                                .size(11.0)
                                .color(theme::DANGER),
                        );
                    }
                    if status.errors.len() > 4 {
                        ui.label(theme::hint(format!(
                            "ve {} aygıt daha; ayrıntı için terminalden vickeys-ui çalıştırın",
                            status.errors.len() - 4
                        )));
                    }
                }
                Some(_) => {
                    ui.label(theme::hint("Klavye aranıyor…"));
                }
                None => {
                    ui.label(theme::hint(
                        "Dinleyici çalışmıyor. vickeys-soundd kullanıyorsanız bu beklenen durumdur.",
                    ));
                }
            }
        });

        ui.add_space(14.0);
        theme::card(ui, |ui| {
            theme::card_title(ui, "Tuş önizlemesi");
            ui.label(theme::hint("Bir tuşa bastığınızda önizlemede yanar."));
            ui.add_space(10.0);
            self.keyboard_visual(ui, None);
        });

        ui.add_space(14.0);
        self.excluded_card(ui, status.as_ref());
    }

    fn permission_card(&self, ui: &mut egui::Ui) {
        theme::card(ui, |ui| {
            ui.label(
                RichText::new("Klavye okuma izni gerekiyor")
                    .size(15.0)
                    .strong()
                    .color(theme::WARN),
            );
            ui.add_space(6.0);
            ui.label(
                "Pencere dışındaki tuşları okumak için kullanıcı hesabınızı input grubuna ekleyin.",
            );
            ui.add_space(4.0);
            ui.code("sudo usermod -aG input $USER");
            ui.add_space(6.0);
            ui.label(theme::hint(
                "Ardından oturumu kapatıp açın (veya yeniden başlatın). Kontrol: id -nG",
            ));
            ui.label(theme::hint(
                "input grubu sistemdeki giriş aygıtlarını okuma yetkisi verir. Pencere içindeki önizleme bu izne ihtiyaç duymaz.",
            ));
        });
    }

    fn excluded_card(&mut self, ui: &mut egui::Ui, status: Option<&vickeys_sound::ListenerStatus>) {
        let previous = self.settings.excluded_devices.clone();
        theme::card(ui, |ui| {
            theme::card_title(ui, "Yok sayılan klavyeler");
            ui.label(theme::hint(
                "Birden fazla klavye varsa, ses çalmasını istemediğiniz aygıtı işaretleyin",
            ));
            ui.add_space(8.0);

            match status {
                Some(status) if !status.devices.is_empty() => {
                    for device in &status.devices {
                        let mut excluded = self
                            .settings
                            .excluded_devices
                            .iter()
                            .any(|name| name == &device.name);
                        if ui.checkbox(&mut excluded, &device.name).changed() {
                            if excluded {
                                self.settings.excluded_devices.push(device.name.clone());
                            } else {
                                self.settings
                                    .excluded_devices
                                    .retain(|name| name != &device.name);
                            }
                        }
                    }
                }
                _ => {
                    ui.label(theme::hint(
                        "Aygıt listesi boş; dinleyici başladığında aygıt adları burada görünür.",
                    ));
                }
            }

            if self.settings.excluded_devices != previous {
                if let Err(error) = self.settings.save(&self.settings_path) {
                    self.settings_error = Some(error.to_string());
                }
                self.set_notice("Yok sayılan klavye listesi kaydedildi; yeniden başlatma gerekir.");
            }
        });
    }

    pub(crate) fn keyboard_visual(&mut self, ui: &mut egui::Ui, zones: Option<ZoneColors>) {
        let active: HashSet<&str> = self
            .pressed
            .lock()
            .map(|map| map.keys().copied().collect())
            .unwrap_or_default();
        let width = ui.available_width();
        let pitch = ((width - 48.0) / 19.0).min(47.0);
        let key_height = pitch.clamp(26.0, 40.0);
        let gap = 4.0;
        let deck_height = (key_height + gap) * ROWS.len() as f32 + 30.0;
        let (area, _) = ui.allocate_exact_size(Vec2::new(width, deck_height), egui::Sense::hover());
        let deck_width = 19.0 * pitch + 34.0;
        let deck = Rect::from_center_size(area.center(), Vec2::new(deck_width, deck_height - 4.0));
        let painter = ui.painter();
        painter.rect_filled(
            deck.translate(egui::vec2(0.0, 4.0)),
            14,
            egui::Color32::from_rgb(8, 8, 15),
        );
        painter.rect_filled(deck, 14, egui::Color32::from_rgb(19, 20, 32));
        painter.rect_stroke(
            deck,
            14,
            Stroke::new(1.0, theme::BORDER),
            egui::StrokeKind::Inside,
        );

        let mut clicked = None;
        for (index, (row, numpad)) in ROWS.iter().zip(NUMPAD).enumerate() {
            let y = deck.top() + 12.0 + index as f32 * (key_height + gap);
            let main_width = pitch * 14.7;
            let units = row.iter().map(|(_, weight)| weight).sum::<f32>();
            let mut x = deck.left() + 15.0;
            for (dom, weight) in *row {
                let key_width = main_width * weight / units;
                let middle = x + key_width * 0.5 - deck.left() - 15.0;
                let zone = if ["KeyW", "KeyA", "KeyS", "KeyD"].contains(dom) {
                    3
                } else if middle < main_width * 0.33 {
                    0
                } else if middle < main_width * 0.68 {
                    1
                } else {
                    2
                };
                let cell =
                    Rect::from_min_size(Pos2::new(x, y), Vec2::new(key_width - gap, key_height));
                if draw_key(
                    ui,
                    cell,
                    dom,
                    zones.and_then(|colors| colors.get(zone).ok()),
                    active.contains(dom),
                ) {
                    clicked = Some(*dom);
                }
                x += key_width;
            }
            let numpad_x = deck.left() + 15.0 + 15.0 * pitch;
            for (column, dom) in numpad.iter().enumerate() {
                if (index == 3 && column == 3) || (index == 5 && matches!(column, 1 | 3)) {
                    continue;
                }
                let wide = index == 5 && column == 0;
                let tall = matches!(index, 2 | 4) && column == 3;
                let cell = Rect::from_min_size(
                    Pos2::new(numpad_x + column as f32 * pitch, y),
                    Vec2::new(
                        if wide { pitch * 2.0 - gap } else { pitch - gap },
                        if tall {
                            key_height * 2.0 + gap
                        } else {
                            key_height
                        },
                    ),
                );
                if draw_key(
                    ui,
                    cell,
                    dom,
                    zones.and_then(|colors| colors.get(2).ok()),
                    active.contains(dom),
                ) {
                    clicked = Some(*dom);
                }
            }
        }
        if let Some(dom) = clicked {
            if let Ok(mut keys) = self.pressed.lock() {
                keys.insert(dom, std::time::Instant::now());
            }
            if let Some(key) = KEY_TABLE.iter().find(|key| key.dom == dom) {
                self.preview_key(key);
            }
            ui.ctx().request_repaint();
        }
    }
}

fn draw_key(ui: &egui::Ui, cell: Rect, dom: &str, color: Option<Rgb>, pressed: bool) -> bool {
    use egui::{Color32, StrokeKind};
    let response = ui.interact(cell, ui.scope_id().with(dom), egui::Sense::click());
    let base = Color32::from_rgb(27, 29, 45);
    let accent = color
        .filter(|color| *color != Rgb::BLACK)
        .map(|rgb| Color32::from_rgb(rgb.r, rgb.g, rgb.b));
    let painter = ui.painter();
    let border = accent.map_or(theme::BORDER, |color| {
        theme::BORDER.lerp_to_gamma(color, 0.40)
    });
    painter.rect_filled(cell, CornerRadius::same(5), Color32::from_rgb(8, 9, 16));
    let cap = Rect::from_min_max(cell.min, cell.max - egui::vec2(0.0, 3.0));
    let fill = if pressed {
        theme::ACCENT
    } else if response.hovered() {
        theme::CARD_HOVER
    } else {
        accent.map_or(base, |color| base.lerp_to_gamma(color, 0.20))
    };
    painter.rect_filled(cap, CornerRadius::same(5), fill);
    painter.rect_stroke(
        cap,
        CornerRadius::same(5),
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let label = label_for(dom);
    let size = if label.chars().count() > 5 { 9.0 } else { 11.0 };
    painter.text(
        cap.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(size),
        if pressed { theme::BG } else { theme::TEXT },
    );
    response.clicked()
}

fn label_for(dom: &str) -> &str {
    match dom {
        "Backspace" => return "⌫",
        "ArrowLeft" => return "←",
        "ArrowRight" => return "→",
        "ArrowUp" => return "↑",
        "ArrowDown" => return "↓",
        "PageUp" => return "PgUp",
        "PageDown" => return "PgDn",
        "Backquote" => return "`",
        _ => {}
    }
    KEY_TABLE
        .iter()
        .find(|key| key.dom == dom)
        .map_or(dom, |key| key.label)
}
