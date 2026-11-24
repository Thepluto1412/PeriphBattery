// Protocol for Attack Shark L30 Pro Headset
// Dongle 2.4G USB: VID 0x0D8C, PID 0x0370 (Jieli Technology, col02 interface)
// Bluetooth: Name pattern "L30" / "L30 PRO" (MAC F4:14:85:FA:F0:59)

use crate::hid_util::DiscoveredDevice;
use crate::protocols::bt_battery::find_bluetooth_battery;
use crate::protocols::{BatteryDevice, DeviceTransport, ScanContext, TransportKind, TransportState};
use crate::types::{BatteryError, BatteryInfo, ConnectionType};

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
        let mut dongle = L30ProDongleTransport::new();
        if let TransportState::Live(info) = dongle.probe(&ctx) {
            return Ok(info);
        }
        Err(BatteryError::DeviceNotFound)
    }
}

// ─── 1. Dongle 2.4G USB Transport ───────────────────────────────────────────
// VID 0x0D8C, PID 0x0370 là Dongle USB không dây 2.4G của tai nghe L30 Pro (Jieli Technology)
// Dongle USB là bridge âm thanh USB Audio Class chuẩn. Mức pin thực tế được tham chiếu
// từ dữ liệu Bluetooth DevNode gần nhất của chính tai nghe L30 Pro (MAC F4:14:85:FA:F0:59).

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

        // Dongle 2.4G đang cắm. Tham chiếu mức pin gần nhất từ Bluetooth DevNode hoặc cache file
        let pct_opt = crate::protocols::bt_battery::find_cached_bluetooth_battery(
            &ctx.bt_devices,
            &["L30 PRO", "L30"],
            Some("F41485FAF059"),
        ).or_else(|| crate::config::load_cached_battery("headset"));

        if let Some(cached_pct) = pct_opt {
            TransportState::Live(BatteryInfo {
                percentage: cached_pct,
                is_charging: false,
                connection: ConnectionType::Dongle24G,
                device_name: "Tai nghe L30 Pro".into(),
            })
        } else {
            TransportState::PresentNoBattery("Dongle USB (2.4G) - Đang kết nối".into())
        }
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
                connection: ConnectionType::Bluetooth,
                device_name: "Tai nghe L30 Pro".into(),
            })
        } else {
            // Kiểm tra xem thiết bị Bluetooth cha có đang kết nối nhưng chưa có pin không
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
