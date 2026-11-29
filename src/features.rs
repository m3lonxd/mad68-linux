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
    let clamped = (ms as u32).min(254 * 255 + 254);
    [((clamped % 255) + 1) as u8, ((clamped / 255) + 1) as u8]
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
                let kc = (data[i + 2] as u16) | ((data[i + 3] as u16) << 8);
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
                if s.keycode > 0xFF {
                    let op = match s.kind.as_str() {
                        "tap" => MacroAction::VialMacroExtTap,
                        "down" => MacroAction::VialMacroExtDown,
                        _ => MacroAction::VialMacroExtUp,
                    };
                    out.push(MACRO_ESCAPE);
                    out.push(op as u8);
                    out.push((s.keycode & 0xFF) as u8);
                    out.push(((s.keycode >> 8) & 0xFF) as u8);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_delay_never_overflows_to_macro_terminator() {
        for ms in [0u16, 1, 254, 255, 300, 65024, 65025, u16::MAX] {
            let [b1, b2] = encode_delay(ms);
            assert_ne!(b1, MACRO_TERMINATOR, "b1 must never be 0 for ms={ms}");
            assert_ne!(b2, MACRO_TERMINATOR, "b2 must never be 0 for ms={ms}");
        }
        assert_eq!(encode_delay(65024), [255, 255]);
        assert_eq!(encode_delay(65025), [255, 255]);
        assert_eq!(decode_delay(255, 255), 65024);
    }

    #[test]
    fn split_and_join_macro_buffer_edge_cases() {
        // Exact capacity fit succeeds without padding; +1 byte fails cleanly.
        let slots = vec![Vec::new(), b"abc".to_vec(), vec![0x01, 0x01, 0x04]];
        // Bytes needed: 1 (empty+NUL) + 4 ("abc"+NUL) + 4 (3 bytes+NUL) = 9
        let exact = join_macro_buffer(&slots, 9).unwrap();
        assert_eq!(exact, vec![0, b'a', b'b', b'c', 0, 1, 1, 4, 0]);
        assert_eq!(split_macro_buffer(&exact, 3), slots);
        assert!(join_macro_buffer(&slots, 8).is_err());

        // Missing final terminator, shorter buffer than requested count, empty, and count=0.
        assert_eq!(
            split_macro_buffer(b"one\0two", 4),
            vec![b"one".to_vec(), b"two".to_vec(), Vec::new(), Vec::new()]
        );
        assert_eq!(split_macro_buffer(&[], 2), vec![Vec::<u8>::new(), Vec::new()]);
        assert!(split_macro_buffer(b"abc\0", 0).is_empty());
    }

    #[test]
    fn encode_and_decode_macro_validate_inputs_and_truncated_escapes() {
        for bad_text in ["a\0b", "a\x01b", "ğ"] {
            let step = MacroStep {
                kind: "text".into(),
                text: bad_text.into(),
                keycode: 0,
                delay_ms: 0,
            };
            assert!(encode_macro(&[step]).is_err(), "expected error for {bad_text:?}");
        }

        let bad_kind = MacroStep { kind: "bogus".into(), text: String::new(), keycode: 0, delay_ms: 0 };
        assert!(encode_macro(&[bad_kind]).is_err());

        // 8-bit vs 16-bit extended down/up/tap keycodes round-trip cleanly.
        let steps = vec![
            MacroStep { kind: "down".into(), text: String::new(), keycode: 0x00E1, delay_ms: 0 },
            MacroStep { kind: "up".into(), text: String::new(), keycode: 0x5221, delay_ms: 0 },
            MacroStep { kind: "down".into(), text: String::new(), keycode: 0x7701, delay_ms: 0 },
        ];
        let encoded = encode_macro(&steps).unwrap();
        assert_eq!(decode_macro(&encoded), steps);

        // Truncated escape frames and unknown action bytes must not panic.
        assert!(decode_macro(&[MACRO_ESCAPE]).is_empty());
        assert!(decode_macro(&[MACRO_ESCAPE, MacroAction::SsTapCode as u8]).is_empty());
        assert_eq!(
            decode_macro(&[MACRO_ESCAPE, MacroAction::SsDelayCode as u8, b'z']),
            vec![MacroStep { kind: "text".into(), text: "z".into(), keycode: 0, delay_ms: 0 }]
        );
        assert_eq!(
            decode_macro(&[MACRO_ESCAPE, MacroAction::VialMacroExtTap as u8, b'y']),
            vec![MacroStep { kind: "text".into(), text: "y".into(), keycode: 0, delay_ms: 0 }]
        );
        assert_eq!(
            decode_macro(&[MACRO_ESCAPE, 0xFE, b'x']),
            vec![MacroStep { kind: "text".into(), text: "x".into(), keycode: 0, delay_ms: 0 }]
        );
    }

    #[test]
    fn dks_roundtrip_and_short_slice_safety() {
        let dks = Dks {
            index: 3,
            actions: [
                DksAction { status: 0x03FF, keycode: 0x0004 },
                DksAction { status: 0x0005, keycode: 0x5220 },
                DksAction { status: 0, keycode: 0 },
                DksAction { status: 0x0201, keycode: 0x002C },
            ],
        };
        let bytes = dks.to_bytes();
        assert_eq!(Dks::from_bytes(3, &bytes), dks);

        // Fewer than 16 bytes decodes only complete 4-byte action slots.
        let partial = Dks::from_bytes(1, &bytes[..6]);
        assert_eq!(partial.actions[0], dks.actions[0]);
        assert_eq!(partial.actions[1], DksAction::default());
    }
}

#[cfg(test)]
mod extra_features_tests {
    use super::*;

    #[test]
    fn dks_action_and_macro_buffer_join_split_roundtrip() {
        let act = DksAction { status: 0x0102, keycode: 0x0004 };
        let b = act.to_bytes();
        assert_eq!(DksAction::from_bytes(&b), act);

        let parts = vec![vec![0x11, 0x12], vec![0x21]];
        let joined = join_macro_buffer(&parts, 10).unwrap();
        assert_eq!(joined.len(), 10);
        let split = split_macro_buffer(&joined, 2);
        assert_eq!(split, parts);
        assert!(join_macro_buffer(&parts, 2).is_err());
    }
}
