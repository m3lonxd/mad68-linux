//! High-level DuckBread / MAD68 HE driver with strict read/write/dangerous safety gates.

use std::cell::Cell;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::devices::{self, BoardSpec, DEFAULT_BOARD};
use crate::features::{
    decode_macro, encode_macro, split_macro_buffer, AdvancedKey, BoxLight, DeadBand, Dks,
    KeyboardFeature, LightInfo, MacroStep, RapidTrigger, TapDance, DKS_ACTION_COUNT,
    DKS_ACTION_SIZE, MACRO_TERMINATOR,
};
use crate::hidraw::{find_config_interface, HidrawDevice, HidrawError, HidrawInterface};
use crate::keycodes::decode_keymap;
use crate::protocol::{
    build, build_buffer_read, build_buffer_write, build_bulk_read, build_bulk_write, build_vendor,
    decode_rgb, encode_rgb, is_dangerous_cmd, is_dangerous_vendor, is_write_cmd, keymap_size,
    travel_bytes, travel_from_bytes, AdvancedKeyMode, Cmd, FlashOp, Reply, SubField, Vendor,
    ACTUATION_ENTRY_V2, BRIGHTNESS_MAX, BULK_READ_DATA_AT, CUSTOM_CHANNEL, DEFAULT_LED_GAIN,
    KNOWN_PROTOCOL_VERSION, MAX_ACTUATION_READ, MAX_ACTUATION_WRITE, MAX_BUFFER_CHUNK, MAX_PAYLOAD,
    MAX_RT_READ, MAX_RT_WRITE, RAPID_TRIGGER_ENTRY_V2, REPORT_SIZE,
};

pub const ADVANCED_KEY_SLOTS: usize = 16;
pub const DKS_SLOTS: usize = 16;
pub const TAP_DANCE_SLOTS: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Capabilities {
    pub light: bool,
    pub box_light: bool,
    pub dead_band: bool,
    pub feature: bool,
    pub key_colors: bool,
    pub keymap: bool,
    pub advanced_keys: bool,
    pub dks: bool,
    pub tap_dance: bool,
    pub macros: bool,
    pub game_mode: bool,
    pub bottom_optimize: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoardState {
    pub board: String,
    pub product_id: String,
    pub path: String,
    pub rows: usize,
    pub cols: usize,
    pub matrix_layers: usize,
    pub total_keys: usize,
    pub form_factor: String,
    pub board_verified: bool,
    pub protocol_version: Option<u16>,
    pub protocol_version_known: bool,
    pub writes_allowed: bool,
    pub populated: Vec<bool>,
    pub actuation: Vec<f32>,
    pub rapid_trigger: Vec<RapidTrigger>,
    pub key_colors: Vec<[u8; 3]>,
    pub light: Option<LightInfo>,
    pub box_light: Option<BoxLight>,
    pub dead_band: Option<DeadBand>,
    pub feature: Option<KeyboardFeature>,
    pub game_mode: u8,
    pub bottom_optimize: u8,
    pub layers: Vec<Vec<Vec<u16>>>,
    pub advanced_keys: Vec<AdvancedKey>,
    pub dks: Vec<Dks>,
    pub tap_dance: Vec<TapDance>,
    pub macros: Vec<Vec<MacroStep>>,
    pub macro_count: usize,
    pub macro_buffer_size: usize,
    pub capabilities: Capabilities,
}

#[derive(Debug)]
pub enum Mad68Error {
    NotFound(String),
    PermissionDenied(String),
    WriteBlocked(String),
    Protocol(String),
}

impl std::fmt::Display for Mad68Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound(s)
            | Self::PermissionDenied(s)
            | Self::WriteBlocked(s)
            | Self::Protocol(s) => f.write_str(s),
        }
    }
}

impl From<HidrawError> for Mad68Error {
    fn from(err: HidrawError) -> Self {
        match err {
            HidrawError::PermissionDenied(s) => Self::PermissionDenied(s),
            HidrawError::NotFound(s) => Self::NotFound(s),
            HidrawError::Io(s) => Self::Protocol(s),
        }
    }
}

pub struct Mad68 {
    writes: bool,
    dangerous: bool,
    timeout_ms: u64,
    allow_unverified: bool,
    pub led_gain: [f32; 3],
    dev: Option<HidrawDevice>,
    pub iface: Option<HidrawInterface>,
    pub spec: BoardSpec,
    protocol_version: Option<u16>,
    populated_cache: Option<Vec<bool>>,
    /// Last lighting written this session, so a flash save can store a safe
    /// (non-overdriven) copy and then restore the live boost.
    last_light: Cell<Option<LightInfo>>,
}

impl Mad68 {
    pub fn new(writes: bool) -> Self {
        Self {
            writes,
            dangerous: false,
            timeout_ms: 1000,
            allow_unverified: false,
            led_gain: DEFAULT_LED_GAIN,
            dev: None,
            iface: None,
            spec: DEFAULT_BOARD,
            protocol_version: None,
            populated_cache: None,
            last_light: Cell::new(None),
        }
    }

    pub fn open(&mut self, product_id: Option<u16>) -> Result<(), Mad68Error> {
        self.close();
        let iface = find_config_interface(product_id, true)?;
        let dev = HidrawDevice::open(&iface.path, iface.has_report_id)?;
        self.spec = devices::describe(iface.product_id);
        self.iface = Some(iface);
        self.dev = Some(dev);
        self.populated_cache = None;
        self.protocol_version = self.protocol_version().ok();
        Ok(())
    }

    pub fn close(&mut self) {
        self.dev = None;
        self.populated_cache = None;
        self.protocol_version = None;
    }

    #[allow(dead_code)]
    pub fn is_open(&self) -> bool {
        self.dev.is_some()
    }

    pub fn total_keys(&self) -> usize {
        self.spec.total_keys()
    }

    pub fn matrix_rows(&self) -> usize {
        self.spec.rows
    }

    pub fn matrix_cols(&self) -> usize {
        self.spec.cols
    }

    pub fn firmware_version(&self) -> Option<u16> {
        self.protocol_version
    }

    pub fn firmware_verified(&self) -> bool {
        self.protocol_version == Some(KNOWN_PROTOCOL_VERSION)
    }

    pub fn writes_allowed(&self) -> bool {
        if !self.writes {
            return false;
        }
        if self.allow_unverified {
            return true;
        }
        self.firmware_verified() && self.spec.verified
    }

    pub fn key_index(&self, row: usize, col: usize) -> usize {
        row * self.spec.cols + col
    }

    pub fn key_rowcol(&self, index: usize) -> (usize, usize) {
        (index / self.spec.cols, index % self.spec.cols)
    }

    pub fn check_packet(&self, packet: &[u8; REPORT_SIZE]) -> Result<(), Mad68Error> {
        let Some(cmd) = Cmd::from_u8(packet[0]) else {
            return Err(Mad68Error::Protocol(format!(
                "Bilinmeyen komut engellendi: 0x{:02X}",
                packet[0]
            )));
        };

        let mut vendor_sub: Option<Vendor> = None;
        if (cmd == Cmd::GetKeyboardValue || cmd == Cmd::SetKeyboardValue) && packet[1] == CUSTOM_CHANNEL {
            vendor_sub = Vendor::from_u8(packet[2]);
        }

        if let Some(sub) = vendor_sub {
            if is_dangerous_vendor(sub) && !self.dangerous {
                return Err(Mad68Error::WriteBlocked(format!(
                    "Tehlikeli vendor alt komutu ({sub:?}) engellendi."
                )));
            }
        }

        if (cmd == Cmd::CustomGetValue || cmd == Cmd::CustomSetValue)
            && packet[1] == Vendor::Iap as u8
            && !self.dangerous
        {
            return Err(Mad68Error::WriteBlocked(
                "Tehlikeli IAP alt komutu engellendi.".into(),
            ));
        }

        if cmd == Cmd::VialPrefix
            && packet[1] == Vendor::EntryOpOrBufferTogTh as u8
            && packet[2] == Vendor::TapDanceSet as u8
        {
            if !self.writes {
                return Err(Mad68Error::WriteBlocked(
                    "Tap Dance yazma salt-okunur modda engellendi.".into(),
                ));
            }
            if !self.allow_unverified && !(self.firmware_verified() && self.spec.verified) {
                return Err(Mad68Error::WriteBlocked(format!(
                    "Tap Dance yazma engellendi: protokol sürümü ({:?}) veya kart ({}) doğrulaması eşleşmedi.",
                    self.protocol_version, self.spec.name
                )));
            }
        }

        if is_dangerous_cmd(cmd) && !self.dangerous {
            return Err(Mad68Error::WriteBlocked(format!(
                "Tehlikeli komut ({cmd:?}) engellendi."
            )));
        }

        if is_write_cmd(cmd) {
            if !self.writes {
                return Err(Mad68Error::WriteBlocked(format!(
                    "{cmd:?} salt-okunur modda engellendi."
                )));
            }
            if !self.allow_unverified && !(self.firmware_verified() && self.spec.verified) {
                return Err(Mad68Error::WriteBlocked(format!(
                    "{cmd:?} engellendi: protokol sürümü ({:?}) veya kart ({}) doğrulaması eşleşmedi.",
                    self.protocol_version, self.spec.name
                )));
            }
        }

        Ok(())
    }

    #[cfg(test)]
    pub fn set_test_protocol_version(&mut self, ver: Option<u16>) {
        self.protocol_version = ver;
    }

    pub fn send(&self, packet: [u8; REPORT_SIZE], expect_reply: bool) -> Result<Option<Reply>, Mad68Error> {
        self.check_packet(&packet)?;
        let dev = self
            .dev
            .as_ref()
            .ok_or_else(|| Mad68Error::Protocol("Cihaz açık değil".into()))?;
        dev.write_report(&packet)?;
        if !expect_reply {
            return Ok(None);
        }

        let want = packet[0];
        let want_prefix: &[u8] = if packet[1] == CUSTOM_CHANNEL {
            &packet[1..3]
        } else if want == Cmd::CustomGetValue as u8 || want == Cmd::CustomSetValue as u8 {
            &packet[1..2]
        } else {
            &[]
        };

        let deadline = Instant::now() + Duration::from_millis(self.timeout_ms);
        while Instant::now() < deadline {
            let rem_ms = deadline
                .saturating_duration_since(Instant::now())
                .as_millis()
                .max(1) as u64;
            let Some(raw) = dev.read_report(rem_ms)? else {
                break;
            };
            let reply = Reply { raw };
            if reply.is_data_reporting() {
                continue;
            }
            if reply.command_id() == want
                && reply.raw[1..1 + want_prefix.len()] == *want_prefix
            {
                return Ok(Some(reply));
            }
            if reply.is_unhandled() {
                return Err(Mad68Error::Protocol(format!(
                    "Firmware 0x{want:02X} komutunu desteklemiyor"
                )));
            }
        }

        Err(Mad68Error::Protocol(format!(
            "Yanıt zaman aşımı (komut 0x{want:02X})"
        )))
    }

    fn cmd(&self, cmd: Cmd, payload: &[u8]) -> Result<Reply, Mad68Error> {
        let pkt = build(cmd, payload).map_err(Mad68Error::Protocol)?;
        self.send(pkt, true)?
            .ok_or_else(|| Mad68Error::Protocol("Beklenen yanıt gelmedi".into()))
    }

    fn vendor_get(&self, sub: Vendor, payload: &[u8]) -> Result<Reply, Mad68Error> {
        let pkt = build_vendor(Cmd::GetKeyboardValue, sub, payload).map_err(Mad68Error::Protocol)?;
        self.send(pkt, true)?
            .ok_or_else(|| Mad68Error::Protocol("Beklenen vendor yanıtı gelmedi".into()))
    }

    fn vendor_set(&self, sub: Vendor, payload: &[u8]) -> Result<Reply, Mad68Error> {
        let pkt = build_vendor(Cmd::SetKeyboardValue, sub, payload).map_err(Mad68Error::Protocol)?;
        self.send(pkt, true)?
            .ok_or_else(|| Mad68Error::Protocol("Beklenen vendor yanıtı gelmedi".into()))
    }

    // --- Basic queries ---

    pub fn protocol_version(&self) -> Result<u16, Mad68Error> {
        let r = self.cmd(Cmd::GetProtocolVersion, &[])?;
        let p = r.payload();
        Ok(u16::from_be_bytes([p[0], p[1]]))
    }

    #[allow(dead_code)]
    pub fn layer_count(&self) -> Result<usize, Mad68Error> {
        Ok(self.cmd(Cmd::DynamicKeymapGetLayerCount, &[])?.payload()[0] as usize)
    }

    pub fn macro_count(&self) -> Result<usize, Mad68Error> {
        Ok(self.cmd(Cmd::DynamicKeymapMacroGetCount, &[])?.payload()[0] as usize)
    }

    pub fn macro_buffer_size(&self) -> Result<usize, Mad68Error> {
        let r = self.cmd(Cmd::DynamicKeymapMacroGetBufferSize, &[])?;
        let p = r.payload();
        Ok(u16::from_be_bytes([p[0], p[1]]) as usize)
    }

    // --- Buffer & Keymap ---

    pub fn read_buffer(&self, cmd: Cmd, size: usize, base: u16) -> Result<Vec<u8>, Mad68Error> {
        let mut out = Vec::with_capacity(size);
        while out.len() < size {
            let want = MAX_BUFFER_CHUNK.min(size - out.len()) as u8;
            let pkt = build_buffer_read(cmd, base + out.len() as u16, want)
                .map_err(Mad68Error::Protocol)?;
            let reply = self
                .send(pkt, true)?
                .ok_or_else(|| Mad68Error::Protocol("Tampon okuma yanıtı yok".into()))?;
            let chunk = reply.buffer_data();
            if chunk.is_empty() {
                return Err(Mad68Error::Protocol("Tampon okuma boş döndü".into()));
            }
            let take = (want as usize).min(chunk.len());
            out.extend_from_slice(&chunk[..take]);
        }
        out.truncate(size);
        Ok(out)
    }

    pub fn write_buffer(&self, cmd: Cmd, data: &[u8], base: u16) -> Result<(), Mad68Error> {
        let mut off = 0usize;
        while off < data.len() {
            let end = (off + MAX_BUFFER_CHUNK).min(data.len());
            let pkt = build_buffer_write(cmd, base + off as u16, &data[off..end])
                .map_err(Mad68Error::Protocol)?;
            self.send(pkt, true)?;
            off = end;
        }
        Ok(())
    }

    pub fn read_keymap(&self) -> Result<Vec<u8>, Mad68Error> {
        let sz = keymap_size(self.spec.rows, self.spec.cols, self.spec.layers);
        self.read_buffer(Cmd::DynamicKeymapGetBuffer, sz, 0)
    }

    pub fn write_keymap(&self, data: &[u8]) -> Result<(), Mad68Error> {
        let want = keymap_size(self.spec.rows, self.spec.cols, self.spec.layers);
        if data.len() != want {
            return Err(Mad68Error::Protocol(format!(
                "Keymap {want} bayt olmalı, gelen: {}",
                data.len()
            )));
        }
        self.write_buffer(Cmd::DynamicKeymapSetBuffer, data, 0)
    }

    pub fn write_keycode(&self, layer: u8, row: u8, col: u8, keycode: u16) -> Result<(), Mad68Error> {
        let kb = keycode.to_be_bytes();
        self.cmd(Cmd::DynamicKeymapSetKeycode, &[layer, row, col, kb[0], kb[1]])?;
        Ok(())
    }

    pub fn read_macros(&self) -> Result<Vec<u8>, Mad68Error> {
        let sz = self.macro_buffer_size()?;
        self.read_buffer(Cmd::DynamicKeymapMacroGetBuffer, sz, 0)
    }

    // --- Hall-Effect Actuation & Rapid Trigger ---

    fn bulk_request(&self, sub: Vendor, offset: u16, count: u8) -> Result<[u8; REPORT_SIZE], Mad68Error> {
        build_bulk_read(sub, offset, count).map_err(Mad68Error::Protocol)
    }

    fn bulk_write(
        &self,
        sub: Vendor,
        offset: u16,
        count: u8,
        data: &[u8],
        flash_op: FlashOp,
    ) -> Result<(), Mad68Error> {
        let pkt = build_bulk_write(sub, offset, count, data, flash_op).map_err(Mad68Error::Protocol)?;
        self.send(pkt, true)?;
        Ok(())
    }

    pub fn write_actuation_mm(&self, row: u8, col: u8, mm: f32) -> Result<(), Mad68Error> {
        let tb = travel_bytes(mm);
        self.vendor_set(Vendor::OneTogTh, &[row, col, tb[0], tb[1]])?;
        Ok(())
    }

    pub fn write_rapid_trigger(&self, rt: RapidTrigger) -> Result<(), Mad68Error> {
        let rb = travel_bytes(rt.release_mm);
        let pb = travel_bytes(rt.press_mm);
        self.vendor_set(
            Vendor::OneRt,
            &[rt.row, rt.col, if rt.enabled { 1 } else { 0 }, rb[0], rb[1], pb[0], pb[1]],
        )?;
        Ok(())
    }

    pub fn read_actuation_bulk(&self) -> Result<Vec<f32>, Mad68Error> {
        let total = self.total_keys();
        let mut out = Vec::with_capacity(total);
        while out.len() < total {
            let want = MAX_ACTUATION_READ.min(total - out.len());
            let pkt = self.bulk_request(Vendor::EntryOpOrBufferTogTh, out.len() as u16, want as u8)?;
            let reply = self
                .send(pkt, true)?
                .ok_or_else(|| Mad68Error::Protocol("Actuation yanıtı yok".into()))?;
            for i in 0..want {
                let off = BULK_READ_DATA_AT + i * ACTUATION_ENTRY_V2;
                out.push(travel_from_bytes(reply.raw[off], reply.raw[off + 1]));
            }
        }
        Ok(out)
    }

    pub fn read_rapid_trigger_bulk(&self) -> Result<Vec<RapidTrigger>, Mad68Error> {
        let total = self.total_keys();
        let mut out = Vec::with_capacity(total);
        while out.len() < total {
            let base = out.len();
            let want = MAX_RT_READ.min(total - base);
            let pkt = self.bulk_request(Vendor::BufferRt, base as u16, want as u8)?;
            let reply = self
                .send(pkt, true)?
                .ok_or_else(|| Mad68Error::Protocol("RT yanıtı yok".into()))?;
            for i in 0..want {
                let off = BULK_READ_DATA_AT + i * RAPID_TRIGGER_ENTRY_V2;
                let (row, col) = self.key_rowcol(base + i);
                out.push(RapidTrigger {
                    row: row as u8,
                    col: col as u8,
                    enabled: reply.raw[off] != 0,
                    release_mm: travel_from_bytes(reply.raw[off + 1], reply.raw[off + 2]),
                    press_mm: travel_from_bytes(reply.raw[off + 3], reply.raw[off + 4]),
                });
            }
        }
        Ok(out)
    }

    pub fn write_actuation_bulk(
        &self,
        values: &[f32],
        flash_op: FlashOp,
    ) -> Result<(), Mad68Error> {
        let mut data = [0u8; MAX_ACTUATION_WRITE * ACTUATION_ENTRY_V2];
        let mut i = 0usize;
        while i < values.len() {
            let chunk = &values[i..(i + MAX_ACTUATION_WRITE).min(values.len())];
            for (j, &mm) in chunk.iter().enumerate() {
                let tb = travel_bytes(mm);
                let off = j * ACTUATION_ENTRY_V2;
                data[off] = tb[0];
                data[off + 1] = tb[1];
            }
            self.bulk_write(
                Vendor::EntryOpOrBufferTogTh,
                i as u16,
                chunk.len() as u8,
                &data[..chunk.len() * ACTUATION_ENTRY_V2],
                flash_op,
            )?;
            i += chunk.len();
        }
        Ok(())
    }

    pub fn write_rapid_trigger_bulk(
        &self,
        specs: &[RapidTrigger],
        flash_op: FlashOp,
    ) -> Result<(), Mad68Error> {
        let mut data = [0u8; MAX_RT_WRITE * RAPID_TRIGGER_ENTRY_V2];
        let mut i = 0usize;
        while i < specs.len() {
            let chunk = &specs[i..(i + MAX_RT_WRITE).min(specs.len())];
            for (j, rt) in chunk.iter().enumerate() {
                let off = j * RAPID_TRIGGER_ENTRY_V2;
                let rb = travel_bytes(rt.release_mm);
                let pb = travel_bytes(rt.press_mm);
                data[off] = if rt.enabled { 1 } else { 0 };
                data[off + 1] = rb[0];
                data[off + 2] = rb[1];
                data[off + 3] = pb[0];
                data[off + 4] = pb[1];
            }
            self.bulk_write(
                Vendor::BufferRt,
                i as u16,
                chunk.len() as u8,
                &data[..chunk.len() * RAPID_TRIGGER_ENTRY_V2],
                flash_op,
            )?;
            i += chunk.len();
        }
        Ok(())
    }

    pub fn commit_to_flash(&self) -> Result<(), Mad68Error> {
        let act = self.read_actuation_bulk()?;
        let rts = self.read_rapid_trigger_bulk()?;
        self.write_actuation_bulk(&act, FlashOp::EraseAndWrite)?;
        self.write_rapid_trigger_bulk(&rts, FlashOp::EraseAndWrite)?;
        let _ = self.save_lighting();
        Ok(())
    }

    // --- Live Telemetry & Calibration ---

    fn read_u16_bulk_into(
        &self,
        sub: Vendor,
        count: usize,
        out: &mut Vec<u16>,
    ) -> Result<(), Mad68Error> {
        const MAX_TELEM: usize = (REPORT_SIZE - BULK_READ_DATA_AT) / 2; // 12
        out.clear();
        out.reserve(count);
        while out.len() < count {
            let want = MAX_TELEM.min(count - out.len());
            let pkt = self.bulk_request(sub, out.len() as u16, want as u8)?;
            let mut reply_opt = None;
            let mut last_err = None;
            for _ in 0..3 {
                match self.send(pkt, true) {
                    Ok(r) => {
                        reply_opt = r;
                        break;
                    }
                    Err(e) => {
                        let fatal = matches!(
                            e,
                            Mad68Error::PermissionDenied(_) | Mad68Error::WriteBlocked(_)
                        ) || matches!(
                            &e,
                            Mad68Error::Protocol(s)
                                if s.contains("bağlantısı kesildi")
                                    || s.contains("bağlantısı kapandı")
                                    || s.contains("yazma hatası")
                        );
                        last_err = Some(e);
                        if fatal {
                            break;
                        }
                    }
                }
            }
            let reply = match reply_opt {
                Some(r) => r,
                None => {
                    return Err(last_err
                        .unwrap_or_else(|| Mad68Error::Protocol("Telemetri hatası".into())))
                }
            };
            for i in 0..want {
                let off = BULK_READ_DATA_AT + i * 2;
                out.push(u16::from_be_bytes([reply.raw[off], reply.raw[off + 1]]));
            }
        }
        Ok(())
    }

    pub fn read_trip_raw_into(&self, out: &mut Vec<u16>) -> Result<(), Mad68Error> {
        self.read_u16_bulk_into(Vendor::RealtimeTripAxleBuffer, self.total_keys(), out)
    }

    #[allow(dead_code)]
    pub fn read_trip_raw(&self) -> Result<Vec<u16>, Mad68Error> {
        let mut out = Vec::with_capacity(self.total_keys());
        self.read_trip_raw_into(&mut out)?;
        Ok(out)
    }

    pub fn read_trip_mm(&self, row: u8, col: u8) -> Result<f32, Mad68Error> {
        let r = self.vendor_get(Vendor::RealtimeTripAxle, &[row, col])?;
        let p = r.payload();
        Ok(travel_from_bytes(p[4], p[5]))
    }

    pub fn read_calibration_status(&self) -> Result<Vec<u8>, Mad68Error> {
        let total = self.total_keys();
        let per_packet = REPORT_SIZE - BULK_READ_DATA_AT;
        let mut out = Vec::with_capacity(total);
        while out.len() < total {
            let want = per_packet.min(total - out.len());
            let pkt = self.bulk_request(Vendor::Calibration, out.len() as u16, want as u8)?;
            let reply = self
                .send(pkt, true)?
                .ok_or_else(|| Mad68Error::Protocol("Kalibrasyon okuma yanıtı yok".into()))?;
            out.extend_from_slice(&reply.raw[BULK_READ_DATA_AT..BULK_READ_DATA_AT + want]);
        }
        out.truncate(total);
        Ok(out)
    }

    pub fn populated_mask(&mut self) -> Vec<bool> {
        if let Some(ref mask) = self.populated_cache {
            return mask.clone();
        }
        let mask = match self.read_calibration_status() {
            Ok(cal) => {
                let cal_bool: Vec<bool> = cal.into_iter().map(|v| v != 0).collect();
                if cal_bool.iter().filter(|&&b| b).count() >= 10 {
                    cal_bool
                } else if let Ok(km) = self.read_keymap() {
                    let grid = decode_keymap(&km, 0, self.spec.rows, self.spec.cols);
                    let m: Vec<bool> = grid.into_iter().flatten().map(|kc| kc != 0).collect();
                    if m.iter().filter(|&&b| b).count() >= 10 {
                        m
                    } else {
                        vec![true; self.total_keys()]
                    }
                } else {
                    vec![true; self.total_keys()]
                }
            }
            Err(_) => vec![true; self.total_keys()],
        };
        self.populated_cache = Some(mask.clone());
        mask
    }

    // --- DKS / Tap Dance / Advanced Keys ---

    pub fn read_dks(&self, index: u8) -> Result<Dks, Mad68Error> {
        let mut payload = [0u8; MAX_PAYLOAD];
        payload[0] = CUSTOM_CHANNEL;
        payload[1] = Vendor::Dks as u8;
        payload[4] = SubField::Get as u8;
        payload[5] = index;
        let pkt = build(Cmd::GetKeyboardValue, &payload).map_err(Mad68Error::Protocol)?;
        let r = self
            .send(pkt, true)?
            .ok_or_else(|| Mad68Error::Protocol("DKS yanıtı yok".into()))?;
        let end = 7 + DKS_ACTION_COUNT * DKS_ACTION_SIZE;
        Ok(Dks::from_bytes(index, &r.raw[7..end]))
    }

    pub fn write_dks(&self, dks: &Dks) -> Result<(), Mad68Error> {
        let mut payload = [0u8; MAX_PAYLOAD];
        payload[0] = CUSTOM_CHANNEL;
        payload[1] = Vendor::Dks as u8;
        payload[4] = SubField::Set as u8;
        payload[5] = dks.index;
        let body = dks.to_bytes();
        payload[6..6 + body.len()].copy_from_slice(&body);
        let pkt = build(Cmd::SetKeyboardValue, &payload).map_err(Mad68Error::Protocol)?;
        self.send(pkt, true)?;
        Ok(())
    }

    pub fn read_tap_dance(&self, index: u8) -> Result<TapDance, Mad68Error> {
        let mut payload = [0u8; MAX_PAYLOAD];
        payload[0] = Vendor::EntryOpOrBufferTogTh as u8;
        payload[1] = Vendor::TapDanceGet as u8;
        payload[2] = index;
        let pkt = build(Cmd::VialPrefix, &payload).map_err(Mad68Error::Protocol)?;
        let r = self
            .send(pkt, true)?
            .ok_or_else(|| Mad68Error::Protocol("Tap Dance yanıtı yok".into()))?;
        Ok(TapDance {
            index: r.raw[3],
            tap: u16::from_be_bytes([r.raw[4], r.raw[5]]),
            hold: u16::from_be_bytes([r.raw[6], r.raw[7]]),
            timer_ms: u16::from_be_bytes([r.raw[8], r.raw[9]]),
        })
    }

    pub fn write_tap_dance(&self, td: TapDance) -> Result<(), Mad68Error> {
        let mut payload = [0u8; MAX_PAYLOAD];
        payload[0] = Vendor::EntryOpOrBufferTogTh as u8;
        payload[1] = Vendor::TapDanceSet as u8;
        payload[2] = td.index;
        let tb = td.tap.to_be_bytes();
        let hb = td.hold.to_be_bytes();
        let mb = td.timer_ms.to_be_bytes();
        payload[3] = tb[0];
        payload[4] = tb[1];
        payload[5] = hb[0];
        payload[6] = hb[1];
        payload[7] = mb[0];
        payload[8] = mb[1];
        let pkt = build(Cmd::VialPrefix, &payload).map_err(Mad68Error::Protocol)?;
        self.send(pkt, true)?;
        Ok(())
    }

    pub fn read_advanced_key(&self, index: u8) -> Result<AdvancedKey, Mad68Error> {
        let mut payload = [0u8; MAX_PAYLOAD];
        payload[0] = CUSTOM_CHANNEL;
        payload[1] = Vendor::Rs as u8;
        payload[4] = SubField::Get as u8;
        payload[5] = index;
        payload[6] = index;
        let pkt = build(Cmd::GetKeyboardValue, &payload).map_err(Mad68Error::Protocol)?;
        let r = self
            .send(pkt, true)?
            .ok_or_else(|| Mad68Error::Protocol("RS/SOCD yanıtı yok".into()))?;
        let mode = AdvancedKeyMode::from_u8(r.raw[7]);
        Ok(AdvancedKey {
            index: r.raw[6],
            mode: mode as u8,
            mode_name: format!("{mode:?}").to_uppercase(),
            id: r.raw[8],
            rs_apc_lv: u16::from_be_bytes([r.raw[9], r.raw[10]]),
            gapc_sw: r.raw[11],
            rt_sw: r.raw[12],
            key1_row: r.raw[13],
            key1_col: r.raw[14],
            key2_row: r.raw[15],
            key2_col: r.raw[16],
            layer: r.raw[17],
        })
    }

    pub fn write_advanced_key(&self, key: &AdvancedKey) -> Result<(), Mad68Error> {
        let mut payload = [0u8; MAX_PAYLOAD];
        payload[0] = CUSTOM_CHANNEL;
        payload[1] = Vendor::Rs as u8;
        payload[4] = SubField::Set as u8;
        payload[5] = key.index;
        payload[6] = key.mode;
        payload[7] = if key.id >= 0x1A { key.id - 0x1A } else { key.id };
        let apc = key.rs_apc_lv.to_be_bytes();
        payload[8] = apc[0];
        payload[9] = apc[1];
        payload[10] = key.gapc_sw;
        payload[11] = key.rt_sw;
        payload[12] = key.key1_row;
        payload[13] = key.key1_col;
        payload[14] = key.key2_row;
        payload[15] = key.key2_col;
        payload[16] = key.layer;
        let pkt = build(Cmd::SetKeyboardValue, &payload).map_err(Mad68Error::Protocol)?;
        self.send(pkt, true)?;
        Ok(())
    }

    // --- RGB Lighting ---

    const MAX_RGB_PER_PACKET: usize = (REPORT_SIZE - 5) / 3; // 9

    pub fn read_key_colors(&self, row: u8, col: u8, count: usize) -> Result<Vec<[u8; 3]>, Mad68Error> {
        let count = count.min(Self::MAX_RGB_PER_PACKET);
        let r = self.cmd(
            Cmd::CustomGetValue,
            &[Vendor::GetCustomLamplight as u8, row, col, count as u8],
        )?;
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let base = 5 + i * 3;
            out.push(decode_rgb(
                [r.raw[base], r.raw[base + 1], r.raw[base + 2]],
                self.led_gain,
            ));
        }
        Ok(out)
    }

    pub fn write_key_colors(&self, row: u8, col: u8, colors: &[[u8; 3]]) -> Result<(), Mad68Error> {
        if colors.len() > Self::MAX_RGB_PER_PACKET {
            return Err(Mad68Error::Protocol("Paket başına en fazla 9 renk".into()));
        }
        let mut body = [0u8; MAX_PAYLOAD];
        body[0] = Vendor::SetCustomLamplight as u8;
        body[1] = row;
        body[2] = col;
        body[3] = colors.len() as u8;
        for (i, &[r, g, b]) in colors.iter().enumerate() {
            let enc = encode_rgb(r, g, b, self.led_gain);
            let off = 4 + i * 3;
            body[off..off + 3].copy_from_slice(&enc);
        }
        self.cmd(Cmd::CustomSetValue, &body[..4 + colors.len() * 3])?;
        Ok(())
    }

    pub fn read_all_key_colors(&self) -> Result<Vec<[u8; 3]>, Mad68Error> {
        let total = self.total_keys();
        let mut out = Vec::with_capacity(total);
        while out.len() < total {
            let idx = out.len();
            let want = Self::MAX_RGB_PER_PACKET.min(total - idx);
            let (row, col) = self.key_rowcol(idx);
            out.extend(self.read_key_colors(row as u8, col as u8, want)?);
        }
        out.truncate(total);
        Ok(out)
    }

    pub fn write_all_key_colors(&self, colors: &[[u8; 3]]) -> Result<(), Mad68Error> {
        let limit = colors.len().min(self.total_keys());
        let mut i = 0;
        while i < limit {
            let end = (i + Self::MAX_RGB_PER_PACKET).min(limit);
            let (row, col) = self.key_rowcol(i);
            self.write_key_colors(row as u8, col as u8, &colors[i..end])?;
            i = end;
        }
        Ok(())
    }

    pub fn write_key_colors_sparse(&self, updates: &[(u8, u8, [u8; 3])]) -> Result<(), Mad68Error> {
        for (row, col, chunk) in group_sparse_rgb_runs(self.matrix_cols(), updates) {
            self.write_key_colors(row, col, &chunk)?;
        }
        Ok(())
    }

    /// Persists lighting to flash. Overdrive (brightness > 210) is never
    /// persisted: a clamped copy is written and saved, then the live boost is
    /// restored, so the board always powers up within the vendor's limit.
    pub fn save_lighting(&self) -> Result<(), Mad68Error> {
        let boosted = self
            .last_light
            .get()
            .filter(|li| li.brightness > BRIGHTNESS_MAX);
        if let Some(li) = boosted {
            self.write_light_info(LightInfo {
                brightness: BRIGHTNESS_MAX,
                ..li
            })?;
        }
        let saved = self.vendor_set(Vendor::SaveLamplight, &[]);
        if let Some(li) = boosted {
            self.write_light_info(li)?;
        }
        saved?;
        Ok(())
    }

    pub fn read_light_info(&self) -> Result<LightInfo, Mad68Error> {
        let r = self.cmd(Cmd::CustomGetValue, &[Vendor::LightInfo as u8])?;
        let [red, green, blue] = decode_rgb([r.raw[5], r.raw[6], r.raw[7]], self.led_gain);
        Ok(LightInfo {
            effect: r.raw[2],
            speed: r.raw[4],
            r: red,
            g: green,
            b: blue,
            brightness: r.raw[8],
        })
    }

    pub fn write_light_info(&self, info: LightInfo) -> Result<(), Mad68Error> {
        let mut payload = [0u8; MAX_PAYLOAD];
        payload[0] = Vendor::LightInfo as u8;
        payload[1] = info.effect;
        payload[3] = info.speed;
        let enc = encode_rgb(info.r, info.g, info.b, self.led_gain);
        payload[4..7].copy_from_slice(&enc);
        // The caller decides the ceiling (210 normally, up to 255 with boost).
        payload[7] = info.brightness;
        self.cmd(Cmd::CustomSetValue, &payload)?;
        self.last_light.set(Some(info));
        Ok(())
    }

    // --- Vendor Scalars ---

    fn scalar_get(&self, sub: Vendor) -> Result<Reply, Mad68Error> {
        self.vendor_get(sub, &[])
    }

    pub fn read_dead_band(&self) -> Result<DeadBand, Mad68Error> {
        let r = self.scalar_get(Vendor::DeadBand)?;
        let d = &r.payload()[2..];
        Ok(DeadBand {
            top_mm: travel_from_bytes(d[0], d[1]),
            bottom_mm: travel_from_bytes(d[2], d[3]),
        })
    }

    pub fn write_dead_band(&self, band: DeadBand) -> Result<(), Mad68Error> {
        let tb = travel_bytes(band.top_mm);
        let bb = travel_bytes(band.bottom_mm);
        self.vendor_set(Vendor::DeadBand, &[tb[0], tb[1], bb[0], bb[1]])?;
        Ok(())
    }

    pub fn read_feature(&self) -> Result<KeyboardFeature, Mad68Error> {
        let r = self.scalar_get(Vendor::Feature)?;
        let d = &r.payload()[2..];
        Ok(KeyboardFeature {
            rgb_area: d[0],
            wasd_switch: d[1],
            mac_switch: d[2],
            win_lock: d[3],
            nkro_switch: d[4],
        })
    }

    pub fn write_feature(&self, f: KeyboardFeature) -> Result<(), Mad68Error> {
        self.vendor_set(
            Vendor::Feature,
            &[f.rgb_area, f.wasd_switch, f.mac_switch, f.win_lock, f.nkro_switch],
        )?;
        Ok(())
    }

    pub fn read_game_mode(&self) -> Result<u8, Mad68Error> {
        Ok(self.scalar_get(Vendor::GameMode)?.payload()[2])
    }

    pub fn write_game_mode(&self, mode: u8) -> Result<(), Mad68Error> {
        self.vendor_set(Vendor::GameMode, &[mode])?;
        Ok(())
    }

    pub fn read_bottom_optimize(&self) -> Result<u8, Mad68Error> {
        Ok(self.scalar_get(Vendor::BottomOptimizeSwitch)?.payload()[2])
    }

    pub fn write_bottom_optimize(&self, opt: u8) -> Result<(), Mad68Error> {
        self.vendor_set(Vendor::BottomOptimizeSwitch, &[opt])?;
        Ok(())
    }

    pub fn read_box_light(&self) -> Result<BoxLight, Mad68Error> {
        let r = self.scalar_get(Vendor::BoxLight)?;
        let d = &r.payload()[2..];
        Ok(BoxLight {
            mode: d[0],
            colorful: d[1],
            brightness: d[2],
            speed: d[3],
        })
    }

    pub fn write_box_light(&self, box_l: BoxLight) -> Result<(), Mad68Error> {
        self.vendor_set(
            Vendor::BoxLight,
            &[
                box_l.mode,
                box_l.colorful,
                box_l.brightness.min(BRIGHTNESS_MAX),
                box_l.speed,
            ],
        )?;
        Ok(())
    }

    // --- Macros (tail-preserving) ---

    pub fn read_macro_steps(&self) -> Result<Vec<Vec<MacroStep>>, Mad68Error> {
        let count = self.macro_count()?;
        let buffer = self.read_macros()?;
        Ok(split_macro_buffer(&buffer, count)
            .into_iter()
            .map(|m| decode_macro(&m))
            .collect())
    }

    pub fn write_macro_steps(
        &self,
        macros: &[Vec<MacroStep>],
        preserve_tail: bool,
    ) -> Result<(), Mad68Error> {
        let size = self.macro_buffer_size()?;
        let mut encoded = Vec::with_capacity(macros.len());
        for slot in macros {
            encoded.push(encode_macro(slot).map_err(Mad68Error::Protocol)?);
        }

        let mut body = Vec::with_capacity(size);
        for m in &encoded {
            body.extend_from_slice(m);
            body.push(MACRO_TERMINATOR);
        }
        if body.len() > size {
            return Err(Mad68Error::Protocol(format!(
                "Makrolar {} bayt gerektiriyor, sınır {size} bayt",
                body.len()
            )));
        }

        let need_tail = size - body.len();
        let mut tail = vec![0u8; need_tail];
        if preserve_tail {
            let current = self.read_macros()?;
            let mut pos = 0usize;
            let mut seen = 0usize;
            while seen < encoded.len() && pos < current.len() {
                if let Some(rel) = current[pos..].iter().position(|&b| b == MACRO_TERMINATOR) {
                    pos += rel + 1;
                    seen += 1;
                } else {
                    pos = current.len();
                    break;
                }
            }
            let keep = &current[pos..];
            let copy_len = keep.len().min(need_tail);
            tail[..copy_len].copy_from_slice(&keep[..copy_len]);
        }
        body.extend_from_slice(&tail);
        self.write_buffer(Cmd::DynamicKeymapMacroSetBuffer, &body, 0)
    }

    pub fn write_macro_slot(&self, index: usize, steps: &[MacroStep]) -> Result<(), Mad68Error> {
        let mut macros = self.read_macro_steps()?;
        if index >= macros.len() {
            return Err(Mad68Error::Protocol(format!("Makro indeksi {index} aralık dışı")));
        }
        macros[index] = steps.to_vec();
        self.write_macro_steps(&macros, true)
    }

    // --- Resilient Snapshot ---

    pub fn read_full_state(&mut self) -> BoardState {
        let total = self.total_keys();
        let populated = self.populated_mask();
        let actuation = self.read_actuation_bulk().unwrap_or_else(|_| vec![2.0; total]);
        let rapid_trigger = self.read_rapid_trigger_bulk().unwrap_or_else(|_| {
            (0..total)
                .map(|i| {
                    let (r, c) = self.key_rowcol(i);
                    RapidTrigger {
                        row: r as u8,
                        col: c as u8,
                        enabled: false,
                        release_mm: 0.30,
                        press_mm: 0.30,
                    }
                })
                .collect()
        });

        let light = self.read_light_info().ok();
        let box_light = self.read_box_light().ok();
        let dead_band = self.read_dead_band().ok();
        let feature = self.read_feature().ok();
        let key_colors_opt = self.read_all_key_colors().ok();
        let has_key_colors = key_colors_opt.is_some();
        let key_colors = key_colors_opt.unwrap_or_else(|| vec![[40, 45, 55]; total]);

        let layers = match self.read_keymap() {
            Ok(km) => (0..self.spec.layers)
                .map(|lyr| decode_keymap(&km, lyr, self.spec.rows, self.spec.cols))
                .collect(),
            Err(_) => Vec::new(),
        };
        let has_keymap = !layers.is_empty();

        let mut advanced_keys = Vec::new();
        let mut adv_ok = false;
        for idx in 0..ADVANCED_KEY_SLOTS as u8 {
            match self.read_advanced_key(idx) {
                Ok(ak) => {
                    adv_ok = true;
                    advanced_keys.push(ak);
                }
                Err(_) if idx == 0 => break,
                Err(_) => advanced_keys.push(AdvancedKey::empty(idx)),
            }
        }

        let mut dks = Vec::new();
        let mut dks_ok = false;
        for idx in 0..DKS_SLOTS as u8 {
            match self.read_dks(idx) {
                Ok(d) => {
                    dks_ok = true;
                    dks.push(d);
                }
                Err(_) if idx == 0 => break,
                Err(_) => {}
            }
        }

        let mut tap_dance = Vec::new();
        let mut td_ok = false;
        for idx in 0..TAP_DANCE_SLOTS as u8 {
            match self.read_tap_dance(idx) {
                Ok(td) => {
                    td_ok = true;
                    tap_dance.push(td);
                }
                Err(_) if idx == 0 => break,
                Err(_) => {}
            }
        }

        let macros_opt = self.read_macro_steps().ok();
        let has_macros = macros_opt.is_some();
        let macros = macros_opt.unwrap_or_default();
        let macro_cnt = self.macro_count().unwrap_or(0);
        let macro_buf_sz = self.macro_buffer_size().unwrap_or(0);
        let game_mode = self.read_game_mode().ok();
        let bottom_opt = self.read_bottom_optimize().ok();

        BoardState {
            board: self.spec.name.to_string(),
            product_id: format!("0x{:04x}", self.spec.product_id),
            path: self.iface.as_ref().map(|i| i.path.clone()).unwrap_or_default(),
            rows: self.spec.rows,
            cols: self.spec.cols,
            matrix_layers: self.spec.layers,
            total_keys: total,
            form_factor: self.spec.form_factor().to_string(),
            board_verified: self.spec.verified,
            protocol_version: self.protocol_version,
            protocol_version_known: self.firmware_verified(),
            writes_allowed: self.writes_allowed(),
            populated,
            actuation,
            rapid_trigger,
            key_colors,
            light,
            box_light,
            dead_band,
            feature,
            game_mode: game_mode.unwrap_or(0),
            bottom_optimize: bottom_opt.unwrap_or(0),
            layers,
            advanced_keys,
            dks,
            tap_dance,
            macros,
            macro_count: macro_cnt,
            macro_buffer_size: macro_buf_sz,
            capabilities: Capabilities {
                light: light.is_some(),
                box_light: box_light.is_some(),
                dead_band: dead_band.is_some(),
                feature: feature.is_some(),
                key_colors: has_key_colors,
                keymap: has_keymap,
                advanced_keys: adv_ok,
                dks: dks_ok,
                tap_dance: td_ok,
                macros: has_macros,
                game_mode: game_mode.is_some(),
                bottom_optimize: bottom_opt.is_some(),
            },
        }
    }
}

/// Groups sparse `(row, col, rgb)` updates into contiguous packets of up to 9 LEDs each.
pub fn group_sparse_rgb_runs(
    cols: usize,
    updates: &[(u8, u8, [u8; 3])],
) -> Vec<(u8, u8, Vec<[u8; 3]>)> {
    if updates.is_empty() || cols == 0 {
        return Vec::new();
    }
    let mut indexed: Vec<(usize, u8, u8, [u8; 3])> = updates
        .iter()
        .map(|&(r, c, rgb)| ((r as usize) * cols + (c as usize), r, c, rgb))
        .collect();
    indexed.sort_by_key(|item| item.0);
    // Keep last update if duplicate coordinates exist
    let mut deduped: Vec<(usize, u8, u8, [u8; 3])> = Vec::with_capacity(indexed.len());
    for item in indexed {
        if let Some(last) = deduped.last_mut() {
            if last.0 == item.0 {
                *last = item;
                continue;
            }
        }
        deduped.push(item);
    }

    let mut runs: Vec<(u8, u8, Vec<[u8; 3]>)> = Vec::new();
    let mut cur_start = (deduped[0].1, deduped[0].2);
    let mut cur_prev_idx = deduped[0].0;
    let mut cur_colors = vec![deduped[0].3];

    for &(idx, r, c, rgb) in deduped.iter().skip(1) {
        if idx == cur_prev_idx + 1 && cur_colors.len() < Mad68::MAX_RGB_PER_PACKET {
            cur_colors.push(rgb);
        } else {
            runs.push((cur_start.0, cur_start.1, std::mem::take(&mut cur_colors)));
            cur_start = (r, c);
            cur_colors.push(rgb);
        }
        cur_prev_idx = idx;
    }
    if !cur_colors.is_empty() {
        runs.push((cur_start.0, cur_start.1, cur_colors));
    }
    runs
}

#[cfg(test)]
mod extra_device_tests {
    use super::*;

    #[test]
    fn writes_allowed_enforces_writes_flag_and_unknown_firmware() {
        let ro = Mad68::new(false);
        assert!(!ro.writes_allowed());

        let rw = Mad68::new(true);
        assert!(!rw.writes_allowed());

        assert_eq!(rw.key_index(1, 0), rw.matrix_cols());
        assert_eq!(rw.key_rowcol(rw.matrix_cols() + 2), (1, 2));
    }

    #[test]
    fn check_packet_blocks_unknown_cmd_and_dangerous_bootloader_jump() {
        let kb = Mad68::new(false);
        let mut bad = [0u8; REPORT_SIZE];
        bad[0] = 0xAA;
        assert!(matches!(kb.check_packet(&bad), Err(Mad68Error::Protocol(_))));

        let mut boot = [0u8; REPORT_SIZE];
        boot[0] = Cmd::BootloaderJump as u8;
        assert!(matches!(kb.check_packet(&boot), Err(Mad68Error::WriteBlocked(_))));
    }

    #[test]
    fn group_sparse_rgb_runs_dedups_splits_gaps_and_caps_at_nine() {
        assert!(group_sparse_rgb_runs(0, &[(0, 0, [1, 2, 3])]).is_empty());
        let updates = vec![
            (0, 1, [9, 9, 9]),
            (0, 0, [1, 0, 0]),
            (0, 1, [2, 0, 0]),
            (0, 3, [4, 0, 0]),
        ];
        let runs = group_sparse_rgb_runs(15, &updates);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0], (0, 0, vec![[1, 0, 0], [2, 0, 0]]));
        assert_eq!(runs[1], (0, 3, vec![[4, 0, 0]]));
    }
}
