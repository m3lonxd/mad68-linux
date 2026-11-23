//! Windows / macOS backend built on `hidapi` (pure user-space HID).
//!
//! The MAD68 configuration channel is the QMK raw-HID collection (usage page
//! 0xFF60, usage 0x61). Both Windows and macOS expose it as its own HID
//! collection that any user process may open, so no driver, service or code
//! signing is required. Behaviour mirrors the Linux hidraw backend:
//! writes carry a leading report-ID byte (0x00), reads return the bare report.

use std::ffi::CString;
use std::sync::{Mutex, MutexGuard, OnceLock};

use ::hidapi::{HidApi, HidDevice};

use super::{HidrawError, HidrawInterface, PERMISSION_HINT};
use crate::protocol::REPORT_SIZE;

/// `hidapi` allows only one live `HidApi` context per process, so it is shared.
static API: OnceLock<Mutex<Option<HidApi>>> = OnceLock::new();

fn with_api<T>(f: impl FnOnce(&mut HidApi) -> Result<T, HidrawError>) -> Result<T, HidrawError> {
    let cell = API.get_or_init(|| Mutex::new(None));
    let mut guard: MutexGuard<'_, Option<HidApi>> = cell.lock().unwrap_or_else(|p| p.into_inner());
    if guard.is_none() {
        let api = HidApi::new()
            .map_err(|e| HidrawError::Io(format!("HID alt sistemi başlatılamadı: {e}")))?;
        *guard = Some(api);
    }
    match guard.as_mut() {
        Some(api) => f(api),
        None => Err(HidrawError::Io("HID alt sistemi kullanılamıyor".into())),
    }
}

pub fn enumerate_hidraw(vendor_filter: Option<u16>) -> Vec<HidrawInterface> {
    let listed = with_api(|api| {
        // Restricting enumeration to the vendor keeps this cheap on Windows,
        // where it is called periodically by the UI.
        api.reset_devices()
            .map_err(|e| HidrawError::Io(format!("HID listesi sıfırlanamadı: {e}")))?;
        match vendor_filter {
            Some(vid) => api.add_devices(vid, 0),
            None => api.add_devices(0, 0),
        }
        .map_err(|e| HidrawError::Io(format!("HID aygıtları listelenemedi: {e}")))?;

        let mut out: Vec<HidrawInterface> = api
            .device_list()
            .filter(|d| vendor_filter.map_or(true, |want| d.vendor_id() == want))
            .map(|d| {
                let name = d
                    .product_string()
                    .filter(|s| !s.trim().is_empty())
                    .or(d.manufacturer_string())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                HidrawInterface {
                    path: d.path().to_string_lossy().into_owned(),
                    vendor_id: d.vendor_id(),
                    product_id: d.product_id(),
                    name,
                    interface_number: d.interface_number(),
                    usage_page: Some(d.usage_page()),
                    usage: Some(d.usage()),
                    // The QMK raw-HID collection never declares report IDs.
                    has_report_id: false,
                    // Access can only be known by opening; failures surface in `open`.
                    accessible: true,
                }
            })
            .collect();
        out.sort_by(|a, b| {
            a.product_id
                .cmp(&b.product_id)
                .then_with(|| a.interface_number.cmp(&b.interface_number))
                .then_with(|| a.path.cmp(&b.path))
        });
        out.dedup_by(|a, b| {
            a.path == b.path && a.usage_page == b.usage_page && a.usage == b.usage
        });
        Ok(out)
    });
    listed.unwrap_or_default()
}

pub struct HidrawDevice {
    dev: HidDevice,
    has_report_id: bool,
    pub path: String,
}

fn is_permission_error(msg: &str) -> bool {
    let m = msg.to_ascii_lowercase();
    m.contains("not permitted")
        || m.contains("denied")
        || m.contains("0xe00002e2")
        || m.contains("privilege")
}

impl HidrawDevice {
    pub fn open(path: &str, has_report_id: bool) -> Result<Self, HidrawError> {
        let c_path = CString::new(path).map_err(|e| HidrawError::Io(e.to_string()))?;
        let dev = with_api(|api| {
            api.open_path(&c_path).map_err(|e| {
                let msg = e.to_string();
                if is_permission_error(&msg) {
                    HidrawError::PermissionDenied(format!(
                        "{path} açılamadı (izin reddedildi: {PERMISSION_HINT})."
                    ))
                } else {
                    HidrawError::Io(format!("{path} açılamadı: {msg}"))
                }
            })
        })?;
        let mut out = Self {
            dev,
            has_report_id,
            path: path.to_string(),
        };
        out.drain();
        Ok(out)
    }

    pub fn drain(&mut self) {
        let mut buf = [0u8; 64];
        for _ in 0..16 {
            match self.dev.read_timeout(&mut buf, 0) {
                Ok(n) if n > 0 => continue,
                _ => break,
            }
        }
    }

    pub fn write_report(&self, packet: &[u8; REPORT_SIZE]) -> Result<(), HidrawError> {
        let mut wire = [0u8; REPORT_SIZE + 1];
        let slice: &[u8] = if self.has_report_id {
            wire[..REPORT_SIZE].copy_from_slice(packet);
            &wire[..REPORT_SIZE]
        } else {
            wire[0] = 0x00;
            wire[1..].copy_from_slice(packet);
            &wire[..]
        };
        match self.dev.write(slice) {
            Ok(0) => Err(HidrawError::Io(format!("HID yazma 0 bayt döndü ({})", self.path))),
            Ok(_) => Ok(()),
            Err(e) => Err(HidrawError::Io(format!("HID yazma hatası ({}): {e}", self.path))),
        }
    }

    pub fn read_report(&self, timeout_ms: u64) -> Result<Option<[u8; REPORT_SIZE]>, HidrawError> {
        let mut buf = [0u8; 64];
        let timeout = timeout_ms.min(i32::MAX as u64) as i32;
        let n = self
            .dev
            .read_timeout(&mut buf, timeout)
            .map_err(|e| HidrawError::Io(format!("HID okuma hatası ({}): {e}", self.path)))?;
        if n == 0 {
            return Ok(None);
        }
        let mut out = [0u8; REPORT_SIZE];
        if !self.has_report_id && n == REPORT_SIZE + 1 && buf[0] == 0 {
            out.copy_from_slice(&buf[1..1 + REPORT_SIZE]);
        } else {
            let take = n.min(REPORT_SIZE);
            out[..take].copy_from_slice(&buf[..take]);
        }
        Ok(Some(out))
    }
}

#[cfg(test)]
mod tests {
    use super::is_permission_error;

    #[test]
    fn permission_error_detection() {
        assert!(is_permission_error("IOHIDDeviceOpen failed: (0xE00002E2) not permitted"));
        assert!(is_permission_error("Access is denied."));
        assert!(!is_permission_error("device disconnected"));
    }
}
