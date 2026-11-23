//! Pure-Linux /dev/hidraw discovery, HID report descriptor parser, and libc I/O.

use std::ffi::CString;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::devices;
use crate::protocol::{REPORT_SIZE, USAGE, USAGE_PAGE, VENDOR_ID};

const SYS_HIDRAW: &str = "/sys/class/hidraw";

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

fn parse_interface_number(phys: &str) -> i32 {
    if let Some((_, tail)) = phys.rsplit_once("/input") {
        let end = tail.bytes().take_while(|b| b.is_ascii_digit()).count();
        if let Ok(num) = tail[..end].parse::<i32>() {
            return num;
        }
    }
    -1
}

fn check_rw_access(path: &str) -> bool {
    let Ok(c_path) = CString::new(path) else {
        return false;
    };
    unsafe { libc::access(c_path.as_ptr(), libc::R_OK | libc::W_OK) == 0 }
}

pub fn enumerate_hidraw(vendor_filter: Option<u16>) -> Vec<HidrawInterface> {
    let sys_root = Path::new(SYS_HIDRAW);
    let Ok(entries) = fs::read_dir(sys_root) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for entry in entries.flatten() {
        let sysfs_name = entry.file_name().to_string_lossy().into_owned();
        let uevent_path = entry.path().join("device").join("uevent");
        let Ok(uevent_txt) = fs::read_to_string(&uevent_path) else {
            continue;
        };

        let mut hid_id = "";
        let mut hid_name = String::new();
        let mut hid_phys = String::new();
        for line in uevent_txt.lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k.trim() {
                    "HID_ID" => hid_id = v.trim(),
                    "HID_NAME" => hid_name = v.trim().to_string(),
                    "HID_PHYS" => hid_phys = v.trim().to_string(),
                    _ => {}
                }
            }
        }

        let mut parts = hid_id.split(':');
        let (Some(_bus), Some(vid_s), Some(pid_s), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let (Ok(vid), Ok(pid)) = (
            u32::from_str_radix(vid_s, 16),
            u32::from_str_radix(pid_s, 16),
        ) else {
            continue;
        };
        let vid = vid as u16;
        let pid = pid as u16;
        if vendor_filter.is_some_and(|want| vid != want) {
            continue;
        }

        let desc_path = entry.path().join("device").join("report_descriptor");
        let (upage, usage, has_rid) = fs::read(&desc_path)
            .map(|b| parse_top_level_usage(&b))
            .unwrap_or((None, None, false));

        let dev_path = format!("/dev/{sysfs_name}");
        let accessible = check_rw_access(&dev_path);
        out.push(HidrawInterface {
            path: dev_path,
            vendor_id: vid,
            product_id: pid,
            name: hid_name,
            interface_number: parse_interface_number(&hid_phys),
            usage_page: upage,
            usage,
            has_report_id: has_rid,
            accessible,
        });
    }

    out.sort_by(|a, b| {
        a.product_id
            .cmp(&b.product_id)
            .then_with(|| a.interface_number.cmp(&b.interface_number))
            .then_with(|| a.path.cmp(&b.path))
    });
    out
}

pub fn find_config_interface(
    product_id: Option<u16>,
    require_accessible: bool,
) -> Result<HidrawInterface, HidrawError> {
    select_config_interface(enumerate_hidraw(Some(VENDOR_ID)), product_id, require_accessible)
}

/// Picks the VIA raw-HID interface (0xFF60/0x61) from the enumerated vendor nodes.
pub fn select_config_interface(
    all_vendor: Vec<HidrawInterface>,
    product_id: Option<u16>,
    require_accessible: bool,
) -> Result<HidrawInterface, HidrawError> {
    let in_bootloader = all_vendor.iter().any(|d| devices::is_bootloader_pid(d.product_id));

    let candidate = all_vendor.into_iter().find(|d| {
        d.usage_page == Some(USAGE_PAGE)
            && d.usage == Some(USAGE)
            && product_id.map_or_else(
                || devices::lookup(d.product_id).is_some(),
                |pid| d.product_id == pid,
            )
    });

    let Some(iface) = candidate else {
        // Only blame bootloader mode when no normal-mode keyboard is available.
        if in_bootloader {
            return Err(HidrawError::NotFound(
                "Klavye BOOTLOADER modunda — normal moda dönmek için USB kablosunu çıkarıp takın."
                    .into(),
            ));
        }
        return Err(HidrawError::NotFound(format!(
            "0x{VENDOR_ID:04X} için 0x{USAGE_PAGE:04X}/0x{USAGE:02X} arayüzü bulunamadı. Klavye bağlı mı?"
        )));
    };

    // The VIA framing puts the command byte first; on a numbered-report interface
    // the kernel would consume it as the report ID and the firmware would get a
    // shifted packet. Refuse instead of sending malformed (possibly write) commands.
    if iface.has_report_id {
        return Err(HidrawError::Io(format!(
            "{} report ID kullanıyor; bu yapılandırma arayüzü desteklenmiyor.",
            iface.path
        )));
    }

    if require_accessible && !iface.accessible {
        return Err(HidrawError::PermissionDenied(format!(
            "{} ({}) bulundu ancak okuma/yazma izni yok (udev kuralı gerekli).",
            iface.path,
            devices::describe(iface.product_id).name
        )));
    }

    Ok(iface)
}

pub struct HidrawDevice {
    fd: i32,
    has_report_id: bool,
    pub path: String,
}

impl HidrawDevice {
    pub fn open(path: &str, has_report_id: bool) -> Result<Self, HidrawError> {
        let c_path = CString::new(path).map_err(|e| HidrawError::Io(e.to_string()))?;
        let fd = unsafe {
            libc::open(
                c_path.as_ptr(),
                libc::O_RDWR | libc::O_NONBLOCK | libc::O_CLOEXEC,
            )
        };
        if fd < 0 {
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() == Some(libc::EACCES) || err.raw_os_error() == Some(libc::EPERM) {
                return Err(HidrawError::PermissionDenied(format!(
                    "{path} açılamadı (izin reddedildi)."
                )));
            }
            return Err(HidrawError::Io(format!("{path} açılamadı: {err}")));
        }

        let dev = Self {
            fd,
            has_report_id,
            path: path.to_string(),
        };
        dev.drain();
        Ok(dev)
    }

    /// Discards input reports already queued (late replies to timed-out requests,
    /// unsolicited data-reporting frames) so the next request cannot match them.
    pub fn drain(&self) {
        let mut buf = [0u8; 64];
        for _ in 0..64 {
            let mut pfd = libc::pollfd {
                fd: self.fd,
                events: libc::POLLIN,
                revents: 0,
            };
            let rc = unsafe { libc::poll(&mut pfd, 1, 0) };
            if rc <= 0 || (pfd.revents & libc::POLLIN) == 0 {
                break;
            }
            let n = unsafe { libc::read(self.fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
            if n <= 0 {
                break;
            }
        }
    }

    pub fn write_report(&self, packet: &[u8; REPORT_SIZE]) -> Result<(), HidrawError> {
        let mut wire = [0u8; REPORT_SIZE + 1];
        let slice = if self.has_report_id {
            wire[..REPORT_SIZE].copy_from_slice(packet);
            &wire[..REPORT_SIZE]
        } else {
            wire[0] = 0x00;
            wire[1..1 + REPORT_SIZE].copy_from_slice(packet);
            &wire[..1 + REPORT_SIZE]
        };

        let deadline = Instant::now() + Duration::from_millis(1000);
        let mut total = 0usize;
        while total < slice.len() {
            let n = unsafe {
                libc::write(
                    self.fd,
                    slice[total..].as_ptr() as *const libc::c_void,
                    slice.len() - total,
                )
            };
            if n < 0 {
                let err = std::io::Error::last_os_error();
                let code = err.raw_os_error();
                if code == Some(libc::EINTR) {
                    continue;
                }
                if code == Some(libc::EAGAIN) || code == Some(libc::EWOULDBLOCK) {
                    let now = Instant::now();
                    if now >= deadline {
                        return Err(HidrawError::Io(format!(
                            "HID yazma zaman aşımı ({})",
                            self.path
                        )));
                    }
                    let rem_ms = deadline
                        .duration_since(now)
                        .as_millis()
                        .clamp(1, 200) as i32;
                    let mut pfd = libc::pollfd {
                        fd: self.fd,
                        events: libc::POLLOUT,
                        revents: 0,
                    };
                    let rc = unsafe { libc::poll(&mut pfd, 1, rem_ms) };
                    if rc < 0 {
                        let poll_err = std::io::Error::last_os_error();
                        if poll_err.raw_os_error() == Some(libc::EINTR) {
                            continue;
                        }
                        return Err(HidrawError::Io(format!(
                            "HID yazma poll hatası ({}): {poll_err}",
                            self.path
                        )));
                    }
                    if (pfd.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL)) != 0 {
                        return Err(HidrawError::Io(format!(
                            "HID bağlantısı kesildi ({})",
                            self.path
                        )));
                    }
                    continue;
                }
                return Err(HidrawError::Io(format!("HID yazma hatası ({}): {err}", self.path)));
            }
            if n == 0 {
                return Err(HidrawError::Io(format!("HID yazma 0 bayt döndü ({})", self.path)));
            }
            total += n as usize;
        }
        Ok(())
    }

    pub fn read_report(&self, timeout_ms: u64) -> Result<Option<[u8; REPORT_SIZE]>, HidrawError> {
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        let mut buf = [0u8; 64];

        loop {
            let now = Instant::now();
            if now >= deadline {
                return Ok(None);
            }
            let rem_ms = deadline
                .duration_since(now)
                .as_millis()
                .clamp(1, i32::MAX as u128) as i32;
            let mut pfd = libc::pollfd {
                fd: self.fd,
                events: libc::POLLIN,
                revents: 0,
            };
            let rc = unsafe { libc::poll(&mut pfd, 1, rem_ms) };
            if rc < 0 {
                let err = std::io::Error::last_os_error();
                if err.raw_os_error() == Some(libc::EINTR) {
                    continue;
                }
                return Err(HidrawError::Io(format!("HID poll hatası ({}): {err}", self.path)));
            }
            if rc == 0 {
                return Ok(None);
            }
            if (pfd.revents & libc::POLLIN) == 0
                && (pfd.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL)) != 0
            {
                return Err(HidrawError::Io(format!(
                    "HID bağlantısı kesildi ({})",
                    self.path
                )));
            }

            let n = unsafe { libc::read(self.fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
            if n < 0 {
                let err = std::io::Error::last_os_error();
                let code = err.raw_os_error();
                if code == Some(libc::EINTR)
                    || code == Some(libc::EAGAIN)
                    || code == Some(libc::EWOULDBLOCK)
                {
                    continue;
                }
                return Err(HidrawError::Io(format!("HID okuma hatası ({}): {err}", self.path)));
            }
            if n == 0 {
                return Err(HidrawError::Io(format!(
                    "HID bağlantısı kapandı ({})",
                    self.path
                )));
            }

            let n = n as usize;
            let mut out = [0u8; REPORT_SIZE];
            if !self.has_report_id && n == REPORT_SIZE + 1 && buf[0] == 0 {
                out.copy_from_slice(&buf[1..1 + REPORT_SIZE]);
            } else {
                let take = n.min(REPORT_SIZE);
                out[..take].copy_from_slice(&buf[..take]);
            }
            return Ok(Some(out));
        }
    }
}

impl Drop for HidrawDevice {
    fn drop(&mut self) {
        if self.fd >= 0 {
            unsafe { libc::close(self.fd) };
            self.fd = -1;
        }
    }
}
