//! Local JSON profile storage, app settings, and profile application helpers.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::device::{BoardState, Mad68, Mad68Error};
use crate::features::{
    AdvancedKey, BoxLight, DeadBand, Dks, KeyboardFeature, LightInfo, MacroStep, RapidTrigger,
    TapDance,
};
use crate::protocol::{
    keymap_size, FlashOp, BRIGHTNESS_MAX, DEFAULT_LED_GAIN, FULL_TRAVEL_MM, RAW_LED_GAIN,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub calibrated_led_gain: bool,
    pub telemetry_enabled: bool,
    pub show_lanyard: bool,
    /// Persisted UI brightness (211..=500 = RGB overdrive); None = follow hardware.
    #[serde(default)]
    pub brightness_ui: Option<u16>,
    /// Boost above 210 drives the brightness byte up to 255 (real extra light).
    /// Switched off automatically if the board drops off USB right after a boost.
    #[serde(default = "default_true")]
    pub hw_overdrive: bool,
    /// Most recently picked colours, newest first.
    #[serde(default)]
    pub recent_colours: Vec<[u8; 3]>,
}

const fn default_true() -> bool {
    true
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            calibrated_led_gain: false, // Default Full Power [1.0, 1.0, 1.0] for maximum RGB brightness
            telemetry_enabled: true,
            show_lanyard: true,
            brightness_ui: None,
            hw_overdrive: true,
            recent_colours: Vec::new(),
        }
    }
}

impl AppSettings {
    pub fn gain(&self) -> [f32; 3] {
        if self.calibrated_led_gain {
            DEFAULT_LED_GAIN
        } else {
            RAW_LED_GAIN
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileDoc {
    pub name: String,
    #[serde(default)]
    pub board: String,
    #[serde(default)]
    pub product_id: String,
    #[serde(default = "def_rows")]
    pub rows: usize,
    #[serde(default = "def_cols")]
    pub cols: usize,
    #[serde(default = "def_layers")]
    pub matrix_layers: usize,
    #[serde(default)]
    pub actuation: Vec<f32>,
    #[serde(default)]
    pub rapid_trigger: Vec<RapidTrigger>,
    #[serde(default)]
    pub key_colors: Vec<[u8; 3]>,
    pub light: Option<LightInfo>,
    pub box_light: Option<BoxLight>,
    pub dead_band: Option<DeadBand>,
    pub feature: Option<KeyboardFeature>,
    #[serde(default)]
    pub game_mode: u8,
    #[serde(default)]
    pub bottom_optimize: u8,
    #[serde(default)]
    pub layers: Vec<Vec<Vec<u16>>>,
    #[serde(default)]
    pub advanced_keys: Vec<AdvancedKey>,
    #[serde(default)]
    pub dks: Vec<Dks>,
    #[serde(default)]
    pub tap_dance: Vec<TapDance>,
    #[serde(default)]
    pub macros: Vec<Vec<MacroStep>>,
}

const fn def_rows() -> usize { 5 }
const fn def_cols() -> usize { 15 }
const fn def_layers() -> usize { 4 }

/// Per-platform settings directory.
///
/// * Linux: `~/.config/mad68-linux` (kept for existing installs)
/// * Windows: `%APPDATA%\MAD68 HE Studio`
/// * macOS: `~/Library/Application Support/MAD68 HE Studio`
pub fn config_dir() -> PathBuf {
    let env_dir = |key: &str| std::env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from);
    #[cfg(windows)]
    let base = env_dir("APPDATA").map(|d| d.join("MAD68 HE Studio"));
    #[cfg(target_os = "macos")]
    let base = env_dir("HOME").map(|h| {
        h.join("Library")
            .join("Application Support")
            .join("MAD68 HE Studio")
    });
    #[cfg(not(any(windows, target_os = "macos")))]
    let base = env_dir("HOME").map(|h| h.join(".config").join("mad68-linux"));
    base.unwrap_or_else(|| std::env::temp_dir().join("mad68-studio"))
}

pub fn profiles_dir() -> PathBuf {
    config_dir().join("profiles")
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

pub fn load_settings() -> AppSettings {
    let p = settings_path();
    fs::read_to_string(p)
        .ok()
        .and_then(|s| serde_json::from_str::<AppSettings>(s.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default()
}

fn write_file_atomic(path: &Path, contents: &str) -> std::io::Result<()> {
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("data");
    let tmp = path.with_file_name(format!(".{file_name}.tmp.{}", std::process::id()));
    if let Err(e) = fs::write(&tmp, contents) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

pub fn save_settings(settings: &AppSettings) {
    let p = settings_path();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(txt) = serde_json::to_string_pretty(settings) {
        let _ = write_file_atomic(&p, &txt);
    }
}

pub fn sanitize_name(name: &str) -> Result<String, String> {
    let mut cleaned = String::new();
    let mut prev_dot = false;
    for c in name.trim().chars() {
        if c.is_alphanumeric() || matches!(c, ' ' | '_' | '-') {
            cleaned.push(c);
            prev_dot = false;
        } else if c == '.' && !prev_dot {
            cleaned.push('.');
            prev_dot = true;
        }
    }
    let trimmed = cleaned.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let bounded: String = trimmed.chars().take(64).collect();
    let final_name = bounded
        .trim_matches(|c: char| c == '.' || c.is_whitespace())
        .to_string();
    if final_name.is_empty() || final_name.chars().all(|c| c == '.' || c.is_whitespace()) {
        return Err("Geçerli bir profil adı girin.".into());
    }
    Ok(final_name)
}

pub fn parse_profile_json(raw: &str) -> Result<ProfileDoc, String> {
    serde_json::from_str(raw.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("JSON hatası: {e}"))
}

pub fn list_profiles() -> Vec<String> {
    let dir = profiles_dir();
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("json") {
                p.file_stem().and_then(|s| s.to_str()).map(|s| s.to_string())
            } else {
                None
            }
        })
        .collect();
    names.sort();
    names
}

pub fn load_profile(name: &str) -> Result<ProfileDoc, String> {
    let safe = sanitize_name(name)?;
    let path = profiles_dir().join(format!("{safe}.json"));
    let raw = fs::read_to_string(&path).map_err(|e| format!("Profil okunamadı: {e}"))?;
    parse_profile_json(&raw)
}

pub fn save_profile(name: &str, mut doc: ProfileDoc) -> Result<PathBuf, String> {
    let safe = sanitize_name(name)?;
    doc.name = safe.clone();
    let dir = profiles_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Klasör oluşturulamadı: {e}"))?;
    let path = dir.join(format!("{safe}.json"));
    let txt = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
    write_file_atomic(&path, &txt).map_err(|e| format!("Yazma hatası: {e}"))?;
    Ok(path)
}

pub fn delete_profile(name: &str) -> Result<(), String> {
    let safe = sanitize_name(name)?;
    let path = profiles_dir().join(format!("{safe}.json"));
    if path.exists() {
        fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn capture_from_state(name: &str, state: &BoardState) -> Result<ProfileDoc, String> {
    let safe = sanitize_name(name)?;
    Ok(ProfileDoc {
        name: safe,
        board: state.board.clone(),
        product_id: state.product_id.clone(),
        rows: state.rows,
        cols: state.cols,
        matrix_layers: state.matrix_layers,
        actuation: state.actuation.clone(),
        rapid_trigger: state.rapid_trigger.clone(),
        key_colors: state.key_colors.clone(),
        light: state.light,
        box_light: state.box_light,
        dead_band: state.dead_band,
        feature: state.feature,
        game_mode: state.game_mode,
        bottom_optimize: state.bottom_optimize,
        layers: state.layers.clone(),
        advanced_keys: state.advanced_keys.clone(),
        dks: state.dks.clone(),
        tap_dance: state.tap_dance.clone(),
        macros: state.macros.clone(),
    })
}

fn map_matrix_slice<T: Copy>(
    src: &[T],
    src_rows: usize,
    src_cols: usize,
    dst_rows: usize,
    dst_cols: usize,
    default: T,
) -> Vec<T> {
    let mut out = Vec::with_capacity(dst_rows * dst_cols);
    for r in 0..dst_rows {
        for c in 0..dst_cols {
            let val = if r < src_rows && c < src_cols && src_cols > 0 {
                src.get(r * src_cols + c).copied().unwrap_or(default)
            } else {
                default
            };
            out.push(val);
        }
    }
    out
}

pub fn apply_profile_to_device(
    kb: &Mad68,
    doc: &ProfileDoc,
    commit_flash: bool,
) -> Result<(), Mad68Error> {
    let flash_op = if commit_flash { FlashOp::EraseAndWrite } else { FlashOp::Normal };
    let rows = kb.matrix_rows();
    let cols = kb.matrix_cols();
    let src_rows = if doc.rows > 0 { doc.rows } else { rows };
    let src_cols = if doc.cols > 0 { doc.cols } else { cols };
    let clamp_travel = |v: f32, default: f32, min_mm: f32| -> f32 {
        if v.is_finite() {
            v.clamp(min_mm, FULL_TRAVEL_MM)
        } else {
            default
        }
    };

    if !doc.actuation.is_empty() {
        let vals: Vec<f32> = map_matrix_slice(&doc.actuation, src_rows, src_cols, rows, cols, 2.0)
            .into_iter()
            .map(|v| clamp_travel(v, 2.0, 0.01))
            .collect();
        kb.write_actuation_bulk(&vals, flash_op)?;
    }

    if !doc.rapid_trigger.is_empty() {
        let default_rt =
            RapidTrigger { row: 0, col: 0, enabled: false, release_mm: 0.30, press_mm: 0.30 };
        let specs: Vec<RapidTrigger> =
            map_matrix_slice(&doc.rapid_trigger, src_rows, src_cols, rows, cols, default_rt)
                .into_iter()
                .enumerate()
                .map(|(i, rt)| RapidTrigger {
                    row: (i / cols) as u8,
                    col: (i % cols) as u8,
                    enabled: rt.enabled,
                    release_mm: clamp_travel(rt.release_mm, 0.30, 0.01),
                    press_mm: clamp_travel(rt.press_mm, 0.30, 0.01),
                })
                .collect();
        kb.write_rapid_trigger_bulk(&specs, flash_op)?;
    }

    if !doc.key_colors.is_empty() {
        let cols_vec = map_matrix_slice(&doc.key_colors, src_rows, src_cols, rows, cols, [0, 0, 0]);
        kb.write_all_key_colors(&cols_vec)?;
    }

    if let Some(mut light) = doc.light {
        light.brightness = light.brightness.min(BRIGHTNESS_MAX);
        kb.write_light_info(light)?;
    }
    if let Some(mut box_l) = doc.box_light {
        box_l.brightness = box_l.brightness.min(BRIGHTNESS_MAX);
        kb.write_box_light(box_l)?;
    }
    if let Some(mut db) = doc.dead_band {
        db.top_mm = clamp_travel(db.top_mm, 0.0, 0.0);
        db.bottom_mm = clamp_travel(db.bottom_mm, 0.0, 0.0);
        kb.write_dead_band(db)?;
    }
    if let Some(feat) = doc.feature {
        kb.write_feature(feat)?;
    }
    kb.write_game_mode(doc.game_mode)?;
    kb.write_bottom_optimize(doc.bottom_optimize)?;

    if doc.layers.len() == kb.spec.layers {
        let want_bytes = keymap_size(kb.matrix_rows(), kb.matrix_cols(), kb.spec.layers);
        let mut buf = Vec::with_capacity(want_bytes);
        let mut valid = true;
        for lyr in &doc.layers {
            if lyr.len() != kb.matrix_rows() {
                valid = false;
                break;
            }
            for row in lyr {
                if row.len() != kb.matrix_cols() {
                    valid = false;
                    break;
                }
                for &kc in row {
                    buf.extend_from_slice(&kc.to_be_bytes());
                }
            }
            if !valid {
                break;
            }
        }
        if valid && buf.len() == want_bytes {
            kb.write_keymap(&buf)?;
        }
    }

    for ak in &doc.advanced_keys {
        kb.write_advanced_key(ak)?;
    }
    for td in &doc.tap_dance {
        kb.write_tap_dance(*td)?;
    }
    for d in &doc.dks {
        kb.write_dks(d)?;
    }
    if !doc.macros.is_empty() {
        kb.write_macro_steps(&doc.macros, true)?;
    }
    if commit_flash {
        kb.save_lighting()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{map_matrix_slice, parse_profile_json, sanitize_name};

    #[test]
    fn map_matrix_slice_preserves_row_col_coordinates_across_widths() {
        let mut src = vec![0.0_f32; 5 * 14];
        // (row 0, col 13) and (row 1, col 0) in a 5x14 profile
        src[13] = 1.1;
        src[14] = 2.2;
        let dst = map_matrix_slice(&src, 5, 14, 5, 15, 2.0);
        assert_eq!(dst.len(), 75);
        assert_eq!(dst[13], 1.1);
        assert_eq!(dst[14], 2.0, "extra column 14 in row 0 should use default");
        assert_eq!(dst[15], 2.2, "(row 1, col 0) should land at dst[1 * 15 + 0]");
    }

    #[test]
    fn map_matrix_slice_crops_and_handles_short_or_zero_width_inputs() {
        // Shrinking 3x4 -> 2x2 keeps top-left 2x2 coordinates intact.
        let src: Vec<u16> = (0..12).collect();
        let cropped = map_matrix_slice(&src, 3, 4, 2, 2, 999);
        assert_eq!(cropped, vec![0, 1, 4, 5]);

        // Zero source columns and truncated buffers fall back to default safely.
        assert_eq!(map_matrix_slice(&[1, 2], 2, 0, 2, 2, 9), vec![9, 9, 9, 9]);
        assert_eq!(map_matrix_slice(&[7], 2, 2, 2, 2, 9), vec![7, 9, 9, 9]);
    }

    #[test]
    fn sanitize_name_handles_dots_paths_unicode_and_length_cap() {
        assert_eq!(sanitize_name("  .a...b.  ").unwrap(), "a.b");
        assert_eq!(sanitize_name("Ömer_68-HE").unwrap(), "Ömer_68-HE");
        assert_eq!(sanitize_name("foo\0\\/:*?bar").unwrap(), "foobar");

        // Multi-byte UTF-8 characters truncate cleanly at 64 chars without splitting codepoints.
        let long_tr = "ğ".repeat(80);
        let bounded_tr = sanitize_name(&long_tr).unwrap();
        assert_eq!(bounded_tr.chars().count(), 64);

        // Trailing dot exposed by the 64-char cutoff must also be trimmed.
        let cut_dot = format!("{}.tail", "a".repeat(63));
        assert_eq!(sanitize_name(&cut_dot).unwrap(), "a".repeat(63));

        for bad in ["\0", "...", " . . ", "\\\\//"] {
            assert!(sanitize_name(bad).is_err(), "expected err for {bad:?}");
        }
    }

    #[test]
    fn parse_profile_json_uses_defaults_and_rejects_malformed_input() {
        let minimal = parse_profile_json(r#"{"name":"Minimal"}"#).unwrap();
        assert_eq!(minimal.name, "Minimal");
        assert_eq!((minimal.rows, minimal.cols, minimal.matrix_layers), (5, 15, 4));
        assert!(minimal.actuation.is_empty());
        assert!(minimal.macros.is_empty());

        assert!(parse_profile_json("{not valid json").is_err());
    }
}

#[cfg(test)]
mod extra_profiles_tests {
    use super::*;

    #[test]
    fn sanitize_name_trims_dots_limits_length_and_rejects_empty() {
        assert_eq!(sanitize_name("..my..prof!! ").unwrap(), "my.prof");
        assert!(sanitize_name("...   ").is_err());
        let long = "a".repeat(100);
        assert_eq!(sanitize_name(&long).unwrap().chars().count(), 64);
    }

    #[test]
    fn parse_profile_json_strips_utf8_bom_and_defaults() {
        let doc = parse_profile_json("\u{feff}{\"name\":\"bom\"}").unwrap();
        assert_eq!(doc.name, "bom");
    }
}
