// Protocol for ATK X1 Mouse (Nearlink 2.4G Dongle & Wired USB & Bluetooth)
// Dongle: VID 0x373B, PID 0x10C9 (Nearlink Mouse Dongle)
// Wired:  VID 0x373B, PID 0x1106 (ATK X1 S Nearlink)
// Usage Page: 0xFF02, 17-byte reports (ID: 0x08, CMD: 0x04)

use crate::debug_log::log_debug;
use crate::hid_util::{with_path_lock, DiscoveredDevice, SafeHidHandle};
use crate::protocols::bt_battery::find_bluetooth_battery;
use crate::protocols::{BatteryDevice, DeviceTransport, ScanContext, TransportKind, TransportState};
use crate::types::{current_epoch_secs, BatteryError, BatteryInfo, BatterySource, ConnectionType};

// Win32 FFI for HidD_SetOutputReport (thử thay thế WriteFile)
use std::ffi::c_void;
extern "system" {
    fn LoadLibraryA(name: *const u8) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    fn GetLastError() -> u32;
}
type FnSetOutputReport = unsafe extern "system" fn(
    device: *mut c_void,
    report_buffer: *const c_void,
    report_buffer_length: u32,
) -> u8;

/// Thử HidD_SetOutputReport, trả về Ok(()) nếu thành công.
/// Nếu hid.dll chưa được load thì bỏ qua.
unsafe fn try_set_output_report(handle: *mut c_void, buf: &[u8]) -> Result<(), u32> {
    let lib = LoadLibraryA(b"hid.dll\0".as_ptr());
    if lib.is_null() { return Err(0xDEAD); }
    let proc = GetProcAddress(lib, b"HidD_SetOutputReport\0".as_ptr());
    if proc.is_null() { return Err(0xDEAD); }
    let f: FnSetOutputReport = std::mem::transmute(proc);
    let ok = f(handle, buf.as_ptr() as *const c_void, buf.len() as u32);
    if ok != 0 { Ok(()) } else { Err(GetLastError()) }
}

pub struct AtkX1Mouse;

impl AtkX1Mouse {
    pub fn new() -> Self { Self }
}

impl BatteryDevice for AtkX1Mouse {
    fn device_name(&self) -> &str {
        "Chuột ATK X1"
    }

    fn read_battery(&mut self) -> Result<BatteryInfo, BatteryError> {
        let ctx = ScanContext {
            hid_devices: crate::hid_util::enumerate_all_hid_devices()?,
            bt_devices: crate::protocols::bt_battery::scan_bluetooth_devices(),
            timestamp_str: "".into(),
        };
        let mut wired = AtkX1WiredTransport::new();
        if let TransportState::Live(info) = wired.probe(&ctx) {
            return Ok(info);
        }
        let mut dongle = AtkX1DongleTransport::new();
        if let TransportState::Live(info) = dongle.probe(&ctx) {
            return Ok(info);
        }
        let mut bt = AtkX1BtTransport::new();
        if let TransportState::Live(info) = bt.probe(&ctx) {
            return Ok(info);
        }
        Err(BatteryError::DeviceNotFound)
    }
}

pub const ATK_VID: u16 = 0x373B;
pub const ATK_X1_DONGLE_PID: u16 = 0x10C9;
pub const ATK_X1_WIRED_PID: u16 = 0x1106;

const REPORT_LEN: usize = 17;
const CMD_BATTERY: u8 = 0x04;
const REPORT_ID: u8 = 0x08;

fn checksum(cmd: u8) -> u8 {
    0x4Du8.wrapping_sub(cmd)
}

/// Phân tích gói phản hồi 17 byte của ATK X1:
/// - resp[0] == 0x08, resp[1] == 0x04
/// - resp[16] == (0x55 - sum(resp[..16])) & 0xFF
/// - resp[6] = % pin
/// - resp[8..10] = mV big-endian
/// Lưu ý: Chưa suy diễn resp[7] là đang sạc nếu chưa có bằng chứng thực nghiệm.
pub fn parse_atk_x1_battery_response(resp: &[u8]) -> Option<(u8, u16)> {
    if resp.len() < REPORT_LEN {
        return None;
    }
    if resp[0] != REPORT_ID || resp[1] != CMD_BATTERY {
        return None;
    }
    let sum16: i32 = resp[..16].iter().map(|&b| b as i32).sum();
    let expected_cksum = (0x55i32 - sum16).rem_euclid(256) as u8;
    if resp[16] != expected_cksum {
        log_debug(&format!(
            "ATK X1 checksum mismatch: got 0x{:02X}, expected 0x{:02X} | data={:02X?}",
            resp[16], expected_cksum, &resp[..17]
        ));
        return None;
    }
    let percentage = resp[6].min(100);
    let voltage_mv = u16::from_be_bytes([resp[8], resp[9]]);

    // Đối chiếu % và mV (Li-Po 1S thường nằm trong ~3300..4250 mV)
    if (percentage == 0 && voltage_mv > 3700)
        || (percentage >= 95 && voltage_mv < 3600)
        || voltage_mv < 2500
        || voltage_mv > 4500
    {
        log_debug(&format!(
            "ATK X1 warning: % ({}%) và voltage_mv ({} mV) có dấu hiệu mâu thuẫn; giữ giá trị đo trực tiếp.",
            percentage, voltage_mv
        ));
    }
    Some((percentage, voltage_mv))
}

fn query_ff02_battery(dev: &DiscoveredDevice, conn: ConnectionType) -> Result<BatteryInfo, BatteryError> {
    with_path_lock(&dev.path, || query_ff02_battery_inner(dev, conn))
}

fn query_ff02_battery_inner(dev: &DiscoveredDevice, conn: ConnectionType) -> Result<BatteryInfo, BatteryError> {
    // Nếu gặp Win32=5 khi mở, thử lại 2 lần cách nhau 300ms, rồi báo lý do cụ thể (không ghi "đang ngủ")
    let handle = SafeHidHandle::open_read_write_retry(&dev.path_u16, 2, 300)?;

    let mut out = [0u8; REPORT_LEN];
    out[0] = REPORT_ID;
    out[1] = CMD_BATTERY;
    out[REPORT_LEN - 1] = checksum(CMD_BATTERY);

    log_debug(&format!(
        "ATK X1 write -> path={} buf={:02X?}",
        dev.path, &out[..4]
    ));

    // Thử 1: WriteFile với 3 mức timeout
    let write_ok = {
        let mut ok = false;
        for &tms in &[80u32, 300, 1000] {
            match handle.write_timeout(&out, tms) {
                Ok(_) => {
                    log_debug(&format!("ATK X1 WriteFile OK (timeout={}ms)", tms));
                    ok = true;
                    break;
                }
                Err(BatteryError::Timeout) => {
                    log_debug(&format!("ATK X1 WriteFile TIMEOUT (timeout={}ms)", tms));
                }
                Err(BatteryError::IoError(ref s)) => {
                    // Trích mã Win32 từ chuỗi "WriteFile failed: NNN"
                    let code: u32 = s.split(':').last()
                        .and_then(|s| s.trim().parse().ok())
                        .unwrap_or(0);
                    log_debug(&format!(
                        "ATK X1 WriteFile ERROR (timeout={}ms): {} | Win32={}", tms, s, code
                    ));
                    // Nếu lỗi không phải IO_PENDING thì không cần thử timeout dài hơn
                    break;
                }
                Err(ref e) => {
                    log_debug(&format!("ATK X1 WriteFile OTHER error (timeout={}ms): {}", tms, e));
                    break;
                }
            }
        }
        ok
    };

    // Thử 2: HidD_SetOutputReport nếu WriteFile thất bại
    if !write_ok {
        let sor_result = unsafe {
            try_set_output_report(handle.handle, &out)
        };
        match sor_result {
            Ok(()) => {
                log_debug("ATK X1 HidD_SetOutputReport OK (WriteFile đã thất bại)");
            }
            Err(0xDEAD) => {
                log_debug("ATK X1 HidD_SetOutputReport: hid.dll không tải được");
                return Err(BatteryError::ProtocolError(
                    "Gửi lệnh thất bại (WriteFile + SetOutputReport đều lỗi, hid.dll N/A)".into()
                ));
            }
            Err(code) => {
                log_debug(&format!(
                    "ATK X1 HidD_SetOutputReport FAILED: Win32={}", code
                ));
                return Err(BatteryError::ProtocolError(format!(
                    "Gửi lệnh thất bại (WriteFile lỗi; SetOutputReport Win32={})", code
                )));
            }
        }
    }

    let start = std::time::Instant::now();
    let mut resp = [0u8; REPORT_LEN];
    let mut received_any = false;
    let mut last_header = (0u8, 0u8);
    let mut resent_wake = false;

    // Đọc lặp trong khoảng ~1.5 giây, bỏ qua các report khác cho đến khi nhận được [0x08, 0x04]
    while start.elapsed() < std::time::Duration::from_millis(1500) {
        // Nếu sau 250ms chưa nhận được report nào và chưa gửi lại, gửi xung wake-up thứ 2 để đánh thức chuột
        if !resent_wake && !received_any && start.elapsed() >= std::time::Duration::from_millis(250) {
            resent_wake = true;
            let _ = handle.write_timeout(&out, 80);
        }

        match handle.read_timeout(&mut resp, 150) {
            Ok(n) => {
                if n >= 2 {
                    received_any = true;
                    last_header = (resp[0], resp[1]);
                    log_debug(&format!(
                        "ATK X1 read n={} hdr=[{:02X},{:02X}] data={:02X?}",
                        n, resp[0], resp[1], &resp[2..n.min(8)]
                    ));
                    if let Some((percentage, voltage_mv)) = parse_atk_x1_battery_response(&resp[..n]) {
                        log_debug(&format!(
                            "ATK X1 pin: {}%, voltage: {} mV, byte[7]=0x{:02X}",
                            percentage, voltage_mv, resp[7]
                        ));
                        return Ok(BatteryInfo {
                            percentage,
                            is_charging: false,
                            voltage_mv: Some(voltage_mv),
                            source: BatterySource::Direct,
                            measured_at: current_epoch_secs(),
                            connection: conn,
                            device_name: "Chuột ATK X1".into(),
                        });
                    }
                }
            }
            Err(BatteryError::Timeout) => {
                // Tiếp tục đọc cho đến khi hết 1.5s
            }
            Err(e) => {
                log_debug(&format!("ATK X1 read error: {}", e));
                return Err(BatteryError::ProtocolError(format!("Lỗi đọc HID: {}", e)));
            }
        }
    }

    if received_any {
        Err(BatteryError::ProtocolError(format!(
            "Phản hồi sai tiêu đề [{:02X},{:02X}]",
            last_header.0, last_header.1
        )))
    } else {
        Err(BatteryError::ProtocolError("Chuột tạm nghỉ (Sleep)".into()))
    }
}

// ─── 1. Cáp USB (Wired Transport) ───────────────────────────────────────────

pub struct AtkX1WiredTransport;

impl AtkX1WiredTransport {
    pub fn new() -> Self { Self }
}

impl DeviceTransport for AtkX1WiredTransport {
    fn name(&self) -> &str { "Cáp USB" }
    fn kind(&self) -> TransportKind { TransportKind::UsbWired }

    fn probe(&mut self, ctx: &ScanContext) -> TransportState {
        let wired_devs: Vec<&DiscoveredDevice> = ctx.hid_devices
            .iter()
            .filter(|d| d.vid == ATK_VID && d.pid == ATK_X1_WIRED_PID)
            .collect();

        if wired_devs.is_empty() {
            return TransportState::NotPresent;
        }

        // Tìm interface FF02 với report 17 bytes (col05)
        if let Some(target) = wired_devs.iter().find(|d| {
            d.usage_page == 0xFF02
                && (d.output_report_length == REPORT_LEN as u16 || d.input_report_length == REPORT_LEN as u16)
        }) {
            match query_ff02_battery(target, ConnectionType::Wired) {
                Ok(info) => TransportState::Live(info),
                Err(e) => TransportState::PresentNoBattery(format!("Cáp USB - {}", e)),
            }
        } else {
            TransportState::PresentNoBattery("Cáp USB - Không tìm thấy interface FF02".into())
        }
    }
}

// ─── 2. Dongle 2.4G (Wireless Transport) ────────────────────────────────────

pub struct AtkX1DongleTransport;

impl AtkX1DongleTransport {
    pub fn new() -> Self { Self }
}

impl DeviceTransport for AtkX1DongleTransport {
    fn name(&self) -> &str { "Nearlink 2.4G" }
    fn kind(&self) -> TransportKind { TransportKind::Dongle24G }

    fn probe(&mut self, ctx: &ScanContext) -> TransportState {
        let dongle_devs: Vec<&DiscoveredDevice> = ctx.hid_devices
            .iter()
            .filter(|d| d.vid == ATK_VID && d.pid == ATK_X1_DONGLE_PID)
            .collect();

        if dongle_devs.is_empty() {
            return TransportState::NotPresent;
        }

        // Ưu tiên chính xác col05 hoặc interface FF02 17-byte (tránh nhầm col02 2-byte)
        let target = dongle_devs.iter().find(|d| {
            d.usage_page == 0xFF02
                && (d.output_report_length == REPORT_LEN as u16 || d.input_report_length == REPORT_LEN as u16)
        }).or_else(|| {
            dongle_devs.iter().find(|d| d.path.to_lowercase().contains("col05"))
        }).copied();

        if let Some(target_dev) = target {
            match query_ff02_battery(target_dev, ConnectionType::Dongle24G) {
                Ok(info) => TransportState::Live(info),
                Err(e) => TransportState::PresentNoBattery(format!("Dongle 2.4G - {}", e)),
            }
        } else {
            TransportState::PresentNoBattery("Dongle 2.4G - Không tìm thấy interface FF02".into())
        }
    }
}

// ─── 3. Bluetooth Transport ─────────────────────────────────────────────────

pub struct AtkX1BtTransport;

impl AtkX1BtTransport {
    pub fn new() -> Self { Self }
}

impl DeviceTransport for AtkX1BtTransport {
    fn name(&self) -> &str { "Bluetooth" }
    fn kind(&self) -> TransportKind { TransportKind::Bluetooth }

    fn probe(&mut self, ctx: &ScanContext) -> TransportState {
        if let Some((pct, charging, _matched_name)) = find_bluetooth_battery(&ctx.bt_devices, &["ATK", "X1"], None) {
            TransportState::Live(BatteryInfo {
                percentage: pct,
                is_charging: charging,
                voltage_mv: None,
                source: BatterySource::WindowsPnp,
                measured_at: current_epoch_secs(),
                connection: ConnectionType::Bluetooth,
                device_name: "Chuột ATK X1".into(),
            })
        } else {
            let connected = ctx.bt_devices.iter().any(|d| {
                d.is_connected && (d.name.to_uppercase().contains("ATK") || d.name.to_uppercase().contains("X1"))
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

    #[test]
    fn test_atk_x1_checksum_and_voltage_from_probe() {
        // Dữ liệu thật từ probe_hidmon_test_dongle_col05.txt:
        // [08, 04, 00, 00, 00, 02, 5F, 00, 0F, F3, 00, 00, 00, 00, 00, 00, E6]
        let resp = [0x08, 0x04, 0x00, 0x00, 0x00, 0x02, 0x5F, 0x00, 0x0F, 0xF3, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xE6];
        let parsed = parse_atk_x1_battery_response(&resp).expect("Valid checksum must parse");
        assert_eq!(parsed.0, 95);
        assert_eq!(parsed.1, 4083);

        // Sai checksum phải bị bỏ qua
        let mut bad = resp;
        bad[16] = 0xE5;
        assert!(parse_atk_x1_battery_response(&bad).is_none());
    }
}
