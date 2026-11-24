pub mod atk_x1;
pub mod bt_battery;
pub mod discovery;
pub mod ds4;
pub mod l30_pro;

pub use discovery::{auto_discover_peripherals, DiscoveredPeripheral};

use std::sync::Mutex;
use std::time::Instant;

use crate::hid_util::{enumerate_all_hid_devices, DiscoveredDevice};
use crate::types::{BatteryInfo, ConnectionType};
use crate::ui::device_icon::DeviceKind;
use bt_battery::{scan_bluetooth_devices, BtDeviceInfo};

use atk_x1::{AtkX1BtTransport, AtkX1DongleTransport, AtkX1WiredTransport};
use ds4::{Ds4BtTransport, Ds4DongleTransport, Ds4WiredTransport};
use l30_pro::{L30ProBtTransport, L30ProDongleTransport};

/// Ngăn xung đột quét HID giữa tray và cửa sổ Cài đặt
static SCAN_LOCK: Mutex<()> = Mutex::new(());

pub trait BatteryDevice {
    fn device_name(&self) -> &str;
    fn read_battery(&mut self) -> Result<BatteryInfo, crate::types::BatteryError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportKind {
    UsbWired,
    Dongle24G,
    Bluetooth,
}

impl TransportKind {
    /// Mức độ ưu tiên khi chọn đường kết nối:
    /// Có dây (0) > Dongle 2.4G (1) > Bluetooth (2)
    pub fn priority(&self) -> usize {
        match self {
            TransportKind::UsbWired => 0,
            TransportKind::Dongle24G => 1,
            TransportKind::Bluetooth => 2,
        }
    }
}

impl std::fmt::Display for TransportKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransportKind::UsbWired => write!(f, "Có dây (USB)"),
            TransportKind::Dongle24G => write!(f, "Dongle 2.4G"),
            TransportKind::Bluetooth => write!(f, "Bluetooth"),
        }
    }
}

#[derive(Debug, Clone)]
pub enum TransportState {
    NotPresent,
    PresentNoBattery(String),
    Live(BatteryInfo),
}

pub trait DeviceTransport: Send + Sync {
    fn name(&self) -> &str;
    fn kind(&self) -> TransportKind;
    fn probe(&mut self, ctx: &ScanContext) -> TransportState;
}

pub struct ScanContext {
    pub hid_devices: Vec<DiscoveredDevice>,
    pub bt_devices: Vec<BtDeviceInfo>,
    pub timestamp_str: String,
}

#[derive(Debug, Clone)]
pub struct ScannedDevice {
    pub name: String,
    pub is_connected: bool,
    pub status_text: String,
    pub percentage: Option<u8>,
    pub is_charging: bool,
    pub is_stale: bool,
    pub connection_type: Option<ConnectionType>,
    pub vid_pid: Option<(u16, u16)>,
    pub last_updated: String,
    pub is_enabled: bool,
}

pub struct DeviceProfile {
    pub kind: DeviceKind,
    pub display_name: String,
    pub transports: Vec<Box<dyn DeviceTransport>>,
    pub last_live_kind: Option<TransportKind>,
    pub last_valid_battery: Option<(u8, bool, Instant)>,
}

impl DeviceProfile {
    pub fn new(kind: DeviceKind, display_name: impl Into<String>, transports: Vec<Box<dyn DeviceTransport>>) -> Self {
        Self {
            kind,
            display_name: display_name.into(),
            transports,
            last_live_kind: None,
            last_valid_battery: None,
        }
    }

    pub fn probe(&mut self, ctx: &ScanContext) -> ScannedDevice {
        let mut live_results: Vec<(TransportKind, BatteryInfo)> = Vec::new();
        let mut present_no_battery_results: Vec<(TransportKind, String)> = Vec::new();

        for transport in self.transports.iter_mut() {
            match transport.probe(ctx) {
                TransportState::Live(info) => {
                    live_results.push((transport.kind(), info));
                }
                TransportState::PresentNoBattery(reason) => {
                    present_no_battery_results.push((transport.kind(), reason));
                }
                TransportState::NotPresent => {}
            }
        }

        // 1. Ưu tiên các transport trả Live (đọc được pin tươi)
        if !live_results.is_empty() {
            live_results.sort_by_key(|(kind, _)| kind.priority());
            let (chosen_kind, info) = live_results.into_iter().next().unwrap();
            self.last_live_kind = Some(chosen_kind);
            self.last_valid_battery = Some((info.percentage, info.is_charging, Instant::now()));

            let dev_key = match self.kind {
                DeviceKind::Mouse => "mouse",
                DeviceKind::Headset => "headset",
                DeviceKind::Gamepad => "gamepad",
                DeviceKind::Keyboard => "keyboard",
            };
            crate::config::save_cached_battery(dev_key, info.percentage);

            let charge_str = if info.is_charging { " ⚡" } else { "" };
            let status_text = format!("{}%{} ({})", info.percentage, charge_str, info.connection);

            return ScannedDevice {
                name: self.display_name.clone(),
                is_connected: true,
                status_text,
                percentage: Some(info.percentage),
                is_charging: info.is_charging,
                is_stale: false,
                connection_type: Some(info.connection),
                vid_pid: None,
                last_updated: ctx.timestamp_str.clone(),
                is_enabled: true,
            };
        }

        // 2. Không có transport nào trả Live, nhưng có transport kết nối mà chưa đọc được pin
        if !present_no_battery_results.is_empty() {
            present_no_battery_results.sort_by_key(|(kind, _)| kind.priority());
            let (chosen_kind, reason) = present_no_battery_results.into_iter().next().unwrap();
            self.last_live_kind = None;

            let conn_type = match chosen_kind {
                TransportKind::UsbWired => ConnectionType::Wired,
                TransportKind::Dongle24G => ConnectionType::Dongle24G,
                TransportKind::Bluetooth => ConnectionType::Bluetooth,
            };

            // Nạp từ bộ nhớ đệm pin (cache đĩa từ các phiên trước nếu có)
            if self.last_valid_battery.is_none() {
                let dev_key = match self.kind {
                    DeviceKind::Mouse => "mouse",
                    DeviceKind::Headset => "headset",
                    DeviceKind::Gamepad => "gamepad",
                    DeviceKind::Keyboard => "keyboard",
                };
                if let Some(cached_pct) = crate::config::load_cached_battery(dev_key) {
                    self.last_valid_battery = Some((cached_pct, false, Instant::now()));
                }
            }

            // Nếu có giá trị pin hợp lệ trước đó, hiển thị kèm giải thích rõ ràng và giữ % pin trên icon
            let (pct, charging, is_stale, status) = if let Some((last_pct, last_chg, _last_time)) = self.last_valid_battery {
                let full_status = if reason.contains("ngủ") || reason.contains("Sleep") || reason.contains("tạm nghỉ") {
                    format!("{}% (Chuột tạm nghỉ)", last_pct)
                } else if self.kind == DeviceKind::Headset && chosen_kind == TransportKind::Dongle24G {
                    format!("{}% (Dongle 2.4G - Pin lưu)", last_pct)
                } else {
                    format!("{}% ({})", last_pct, reason)
                };
                (Some(last_pct), last_chg, true, full_status)
            } else {
                (None, false, false, reason)
            };

            return ScannedDevice {
                name: self.display_name.clone(),
                is_connected: true,
                status_text: status,
                percentage: pct,
                is_charging: charging,
                is_stale,
                connection_type: Some(conn_type),
                vid_pid: None,
                last_updated: ctx.timestamp_str.clone(),
                is_enabled: true,
            };
        }

        // 3. Toàn bộ transport đều NotPresent (rút hẳn / ngắt kết nối)
        self.last_live_kind = None;
        self.last_valid_battery = None; // Xóa cache pin khi thiết bị ngắt kết nối hoàn toàn

        ScannedDevice {
            name: self.display_name.clone(),
            is_connected: false,
            status_text: "Chưa kết nối".into(),
            percentage: None,
            is_charging: false,
            is_stale: false,
            connection_type: None,
            vid_pid: None,
            last_updated: ctx.timestamp_str.clone(),
            is_enabled: true,
        }
    }
}

// ─── Keyboard Generic Transport (Placeholder cho thiết bị thứ 4) ────────────

pub struct GenericKeyboardWiredTransport;
impl DeviceTransport for GenericKeyboardWiredTransport {
    fn name(&self) -> &str { "Cáp USB" }
    fn kind(&self) -> TransportKind { TransportKind::UsbWired }
    fn probe(&mut self, ctx: &ScanContext) -> TransportState {
        // Nhận diện bàn phím có dây (ví dụ VID 0x0C45 PID 0x760A hoặc standard HID keyboard)
        let found = ctx.hid_devices.iter().any(|d| {
            d.vid == 0x0C45 && d.pid == 0x760A
        });
        if found {
            TransportState::PresentNoBattery("Cáp USB (Bàn phím không pin)".into())
        } else {
            TransportState::NotPresent
        }
    }
}

pub struct GenericKeyboardDongleTransport;
impl DeviceTransport for GenericKeyboardDongleTransport {
    fn name(&self) -> &str { "Dongle 2.4G" }
    fn kind(&self) -> TransportKind { TransportKind::Dongle24G }
    fn probe(&mut self, _ctx: &ScanContext) -> TransportState {
        TransportState::NotPresent
    }
}

pub struct GenericKeyboardBtTransport;
impl DeviceTransport for GenericKeyboardBtTransport {
    fn name(&self) -> &str { "Bluetooth" }
    fn kind(&self) -> TransportKind { TransportKind::Bluetooth }
    fn probe(&mut self, ctx: &ScanContext) -> TransportState {
        // Tìm bàn phím qua Bluetooth API / DevNode battery
        if let Some((pct, charging, _name)) = bt_battery::find_bluetooth_battery(&ctx.bt_devices, &["KEYBOARD", "BÀN PHÍM"], None) {
            TransportState::Live(BatteryInfo {
                percentage: pct,
                is_charging: charging,
                connection: ConnectionType::Bluetooth,
                device_name: "Bàn phím".into(),
            })
        } else {
            let connected = ctx.bt_devices.iter().any(|d| {
                d.is_connected && d.name.to_uppercase().contains("KEYBOARD")
            });
            if connected {
                TransportState::PresentNoBattery("Bluetooth - chưa hỗ trợ đọc pin".into())
            } else {
                TransportState::NotPresent
            }
        }
    }
}

fn current_time_str() -> String {
    #[repr(C)]
    struct SYSTEMTIME {
        w_year: u16,
        w_month: u16,
        w_day_of_week: u16,
        w_day: u16,
        w_hour: u16,
        w_minute: u16,
        w_second: u16,
        w_milliseconds: u16,
    }
    extern "system" {
        fn GetLocalTime(lpSystemTime: *mut SYSTEMTIME);
    }
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut st) };
    format!("{:02}:{:02}:{:02}", st.w_hour, st.w_minute, st.w_second)
}

pub fn build_default_profiles() -> Vec<DeviceProfile> {
    vec![
        // 1. Chuột ATK X1
        DeviceProfile::new(
            DeviceKind::Mouse,
            "Chuột ATK X1",
            vec![
                Box::new(AtkX1WiredTransport::new()),
                Box::new(AtkX1DongleTransport::new()),
                Box::new(AtkX1BtTransport::new()),
            ],
        ),
        // 2. Tai nghe L30 Pro
        DeviceProfile::new(
            DeviceKind::Headset,
            "Tai nghe L30 Pro",
            vec![
                Box::new(L30ProDongleTransport::new()),
                Box::new(L30ProBtTransport::new()),
            ],
        ),
        // 3. Tay cầm DualShock 4
        DeviceProfile::new(
            DeviceKind::Gamepad,
            "Tay cầm DualShock 4",
            vec![
                Box::new(Ds4WiredTransport::new()),
                Box::new(Ds4DongleTransport::new()),
                Box::new(Ds4BtTransport::new()),
            ],
        ),
        // 4. Bàn phím (Thiết bị thứ 4)
        DeviceProfile::new(
            DeviceKind::Keyboard,
            "Bàn phím",
            vec![
                Box::new(GenericKeyboardWiredTransport),
                Box::new(GenericKeyboardDongleTransport),
                Box::new(GenericKeyboardBtTransport),
            ],
        ),
    ]
}

static PROFILES: Mutex<Option<Vec<DeviceProfile>>> = Mutex::new(None);

pub fn scan_peripherals() -> Vec<ScannedDevice> {
    let _scan_guard = SCAN_LOCK.lock().unwrap_or_else(|e| e.into_inner());

    let hid_devices = enumerate_all_hid_devices().unwrap_or_default();
    let bt_devices = scan_bluetooth_devices();
    let timestamp_str = current_time_str();

    let ctx = ScanContext {
        hid_devices,
        bt_devices,
        timestamp_str,
    };

    let cfg = crate::config::AppConfig::load();

    let mut guard = PROFILES.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(build_default_profiles());
    }

    let profiles = guard.as_mut().unwrap();
    let mut results = Vec::new();
    for profile in profiles.iter_mut() {
        let mut dev = profile.probe(&ctx);
        dev.is_enabled = cfg.is_device_enabled(&dev.name);
        results.push(dev);
    }

    // Thêm các thiết bị ngoại vi được người dùng đưa vào hàng chờ hiển thị
    for cd in &cfg.custom_devices {
        let is_connected = ctx.hid_devices.iter().any(|d| d.vid == cd.vid && d.pid == cd.pid);
        let status_text = if is_connected {
            format!("{} (Đang kết nối)", cd.connection)
        } else {
            "Chưa kết nối".to_string()
        };
        let conn_type = if cd.connection.contains("Dongle") {
            Some(ConnectionType::Dongle24G)
        } else if cd.connection.contains("Bluetooth") {
            Some(ConnectionType::Bluetooth)
        } else {
            Some(ConnectionType::Wired)
        };
        results.push(ScannedDevice {
            name: cd.name.clone(),
            is_connected,
            status_text,
            percentage: None,
            is_charging: false,
            is_stale: false,
            connection_type: conn_type,
            vid_pid: Some((cd.vid, cd.pid)),
            last_updated: ctx.timestamp_str.clone(),
            is_enabled: cd.enabled,
        });
    }

    results
}

/// Dùng cho cờ dòng lệnh `--scan-once` để kiểm tra chi tiết từng transport của thiết bị
pub fn scan_once_detailed() -> Vec<(String, Vec<(String, TransportKind, TransportState)>, ScannedDevice)> {
    let _scan_guard = SCAN_LOCK.lock().unwrap_or_else(|e| e.into_inner());

    let hid_devices = enumerate_all_hid_devices().unwrap_or_default();
    let bt_devices = scan_bluetooth_devices();
    let timestamp_str = current_time_str();

    let ctx = ScanContext {
        hid_devices,
        bt_devices,
        timestamp_str,
    };

    let mut guard = PROFILES.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(build_default_profiles());
    }

    let profiles = guard.as_mut().unwrap();
    let mut out = Vec::new();

    for profile in profiles.iter_mut() {
        let mut transport_details = Vec::new();
        for t in profile.transports.iter_mut() {
            let state = t.probe(&ctx);
            transport_details.push((t.name().to_string(), t.kind(), state));
        }
        let chosen = profile.probe(&ctx);
        out.push((profile.display_name.clone(), transport_details, chosen));
    }

    out
}

pub fn scan_discovered_new_devices() -> Vec<DiscoveredPeripheral> {
    let _scan_guard = SCAN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let hid_devices = enumerate_all_hid_devices().unwrap_or_default();
    let bt_devices = scan_bluetooth_devices();
    let timestamp_str = current_time_str();
    let ctx = ScanContext {
        hid_devices,
        bt_devices,
        timestamp_str,
    };
    auto_discover_peripherals(&ctx)
}

pub fn build_device_summary() -> String {
    format_summary(&scan_peripherals())
}

/// Tạo chuỗi tóm tắt từ danh sách thiết bị có sẵn
pub fn format_summary(devices: &[ScannedDevice]) -> String {
    let mut summary = String::new();
    for d in devices {
        let pct_str = match d.percentage {
            Some(p) if d.is_charging => format!("{}% ⚡", p),
            Some(p) => format!("{}%", p),
            None => d.status_text.clone(),
        };
        if d.percentage.is_some() {
            summary.push_str(&format!("• {}: {}\n", d.name, pct_str));
        } else {
            summary.push_str(&format!("• {}: {}\n", d.name, d.status_text));
        }
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyTransport {
        name: &'static str,
        kind: TransportKind,
        state: TransportState,
    }

    impl DeviceTransport for DummyTransport {
        fn name(&self) -> &str { self.name }
        fn kind(&self) -> TransportKind { self.kind }
        fn probe(&mut self, _ctx: &ScanContext) -> TransportState { self.state.clone() }
    }

    #[test]
    fn test_priority_wired_over_dongle_over_bluetooth() {
        let ctx = ScanContext {
            hid_devices: vec![],
            bt_devices: vec![],
            timestamp_str: "12:00:00".into(),
        };

        let t_wired = Box::new(DummyTransport {
            name: "Wired",
            kind: TransportKind::UsbWired,
            state: TransportState::Live(BatteryInfo {
                percentage: 100,
                is_charging: true,
                connection: ConnectionType::Wired,
                device_name: "Test Dev".into(),
            }),
        });

        let t_dongle = Box::new(DummyTransport {
            name: "Dongle",
            kind: TransportKind::Dongle24G,
            state: TransportState::Live(BatteryInfo {
                percentage: 85,
                is_charging: false,
                connection: ConnectionType::Dongle24G,
                device_name: "Test Dev".into(),
            }),
        });

        let t_bt = Box::new(DummyTransport {
            name: "BT",
            kind: TransportKind::Bluetooth,
            state: TransportState::Live(BatteryInfo {
                percentage: 80,
                is_charging: false,
                connection: ConnectionType::Bluetooth,
                device_name: "Test Dev".into(),
            }),
        });

        let mut profile = DeviceProfile::new(DeviceKind::Gamepad, "Test Dev", vec![t_dongle, t_bt, t_wired]);
        let scanned = profile.probe(&ctx);

        assert_eq!(scanned.percentage, Some(100));
        assert_eq!(scanned.connection_type, Some(ConnectionType::Wired));
        assert!(scanned.is_charging);
    }

    #[test]
    fn test_present_no_battery_fallback() {
        let ctx = ScanContext {
            hid_devices: vec![],
            bt_devices: vec![],
            timestamp_str: "12:00:00".into(),
        };

        let t_dongle = Box::new(DummyTransport {
            name: "Dongle",
            kind: TransportKind::Dongle24G,
            state: TransportState::PresentNoBattery("Dongle cắm nhưng tắt".into()),
        });

        let mut profile = DeviceProfile::new(DeviceKind::Headset, "Test Headset", vec![t_dongle]);
        let scanned = profile.probe(&ctx);

        assert_eq!(scanned.percentage, None);
        assert_eq!(scanned.is_connected, true);
        assert_eq!(scanned.status_text, "Dongle cắm nhưng tắt");
        assert_eq!(scanned.connection_type, Some(ConnectionType::Dongle24G));
    }
}
