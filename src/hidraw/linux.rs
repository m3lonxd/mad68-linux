//! Linux backend: /dev/hidraw discovery via sysfs and raw libc I/O.
//!
//! This is the original, hardware-verified path; Windows/macOS use `hidapi.rs`.

use std::ffi::CString;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use super::{parse_top_level_usage, HidrawError, HidrawInterface};
use crate::protocol::REPORT_SIZE;

const SYS_HIDRAW: &str = "/sys/class/hidraw";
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

        let mut dev = Self {
            fd,
            has_report_id,
            path: path.to_string(),
        };
        dev.drain();
        Ok(dev)
    }

    pub fn drain(&mut self) {
        let mut buf = [0u8; 64];
        for _ in 0..16 {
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
