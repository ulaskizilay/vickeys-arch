//! Sound pack model: built-in synthesized switches and Mechvibes-compatible
//! packs (`config.json` + OGG/WAV audio).
//!
//! V2 packs slice a single recording by millisecond timings. V1 packs that map
//! keys to individual files are accepted on a best-effort basis.

use crate::keys::{KeyCategory, KeyInfo};
use crate::synth::{SwitchKind, SynthPack, PROFILE_COUNT};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use thiserror::Error;

/// Errors raised while loading a sound pack.
#[derive(Debug, Error)]
pub enum PackError {
    #[error("ses paketi bulunamadı: {0}")]
    NotFound(String),
    #[error("{path} okunamadı: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{path} geçersiz JSON: {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("{path}: desteklenmeyen ses biçimi ({format}); OGG veya WAV kullanın")]
    UnsupportedFormat { path: PathBuf, format: String },
    #[error("{path} çözülemedi: {message}")]
    Decode { path: PathBuf, message: String },
    #[error("{path} içinde çalınabilir ses tanımı yok")]
    Empty { path: PathBuf },
}

/// Sound pack listed in the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackEntry {
    /// Identifier accepted by [`load_pack`].
    pub id: String,
    pub name: String,
    pub author: Option<String>,
    pub builtin: Option<SwitchKind>,
}

impl PackEntry {
    /// `true` when the pack is synthesized by `vickeys`.
    #[must_use]
    pub const fn is_builtin(&self) -> bool {
        self.builtin.is_some()
    }
}

/// Stable settings identifier for a built-in pack.
#[must_use]
pub fn builtin_pack_id(kind: SwitchKind) -> String {
    format!("switch:{}", kind.id())
}

/// Directory identifier for an unpacked Mechvibes sound pack.
#[must_use]
pub fn path_pack_id(path: &Path) -> String {
    format!("path:{}", path.display())
}

/// Loads a pack by settings identifier.
pub fn load_pack(id: &str, sample_rate: u32) -> Result<SoundPack, PackError> {
    if let Some(kind) = id.strip_prefix("switch:") {
        let kind = SwitchKind::from_id(kind)
            .ok_or_else(|| PackError::NotFound(format!("bilinmeyen switch türü: {kind}")))?;
        return Ok(SoundPack::builtin(kind, sample_rate));
    }
    let path = id.strip_prefix("path:").unwrap_or(id);
    let path = PathBuf::from(path);
    if path.join("config.json").is_file() {
        return SoundPack::from_dir(&path, sample_rate);
    }
    Err(PackError::NotFound(id.to_string()))
}

/// Lists built-in switches and every installed Mechvibes pack under the user
/// data directories.
#[must_use]
pub fn discover_packs() -> Vec<PackEntry> {
    let mut entries: Vec<PackEntry> = SwitchKind::ALL
        .iter()
        .map(|kind| PackEntry {
            id: builtin_pack_id(*kind),
            name: kind.label().to_string(),
            author: Some("vickeys".to_string()),
            builtin: Some(*kind),
        })
        .collect();

    for dir in pack_dirs() {
        let Ok(read) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in read.flatten() {
            let path = entry.path();
            let config = path.join("config.json");
            if !config.is_file() {
                continue;
            }
            let (name, author) = read_metadata(&config).unwrap_or_else(|| {
                (
                    path.file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "Ses paketi".to_string()),
                    None,
                )
            });
            entries.push(PackEntry {
                id: path_pack_id(&path),
                name,
                author,
                builtin: None,
            });
        }
    }

    entries.sort_by_cached_key(|entry| (entry.name.to_lowercase(), entry.id.clone()));
    entries.dedup_by(|left, right| left.id == right.id);
    entries
}

fn pack_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|home| home.join(".local").join("share"))
        });
    if let Some(data_home) = data_home {
        dirs.push(data_home.join("vickeys").join("soundpacks"));
        dirs.push(
            data_home
                .join("mechvibes")
                .join("soundpacks")
                .join("keyboard"),
        );
        dirs.push(data_home.join("mechvibes").join("soundpacks"));
    }
    dirs
}

fn read_metadata(config_path: &Path) -> Option<(String, Option<String>)> {
    let raw = fs::read_to_string(config_path).ok()?;
    let value: Value = serde_json::from_str(&raw).ok()?;
    let name = value
        .get("name")
        .and_then(Value::as_str)
        .map(str::to_string)?;
    let author = value
        .get("author")
        .or_else(|| value.get("m_author"))
        .and_then(Value::as_str)
        .map(str::to_string);
    Some((name, author))
}

/// Decoded sound pack ready for playback.
#[derive(Debug)]
pub struct SoundPack {
    pub name: String,
    pub author: Option<String>,
    pub builtin: Option<SwitchKind>,
    by_key: HashMap<String, Vec<Arc<[f32]>>>,
    release_by_key: HashMap<String, Vec<Arc<[f32]>>>,
    by_profile: [Vec<Arc<[f32]>>; PROFILE_COUNT],
    release_by_profile: [Vec<Arc<[f32]>>; PROFILE_COUNT],
    fallback: Vec<Arc<[f32]>>,
    release_fallback: Vec<Arc<[f32]>>,
    sample_rate: u32,
}

impl SoundPack {
    /// Renders one of the built-in switch families.
    #[must_use]
    pub fn builtin(kind: SwitchKind, sample_rate: u32) -> Self {
        let synth = SynthPack::render(kind, sample_rate);
        let mut by_profile: [Vec<Arc<[f32]>>; PROFILE_COUNT] = std::array::from_fn(|_| Vec::new());
        let mut release_by_profile: [Vec<Arc<[f32]>>; PROFILE_COUNT] =
            std::array::from_fn(|_| Vec::new());
        for profile in 0..PROFILE_COUNT {
            by_profile[profile] = synth.press_by_index(profile).to_vec();
            release_by_profile[profile] = synth.release_by_index(profile).to_vec();
        }
        Self {
            name: kind.label().to_string(),
            author: Some("vickeys".to_string()),
            builtin: Some(kind),
            by_key: HashMap::new(),
            release_by_key: HashMap::new(),
            by_profile,
            release_by_profile,
            fallback: Vec::new(),
            release_fallback: Vec::new(),
            sample_rate,
        }
    }

    /// Loads an unpacked Mechvibes pack directory.
    pub fn from_dir(dir: &Path, sample_rate: u32) -> Result<Self, PackError> {
        let config_path = dir.join("config.json");
        let raw = fs::read_to_string(&config_path).map_err(|source| PackError::Io {
            path: config_path.clone(),
            source,
        })?;
        let config: Value = serde_json::from_str(&raw).map_err(|source| PackError::Json {
            path: config_path.clone(),
            source,
        })?;
        let name = config
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_else(|| {
                dir.file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("Ses paketi")
            })
            .to_string();
        let author = config
            .get("author")
            .or_else(|| config.get("m_author"))
            .and_then(Value::as_str)
            .map(str::to_string);

        let mut decoder = Decoder::new(sample_rate);
        let mut press: HashMap<String, Vec<Arc<[f32]>>> = HashMap::new();
        let mut release: HashMap<String, Vec<Arc<[f32]>>> = HashMap::new();
        let mut fallback = Vec::new();
        let mut release_fallback = Vec::new();

        let definitions = config
            .get("definitions")
            .or_else(|| config.get("defs"))
            .and_then(Value::as_object);
        let global_audio = config
            .get("audio_file")
            .and_then(Value::as_str)
            .map(|file| dir.join(file));

        if let Some(definitions) = definitions {
            for (key_name, definition) in definitions {
                let object = definition.as_object();
                let file = object
                    .and_then(|object| object.get("audio_file"))
                    .and_then(Value::as_str)
                    .map(|file| dir.join(file))
                    .or_else(|| global_audio.clone());
                let Some(file) = file else {
                    continue;
                };
                let audio = decoder.load(&file)?;
                let timings = object
                    .and_then(|object| object.get("timing"))
                    .and_then(Value::as_array);

                match timings {
                    Some(timings) => {
                        for (index, segment) in timings.iter().enumerate().take(2) {
                            let Some(slice) = segment_slice(&audio, sample_rate, segment) else {
                                continue;
                            };
                            if index == 0 {
                                press.entry(key_name.clone()).or_default().push(slice);
                            } else {
                                release.entry(key_name.clone()).or_default().push(slice);
                            }
                        }
                    }
                    None => {
                        press
                            .entry(key_name.clone())
                            .or_default()
                            .push(audio.clone());
                    }
                }
            }
        }

        if press.is_empty() {
            collect_v1_defines(&config, dir, &mut decoder, &mut press, &mut fallback)?;
        }

        if press.is_empty() {
            if let Some(file) = global_audio {
                fallback.push(decoder.load(&file)?);
            }
        }

        if press.is_empty() && fallback.is_empty() {
            return Err(PackError::Empty {
                path: dir.to_path_buf(),
            });
        }

        // Give undefined keys a usable click instead of silence.
        if fallback.is_empty() {
            if let Some(first) = press.values().next().and_then(|voices| voices.first()) {
                fallback.push(first.clone());
            }
        }
        if release_fallback.is_empty() {
            if let Some(first) = release.values().next().and_then(|voices| voices.first()) {
                release_fallback.push(first.clone());
            }
        }

        Ok(Self {
            name,
            author,
            builtin: None,
            by_key: press,
            release_by_key: release,
            by_profile: std::array::from_fn(|_| Vec::new()),
            release_by_profile: std::array::from_fn(|_| Vec::new()),
            fallback,
            release_fallback,
            sample_rate,
        })
    }

    /// Variants to choose from for `key`. Returns press sounds or release sounds
    /// depending on `pressed`, falling back to key-group and generic sounds.
    #[must_use]
    pub fn voices(&self, key: &KeyInfo, pressed: bool) -> Option<&[Arc<[f32]>]> {
        if pressed {
            if let Some(voices) = self.by_key.get(key.dom) {
                return Some(voices);
            }
            let profile = &self.by_profile[key.category.profile() as usize];
            if !profile.is_empty() {
                return Some(profile);
            }
            (!self.fallback.is_empty()).then_some(self.fallback.as_slice())
        } else {
            if let Some(voices) = self.release_by_key.get(key.dom) {
                return Some(voices);
            }
            let profile = &self.release_by_profile[key.category.profile() as usize];
            if !profile.is_empty() {
                return Some(profile);
            }
            (!self.release_fallback.is_empty()).then_some(self.release_fallback.as_slice())
        }
    }

    /// Sample rate the pack was decoded for.
    #[must_use]
    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Number of distinct press voices (useful for status output).
    #[must_use]
    pub fn press_voice_count(&self) -> usize {
        self.by_key
            .values()
            .map(Vec::len)
            .sum::<usize>()
            .max(self.by_profile.iter().map(Vec::len).sum())
    }
}

/// Parses V1 `defines` entries (`"space": {"sound": "space.ogg"}`).
fn collect_v1_defines(
    config: &Value,
    dir: &Path,
    decoder: &mut Decoder,
    press: &mut HashMap<String, Vec<Arc<[f32]>>>,
    fallback: &mut Vec<Arc<[f32]>>,
) -> Result<(), PackError> {
    let Some(defines) = config.get("defines").and_then(Value::as_object) else {
        return Ok(());
    };
    let known: std::collections::HashSet<&str> =
        crate::keys::KEY_TABLE.iter().map(|key| key.dom).collect();

    for (name, value) in defines {
        let files = sound_files(value);
        if files.is_empty() {
            continue;
        }
        let keys: Vec<String> = if known.contains(name.as_str()) {
            vec![name.clone()]
        } else {
            key_names(value)
        };
        let mut loaded = Vec::new();
        for file in files {
            loaded.push(decoder.load(&dir.join(file))?);
        }
        if keys.is_empty() {
            fallback.extend(loaded);
        } else {
            for key in keys {
                press.entry(key).or_default().extend(loaded.clone());
            }
        }
    }
    Ok(())
}

fn sound_files(value: &Value) -> Vec<String> {
    match value {
        Value::String(file) if is_audio_file(file) => vec![file.clone()],
        Value::Array(items) => items
            .iter()
            .filter_map(Value::as_str)
            .filter(|item| is_audio_file(item))
            .map(str::to_string)
            .collect(),
        Value::Object(object) => object
            .get("sound")
            .or_else(|| object.get("sounds"))
            .map(sound_files)
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn key_names(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) => items
            .iter()
            .filter_map(Value::as_str)
            .filter(|item| !is_audio_file(item))
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

fn is_audio_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [".ogg", ".wav", ".mp3", ".flac"]
        .iter()
        .any(|extension| lower.ends_with(extension))
}

fn segment_slice(audio: &[f32], sample_rate: u32, segment: &Value) -> Option<Arc<[f32]>> {
    let bounds = segment.as_array()?;
    if bounds.len() != 2 {
        return None;
    }
    let start_ms = bounds[0].as_f64()?;
    let end_ms = bounds[1].as_f64()?;
    if !start_ms.is_finite() || !end_ms.is_finite() || end_ms <= start_ms {
        return None;
    }
    let rate = f64::from(sample_rate);
    let start = ((start_ms / 1000.0) * rate).round().max(0.0) as usize;
    let end = (((end_ms / 1000.0) * rate).round() as usize).min(audio.len());
    if end <= start + 8 {
        return None;
    }
    let mut slice = audio[start..end].to_vec();
    let fade = ((0.001 * rate) as usize).clamp(1, slice.len() / 4);
    for (index, sample) in slice[..fade].iter_mut().enumerate() {
        *sample *= index as f32 / fade as f32;
    }
    let tail = slice.len() - fade;
    for (index, sample) in slice[tail..].iter_mut().enumerate() {
        *sample *= 1.0 - index as f32 / fade as f32;
    }
    Some(Arc::from(slice))
}

// ---------------------------------------------------------------------------
// Decoding
// ---------------------------------------------------------------------------

struct Decoder {
    sample_rate: u32,
    cache: HashMap<PathBuf, Arc<[f32]>>,
}

impl Decoder {
    fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate: sample_rate.max(8_000),
            cache: HashMap::new(),
        }
    }

    fn load(&mut self, path: &Path) -> Result<Arc<[f32]>, PackError> {
        if let Some(audio) = self.cache.get(path) {
            return Ok(audio.clone());
        }
        let bytes = fs::read(path).map_err(|source| PackError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let (samples, rate) = match extension.as_str() {
            "ogg" => decode_ogg(&bytes).map_err(|message| PackError::Decode {
                path: path.to_path_buf(),
                message,
            })?,
            "wav" => decode_wav(&bytes).map_err(|message| PackError::Decode {
                path: path.to_path_buf(),
                message,
            })?,
            _ => {
                return Err(PackError::UnsupportedFormat {
                    path: path.to_path_buf(),
                    format: extension,
                })
            }
        };
        let resampled = resample(&samples, rate, self.sample_rate);
        if resampled.is_empty() {
            return Err(PackError::Decode {
                path: path.to_path_buf(),
                message: "ses verisi boş".to_string(),
            });
        }
        let audio: Arc<[f32]> = Arc::from(resampled);
        self.cache.insert(path.to_path_buf(), audio.clone());
        Ok(audio)
    }
}

fn decode_ogg(bytes: &[u8]) -> Result<(Vec<f32>, u32), String> {
    let mut reader = lewton::inside_ogg::OggStreamReader::new(Cursor::new(bytes))
        .map_err(|error| format!("OGG açılamadı: {error}"))?;
    let channels = usize::from(reader.ident_hdr.audio_channels).max(1);
    let rate = reader.ident_hdr.audio_sample_rate;
    let mut mono = Vec::new();
    while let Some(packet) = reader
        .read_dec_packet_itl()
        .map_err(|error| format!("Vorbis paketi çözülemedi: {error}"))?
    {
        for frame in packet.chunks(channels) {
            let sum: f32 = frame.iter().map(|sample| f32::from(*sample)).sum();
            mono.push(sum / (channels as f32 * 32_768.0));
        }
    }
    Ok((mono, rate))
}

/// Minimal RIFF/WAVE decoder: PCM 8/16/24/32-bit and IEEE float 32/64-bit.
fn decode_wav(bytes: &[u8]) -> Result<(Vec<f32>, u32), String> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("RIFF/WAVE başlığı bulunamadı".to_string());
    }
    let mut position = 12usize;
    let mut format = None;
    let mut data = None;
    while position + 8 <= bytes.len() {
        let id = &bytes[position..position + 4];
        let size = u32::from_le_bytes(
            bytes[position + 4..position + 8]
                .try_into()
                .map_err(|_| "chunk boyutu okunamadı")?,
        ) as usize;
        position += 8;
        let end = position
            .checked_add(size)
            .ok_or("chunk boyutu taştı")?
            .min(bytes.len());
        if id == b"fmt " {
            format = Some(parse_wav_format(&bytes[position..end])?);
        } else if id == b"data" {
            data = Some(&bytes[position..end]);
        }
        position = end + (size & 1);
    }

    let (codec, channels, rate, bits) = format.ok_or("fmt chunk bulunamadı")?;
    let data = data.ok_or("data chunk bulunamadı")?;
    if channels == 0 {
        return Err("kanal sayısı sıfır".to_string());
    }
    let frames = decode_pcm(data, codec, bits)?;
    let mut mono = Vec::with_capacity(frames.len() / usize::from(channels));
    for frame in frames.chunks(usize::from(channels)) {
        mono.push(frame.iter().sum::<f32>() / f32::from(channels));
    }
    Ok((mono, rate))
}

fn parse_wav_format(chunk: &[u8]) -> Result<(u16, u16, u32, u16), String> {
    if chunk.len() < 16 {
        return Err("fmt chunk kısa".to_string());
    }
    let mut codec = u16::from_le_bytes([chunk[0], chunk[1]]);
    let channels = u16::from_le_bytes([chunk[2], chunk[3]]);
    let rate = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
    let bits = u16::from_le_bytes([chunk[14], chunk[15]]);
    if codec == 0xFFFE && chunk.len() >= 26 {
        codec = u16::from_le_bytes([chunk[24], chunk[25]]);
    }
    if rate == 0 {
        return Err("örnekleme hızı sıfır".to_string());
    }
    Ok((codec, channels, rate, bits))
}

fn decode_pcm(data: &[u8], codec: u16, bits: u16) -> Result<Vec<f32>, String> {
    match (codec, bits) {
        (1, 8) => Ok(data
            .iter()
            .map(|sample| (f32::from(*sample) - 128.0) / 128.0)
            .collect()),
        (1, 16) => Ok(data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|sample| f32::from(i16::from_le_bytes(*sample)) / 32_768.0)
            .collect()),
        (1, 24) => Ok(data
            .as_chunks::<3>()
            .0
            .iter()
            .map(|sample| {
                let value = i32::from_le_bytes([0, sample[0], sample[1], sample[2]]) >> 8;
                value as f32 / 8_388_608.0
            })
            .collect()),
        (1, 32) => Ok(data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|sample| {
                let value = i32::from_le_bytes(*sample);
                value as f32 / 2_147_483_648.0
            })
            .collect()),
        (3, 32) => Ok(data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|sample| f32::from_le_bytes(*sample))
            .collect()),
        (3, 64) => Ok(data
            .as_chunks::<8>()
            .0
            .iter()
            .map(|sample| f64::from_le_bytes(*sample) as f32)
            .collect()),
        (codec, bits) => Err(format!("desteklenmeyen PCM biçimi {codec}/{bits}")),
    }
}

/// Linear resampling; key clicks are short enough that interpolation artifacts
/// stay inaudible.
#[must_use]
pub fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if input.is_empty() || from == 0 || to == 0 {
        return Vec::new();
    }
    if from == to {
        return input.to_vec();
    }
    let ratio = f64::from(from) / f64::from(to);
    let out_len = ((input.len() as f64) * f64::from(to) / f64::from(from)).round() as usize;
    let last = input.len() - 1;
    (0..out_len)
        .map(|index| {
            let source = index as f64 * ratio;
            let lower = source.floor() as usize;
            let fraction = (source - lower as f64) as f32;
            let a = input[lower.min(last)];
            let b = input[(lower + 1).min(last)];
            a + (b - a) * fraction
        })
        .collect()
}

/// Looks up a pack key name without a sound category (tests and tooling).
#[must_use]
pub fn category_for_dom(dom: &str) -> Option<KeyCategory> {
    crate::keys::KEY_TABLE
        .iter()
        .find(|key| key.dom == dom)
        .map(|key| key.category)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::key_info;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("vickeys-{tag}-{nanos}"));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn write_tone(path: &Path, seconds: f32, rate: u32) {
        let frames = (seconds * rate as f32) as usize;
        let mut data = Vec::with_capacity(44 + frames * 2);
        let byte_len = (frames * 2) as u32;
        data.extend_from_slice(b"RIFF");
        data.extend_from_slice(&(36 + byte_len).to_le_bytes());
        data.extend_from_slice(b"WAVEfmt ");
        data.extend_from_slice(&16u32.to_le_bytes());
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&rate.to_le_bytes());
        data.extend_from_slice(&(rate * 2).to_le_bytes());
        data.extend_from_slice(&2u16.to_le_bytes());
        data.extend_from_slice(&16u16.to_le_bytes());
        data.extend_from_slice(b"data");
        data.extend_from_slice(&byte_len.to_le_bytes());
        for index in 0..frames {
            let value = (f32::sin(index as f32 * 0.2) * 12_000.0) as i16;
            data.extend_from_slice(&value.to_le_bytes());
        }
        fs::write(path, data).expect("write tone");
    }

    #[test]
    fn loads_v2_pack_with_press_and_release_segments() {
        let dir = temp_dir("v2");
        write_tone(&dir.join("sound.wav"), 0.3, 8_000);
        let config = serde_json::json!({
            "name": "Test Pack",
            "author": "Tester",
            "audio_file": "sound.wav",
            "definition_method": "single",
            "definitions": {
                "KeyA": { "timing": [[0.0, 60.0], [60.0, 100.0]] },
                "Space": { "timing": [[100.0, 200.0]] }
            }
        });
        fs::write(dir.join("config.json"), config.to_string()).expect("config");

        let pack = SoundPack::from_dir(&dir, 8_000).expect("load pack");
        assert_eq!(pack.name, "Test Pack");
        assert_eq!(pack.author.as_deref(), Some("Tester"));

        let key_a = key_info(evdev::KeyCode::KEY_A.code()).expect("KeyA");
        let press = pack.voices(key_a, true).expect("press");
        assert!(!press.is_empty());
        let release = pack.voices(key_a, false).expect("release");
        assert!(!release.is_empty());

        let space = key_info(evdev::KeyCode::KEY_SPACE.code()).expect("Space");
        // The pack defines no release for Space, so it reuses the generic
        // fallback rather than going silent.
        assert!(pack.voices(space, true).is_some());
        assert!(pack.voices(space, false).is_some());

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn loads_v1_sound_map() {
        let dir = temp_dir("v1");
        write_tone(&dir.join("click.wav"), 0.1, 8_000);
        let config = serde_json::json!({
            "name": "Legacy",
            "defines": {
                "KeyB": { "sound": "click.wav" },
                "Space": { "sound": ["click.wav"] }
            }
        });
        fs::write(dir.join("config.json"), config.to_string()).expect("config");

        let pack = SoundPack::from_dir(&dir, 16_000).expect("load pack");
        assert_eq!(pack.sample_rate(), 16_000);
        let key_b = key_info(evdev::KeyCode::KEY_B.code()).expect("KeyB");
        assert!(pack.voices(key_b, true).is_some());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn reports_unsupported_formats() {
        let dir = temp_dir("mp3");
        fs::write(dir.join("sound.mp3"), b"not really").expect("write");
        let config = serde_json::json!({
            "name": "MP3",
            "audio_file": "sound.mp3",
            "definitions": { "KeyA": { "timing": [[0.0, 10.0]] } }
        });
        fs::write(dir.join("config.json"), config.to_string()).expect("config");
        let error = SoundPack::from_dir(&dir, 48_000).expect_err("must fail");
        assert!(matches!(error, PackError::UnsupportedFormat { .. }));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn resamples_lengths_and_identity() {
        let input: Vec<f32> = (0..100).map(|value| value as f32).collect();
        assert_eq!(resample(&input, 48_000, 48_000), input);
        let down = resample(&input, 48_000, 24_000);
        assert_eq!(down.len(), 50);
        let up = resample(&input, 24_000, 48_000);
        assert_eq!(up.len(), 200);
    }

    #[test]
    fn builtin_pack_ids_roundtrip() {
        let pack = load_pack(&builtin_pack_id(SwitchKind::Blue), 48_000).expect("builtin");
        assert_eq!(pack.builtin, Some(SwitchKind::Blue));
        assert!(pack.press_voice_count() > 0);
        assert!(load_pack("switch:unknown", 48_000).is_err());
    }
}
