//! Application state, navigation sidebar, and the sound settings tab.

use crate::lighting::EffectMode;
use crate::theme;
use eframe::egui::{self, RichText};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use vickeys_core::{discover_backend, KeyboardBackend, ProfileConfig, Rgb, WaveDirection};
use vickeys_sound::{
    discover_packs, load_pack, output_devices, running_daemon_pid, AudioEngine, ListenerHandle,
    OutputDevice, PackEntry, PlaybackHandle, SoundSettings, KEY_TABLE,
};

/// Sidebar destinations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    Sound,
    Lighting,
    Keyboard,
    About,
}

impl Tab {
    const fn title(self) -> &'static str {
        match self {
            Self::Sound => "Ses",
            Self::Lighting => "Aydınlatma",
            Self::Keyboard => "Klavye",
            Self::About => "Hakkında",
        }
    }

    const fn subtitle(self) -> &'static str {
        match self {
            Self::Sound => "Tuş sesleri, ses paketleri ve çıkış aygıtı",
            Self::Lighting => "4 bölgeli RGB aydınlatma efektleri",
            Self::Keyboard => "Giriş aygıtları, izinler ve tuş önizlemesi",
            Self::About => "Sürüm bilgisi, dosya konumları ve bağlantılar",
        }
    }
}

/// Full UI state. The audio stream stays on the main thread; the listener and
/// the audio callback reach it through cheaply clonable handles.
pub(crate) struct AppState {
    pub(crate) tab: Tab,
    pub(crate) ctx: egui::Context,

    // Sound
    pub(crate) settings: SoundSettings,
    pub(crate) settings_path: PathBuf,
    pub(crate) settings_error: Option<String>,
    pub(crate) engine: Option<AudioEngine>,
    preview_engine: Option<(AudioEngine, Instant)>,
    pub(crate) handle: Option<PlaybackHandle>,
    /// Shared with listener threads so the engine can be restarted (daemon
    /// hand-over, output device change) without leaving stale handles behind.
    pub(crate) playback: Arc<RwLock<Option<PlaybackHandle>>>,
    pub(crate) listener: Option<ListenerHandle>,
    pub(crate) pressed: Arc<Mutex<HashMap<&'static str, Instant>>>,
    pub(crate) packs: Vec<PackEntry>,
    pub(crate) devices: Vec<OutputDevice>,
    pub(crate) devices_error: Option<String>,
    pub(crate) pack_label: Option<String>,
    pub(crate) pack_error: Option<String>,
    pub(crate) engine_error: Option<String>,
    pub(crate) daemon_pid: Option<u32>,
    pub(crate) last_daemon_check: Instant,
    pub(crate) notice: Option<(String, Instant)>,

    // Lighting
    pub(crate) lighting: ProfileConfig,
    pub(crate) lighting_path: PathBuf,
    pub(crate) lighting_error: Option<String>,
    pub(crate) backend: Option<Box<dyn KeyboardBackend>>,
    pub(crate) backend_error: Option<String>,
    pub(crate) effect_mode: EffectMode,
    pub(crate) primary: Rgb,
    pub(crate) secondary: Rgb,
    pub(crate) zone_colors: [Rgb; 4],
    pub(crate) speed: f32,
    pub(crate) direction: WaveDirection,
    pub(crate) outward: bool,
    pub(crate) live_preview: bool,
    pub(crate) preview_start: Option<Instant>,
}

impl AppState {
    pub(crate) fn new(ctx: egui::Context) -> Self {
        let settings_path =
            SoundSettings::default_path().unwrap_or_else(|_| PathBuf::from("vickeys-sound.toml"));
        let mut settings_error = None;
        let settings = match SoundSettings::load_or_default(&settings_path) {
            Ok(settings) => settings,
            Err(error) => {
                settings_error = Some(error.to_string());
                SoundSettings::default()
            }
        };

        let lighting_path =
            ProfileConfig::default_path().unwrap_or_else(|_| PathBuf::from("vickeys.toml"));
        let (lighting, lighting_error) = match ProfileConfig::load_or_default(&lighting_path) {
            Ok(lighting) => (lighting, None),
            Err(error) => (ProfileConfig::default(), Some(error.to_string())),
        };

        let (backend, backend_error) = match discover_backend() {
            Ok(backend) if backend.probe() => (Some(backend), None),
            Ok(_) => (
                None,
                Some(
                    "Aydınlatma arayüzü bulunamadı. vickeys-dkms modülünün yüklü olduğundan emin olun."
                        .to_string(),
                ),
            ),
            Err(error) => (None, Some(error.to_string())),
        };

        let (devices, devices_error) = match output_devices() {
            Ok(devices) => (devices, None),
            Err(error) => (Vec::new(), Some(error.to_string())),
        };

        let daemon_pid = running_daemon_pid();
        let mut state = Self {
            tab: Tab::Sound,
            ctx,
            settings,
            settings_path,
            settings_error,
            engine: None,
            preview_engine: None,
            handle: None,
            playback: Arc::new(RwLock::new(None)),
            listener: None,
            pressed: Arc::new(Mutex::new(HashMap::new())),
            packs: discover_packs(),
            devices,
            devices_error,
            pack_label: None,
            pack_error: None,
            engine_error: None,
            daemon_pid,
            last_daemon_check: Instant::now(),
            notice: None,
            lighting,
            lighting_path,
            lighting_error,
            backend,
            backend_error,
            effect_mode: EffectMode::Solid,
            primary: Rgb::new(0, 212, 255),
            secondary: Rgb::new(120, 40, 255),
            zone_colors: [Rgb::new(0, 212, 255); 4],
            speed: 1.0,
            direction: WaveDirection::LeftToRight,
            outward: true,
            live_preview: false,
            preview_start: None,
        };
        state.load_editor_from_effect();
        if state.daemon_pid.is_none() {
            state.start_audio();
            state.start_listener();
        }
        state
    }

    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        ui.ctx().request_repaint_after(Duration::from_millis(500));
        self.prune_pressed();
        if self
            .preview_engine
            .as_ref()
            .is_some_and(|(_, started)| started.elapsed() >= Duration::from_secs(2))
        {
            self.preview_engine = None;
        }
        self.poll_daemon();
        self.collect_dropped_files(ui.ctx());
        self.handle_window_keys(ui.ctx());

        egui::Panel::left("vickeys-nav")
            .exact_size(218.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(theme::PANEL)
                    .inner_margin(egui::Margin::symmetric(14, 20)),
            )
            .show(ui, |ui| self.sidebar(ui));

        egui::CentralPanel::default_margins().show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(26, 22))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(self.tab.title())
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            theme::page_header(ui, self.tab.title(), self.tab.subtitle());
                            match self.tab {
                                Tab::Sound => self.sound_tab(ui),
                                Tab::Lighting => self.lighting_tab(ui),
                                Tab::Keyboard => self.keyboard_tab(ui),
                                Tab::About => self.about_tab(ui),
                            }
                            self.show_notice(ui);
                        });
                });
        });
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("vickeys").size(24.0).strong());
        ui.label(
            RichText::new("Klavye denetim paneli")
                .size(11.5)
                .color(theme::MUTED),
        );
        ui.add_space(22.0);

        if theme::nav_item(ui, "Ses", "Tuş sesleri", self.tab == Tab::Sound).clicked() {
            self.tab = Tab::Sound;
        }
        if theme::nav_item(ui, "Aydınlatma", "RGB efektler", self.tab == Tab::Lighting).clicked() {
            self.tab = Tab::Lighting;
        }
        if theme::nav_item(ui, "Klavye", "Giriş aygıtları", self.tab == Tab::Keyboard).clicked()
        {
            self.tab = Tab::Keyboard;
        }
        if theme::nav_item(
            ui,
            "Hakkında",
            "Sürüm ve bağlantılar",
            self.tab == Tab::About,
        )
        .clicked()
        {
            self.tab = Tab::About;
        }

        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.label(
                RichText::new(format!("vickeys-ui {}", env!("CARGO_PKG_VERSION")))
                    .size(10.5)
                    .color(theme::MUTED.gamma_multiply(0.8)),
            );
            ui.add_space(6.0);
            let (text, color) = self.sound_badge();
            theme::pill(ui, &text, color);
            ui.add_space(6.0);
        });
    }

    fn sound_badge(&self) -> (String, egui::Color32) {
        if let Some(pid) = self.daemon_pid {
            (format!("soundd · pid {pid}"), theme::OK)
        } else if self.engine.is_some() {
            if self.settings.enabled {
                ("Ses etkin".to_string(), theme::OK)
            } else {
                ("Ses duraklatıldı".to_string(), theme::WARN)
            }
        } else {
            ("Ses kapalı".to_string(), theme::DANGER)
        }
    }

    fn sound_tab(&mut self, ui: &mut egui::Ui) {
        let previous = self.settings.clone();
        self.sound_status_row(ui);
        ui.add_space(14.0);

        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    theme::card_title(ui, "Tuş sesleri");
                    ui.label(theme::hint("Mechvibes tarzı mekanik klavye sesleri"));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    theme::toggle(ui, &mut self.settings.enabled);
                });
            });
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.label("Ses düzeyi");
                ui.add(
                    egui::Slider::new(&mut self.settings.volume, 0..=100)
                        .show_value(true)
                        .suffix("%"),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Sesi dene").clicked() {
                        self.preview_sound();
                    }
                });
            });
            ui.add_space(4.0);
            ui.checkbox(
                &mut self.settings.release_sounds,
                "Tuş bırakma seslerini çal (iki parçalı paketler)",
            );

            if let Some(pid) = self.daemon_pid {
                ui.add_space(6.0);
                ui.label(theme::hint(format!(
                    "Sesler vickeys-soundd tarafından çalınıyor (pid {pid}); değişiklikler servise iletilir."
                )));
            }

            if self.daemon_pid.is_none()
                && self
                    .listener
                    .as_ref()
                    .is_some_and(|listener| listener.status().permission_denied())
                && ui.link("Arka planda çalmak için klavye izni").clicked()
            {
                self.tab = Tab::Keyboard;
            }

            if let Some(error) = &self.engine_error {
                ui.add_space(8.0);
                ui.colored_label(theme::DANGER, format!("Ses motoru: {error}"));
                if ui.button("Ses motorunu yeniden başlat").clicked() {
                    self.start_audio();
                    self.start_listener();
                }
            }
        });

        ui.add_space(14.0);
        self.pack_card(ui);

        ui.add_space(14.0);
        self.output_card(ui);

        if let Some(error) = &self.settings_error {
            ui.add_space(12.0);
            ui.colored_label(
                theme::DANGER,
                format!(
                    "Ayarlar kaydedilemedi ({}): {error}",
                    self.settings_path.display()
                ),
            );
        }

        self.apply_sound_settings(&previous);
    }

    fn sound_status_row(&self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if let Some(pid) = self.daemon_pid {
                theme::pill(ui, &format!("vickeys-soundd etkin · pid {pid}"), theme::OK);
            } else if self.engine.is_some() {
                theme::pill(ui, "Ses motoru hazır", theme::OK);
            } else {
                theme::pill(ui, "Ses motoru yok", theme::DANGER);
            }

            match &self.listener {
                Some(listener) => {
                    let status = listener.status();
                    if status.is_listening() {
                        theme::pill(
                            ui,
                            &format!("{} klavye dinleniyor", status.devices.len()),
                            theme::OK,
                        );
                    } else if status.permission_denied() {
                        theme::pill(ui, "Ses yalnızca bu pencerede", theme::WARN);
                    } else {
                        theme::pill(ui, "Ses yalnızca bu pencerede", theme::MUTED);
                    }
                }
                None if self.daemon_pid.is_some() => {
                    theme::pill(ui, "Giriş soundd tarafından okunuyor", theme::OK);
                }
                None => theme::pill(ui, "Dinleyici kapalı", theme::MUTED),
            }

            let pack = self
                .pack_label
                .clone()
                .unwrap_or_else(|| "Paket yüklenmedi".to_string());
            theme::pill(ui, &pack, theme::ACCENT);
        });
    }

    fn pack_card(&mut self, ui: &mut egui::Ui) {
        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                theme::card_title(ui, "Ses paketi");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Yenile").clicked() {
                        self.packs = discover_packs();
                    }
                });
            });
            ui.label(theme::hint(
                "Dahili switch profilleri veya Mechvibes uyumlu paketler",
            ));
            ui.add_space(10.0);

            let packs = self.packs.clone();
            let selected = packs
                .iter()
                .find(|entry| entry.id == self.settings.pack)
                .map(|entry| entry.name.clone())
                .unwrap_or_else(|| self.settings.pack.clone());
            egui::ComboBox::from_id_salt("pack-select")
                .width(380.0)
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    for entry in &packs {
                        let selected = self.settings.pack == entry.id;
                        if ui.selectable_label(selected, &entry.name).clicked() {
                            self.settings.pack = entry.id.clone();
                        }
                    }
                });

            if let Some(entry) = self
                .packs
                .iter()
                .find(|entry| entry.id == self.settings.pack)
            {
                if let Some(author) = &entry.author {
                    ui.label(theme::hint(format!("Hazırlayan: {author}")));
                }
                if let Some(path) = entry.id.strip_prefix("path:") {
                    ui.label(
                        RichText::new(path)
                            .monospace()
                            .size(11.0)
                            .color(theme::MUTED),
                    );
                }
            }

            if let Some(error) = &self.pack_error {
                ui.add_space(6.0);
                ui.colored_label(theme::DANGER, format!("Paket yüklenemedi: {error}"));
            }

            ui.add_space(12.0);
            if theme::drop_zone(ui, "Mechvibes ses paketi klasörünü buraya bırakın").hovered()
            {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Copy);
            }
            ui.add_space(4.0);
            ui.label(theme::hint(format!(
                "Kurulum dizini: {}",
                soundpack_dir().display()
            )));
        });
    }

    fn output_card(&mut self, ui: &mut egui::Ui) {
        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                theme::card_title(ui, "Çıkış aygıtı");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Yenile").clicked() {
                        match output_devices() {
                            Ok(devices) => {
                                self.devices = devices;
                                self.devices_error = None;
                            }
                            Err(error) => self.devices_error = Some(error.to_string()),
                        }
                    }
                });
            });
            ui.label(theme::hint(
                "Değişiklik bu pencereye anında uygulanır; servis kullanılıyorsa yeniden başlatın",
            ));
            ui.add_space(10.0);

            let current = self
                .settings
                .output_device
                .as_ref()
                .and_then(|id| self.devices.iter().find(|device| &device.id == id))
                .map(|device| device.name.clone())
                .unwrap_or_else(|| "Sistem varsayılanı".to_string());
            let devices = self.devices.clone();
            egui::ComboBox::from_id_salt("output-device")
                .width(380.0)
                .selected_text(current)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            self.settings.output_device.is_none(),
                            "Sistem varsayılanı",
                        )
                        .clicked()
                    {
                        self.settings.output_device = None;
                    }
                    for device in &devices {
                        let selected = self.settings.output_device.as_deref() == Some(&device.id);
                        if ui.selectable_label(selected, &device.name).clicked() {
                            self.settings.output_device = Some(device.id.clone());
                        }
                    }
                });

            if let Some(engine) = &self.engine {
                let device = engine.device();
                ui.label(theme::hint(format!(
                    "Etkin: {} · {} Hz · {} kanal",
                    device.name,
                    engine.sample_rate(),
                    engine.channels()
                )));
            }
            if let Some(error) = &self.devices_error {
                ui.add_space(4.0);
                ui.colored_label(theme::DANGER, format!("Aygıtlar listelenemedi: {error}"));
            }
        });
    }

    /// Applies runtime changes after the user edits sound widgets.
    fn apply_sound_settings(&mut self, previous: &SoundSettings) {
        if &self.settings == previous {
            return;
        }
        self.settings = self.settings.clone().normalized();
        if let Some(handle) = &self.handle {
            handle.set_volume(self.settings.volume);
            handle.set_enabled(self.settings.enabled);
            handle.set_release_sounds(self.settings.release_sounds);
        }
        if self.settings.pack != previous.pack {
            self.load_current_pack();
        }
        if self.settings.output_device != previous.output_device {
            if self.daemon_pid.is_some() {
                self.set_notice(
                    "Çıkış aygıtı kaydedildi; uygulamak için: systemctl --user restart vickeys-sound",
                );
            } else {
                self.start_audio();
            }
        }
        if self.settings.excluded_devices != previous.excluded_devices {
            self.set_notice(
                "Yok sayılan klavye listesi kaydedildi; vickeys-ui veya vickeys-soundd yeniden başlatılmalı.",
            );
        }
        if let Err(error) = self.settings.save(&self.settings_path) {
            self.settings_error = Some(error.to_string());
        } else {
            self.settings_error = None;
        }
    }

    pub(crate) fn start_audio(&mut self) {
        if self.daemon_pid.is_some() {
            return;
        }
        match AudioEngine::start(
            self.settings.output_device.as_deref(),
            self.settings.volume,
            self.settings.enabled,
        ) {
            Ok(engine) => {
                let handle = engine.handle();
                handle.set_release_sounds(self.settings.release_sounds);
                write_playback(&self.playback, Some(handle.clone()));
                self.handle = Some(handle);
                self.engine = Some(engine);
                self.engine_error = None;
                self.load_current_pack();
            }
            Err(error) => {
                write_playback(&self.playback, None);
                self.engine = None;
                self.handle = None;
                self.engine_error = Some(error.to_string());
            }
        }
    }

    pub(crate) fn start_listener(&mut self) {
        if self.daemon_pid.is_some() || self.listener.is_some() {
            return;
        }
        let playback = Arc::clone(&self.playback);
        let pressed = Arc::clone(&self.pressed);
        let ctx = self.ctx.clone();
        self.listener = Some(vickeys_sound::listener::start(
            self.settings.excluded_devices.clone(),
            move |event| {
                if let Some(handle) = read_playback(&playback) {
                    handle.play(event.key, event.pressed);
                }
                if event.pressed {
                    if let Ok(mut map) = pressed.lock() {
                        map.insert(event.key.dom, Instant::now());
                    }
                    ctx.request_repaint();
                }
            },
        ));
    }

    pub(crate) fn load_current_pack(&mut self) {
        let Some(handle) = self.handle.clone() else {
            return;
        };
        let sample_rate = self
            .engine
            .as_ref()
            .map_or(48_000, AudioEngine::sample_rate);
        match load_pack(&self.settings.pack, sample_rate) {
            Ok(pack) => {
                self.pack_label = Some(pack.name.clone());
                handle.set_pack(pack);
                self.pack_error = None;
            }
            Err(error) => {
                self.pack_label = None;
                self.pack_error = Some(error.to_string());
            }
        }
    }

    fn handle_window_keys(&self, ctx: &egui::Context) {
        let local_playback = self.daemon_pid.is_none()
            && self
                .listener
                .as_ref()
                .is_none_or(|listener| !listener.status().is_listening());
        if !local_playback && self.daemon_pid.is_none() {
            return;
        }
        ctx.input(|input| {
            for event in &input.events {
                let egui::Event::Key {
                    key,
                    physical_key,
                    pressed,
                    repeat: false,
                    ..
                } = event
                else {
                    continue;
                };
                let physical = physical_key.unwrap_or(*key);
                let name = physical.name();
                let info = KEY_TABLE.iter().find(|info| {
                    use egui::Key;
                    match physical {
                        Key::Equals => info.dom == "Equal",
                        Key::OpenBracket => info.dom == "BracketLeft",
                        Key::CloseBracket => info.dom == "BracketRight",
                        Key::ArrowUp => info.dom == "ArrowUp",
                        Key::ArrowDown => info.dom == "ArrowDown",
                        Key::ArrowLeft => info.dom == "ArrowLeft",
                        Key::ArrowRight => info.dom == "ArrowRight",
                        _ => {
                            info.dom == name
                                || info.dom.strip_prefix("Key") == Some(name)
                                || info.dom.strip_prefix("Digit") == Some(name)
                        }
                    }
                });
                if let Some(info) = info {
                    if let Some(handle) = self.handle.as_ref().filter(|_| local_playback) {
                        handle.play(info, *pressed);
                    }
                    if let Ok(mut keys) = self.pressed.lock() {
                        if *pressed {
                            keys.insert(info.dom, Instant::now());
                        }
                    }
                }
            }
        });
    }

    fn preview_sound(&mut self) {
        let Some(key) = KEY_TABLE.iter().find(|key| key.dom == "KeyA") else {
            return;
        };
        if let Some(handle) = &self.handle {
            handle.preview(key, true);
        } else if self.daemon_pid.is_some() {
            let preview = AudioEngine::start(
                self.settings.output_device.as_deref(),
                self.settings.volume,
                false,
            )
            .map_err(|error| error.to_string())
            .and_then(|engine| {
                let pack = load_pack(&self.settings.pack, engine.sample_rate())
                    .map_err(|error| error.to_string())?;
                let handle = engine.handle();
                handle.set_pack(pack);
                handle.preview(key, true);
                Ok(engine)
            });
            match preview {
                Ok(engine) => {
                    self.preview_engine = Some((engine, Instant::now()));
                    self.engine_error = None;
                }
                Err(error) => self.engine_error = Some(error),
            }
        }
    }

    fn poll_daemon(&mut self) {
        if self.last_daemon_check.elapsed() < Duration::from_secs(3) {
            return;
        }
        self.last_daemon_check = Instant::now();
        let pid = running_daemon_pid();
        if pid == self.daemon_pid {
            return;
        }
        self.daemon_pid = pid;
        if pid.is_some() {
            if let Some(handle) = &self.handle {
                handle.set_enabled(false);
            }
            write_playback(&self.playback, None);
            self.engine = None;
            self.handle = None;
            self.set_notice("vickeys-soundd devraldı; tuş sesleri servis tarafından çalınıyor.");
        } else {
            self.set_notice("vickeys-soundd kapandı; ses bu pencereye taşındı.");
            self.start_audio();
            self.start_listener();
        }
    }

    fn collect_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect()
        });
        for path in dropped {
            self.install_soundpack(&path);
        }
    }

    fn install_soundpack(&mut self, path: &Path) {
        if !path.is_dir() || !path.join("config.json").is_file() {
            self.set_notice("Bırakılan öğe bir ses paketi klasörü değil (config.json yok).");
            return;
        }
        let Some(name) = path.file_name() else {
            self.set_notice("Ses paketi klasörünün adı okunamadı.");
            return;
        };
        let target = soundpack_dir().join(name);
        if target != path && !target.exists() {
            if let Err(error) = copy_dir(path, &target) {
                self.set_notice(format!("Ses paketi kurulamadı: {error}"));
                return;
            }
        }
        self.packs = discover_packs();
        self.settings.pack = vickeys_sound::path_pack_id(&target);
        self.load_current_pack();
        if let Err(error) = self.settings.save(&self.settings_path) {
            self.settings_error = Some(error.to_string());
        }
        self.set_notice(format!("Ses paketi kuruldu: {}", name.to_string_lossy()));
    }

    pub(crate) fn prune_pressed(&self) {
        if let Ok(mut map) = self.pressed.lock() {
            let cutoff = Duration::from_millis(220);
            map.retain(|_, stamp| stamp.elapsed() < cutoff);
            if !map.is_empty() {
                self.ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
    }

    pub(crate) fn set_notice(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now()));
    }

    fn show_notice(&mut self, ui: &mut egui::Ui) {
        let Some((text, stamp)) = &self.notice else {
            return;
        };
        if stamp.elapsed() > Duration::from_secs(8) {
            self.notice = None;
            return;
        }
        ui.add_space(12.0);
        theme::pill(ui, text, theme::ACCENT);
    }

    pub(crate) fn default_color_button(ui: &mut egui::Ui, color: &mut Rgb) -> bool {
        let mut rgb = [color.r, color.g, color.b];
        let changed = ui.color_edit_button_srgb(&mut rgb).changed();
        if changed {
            *color = Rgb::new(rgb[0], rgb[1], rgb[2]);
        }
        changed
    }

    pub(crate) fn color_chip(ui: &mut egui::Ui, color: Rgb, size: egui::Vec2) {
        let color32 = egui::Color32::from_rgb(color.r, color.g, color.b);
        theme::color_swatch(ui, color32, size);
    }
}

/// `$XDG_DATA_HOME/vickeys/soundpacks`, falling back to `~/.local/share`.
pub(crate) fn soundpack_dir() -> PathBuf {
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|home| home.join(".local").join("share"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    data_home.join("vickeys").join("soundpacks")
}

fn read_playback(lock: &RwLock<Option<PlaybackHandle>>) -> Option<PlaybackHandle> {
    lock.read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

fn write_playback(lock: &RwLock<Option<PlaybackHandle>>, handle: Option<PlaybackHandle>) {
    *lock
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = handle;
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)?.flatten() {
        let source = entry.path();
        let target = to.join(entry.file_name());
        if source.is_dir() {
            copy_dir(&source, &target)?;
        } else {
            std::fs::copy(&source, &target)?;
        }
    }
    Ok(())
}
