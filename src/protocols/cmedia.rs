// src/protocols/cmedia.rs
// Giao thức pin C-Media XearONE – "battery protocol" của phần mềm Audio Center (bộ khung XearONE của
// C-Media) mà nhiều hãng tai nghe dùng chip/driver C-Media cài kèm (AttackShark, MCHOSE, AULA...).
//
// Gói tin dùng report ID 0x55, dài đúng OutputReportByteLength của collection (thường 64 byte):
// - Yêu cầu (output): [55 65 01 00 ...]
// - Phản hồi (input): [55 65 LL SS ...]   LL = % pin (0..100), SS = trạng thái:
//     02 đang dùng pin · 03 đang sạc · 04 đã đầy (còn cắm sạc) · 1A tai nghe tắt / mất kết nối
//     00 đo được khi cắm cáp (MCHOSE V9 Pro)
//
// Nguồn đã đối chiếu:
// - Mã IL của AttackShark Audio Center (C-Media XearONE.UI): DriverInstance.IsDeviceSupportedBatteryProtocol
//   ghi [55 65 01] (64 byte); MainWindow.HIDEventCallback đọc data[1] == 0x65 → % = data[2],
//   trạng thái = data[3]; PanelBattery: 2 dùng pin, 3 sạc, 4 đầy, 0x1A mất kết nối.
//   Audio Center chỉ hỏi pin với collection khai báo report ID 0x55.
// - Driver độc lập cho MCHOSE V9 Pro (291D:385D, chip C-Media) và MCHOSE X9: cùng yêu cầu/phản hồi.
//
// AN TOÀN: lệnh chỉ được gửi tới collection khai báo report 0x55 là dữ liệu vendor (usage page ≥ 0xFF00)
// ở CẢ chiều vào lẫn chiều ra – đúng điều kiện Audio Center dùng. Collection khác không bao giờ nhận lệnh.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::debug_log::log_debug;
use crate::hid_util::{
    read_report_fields, with_path_lock, DiscoveredDevice, ReportField, SafeHidHandle, HIDP_INPUT, HIDP_OUTPUT,
};

pub const REPORT_ID: u8 = 0x55;
pub const CMD_BATTERY: u8 = 0x65;
const ARG_QUERY: u8 = 0x01;

const STATE_CABLE: u8 = 0x00;
const STATE_ON_BATTERY: u8 = 0x02;
const STATE_CHARGING: u8 = 0x03;
const STATE_FULL: u8 = 0x04;
const STATE_DISCONNECTED: u8 = 0x1A;

/// Dongle phải hỏi tai nghe qua sóng 2.4G nên cho phản hồi tối đa 0,8 giây
const REPLY_TIMEOUT_MS: u64 = 800;
/// Giới hạn số gói bỏ đi khi dọn hàng đợi (thiết bị head tracking có thể gửi dữ liệu liên tục)
const MAX_DRAIN: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmReply {
    Level { percent: u8, charging: bool, on_battery: bool },
    /// Thiết bị trả lời nhưng báo tai nghe đang tắt / mất kết nối (trạng thái 0x1A)
    Disconnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmOutcome {
    Live { percent: u8, charging: bool, on_battery: bool },
    /// Thiết bị khẳng định tai nghe đang tắt / mất kết nối
    Disconnected,
    /// Có kênh 0x55 nhưng không nhận được phản hồi hợp lệ
    NoReply,
    /// Không có collection nào hỗ trợ giao thức
    NotSupported,
}

/// Collection có hỗ trợ giao thức hay không, theo đường dẫn (chỉ lưu kết quả chắc chắn)
static CAPABLE: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);

/// Điều kiện an toàn: report 0x55 là dữ liệu vendor ở cả chiều vào và chiều ra
pub fn supports_battery_protocol(fields: &[ReportField]) -> bool {
    let vendor_report = |report_type: i32| {
        fields
            .iter()
            .any(|f| f.report_type == report_type && f.report_id == REPORT_ID && f.usage_page >= 0xFF00)
    };
    vendor_report(HIDP_INPUT) && vendor_report(HIDP_OUTPUT)
}

/// Gói yêu cầu đọc pin, dài đúng `len` byte (độ dài output report của collection)
pub fn build_request(len: usize) -> Vec<u8> {
    let mut r = vec![0u8; len.max(3)];
    r[..3].copy_from_slice(&[REPORT_ID, CMD_BATTERY, ARG_QUERY]);
    r
}

/// Giải mã một input report (report ID ở byte đầu). None nếu không phải phản hồi pin hợp lệ.
pub fn parse_reply(r: &[u8]) -> Option<CmReply> {
    if r.len() < 4 || r[0] != REPORT_ID || r[1] != CMD_BATTERY {
        return None;
    }
    let (level, state) = (r[2], r[3]);
    if state == STATE_DISCONNECTED {
        return Some(CmReply::Disconnected);
    }
    // Gói giống hệt yêu cầu [55 65 01 00 00...]: có firmware phản hồi lại lệnh, không coi là "1% khi cắm cáp"
    if level == ARG_QUERY && state == STATE_CABLE && r[4..].iter().all(|&b| b == 0) {
        return None;
    }
    if level > 100 {
        return None;
    }
    Some(CmReply::Level {
        percent: level,
        charging: matches!(state, STATE_CABLE | STATE_CHARGING | STATE_FULL),
        on_battery: state == STATE_ON_BATTERY,
    })
}

fn is_capable(dev: &DiscoveredDevice) -> bool {
    // Lọc rẻ trước khi mở thiết bị: cần chỗ cho [55 65 01] và [55 65 LL SS]
    if dev.output_report_length < 3 || dev.input_report_length < 4 {
        return false;
    }
    let key = dev.path.to_lowercase();
    if let Some(v) = CAPABLE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).get(&key) {
        return *v;
    }
    let Some(fields) = read_report_fields(dev) else {
        return false; // không đọc được descriptor lần này → không lưu, lần sau thử lại
    };
    let capable = supports_battery_protocol(&fields);
    if capable {
        log_debug(&format!("C-Media: {} hỗ trợ giao thức pin 0x55/0x65", dev.path));
    }
    CAPABLE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(key, capable);
    capable
}

fn query(dev: &DiscoveredDevice) -> Option<CmReply> {
    with_path_lock(&dev.path, || {
        let h = match SafeHidHandle::open_read_write(&dev.path_u16) {
            Ok(h) => h,
            Err(e) => {
                log_debug(&format!("C-Media: không mở được {}: {}", dev.path, e));
                return None;
            }
        };
        let mut buf = vec![0u8; (dev.input_report_length as usize).max(4)];
        for _ in 0..MAX_DRAIN {
            if h.read_timeout(&mut buf, 0).is_err() {
                break;
            }
        }
        let req = build_request(dev.output_report_length as usize);
        if let Err(e) = h.write_timeout(&req, 300) {
            log_debug(&format!("C-Media: gửi yêu cầu pin lỗi: {}", e));
            return None;
        }
        let deadline = Instant::now() + Duration::from_millis(REPLY_TIMEOUT_MS);
        while Instant::now() < deadline {
            if let Ok(n) = h.read_timeout(&mut buf, 100) {
                if let Some(reply) = parse_reply(&buf[..n]) {
                    log_debug(&format!("C-Media: {:02X?} -> {:?}", &buf[..n.min(8)], reply));
                    return Some(reply);
                }
            }
        }
        log_debug(&format!("C-Media: {} không phản hồi yêu cầu pin", dev.path));
        None
    })
}

/// Đọc pin qua giao thức C-Media trên các interface HID của một thiết bị (cùng VID/PID)
pub fn read_cmedia_battery(interfaces: &[&DiscoveredDevice]) -> CmOutcome {
    let capable: Vec<&DiscoveredDevice> = interfaces.iter().copied().filter(|d| is_capable(d)).collect();
    if capable.is_empty() {
        return CmOutcome::NotSupported;
    }
    for dev in capable {
        match query(dev) {
            Some(CmReply::Level { percent, charging, on_battery }) => {
                return CmOutcome::Live { percent, charging, on_battery };
            }
            Some(CmReply::Disconnected) => return CmOutcome::Disconnected,
            None => {}
        }
    }
    CmOutcome::NoReply
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hid_util::{HIDP_BUTTON_CAPS, HIDP_FEATURE};

    fn reply(level: u8, state: u8) -> Vec<u8> {
        let mut r = vec![0u8; 64];
        r[..4].copy_from_slice(&[REPORT_ID, CMD_BATTERY, level, state]);
        r
    }

    fn caps(report_type: i32, report_id: u8, usage_page: u16) -> ReportField {
        ReportField { report_type, report_id, usage_page }
    }

    #[test]
    fn button_caps_struct_matches_windows_layout() {
        let c: HIDP_BUTTON_CAPS = unsafe { std::mem::zeroed() };
        let base = &c as *const _ as usize;
        assert_eq!(std::mem::size_of::<HIDP_BUTTON_CAPS>(), 72);
        assert_eq!(&c.report_id as *const _ as usize - base, 2);
        assert_eq!(&c.is_range as *const _ as usize - base, 12);
        assert_eq!(&c.usage_min as *const _ as usize - base, 56);
        assert_eq!(&c.data_index_max as *const _ as usize - base, 70);
    }

    #[test]
    fn request_matches_audio_center() {
        let r = build_request(64);
        assert_eq!(r.len(), 64);
        assert_eq!(&r[..3], &[0x55, 0x65, 0x01]);
        assert!(r[3..].iter().all(|&b| b == 0));
        assert_eq!(build_request(0).len(), 3);
    }

    #[test]
    fn decodes_audio_center_states() {
        assert_eq!(parse_reply(&reply(76, 0x02)), Some(CmReply::Level { percent: 76, charging: false, on_battery: true }));
        assert_eq!(parse_reply(&reply(50, 0x03)), Some(CmReply::Level { percent: 50, charging: true, on_battery: false }));
        assert_eq!(parse_reply(&reply(100, 0x04)), Some(CmReply::Level { percent: 100, charging: true, on_battery: false }));
        assert_eq!(parse_reply(&reply(0, 0x1A)), Some(CmReply::Disconnected));
    }

    #[test]
    fn decodes_mchose_cable_reply() {
        // MCHOSE V9 Pro: trạng thái 00 khi cắm cáp
        assert_eq!(parse_reply(&[0x55, 0x65, 60, 0x00, 0x00]), Some(CmReply::Level { percent: 60, charging: true, on_battery: false }));
    }

    #[test]
    fn rejects_echo_and_other_reports() {
        assert_eq!(parse_reply(&build_request(64)), None); // gói giống hệt yêu cầu
        assert_eq!(parse_reply(&reply(120, 0x02)), None); // ngoài 0..100
        assert_eq!(parse_reply(&[0x55, 0x11, 3, 0x00]), None); // lệnh khác (EQ...)
        assert_eq!(parse_reply(&[0x56, 0x65, 50, 0x02]), None); // report khác
        assert_eq!(parse_reply(&[0x55, 0x65, 50]), None); // quá ngắn
    }

    /// Chạy tay: `cargo test --lib live_list_report_ids -- --ignored --nocapture`
    /// Liệt kê report ID của mọi collection HID và collection nào hỗ trợ giao thức (chỉ đọc descriptor).
    #[test]
    #[ignore]
    fn live_list_report_ids() {
        for d in crate::hid_util::enumerate_all_hid_devices().expect("liệt kê HID") {
            let Some(fields) = read_report_fields(&d) else { continue };
            let ids: Vec<(i32, u8, u16)> = fields.iter().map(|f| (f.report_type, f.report_id, f.usage_page)).collect();
            println!(
                "{:04X}:{:04X} {:04X}/{:04X} in={} out={} -> C-Media={} {:02X?}",
                d.vid, d.pid, d.usage_page, d.usage, d.input_report_length, d.output_report_length,
                supports_battery_protocol(&fields), ids
            );
        }
    }

    #[test]
    fn capability_requires_vendor_report_both_ways() {
        let both = [caps(HIDP_INPUT, 0x55, 0xFF00), caps(HIDP_OUTPUT, 0x55, 0xFF90)];
        assert!(supports_battery_protocol(&both));
        // Chỉ một chiều → không gửi
        assert!(!supports_battery_protocol(&[caps(HIDP_INPUT, 0x55, 0xFF00)]));
        // Report 0x55 nhưng không phải dữ liệu vendor → không gửi
        assert!(!supports_battery_protocol(&[caps(HIDP_INPUT, 0x55, 0x000C), caps(HIDP_OUTPUT, 0x55, 0x000C)]));
        // Dongle L30 PRO hiện tại: chỉ có ED/FD → không gửi
        let l30 = [
            caps(HIDP_INPUT, 0xFD, 0xFF02),
            caps(HIDP_OUTPUT, 0xFD, 0xFF02),
            caps(HIDP_INPUT, 0xED, 0xFF02),
            caps(HIDP_OUTPUT, 0xED, 0xFF02),
            caps(HIDP_FEATURE, 0xED, 0xFF02),
        ];
        assert!(!supports_battery_protocol(&l30));
    }
}
