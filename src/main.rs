#![windows_subsystem = "windows"]

use std::env;
use battery_hub::debug_log::{log_debug, set_debug_enabled};
use battery_hub::protocols::{build_device_summary, scan_once_detailed, TransportState};
use battery_hub::ui::settings::show_settings_window;
use battery_hub::ui::tray::run_tray_app;

#[link(name = "kernel32")]
extern "system" {
    fn AttachConsole(dw_process_id: u32) -> i32;
    fn SetConsoleOutputCP(wCodePageID: u32) -> i32;
}
const ATTACH_PARENT_PROCESS: u32 = 0xFFFFFFFF;
const CP_UTF8: u32 = 65001;

fn main() {
    let args: Vec<String> = env::args().collect();

    // Kiểm tra cờ --debug
    if args.iter().any(|a| a == "--debug" || a == "-d") {
        set_debug_enabled(true);
        log_debug("Khởi chạy ứng dụng với cờ --debug");
    }

    // Kiểm tra cờ --scan-once: in báo cáo quét ra console rồi thoát
    if args.iter().any(|a| a == "--scan-once" || a == "-1") {
        unsafe {
            AttachConsole(ATTACH_PARENT_PROCESS);
            // Đảm bảo console đọc UTF-8 (tiếng Việt hiển thị đúng)
            SetConsoleOutputCP(CP_UTF8);
        }
        println!();
        println!("================================================================================");
        println!("                   BATTERYHUB - SINGLE SCAN REPORT (--scan-once)                ");
        println!("================================================================================");

        let details = scan_once_detailed();
        for (dev_name, transports, chosen) in details {
            println!("Thiết bị: {}", dev_name);
            println!("  [Chi tiết các Transport]:");
            for (t_name, t_kind, state) in transports {
                let state_desc = match state {
                    TransportState::NotPresent => "NotPresent (Không phát hiện)".to_string(),
                    TransportState::PresentNoBattery(reason) => format!("PresentNoBattery ({})", reason),
                    TransportState::Live(info) => format!(
                        "Live ({}%, sạc: {}, {})",
                        info.percentage,
                        if info.is_charging { "Có" } else { "Không" },
                        info.connection
                    ),
                };
                println!("    • {:<12} ({:<10}) -> {}", t_name, format!("{}", t_kind), state_desc);
            }

            println!("  [Kết quả chọn đường]:");
            let pct_str = match chosen.percentage {
                Some(p) if chosen.is_stale => format!("{}% (pin cũ)", p),
                Some(p) => format!("{}%", p),
                None => "N/A".to_string(),
            };
            let conn_str = chosen.connection_type.map(|c| format!("{}", c)).unwrap_or_else(|| "Chưa kết nối".into());
            println!("    -> Kết nối:    {}", if chosen.is_connected { "Đang kết nối" } else { "Ngắt kết nối" });
            println!("    -> Chế độ:     {}", conn_str);
            println!("    -> Mức pin:    {}", pct_str);
            println!("    -> Đang sạc:   {}", if chosen.is_charging { "Có" } else { "Không" });
            println!("    -> Trạng thái: {}", chosen.status_text);
            println!("--------------------------------------------------------------------------------");
        }

        println!();
        println!("================================================================================");
        println!("                   TỰ ĐỘNG NHẬN DIỆN THIẾT BỊ NGOẠI VI MỚI                      ");
        println!("================================================================================");
        let new_devs = battery_hub::protocols::scan_discovered_new_devices();
        if new_devs.is_empty() {
            println!("Không phát hiện thêm thiết bị ngoại vi phụ nào ngoài danh sách chính.");
        } else {
            for (idx, nd) in new_devs.iter().enumerate() {
                let hw_str = nd.vid_pid.map(|(v, p)| format!("VID: {:04X}, PID: {:04X}", v, p))
                    .or_else(|| nd.mac.as_ref().map(|m| format!("MAC: {}", m)))
                    .unwrap_or_else(|| "N/A".into());
                let pct_str = nd.percentage.map(|p| format!("{}%", p))
                    .unwrap_or_else(|| if nd.is_wired_direct { "Nguồn cáp USB ⚡".into() } else { "N/A".into() });

                println!("Thiết bị #{}: {}", idx + 1, nd.display_name);
                println!("  -> Hãng SX:      {}", nd.vendor);
                println!("  -> Model:        {}", nd.model);
                println!("  -> Phân loại:    {}", nd.kind);
                println!("  -> Kiểu kết nối: {}", nd.connection);
                println!("  -> Nhận diện:    {}", hw_str);
                println!("  -> Mức pin:      {}", pct_str);
                println!("  -> Trạng thái:   {}", nd.status_text);
                println!("--------------------------------------------------------------------------------");
            }
        }

        println!("Hoàn thành quét đơn (--scan-once).");
        println!();
        return;
    }

    if args.len() > 1 && (args[1] == "--settings" || args[1] == "-s" || args[1] == "/settings") {
        let summary = build_device_summary();
        show_settings_window(Some(&summary));
        return;
    }

    // Nếu chạy khi khởi động máy (--silent hoặc --tray), app chạy ngầm không hiện cửa sổ.
    // Nếu người dùng bấm phím tắt hoặc mở app thủ công, mở ngay cửa sổ bảng điều khiển!
    let is_silent = args.iter().any(|a| a == "--silent" || a == "--tray" || a == "-s");
    run_tray_app(!is_silent);
}
