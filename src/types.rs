use std::fmt;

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

#[derive(Debug, Clone)]
pub struct BatteryInfo {
    pub percentage: u8,
    pub is_charging: bool,
    pub connection: ConnectionType,
    pub device_name: String,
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
