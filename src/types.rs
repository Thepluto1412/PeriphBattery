use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn current_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionType {
    Wired,
    Dongle24G,
    Bluetooth,
}

impl fmt::Display for ConnectionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConnectionType::Wired => write!(f, "Cáp USB"),
            ConnectionType::Dongle24G => write!(f, "Dongle 2.4G"),
            ConnectionType::Bluetooth => write!(f, "Bluetooth"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatterySource {
    Direct,
    WindowsPnp,
    Estimated,
    Cached,
}

impl fmt::Display for BatterySource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BatterySource::Direct => write!(f, "Direct"),
            BatterySource::WindowsPnp => write!(f, "WindowsPnp"),
            BatterySource::Estimated => write!(f, "Estimated"),
            BatterySource::Cached => write!(f, "Cached"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct BatteryReading {
    pub percent: u8,
    pub charging: bool,
    pub voltage_mv: Option<u16>,
    pub source: BatterySource,
    pub measured_at: u64,
}

impl BatteryReading {
    pub fn age_secs(&self) -> u64 {
        current_epoch_secs().saturating_sub(self.measured_at)
    }

    pub fn is_stale(&self) -> bool {
        self.source == BatterySource::Cached || self.age_secs() > 600
    }

    pub fn format_age(&self) -> String {
        if self.measured_at == 0 {
            return "Không rõ".to_string();
        }
        let age = self.age_secs();
        if age < 5 {
            "Vừa xong".to_string()
        } else if age < 60 {
            format!("{}s trước", age)
        } else if age < 3600 {
            format!("{} phút trước", age / 60)
        } else {
            format!("{} giờ trước", age / 3600)
        }
    }
}

#[derive(Debug, Clone)]
pub struct BatteryInfo {
    pub percentage: u8,
    pub is_charging: bool,
    pub voltage_mv: Option<u16>,
    pub source: BatterySource,
    pub measured_at: u64,
    pub connection: ConnectionType,
    pub device_name: String,
}

impl BatteryInfo {
    pub fn to_reading(&self) -> BatteryReading {
        BatteryReading {
            percent: self.percentage,
            charging: self.is_charging,
            voltage_mv: self.voltage_mv,
            source: self.source,
            measured_at: self.measured_at,
        }
    }
}

impl fmt::Display for BatteryInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} - {}% - {} - {}",
            self.device_name,
            self.percentage,
            self.connection,
            if self.is_charging { "Đang sạc" } else { "Dùng pin" }
        )
    }
}

#[derive(Debug)]
pub enum BatteryError {
    DeviceNotFound,
    AccessDenied(String),
    IoError(String),
    ProtocolError(String),
    Timeout,
}

impl fmt::Display for BatteryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BatteryError::DeviceNotFound => write!(f, "Thiết bị không kết nối"),
            BatteryError::AccessDenied(msg) => write!(f, "Truy cập bị từ chối: {}", msg),
            BatteryError::IoError(msg) => write!(f, "Lỗi I/O: {}", msg),
            BatteryError::ProtocolError(msg) => write!(f, "Lỗi giao thức: {}", msg),
            BatteryError::Timeout => write!(f, "Hết thời gian chờ (Timeout)"),
        }
    }
}

impl std::error::Error for BatteryError {}
