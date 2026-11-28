// Protocol for Sony DualShock 4 Controller (Wired USB / Wireless Dongle / Bluetooth)
// VID: 0x054C
// PIDs: 0x05C4 (v1), 0x09CC (v2), 0x0BA0 (USB Wireless Adapter)

use crate::hid_util::{load_hid_lib, with_path_lock, SafeHidHandle};
use crate::protocols::bt_battery::find_bluetooth_battery;
use crate::protocols::{BatteryDevice, DeviceTransport, ScanContext, TransportKind, TransportState};
use crate::types::{current_epoch_secs, BatteryError, BatteryInfo, BatterySource, ConnectionType};

pub const SONY_VID: u16 = 0x054C;
pub const DS4_V1_PID: u16 = 0x05C4;
pub const DS4_V2_PID: u16 = 0x09CC;
pub const DS4_DONGLE_PID: u16 = 0x0BA0;

pub struct DualShock4;

impl DualShock4 {
    pub fn new() -> Self { Self }
}

impl BatteryDevice for DualShock4 {
    fn device_name(&self) -> &str {
        "Tay cầm DualShock 4"
    }

    fn read_battery(&mut self) -> Result<BatteryInfo, BatteryError> {
        let ctx = ScanContext {
            hid_devices: crate::hid_util::enumerate_all_hid_devices()?,
            bt_devices: crate::protocols::bt_battery::scan_bluetooth_devices(),
            timestamp_str: "".into(),
        };
        let mut wired = Ds4WiredTransport::new();
        if let TransportState::Live(info) = wired.probe(&ctx) {
            return Ok(info);
        }
        let mut dongle = Ds4DongleTransport::new();
        if let TransportState::Live(info) = dongle.probe(&ctx) {
            return Ok(info);
        }
        let mut bt = Ds4BtTransport::new();
        if let TransportState::Live(info) = bt.probe(&ctx) {
            return Ok(info);
        }
        Err(BatteryError::DeviceNotFound)
    }
}

/// Quy đổi byte trạng thái pin DS4 theo chuẩn DS4Windows:
/// - Khi dùng pin (discharging): thang 8 (raw_level >= 8 là 100%, dưới 8 là (raw_level * 100) / 8)
/// - Khi cắm sạc (charging): bit 4 bật (0x10), thang 11 (raw_level >= 11 là 100%, dưới 11 là (raw_level * 100) / 11)
pub fn parse_ds4_battery_byte(b: u8) -> (u8, bool) {
    let raw_level = (b & 0x0F) as u32;
    let is_charging = (b & 0x10) != 0;

    let percentage = if is_charging {
        if raw_level >= 11 {
            100
        } else {
            ((raw_level * 100) / 11).min(100) as u8
        }
    } else if raw_level >= 8 {
        100
    } else {
        ((raw_level * 100) / 8).min(100) as u8
    };

    (percentage, is_charging)
}

fn is_bluetooth_path(path: &str) -> bool {
    let upper = path.to_uppercase();
    upper.contains("BTHENUM") || upper.contains("{00001124-") || upper.contains("BTHLE")
}

// ─── 1. Cáp USB (Wired Transport) ───────────────────────────────────────────

pub struct Ds4WiredTransport;

impl Ds4WiredTransport {
    pub fn new() -> Self { Self }
}

impl DeviceTransport for Ds4WiredTransport {
    fn name(&self) -> &str { "Cáp USB" }
    fn kind(&self) -> TransportKind { TransportKind::UsbWired }

    fn probe(&mut self, ctx: &ScanContext) -> TransportState {
        let dev = ctx.hid_devices.iter().find(|d| {
            d.vid == SONY_VID
                && (d.pid == DS4_V1_PID || d.pid == DS4_V2_PID)
                && !is_bluetooth_path(&d.path)
                && (d.usage_page == 0x0001 && (d.usage == 0x0005 || d.usage == 0x0004) || d.usage_page == 0)
        });

        let target = match dev {
            Some(d) => d,
            None => return TransportState::NotPresent,
        };

        with_path_lock(&target.path, || match SafeHidHandle::open_read_write(&target.path_u16) {
            Ok(handle) => {
                let mut buf = [0u8; 64];
                buf[0] = 0x01;
                if let Ok(read_bytes) = handle.read_timeout(&mut buf, 200) {
                    if read_bytes >= 31 {
                        let (pct, charging) = parse_ds4_battery_byte(buf[30]);
                        return TransportState::Live(BatteryInfo {
                            percentage: pct,
                            is_charging: charging,
                            voltage_mv: None,
                            source: BatterySource::Direct,
                            measured_at: current_epoch_secs(),
                            connection: ConnectionType::Wired,
                            device_name: "Tay cầm DualShock 4".into(),
                        });
                    }
                }
                TransportState::PresentNoBattery("Cáp USB - đang kết nối (sạc)".into())
            }
            Err(BatteryError::AccessDenied(_)) => {
                TransportState::PresentNoBattery("Bị HidHide/DS4Windows chặn - thêm battery_hub.exe vào danh sách cho phép của HidHide".into())
            }
            Err(e) => {
                TransportState::PresentNoBattery(format!("Cáp USB - lỗi mở: {}", e))
            }
        })
    }
}

// ─── 2. Dongle Không Dây Sony (Wireless Adapter Transport) ───────────────────

pub struct Ds4DongleTransport;

impl Ds4DongleTransport {
    pub fn new() -> Self { Self }
}

impl DeviceTransport for Ds4DongleTransport {
    fn name(&self) -> &str { "Dongle Sony" }
    fn kind(&self) -> TransportKind { TransportKind::Dongle24G }

    fn probe(&mut self, ctx: &ScanContext) -> TransportState {
        let dev = ctx.hid_devices.iter().find(|d| d.vid == SONY_VID && d.pid == DS4_DONGLE_PID);
        let target = match dev {
            Some(d) => d,
            None => return TransportState::NotPresent,
        };

        match SafeHidHandle::open_read_write(&target.path_u16) {
            Ok(handle) => {
                let mut buf = [0u8; 64];
                buf[0] = 0x01;
                if let Ok(read_bytes) = handle.read_timeout(&mut buf, 200) {
                    if read_bytes >= 31 {
                        let (pct, charging) = parse_ds4_battery_byte(buf[30]);
                        return TransportState::Live(BatteryInfo {
                            percentage: pct,
                            is_charging: charging,
                            voltage_mv: None,
                            source: BatterySource::Direct,
                            measured_at: current_epoch_secs(),
                            connection: ConnectionType::Dongle24G,
                            device_name: "Tay cầm DualShock 4".into(),
                        });
                    }
                }
                TransportState::PresentNoBattery("Dongle Sony - Tay cầm chưa bật".into())
            }
            Err(BatteryError::AccessDenied(_)) => {
                TransportState::PresentNoBattery("Bị HidHide/DS4Windows chặn - thêm battery_hub.exe vào danh sách cho phép của HidHide".into())
            }
            Err(_) => {
                TransportState::PresentNoBattery("Dongle Sony - Đang cắm".into())
            }
        }
    }
}

// ─── 3. Bluetooth Transport ─────────────────────────────────────────────────

pub struct Ds4BtTransport;

impl Ds4BtTransport {
    pub fn new() -> Self { Self }
}

impl DeviceTransport for Ds4BtTransport {
    fn name(&self) -> &str { "Bluetooth" }
    fn kind(&self) -> TransportKind { TransportKind::Bluetooth }

    fn probe(&mut self, ctx: &ScanContext) -> TransportState {
        // Cách 1: Đọc qua HID Bluetooth report
        let bt_hid = ctx.hid_devices.iter().find(|d| {
            d.vid == SONY_VID
                && (d.pid == DS4_V1_PID || d.pid == DS4_V2_PID)
                && is_bluetooth_path(&d.path)
        });

        if let Some(target) = bt_hid {
            return with_path_lock(&target.path, || match SafeHidHandle::open_read_write(&target.path_u16) {
                Ok(handle) => {
                    // Gửi GetFeature report 0x02 để DS4 chuyển sang xuất report 0x11 có dữ liệu pin
                    if let Ok(hid) = load_hid_lib() {
                        let mut feat_buf = [0u8; 64];
                        feat_buf[0] = 0x02;
                        unsafe {
                            (hid.get_feature)(handle.handle, feat_buf.as_mut_ptr() as *mut _, feat_buf.len() as u32);
                        }
                    }

                    // Buffer tối thiểu phải >= input_report_length (thường 547 byte khi BT)
                    let buf_len = (target.input_report_length as usize).max(547);
                    let mut buf = vec![0u8; buf_len];

                    let start = std::time::Instant::now();
                    let mut received_01_only = false;

                    // Đọc lặp tối đa 1 giây để đón report 0x11..=0x19
                    while start.elapsed() < std::time::Duration::from_millis(1000) {
                        if let Ok(read_bytes) = handle.read_timeout(&mut buf, 150) {
                            if read_bytes >= 33 && (0x11..=0x19).contains(&buf[0]) {
                                let (pct, charging) = parse_ds4_battery_byte(buf[32]);
                                return TransportState::Live(BatteryInfo {
                                    percentage: pct,
                                    is_charging: charging,
                                    voltage_mv: None,
                                    source: BatterySource::Direct,
                                    measured_at: current_epoch_secs(),
                                    connection: ConnectionType::Bluetooth,
                                    device_name: "Tay cầm DualShock 4".into(),
                                });
                            } else if read_bytes >= 10 && buf[0] == 0x01 {
                                received_01_only = true;
                            }
                        } else {
                            break;
                        }
                    }

                    if received_01_only {
                        return TransportState::PresentNoBattery("Bluetooth (nhận report 0x01 - chưa chuyển 0x11)".into());
                    }
                    TransportState::PresentNoBattery("Bluetooth - chờ phản hồi report 0x11".into())
                }
                Err(BatteryError::AccessDenied(_)) => {
                    TransportState::PresentNoBattery(
                        "Bị HidHide/DS4Windows chặn - thêm battery_hub.exe vào danh sách cho phép của HidHide".into(),
                    )
                }
                Err(e) => {
                    TransportState::PresentNoBattery(format!("Bluetooth - Lỗi mở HID: {}", e))
                }
            });
        }

        // Cách 2: Tìm qua DevNode battery / Bluetooth API
        if let Some((pct, charging, _name)) = find_bluetooth_battery(&ctx.bt_devices, &["Wireless Controller", "DUALSHOCK"], None) {
            return TransportState::Live(BatteryInfo {
                percentage: pct,
                is_charging: charging,
                voltage_mv: None,
                source: BatterySource::WindowsPnp,
                measured_at: current_epoch_secs(),
                connection: ConnectionType::Bluetooth,
                device_name: "Tay cầm DualShock 4".into(),
            });
        }

        // Kiểm tra xem Bluetooth có đang kết nối không
        let connected = ctx.bt_devices.iter().any(|d| {
            d.is_connected && (d.name.to_uppercase().contains("WIRELESS CONTROLLER") || d.name.to_uppercase().contains("DUALSHOCK"))
        });

        if connected || bt_hid.is_some() {
            TransportState::PresentNoBattery("Bluetooth - đang kết nối".into())
        } else {
            TransportState::NotPresent
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ds4_battery_discharging() {
        assert_eq!(parse_ds4_battery_byte(0x08), (100, false));
        assert_eq!(parse_ds4_battery_byte(0x04), (50, false));
        assert_eq!(parse_ds4_battery_byte(0x00), (0, false));
    }

    #[test]
    fn test_ds4_battery_charging() {
        assert_eq!(parse_ds4_battery_byte(0x1B), (100, true)); // 11 -> 100%
        assert_eq!(parse_ds4_battery_byte(0x1A), (90, true));  // 10 -> (1000/11) = 90%
        assert_eq!(parse_ds4_battery_byte(0x10), (0, true));   // 0 -> 0%
    }
}
