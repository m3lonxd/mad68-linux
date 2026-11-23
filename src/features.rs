//! Structured feature models and VIA macro binary codec for MAD68 HE.

use serde::{Deserialize, Serialize};

use crate::protocol::{AdvancedKeyMode, MacroAction};

pub const DKS_ACTION_COUNT: usize = 4;
pub const DKS_ACTION_SIZE: usize = 4;
#[allow(dead_code)]
pub const DKS_STATUS_BITS: usize = 10;

pub const MACRO_ESCAPE: u8 = 0x01;
pub const MACRO_TERMINATOR: u8 = 0x00;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct RapidTrigger {
    pub row: u8,
    pub col: u8,
    pub enabled: bool,
    pub release_mm: f32,
    pub press_mm: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct DksAction {
    pub status: u16,
    pub keycode: u16,
}

impl DksAction {
    pub fn to_bytes(self) -> [u8; 4] {
        let st = self.status.to_be_bytes();
        let kc = self.keycode.to_be_bytes();
        [st[0], st[1], kc[0], kc[1]]
    }

    pub fn from_bytes(data: &[u8]) -> Self {
        Self {
            status: u16::from_be_bytes([data[0], data[1]]),
            keycode: u16::from_be_bytes([data[2], data[3]]),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Dks {
    pub index: u8,
    pub actions: [DksAction; DKS_ACTION_COUNT],
}

impl Dks {
    pub fn to_bytes(&self) -> [u8; 16] {
        let mut out = [0u8; 16];
        for (i, act) in self.actions.iter().enumerate() {
            out[i * 4..(i + 1) * 4].copy_from_slice(&act.to_bytes());
        }
        out
    }

    pub fn from_bytes(index: u8, data: &[u8]) -> Self {
        let mut actions = [DksAction::default(); DKS_ACTION_COUNT];
        for (i, slot) in actions.iter_mut().enumerate() {
            if (i + 1) * DKS_ACTION_SIZE <= data.len() {
                *slot = DksAction::from_bytes(&data[i * DKS_ACTION_SIZE..(i + 1) * DKS_ACTION_SIZE]);
            }
        }
        Self { index, actions }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AdvancedKey {
    pub index: u8,
    pub mode: u8,
    #[serde(default)]
    pub mode_name: String,
    pub id: u8,
    pub rs_apc_lv: u16,
    pub gapc_sw: u8,
    pub rt_sw: u8,
    pub key1_row: u8,
    pub key1_col: u8,
    pub key2_row: u8,
    pub key2_col: u8,
    pub layer: u8,
}

impl AdvancedKey {
    pub fn empty(index: u8) -> Self {
        Self {
            index,
            mode: AdvancedKeyMode::None as u8,
            mode_name: "NONE".into(),
            id: index,
            rs_apc_lv: 0,
            gapc_sw: 0,
            rt_sw: 0,
            key1_row: 0,
            key1_col: 0,
            key2_row: 0,
            key2_col: 0,
            layer: 0,
        }
    }

    pub fn mode_enum(&self) -> AdvancedKeyMode {
        AdvancedKeyMode::from_u8(self.mode)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct LightInfo {
    pub effect: u8,
    pub speed: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub brightness: u8,
}

impl Default for LightInfo {
    fn default() -> Self {
        Self {
            effect: 5,
            speed: 128,
            r: 0,
            g: 230,
            b: 120,
            brightness: 180,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct BoxLight {
    pub mode: u8,
    pub colorful: u8,
    pub brightness: u8,
    pub speed: u8,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct TapDance {
    pub index: u8,
    pub tap: u16,
    pub hold: u16,
    pub timer_ms: u16,
}

impl Default for TapDance {
    fn default() -> Self {
        Self { index: 0, tap: 0, hold: 0, timer_ms: 200 }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Default)]
pub struct DeadBand {
    pub top_mm: f32,
    pub bottom_mm: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct KeyboardFeature {
    pub rgb_area: u8,
    pub wasd_switch: u8,
    pub mac_switch: u8,
    pub win_lock: u8,
    pub nkro_switch: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MacroStep {
    pub kind: String, // "text" | "tap" | "down" | "up" | "delay"
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub keycode: u16,
    #[serde(default)]
    pub delay_ms: u16,
}

fn decode_delay(b1: u8, b2: u8) -> u16 {
    let v = (b1.saturating_sub(1) as u32) + (b2.saturating_sub(1) as u32) * 255;
    v.min(u16::MAX as u32) as u16
}

fn encode_delay(ms: u16) -> [u8; 2] {
    let clamped = (ms as u32).min(255 * 255 + 254);
    [((clamped % 255) + 1) as u8, ((clamped / 255) + 1) as u8]
}

/// Vial macro extension keycode encoding (little-endian). A keycode whose low
/// byte is 0x00 would put the macro terminator inside the buffer, so Vial sends
/// it as `0xFF00 | high_byte` and the firmware maps any value above 0xFF00 back
/// to `high_byte << 8`. Keycodes above 0xFF00 are therefore not representable.
fn encode_ext_keycode(keycode: u16) -> Result<[u8; 2], String> {
    if keycode > 0xFF00 {
        return Err(format!(
            "Makro tuş kodu 0x{keycode:04X} kodlanamaz (0xFF00 üstü ayrılmış)"
        ));
    }
    let wire = if keycode & 0x00FF == 0 {
        0xFF00 | (keycode >> 8)
    } else {
        keycode
    };
    Ok(wire.to_le_bytes())
}

fn decode_ext_keycode(lo: u8, hi: u8) -> u16 {
    let wire = u16::from_le_bytes([lo, hi]);
    if wire > 0xFF00 {
        (wire & 0x00FF) << 8
    } else {
        wire
    }
}

pub fn decode_macro(data: &[u8]) -> Vec<MacroStep> {
    let mut steps = Vec::new();
    let mut text = String::new();
    let mut i = 0;

    while i < data.len() {
        let b = data[i];
        if b != MACRO_ESCAPE {
            text.push(b as char);
            i += 1;
            continue;
        }
        if !text.is_empty() {
            steps.push(MacroStep {
                kind: "text".into(),
                text: std::mem::take(&mut text),
                keycode: 0,
                delay_ms: 0,
            });
        }
        if i + 1 >= data.len() {
            break;
        }
        let Some(action) = MacroAction::from_u8(data[i + 1]) else {
            i += 2;
            continue;
        };
        match action {
            MacroAction::SsTapCode | MacroAction::SsDownCode | MacroAction::SsUpCode
                if i + 2 < data.len() =>
            {
                let kind = match action {
                    MacroAction::SsTapCode => "tap",
                    MacroAction::SsDownCode => "down",
                    _ => "up",
                };
                steps.push(MacroStep {
                    kind: kind.into(),
                    text: String::new(),
                    keycode: data[i + 2] as u16,
                    delay_ms: 0,
                });
                i += 3;
            }
            MacroAction::VialMacroExtTap
            | MacroAction::VialMacroExtDown
            | MacroAction::VialMacroExtUp
                if i + 3 < data.len() =>
            {
                let kind = match action {
                    MacroAction::VialMacroExtTap => "tap",
                    MacroAction::VialMacroExtDown => "down",
                    _ => "up",
                };
                let kc = decode_ext_keycode(data[i + 2], data[i + 3]);
                steps.push(MacroStep {
                    kind: kind.into(),
                    text: String::new(),
                    keycode: kc,
                    delay_ms: 0,
                });
                i += 4;
            }
            MacroAction::SsDelayCode if i + 3 < data.len() => {
                steps.push(MacroStep {
                    kind: "delay".into(),
                    text: String::new(),
                    keycode: 0,
                    delay_ms: decode_delay(data[i + 2], data[i + 3]),
                });
                i += 4;
            }
            _ => {
                i += 2;
            }
        }
    }

    if !text.is_empty() {
        steps.push(MacroStep {
            kind: "text".into(),
            text,
            keycode: 0,
            delay_ms: 0,
        });
    }
    steps
}

pub fn encode_macro(steps: &[MacroStep]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    for s in steps {
        match s.kind.as_str() {
            "text" => {
                for ch in s.text.chars() {
                    let code = ch as u32;
                    if code == MACRO_ESCAPE as u32 || code == MACRO_TERMINATOR as u32 || code > 0x7F {
                        return Err(format!(
                            "Makro metni 0x{code:02x} karakterini içeremez; tuş adımı kullanın"
                        ));
                    }
                    out.push(code as u8);
                }
            }
            "delay" => {
                out.push(MACRO_ESCAPE);
                out.push(MacroAction::SsDelayCode as u8);
                out.extend_from_slice(&encode_delay(s.delay_ms));
            }
            "tap" | "down" | "up" => {
                if s.keycode == 0 {
                    return Err(
                        "Makro tuş adımı KC_NO (0x0000) olamaz; 0x00 makro sonlandırıcısıdır".into(),
                    );
                }
                if s.keycode > 0xFF {
                    let op = match s.kind.as_str() {
                        "tap" => MacroAction::VialMacroExtTap,
                        "down" => MacroAction::VialMacroExtDown,
                        _ => MacroAction::VialMacroExtUp,
                    };
                    out.push(MACRO_ESCAPE);
                    out.push(op as u8);
                    out.extend_from_slice(&encode_ext_keycode(s.keycode)?);
                } else {
                    let op = match s.kind.as_str() {
                        "tap" => MacroAction::SsTapCode,
                        "down" => MacroAction::SsDownCode,
                        _ => MacroAction::SsUpCode,
                    };
                    out.push(MACRO_ESCAPE);
                    out.push(op as u8);
                    out.push((s.keycode & 0xFF) as u8);
                }
            }
            other => return Err(format!("Bilinmeyen makro adım türü: {other}")),
        }
    }
    Ok(out)
}

pub fn split_macro_buffer(buffer: &[u8], count: usize) -> Vec<Vec<u8>> {
    let mut macros = Vec::with_capacity(count);
    let mut start = 0;
    for _ in 0..count {
        if start >= buffer.len() {
            macros.push(Vec::new());
            continue;
        }
        if let Some(rel) = buffer[start..].iter().position(|&b| b == MACRO_TERMINATOR) {
            macros.push(buffer[start..start + rel].to_vec());
            start += rel + 1;
        } else {
            macros.push(buffer[start..].to_vec());
            start = buffer.len();
        }
    }
    macros
}

#[allow(dead_code)]
pub fn join_macro_buffer(macros: &[Vec<u8>], size: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(size);
    for m in macros {
        out.extend_from_slice(m);
        out.push(MACRO_TERMINATOR);
    }
    if out.len() > size {
        return Err(format!(
            "Makrolar {} bayt gerektiriyor, tampon {} bayt",
            out.len(),
            size
        ));
    }
    out.resize(size, 0);
    Ok(out)
}
