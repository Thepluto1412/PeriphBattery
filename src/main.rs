#![windows_subsystem = "windows"]

use std::env;
use battery_hub::debug_log::{log_debug, set_debug_enabled};
use battery_hub::protocols::{build_device_summary, scan_peripherals};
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
        println!("           BATTERYHUB - BÁO CÁO HÀNG CHỜ NGOẠI VI (--scan-once)                ");
        println!("================================================================================");
        let queue_devs = scan_peripherals();
        if queue_devs.is_empty() {
            println!("Không phát hiện thiết bị ngoại vi nào.");
        } else {
            for (idx, nd) in queue_devs.iter().enumerate() {
                let hw_str = nd.vid_pid.map(|(v, p)| format!("VID: {:04X}, PID: {:04X}", v, p))
                    .unwrap_or_else(|| nd.id.clone());
                let pct_str = nd.percentage.map(|p| format!("{}%", p))
                    .unwrap_or_else(|| "N/A".into());
                let conn_str = nd.connection_type.map(|c| format!("{}", c)).unwrap_or_else(|| "N/A".into());

                println!("Thiết bị #{}: {} [{}]", idx + 1, nd.name, nd.id);
                println!("  -> Hãng SX:      {}", nd.vendor);
                println!("  -> Phân loại:    {}", nd.kind);
                println!("  -> Kiểu kết nối: {}", conn_str);
                println!("  -> Nhận diện:    {}", hw_str);
                println!("  -> Mức pin:      {}", pct_str);
                println!("  -> Trạng thái:   {}", nd.status_text);
                println!("  -> Hiển thị:     {}", if nd.is_enabled { "Đã bật (Taskbar)" } else { "Đang chờ (Chưa bật)" });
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
