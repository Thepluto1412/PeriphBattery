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
        println!("==========================================================================================");
        let queue_devs = scan_peripherals();
        if queue_devs.is_empty() {
            println!("Không phát hiện thiết bị ngoại vi nào.");
        } else {
            println!(
                "{:<26} | {:<10} | {:<5} | {:<7} | {:<14} | {}",
                "Thiết bị", "Nguồn", "%", "mV", "Tuổi dữ liệu", "Chế độ"
            );
            println!("------------------------------------------------------------------------------------------");
            for nd in &queue_devs {
                let (src_str, pct_str, mv_str, age_str) = if let Some(ref r) = nd.reading {
                    (
                        format!("{}", r.source),
                        format!("{}%", r.percent),
                        r.voltage_mv.map(|v| format!("{}", v)).unwrap_or_else(|| "-".into()),
                        r.format_age(),
                    )
                } else {
                    ("-".into(), "-".into(), "-".into(), "-".into())
                };
                let conn_str = nd.connection_type.map(|c| format!("{}", c)).unwrap_or_else(|| "-".into());
                let name_cut: String = nd.name.chars().take(26).collect();
                println!(
                    "{:<26} | {:<10} | {:<5} | {:<7} | {:<14} | {}",
                    name_cut, src_str, pct_str, mv_str, age_str, conn_str
                );
            }
            println!("==========================================================================================");
            for (idx, nd) in queue_devs.iter().enumerate() {
                let hw_str = nd.vid_pid.map(|(v, p)| format!("VID: {:04X}, PID: {:04X}", v, p))
                    .unwrap_or_else(|| nd.id.clone());
                println!(
                    "#{}: {} [{}] | {} | {} | Hiển thị: {}",
                    idx + 1,
                    nd.name,
                    hw_str,
                    nd.kind,
                    nd.status_text,
                    if nd.is_enabled { "Taskbar" } else { "Chờ" }
                );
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
    // Lưu ý: "-s" đã dành cho --settings ở trên nên không dùng làm viết tắt cho --silent.
    let is_silent = args.iter().any(|a| a == "--silent" || a == "--tray");
    run_tray_app(!is_silent);
}
