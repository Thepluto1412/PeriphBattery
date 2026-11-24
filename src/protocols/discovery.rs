// src/protocols/discovery.rs
// Tự động nhận diện thiết bị ngoại vi mới (Model, Hãng, Kiểu kết nối, Loại thiết bị, Pin)

use std::collections::{HashMap, HashSet};
use crate::protocols::ScanContext;
use crate::types::ConnectionType;
use crate::ui::device_icon::DeviceKind;

#[derive(Debug, Clone)]
pub struct DiscoveredPeripheral {
    pub display_name: String,
    pub vendor: String,
    pub model: String,
    pub kind: DeviceKind,
    pub connection: ConnectionType,
    pub vid_pid: Option<(u16, u16)>,
    pub mac: Option<String>,
    pub percentage: Option<u8>,
    pub is_charging: bool,
    pub is_wired_direct: bool,
    pub status_text: String,
}

/// Tra cứu tên hãng sản xuất từ Vendor ID (VID) phổ biến
pub fn lookup_vendor_name(vid: u16) -> &'static str {
    match vid {
        0x046D => "Logitech",
        0x1532 => "Razer",
        0x1038 => "SteelSeries",
        0x1B1C => "Corsair",
        0x054C => "Sony",
        0x045E => "Microsoft",
        0x373B => "ATK",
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
fn is_internal_system_device(path: &str, vid: u16, _pid: u16) -> bool {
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

/// Kiểm tra xem thiết bị đã được xử lý bởi hồ sơ phần cứng chuyên dụng hoặc đã thêm vào hàng chờ chưa
fn is_primary_or_custom_device(vid: u16, pid: u16, path: &str, custom_keys: &[(u16, u16)]) -> bool {
    for &(cvid, cpid) in custom_keys {
        if cvid == vid && cpid == pid {
            return true;
        }
    }
    // ATK X1 Mouse
    if vid == 0x373B && (pid == 0x10C9 || pid == 0x1106) {
        return true;
    }
    // L30 Pro Headset Dongle
    if vid == 0x0D8C && pid == 0x0370 {
        return true;
    }
    // DualShock 4
    if vid == 0x054C && (pid == 0x09CC || pid == 0x05C4) {
        return true;
    }
    // Default keyboard profile
    if vid == 0x0C45 && pid == 0x760A {
        return true;
    }
    // Bluetooth L30 PRO hoặc DualShock
    let upper = path.to_uppercase();
    if upper.contains("F41485FAF059") || upper.contains("E020F5050607") {
        return true;
    }
    false
}

/// Tự động quét và phân loại toàn bộ thiết bị ngoại vi mới cắm vào máy
pub fn auto_discover_peripherals(ctx: &ScanContext) -> Vec<DiscoveredPeripheral> {
    let mut discovered: Vec<DiscoveredPeripheral> = Vec::new();
    let mut processed_keys: HashSet<(u16, u16)> = HashSet::new();

    let cfg = crate::config::AppConfig::load();
    let custom_keys: Vec<(u16, u16)> = cfg.custom_devices.iter().map(|d| (d.vid, d.pid)).collect();

    // 1. Phân tích các thiết bị HID
    // Gom nhóm các interface HID theo (VID, PID) để nhận diện đúng 1 thiết bị vật lý
    let mut hid_groups: HashMap<(u16, u16), Vec<&crate::hid_util::DiscoveredDevice>> = HashMap::new();
    for dev in &ctx.hid_devices {
        if dev.vid == 0 || dev.pid == 0 {
            continue;
        }
        if is_internal_system_device(&dev.path, dev.vid, dev.pid) {
            continue;
        }
        if is_primary_or_custom_device(dev.vid, dev.pid, &dev.path, &custom_keys) {
            continue;
        }
        hid_groups.entry((dev.vid, dev.pid)).or_default().push(dev);
    }

    for ((vid, pid), interfaces) in hid_groups {
        processed_keys.insert((vid, pid));

        // Thu thập chuỗi tên từ các interface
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

            // Phân tích Usage Page & Usage
            match (iface.usage_page, iface.usage) {
                (0x01, 0x02) | (0x01, 0x01) => is_mouse = true,
                (0x01, 0x06) | (0x01, 0x07) => is_keyboard = true,
                (0x01, 0x04) | (0x01, 0x05) => is_gamepad = true,
                (0x0B, _) | (0x0C, 0x01) => {
                    // Consumer control / Audio
                    if iface.path.to_uppercase().contains("AUDIO") || iface.path.to_uppercase().contains("HEADSET") {
                        is_headset = true;
                    }
                }
                _ => {}
            }

            let path_upper = iface.path.to_uppercase();
            if path_upper.contains("BTH") || path_upper.contains("{00001124") {
                is_bluetooth = true;
            }
            if path_upper.contains("COL0") || interfaces.len() > 2 {
                // Thiết bị composite nhiều collection thường là dongle không dây (Receiver)
                is_dongle = true;
            }
        }

        // Tên hãng
        let vendor = mfg_name.unwrap_or_else(|| lookup_vendor_name(vid).to_string());

        // Tên model
        let model = product_name.unwrap_or_else(|| {
            format!("{} ({:04X}:{:04X})", vendor, vid, pid)
        });

        let model_upper = model.to_uppercase();
        if model_upper.contains("RECEIVER") || model_upper.contains("DONGLE") || model_upper.contains("WIRELESS") {
            is_dongle = true;
        }
        if model_upper.contains("MOUSE") || model_upper.contains("CHUỘT") {
            is_mouse = true;
        }
        if model_upper.contains("KEYBOARD") || model_upper.contains("BÀN PHÍM") {
            is_keyboard = true;
        }
        if model_upper.contains("CONTROLLER") || model_upper.contains("GAMEPAD") {
            is_gamepad = true;
        }
        if model_upper.contains("HEADSET") || model_upper.contains("HEADPHONE") || model_upper.contains("TAI NGHE") {
            is_headset = true;
        }

        // Xác định loại thiết bị (Ưu tiên: Chuột > Bàn phím > Tay cầm > Tai nghe)
        let kind = if is_mouse {
            DeviceKind::Mouse
        } else if is_keyboard {
            DeviceKind::Keyboard
        } else if is_gamepad {
            DeviceKind::Gamepad
        } else if is_headset {
            DeviceKind::Headset
        } else {
            // Mặc định dựa trên các dấu hiệu
            DeviceKind::Mouse
        };

        // Xác định kiểu kết nối
        let connection = if is_bluetooth {
            ConnectionType::Bluetooth
        } else if is_dongle {
            ConnectionType::Dongle24G
        } else {
            ConnectionType::Wired
        };

        // Trạng thái nguồn và pin
        let is_wired_direct = connection == ConnectionType::Wired;
        let status_text = match connection {
            ConnectionType::Wired => "Cáp USB (Cấp nguồn trực tiếp ⚡)".to_string(),
            ConnectionType::Dongle24G => "Dongle 2.4G (Đang kết nối)".to_string(),
            ConnectionType::Bluetooth => "Bluetooth (Đang kết nối)".to_string(),
        };

        let display_name = format!("{} {}", vendor, model);

        discovered.push(DiscoveredPeripheral {
            display_name,
            vendor,
            model,
            kind,
            connection,
            vid_pid: Some((vid, pid)),
            mac: None,
            percentage: None,
            is_charging: is_wired_direct,
            is_wired_direct,
            status_text,
        });
    }

    // 2. Phân tích các thiết bị Bluetooth kết nối trong danh sách BtDeviceInfo
    for bt in &ctx.bt_devices {
        if !bt.is_connected {
            continue;
        }
        let name_upper = bt.name.to_uppercase();
        // Bỏ qua thiết bị chính đã có hồ sơ
        if name_upper.contains("L30") || name_upper.contains("DUALSHOCK") || name_upper.contains("WIRELESS CONTROLLER") || name_upper.contains("ATK") {
            continue;
        }
        // Bỏ qua các enumerator hệ thống
        if name_upper.contains("BLUETOOTH ENUMERATOR") || name_upper.contains("RADIO") {
            continue;
        }

        let is_audio = name_upper.contains("AVRCP") || name_upper.contains("AUDIO") || name_upper.contains("HEADSET") || name_upper.contains("KOVIT") || name_upper.contains("AIRPODS");
        let is_kb = name_upper.contains("KEYBOARD") || name_upper.contains("BÀN PHÍM");
        let is_mouse = name_upper.contains("MOUSE") || name_upper.contains("CHUỘT");
        let is_gamepad = name_upper.contains("CONTROLLER") || name_upper.contains("GAMEPAD") || name_upper.contains("JOYSTICK");

        let kind = if is_mouse {
            DeviceKind::Mouse
        } else if is_kb {
            DeviceKind::Keyboard
        } else if is_gamepad {
            DeviceKind::Gamepad
        } else if is_audio {
            DeviceKind::Headset
        } else {
            DeviceKind::Headset
        };

        let status_text = if let Some(pct) = bt.battery_percent {
            format!("{}% (Bluetooth)", pct)
        } else {
            "Bluetooth (Đang kết nối)".to_string()
        };

        discovered.push(DiscoveredPeripheral {
            display_name: bt.name.clone(),
            vendor: "Bluetooth".to_string(),
            model: bt.name.clone(),
            kind,
            connection: ConnectionType::Bluetooth,
            vid_pid: None,
            mac: if !bt.mac.is_empty() { Some(bt.mac.clone()) } else { None },
            percentage: bt.battery_percent,
            is_charging: false,
            is_wired_direct: false,
            status_text,
        });
    }

    discovered
}
