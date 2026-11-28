// src/protocols/logitech.rs
// Giao thức Logitech HID++ 2.0 – đọc pin chuột/bàn phím/tai nghe Logitech qua:
// - Receiver (Lightspeed / Unifying / Bolt): device index 1..6
// - Cáp USB trực tiếp hoặc Bluetooth LE: device index 0xFF
//
// Kênh HID++ trên Windows là 2 collection riêng:
// - Short: usage page 0xFF00 / usage 0x0001, report 0x10 (7 byte)
// - Long:  usage page 0xFF00 / usage 0x0002 (BLE: 0xFF43 / 0x0202), report 0x11 (20 byte)
// Gói yêu cầu: [report_id, dev_idx, feature_idx, (function << 4) | sw_id, params...]
//
// Feature pin hỗ trợ (theo thứ tự ưu tiên):
// - 0x1004 Unified Battery      → % + trạng thái sạc
// - 0x1000 Battery Level Status → % + trạng thái sạc
// - 0x1001 Battery Voltage      → mV (quy đổi % theo đường cong Li-ion, source = Estimated)
// Thêm 0x0005 Device Name & Type để lấy tên/loại thiết bị thật phía sau receiver.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::debug_log::log_debug;
use crate::hid_util::{with_path_lock, DiscoveredDevice, SafeHidHandle};
use crate::types::BatteryError;
use crate::ui::device_icon::DeviceKind;

pub const LOGITECH_VID: u16 = 0x046D;

const REPORT_SHORT: u8 = 0x10;
const REPORT_LONG: u8 = 0x11;
const LEN_SHORT: usize = 7;
const LEN_LONG: usize = 20;
const DEV_IDX_DIRECT: u8 = 0xFF;

const FEATURE_DEVICE_NAME: u16 = 0x0005;
const FEATURE_BATTERY_STATUS: u16 = 0x1000;
const FEATURE_BATTERY_VOLTAGE: u16 = 0x1001;
const FEATURE_UNIFIED_BATTERY: u16 = 0x1004;

/// HID++ 1.0: không có thiết bị ghép đôi ở index này (0x09 RESOURCE_ERROR = đã ghép nhưng tắt/ngủ)
const ERR10_UNKNOWN_DEVICE: u8 = 0x08;

/// Chuột không dây ở chế độ tiết kiệm điện có thể mất hơn 1 giây mới trả lời yêu cầu đầu tiên
const REQUEST_TIMEOUT_MS: u64 = 1500;

/// Các receiver Logitech phổ biến. Ngoài danh sách này, product string chứa "Receiver" cũng được coi là receiver.
const KNOWN_RECEIVER_PIDS: &[u16] = &[
    0xC52B, 0xC532, 0xC534, 0xC539, 0xC53A, 0xC53D, 0xC53F, 0xC541, 0xC545, 0xC547, 0xC548, 0xC54D,
];

#[derive(Debug, Clone, PartialEq)]
pub struct LogiBattery {
    pub percent: u8,
    pub charging: bool,
    pub voltage_mv: Option<u16>,
    /// true nếu % được suy ra từ điện áp (feature 0x1001)
    pub estimated: bool,
    pub name: Option<String>,
    pub kind: Option<DeviceKind>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LogiOutcome {
    Live(LogiBattery),
    /// Có kênh HID++ nhưng thiết bị không phản hồi (đang tắt / ngủ / chưa ghép đôi)
    Unreachable(String),
    /// Không có kênh HID++ hoặc thiết bị không hỗ trợ feature pin nào
    NotSupported,
}

#[derive(Debug)]
enum HppError {
    Protocol(u8),
    Timeout,
    Io(String),
}

#[derive(Clone, Debug, Default)]
struct CacheEntry {
    dev_idx: u8,
    battery: Option<(u16, u8)>, // (feature id, feature index)
    name: Option<String>,
    kind: Option<DeviceKind>,
}

/// Cache theo đường dẫn collection long: index thiết bị + index feature, tránh dò lại mỗi lượt quét
static CACHE: Mutex<Option<HashMap<String, CacheEntry>>> = Mutex::new(None);

fn cache_get(key: &str) -> Option<CacheEntry> {
    let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(HashMap::new).get(key).cloned()
}

fn cache_put(key: &str, entry: Option<CacheEntry>) {
    let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let map = g.get_or_insert_with(HashMap::new);
    match entry {
        Some(e) => { map.insert(key.to_string(), e); }
        None => { map.remove(key); }
    }
}

pub fn is_hidpp_long(d: &DiscoveredDevice) -> bool {
    (d.usage_page == 0xFF00 && d.usage == 0x0002) || (d.usage_page == 0xFF43 && d.usage == 0x0202)
}

pub fn is_hidpp_short(d: &DiscoveredDevice) -> bool {
    d.usage_page == 0xFF00 && d.usage == 0x0001
}

pub fn is_receiver(pid: u16, product: Option<&str>) -> bool {
    KNOWN_RECEIVER_PIDS.contains(&pid)
        || product.map_or(false, |p| p.to_uppercase().contains("RECEIVER"))
}

/// Gói phản hồi HID++ đã tách: Ok(params) hoặc Err(mã lỗi)
pub fn parse_reply(resp: &[u8], dev_idx: u8, feat_idx: u8, func_sw: u8) -> Option<Result<[u8; 16], u8>> {
    if resp.len() < 6 || (resp[0] != REPORT_SHORT && resp[0] != REPORT_LONG) || resp[1] != dev_idx {
        return None;
    }
    // Lỗi HID++ 2.0: [id, dev, 0xFF, feat, func_sw, err]
    if resp[2] == 0xFF && resp[3] == feat_idx && resp[4] == func_sw {
        return Some(Err(resp[5]));
    }
    // Lỗi HID++ 1.0: [0x10, dev, 0x8F, sub_id, addr, err]
    if resp[0] == REPORT_SHORT && resp[2] == 0x8F && resp[3] == feat_idx && resp[4] == func_sw {
        return Some(Err(resp[5]));
    }
    if resp[2] == feat_idx && resp[3] == func_sw {
        let mut params = [0u8; 16];
        let n = (resp.len() - 4).min(16);
        params[..n].copy_from_slice(&resp[4..4 + n]);
        return Some(Ok(params));
    }
    None
}

struct Channel {
    long: SafeHidHandle,
    long_in_len: usize,
    short: Option<(SafeHidHandle, usize)>,
    /// sw_id xoay vòng 1..=15 cho mỗi yêu cầu: phản hồi Root.GetFeature không lặp lại feature id,
    /// nên sw_id là cách duy nhất để không nhận nhầm phản hồi đến muộn của yêu cầu trước.
    sw_id: Cell<u8>,
}

impl Channel {
    fn next_sw_id(&self) -> u8 {
        let next = self.sw_id.get() % 15 + 1; // khác 0 để phân biệt với notification
        self.sw_id.set(next);
        next
    }

    /// Bỏ các gói còn sót trong hàng đợi (phản hồi đến muộn, notification)
    fn drain(&self) {
        // Giới hạn số gói bỏ đi để không kẹt nếu thiết bị gửi notification liên tục
        const MAX_DRAIN: usize = 64;
        let mut buf = vec![0u8; self.long_in_len.max(LEN_LONG)];
        for _ in 0..MAX_DRAIN {
            if self.long.read_timeout(&mut buf, 0).is_err() {
                break;
            }
        }
        if let Some((ref h, l)) = self.short {
            let mut b = vec![0u8; l.max(LEN_SHORT)];
            for _ in 0..MAX_DRAIN {
                if h.read_timeout(&mut b, 0).is_err() {
                    break;
                }
            }
        }
    }

    fn request(&self, dev_idx: u8, feat_idx: u8, func: u8, params: &[u8]) -> Result<[u8; 16], HppError> {
        self.drain();
        let func_sw = (func << 4) | self.next_sw_id();
        let mut out = [0u8; LEN_LONG];
        out[0] = REPORT_LONG;
        out[1] = dev_idx;
        out[2] = feat_idx;
        out[3] = func_sw;
        let n = params.len().min(LEN_LONG - 4);
        out[4..4 + n].copy_from_slice(&params[..n]);

        self.long.write_timeout(&out, 200).map_err(|e| match e {
            BatteryError::Timeout => HppError::Timeout,
            other => HppError::Io(other.to_string()),
        })?;

        // Phản hồi long về kênh long; lỗi HID++ 1.0 từ receiver về kênh short → đọc luân phiên cả hai
        let deadline = Instant::now() + Duration::from_millis(REQUEST_TIMEOUT_MS);
        let mut buf_long = vec![0u8; self.long_in_len.max(LEN_LONG)];
        let mut buf_short = vec![0u8; self.short.as_ref().map_or(LEN_SHORT, |(_, l)| (*l).max(LEN_SHORT))];
        while Instant::now() < deadline {
            if let Ok(n) = self.long.read_timeout(&mut buf_long, 40) {
                if let Some(r) = parse_reply(&buf_long[..n], dev_idx, feat_idx, func_sw) {
                    return r.map_err(HppError::Protocol);
                }
            }
            if let Some((ref h, _)) = self.short {
                if let Ok(n) = h.read_timeout(&mut buf_short, 15) {
                    if let Some(r) = parse_reply(&buf_short[..n], dev_idx, feat_idx, func_sw) {
                        return r.map_err(HppError::Protocol);
                    }
                }
            }
        }
        log_debug(&format!("Logitech HID++: hết thời gian chờ dev_idx={} feat_idx={} func_sw=0x{:02X}", dev_idx, feat_idx, func_sw));
        Err(HppError::Timeout)
    }

    /// Root.GetFeature(feature_id) → index của feature (0 = không hỗ trợ)
    fn feature_index(&self, dev_idx: u8, feature: u16) -> Result<u8, HppError> {
        let p = self.request(dev_idx, 0x00, 0, &feature.to_be_bytes())?;
        Ok(p[0])
    }
}

/// Quy đổi điện áp pin Li-ion 1S (mV) → % (bảng tham chiếu thường dùng cho chuột Logitech)
pub fn voltage_to_percent(mv: u16) -> u8 {
    const TABLE: [(u16, u8); 13] = [
        (4186, 100), (4067, 90), (3989, 80), (3922, 70), (3859, 60), (3811, 50),
        (3778, 40), (3751, 30), (3717, 20), (3671, 10), (3646, 5), (3579, 2), (3500, 0),
    ];
    if mv >= TABLE[0].0 {
        return 100;
    }
    for w in TABLE.windows(2) {
        let (hi_mv, hi_p) = w[0];
        let (lo_mv, lo_p) = w[1];
        if mv >= lo_mv {
            let span = (hi_mv - lo_mv) as u32;
            let pos = (mv - lo_mv) as u32;
            return lo_p + ((hi_p - lo_p) as u32 * pos / span) as u8;
        }
    }
    0
}

/// Giải mã phản hồi pin theo từng feature. Trả (%, đang sạc, mV, ước lượng).
pub fn decode_battery(feature: u16, p: &[u8; 16]) -> Option<(u8, bool, Option<u16>, bool)> {
    match feature {
        FEATURE_UNIFIED_BATTERY => {
            // get_status: [state_of_charge %, level flags, charging_status, external_power]
            let mut pct = p[0];
            if pct == 0 && p[1] != 0 {
                // Thiết bị chỉ báo mức (không báo %): bit3 đầy, bit2 tốt, bit1 thấp, bit0 nguy cấp
                pct = if p[1] & 0x08 != 0 { 100 } else if p[1] & 0x04 != 0 { 50 } else if p[1] & 0x02 != 0 { 20 } else { 5 };
            }
            let charging = matches!(p[2], 1 | 2 | 3);
            Some((pct.min(100), charging, None, false))
        }
        FEATURE_BATTERY_STATUS => {
            // GetBatteryLevelStatus: [level %, next level %, status]
            let status = p[2];
            if status >= 5 {
                return None; // pin hỏng / lỗi nhiệt
            }
            let charging = matches!(status, 1..=4);
            let pct = if p[0] == 0 && status == 3 { 100 } else { p[0] };
            Some((pct.min(100), charging, None, false))
        }
        FEATURE_BATTERY_VOLTAGE => {
            // GetBatteryVoltage: [mV hi, mV lo, flags]; flags bit7 = đang cắm nguồn ngoài
            let mv = u16::from_be_bytes([p[0], p[1]]);
            if !(2500..=4500).contains(&mv) {
                return None;
            }
            Some((voltage_to_percent(mv), p[2] & 0x80 != 0, Some(mv), true))
        }
        _ => None,
    }
}

pub fn device_type_to_kind(t: u8) -> Option<DeviceKind> {
    match t {
        0 | 2 => Some(DeviceKind::Keyboard),         // keyboard, numpad
        3 | 4 | 5 => Some(DeviceKind::Mouse),        // mouse, trackpad, trackball
        8 => Some(DeviceKind::Headset),
        10 | 11 | 12 => Some(DeviceKind::Gamepad),   // wheel, joystick, gamepad
        _ => None,
    }
}

fn read_name_and_kind(ch: &Channel, dev_idx: u8) -> (Option<String>, Option<DeviceKind>) {
    let Ok(idx) = ch.feature_index(dev_idx, FEATURE_DEVICE_NAME) else { return (None, None) };
    if idx == 0 {
        return (None, None);
    }
    let mut name = None;
    if let Ok(p) = ch.request(dev_idx, idx, 0, &[]) {
        let len = p[0] as usize;
        let mut bytes = Vec::with_capacity(len);
        while bytes.len() < len {
            match ch.request(dev_idx, idx, 1, &[bytes.len() as u8]) {
                Ok(chunk) => {
                    let take = (len - bytes.len()).min(16);
                    bytes.extend_from_slice(&chunk[..take]);
                }
                Err(_) => break,
            }
        }
        let s = String::from_utf8_lossy(&bytes).trim_matches(char::from(0)).trim().to_string();
        if !s.is_empty() {
            name = Some(s);
        }
    }
    let kind = ch.request(dev_idx, idx, 2, &[]).ok().and_then(|p| device_type_to_kind(p[0]));
    (name, kind)
}

/// Tìm feature pin đầu tiên được hỗ trợ
fn find_battery_feature(ch: &Channel, dev_idx: u8) -> Result<Option<(u16, u8)>, HppError> {
    for f in [FEATURE_UNIFIED_BATTERY, FEATURE_BATTERY_STATUS, FEATURE_BATTERY_VOLTAGE] {
        let idx = ch.feature_index(dev_idx, f)?;
        if idx != 0 {
            return Ok(Some((f, idx)));
        }
    }
    Ok(None)
}

fn read_battery_feature(ch: &Channel, dev_idx: u8, feature: u16, idx: u8) -> Result<Option<(u8, bool, Option<u16>, bool)>, HppError> {
    let func = if feature == FEATURE_UNIFIED_BATTERY { 1 } else { 0 };
    let p = ch.request(dev_idx, idx, func, &[])?;
    Ok(decode_battery(feature, &p))
}

fn probe_channel(ch: &Channel, cache_key: &str, candidates: &[u8]) -> LogiOutcome {
    let cached = cache_get(cache_key);

    // 1. Đường nhanh: đã biết index thiết bị + feature pin
    if let Some(ref c) = cached {
        if let Some((feature, idx)) = c.battery {
            match read_battery_feature(ch, c.dev_idx, feature, idx) {
                Ok(Some((pct, charging, mv, est))) => {
                    return LogiOutcome::Live(LogiBattery {
                        percent: pct, charging, voltage_mv: mv, estimated: est,
                        name: c.name.clone(), kind: c.kind,
                    });
                }
                Ok(None) => return LogiOutcome::Unreachable("HID++ - dữ liệu pin không hợp lệ".into()),
                Err(HppError::Protocol(code)) if code != ERR10_UNKNOWN_DEVICE => {
                    // Thiết bị đã biết nhưng đang tắt/ngủ → giữ cache, báo không phản hồi
                    return LogiOutcome::Unreachable(format!("thiết bị đang tắt hoặc ngủ (mã 0x{:02X})", code));
                }
                Err(HppError::Timeout) => {
                    return LogiOutcome::Unreachable("thiết bị đang tắt hoặc ngủ (không phản hồi)".into());
                }
                Err(_) => cache_put(cache_key, None), // ghép đôi lại / đổi thiết bị → dò lại từ đầu
            }
        }
    }

    // 2. Dò lại: thử từng index thiết bị
    let mut unreachable = false;
    for &dev_idx in candidates {
        match find_battery_feature(ch, dev_idx) {
            Ok(Some((feature, idx))) => {
                let (name, kind) = read_name_and_kind(ch, dev_idx);
                log_debug(&format!(
                    "Logitech HID++: dev_idx={} feature=0x{:04X} idx={} name={:?} kind={:?}",
                    dev_idx, feature, idx, name, kind
                ));
                cache_put(cache_key, Some(CacheEntry { dev_idx, battery: Some((feature, idx)), name: name.clone(), kind }));
                return match read_battery_feature(ch, dev_idx, feature, idx) {
                    Ok(Some((pct, charging, mv, est))) => LogiOutcome::Live(LogiBattery {
                        percent: pct, charging, voltage_mv: mv, estimated: est, name, kind,
                    }),
                    _ => LogiOutcome::Unreachable("HID++ - chưa đọc được pin".into()),
                };
            }
            Ok(None) => {
                log_debug(&format!("Logitech HID++: dev_idx={} không có feature pin", dev_idx));
            }
            Err(HppError::Protocol(ERR10_UNKNOWN_DEVICE)) => {
                log_debug(&format!("Logitech HID++: dev_idx={} trống (0x08)", dev_idx));
            }
            Err(HppError::Protocol(code)) => {
                log_debug(&format!("Logitech HID++: dev_idx={} lỗi 0x{:02X}", dev_idx, code));
                unreachable = true;
            }
            Err(HppError::Timeout) => unreachable = true,
            Err(HppError::Io(e)) => {
                log_debug(&format!("Logitech HID++: lỗi I/O {}", e));
                return LogiOutcome::NotSupported;
            }
        }
    }

    if unreachable {
        LogiOutcome::Unreachable("thiết bị đang tắt hoặc ngủ".into())
    } else {
        LogiOutcome::NotSupported
    }
}

/// Đọc pin thiết bị Logitech từ các interface HID (cùng VID/PID)
pub fn read_logitech_battery(pid: u16, interfaces: &[&DiscoveredDevice]) -> LogiOutcome {
    let Some(long_dev) = interfaces.iter().copied().find(|d| is_hidpp_long(d)) else {
        log_debug(&format!(
            "Logitech HID++: PID {:04X} không có kênh long trong {} interface: {:?}",
            pid, interfaces.len(),
            interfaces.iter().map(|d| format!("{:04X}/{:04X}", d.usage_page, d.usage)).collect::<Vec<_>>()
        ));
        return LogiOutcome::NotSupported;
    };
    let short_dev = interfaces.iter().copied().find(|d| is_hidpp_short(d));
    let product = interfaces.iter().find_map(|d| d.product_string.as_deref());

    let candidates: Vec<u8> = if is_receiver(pid, product) {
        (1..=6).collect()
    } else {
        vec![DEV_IDX_DIRECT]
    };
    let cache_key = long_dev.path.to_lowercase();

    let run = || {
        let long = match SafeHidHandle::open_read_write(&long_dev.path_u16) {
            Ok(h) => h,
            Err(e) => {
                log_debug(&format!("Logitech HID++: không mở được kênh long: {}", e));
                return LogiOutcome::NotSupported;
            }
        };
        let short = short_dev.and_then(|d| {
            SafeHidHandle::open_read_write(&d.path_u16).ok().map(|h| (h, d.input_report_length as usize))
        });
        // Bắt đầu sw_id theo thời gian để khác với lần quét trước (nếu receiver còn gói cũ)
        let seed = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_millis()).unwrap_or(0) % 15) as u8;
        let ch = Channel { long, long_in_len: long_dev.input_report_length as usize, short, sw_id: Cell::new(seed) };
        probe_channel(&ch, &cache_key, &candidates)
    };

    // Khoá theo đường dẫn (luôn long trước short) để không đụng độ với luồng quét khác
    with_path_lock(&long_dev.path, || match short_dev {
        Some(s) => with_path_lock(&s.path, run),
        None => run(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_success_reply() {
        let resp = [0x11, 0x01, 0x05, 0x1A, 0x55, 0x08, 0x01, 0x00, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let p = parse_reply(&resp, 0x01, 0x05, 0x1A).unwrap().unwrap();
        assert_eq!(&p[..3], &[0x55, 0x08, 0x01]);
    }

    #[test]
    fn parses_hidpp20_and_hidpp10_errors() {
        let e20 = [0x11, 0x01, 0xFF, 0x05, 0x1A, 0x05, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(parse_reply(&e20, 0x01, 0x05, 0x1A), Some(Err(0x05)));
        let e10 = [0x10, 0x02, 0x8F, 0x00, 0x0A, 0x08, 0x00];
        assert_eq!(parse_reply(&e10, 0x02, 0x00, 0x0A), Some(Err(ERR10_UNKNOWN_DEVICE)));
    }

    #[test]
    fn ignores_unrelated_reports() {
        // Notification (sw_id = 0) hoặc khác device index → bỏ qua
        let notif = [0x11, 0x01, 0x05, 0x00, 0x40, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(parse_reply(&notif, 0x01, 0x05, 0x1A), None);
        let other_dev = [0x11, 0x02, 0x05, 0x1A, 0x40, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(parse_reply(&other_dev, 0x01, 0x05, 0x1A), None);
    }

    #[test]
    fn decodes_unified_battery() {
        let mut p = [0u8; 16];
        p[0] = 76; p[1] = 0x04; p[2] = 0; // 76%, đang dùng pin
        assert_eq!(decode_battery(FEATURE_UNIFIED_BATTERY, &p), Some((76, false, None, false)));
        p[2] = 1; // đang sạc
        assert_eq!(decode_battery(FEATURE_UNIFIED_BATTERY, &p).unwrap().1, true);
        let mut lv = [0u8; 16];
        lv[1] = 0x02; // chỉ báo mức "thấp"
        assert_eq!(decode_battery(FEATURE_UNIFIED_BATTERY, &lv).unwrap().0, 20);
    }

    #[test]
    fn decodes_battery_status_and_voltage() {
        let mut p = [0u8; 16];
        p[0] = 50; p[1] = 20; p[2] = 0;
        assert_eq!(decode_battery(FEATURE_BATTERY_STATUS, &p), Some((50, false, None, false)));
        p[2] = 6; // lỗi nhiệt → bỏ
        assert_eq!(decode_battery(FEATURE_BATTERY_STATUS, &p), None);

        let mut v = [0u8; 16];
        v[0..2].copy_from_slice(&3811u16.to_be_bytes());
        v[2] = 0x80;
        assert_eq!(decode_battery(FEATURE_BATTERY_VOLTAGE, &v), Some((50, true, Some(3811), true)));
    }

    #[test]
    fn voltage_curve_is_monotonic_and_bounded() {
        assert_eq!(voltage_to_percent(4300), 100);
        assert_eq!(voltage_to_percent(3400), 0);
        let mut last = 0;
        for mv in (3400..=4300).step_by(10) {
            let p = voltage_to_percent(mv);
            assert!(p >= last && p <= 100);
            last = p;
        }
    }

    #[test]
    fn receiver_detection() {
        assert!(is_receiver(0xC54D, None));
        assert!(is_receiver(0xC0FF, Some("USB Receiver")));
        assert!(!is_receiver(0xC08B, Some("G502 HERO Gaming Mouse")));
    }
}
