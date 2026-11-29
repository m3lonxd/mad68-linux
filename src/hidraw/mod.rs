//! Cross-platform HID layer for the MAD68 HE configuration interface.
//!
//! * Linux: `/dev/hidraw` + sysfs (no extra dependencies, udev rule for access).
//! * Windows / macOS: `hidapi` (user-space HID, no kernel driver or signing needed).
//!
//! Both backends expose the same API: [`enumerate_hidraw`], [`HidrawDevice`].

use crate::devices;
use crate::protocol::{USAGE, USAGE_PAGE, VENDOR_ID};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{enumerate_hidraw, HidrawDevice};

#[cfg(not(target_os = "linux"))]
mod hidapi;
#[cfg(not(target_os = "linux"))]
pub use self::hidapi::{enumerate_hidraw, HidrawDevice};

/// Platform-specific hint shown when the device exists but cannot be opened.
#[cfg(target_os = "linux")]
pub const PERMISSION_HINT: &str = "udev kuralı gerekli";
#[cfg(target_os = "macos")]
pub const PERMISSION_HINT: &str = "Sistem Ayarları > Gizlilik ve Güvenlik > Giriş İzleme izni gerekli";
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub const PERMISSION_HINT: &str = "aygıt başka bir uygulama tarafından kilitlenmiş olabilir";

#[derive(Debug, Clone)]
pub struct HidrawInterface {
    pub path: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub name: String,
    pub interface_number: i32,
    pub usage_page: Option<u16>,
    pub usage: Option<u16>,
    pub has_report_id: bool,
    pub accessible: bool,
}

#[derive(Debug, Clone)]
pub enum HidrawError {
    PermissionDenied(String),
    NotFound(String),
    Io(String),
}

impl std::fmt::Display for HidrawError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PermissionDenied(s) | Self::NotFound(s) | Self::Io(s) => f.write_str(s),
        }
    }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))] // used by Linux backend + tests
pub fn parse_top_level_usage(report_descriptor: &[u8]) -> (Option<u16>, Option<u16>, bool) {
    let mut i = 0usize;
    let n = report_descriptor.len();
    let mut usage_page: Option<u16> = None;
    let mut first_local_usage: Option<u16> = None;
    let mut top_usage_page: Option<u16> = None;
    let mut top_usage: Option<u16> = None;
    let mut has_report_id = false;
    let mut depth: usize = 0;

    while i < n {
        let prefix = report_descriptor[i];
        if prefix == 0xFE {
            if i + 2 >= n {
                break;
            }
            let data_size = report_descriptor[i + 1] as usize;
            let next = i.saturating_add(3).saturating_add(data_size);
            if next > n {
                break;
            }
            i = next;
            continue;
        }
        let size_code = prefix & 0x03;
        let data_size = if size_code == 3 { 4 } else { size_code as usize };
        let item_type = (prefix >> 2) & 0x03;
        let item_tag = (prefix >> 4) & 0x0F;

        if i + 1 + data_size > n {
            break;
        }
        let mut buf = [0u8; 4];
        buf[..data_size].copy_from_slice(&report_descriptor[i + 1..i + 1 + data_size]);
        let val = u32::from_le_bytes(buf);
        i += 1 + data_size;

        match item_type {
            1 => {
                // Global
                if item_tag == 0 {
                    usage_page = Some(val as u16);
                } else if item_tag == 8 {
                    has_report_id = true;
                }
            }
            2 => {
                // Local
                if item_tag == 0 && first_local_usage.is_none() {
                    first_local_usage = Some(val as u16);
                }
            }
            0 => {
                // Main
                if item_tag == 0xA {
                    if depth == 0 && val == 0x01 && top_usage_page.is_none() {
                        top_usage_page = usage_page;
                        top_usage = first_local_usage;
                    }
                    depth += 1;
                    first_local_usage = None;
                } else if item_tag == 0xC {
                    depth = depth.saturating_sub(1);
                    first_local_usage = None;
                } else {
                    first_local_usage = None;
                }
            }
            _ => {}
        }
    }

    (top_usage_page, top_usage, has_report_id)
}


pub fn find_config_interface(
    product_id: Option<u16>,
    require_accessible: bool,
) -> Result<HidrawInterface, HidrawError> {
    let all_vendor = enumerate_hidraw(Some(VENDOR_ID));
    if all_vendor.iter().any(|d| devices::is_bootloader_pid(d.product_id)) {
        return Err(HidrawError::NotFound(
            "Klavye BOOTLOADER modunda — normal moda dönmek için USB kablosunu çıkarıp takın."
                .into(),
        ));
    }

    let candidate = all_vendor.into_iter().find(|d| {
        d.usage_page == Some(USAGE_PAGE)
            && d.usage == Some(USAGE)
            && product_id.map_or_else(
                || devices::lookup(d.product_id).is_some(),
                |pid| d.product_id == pid,
            )
    });

    let Some(iface) = candidate else {
        return Err(HidrawError::NotFound(format!(
            "0x{VENDOR_ID:04X} için 0x{USAGE_PAGE:04X}/0x{USAGE:02X} arayüzü bulunamadı. Klavye bağlı mı?"
        )));
    };

    if require_accessible && !iface.accessible {
        return Err(HidrawError::PermissionDenied(format!(
            "{} ({}) bulundu ancak okuma/yazma izni yok ({PERMISSION_HINT}).",
            iface.path,
            devices::describe(iface.product_id).name
        )));
    }

    Ok(iface)
}

#[cfg(test)]
mod extra_hidraw_tests {
    use super::*;

    #[test]
    fn parse_top_level_usage_handles_empty_via_and_report_id() {
        assert_eq!(parse_top_level_usage(&[]), (None, None, false));
        let via = [0x06, 0x60, 0xFF, 0x09, 0x61, 0xA1, 0x01, 0xC0];
        assert_eq!(parse_top_level_usage(&via), (Some(0xFF60), Some(0x61), false));
        let with_rid = [0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0x85, 0x02, 0xC0];
        assert_eq!(parse_top_level_usage(&with_rid), (Some(0x0001), Some(0x06), true));
    }

    #[test]
    fn hidraw_error_display_prints_message() {
        let e = HidrawError::NotFound("no board".into());
        assert_eq!(e.to_string(), "no board");
    }
}
