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
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            calibrated_led_gain: false, // Default Full Power [1.0, 1.0, 1.0] for maximum RGB brightness
            telemetry_enabled: true,
            show_lanyard: true,
            brightness_ui: None,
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
    /// `None` = not captured (read failed or field absent); left untouched on apply.
    #[serde(default)]
    pub game_mode: Option<u8>,
    #[serde(default)]
    pub bottom_optimize: Option<u8>,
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

pub fn config_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(home).join(".config").join("mad68-linux")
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
    if state.path.is_empty() {
        return Err("Klavye bağlı değil: kaydedilecek gerçek cihaz durumu yok.".into());
    }
    // Only persist what was actually read from the device. Fields whose read failed
    // hold UI fallback values in BoardState and must never be written back.
    let caps = &state.capabilities;
    Ok(ProfileDoc {
        name: safe,
        board: state.board.clone(),
        product_id: state.product_id.clone(),
        rows: state.rows,
        cols: state.cols,
        matrix_layers: state.matrix_layers,
        actuation: if caps.actuation { state.actuation.clone() } else { Vec::new() },
        rapid_trigger: if caps.rapid_trigger { state.rapid_trigger.clone() } else { Vec::new() },
        key_colors: if caps.key_colors { state.key_colors.clone() } else { Vec::new() },
        light: if caps.light { state.light } else { None },
        box_light: if caps.box_light { state.box_light } else { None },
        dead_band: if caps.dead_band { state.dead_band } else { None },
        feature: if caps.feature { state.feature } else { None },
        game_mode: caps.game_mode.then_some(state.game_mode),
        bottom_optimize: caps.bottom_optimize.then_some(state.bottom_optimize),
        layers: if caps.keymap { state.layers.clone() } else { Vec::new() },
        advanced_keys: if caps.advanced_keys { state.advanced_keys.clone() } else { Vec::new() },
        dks: if caps.dks { state.dks.clone() } else { Vec::new() },
        tap_dance: if caps.tap_dance { state.tap_dance.clone() } else { Vec::new() },
        macros: if caps.macros { state.macros.clone() } else { Vec::new() },
    })
}

/// Rejects a profile captured on a board with a different key matrix: per-key
/// vectors are indexed `row * cols + col`, so a 5x14 profile on a 5x15 board
/// would shift every row.
pub fn check_profile_compat(doc: &ProfileDoc, rows: usize, cols: usize) -> Result<(), String> {
    if doc.rows != rows || doc.cols != cols {
        return Err(format!(
            "Profil {}x{} matris için kaydedilmiş ({}), bağlı kart {rows}x{cols}. Uygulanmadı.",
            doc.rows,
            doc.cols,
            if doc.board.is_empty() { "bilinmeyen kart" } else { doc.board.as_str() },
        ));
    }
    Ok(())
}

/// Applies a profile. Actuation / Rapid Trigger failures abort with `Err`; failures
/// in the remaining sections are collected and returned so the caller can report
/// a partial apply instead of claiming success.
pub fn apply_profile_to_device(
    kb: &Mad68,
    doc: &ProfileDoc,
    commit_flash: bool,
) -> Result<Vec<String>, Mad68Error> {
    check_profile_compat(doc, kb.matrix_rows(), kb.matrix_cols()).map_err(Mad68Error::Protocol)?;
    let flash_op = if commit_flash { FlashOp::EraseAndWrite } else { FlashOp::Normal };
    let total = kb.total_keys();
    let cols = kb.matrix_cols();
    let clamp_travel = |v: f32, default: f32, min_mm: f32| -> f32 {
        if v.is_finite() {
            v.clamp(min_mm, FULL_TRAVEL_MM)
        } else {
            default
        }
    };
    let mut failed: Vec<String> = Vec::new();
    let mut note = |what: &str, res: Result<(), Mad68Error>| {
        if let Err(e) = res {
            failed.push(format!("{what}: {e}"));
        }
    };

    if !doc.actuation.is_empty() {
        let vals: Vec<f32> = (0..total)
            .map(|i| clamp_travel(doc.actuation.get(i).copied().unwrap_or(2.0), 2.0, 0.01))
            .collect();
        kb.write_actuation_bulk(&vals, flash_op)?;
    }

    if !doc.rapid_trigger.is_empty() {
        let specs: Vec<RapidTrigger> = (0..total)
            .map(|i| {
                let r = (i / cols) as u8;
                let c = (i % cols) as u8;
                if let Some(rt) = doc.rapid_trigger.get(i) {
                    RapidTrigger {
                        row: r,
                        col: c,
                        enabled: rt.enabled,
                        release_mm: clamp_travel(rt.release_mm, 0.30, 0.01),
                        press_mm: clamp_travel(rt.press_mm, 0.30, 0.01),
                    }
                } else {
                    RapidTrigger { row: r, col: c, enabled: false, release_mm: 0.30, press_mm: 0.30 }
                }
            })
            .collect();
        kb.write_rapid_trigger_bulk(&specs, flash_op)?;
    }

    if !doc.key_colors.is_empty() {
        let cols_vec: Vec<[u8; 3]> = (0..total)
            .map(|i| doc.key_colors.get(i).copied().unwrap_or([0, 0, 0]))
            .collect();
        note("Tuş renkleri", kb.write_all_key_colors(&cols_vec));
    }

    if let Some(mut light) = doc.light {
        light.brightness = light.brightness.min(BRIGHTNESS_MAX);
        note("RGB efekti", kb.write_light_info(light));
    }
    if let Some(mut box_l) = doc.box_light {
        box_l.brightness = box_l.brightness.min(BRIGHTNESS_MAX);
        note("Kasa ışığı", kb.write_box_light(box_l));
    }
    if let Some(mut db) = doc.dead_band {
        db.top_mm = clamp_travel(db.top_mm, 0.0, 0.0);
        db.bottom_mm = clamp_travel(db.bottom_mm, 0.0, 0.0);
        note("Dead Band", kb.write_dead_band(db));
    }
    if let Some(feat) = doc.feature {
        note("Donanım bayrakları", kb.write_feature(feat));
    }
    if let Some(gm) = doc.game_mode {
        note("Oyun modu", kb.write_game_mode(gm));
    }
    if let Some(bo) = doc.bottom_optimize {
        note("Alt optimizasyon", kb.write_bottom_optimize(bo));
    }

    if !doc.layers.is_empty() {
        let want_bytes = keymap_size(kb.matrix_rows(), kb.matrix_cols(), kb.spec.layers);
        let mut buf = Vec::with_capacity(want_bytes);
        let mut valid = doc.layers.len() == kb.spec.layers;
        for lyr in &doc.layers {
            if !valid {
                break;
            }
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
            note("Keymap", kb.write_keymap(&buf));
        } else {
            note(
                "Keymap",
                Err(Mad68Error::Protocol("profil katman boyutu kartla eşleşmiyor, atlandı".into())),
            );
        }
    }

    for ak in &doc.advanced_keys {
        note(&format!("SOCD/RS #{}", ak.index), kb.write_advanced_key(ak));
    }
    for td in &doc.tap_dance {
        note(&format!("Tap Dance #{}", td.index), kb.write_tap_dance(*td));
    }
    for d in &doc.dks {
        note(&format!("DKS #{}", d.index), kb.write_dks(d));
    }
    if !doc.macros.is_empty() {
        note("Makrolar", kb.write_macro_steps(&doc.macros, true));
    }
    if commit_flash {
        note("RGB kaydı", kb.save_lighting());
    }
    Ok(failed)
}
