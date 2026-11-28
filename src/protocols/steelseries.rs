// src/protocols/steelseries.rs
// SteelSeries Arctis Nova Pro Wireless – đọc pin qua base station (GameDAC Gen 2).
// - VID 0x1038, PID 0x12E0 (PC/PlayStation) / 0x12E5 (Xbox)
// - Kênh điều khiển: interface 4, usage page 0xFFC0 / usage 0x0001, report 64 byte
// Hỏi trạng thái: gửi [0x06, 0xB0, 0...] → phản hồi [0x06, 0xB0, ...]:
// - byte 6:  pin tai nghe, thang 0..8
// - byte 7:  pin dự phòng đang sạc trong base station, thang 0..8
// - byte 15: trạng thái tai nghe: 0x01 tắt/mất kết nối, 0x02 đang sạc bằng cáp, 0x08 đang kết nối
// (giao thức tham khảo dự án mã nguồn mở HeadsetControl, đã kiểm chứng trên thiết bị thật)

use std::time::{Duration, Instant};

use crate::debug_log::log_debug;
use crate::hid_util::{with_path_lock, DiscoveredDevice, SafeHidHandle};

pub const STEELSERIES_VID: u16 = 0x1038;
const NOVA_PRO_PIDS: &[u16] = &[0x12E0, 0x12E5];
const CONTROL_USAGE_PAGE: u16 = 0xFFC0;

const CMD_STATUS: [u8; 2] = [0x06, 0xB0];
const LEVEL_MAX: u8 = 8;

const STATUS_OFFLINE: u8 = 0x01;
const STATUS_CABLE_CHARGING: u8 = 0x02;

#[derive(Debug, Clone, PartialEq)]
pub struct NovaStatus {
    pub percent: u8,
    pub charging: bool,
    /// Pin dự phòng trong base station (%)
    pub spare_percent: Option<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NovaOutcome {
    Live(NovaStatus),
    /// Base station có mặt nhưng tai nghe tắt / ngoài tầm
    Offline,
    NotSupported,
}

pub fn is_nova_pro(vid: u16, pid: u16) -> bool {
    vid == STEELSERIES_VID && NOVA_PRO_PIDS.contains(&pid)
}

fn level_to_percent(level: u8) -> u8 {
    (level.min(LEVEL_MAX) as u16 * 100 / LEVEL_MAX as u16) as u8
}

/// Giải mã phản hồi trạng thái. None nếu không phải phản hồi của lệnh 0x06 0xB0.
pub fn parse_status(resp: &[u8]) -> Option<NovaOutcome> {
    if resp.len() < 16 || resp[0] != CMD_STATUS[0] || resp[1] != CMD_STATUS[1] {
        return None;
    }
    let status = resp[15];
    if status == STATUS_OFFLINE {
        return Some(NovaOutcome::Offline);
    }
    if resp[6] > LEVEL_MAX {
        return None;
    }
    let spare = (resp[7] <= LEVEL_MAX).then(|| level_to_percent(resp[7]));
    Some(NovaOutcome::Live(NovaStatus {
        percent: level_to_percent(resp[6]),
        charging: status == STATUS_CABLE_CHARGING,
        spare_percent: spare,
    }))
}

/// Đọc pin tai nghe từ các interface HID (cùng VID/PID của base station)
pub fn read_nova_pro_battery(interfaces: &[&DiscoveredDevice]) -> NovaOutcome {
    let Some(dev) = interfaces
        .iter()
        .copied()
        .find(|d| d.usage_page == CONTROL_USAGE_PAGE && d.output_report_length >= 2)
    else {
        return NovaOutcome::NotSupported;
    };

    with_path_lock(&dev.path, || {
        let h = match SafeHidHandle::open_read_write(&dev.path_u16) {
            Ok(h) => h,
            Err(e) => {
                log_debug(&format!("SteelSeries Nova Pro: không mở được kênh điều khiển: {}", e));
                return NovaOutcome::NotSupported;
            }
        };
        let mut out = vec![0u8; dev.output_report_length as usize];
        out[..2].copy_from_slice(&CMD_STATUS);
        if let Err(e) = h.write_timeout(&out, 300) {
            log_debug(&format!("SteelSeries Nova Pro: gửi lệnh lỗi: {}", e));
            return NovaOutcome::NotSupported;
        }
        let mut buf = vec![0u8; (dev.input_report_length as usize).max(16)];
        let deadline = Instant::now() + Duration::from_millis(600);
        while Instant::now() < deadline {
            if let Ok(n) = h.read_timeout(&mut buf, 150) {
                if let Some(outcome) = parse_status(&buf[..n]) {
                    log_debug(&format!(
                        "SteelSeries Nova Pro: {:02X?} -> {:?}",
                        &buf[..n.min(16)], outcome
                    ));
                    return outcome;
                }
            }
        }
        log_debug("SteelSeries Nova Pro: base station không phản hồi");
        NovaOutcome::NotSupported
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resp(level: u8, spare: u8, status: u8) -> Vec<u8> {
        let mut r = vec![0u8; 64];
        r[0] = 0x06;
        r[1] = 0xB0;
        r[6] = level;
        r[7] = spare;
        r[15] = status;
        r
    }

    #[test]
    fn decodes_real_capture() {
        // Gói thật từ base station 1038:12E0 (tai nghe 5/8, pin dự phòng đầy, đang kết nối)
        let real = [0x06, 0xB0, 0x00, 0x00, 0x01, 0x00, 0x05, 0x08, 0x08, 0x00, 0x02, 0x0A, 0x05, 0x00, 0x08, 0x08];
        assert_eq!(
            parse_status(&real),
            Some(NovaOutcome::Live(NovaStatus { percent: 62, charging: false, spare_percent: Some(100) }))
        );
    }

    #[test]
    fn offline_and_charging() {
        assert_eq!(parse_status(&resp(5, 8, STATUS_OFFLINE)), Some(NovaOutcome::Offline));
        match parse_status(&resp(8, 3, STATUS_CABLE_CHARGING)) {
            Some(NovaOutcome::Live(s)) => {
                assert_eq!(s.percent, 100);
                assert!(s.charging);
                assert_eq!(s.spare_percent, Some(37));
            }
            other => panic!("{:?}", other),
        }
    }

    #[test]
    fn ignores_other_reports() {
        let mut r = resp(5, 8, 0x08);
        r[1] = 0xB7;
        assert_eq!(parse_status(&r), None);
        assert_eq!(parse_status(&resp(9, 8, 0x08)), None); // ngoài thang 0..8
        assert_eq!(parse_status(&[0x06, 0xB0]), None);
    }

    #[test]
    fn recognises_pids() {
        assert!(is_nova_pro(0x1038, 0x12E0));
        assert!(is_nova_pro(0x1038, 0x12E5));
        assert!(!is_nova_pro(0x1038, 0x1234));
    }
}
