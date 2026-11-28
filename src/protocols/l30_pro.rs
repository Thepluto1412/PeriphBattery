// Protocol for Attack Shark L30 Pro Headset
// Dongle 2.4G USB: VID 0x0D8C, PID 0x0370 (Jieli Technology, col02 interface)
// Bluetooth: Name pattern "L30" / "L30 PRO" (MAC F4:14:85:FA:F0:59)

use crate::hid_util::DiscoveredDevice;
use crate::protocols::bt_battery::find_bluetooth_battery;
use crate::protocols::{BatteryDevice, DeviceTransport, ScanContext, TransportKind, TransportState};
use crate::types::{current_epoch_secs, BatteryError, BatteryInfo, BatterySource, ConnectionType};

pub const L30_VID: u16 = 0x0D8C;
pub const L30_PID: u16 = 0x0370;

pub struct L30ProHeadset;

impl L30ProHeadset {
    pub fn new() -> Self { Self }
}

impl BatteryDevice for L30ProHeadset {
    fn device_name(&self) -> &str {
        "Tai nghe L30 Pro"
    }

    fn read_battery(&mut self) -> Result<BatteryInfo, BatteryError> {
        let ctx = ScanContext {
            hid_devices: crate::hid_util::enumerate_all_hid_devices()?,
            bt_devices: crate::protocols::bt_battery::scan_bluetooth_devices(),
            timestamp_str: "".into(),
        };
        let mut bt = L30ProBtTransport::new();
        if let TransportState::Live(info) = bt.probe(&ctx) {
            return Ok(info);
        }
        Err(BatteryError::DeviceNotFound)
    }
}

// ─── 1. Dongle 2.4G USB Transport ───────────────────────────────────────────
// VID 0x0D8C, PID 0x0370 là Dongle USB không dây 2.4G của tai nghe L30 Pro (Jieli Technology).
// Hiện chưa có giao thức đọc pin trực tiếp qua dongle 2.4G.
// QUY TẮC: L30ProDongleTransport KHÔNG được trả Live bằng số Bluetooth/cached.
// Chỉ trả PresentNoBattery để tầng trên hiển thị số đã lưu kèm tuổi dữ liệu (source = Cached).

pub struct L30ProDongleTransport;

impl L30ProDongleTransport {
    pub fn new() -> Self { Self }
}

impl DeviceTransport for L30ProDongleTransport {
    fn name(&self) -> &str { "Dongle USB" }
    fn kind(&self) -> TransportKind { TransportKind::Dongle24G }

    fn probe(&mut self, ctx: &ScanContext) -> TransportState {
        let dongle_devs: Vec<&DiscoveredDevice> = ctx.hid_devices
            .iter()
            .filter(|d| d.vid == L30_VID && d.pid == L30_PID)
            .collect();

        if dongle_devs.is_empty() {
            return TransportState::NotPresent;
        }

        TransportState::PresentNoBattery("Dongle USB (2.4G) - chưa có giao thức đọc pin".into())
    }
}

// ─── 2. Bluetooth Transport ─────────────────────────────────────────────────
// Tai nghe L30 Pro hỗ trợ chuẩn Bluetooth Hands-Free / HFP với thuộc tính pin
// DEVPKEY_DEVICE_BATTERY_LEVEL {104EA319-6EE2-4701-BD47-8DDBF425BBE5} pid 2
// Cờ kết nối được xác thực qua thiết bị cha (MAC F4:14:85:FA:F0:59)

pub struct L30ProBtTransport;

impl L30ProBtTransport {
    pub fn new() -> Self { Self }
}

impl DeviceTransport for L30ProBtTransport {
    fn name(&self) -> &str { "Bluetooth" }
    fn kind(&self) -> TransportKind { TransportKind::Bluetooth }

    fn probe(&mut self, ctx: &ScanContext) -> TransportState {
        // Tìm theo tên "L30", "L30 PRO" hoặc MAC "F41485FAF059"
        if let Some((pct, charging, _name)) = find_bluetooth_battery(&ctx.bt_devices, &["L30 PRO", "L30"], Some("F41485FAF059")) {
            TransportState::Live(BatteryInfo {
                percentage: pct,
                is_charging: charging,
                voltage_mv: None,
                source: BatterySource::WindowsPnp,
                measured_at: current_epoch_secs(),
                connection: ConnectionType::Bluetooth,
                device_name: "Tai nghe L30 Pro".into(),
            })
        } else {
            let connected = ctx.bt_devices.iter().any(|d| {
                d.is_connected && (
                    d.name.to_uppercase().contains("L30")
                    || d.mac.eq_ignore_ascii_case("F41485FAF059")
                )
            });
            if connected {
                TransportState::PresentNoBattery("Bluetooth - đang kết nối".into())
            } else {
                TransportState::NotPresent
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocols::bt_battery::BtDeviceInfo;

    #[test]
    fn test_l30_dongle_never_returns_live_from_bt_or_cache() {
        let ctx = ScanContext {
            hid_devices: vec![DiscoveredDevice {
                path: r"\\?\hid#vid_0d8c&pid_0370&mi_03&col02#...".into(),
                path_u16: vec![0],
                vid: L30_VID,
                pid: L30_PID,
                usage_page: 0x000C,
                usage: 0x0001,
                input_report_length: 32,
                output_report_length: 32,
                feature_report_length: 32,
                product_string: Some("L30 PRO".into()),
                manufacturer_string: Some("Jieli Technology".into()),
            }],
            // Kể cả khi có dữ liệu BT cũ/ngắt kết nối
            bt_devices: vec![BtDeviceInfo {
                name: "L30 PRO Hands-Free AG".into(),
                mac: "F41485FAF059".into(),
                is_connected: false,
                battery_percent: Some(90),
            }],
            timestamp_str: "12:00:00".into(),
        };

        let mut dongle = L30ProDongleTransport::new();
        match dongle.probe(&ctx) {
            TransportState::PresentNoBattery(reason) => {
                assert!(reason.contains("chưa có giao thức"));
            }
            other => panic!("L30ProDongleTransport không được trả Live hoặc NotPresent, nhận được: {:?}", other),
        }
    }
}
