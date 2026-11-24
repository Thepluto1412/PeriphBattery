// src/protocols/discovery.rs
// Tự động nhận diện thiết bị ngoại vi, quét các giao thức pin và phân loại thứ tự

use std::collections::{HashMap, HashSet};
use crate::hid_util::DiscoveredDevice;
use crate::protocols::atk_x1::{AtkX1DongleTransport, AtkX1WiredTransport};
use crate::protocols::ds4::{Ds4BtTransport, Ds4WiredTransport};
use crate::protocols::l30_pro::{L30ProBtTransport, L30ProDongleTransport};
use crate::protocols::{DeviceTransport, ScanContext, ScannedDevice, TransportState};
use crate::types::ConnectionType;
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

/// Tự động quét các giao thức pin cho một thiết bị ngoại vi vật lý
fn probe_auto_battery_protocols(
    vid: u16,
    pid: u16,
    kind: DeviceKind,
    connection: ConnectionType,
    ctx: &ScanContext,
) -> (Option<u8>, bool, String) {
    // 1. Giao thức ATK X1 / VGN
    if vid == 0x373B {
        let mut wired = AtkX1WiredTransport::new();
        if let TransportState::Live(info) = wired.probe(ctx) {
            crate::config::save_cached_battery("mouse", info.percentage);
            let chg = if info.is_charging { " (Đang sạc ⚡)" } else { "" };
            return (Some(info.percentage), info.is_charging, format!("{}%{} (Cáp USB)", info.percentage, chg));
        }
        let mut dongle = AtkX1DongleTransport::new();
        match dongle.probe(ctx) {
            TransportState::Live(info) => {
                crate::config::save_cached_battery("mouse", info.percentage);
                let chg = if info.is_charging { " (Đang sạc ⚡)" } else { "" };
                return (Some(info.percentage), info.is_charging, format!("{}%{} (Dongle 2.4G)", info.percentage, chg));
            }
            TransportState::PresentNoBattery(reason) => {
                if let Some(cached) = crate::config::load_cached_battery("mouse") {
                    let st = if reason.contains("ngủ") || reason.contains("tạm nghỉ") || reason.contains("Sleep") {
                        format!("{}% (Chuột tạm nghỉ)", cached)
                    } else {
                        format!("{}% (Dongle 2.4G)", cached)
                    };
                    return (Some(cached), false, st);
                }
            }
            _ => {}
        }
    }

    // 2. Giao thức Sony DualShock 4
    if vid == 0x054C {
        let mut bt = Ds4BtTransport::new();
        if let TransportState::Live(info) = bt.probe(ctx) {
            let chg = if info.is_charging { " (Đang sạc ⚡)" } else { "" };
            return (Some(info.percentage), info.is_charging, format!("{}%{} (Bluetooth)", info.percentage, chg));
        }
        let mut wired = Ds4WiredTransport::new();
        if let TransportState::Live(info) = wired.probe(ctx) {
            let chg = if info.is_charging { " (Đang sạc ⚡)" } else { "" };
            return (Some(info.percentage), info.is_charging, format!("{}%{} (Cáp USB)", info.percentage, chg));
        }
    }

    // 3. Giao thức Tai nghe L30 Pro
    if vid == 0x0D8C && pid == 0x0370 {
        let mut dongle = L30ProDongleTransport::new();
        if let TransportState::Live(info) = dongle.probe(ctx) {
            let chg = if info.is_charging { " (Đang sạc ⚡)" } else { "" };
            return (Some(info.percentage), info.is_charging, format!("{}%{} (Dongle 2.4G)", info.percentage, chg));
        }
        let mut bt = L30ProBtTransport::new();
        if let TransportState::Live(info) = bt.probe(ctx) {
            let chg = if info.is_charging { " (Đang sạc ⚡)" } else { "" };
            return (Some(info.percentage), info.is_charging, format!("{}%{} (Bluetooth)", info.percentage, chg));
        }
    }

    // 4. Tìm kiếm pin trong danh sách Windows Bluetooth DevNode Battery
    let kw = match kind {
        DeviceKind::Headset => vec!["HEADSET", "AUDIO", "HEADPHONE", "L30", "AIRPODS", "EARBUDS", "NOVA", "ARCTIS"],
        DeviceKind::Mouse => vec!["MOUSE", "CHUỘT"],
        DeviceKind::Gamepad => vec!["CONTROLLER", "GAMEPAD", "DUALSHOCK", "WIRELESS CONTROLLER", "XBOX"],
        DeviceKind::Keyboard => vec!["KEYBOARD", "BÀN PHÍM"],
    };
    if let Some((pct, charging, _name)) = crate::protocols::bt_battery::find_bluetooth_battery(&ctx.bt_devices, &kw, None) {
        let chg = if charging { " (Đang sạc ⚡)" } else { "" };
        return (Some(pct), charging, format!("{}%{} (Bluetooth)", pct, chg));
    }

    // 5. Nếu kết nối bằng Cáp USB trực tiếp và không phát hiện pin -> Cấp nguồn liên tục ⚡
    if connection == ConnectionType::Wired {
        return (None, true, "Cáp USB (Cấp nguồn trực tiếp ⚡)".to_string());
    }

    // 6. Mặc định cho Dongle 2.4G hoặc Bluetooth chưa đọc được pin
    if connection == ConnectionType::Dongle24G {
        (None, false, "Dongle 2.4G (Đang kết nối)".to_string())
    } else {
        (None, false, "Bluetooth (Đang kết nối)".to_string())
    }
}

/// Tự động quét toàn bộ thiết bị ngoại vi vật lý đang cắm trên máy và nạp vào danh sách hàng chờ
pub fn auto_discover_all_peripherals(ctx: &ScanContext) -> Vec<ScannedDevice> {
    let mut scanned_list: Vec<ScannedDevice> = Vec::new();
    let mut processed_keys: HashSet<(u16, u16)> = HashSet::new();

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
        let default_model = product_name.unwrap_or_else(|| {
            // Tên mặc định gợi nhớ nếu là phần cứng quen thuộc
            if vid == 0x373B && (pid == 0x10C9 || pid == 0x1106) {
                "Chuột ATK X1".to_string()
            } else if vid == 0x0D8C && pid == 0x0370 {
                "Tai nghe L30 Pro".to_string()
            } else if vid == 0x054C && (pid == 0x09CC || pid == 0x05C4) {
                "Tay cầm DualShock 4".to_string()
            } else if vid == 0x0C45 && pid == 0x760A {
                "Bàn phím Gaming".to_string()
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

        let mut display_name = default_model;

        // Áp dụng tùy chỉnh sửa thông tin của người dùng nếu có (Yêu cầu 5)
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

        // Tự động quét các giao thức pin (Yêu cầu 4)
        let (pct, charging, status_text) = probe_auto_battery_protocols(vid, pid, kind, connection, ctx);

        scanned_list.push(ScannedDevice {
            id,
            name: display_name,
            vendor,
            kind,
            is_connected: true,
            status_text,
            percentage: pct,
            is_charging: charging,
            is_stale: false,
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

        // Tránh trùng lặp nếu HID ở trên đã phát hiện qua Bluetooth HID
        if scanned_list.iter().any(|d| d.id == id || d.name.eq_ignore_ascii_case(&bt.name)) {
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

        let (pct, charging, status_text) = if let Some(p) = bt.battery_percent {
            (Some(p), false, format!("{}% (Bluetooth)", p))
        } else {
            (None, false, "Bluetooth (Đang kết nối)".to_string())
        };

        scanned_list.push(ScannedDevice {
            id,
            name: display_name,
            vendor: "Bluetooth".to_string(),
            kind,
            is_connected: true,
            status_text,
            percentage: pct,
            is_charging: charging,
            is_stale: false,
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
