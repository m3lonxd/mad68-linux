//! Wire protocol for the DuckBread onboard configuration interface (VIA + 0x96 channel).

pub use crate::devices::VENDOR_ID;

#[allow(dead_code)]
pub const PRODUCT_ID: u16 = 0x1058;
#[allow(dead_code)]
pub const BOOTLOADER_PRODUCT_ID: u16 = 0x2024;
pub const KNOWN_PROTOCOL_VERSION: u16 = 9;

pub const USAGE_PAGE: u16 = 0xFF60;
pub const USAGE: u16 = 0x61;

pub const REPORT_SIZE: usize = 32;
pub const PAYLOAD_OFFSET: usize = 1;
pub const MAX_PAYLOAD: usize = REPORT_SIZE - PAYLOAD_OFFSET; // 31
pub const BUFFER_HEADER: usize = 3;
pub const MAX_BUFFER_CHUNK: usize = MAX_PAYLOAD - BUFFER_HEADER; // 28

pub const CUSTOM_CHANNEL: u8 = 0x96;
pub const DATA_REPORTING_PREFIX: [u8; 3] = [0x02, CUSTOM_CHANNEL, 0x14];

#[allow(dead_code)]
pub const LAYER_COUNT: usize = 4;
#[allow(dead_code)]
pub const MATRIX_ROWS: usize = 5;
#[allow(dead_code)]
pub const MATRIX_COLS: usize = 15;
pub const KEYCODE_SIZE: usize = 2;
#[allow(dead_code)]
pub const KEYMAP_SIZE: usize = LAYER_COUNT * MATRIX_ROWS * MATRIX_COLS * KEYCODE_SIZE;
#[allow(dead_code)]
pub const TOTAL_KEYS: usize = MATRIX_ROWS * MATRIX_COLS;

pub const FULL_TRAVEL_MM: f32 = 3.50;
pub const TRAVEL_UNIT_MM: f32 = 0.01;
pub const TRAVEL_MAX_RAW: u16 = 0xFFFF;

/// Brightness ceiling used by the vendor's web driver (`BRIGHT_MAX = 0xD2`).
/// Always used for anything persisted to flash, so the board powers up safe.
pub const BRIGHTNESS_MAX: u8 = 210;
/// Highest value the brightness byte can carry (hardware overdrive ceiling).
pub const BRIGHTNESS_OVERDRIVE_MAX: u8 = 255;
/// UI brightness ceiling: 0..=210 hardware PWM, 211..=500 boost.
pub const BRIGHTNESS_UI_MAX: u16 = 500;

/// Maps the 0..=500 UI brightness to the brightness byte sent to the board.
///
/// 0..=210 is 1:1. Above that, with `overdrive` the byte rises linearly from
/// 210 to 255 (real extra LED current); without it the byte stays at 210 and
/// only [`boost_rgb`] raises the colour channels.
pub fn hw_brightness(ui_brightness: f32, overdrive: bool) -> u8 {
    let max_hw = BRIGHTNESS_MAX as f32;
    let ui = ui_brightness.clamp(0.0, BRIGHTNESS_UI_MAX as f32);
    if ui <= max_hw || !overdrive {
        return ui.min(max_hw).round() as u8;
    }
    let frac = (ui - max_hw) / (BRIGHTNESS_UI_MAX as f32 - max_hw);
    let span = (BRIGHTNESS_OVERDRIVE_MAX - BRIGHTNESS_MAX) as f32;
    (max_hw + frac * span).round().min(BRIGHTNESS_OVERDRIVE_MAX as f32) as u8
}

/// Inverse of [`hw_brightness`] (with overdrive) for values read back from the board.
pub fn ui_brightness_from_hw(hw: u8) -> f32 {
    if hw <= BRIGHTNESS_MAX {
        return hw as f32;
    }
    let span = (BRIGHTNESS_OVERDRIVE_MAX - BRIGHTNESS_MAX) as f32;
    let frac = (hw - BRIGHTNESS_MAX) as f32 / span;
    (BRIGHTNESS_MAX as f32 + frac * (BRIGHTNESS_UI_MAX as f32 - BRIGHTNESS_MAX as f32)).round()
}

/// 0..=210 leaves colour untouched; 211..=500 keeps hardware PWM at 210 and
/// multiplies RGB channels by 1.0x..2.38x (saturating at 255).
pub fn boost_rgb(rgb: [u8; 3], ui_brightness: f32) -> [u8; 3] {
    let max_hw = BRIGHTNESS_MAX as f32;
    if ui_brightness <= max_hw {
        return rgb;
    }
    let mult = (ui_brightness / max_hw).clamp(1.0, BRIGHTNESS_UI_MAX as f32 / max_hw);
    [
        (rgb[0] as f32 * mult).round().clamp(0.0, 255.0) as u8,
        (rgb[1] as f32 * mult).round().clamp(0.0, 255.0) as u8,
        (rgb[2] as f32 * mult).round().clamp(0.0, 255.0) as u8,
    ]
}
pub const DEFAULT_EFFECT_SPEED: u8 = 128;
pub const DEFAULT_EFFECT_COLOUR: [u8; 3] = [255, 255, 255];
pub const DEFAULT_LED_GAIN: [f32; 3] = [1.0, 0.23, 0.27];
pub const RAW_LED_GAIN: [f32; 3] = [1.0, 1.0, 1.0];

pub const BULK_OFFSET_AT: usize = 5;
pub const BULK_SIZE_AT: usize = 7;
pub const BULK_READ_DATA_AT: usize = 8;
pub const BULK_FLASH_OP_AT: usize = 8;
pub const BULK_WRITE_DATA_AT: usize = 9;
pub const MAX_BULK_WRITE_DATA: usize = REPORT_SIZE - BULK_WRITE_DATA_AT; // 23

pub const ACTUATION_ENTRY_V2: usize = 2;
pub const RAPID_TRIGGER_ENTRY_V2: usize = 5;

pub const MAX_ACTUATION_READ: usize = (REPORT_SIZE - BULK_READ_DATA_AT) / ACTUATION_ENTRY_V2; // 12
pub const MAX_ACTUATION_WRITE: usize = (REPORT_SIZE - BULK_WRITE_DATA_AT) / ACTUATION_ENTRY_V2; // 11
pub const MAX_RT_READ: usize = (REPORT_SIZE - BULK_READ_DATA_AT) / RAPID_TRIGGER_ENTRY_V2; // 4
pub const MAX_RT_WRITE: usize = (REPORT_SIZE - BULK_WRITE_DATA_AT) / RAPID_TRIGGER_ENTRY_V2; // 4

#[derive(Debug, Clone, Copy)]
pub struct LightEffectMeta {
    pub id: u8,
    pub tr_name: &'static str,
    pub en_name: &'static str,
    #[allow(dead_code)]
    pub has_color: bool,
    pub has_speed: bool,
}

pub const LIGHT_EFFECTS: &[LightEffectMeta] = &[
    LightEffectMeta { id: 0,  tr_name: "Kapalı",                   en_name: "Close",                                   has_color: false, has_speed: false },
    LightEffectMeta { id: 1,  tr_name: "Özel (Tuş Bazlı RGB)",     en_name: "Customization",                           has_color: true,  has_speed: false },
    LightEffectMeta { id: 2,  tr_name: "Sabit Tek Renk",           en_name: "Monochromatic Constant Brightness",       has_color: true,  has_speed: false },
    LightEffectMeta { id: 3,  tr_name: "Odak",                     en_name: "Focus",                                   has_color: true,  has_speed: false },
    LightEffectMeta { id: 4,  tr_name: "Statik Gökkuşağı (Dikey)", en_name: "Rainbow static decreasing up and down",   has_color: true,  has_speed: false },
    LightEffectMeta { id: 5,  tr_name: "Statik Gökkuşağı (Yatay)", en_name: "Rainbow static decreasing left and right", has_color: true,  has_speed: false },
    LightEffectMeta { id: 6,  tr_name: "Tek Renk Nefes",           en_name: "Monochromatic Breathing",                 has_color: true,  has_speed: true },
    LightEffectMeta { id: 7,  tr_name: "Şerit Dalga 1",            en_name: "Ribbon fluttering 1",                     has_color: true,  has_speed: true },
    LightEffectMeta { id: 8,  tr_name: "Şerit Dalga 2",            en_name: "Ribbon fluttering 2",                     has_color: true,  has_speed: true },
    LightEffectMeta { id: 9,  tr_name: "Dönen Kuşak 1",            en_name: "Rotating Belt 1",                         has_color: true,  has_speed: true },
    LightEffectMeta { id: 11, tr_name: "Dönen Kuşak 2",            en_name: "Rotating Belt 2",                         has_color: true,  has_speed: true },
    LightEffectMeta { id: 13, tr_name: "Spektrum Döngüsü",         en_name: "Spectrum Cycle",                          has_color: false, has_speed: true },
    LightEffectMeta { id: 19, tr_name: "Renkli Girdap 1",          en_name: "Colorful Swirls 1",                       has_color: false, has_speed: true },
    LightEffectMeta { id: 23, tr_name: "Renkli Girdap 2",          en_name: "Colorful Swirls 2",                       has_color: false, has_speed: true },
    LightEffectMeta { id: 25, tr_name: "Yılbaşı",                  en_name: "Christmas",                               has_color: false, has_speed: false },
    LightEffectMeta { id: 26, tr_name: "Spektrum Nefes",           en_name: "Spectrum Breathing",                      has_color: true,  has_speed: true },
    LightEffectMeta { id: 28, tr_name: "Spektrum Akışı",           en_name: "Spectrum Floating",                       has_color: true,  has_speed: true },
    LightEffectMeta { id: 30, tr_name: "Dijital Yağmur",           en_name: "Digital Rain",                            has_color: false, has_speed: false },
    LightEffectMeta { id: 31, tr_name: "Tek Renk Tepkime",         en_name: "Monochromatic Lighting Up",               has_color: true,  has_speed: true },
    LightEffectMeta { id: 36, tr_name: "Haç Işığı",                en_name: "Crucifix",                                has_color: true,  has_speed: true },
    LightEffectMeta { id: 39, tr_name: "Parmak Ucu Gökkuşağı",     en_name: "Fingertip Rainbow",                       has_color: false, has_speed: true },
];

pub fn effect_meta(id: u8) -> Option<&'static LightEffectMeta> {
    LIGHT_EFFECTS.iter().find(|e| e.id == id)
}

pub fn is_animated_effect(id: u8) -> bool {
    matches!(id, 6 | 7 | 8 | 9 | 11 | 13 | 19 | 23 | 26 | 28 | 31 | 36 | 39)
}

pub fn is_colour_effect(id: u8) -> bool {
    matches!(id, 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 11 | 26 | 28 | 31 | 36)
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd {
    GetProtocolVersion = 0x01,
    GetKeyboardValue = 0x02,
    SetKeyboardValue = 0x03,
    DynamicKeymapGetKeycode = 0x04,
    DynamicKeymapSetKeycode = 0x05,
    DynamicKeymapReset = 0x06,
    CustomSetValue = 0x07,
    CustomGetValue = 0x08,
    CustomSave = 0x09,
    EepromReset = 0x0A,
    BootloaderJump = 0x0B,
    DynamicKeymapMacroGetCount = 0x0C,
    DynamicKeymapMacroGetBufferSize = 0x0D,
    DynamicKeymapMacroGetBuffer = 0x0E,
    DynamicKeymapMacroSetBuffer = 0x0F,
    DynamicKeymapMacroReset = 0x10,
    DynamicKeymapGetLayerCount = 0x11,
    DynamicKeymapGetBuffer = 0x12,
    DynamicKeymapSetBuffer = 0x13,
    VialPrefix = 0xFE,
    Unhandled = 0xFF,
}

impl Cmd {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x01 => Some(Self::GetProtocolVersion),
            0x02 => Some(Self::GetKeyboardValue),
            0x03 => Some(Self::SetKeyboardValue),
            0x04 => Some(Self::DynamicKeymapGetKeycode),
            0x05 => Some(Self::DynamicKeymapSetKeycode),
            0x06 => Some(Self::DynamicKeymapReset),
            0x07 => Some(Self::CustomSetValue),
            0x08 => Some(Self::CustomGetValue),
            0x09 => Some(Self::CustomSave),
            0x0A => Some(Self::EepromReset),
            0x0B => Some(Self::BootloaderJump),
            0x0C => Some(Self::DynamicKeymapMacroGetCount),
            0x0D => Some(Self::DynamicKeymapMacroGetBufferSize),
            0x0E => Some(Self::DynamicKeymapMacroGetBuffer),
            0x0F => Some(Self::DynamicKeymapMacroSetBuffer),
            0x10 => Some(Self::DynamicKeymapMacroReset),
            0x11 => Some(Self::DynamicKeymapGetLayerCount),
            0x12 => Some(Self::DynamicKeymapGetBuffer),
            0x13 => Some(Self::DynamicKeymapSetBuffer),
            0xFE => Some(Self::VialPrefix),
            0xFF => Some(Self::Unhandled),
            _ => None,
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vendor {
    TapDanceGet = 0x01,
    TapDanceSet = 0x02,
    OneTogTh = 0x03,
    OneRt = 0x07,
    Calibrate = 0x08,
    RealtimeAdcAxle = 0x09,
    RealtimeTripAxle = 0x0A,
    DeadBand = 0x0B,
    EntryOpOrBufferTogTh = 0x0D,
    BufferRt = 0x0E,
    Dks = 0x0F,
    MixAxle = 0x10,
    Feature = 0x11,
    SaveLamplight = 0x12,
    Layer = 0x13,
    DataReporting = 0x14,
    ResetAll = 0x15,
    RealtimeAdcAxleBuffer = 0x16,
    RealtimeTripAxleBuffer = 0x17,
    CalibrationStart = 0x18,
    CalibrationFinish = 0x19,
    CompleteStatusBuffer = 0x1B,
    AdcTripCompStatusBuffer = 0x1C,
    BottomOptimizeSwitch = 0x1D,
    GameMode = 0x1E,
    Calibration = 0x1F,
    Rs = 0x20,
    BoxLight = 0x21,
    LightInfo = 0x41,
    SetCustomLamplight = 0x42,
    GetCustomLamplight = 0x45,
    Iap = 0x98,
}

impl Vendor {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x01 => Some(Self::TapDanceGet),
            0x02 => Some(Self::TapDanceSet),
            0x03 => Some(Self::OneTogTh),
            0x07 => Some(Self::OneRt),
            0x08 => Some(Self::Calibrate),
            0x09 => Some(Self::RealtimeAdcAxle),
            0x0A => Some(Self::RealtimeTripAxle),
            0x0B => Some(Self::DeadBand),
            0x0D => Some(Self::EntryOpOrBufferTogTh),
            0x0E => Some(Self::BufferRt),
            0x0F => Some(Self::Dks),
            0x10 => Some(Self::MixAxle),
            0x11 => Some(Self::Feature),
            0x12 => Some(Self::SaveLamplight),
            0x13 => Some(Self::Layer),
            0x14 => Some(Self::DataReporting),
            0x15 => Some(Self::ResetAll),
            0x16 => Some(Self::RealtimeAdcAxleBuffer),
            0x17 => Some(Self::RealtimeTripAxleBuffer),
            0x18 => Some(Self::CalibrationStart),
            0x19 => Some(Self::CalibrationFinish),
            0x1B => Some(Self::CompleteStatusBuffer),
            0x1C => Some(Self::AdcTripCompStatusBuffer),
            0x1D => Some(Self::BottomOptimizeSwitch),
            0x1E => Some(Self::GameMode),
            0x1F => Some(Self::Calibration),
            0x20 => Some(Self::Rs),
            0x21 => Some(Self::BoxLight),
            0x41 => Some(Self::LightInfo),
            0x42 => Some(Self::SetCustomLamplight),
            0x45 => Some(Self::GetCustomLamplight),
            0x98 => Some(Self::Iap),
            _ => None,
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum SubField {
    Get = 0x01,
    GetBuffer = 0x02,
    Set = 0x03,
    SetBuffer = 0x04,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum FlashOp {
    Normal = 0x00,
    Erase = 0x01,
    Write = 0x02,
    EraseAndWrite = 0x03,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AdvancedKeyMode {
    None = 0x00,
    Rs = 0x01,
    Socd = 0x02,
    SocdKey1 = 0x03,
    SocdKey2 = 0x04,
    SocdBalance = 0x05,
    Oks = 0x06,
}

impl AdvancedKeyMode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0x01 => Self::Rs,
            0x02 => Self::Socd,
            0x03 => Self::SocdKey1,
            0x04 => Self::SocdKey2,
            0x05 => Self::SocdBalance,
            0x06 => Self::Oks,
            _ => Self::None,
        }
    }

    pub fn label_tr(self) -> &'static str {
        match self {
            Self::None => "Kapalı",
            Self::Rs => "Rappy Snappy (En Derin Tuş)",
            Self::Socd => "SOCD — Son Tuş Önceliği (Snap Tap)",
            Self::SocdKey1 => "SOCD — Tuş 1 Öncelikli",
            Self::SocdKey2 => "SOCD — Tuş 2 Öncelikli",
            Self::SocdBalance => "SOCD — Nötr (İptal)",
            Self::Oks => "OKS",
        }
    }

    pub fn short_badge(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Rs => "RS",
            Self::Oks => "OKS",
            _ => "SOCD",
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroAction {
    SsTapCode = 0x01,
    SsDownCode = 0x02,
    SsUpCode = 0x03,
    SsDelayCode = 0x04,
    VialMacroExtTap = 0x05,
    VialMacroExtDown = 0x06,
    VialMacroExtUp = 0x07,
}

impl MacroAction {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x01 => Some(Self::SsTapCode),
            0x02 => Some(Self::SsDownCode),
            0x03 => Some(Self::SsUpCode),
            0x04 => Some(Self::SsDelayCode),
            0x05 => Some(Self::VialMacroExtTap),
            0x06 => Some(Self::VialMacroExtDown),
            0x07 => Some(Self::VialMacroExtUp),
            _ => None,
        }
    }
}

pub fn is_write_cmd(cmd: Cmd) -> bool {
    matches!(
        cmd,
        Cmd::SetKeyboardValue
            | Cmd::DynamicKeymapSetKeycode
            | Cmd::DynamicKeymapSetBuffer
            | Cmd::DynamicKeymapMacroSetBuffer
            | Cmd::CustomSetValue
            | Cmd::CustomSave
            | Cmd::DynamicKeymapReset
            | Cmd::DynamicKeymapMacroReset
            | Cmd::EepromReset
            | Cmd::BootloaderJump
    )
}

pub fn is_dangerous_cmd(cmd: Cmd) -> bool {
    matches!(
        cmd,
        Cmd::DynamicKeymapReset
            | Cmd::DynamicKeymapMacroReset
            | Cmd::EepromReset
            | Cmd::BootloaderJump
    )
}

pub fn is_dangerous_vendor(sub: Vendor) -> bool {
    matches!(
        sub,
        Vendor::Calibrate
            | Vendor::CalibrationStart
            | Vendor::CalibrationFinish
            | Vendor::ResetAll
            | Vendor::Iap
    )
}

pub const fn keymap_size(rows: usize, cols: usize, layers: usize) -> usize {
    layers * rows * cols * KEYCODE_SIZE
}

#[allow(dead_code)]
pub const fn keymap_offset(layer: usize, row: usize, col: usize, rows: usize, cols: usize) -> usize {
    ((layer * rows + row) * cols + col) * KEYCODE_SIZE
}

pub fn encode_rgb(r: u8, g: u8, b: u8, gain: [f32; 3]) -> [u8; 3] {
    [
        ((r as f32 * gain[0]).round()).clamp(0.0, 255.0) as u8,
        ((g as f32 * gain[1]).round()).clamp(0.0, 255.0) as u8,
        ((b as f32 * gain[2]).round()).clamp(0.0, 255.0) as u8,
    ]
}

pub fn decode_rgb(data: [u8; 3], gain: [f32; 3]) -> [u8; 3] {
    let conv = |v: u8, g: f32| -> u8 {
        if g > 0.0 {
            ((v as f32 / g).round()).clamp(0.0, 255.0) as u8
        } else {
            v
        }
    };
    [conv(data[0], gain[0]), conv(data[1], gain[1]), conv(data[2], gain[2])]
}

pub fn travel_to_mm(raw: u16) -> f32 {
    ((raw as f32) * TRAVEL_UNIT_MM * 100.0).round() / 100.0
}

pub fn mm_to_travel(mm: f32) -> u16 {
    (mm / TRAVEL_UNIT_MM).round().clamp(0.0, TRAVEL_MAX_RAW as f32) as u16
}

pub fn travel_bytes(mm: f32) -> [u8; 2] {
    mm_to_travel(mm).to_be_bytes()
}

pub fn travel_from_bytes(hi: u8, lo: u8) -> f32 {
    travel_to_mm(u16::from_be_bytes([hi, lo]))
}

pub fn build(cmd: Cmd, payload: &[u8]) -> Result<[u8; REPORT_SIZE], String> {
    if payload.len() > MAX_PAYLOAD {
        return Err(format!("payload {} exceeds {}", payload.len(), MAX_PAYLOAD));
    }
    let mut buf = [0u8; REPORT_SIZE];
    buf[0] = cmd as u8;
    buf[PAYLOAD_OFFSET..PAYLOAD_OFFSET + payload.len()].copy_from_slice(payload);
    Ok(buf)
}

pub fn build_vendor(cmd: Cmd, sub: Vendor, payload: &[u8]) -> Result<[u8; REPORT_SIZE], String> {
    if 2 + payload.len() > MAX_PAYLOAD {
        return Err(format!("payload {} exceeds {}", 2 + payload.len(), MAX_PAYLOAD));
    }
    let mut buf = [0u8; REPORT_SIZE];
    buf[0] = cmd as u8;
    buf[PAYLOAD_OFFSET] = CUSTOM_CHANNEL;
    buf[PAYLOAD_OFFSET + 1] = sub as u8;
    buf[PAYLOAD_OFFSET + 2..PAYLOAD_OFFSET + 2 + payload.len()].copy_from_slice(payload);
    Ok(buf)
}

pub fn build_buffer_read(cmd: Cmd, offset: u16, size: u8) -> Result<[u8; REPORT_SIZE], String> {
    if size as usize > MAX_BUFFER_CHUNK {
        return Err(format!("size {} exceeds {}", size, MAX_BUFFER_CHUNK));
    }
    let off = offset.to_be_bytes();
    build(cmd, &[off[0], off[1], size])
}

pub fn build_buffer_write(cmd: Cmd, offset: u16, data: &[u8]) -> Result<[u8; REPORT_SIZE], String> {
    if data.len() > MAX_BUFFER_CHUNK {
        return Err(format!("data {} exceeds {}", data.len(), MAX_BUFFER_CHUNK));
    }
    let off = offset.to_be_bytes();
    let mut buf = [0u8; REPORT_SIZE];
    buf[0] = cmd as u8;
    buf[PAYLOAD_OFFSET] = off[0];
    buf[PAYLOAD_OFFSET + 1] = off[1];
    buf[PAYLOAD_OFFSET + 2] = data.len() as u8;
    buf[PAYLOAD_OFFSET + 3..PAYLOAD_OFFSET + 3 + data.len()].copy_from_slice(data);
    Ok(buf)
}

pub fn build_bulk_read(sub: Vendor, offset: u16, count: u8) -> Result<[u8; REPORT_SIZE], String> {
    let mut buf = [0u8; REPORT_SIZE];
    buf[0] = Cmd::GetKeyboardValue as u8;
    buf[PAYLOAD_OFFSET] = CUSTOM_CHANNEL;
    buf[PAYLOAD_OFFSET + 1] = sub as u8;
    let ob = offset.to_be_bytes();
    buf[BULK_OFFSET_AT] = ob[0];
    buf[BULK_OFFSET_AT + 1] = ob[1];
    buf[BULK_SIZE_AT] = count;
    Ok(buf)
}

pub fn build_bulk_write(
    sub: Vendor,
    offset: u16,
    count: u8,
    data: &[u8],
    flash_op: FlashOp,
) -> Result<[u8; REPORT_SIZE], String> {
    if data.len() > MAX_BULK_WRITE_DATA {
        return Err(format!(
            "bulk write data {} exceeds {}",
            data.len(),
            MAX_BULK_WRITE_DATA
        ));
    }
    let mut buf = [0u8; REPORT_SIZE];
    buf[0] = Cmd::SetKeyboardValue as u8;
    buf[PAYLOAD_OFFSET] = CUSTOM_CHANNEL;
    buf[PAYLOAD_OFFSET + 1] = sub as u8;
    let ob = offset.to_be_bytes();
    buf[BULK_OFFSET_AT] = ob[0];
    buf[BULK_OFFSET_AT + 1] = ob[1];
    buf[BULK_SIZE_AT] = count;
    buf[BULK_FLASH_OP_AT] = flash_op as u8;
    buf[BULK_WRITE_DATA_AT..BULK_WRITE_DATA_AT + data.len()].copy_from_slice(data);
    Ok(buf)
}

#[derive(Debug, Clone)]
pub struct Reply {
    pub raw: [u8; REPORT_SIZE],
}

impl Reply {
    pub fn command_id(&self) -> u8 {
        self.raw[0]
    }

    pub fn payload(&self) -> &[u8] {
        &self.raw[PAYLOAD_OFFSET..]
    }

    pub fn buffer_data(&self) -> &[u8] {
        let size = self.raw[PAYLOAD_OFFSET + 2] as usize;
        let start = PAYLOAD_OFFSET + BUFFER_HEADER;
        let end = (start + size).min(REPORT_SIZE);
        &self.raw[start..end]
    }

    pub fn is_unhandled(&self) -> bool {
        self.command_id() == Cmd::Unhandled as u8
    }

    pub fn is_data_reporting(&self) -> bool {
        self.raw[0..3] == DATA_REPORTING_PREFIX
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packet_builders_enforce_exact_payload_and_chunk_limits() {
        let max_p = vec![0xAB; MAX_PAYLOAD];
        let pkt = build(Cmd::CustomGetValue, &max_p).unwrap();
        assert_eq!(pkt[0], Cmd::CustomGetValue as u8);
        assert_eq!(&pkt[PAYLOAD_OFFSET..], max_p.as_slice());

        let over_p = vec![0xAB; MAX_PAYLOAD + 1];
        assert!(build(Cmd::CustomGetValue, &over_p).is_err());

        let max_vendor = MAX_PAYLOAD - 2;
        let vp = vec![0x55; max_vendor];
        let vpkt = build_vendor(Cmd::SetKeyboardValue, Vendor::LightInfo, &vp).unwrap();
        assert_eq!(vpkt[1], CUSTOM_CHANNEL);
        assert_eq!(vpkt[2], Vendor::LightInfo as u8);
        assert_eq!(&vpkt[3..], vp.as_slice());

        let over_vendor = vec![0x55; max_vendor + 1];
        assert!(build_vendor(Cmd::SetKeyboardValue, Vendor::LightInfo, &over_vendor).is_err());
    }

    #[test]
    fn buffer_read_and_write_framing_boundaries() {
        let r_ok = build_buffer_read(Cmd::DynamicKeymapGetBuffer, 0x0123, MAX_BUFFER_CHUNK as u8).unwrap();
        assert_eq!(r_ok[0], Cmd::DynamicKeymapGetBuffer as u8);
        assert_eq!(&r_ok[1..4], &[0x01, 0x23, MAX_BUFFER_CHUNK as u8]);
        assert!(build_buffer_read(Cmd::DynamicKeymapGetBuffer, 0, (MAX_BUFFER_CHUNK + 1) as u8).is_err());

        let data = vec![0x7E; MAX_BUFFER_CHUNK];
        let w_ok = build_buffer_write(Cmd::DynamicKeymapMacroSetBuffer, 0x0204, &data).unwrap();
        assert_eq!(w_ok[0], Cmd::DynamicKeymapMacroSetBuffer as u8);
        assert_eq!(&w_ok[1..4], &[0x02, 0x04, MAX_BUFFER_CHUNK as u8]);
        assert_eq!(&w_ok[4..], data.as_slice());

        let too_long = vec![0x7E; MAX_BUFFER_CHUNK + 1];
        assert!(build_buffer_write(Cmd::DynamicKeymapMacroSetBuffer, 0, &too_long).is_err());
    }

    #[test]
    fn reply_clamps_oversized_buffer_length_and_detects_flags() {
        let mut raw = [0u8; REPORT_SIZE];
        raw[0] = Cmd::DynamicKeymapGetBuffer as u8;
        raw[PAYLOAD_OFFSET + 2] = 255; // exceeds available 28 bytes
        raw[PAYLOAD_OFFSET + BUFFER_HEADER] = 0xAA;
        raw[REPORT_SIZE - 1] = 0xBB;
        let reply = Reply { raw };
        let sliced = reply.buffer_data();
        assert_eq!(sliced.len(), MAX_BUFFER_CHUNK);
        assert_eq!(sliced[0], 0xAA);
        assert_eq!(sliced[MAX_BUFFER_CHUNK - 1], 0xBB);
        assert!(!reply.is_unhandled());
        assert!(!reply.is_data_reporting());

        let mut unhandled = [0u8; REPORT_SIZE];
        unhandled[0] = Cmd::Unhandled as u8;
        assert!(Reply { raw: unhandled }.is_unhandled());

        let mut reporting = [0u8; REPORT_SIZE];
        reporting[0..3].copy_from_slice(&DATA_REPORTING_PREFIX);
        assert!(Reply { raw: reporting }.is_data_reporting());
    }

    #[test]
    fn rgb_and_travel_edge_cases_avoid_nan_and_overflow() {
        assert_eq!(decode_rgb([12, 34, 56], [0.0, 0.0, 0.0]), [12, 34, 56]);
        assert_eq!(encode_rgb(200, 200, 200, [2.0, 1.0, 0.5]), [255, 200, 100]);
        assert_eq!(mm_to_travel(-5.0), 0);
        assert_eq!(mm_to_travel(10_000.0), TRAVEL_MAX_RAW);
        assert_eq!(keymap_offset(2, 3, 4, 5, 15), ((2 * 5 + 3) * 15 + 4) * 2);
    }

    #[test]
    fn enum_parsers_handle_unknown_bytes_safely() {
        assert_eq!(Cmd::from_u8(0xFF), Some(Cmd::Unhandled));
        assert_eq!(Cmd::from_u8(0x99), None);
        assert_eq!(Vendor::from_u8(0x41), Some(Vendor::LightInfo));
        assert_eq!(Vendor::from_u8(0xEE), None);
        assert_eq!(AdvancedKeyMode::from_u8(0x02), AdvancedKeyMode::Socd);
        assert_eq!(AdvancedKeyMode::from_u8(0x7F), AdvancedKeyMode::None);
        assert_eq!(MacroAction::from_u8(0x07), Some(MacroAction::VialMacroExtUp));
        assert_eq!(MacroAction::from_u8(0x00), None);
    }
}

#[cfg(test)]
mod extra_protocol_tests {
    use super::*;

    #[test]
    fn hw_brightness_and_boost_respect_overdrive_ceiling() {
        assert_eq!(hw_brightness(100.0, false), 100);
        assert_eq!(hw_brightness(500.0, false), BRIGHTNESS_MAX);
        assert_eq!(hw_brightness(500.0, true), BRIGHTNESS_OVERDRIVE_MAX);
        assert!((ui_brightness_from_hw(BRIGHTNESS_MAX) - BRIGHTNESS_MAX as f32).abs() < 1.0);
        assert_eq!(boost_rgb([100, 150, 200], 100.0), [100, 150, 200]);
        assert!(boost_rgb([100, 100, 100], 500.0)[0] > 200);
    }

    #[test]
    fn bulk_write_rejects_oversized_payload_and_travel_roundtrips() {
        let tb = travel_bytes(1.75);
        assert!((travel_from_bytes(tb[0], tb[1]) - 1.75).abs() < 0.02);
        let too_big = vec![0u8; MAX_BULK_WRITE_DATA + 1];
        assert!(build_bulk_write(Vendor::OneTogTh, 0, 1, &too_big, FlashOp::Write).is_err());
        let ok = build(Cmd::GetProtocolVersion, &[1, 2]).unwrap();
        let rep = Reply { raw: ok };
        assert_eq!(rep.command_id(), Cmd::GetProtocolVersion as u8);
    }
}
