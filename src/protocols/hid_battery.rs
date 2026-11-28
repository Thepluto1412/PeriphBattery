// src/protocols/hid_battery.rs
// Đọc pin theo CHUẨN HID chung, không phụ thuộc hãng:
// - Generic Device Controls (page 0x06) / Battery Strength (usage 0x20)
// - Battery System (page 0x85) / AbsoluteStateOfCharge (0x65), RemainingCapacity (0x66), Charging (0x44)
// Thiết bị nào khai báo các usage này trong report descriptor đều đọc được, kể cả hãng lạ.

use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::Mutex;

use crate::debug_log::log_debug;
use crate::hid_util::{
    load_hid_lib, with_path_lock, DiscoveredDevice, HidLib, SafeHidHandle, HIDP_CAPS, HIDP_FEATURE,
    HIDP_INPUT, HIDP_STATUS_SUCCESS, HIDP_VALUE_CAPS,
};

const PAGE_GENERIC_DEVICE: u16 = 0x06;
const USAGE_BATTERY_STRENGTH: u16 = 0x20;
const PAGE_BATTERY_SYSTEM: u16 = 0x85;
const USAGE_ABS_STATE_OF_CHARGE: u16 = 0x65;
const USAGE_REMAINING_CAPACITY: u16 = 0x66;
const USAGE_CHARGING: u16 = 0x44;

/// Một usage giá trị (value usage) tìm thấy trong report descriptor
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValueUsage {
    pub report_type: i32,
    pub report_id: u8,
    pub usage_page: u16,
    pub usage: u16,
    pub link_collection: u16,
    pub logical_min: i32,
    pub logical_max: i32,
    pub bit_size: u16,
}

#[derive(Clone, Debug)]
struct BatteryUsageMap {
    level: ValueUsage,
    charging: Option<ValueUsage>,
}

/// Cache theo đường dẫn interface: Some(map) nếu có usage pin, None nếu đã kiểm tra là không có.
/// Tránh mở lại + phân tích descriptor của mọi interface ở mỗi lượt quét.
static USAGE_CACHE: Mutex<Option<HashMap<String, Option<BatteryUsageMap>>>> = Mutex::new(None);

/// Ưu tiên usage mức pin: % tuyệt đối > Battery Strength > dung lượng còn lại
fn level_priority(page: u16, usage: u16) -> Option<u8> {
    match (page, usage) {
        (PAGE_BATTERY_SYSTEM, USAGE_ABS_STATE_OF_CHARGE) => Some(0),
        (PAGE_GENERIC_DEVICE, USAGE_BATTERY_STRENGTH) => Some(1),
        (PAGE_BATTERY_SYSTEM, USAGE_REMAINING_CAPACITY) => Some(2),
        _ => None,
    }
}

fn caps_contains(c: &HIDP_VALUE_CAPS, usage: u16) -> bool {
    if c.is_range != 0 {
        c.usage_min <= usage && usage <= c.usage_max
    } else {
        c.usage_min == usage
    }
}

/// Chọn usage mức pin và usage sạc từ danh sách value caps
pub fn pick_battery_usages(caps: &[(i32, HIDP_VALUE_CAPS)]) -> Option<(ValueUsage, Option<ValueUsage>)> {
    let to_usage = |rt: i32, c: &HIDP_VALUE_CAPS, usage: u16| ValueUsage {
        report_type: rt,
        report_id: c.report_id,
        usage_page: c.usage_page,
        usage,
        link_collection: c.link_collection,
        logical_min: c.logical_min,
        logical_max: c.logical_max,
        bit_size: c.bit_size,
    };

    let mut best: Option<(u8, ValueUsage)> = None;
    let mut charging = None;
    for (rt, c) in caps {
        for usage in [USAGE_ABS_STATE_OF_CHARGE, USAGE_BATTERY_STRENGTH, USAGE_REMAINING_CAPACITY] {
            if let Some(prio) = level_priority(c.usage_page, usage) {
                if caps_contains(c, usage) {
                    // Feature report đọc chủ động được nên ưu tiên hơn Input khi cùng loại usage
                    let prio = prio * 2 + if *rt == HIDP_FEATURE { 0 } else { 1 };
                    if best.map_or(true, |(p, _)| prio < p) {
                        best = Some((prio, to_usage(*rt, c, usage)));
                    }
                }
            }
        }
        if charging.is_none() && c.usage_page == PAGE_BATTERY_SYSTEM && caps_contains(c, USAGE_CHARGING) {
            charging = Some(to_usage(*rt, c, USAGE_CHARGING));
        }
    }
    best.map(|(_, u)| (u, charging))
}

/// Quy đổi giá trị thô về % theo logical min/max của descriptor
pub fn scale_to_percent(raw: u32, u: &ValueUsage) -> Option<u8> {
    let (mut min, mut max) = (u.logical_min as i64, u.logical_max as i64);
    // Nhiều descriptor khai logical max âm/0 với trường unsigned (vd 8 bit: max = -1 nghĩa là 255)
    if max <= min {
        min = 0;
        max = if u.bit_size > 0 && u.bit_size < 32 { (1i64 << u.bit_size) - 1 } else { 255 };
    }
    let v = raw as i64;
    if v < min || v > max {
        return None;
    }
    let pct = (v - min) * 100 / (max - min);
    Some(pct.clamp(0, 100) as u8)
}

unsafe fn collect_value_caps(hid: &HidLib, preparsed: *mut c_void, caps: &HIDP_CAPS) -> Vec<(i32, HIDP_VALUE_CAPS)> {
    let mut out = Vec::new();
    let Some(get_value_caps) = hid.get_value_caps else { return out };
    for (rt, count) in [(HIDP_FEATURE, caps.number_feature_value_caps), (HIDP_INPUT, caps.number_input_value_caps)] {
        if count == 0 {
            continue;
        }
        let mut buf: Vec<HIDP_VALUE_CAPS> = vec![std::mem::zeroed(); count as usize];
        let mut len = count;
        if get_value_caps(rt, buf.as_mut_ptr(), &mut len, preparsed) == HIDP_STATUS_SUCCESS {
            buf.truncate(len as usize);
            out.extend(buf.into_iter().map(|c| (rt, c)));
        }
    }
    out
}

/// Gửi yêu cầu lấy report (Feature: HidD_GetFeature, Input: HidD_GetInputReport) rồi tách giá trị usage
unsafe fn read_usage_value(
    hid: &HidLib,
    handle: &SafeHidHandle,
    preparsed: *mut c_void,
    caps: &HIDP_CAPS,
    u: &ValueUsage,
) -> Option<u32> {
    let get_usage_value = hid.get_usage_value?;
    let len = if u.report_type == HIDP_FEATURE {
        caps.feature_report_byte_length
    } else {
        caps.input_report_byte_length
    } as usize;
    if len == 0 {
        return None;
    }
    let mut buf = vec![0u8; len];
    buf[0] = u.report_id;
    let ok = if u.report_type == HIDP_FEATURE {
        (hid.get_feature)(handle.handle, buf.as_mut_ptr() as *mut c_void, len as u32) != 0
    } else {
        match hid.get_input_report {
            Some(f) => f(handle.handle, buf.as_mut_ptr() as *mut c_void, len as u32) != 0,
            None => false,
        }
    };
    if !ok {
        return None;
    }
    let mut value = 0u32;
    let st = get_usage_value(
        u.report_type,
        u.usage_page,
        u.link_collection,
        u.usage,
        &mut value,
        preparsed,
        buf.as_mut_ptr(),
        len as u32,
    );
    if st == HIDP_STATUS_SUCCESS { Some(value) } else { None }
}

/// Đọc pin chuẩn HID trên 1 interface. Trả (phần trăm, đang sạc).
fn read_interface(hid: &HidLib, dev: &DiscoveredDevice) -> Option<(u8, bool)> {
    let key = dev.path.to_lowercase();
    let cached = {
        let mut g = USAGE_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        g.get_or_insert_with(HashMap::new).get(&key).cloned()
    };
    // Đã biết interface này không có usage pin → bỏ qua, không mở lại
    if let Some(None) = cached {
        return None;
    }

    with_path_lock(&dev.path, || unsafe {
        let handle = SafeHidHandle::open_sync(&dev.path_u16).ok()?;
        let mut preparsed: *mut c_void = null_mut();
        if (hid.get_preparsed_data)(handle.handle, &mut preparsed) == 0 {
            return None;
        }
        let mut caps: HIDP_CAPS = std::mem::zeroed();
        let result = if (hid.get_caps)(preparsed, &mut caps) == HIDP_STATUS_SUCCESS {
            let map = match cached {
                Some(Some(m)) => Some(m),
                _ => {
                    let all = collect_value_caps(hid, preparsed, &caps);
                    let m = pick_battery_usages(&all).map(|(level, charging)| BatteryUsageMap { level, charging });
                    let mut g = USAGE_CACHE.lock().unwrap_or_else(|e| e.into_inner());
                    g.get_or_insert_with(HashMap::new).insert(key.clone(), m.clone());
                    if let Some(ref m) = m {
                        log_debug(&format!("HID chuẩn: {} có usage pin {:?}", dev.path, m.level));
                    }
                    m
                }
            };
            map.and_then(|m| {
                let raw = read_usage_value(hid, &handle, preparsed, &caps, &m.level)?;
                let pct = scale_to_percent(raw, &m.level)?;
                let charging = m
                    .charging
                    .and_then(|c| read_usage_value(hid, &handle, preparsed, &caps, &c))
                    .map(|v| v != 0)
                    .unwrap_or(false);
                Some((pct, charging))
            })
        } else {
            None
        };
        (hid.free_preparsed_data)(preparsed);
        result
    })
}

/// Thử đọc pin chuẩn HID trên tất cả interface của một thiết bị (cùng VID/PID)
pub fn read_standard_hid_battery(interfaces: &[&DiscoveredDevice]) -> Option<(u8, bool)> {
    let hid = load_hid_lib().ok()?;
    if hid.get_value_caps.is_none() || hid.get_usage_value.is_none() {
        return None;
    }
    interfaces.iter().find_map(|dev| read_interface(&hid, dev))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps(page: u16, usage: u16, min: i32, max: i32, bits: u16) -> HIDP_VALUE_CAPS {
        let mut c: HIDP_VALUE_CAPS = unsafe { std::mem::zeroed() };
        c.usage_page = page;
        c.usage_min = usage;
        c.logical_min = min;
        c.logical_max = max;
        c.bit_size = bits;
        c.report_id = 3;
        c
    }

    /// Chạy thật trên máy: `cargo test --lib live_scan_all_interfaces -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_scan_all_interfaces() {
        let devs = crate::hid_util::enumerate_all_hid_devices().expect("liệt kê HID");
        let start = std::time::Instant::now();
        for d in &devs {
            let r = read_standard_hid_battery(&[d]);
            println!("{:04X}:{:04X} up={:04X} u={:04X} -> {:?}", d.vid, d.pid, d.usage_page, d.usage, r);
        }
        println!("{} interface, {:?}", devs.len(), start.elapsed());
        // Lượt 2 phải nhanh nhờ cache "không có usage pin"
        let start2 = std::time::Instant::now();
        for d in &devs {
            let _ = read_standard_hid_battery(&[d]);
        }
        println!("lượt 2: {:?}", start2.elapsed());
    }

    #[test]
    fn value_caps_struct_matches_windows_layout() {
        assert_eq!(std::mem::size_of::<HIDP_VALUE_CAPS>(), 72);
    }

    #[test]
    fn picks_battery_strength_and_charging() {
        let list = vec![
            (HIDP_INPUT, caps(0x01, 0x30, -127, 127, 8)), // trục X chuột – không liên quan
            (HIDP_INPUT, caps(PAGE_GENERIC_DEVICE, USAGE_BATTERY_STRENGTH, 0, 100, 8)),
            (HIDP_FEATURE, caps(PAGE_BATTERY_SYSTEM, USAGE_CHARGING, 0, 1, 1)),
        ];
        let (level, charging) = pick_battery_usages(&list).expect("phải tìm thấy usage pin");
        assert_eq!((level.usage_page, level.usage), (PAGE_GENERIC_DEVICE, USAGE_BATTERY_STRENGTH));
        assert_eq!(charging.map(|c| c.usage), Some(USAGE_CHARGING));
    }

    #[test]
    fn prefers_absolute_state_of_charge() {
        let list = vec![
            (HIDP_INPUT, caps(PAGE_GENERIC_DEVICE, USAGE_BATTERY_STRENGTH, 0, 100, 8)),
            (HIDP_FEATURE, caps(PAGE_BATTERY_SYSTEM, USAGE_ABS_STATE_OF_CHARGE, 0, 100, 8)),
        ];
        let (level, _) = pick_battery_usages(&list).unwrap();
        assert_eq!(level.usage, USAGE_ABS_STATE_OF_CHARGE);
    }

    #[test]
    fn no_battery_usage_returns_none() {
        let list = vec![(HIDP_INPUT, caps(0x01, 0x30, -127, 127, 8))];
        assert!(pick_battery_usages(&list).is_none());
    }

    #[test]
    fn scales_by_logical_range() {
        let u = |min, max, bits| ValueUsage {
            report_type: HIDP_INPUT, report_id: 0, usage_page: 6, usage: 0x20,
            link_collection: 0, logical_min: min, logical_max: max, bit_size: bits,
        };
        assert_eq!(scale_to_percent(80, &u(0, 100, 8)), Some(80));
        assert_eq!(scale_to_percent(255, &u(0, 255, 8)), Some(100));
        assert_eq!(scale_to_percent(128, &u(0, -1, 8)), Some(50)); // max âm → coi như 0..255
        assert_eq!(scale_to_percent(150, &u(0, 100, 8)), None);    // ngoài phạm vi → bỏ
    }
}
