pub mod atk_x1;
pub mod bt_battery;
pub mod cmedia;
pub mod discovery;
pub mod hid_battery;
pub mod logitech;
pub mod ds4;
pub mod l30_pro;
pub mod steelseries;

pub use discovery::{auto_discover_all_peripherals, lookup_vendor_name};

use std::sync::Mutex;

use crate::hid_util::{enumerate_all_hid_devices, DiscoveredDevice};
use crate::types::{BatteryInfo, BatteryReading, BatterySource, ConnectionType};
use crate::ui::device_icon::DeviceKind;
use bt_battery::{scan_bluetooth_devices, BtDeviceInfo};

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
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub kind: DeviceKind,
    pub is_connected: bool,
    pub status_text: String,
    pub percentage: Option<u8>,
    pub is_charging: bool,
    pub reading: Option<BatteryReading>,
    pub connection_type: Option<ConnectionType>,
    pub vid_pid: Option<(u16, u16)>,
    pub last_updated: String,
    pub is_enabled: bool,
}

impl ScannedDevice {
    pub fn is_stale(&self) -> bool {
        self.reading.as_ref().map(|r| r.is_stale()).unwrap_or(false)
    }
}

pub struct DeviceProfile {
    pub kind: DeviceKind,
    pub display_name: String,
    pub transports: Vec<Box<dyn DeviceTransport>>,
    pub last_live_kind: Option<TransportKind>,
    pub last_valid_battery: Option<(u8, bool, u64)>,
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

    /// Khoá cache theo từng thiết bị (không dùng chung theo loại, tránh 2 thiết bị cùng loại ghi đè nhau).
    /// Thay các ký tự phân cách của battery_cache.ini để không làm hỏng file.
    fn cache_key(&self) -> String {
        let safe: String = self
            .display_name
            .chars()
            .map(|c| if c == '=' || c == ',' || c == '\n' || c == '\r' { '_' } else { c })
            .collect();
        format!("profile_{}", safe)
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

        // 1. Ưu tiên các transport trả Live (đọc được pin tươi): Có dây > Dongle > Bluetooth
        if !live_results.is_empty() {
            live_results.sort_by_key(|(kind, _)| kind.priority());
            let (chosen_kind, info) = live_results.into_iter().next().unwrap();
            self.last_live_kind = Some(chosen_kind);
            self.last_valid_battery = Some((info.percentage, info.is_charging, info.measured_at));

            crate::config::save_cached_battery(&self.cache_key(), info.percentage, info.measured_at);

            let charge_str = if info.is_charging { " ⚡" } else { "" };
            let status_text = format!("{}%{} ({})", info.percentage, charge_str, info.connection);

            return ScannedDevice {
                id: format!("{:?}", self.kind),
                name: self.display_name.clone(),
                vendor: "".into(),
                kind: self.kind,
                is_connected: true,
                status_text,
                percentage: Some(info.percentage),
                is_charging: info.is_charging,
                reading: Some(info.to_reading()),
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

            if self.last_valid_battery.is_none() {
                if let Some((cached_pct, cached_ts)) = crate::config::load_cached_battery(&self.cache_key()) {
                    self.last_valid_battery = Some((cached_pct, false, cached_ts));
                }
            }

            let (pct, charging, reading, status) = if let Some((last_pct, last_chg, ts)) = self.last_valid_battery {
                let r = BatteryReading {
                    percent: last_pct,
                    charging: last_chg,
                    voltage_mv: None,
                    source: BatterySource::Cached,
                    measured_at: ts,
                };
                let full_status = format!("{}% (Lưu - {})", last_pct, r.format_age());
                (Some(last_pct), last_chg, Some(r), full_status)
            } else {
                (None, false, None, reason)
            };

            return ScannedDevice {
                id: format!("{:?}", self.kind),
                name: self.display_name.clone(),
                vendor: "".into(),
                kind: self.kind,
                is_connected: true,
                status_text: status,
                percentage: pct,
                is_charging: charging,
                reading,
                connection_type: Some(conn_type),
                vid_pid: None,
                last_updated: ctx.timestamp_str.clone(),
                is_enabled: true,
            };
        }

        // 3. Toàn bộ transport đều NotPresent
        self.last_live_kind = None;
        self.last_valid_battery = None;

        ScannedDevice {
            id: format!("{:?}", self.kind),
            name: self.display_name.clone(),
            vendor: "".into(),
            kind: self.kind,
            is_connected: false,
            status_text: "Chưa kết nối".into(),
            percentage: None,
            is_charging: false,
            reading: None,
            connection_type: None,
            vid_pid: None,
            last_updated: ctx.timestamp_str.clone(),
            is_enabled: true,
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

    auto_discover_all_peripherals(&ctx)
}

pub fn scan_discovered_new_devices() -> Vec<ScannedDevice> {
    let all = scan_peripherals();
    all.into_iter().filter(|d| !d.is_enabled).collect()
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
                voltage_mv: None,
                source: BatterySource::Direct,
                measured_at: crate::types::current_epoch_secs(),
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
                voltage_mv: None,
                source: BatterySource::Direct,
                measured_at: crate::types::current_epoch_secs(),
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
                voltage_mv: None,
                source: BatterySource::Direct,
                measured_at: crate::types::current_epoch_secs(),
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
