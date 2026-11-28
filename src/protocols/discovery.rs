// src/protocols/discovery.rs
// Tự động nhận diện thiết bị ngoại vi, quét các giao thức pin và phân loại thứ tự

use std::collections::{HashMap, HashSet};
use crate::hid_util::DiscoveredDevice;
use crate::protocols::atk_x1::{AtkX1DongleTransport, AtkX1WiredTransport};
use crate::protocols::bt_battery::BtDeviceInfo;
use crate::protocols::cmedia::{read_cmedia_battery, CmOutcome};
use crate::protocols::hid_battery::read_standard_hid_battery;
use crate::protocols::logitech::{read_logitech_battery, LogiOutcome, LOGITECH_VID};
use crate::protocols::steelseries::{is_nova_pro, read_nova_pro_battery, NovaOutcome};
use crate::protocols::ds4::{Ds4BtTransport, Ds4WiredTransport};
use crate::protocols::l30_pro::{L30ProBtTransport, L30ProDongleTransport};
use crate::protocols::{DeviceTransport, ScanContext, ScannedDevice, TransportState};
use crate::types::{current_epoch_secs, BatteryReading, BatterySource, ConnectionType};
use crate::ui::device_icon::DeviceKind;

/// Tra cứu tên hãng sản xuất từ Vendor ID (VID) phổ biến
pub fn lookup_vendor_name(vid: u16) -> &'static str {
    match vid {
        0x046D => "Logitech",
        0x1532 => "Razer",
        0x1038 => "SteelSeries",
        0x1B1C => "Corsair",
        0x054C => "Sony",
        0x045E => "Microsoft",
        0x373B => "ATK / VGN",
        0x0D8C => "Attack Shark",
        0x0C45 => "Sonix",
        0x258A => "SinoWealth",
        0x3434 => "Keychron",
        0x04B4 => "Cypress",
        0x0951 | 0x03F0 => "HyperX",
        0x28DE => "Valve",
        0x24C6 => "PowerA",
        0x0F0D => "Hori",
        0x2DC8 => "8BitDo",
        0x0E6F => "PDP",
        0x1235 => "Focusrite",
        0x17EF => "Lenovo",
        0x413C => "Dell",
        0x04F2 => "Chicony",
        0x04D9 => "Holtek",
        0x1BCF => "Sunplus",
        0x2717 => "Xiaomi",
        0x0461 => "Primax",
        0x057E => "Nintendo",
        0x0B05 => "ASUS",
        0x320F => "Glorious",
        0x2F24 => "Fantech",
        0x0A5C => "Broadcom",
        _ => "Ngoại vi chuẩn HID",
    }
}

/// Kiểm tra xem thiết bị có phải linh kiện nội bộ laptop / hệ thống cần bỏ qua không
pub fn is_internal_system_device(path: &str, vid: u16, _pid: u16) -> bool {
    let upper = path.to_uppercase();
    // Touchpad laptop (ELAN, Synaptics, ALPS)
    if upper.contains("ELAN") || upper.contains("SYNAPTICS") || upper.contains("ALPS") {
        return true;
    }
    // ACPI / Motherboard sensors
    if upper.contains("ACPI") || upper.contains("10251229") {
        return true;
    }
    // Virtual devices
    if upper.contains("ROOT\\") || upper.contains("SWD\\") || upper.contains("VBOX") {
        return true;
    }
    // Card Bluetooth gắn trong máy (Realtek / Intel / MediaTek)
    if vid == 0x0BDA || vid == 0x8087 || vid == 0x0489 {
        return true;
    }
    // Bluetooth system enumerator
    if upper.contains("BTH\\MS_") || upper.contains("ROOT_HUB") {
        return true;
    }
    false
}

/// Ghép một thiết bị HID Bluetooth với đúng mục trong danh sách Bluetooth của Windows.
/// Chỉ khớp theo MAC có trong đường dẫn HID (BLE) hoặc tên trùng product string,
/// KHÔNG khớp theo từ khoá loại thiết bị (tránh lấy nhầm pin của thiết bị Bluetooth khác).
pub fn match_bt_device_for_hid<'a>(
    interfaces: &[&DiscoveredDevice],
    product: Option<&str>,
    bt_devices: &'a [BtDeviceInfo],
) -> Option<&'a BtDeviceInfo> {
    let paths: Vec<String> = interfaces.iter().map(|d| d.path.to_uppercase()).collect();
    let product_upper = product.map(|p| p.trim().to_uppercase()).filter(|p| p.len() >= 4);

    let score = |bt: &BtDeviceInfo| -> Option<u8> {
        let mac = bt.mac.to_uppercase();
        if mac.len() == 12 && paths.iter().any(|p| p.contains(&mac)) {
            return Some(0);
        }
        let name = bt.name.trim().to_uppercase();
        match &product_upper {
            Some(p) if name == *p => Some(1),
            Some(p) if name.starts_with(p.as_str()) => Some(2),
            _ => None,
        }
    };

    bt_devices
        .iter()
        .filter(|bt| bt.is_connected)
        .filter_map(|bt| score(bt).map(|s| (s, bt.battery_percent.is_none(), bt)))
        .min_by_key(|(s, no_bat, _)| (*s, *no_bat))
        .map(|(_, _, bt)| bt)
}

fn bt_key(bt: &BtDeviceInfo) -> String {
    if bt.mac.is_empty() { format!("NAME:{}", bt.name.to_uppercase()) } else { bt.mac.to_uppercase() }
}

/// Thông tin thiết bị mà giao thức đọc được (vd tên/loại thật của chuột phía sau receiver Logitech)
#[derive(Default)]
struct DeviceHints {
    name: Option<String>,
    kind: Option<DeviceKind>,
    /// Kiểu kết nối suy ra từ giao thức (vd thiết bị báo đang chạy bằng pin thì không thể là cáp USB)
    connection: Option<ConnectionType>,
}

fn connection_label(connection: ConnectionType) -> &'static str {
    match connection {
        ConnectionType::Wired => "Cáp USB",
        ConnectionType::Dongle24G => "Dongle 2.4G",
        ConnectionType::Bluetooth => "Bluetooth",
    }
}

/// Giao thức pin C-Media XearONE (report 0x55). None nếu thiết bị không dùng giao thức này.
fn probe_cmedia(
    interfaces: &[&DiscoveredDevice],
    cache_key: &str,
    connection: ConnectionType,
    hints: &mut DeviceHints,
) -> Option<(Option<BatteryReading>, String)> {
    match read_cmedia_battery(interfaces) {
        CmOutcome::Live { percent, charging, on_battery } => {
            hints.kind = Some(DeviceKind::Headset);
            // Đang chạy bằng pin thì không thể đang được cấp nguồn qua cáp → đi qua dongle không dây
            let conn = if on_battery && connection == ConnectionType::Wired {
                ConnectionType::Dongle24G
            } else {
                connection
            };
            if conn != connection {
                hints.connection = Some(conn);
            }
            crate::config::save_cached_battery(cache_key, percent, current_epoch_secs());
            let r = BatteryReading {
                percent,
                charging,
                voltage_mv: None,
                source: BatterySource::Direct,
                measured_at: current_epoch_secs(),
            };
            let chg = if charging { " (Đang sạc ⚡)" } else { "" };
            Some((Some(r), format!("{}%{} ({})", percent, chg, connection_label(conn))))
        }
        CmOutcome::Disconnected => {
            // Thiết bị khẳng định qua giao thức C-Media là tai nghe đang tắt / mất kết nối
            hints.kind = Some(DeviceKind::Headset);
            if let Some((r, st)) = cached_reading(cache_key, cache_key, "Tai nghe tắt") {
                return Some((Some(r), st));
            }
            Some((None, format!("{} (tai nghe đang tắt)", connection_label(connection))))
        }
        CmOutcome::NoReply => {
            // Chỉ coi là tai nghe C-Media không phản hồi nếu thiết bị TỪNG trả lời giao thức này (có số đã lưu);
            // nếu chưa từng, để các bước sau xử lý như thiết bị thường.
            let (r, st) = cached_reading(cache_key, cache_key, "Lưu")?;
            hints.kind = Some(DeviceKind::Headset);
            Some((Some(r), st))
        }
        CmOutcome::NotSupported => None,
    }
}

fn cached_reading(key: &str, legacy: &str, prefix: &str) -> Option<(BatteryReading, String)> {
    let (pct, ts) = crate::config::load_cached_battery_or_legacy(key, legacy)?;
    let r = BatteryReading {
        percent: pct,
        charging: false,
        voltage_mv: None,
        source: BatterySource::Cached,
        measured_at: ts,
    };
    let st = format!("{}% ({} - {})", pct, prefix, r.format_age());
    Some((r, st))
}

/// Tự động quét các giao thức pin theo ưu tiên Có dây > Dongle > Bluetooth
fn probe_auto_battery_protocols(
    vid: u16,
    pid: u16,
    interfaces: &[&DiscoveredDevice],
    connection: ConnectionType,
    matched_bt: Option<&BtDeviceInfo>,
    hints: &mut DeviceHints,
    ctx: &ScanContext,
) -> (Option<BatteryReading>, String) {
    // 1. Giao thức ATK X1 / VGN
    if vid == 0x373B {
        let mut wired = AtkX1WiredTransport::new();
        if let TransportState::Live(info) = wired.probe(ctx) {
            crate::config::save_cached_battery(crate::config::CACHE_KEY_ATK_X1, info.percentage, info.measured_at);
            let mv_str = info.voltage_mv.map(|m| format!(" / {}mV", m)).unwrap_or_default();
            return (
                Some(info.to_reading()),
                format!("{}%{} (Cáp USB)", info.percentage, mv_str),
            );
        }
        let mut dongle = AtkX1DongleTransport::new();
        match dongle.probe(ctx) {
            TransportState::Live(info) => {
                crate::config::save_cached_battery(crate::config::CACHE_KEY_ATK_X1, info.percentage, info.measured_at);
                let mv_str = info.voltage_mv.map(|m| format!(" / {}mV", m)).unwrap_or_default();
                return (
                    Some(info.to_reading()),
                    format!("{}%{} (Dongle 2.4G)", info.percentage, mv_str),
                );
            }
            TransportState::PresentNoBattery(reason) => {
                if let Some((cached_pct, cached_ts)) = crate::config::load_cached_battery_or_legacy(crate::config::CACHE_KEY_ATK_X1, "mouse") {
                    let r = BatteryReading {
                        percent: cached_pct,
                        charging: false,
                        voltage_mv: None,
                        source: BatterySource::Cached,
                        measured_at: cached_ts,
                    };
                    let st = if reason.contains("ngủ") || reason.contains("tạm nghỉ") || reason.contains("Sleep") {
                        format!("{}% (Chuột tạm nghỉ - {})", cached_pct, r.format_age())
                    } else {
                        format!("{}% (Lưu - {})", cached_pct, r.format_age())
                    };
                    return (Some(r), st);
                }
                return (None, reason);
            }
            _ => {}
        }
    }

    // 2. Giao thức Sony DualShock 4 (ưu tiên Cáp USB > Bluetooth)
    if vid == 0x054C {
        let mut wired = Ds4WiredTransport::new();
        if let TransportState::Live(info) = wired.probe(ctx) {
            let chg = if info.is_charging { " (Đang sạc ⚡)" } else { "" };
            return (Some(info.to_reading()), format!("{}%{} (Cáp USB)", info.percentage, chg));
        }
        let mut bt = Ds4BtTransport::new();
        if let TransportState::Live(info) = bt.probe(ctx) {
            let chg = if info.is_charging { " (Đang sạc ⚡)" } else { "" };
            return (Some(info.to_reading()), format!("{}%{} (Bluetooth)", info.percentage, chg));
        }
    }

    // 3. Giao thức Tai nghe L30 Pro:
    // Kiểm tra Bluetooth Live trước; nếu đang dùng Dongle thì L30ProDongleTransport
    // KHÔNG trả Live, mà tầng trên lấy số đã lưu (source=Cached) kèm tuổi dữ liệu.
    if vid == 0x0D8C && pid == 0x0370 {
        let mut bt = L30ProBtTransport::new();
        if let TransportState::Live(info) = bt.probe(ctx) {
            crate::config::save_cached_battery(crate::config::CACHE_KEY_L30_PRO, info.percentage, info.measured_at);
            return (Some(info.to_reading()), format!("{}% (Bluetooth)", info.percentage));
        }
        // Lô dongle có report 0x55 (giao thức pin C-Media) thì đọc trực tiếp được;
        // lô hiện tại chỉ có ED/FD nên bước này bỏ qua ngay mà không gửi gì.
        if let Some((Some(r), st)) = probe_cmedia(interfaces, crate::config::CACHE_KEY_L30_PRO, connection, hints) {
            if r.source == BatterySource::Direct {
                return (Some(r), st);
            }
        }
        let mut dongle = L30ProDongleTransport::new();
        if let TransportState::PresentNoBattery(reason) = dongle.probe(ctx) {
            if let Some((cached_pct, cached_ts)) = crate::config::load_cached_battery_or_legacy(crate::config::CACHE_KEY_L30_PRO, "headset") {
                let r = BatteryReading {
                    percent: cached_pct,
                    charging: false,
                    voltage_mv: None,
                    source: BatterySource::Cached,
                    measured_at: cached_ts,
                };
                let age_str = r.format_age();
                return (Some(r), format!("{}% (Lưu - {})", cached_pct, age_str));
            }
            return (None, reason);
        }
    }

    let conn_label = connection_label(connection);

    // 3b. SteelSeries Arctis Nova Pro Wireless (qua base station)
    if is_nova_pro(vid, pid) {
        let cache_key = format!("steelseries_{:04X}_{:04X}", vid, pid);
        match read_nova_pro_battery(interfaces) {
            NovaOutcome::Live(s) => {
                crate::config::save_cached_battery(&cache_key, s.percent, current_epoch_secs());
                let r = BatteryReading {
                    percent: s.percent,
                    charging: s.charging,
                    voltage_mv: None,
                    source: BatterySource::Direct,
                    measured_at: current_epoch_secs(),
                };
                let chg = if s.charging { " (Đang sạc ⚡)" } else { "" };
                let spare = s.spare_percent.map(|p| format!(", pin dự phòng {}%", p)).unwrap_or_default();
                return (Some(r), format!("{}%{} ({}{})", s.percent, chg, conn_label, spare));
            }
            NovaOutcome::Offline => {
                if let Some((r, st)) = cached_reading(&cache_key, &cache_key, "Tai nghe tắt") {
                    return (Some(r), st);
                }
                return (None, format!("{} (tai nghe đang tắt)", conn_label));
            }
            NovaOutcome::NotSupported => {}
        }
    }

    // 4. Logitech HID++ 2.0 (receiver Lightspeed / Unifying / Bolt, cáp, BLE)
    if vid == LOGITECH_VID {
        let cache_key = format!("logi_{:04X}_{:04X}", vid, pid);
        match read_logitech_battery(pid, interfaces) {
            LogiOutcome::Live(b) => {
                hints.name = b.name.clone();
                hints.kind = b.kind;
                crate::config::save_cached_battery(&cache_key, b.percent, current_epoch_secs());
                if b.name.is_some() || b.kind.is_some() {
                    let kind_str = b.kind.map(|k| format!("{:?}", k));
                    crate::config::save_device_info(&cache_key, b.name.as_deref(), kind_str.as_deref());
                }
                let r = BatteryReading {
                    percent: b.percent,
                    charging: b.charging,
                    voltage_mv: b.voltage_mv,
                    source: if b.estimated { BatterySource::Estimated } else { BatterySource::Direct },
                    measured_at: current_epoch_secs(),
                };
                let chg = if b.charging { " (Đang sạc ⚡)" } else { "" };
                let mv_str = b.voltage_mv.map(|m| format!(" / {}mV", m)).unwrap_or_default();
                return (Some(r), format!("{}%{}{} ({})", b.percent, mv_str, chg, conn_label));
            }
            outcome => {
                // Receiver Lightspeed trả "vị trí trống" (0x08) khi chuột đã ghép đang TẮT, nên
                // NotSupported cũng có thể là chuột tắt: nếu đã từng lưu tên thiết bị → coi là đang tắt.
                let saved_info = crate::config::load_device_info(&cache_key);
                let reason = match outcome {
                    LogiOutcome::Unreachable(reason) => Some(reason),
                    _ if saved_info.is_some() => Some("thiết bị đang tắt hoặc ngủ".to_string()),
                    _ => None,
                };
                if let Some(reason) = reason {
                    // Vẫn hiện tên/loại thật đã lưu thay vì "USB Receiver"
                    if let Some((name, kind)) = saved_info {
                        hints.name = name;
                        hints.kind = kind.as_deref().map(DeviceKind::from_str_lossy);
                    }
                    if let Some((r, st)) = cached_reading(&cache_key, &cache_key, "Lưu") {
                        return (Some(r), st);
                    }
                    return (None, format!("{} ({})", conn_label, reason));
                }
            }
        }
    }

    // 4b. Giao thức pin C-Media XearONE (report 0x55) – tai nghe dùng chip/phần mềm C-Media, mọi hãng
    let cmedia_key = format!("cmedia_{:04X}_{:04X}", vid, pid);
    if let Some(result) = probe_cmedia(interfaces, &cmedia_key, connection, hints) {
        return result;
    }

    // 5. Chuẩn HID chung (Battery Strength / Battery System) – áp dụng cho mọi hãng
    if let Some((pct, charging)) = read_standard_hid_battery(interfaces) {
        let r = BatteryReading {
            percent: pct,
            charging,
            voltage_mv: None,
            source: BatterySource::Direct,
            measured_at: current_epoch_secs(),
        };
        let chg = if charging { " (Đang sạc ⚡)" } else { "" };
        return (Some(r), format!("{}%{} ({})", pct, chg, conn_label));
    }

    // 6. Pin do Windows báo cho ĐÚNG thiết bị Bluetooth này (đã ghép theo MAC/tên ở tầng trên)
    if let Some(pct) = matched_bt.and_then(|bt| bt.battery_percent) {
        let r = BatteryReading {
            percent: pct,
            charging: false,
            voltage_mv: None,
            source: BatterySource::WindowsPnp,
            measured_at: current_epoch_secs(),
        };
        return (Some(r), format!("{}% (Bluetooth)", pct));
    }

    // 7. Nếu kết nối bằng Cáp USB trực tiếp và không phát hiện pin -> Cấp nguồn liên tục ⚡
    if connection == ConnectionType::Wired {
        return (None, "Cáp USB (Cấp nguồn trực tiếp ⚡)".to_string());
    }

    // 8. Mặc định cho Dongle 2.4G hoặc Bluetooth chưa đọc được pin
    if connection == ConnectionType::Dongle24G {
        (None, "Dongle 2.4G (Đang kết nối)".to_string())
    } else {
        (None, "Bluetooth (Đang kết nối)".to_string())
    }
}

/// Tự động quét toàn bộ thiết bị ngoại vi vật lý đang cắm trên máy và nạp vào danh sách hàng chờ
pub fn auto_discover_all_peripherals(ctx: &ScanContext) -> Vec<ScannedDevice> {
    let mut scanned_list: Vec<ScannedDevice> = Vec::new();
    let mut processed_keys: HashSet<(u16, u16)> = HashSet::new();
    // Thiết bị Bluetooth đã được ghép với một thiết bị HID ở bước 1 → không liệt kê lại ở bước 2
    let mut consumed_bt: HashSet<String> = HashSet::new();

    let cfg = crate::config::AppConfig::load();

    // 1. Gom nhóm các interface HID theo (VID, PID)
    let mut hid_groups: HashMap<(u16, u16), Vec<&DiscoveredDevice>> = HashMap::new();
    for dev in &ctx.hid_devices {
        if dev.vid == 0 || dev.pid == 0 {
            continue;
        }
        if is_internal_system_device(&dev.path, dev.vid, dev.pid) {
            continue;
        }
        hid_groups.entry((dev.vid, dev.pid)).or_default().push(dev);
    }

    for ((vid, pid), interfaces) in hid_groups {
        processed_keys.insert((vid, pid));

        let id = format!("{:04X}_{:04X}", vid, pid);

        let mut product_name = None;
        let mut mfg_name = None;
        let mut is_mouse = false;
        let mut is_keyboard = false;
        let mut is_gamepad = false;
        let mut is_headset = false;
        let mut is_bluetooth = false;
        let mut is_dongle = false;

        for iface in &interfaces {
            if product_name.is_none() && iface.product_string.is_some() {
                product_name = iface.product_string.clone();
            }
            if mfg_name.is_none() && iface.manufacturer_string.is_some() {
                mfg_name = iface.manufacturer_string.clone();
            }

            match (iface.usage_page, iface.usage) {
                (0x01, 0x02) | (0x01, 0x01) => is_mouse = true,
                (0x01, 0x06) | (0x01, 0x07) => is_keyboard = true,
                (0x01, 0x04) | (0x01, 0x05) => is_gamepad = true,
                (0x0B, _) | (0x0C, 0x01) => {
                    let p = iface.path.to_uppercase();
                    if p.contains("AUDIO") || p.contains("HEADSET") || p.contains("L30") {
                        is_headset = true;
                    }
                }
                _ => {}
            }

            let path_upper = iface.path.to_uppercase();
            if path_upper.contains("BTH") || path_upper.contains("{00001124") {
                is_bluetooth = true;
            }
            if (vid == 0x373B && pid == 0x10C9) || (vid == 0x0D8C && pid == 0x0370) || (vid == 0x046D && pid == 0xC54D) || (vid == 0x1038 && pid == 0x12E0) {
                is_dongle = true;
            }
        }

        let vendor = mfg_name.unwrap_or_else(|| lookup_vendor_name(vid).to_string());
        let product_name_raw = product_name.clone();
        let default_model = product_name.unwrap_or_else(|| {
            if vid == 0x373B && (pid == 0x10C9 || pid == 0x1106) {
                "Chuột ATK X1".to_string()
            } else if vid == 0x0D8C && pid == 0x0370 {
                "Tai nghe L30 Pro".to_string()
            } else if vid == 0x054C && (pid == 0x09CC || pid == 0x05C4) {
                "Tay cầm DualShock 4".to_string()
            } else {
                format!("{} ({:04X}:{:04X})", vendor, vid, pid)
            }
        });

        let model_upper = default_model.to_uppercase();
        if model_upper.contains("RECEIVER") || model_upper.contains("DONGLE") || model_upper.contains("WIRELESS") {
            is_dongle = true;
        }
        if model_upper.contains("MOUSE") || model_upper.contains("CHUỘT") || (vid == 0x373B) {
            is_mouse = true;
        }
        if model_upper.contains("KEYBOARD") || model_upper.contains("BÀN PHÍM") || (vid == 0x0C45 && pid == 0x760A) {
            is_keyboard = true;
        }
        if model_upper.contains("CONTROLLER") || model_upper.contains("GAMEPAD") || (vid == 0x054C) {
            is_gamepad = true;
        }
        if model_upper.contains("HEADSET") || model_upper.contains("HEADPHONE") || model_upper.contains("TAI NGHE") || (vid == 0x0D8C && pid == 0x0370) {
            is_headset = true;
        }

        // Ưu tiên phân loại: Chuột (0) -> Tai nghe (1) -> Bàn phím (2) -> Tay cầm (3)
        let mut kind = if is_mouse {
            DeviceKind::Mouse
        } else if is_headset {
            DeviceKind::Headset
        } else if is_keyboard {
            DeviceKind::Keyboard
        } else if is_gamepad {
            DeviceKind::Gamepad
        } else {
            DeviceKind::Mouse
        };

        let mut connection = if is_bluetooth {
            ConnectionType::Bluetooth
        } else if is_dongle {
            ConnectionType::Dongle24G
        } else {
            ConnectionType::Wired
        };

        // Chỉ thiết bị HID đi qua Bluetooth mới được ghép với danh sách Bluetooth của Windows
        let matched_bt = if connection == ConnectionType::Bluetooth {
            match_bt_device_for_hid(&interfaces, product_name_raw.as_deref(), &ctx.bt_devices)
        } else {
            None
        };
        if let Some(bt) = matched_bt {
            consumed_bt.insert(bt_key(bt));
        }

        // Tự động quét các giao thức pin (Yêu cầu 4)
        let mut hints = DeviceHints::default();
        let (reading, status_text) =
            probe_auto_battery_protocols(vid, pid, &interfaces, connection, matched_bt, &mut hints, ctx);

        // Tên/loại thật do giao thức báo (vd chuột phía sau receiver) thay cho "USB Receiver"
        let mut display_name = match hints.name {
            Some(n) => n,
            None => default_model,
        };
        if let Some(k) = hints.kind {
            kind = k;
        }
        if let Some(c) = hints.connection {
            connection = c;
        }

        // Áp dụng tùy chỉnh sửa thông tin của người dùng nếu có (Yêu cầu 5) – luôn ưu tiên cao nhất
        let mut is_enabled = cfg.is_device_enabled(&id);
        if let Some(setting) = cfg.get_device_setting(&id) {
            if let Some(custom_name) = &setting.custom_name {
                display_name = custom_name.clone();
            }
            if let Some(custom_kind_str) = &setting.custom_kind {
                kind = DeviceKind::from_str_lossy(custom_kind_str);
            }
            if let Some(custom_conn_str) = &setting.custom_conn {
                if custom_conn_str.contains("Dongle") {
                    connection = ConnectionType::Dongle24G;
                } else if custom_conn_str.contains("Bluetooth") {
                    connection = ConnectionType::Bluetooth;
                } else if custom_conn_str.contains("Cáp") || custom_conn_str.contains("Wired") {
                    connection = ConnectionType::Wired;
                }
            }
            is_enabled = setting.enabled;
        }

        let pct = reading.as_ref().map(|r| r.percent);
        // Không có số pin thì không coi là "đang sạc"; tray tự vẽ tia sét "cấp nguồn trực tiếp"
        // cho thiết bị cáp USB không có pin (xem tray::icon_charging_state).
        let charging = reading.as_ref().map(|r| r.charging).unwrap_or(false);

        scanned_list.push(ScannedDevice {
            id,
            name: display_name,
            vendor,
            kind,
            is_connected: true,
            status_text,
            percentage: pct,
            is_charging: charging,
            reading,
            connection_type: Some(connection),
            vid_pid: Some((vid, pid)),
            last_updated: ctx.timestamp_str.clone(),
            is_enabled,
        });
    }

    // 2. Phân tích các thiết bị Bluetooth từ Windows Bluetooth Stack
    for bt in &ctx.bt_devices {
        if !bt.is_connected {
            continue;
        }
        let name_upper = bt.name.to_uppercase();
        if name_upper.contains("BLUETOOTH ENUMERATOR") || name_upper.contains("RADIO") {
            continue;
        }

        let id = if !bt.mac.is_empty() {
            format!("BT_{}", bt.mac.replace(':', ""))
        } else {
            format!("BT_{}", bt.name.replace(' ', "_"))
        };

        // Tránh trùng lặp nếu HID ở trên đã phát hiện (và đã ghép) qua Bluetooth HID
        if consumed_bt.contains(&bt_key(bt))
            || scanned_list.iter().any(|d| d.id == id || d.name.eq_ignore_ascii_case(&bt.name))
        {
            continue;
        }

        let is_audio = name_upper.contains("AVRCP") || name_upper.contains("AUDIO") || name_upper.contains("HEADSET") || name_upper.contains("L30") || name_upper.contains("AIRPODS");
        let is_kb = name_upper.contains("KEYBOARD") || name_upper.contains("BÀN PHÍM");
        let is_mouse = name_upper.contains("MOUSE") || name_upper.contains("CHUỘT");
        let is_gamepad = name_upper.contains("CONTROLLER") || name_upper.contains("GAMEPAD") || name_upper.contains("DUALSHOCK");

        let mut kind = if is_mouse {
            DeviceKind::Mouse
        } else if is_audio {
            DeviceKind::Headset
        } else if is_kb {
            DeviceKind::Keyboard
        } else if is_gamepad {
            DeviceKind::Gamepad
        } else {
            DeviceKind::Headset
        };

        let mut display_name = bt.name.clone();
        let connection = ConnectionType::Bluetooth;
        let mut is_enabled = cfg.is_device_enabled(&id);

        if let Some(setting) = cfg.get_device_setting(&id) {
            if let Some(custom_name) = &setting.custom_name {
                display_name = custom_name.clone();
            }
            if let Some(custom_kind_str) = &setting.custom_kind {
                kind = DeviceKind::from_str_lossy(custom_kind_str);
            }
            is_enabled = setting.enabled;
        }

        let (reading, status_text) = if let Some(p) = bt.battery_percent {
            let now = current_epoch_secs();
            if name_upper.contains("L30") {
                crate::config::save_cached_battery(crate::config::CACHE_KEY_L30_PRO, p, now);
            }
            let r = BatteryReading {
                percent: p,
                charging: false,
                voltage_mv: None,
                source: BatterySource::WindowsPnp,
                measured_at: now,
            };
            (Some(r), format!("{}% (Bluetooth)", p))
        } else {
            (None, "Bluetooth (Đang kết nối)".to_string())
        };
        let pct = reading.as_ref().map(|r| r.percent);

        scanned_list.push(ScannedDevice {
            id,
            name: display_name,
            vendor: "Bluetooth".to_string(),
            kind,
            is_connected: true,
            status_text,
            percentage: pct,
            is_charging: false,
            reading,
            connection_type: Some(connection),
            vid_pid: None,
            last_updated: ctx.timestamp_str.clone(),
            is_enabled,
        });
    }

    // 3. Sắp xếp danh sách thiết bị theo Yêu cầu 7:
    // Thứ tự hiển thị: 0. Chuột -> 1. Tai nghe -> 2. Bàn phím -> 3. Tay cầm
    scanned_list.sort_by(|a, b| {
        let order_a = a.kind.sort_order();
        let order_b = b.kind.sort_order();
        if order_a != order_b {
            return order_a.cmp(&order_b);
        }
        if a.is_connected != b.is_connected {
            return b.is_connected.cmp(&a.is_connected);
        }
        a.name.cmp(&b.name)
    });

    scanned_list
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hid(path: &str) -> DiscoveredDevice {
        DiscoveredDevice {
            path: path.into(),
            path_u16: vec![0],
            vid: 0x1234,
            pid: 0x5678,
            usage_page: 0x01,
            usage: 0x02,
            input_report_length: 8,
            output_report_length: 0,
            feature_report_length: 0,
            product_string: None,
            manufacturer_string: None,
        }
    }

    fn bt(name: &str, mac: &str, connected: bool, bat: Option<u8>) -> BtDeviceInfo {
        BtDeviceInfo { name: name.into(), mac: mac.into(), is_connected: connected, battery_percent: bat }
    }

    #[test]
    fn bt_match_by_mac_in_ble_path() {
        let d = hid(r"\?\hid#{00001812-0000-1000-8000-00805f9b34fb}_dev_vid&02046d_pid&b023_rev&0001_aabbccddeeff&col01#9&1&0&0000#{4d1e55b2}");
        let list = vec![
            bt("Some Headset", "112233445566", true, Some(90)),
            bt("MX Anywhere", "AABBCCDDEEFF", true, Some(55)),
        ];
        let m = match_bt_device_for_hid(&[&d], Some("Different Name"), &list).unwrap();
        assert_eq!(m.battery_percent, Some(55));
    }

    #[test]
    fn bt_match_by_exact_product_name() {
        let d = hid(r"\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&0002054c_pid&09cc#8&abc&0&0000#{4d1e55b2}");
        let list = vec![bt("Wireless Controller", "001122334455", true, Some(70))];
        let m = match_bt_device_for_hid(&[&d], Some("Wireless Controller"), &list).unwrap();
        assert_eq!(m.mac, "001122334455");
    }

    #[test]
    fn bt_never_matches_by_device_kind_keyword() {
        // Lỗi cũ: tai nghe lạ (HID) bị gán pin của MỘT tai nghe Bluetooth khác chỉ vì cùng chữ "HEADSET"
        let d = hid(r"\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&00020d8c_pid&9999#8&abc&0&0000#{4d1e55b2}");
        let list = vec![bt("Sony WH-1000XM4 Headset", "A1B2C3D4E5F6", true, Some(88))];
        assert!(match_bt_device_for_hid(&[&d], Some("Gaming Headset X"), &list).is_none());
        assert!(match_bt_device_for_hid(&[&d], None, &list).is_none());
    }

    #[test]
    fn bt_ignores_disconnected_devices() {
        let d = hid(r"\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&0002054c_pid&09cc#8&abc&0&0000#{4d1e55b2}");
        let list = vec![bt("Wireless Controller", "001122334455", false, Some(70))];
        assert!(match_bt_device_for_hid(&[&d], Some("Wireless Controller"), &list).is_none());
    }
}
