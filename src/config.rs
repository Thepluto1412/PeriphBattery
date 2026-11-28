use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceSetting {
    pub id: String,                    // vd "373B_10C9", "0D8C_0370", "054C_09CC", "0C45_760A", "1038_12E0", etc.
    pub custom_name: Option<String>,
    pub custom_kind: Option<String>,   // "mouse", "headset", "keyboard", "gamepad"
    pub custom_conn: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub poll_interval_secs: u32,
    pub autostart: bool,
    pub low_battery_warning: bool,
    pub hide_disconnected: bool,
    pub promote_registry: bool,
    pub devices: Vec<DeviceSetting>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            poll_interval_secs: 60,
            autostart: true,
            low_battery_warning: true,
            hide_disconnected: false,
            promote_registry: false,
            devices: Vec::new(),
        }
    }
}

pub fn get_config_dir() -> PathBuf {
    if let Ok(app_data) = std::env::var("APPDATA") {
        let p = PathBuf::from(app_data).join("BatteryHub");
        let _ = fs::create_dir_all(&p);
        p
    } else {
        PathBuf::from(".")
    }
}

pub fn get_config_path() -> PathBuf {
    get_config_dir().join("config.ini")
}

impl AppConfig {
    pub fn is_device_enabled(&self, id: &str) -> bool {
        if let Some(dev) = self.devices.iter().find(|d| d.id.eq_ignore_ascii_case(id)) {
            dev.enabled
        } else {
            // Mặc định tích chọn cho 4 thiết bị phần cứng phổ biến ban đầu
            id.eq_ignore_ascii_case("373B_10C9")
                || id.eq_ignore_ascii_case("373B_1106")
                || id.eq_ignore_ascii_case("0D8C_0370")
                || id.eq_ignore_ascii_case("054C_09CC")
                || id.eq_ignore_ascii_case("054C_05C4")
                || id.eq_ignore_ascii_case("0C45_760A")
                || id.to_uppercase().contains("F41485FAF059")
        }
    }

    pub fn set_device_enabled(&mut self, id: &str, enabled: bool) {
        if let Some(dev) = self.devices.iter_mut().find(|d| d.id.eq_ignore_ascii_case(id)) {
            dev.enabled = enabled;
        } else {
            self.devices.push(DeviceSetting {
                id: id.to_string(),
                custom_name: None,
                custom_kind: None,
                custom_conn: None,
                enabled,
            });
        }
    }

    pub fn get_device_setting(&self, id: &str) -> Option<&DeviceSetting> {
        self.devices.iter().find(|d| d.id.eq_ignore_ascii_case(id))
    }

    pub fn update_device_info(
        &mut self,
        id: &str,
        name: Option<String>,
        kind: Option<String>,
        conn: Option<String>,
        enabled: Option<bool>,
    ) {
        if let Some(dev) = self.devices.iter_mut().find(|d| d.id.eq_ignore_ascii_case(id)) {
            if name.is_some() { dev.custom_name = name; }
            if kind.is_some() { dev.custom_kind = kind; }
            if conn.is_some() { dev.custom_conn = conn; }
            if let Some(en) = enabled { dev.enabled = en; }
        } else {
            self.devices.push(DeviceSetting {
                id: id.to_string(),
                custom_name: name,
                custom_kind: kind,
                custom_conn: conn,
                enabled: enabled.unwrap_or(true),
            });
        }
    }

    pub fn load() -> Self {
        let path = get_config_path();
        if let Ok(content) = fs::read_to_string(&path) {
            let mut cfg = Self::default();
            for line in content.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with('#') || trimmed.is_empty() {
                    continue;
                }
                if let Some((k, v)) = trimmed.split_once('=') {
                    let key = k.trim();
                    let val = v.trim();
                    match key {
                        "poll_interval_secs" => {
                            if let Ok(num) = val.parse::<u32>() {
                                cfg.poll_interval_secs = num;
                            }
                        }
                        "autostart" => {
                            cfg.autostart = val == "true" || val == "1";
                        }
                        "low_battery_warning" => {
                            cfg.low_battery_warning = val == "true" || val == "1";
                        }
                        "hide_disconnected" => {
                            cfg.hide_disconnected = val == "true" || val == "1";
                        }
                        "promote_registry" => {
                            cfg.promote_registry = val == "true" || val == "1";
                        }
                        "device_settings" => {
                            // Định dạng: id|custom_name|custom_kind|custom_conn|enabled;...
                            let mut list = Vec::new();
                            for item in val.split(';') {
                                let parts: Vec<&str> = item.split('|').collect();
                                if parts.len() >= 5 {
                                    let id = parts[0].trim().to_string();
                                    let custom_name = if parts[1].trim().is_empty() { None } else { Some(parts[1].trim().to_string()) };
                                    let custom_kind = if parts[2].trim().is_empty() { None } else { Some(parts[2].trim().to_string()) };
                                    let custom_conn = if parts[3].trim().is_empty() { None } else { Some(parts[3].trim().to_string()) };
                                    let enabled = parts[4].trim() == "true" || parts[4].trim() == "1";
                                    list.push(DeviceSetting {
                                        id,
                                        custom_name,
                                        custom_kind,
                                        custom_conn,
                                        enabled,
                                    });
                                }
                            }
                            cfg.devices = list;
                        }
                        _ => {}
                    }
                }
            }
            cfg
        } else {
            let def = Self::default();
            def.save();
            def
        }
    }

    pub fn save(&self) {
        let path = get_config_path();
        let dev_str: Vec<String> = self.devices.iter().map(|d| {
            let name = d.custom_name.as_deref().unwrap_or("");
            let kind = d.custom_kind.as_deref().unwrap_or("");
            let conn = d.custom_conn.as_deref().unwrap_or("");
            format!("{}|{}|{}|{}|{}", d.id, name, kind, conn, d.enabled)
        }).collect();
        let content = format!(
            "# BatteryHub Configuration\npoll_interval_secs={}\nautostart={}\nlow_battery_warning={}\nhide_disconnected={}\npromote_registry={}\ndevice_settings={}\n",
            self.poll_interval_secs,
            self.autostart,
            self.low_battery_warning,
            self.hide_disconnected,
            self.promote_registry,
            dev_str.join(";")
        );
        let _ = fs::write(path, content);
    }
}

pub fn save_cached_battery(device_key: &str, pct: u8, measured_at: u64) {
    let path = get_config_dir().join("battery_cache.ini");
    let mut map = load_all_cached_batteries();
    map.insert(device_key.to_string(), (pct, measured_at));
    let mut content = String::from("# BatteryHub Last Known Battery Cache (key=percent,epoch_secs)\n");
    for (k, (p, ts)) in map {
        content.push_str(&format!("{}={},{}\n", k, p, ts));
    }
    let _ = fs::write(path, content);
}

pub fn load_cached_battery(device_key: &str) -> Option<(u8, u64)> {
    let map = load_all_cached_batteries();
    map.get(device_key).copied()
}

/// Khoá cache riêng cho từng thiết bị (vd "atk_x1", "l30_pro").
/// Nếu chưa có thì đọc khoá cũ theo loại ("mouse"/"headset") của bản trước để không mất số đã lưu.
pub const CACHE_KEY_ATK_X1: &str = "atk_x1";
pub const CACHE_KEY_L30_PRO: &str = "l30_pro";

pub fn load_cached_battery_or_legacy(device_key: &str, legacy_key: &str) -> Option<(u8, u64)> {
    let map = load_all_cached_batteries();
    map.get(device_key).or_else(|| map.get(legacy_key)).copied()
}

/// Tên/loại thật mà giao thức đọc được (vd chuột phía sau receiver Logitech), lưu để vẫn hiển thị
/// đúng tên khi thiết bị tắt. File riêng `device_info.ini`, mỗi dòng `key=kind|name`.
pub fn save_device_info(device_key: &str, name: Option<&str>, kind: Option<&str>) {
    let clean = |s: &str| s.replace(['\n', '\r', '|'], " ").trim().to_string();
    let entry = (name.map(clean).unwrap_or_default(), kind.map(clean).unwrap_or_default());
    let mut map = load_all_device_info();
    if map.get(device_key) == Some(&entry) {
        return; // không đổi → không ghi lại file
    }
    map.insert(device_key.to_string(), entry);
    let mut content = String::from("# BatteryHub Device Info Cache (key=kind|name)\n");
    let mut keys: Vec<_> = map.keys().cloned().collect();
    keys.sort();
    for k in keys {
        let (n, kd) = &map[&k];
        content.push_str(&format!("{}={}|{}\n", k, kd, n));
    }
    let _ = fs::write(get_config_dir().join("device_info.ini"), content);
}

/// Trả (tên, loại) đã lưu; chuỗi rỗng coi như không có.
pub fn load_device_info(device_key: &str) -> Option<(Option<String>, Option<String>)> {
    let (n, k) = load_all_device_info().remove(device_key)?;
    let opt = |s: String| if s.is_empty() { None } else { Some(s) };
    Some((opt(n), opt(k)))
}

fn load_all_device_info() -> std::collections::HashMap<String, (String, String)> {
    let mut map = std::collections::HashMap::new();
    if let Ok(content) = fs::read_to_string(get_config_dir().join("device_info.ini")) {
        for line in content.lines().map(str::trim) {
            if line.starts_with('#') || line.is_empty() { continue; }
            if let Some((k, v)) = line.split_once('=') {
                let (kind, name) = v.split_once('|').unwrap_or(("", v));
                map.insert(k.trim().to_string(), (name.trim().to_string(), kind.trim().to_string()));
            }
        }
    }
    map
}

fn load_all_cached_batteries() -> std::collections::HashMap<String, (u8, u64)> {
    let mut map = std::collections::HashMap::new();
    let path = get_config_dir().join("battery_cache.ini");
    if let Ok(content) = fs::read_to_string(&path) {
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('#') || trimmed.is_empty() { continue; }
            if let Some((k, v)) = trimmed.split_once('=') {
                let val = v.trim();
                if let Some((pct_s, ts_s)) = val.split_once(',') {
                    if let (Ok(pct), Ok(ts)) = (pct_s.trim().parse::<u8>(), ts_s.trim().parse::<u64>()) {
                        map.insert(k.trim().to_string(), (pct, ts));
                    }
                } else if let Ok(pct) = val.parse::<u8>() {
                    map.insert(k.trim().to_string(), (pct, 0));
                }
            }
        }
    }
    map
}
