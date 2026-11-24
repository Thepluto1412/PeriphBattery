use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomDeviceEntry {
    pub id: String, // vd "1038_12e0"
    pub name: String,
    pub kind: String, // "mouse", "headset", "gamepad", "keyboard"
    pub vid: u16,
    pub pid: u16,
    pub connection: String,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub poll_interval_secs: u32,
    pub autostart: bool,
    pub low_battery_warning: bool,
    pub hide_disconnected: bool,
    pub promote_registry: bool,
    pub disabled_devices: Vec<String>,
    pub custom_devices: Vec<CustomDeviceEntry>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            poll_interval_secs: 60,
            autostart: true,
            low_battery_warning: true,
            hide_disconnected: false,
            promote_registry: false,
            disabled_devices: Vec::new(),
            custom_devices: Vec::new(),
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
    pub fn is_device_enabled(&self, name: &str) -> bool {
        !self.disabled_devices.iter().any(|d| d.eq_ignore_ascii_case(name))
    }

    pub fn set_device_enabled(&mut self, name: &str, enabled: bool) {
        if enabled {
            self.disabled_devices.retain(|d| !d.eq_ignore_ascii_case(name));
        } else if !self.disabled_devices.iter().any(|d| d.eq_ignore_ascii_case(name)) {
            self.disabled_devices.push(name.to_string());
        }
    }

    pub fn add_custom_device(&mut self, entry: CustomDeviceEntry) {
        if let Some(existing) = self.custom_devices.iter_mut().find(|d| d.id == entry.id) {
            existing.enabled = true;
        } else {
            self.custom_devices.push(entry);
        }
    }

    pub fn remove_custom_device(&mut self, id: &str) {
        self.custom_devices.retain(|d| d.id != id);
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
                        "disabled_devices" => {
                            cfg.disabled_devices = val
                                .split(',')
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty())
                                .collect();
                        }
                        "custom_devices" => {
                            // Định dạng: id|name|kind|vid_hex|pid_hex|connection|enabled;...
                            let mut list = Vec::new();
                            for item in val.split(';') {
                                let parts: Vec<&str> = item.split('|').collect();
                                if parts.len() >= 7 {
                                    let id = parts[0].trim().to_string();
                                    let name = parts[1].trim().to_string();
                                    let kind = parts[2].trim().to_string();
                                    let vid = u16::from_str_radix(parts[3].trim(), 16).unwrap_or(0);
                                    let pid = u16::from_str_radix(parts[4].trim(), 16).unwrap_or(0);
                                    let connection = parts[5].trim().to_string();
                                    let enabled = parts[6].trim() == "true" || parts[6].trim() == "1";
                                    list.push(CustomDeviceEntry {
                                        id,
                                        name,
                                        kind,
                                        vid,
                                        pid,
                                        connection,
                                        enabled,
                                    });
                                }
                            }
                            cfg.custom_devices = list;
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
        let disabled_str = self.disabled_devices.join(",");
        let custom_str: Vec<String> = self.custom_devices.iter().map(|d| {
            format!("{}|{}|{}|{:04X}|{:04X}|{}|{}", d.id, d.name, d.kind, d.vid, d.pid, d.connection, d.enabled)
        }).collect();
        let content = format!(
            "# BatteryHub Configuration\npoll_interval_secs={}\nautostart={}\nlow_battery_warning={}\nhide_disconnected={}\npromote_registry={}\ndisabled_devices={}\ncustom_devices={}\n",
            self.poll_interval_secs,
            self.autostart,
            self.low_battery_warning,
            self.hide_disconnected,
            self.promote_registry,
            disabled_str,
            custom_str.join(";")
        );
        let _ = fs::write(path, content);
    }
}

pub fn save_cached_battery(device_key: &str, pct: u8) {
    let path = get_config_dir().join("battery_cache.ini");
    let mut map = load_all_cached_batteries();
    map.insert(device_key.to_string(), pct);
    let mut content = String::from("# BatteryHub Last Known Battery Cache\n");
    for (k, v) in map {
        content.push_str(&format!("{}={}\n", k, v));
    }
    let _ = fs::write(path, content);
}

pub fn load_cached_battery(device_key: &str) -> Option<u8> {
    let map = load_all_cached_batteries();
    map.get(device_key).copied()
}

fn load_all_cached_batteries() -> std::collections::HashMap<String, u8> {
    let mut map = std::collections::HashMap::new();
    let path = get_config_dir().join("battery_cache.ini");
    if let Ok(content) = fs::read_to_string(&path) {
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('#') || trimmed.is_empty() { continue; }
            if let Some((k, v)) = trimmed.split_once('=') {
                if let Ok(pct) = v.trim().parse::<u8>() {
                    map.insert(k.trim().to_string(), pct);
                }
            }
        }
    }
    map
}
