use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex};
use crate::types::BatteryError;

#[derive(Clone, Debug)]
struct CachedHidCaps {
    vid: u16,
    pid: u16,
    usage_page: u16,
    usage: u16,
    input_report_length: u16,
    output_report_length: u16,
    feature_report_length: u16,
    product_string: Option<String>,
    manufacturer_string: Option<String>,
}

static HID_CAPS_CACHE: Mutex<Option<HashMap<String, CachedHidCaps>>> = Mutex::new(None);
static PATH_LOCKS: Mutex<Option<HashMap<String, Arc<Mutex<()>>>>> = Mutex::new(None);

/// Khóa theo đường dẫn interface để đảm bảo chỉ mở 1 handle tại một thời điểm trong tiến trình
pub fn with_path_lock<R>(path: &str, f: impl FnOnce() -> R) -> R {
    let lock = {
        let mut guard = PATH_LOCKS.lock().unwrap_or_else(|e| e.into_inner());
        let map = guard.get_or_insert_with(HashMap::new);
        map.entry(path.to_lowercase())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    };
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    f()
}

pub type HANDLE = *mut c_void;
pub const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;

const GENERIC_READ: u32 = 0x80000000;
const GENERIC_WRITE: u32 = 0x40000000;
const FILE_SHARE_READ: u32 = 0x00000001;
const FILE_SHARE_WRITE: u32 = 0x00000002;
const OPEN_EXISTING: u32 = 3;

#[repr(C)]
pub struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

#[repr(C)]
pub struct HIDD_ATTRIBUTES {
    pub size: u32,
    pub vendor_id: u16,
    pub product_id: u16,
    pub version_number: u16,
}

#[repr(C)]
pub struct HIDP_CAPS {
    pub usage: u16,
    pub usage_page: u16,
    pub input_report_byte_length: u16,
    pub output_report_byte_length: u16,
    pub feature_report_byte_length: u16,
    pub reserved: [u16; 17],
    pub number_link_collection_nodes: u16,
    pub number_input_button_caps: u16,
    pub number_input_value_caps: u16,
    pub number_input_data_indices: u16,
    pub number_output_button_caps: u16,
    pub number_output_value_caps: u16,
    pub number_output_data_indices: u16,
    pub number_feature_button_caps: u16,
    pub number_feature_value_caps: u16,
    pub number_feature_data_indices: u16,
}

/// HIDP_BUTTON_CAPS (hidpi.h) – 72 byte. Windows xếp các main item dạng Array (dữ liệu vendor thường khai
/// kiểu này) vào button caps, nên phải đọc cả button caps mới biết đủ report ID của một collection.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct HIDP_BUTTON_CAPS {
    pub usage_page: u16,
    pub report_id: u8,
    pub is_alias: u8,
    pub bit_field: u16,
    pub link_collection: u16,
    pub link_usage: u16,
    pub link_usage_page: u16,
    pub is_range: u8,
    pub is_string_range: u8,
    pub is_designator_range: u8,
    pub is_absolute: u8,
    pub report_count: u16,
    pub reserved2: u16,
    pub reserved: [u32; 9],
    pub usage_min: u16,
    pub usage_max: u16,
    pub string_min: u16,
    pub string_max: u16,
    pub designator_min: u16,
    pub designator_max: u16,
    pub data_index_min: u16,
    pub data_index_max: u16,
}

/// HIDP_VALUE_CAPS (hidpi.h) – 72 byte. Trường cuối là union Range/NotRange:
/// khi `is_range == 0` thì `usage_min` chính là `NotRange.Usage`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct HIDP_VALUE_CAPS {
    pub usage_page: u16,
    pub report_id: u8,
    pub is_alias: u8,
    pub bit_field: u16,
    pub link_collection: u16,
    pub link_usage: u16,
    pub link_usage_page: u16,
    pub is_range: u8,
    pub is_string_range: u8,
    pub is_designator_range: u8,
    pub is_absolute: u8,
    pub has_null: u8,
    pub reserved: u8,
    pub bit_size: u16,
    pub report_count: u16,
    pub reserved2: [u16; 5],
    pub units_exp: u32,
    pub units: u32,
    pub logical_min: i32,
    pub logical_max: i32,
    pub physical_min: i32,
    pub physical_max: i32,
    pub usage_min: u16,
    pub usage_max: u16,
    pub string_min: u16,
    pub string_max: u16,
    pub designator_min: u16,
    pub designator_max: u16,
    pub data_index_min: u16,
    pub data_index_max: u16,
}

pub const HIDP_STATUS_SUCCESS: i32 = 0x0011_0000;
pub const HIDP_INPUT: i32 = 0;
pub const HIDP_OUTPUT: i32 = 1;
pub const HIDP_FEATURE: i32 = 2;

#[repr(C)]
pub struct SP_DEVICE_INTERFACE_DATA {
    pub cb_size: u32,
    pub interface_class_guid: GUID,
    pub flags: u32,
    pub reserved: usize,
}

#[repr(C)]
pub struct SP_DEVINFO_DATA {
    pub cb_size: u32,
    pub class_guid: GUID,
    pub dev_inst: u32,
    pub reserved: usize,
}

#[repr(C)]
pub struct OVERLAPPED {
    pub internal: usize,
    pub internal_high: usize,
    pub offset: u32,
    pub offset_high: u32,
    pub h_event: HANDLE,
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(lpLibFileName: *const u8) -> *mut c_void;
    fn GetProcAddress(hModule: *mut c_void, lpProcName: *const u8) -> *mut c_void;
    pub fn CreateFileW(
        file_name: *const u16,
        desired_access: u32,
        share_mode: u32,
        security_attributes: *mut c_void,
        creation_disposition: u32,
        flags_and_attributes: u32,
        template_file: *mut c_void,
    ) -> HANDLE;
    pub fn CloseHandle(handle: HANDLE) -> i32;
    pub fn ReadFile(
        file: HANDLE,
        buffer: *mut u8,
        number_of_bytes_to_read: u32,
        number_of_bytes_read: *mut u32,
        overlapped: *mut OVERLAPPED,
    ) -> i32;
    pub fn WriteFile(
        file: HANDLE,
        buffer: *const u8,
        number_of_bytes_to_write: u32,
        number_of_bytes_written: *mut u32,
        overlapped: *mut OVERLAPPED,
    ) -> i32;
    pub fn CreateEventW(
        security_attributes: *mut c_void,
        manual_reset: i32,
        initial_state: i32,
        name: *const u16,
    ) -> HANDLE;
    pub fn WaitForSingleObject(handle: HANDLE, milliseconds: u32) -> u32;
    pub fn GetOverlappedResult(
        file: HANDLE,
        overlapped: *mut OVERLAPPED,
        number_of_bytes_transferred: *mut u32,
        wait: i32,
    ) -> i32;
    pub fn CancelIo(file: HANDLE) -> i32;
    pub fn GetLastError() -> u32;
}

pub type FnHidD_GetHidGuid = unsafe extern "system" fn(guid: *mut GUID);
pub type FnHidD_GetAttributes = unsafe extern "system" fn(hid_device_object: HANDLE, attributes: *mut HIDD_ATTRIBUTES) -> u8;
pub type FnHidD_GetPreparsedData = unsafe extern "system" fn(hid_device_object: HANDLE, preparsed_data: *mut *mut c_void) -> u8;
pub type FnHidD_FreePreparsedData = unsafe extern "system" fn(preparsed_data: *mut c_void) -> u8;
pub type FnHidP_GetCaps = unsafe extern "system" fn(preparsed_data: *mut c_void, capabilities: *mut HIDP_CAPS) -> i32;
pub type FnHidD_GetFeature = unsafe extern "system" fn(hid_device_object: HANDLE, report_buffer: *mut c_void, report_buffer_length: u32) -> u8;
pub type FnHidD_SetFeature = unsafe extern "system" fn(hid_device_object: HANDLE, report_buffer: *const c_void, report_buffer_length: u32) -> u8;
pub type FnHidD_GetInputReport = unsafe extern "system" fn(hid_device_object: HANDLE, report_buffer: *mut c_void, report_buffer_length: u32) -> u8;
pub type FnHidP_GetValueCaps = unsafe extern "system" fn(report_type: i32, value_caps: *mut HIDP_VALUE_CAPS, value_caps_length: *mut u16, preparsed_data: *mut c_void) -> i32;
pub type FnHidP_GetButtonCaps = unsafe extern "system" fn(report_type: i32, button_caps: *mut HIDP_BUTTON_CAPS, button_caps_length: *mut u16, preparsed_data: *mut c_void) -> i32;
pub type FnHidP_GetUsageValue = unsafe extern "system" fn(report_type: i32, usage_page: u16, link_collection: u16, usage: u16, usage_value: *mut u32, preparsed_data: *mut c_void, report: *mut u8, report_length: u32) -> i32;
pub type FnHidD_GetProductString =unsafe extern "system" fn(hid_device_object: HANDLE, buffer: *mut u16, buffer_length: u32) -> u8;
pub type FnHidD_GetManufacturerString = unsafe extern "system" fn(hid_device_object: HANDLE, buffer: *mut u16, buffer_length: u32) -> u8;

pub type FnSetupDiGetClassDevsW = unsafe extern "system" fn(class_guid: *const GUID, enumerator: *const u16, hwnd_parent: *mut c_void, flags: u32) -> *mut c_void;
pub type FnSetupDiEnumDeviceInterfaces = unsafe extern "system" fn(device_info_set: *mut c_void, device_info_data: *mut SP_DEVINFO_DATA, interface_class_guid: *const GUID, member_index: u32, device_interface_data: *mut SP_DEVICE_INTERFACE_DATA) -> i32;
pub type FnSetupDiGetDeviceInterfaceDetailW = unsafe extern "system" fn(device_info_set: *mut c_void, device_interface_data: *mut SP_DEVICE_INTERFACE_DATA, device_interface_detail_data: *mut u8, device_interface_detail_data_size: u32, required_size: *mut u32, device_info_data: *mut SP_DEVINFO_DATA) -> i32;
pub type FnSetupDiDestroyDeviceInfoList = unsafe extern "system" fn(device_info_set: *mut c_void) -> i32;

pub struct HidLib {
    pub get_hid_guid: FnHidD_GetHidGuid,
    pub get_attributes: FnHidD_GetAttributes,
    pub get_preparsed_data: FnHidD_GetPreparsedData,
    pub free_preparsed_data: FnHidD_FreePreparsedData,
    pub get_caps: FnHidP_GetCaps,
    pub get_feature: FnHidD_GetFeature,
    pub set_feature: FnHidD_SetFeature,
    pub get_input_report: Option<FnHidD_GetInputReport>,
    pub get_value_caps: Option<FnHidP_GetValueCaps>,
    pub get_button_caps: Option<FnHidP_GetButtonCaps>,
    pub get_usage_value: Option<FnHidP_GetUsageValue>,
    pub get_product_string: Option<FnHidD_GetProductString>,
    pub get_manufacturer_string: Option<FnHidD_GetManufacturerString>,
}

pub struct SetupApiLib {
    pub get_class_devs: FnSetupDiGetClassDevsW,
    pub enum_device_interfaces: FnSetupDiEnumDeviceInterfaces,
    pub get_device_interface_detail: FnSetupDiGetDeviceInterfaceDetailW,
    pub destroy_device_info_list: FnSetupDiDestroyDeviceInfoList,
}

pub fn load_hid_lib() -> Result<HidLib, BatteryError> {
    unsafe {
        let lib = LoadLibraryA(b"hid.dll\0".as_ptr());
        if lib.is_null() {
            return Err(BatteryError::IoError("Failed to load hid.dll".into()));
        }
        let get_input = GetProcAddress(lib, b"HidD_GetInputReport\0".as_ptr());
        let get_prod = GetProcAddress(lib, b"HidD_GetProductString\0".as_ptr());
        let get_mfg = GetProcAddress(lib, b"HidD_GetManufacturerString\0".as_ptr());
        let get_vcaps = GetProcAddress(lib, b"HidP_GetValueCaps\0".as_ptr());
        let get_bcaps = GetProcAddress(lib, b"HidP_GetButtonCaps\0".as_ptr());
        let get_uval = GetProcAddress(lib, b"HidP_GetUsageValue\0".as_ptr());
        Ok(HidLib {
            get_value_caps: if !get_vcaps.is_null() { Some(std::mem::transmute(get_vcaps)) } else { None },
            get_button_caps: if !get_bcaps.is_null() { Some(std::mem::transmute(get_bcaps)) } else { None },
            get_usage_value: if !get_uval.is_null() { Some(std::mem::transmute(get_uval)) } else { None },
            get_hid_guid: std::mem::transmute(GetProcAddress(lib, b"HidD_GetHidGuid\0".as_ptr())),
            get_attributes: std::mem::transmute(GetProcAddress(lib, b"HidD_GetAttributes\0".as_ptr())),
            get_preparsed_data: std::mem::transmute(GetProcAddress(lib, b"HidD_GetPreparsedData\0".as_ptr())),
            free_preparsed_data: std::mem::transmute(GetProcAddress(lib, b"HidD_FreePreparsedData\0".as_ptr())),
            get_caps: std::mem::transmute(GetProcAddress(lib, b"HidP_GetCaps\0".as_ptr())),
            get_feature: std::mem::transmute(GetProcAddress(lib, b"HidD_GetFeature\0".as_ptr())),
            set_feature: std::mem::transmute(GetProcAddress(lib, b"HidD_SetFeature\0".as_ptr())),
            get_input_report: if !get_input.is_null() { Some(std::mem::transmute(get_input)) } else { None },
            get_product_string: if !get_prod.is_null() { Some(std::mem::transmute(get_prod)) } else { None },
            get_manufacturer_string: if !get_mfg.is_null() { Some(std::mem::transmute(get_mfg)) } else { None },
        })
    }
}

pub fn load_setupapi_lib() -> Result<SetupApiLib, BatteryError> {
    unsafe {
        let lib = LoadLibraryA(b"setupapi.dll\0".as_ptr());
        if lib.is_null() {
            return Err(BatteryError::IoError("Failed to load setupapi.dll".into()));
        }
        Ok(SetupApiLib {
            get_class_devs: std::mem::transmute(GetProcAddress(lib, b"SetupDiGetClassDevsW\0".as_ptr())),
            enum_device_interfaces: std::mem::transmute(GetProcAddress(lib, b"SetupDiEnumDeviceInterfaces\0".as_ptr())),
            get_device_interface_detail: std::mem::transmute(GetProcAddress(lib, b"SetupDiGetDeviceInterfaceDetailW\0".as_ptr())),
            destroy_device_info_list: std::mem::transmute(GetProcAddress(lib, b"SetupDiDestroyDeviceInfoList\0".as_ptr())),
        })
    }
}

#[derive(Clone, Debug)]
pub struct DiscoveredDevice {
    pub path: String,
    pub path_u16: Vec<u16>,
    pub vid: u16,
    pub pid: u16,
    pub usage_page: u16,
    pub usage: u16,
    pub input_report_length: u16,
    pub output_report_length: u16,
    pub feature_report_length: u16,
    pub product_string: Option<String>,
    pub manufacturer_string: Option<String>,
}

fn parse_vid_pid_from_path(path: &str) -> Option<(u16, u16)> {
    let upper = path.to_uppercase();
    let vid_pos = upper.find("VID_")?;
    if vid_pos + 8 > upper.len() { return None; }
    let vid = u16::from_str_radix(&upper[vid_pos + 4..vid_pos + 8], 16).ok()?;
    let pid_pos = upper.find("PID_")?;
    if pid_pos + 8 > upper.len() { return None; }
    let pid = u16::from_str_radix(&upper[pid_pos + 4..pid_pos + 8], 16).ok()?;
    Some((vid, pid))
}

pub fn enumerate_all_hid_devices() -> Result<Vec<DiscoveredDevice>, BatteryError> {
    let hid = load_hid_lib()?;
    let setup = load_setupapi_lib()?;

    let mut hid_guid = GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] };
    unsafe { (hid.get_hid_guid)(&mut hid_guid) };

    let dev_info = unsafe {
        (setup.get_class_devs)(
            &hid_guid,
            null(),
            null_mut(),
            0x00000002 | 0x00000010, // DIGCF_PRESENT | DIGCF_DEVICEINTERFACE
        )
    };

    if dev_info == INVALID_HANDLE_VALUE {
        return Err(BatteryError::IoError(format!("SetupDiGetClassDevsW failed: {}", unsafe { GetLastError() })));
    }

    let mut found = Vec::new();
    let mut index = 0u32;

    loop {
        let mut if_data = SP_DEVICE_INTERFACE_DATA {
            cb_size: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
            interface_class_guid: GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] },
            flags: 0,
            reserved: 0,
        };

        if unsafe { (setup.enum_device_interfaces)(dev_info, null_mut(), &hid_guid, index, &mut if_data) } == 0 {
            break;
        }
        index += 1;

        let mut required_size = 0u32;
        let mut devinfo_data = SP_DEVINFO_DATA {
            cb_size: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
            class_guid: GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] },
            dev_inst: 0,
            reserved: 0,
        };

        unsafe {
            (setup.get_device_interface_detail)(
                dev_info,
                &mut if_data,
                null_mut(),
                0,
                &mut required_size,
                &mut devinfo_data,
            )
        };

        if required_size == 0 {
            continue;
        }

        let mut buffer = vec![0u8; required_size as usize];
        let cb_size_header = if std::mem::size_of::<usize>() == 8 { 8u32 } else { 5u32 };
        unsafe { *(buffer.as_mut_ptr() as *mut u32) = cb_size_header; }

        if unsafe {
            (setup.get_device_interface_detail)(
                dev_info,
                &mut if_data,
                buffer.as_mut_ptr(),
                required_size,
                null_mut(),
                &mut devinfo_data,
            )
        } == 0 {
            continue;
        }

        let path_ptr = unsafe { buffer.as_ptr().offset(4) as *const u16 };
        let mut path_u16 = Vec::new();
        let mut offset = 0;
        loop {
            let ch = unsafe { *path_ptr.offset(offset) };
            if ch == 0 { break; }
            path_u16.push(ch);
            offset += 1;
        }
        let device_path = String::from_utf16_lossy(&path_u16);
        path_u16.push(0);

        let path_key = device_path.to_lowercase();
        let cached_opt = {
            let mut guard = HID_CAPS_CACHE.lock().unwrap_or_else(|e| e.into_inner());
            let map = guard.get_or_insert_with(HashMap::new);
            map.get(&path_key).cloned()
        };

        if let Some(c) = cached_opt {
            found.push(DiscoveredDevice {
                path: device_path,
                path_u16,
                vid: c.vid,
                pid: c.pid,
                usage_page: c.usage_page,
                usage: c.usage,
                input_report_length: c.input_report_length,
                output_report_length: c.output_report_length,
                feature_report_length: c.feature_report_length,
                product_string: c.product_string,
                manufacturer_string: c.manufacturer_string,
            });
            continue;
        }

        // Lấy VID/PID từ đường dẫn trước, chỉ mở bằng Query Only (0) để đọc caps
        // KHÔNG mở mọi HID bằng GENERIC_READ | GENERIC_WRITE
        let handle = unsafe {
            CreateFileW(
                path_u16.as_ptr(),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null_mut(),
                OPEN_EXISTING,
                0,
                null_mut(),
            )
        };

        if handle == INVALID_HANDLE_VALUE {
            if let Some((vid, pid)) = parse_vid_pid_from_path(&device_path) {
                found.push(DiscoveredDevice {
                    path: device_path,
                    path_u16,
                    vid,
                    pid,
                    usage_page: 0,
                    usage: 0,
                    input_report_length: 0,
                    output_report_length: 0,
                    feature_report_length: 0,
                    product_string: None,
                    manufacturer_string: None,
                });
            }
            continue;
        }

        let mut attrs = HIDD_ATTRIBUTES {
            size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32,
            vendor_id: 0,
            product_id: 0,
            version_number: 0,
        };

        let (vid, pid) = if unsafe { (hid.get_attributes)(handle, &mut attrs) } != 0 {
            (attrs.vendor_id, attrs.product_id)
        } else if let Some((v, p)) = parse_vid_pid_from_path(&device_path) {
            (v, p)
        } else {
            unsafe { CloseHandle(handle) };
            continue;
        };

        let mut usage_page = 0;
        let mut usage = 0;
        let mut input_len = 0;
        let mut output_len = 0;
        let mut feat_len = 0;

        let mut preparsed: *mut c_void = null_mut();
        if unsafe { (hid.get_preparsed_data)(handle, &mut preparsed) } != 0 {
            let mut caps: HIDP_CAPS = unsafe { std::mem::zeroed() };
            if unsafe { (hid.get_caps)(preparsed, &mut caps) } >= 0 {
                usage_page = caps.usage_page;
                usage = caps.usage;
                input_len = caps.input_report_byte_length;
                output_len = caps.output_report_byte_length;
                feat_len = caps.feature_report_byte_length;
            }
            unsafe { (hid.free_preparsed_data)(preparsed) };
        }

        let product_string = hid.get_product_string.and_then(|f| {
            let mut buf = [0u16; 256];
            if unsafe { f(handle, buf.as_mut_ptr(), (buf.len() * 2) as u32) } != 0 {
                let s = String::from_utf16_lossy(&buf);
                let trimmed = s.trim_matches(char::from(0)).trim();
                if !trimmed.is_empty() { Some(trimmed.to_string()) } else { None }
            } else {
                None
            }
        });

        let manufacturer_string = hid.get_manufacturer_string.and_then(|f| {
            let mut buf = [0u16; 256];
            if unsafe { f(handle, buf.as_mut_ptr(), (buf.len() * 2) as u32) } != 0 {
                let s = String::from_utf16_lossy(&buf);
                let trimmed = s.trim_matches(char::from(0)).trim();
                if !trimmed.is_empty() { Some(trimmed.to_string()) } else { None }
            } else {
                None
            }
        });

        unsafe { CloseHandle(handle) };

        {
            let mut guard = HID_CAPS_CACHE.lock().unwrap_or_else(|e| e.into_inner());
            let map = guard.get_or_insert_with(HashMap::new);
            map.insert(path_key, CachedHidCaps {
                vid,
                pid,
                usage_page,
                usage,
                input_report_length: input_len,
                output_report_length: output_len,
                feature_report_length: feat_len,
                product_string: product_string.clone(),
                manufacturer_string: manufacturer_string.clone(),
            });
        }

        found.push(DiscoveredDevice {
            path: device_path,
            path_u16,
            vid,
            pid,
            usage_page,
            usage,
            input_report_length: input_len,
            output_report_length: output_len,
            feature_report_length: feat_len,
            product_string,
            manufacturer_string,
        });
    }

    unsafe { (setup.destroy_device_info_list)(dev_info) };
    Ok(found)
}

pub fn find_devices_by_vid_pid(
    target_vid: u16,
    target_pids: &[u16],
) -> Result<Vec<DiscoveredDevice>, BatteryError> {
    let all = enumerate_all_hid_devices()?;
    Ok(all
        .into_iter()
        .filter(|d| d.vid == target_vid && (target_pids.is_empty() || target_pids.contains(&d.pid)))
        .collect())
}

/// Một trường dữ liệu khai trong report descriptor: loại report, report ID và usage page của trường
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReportField {
    pub report_type: i32,
    pub report_id: u8,
    pub usage_page: u16,
}

/// Mọi trường (value caps + button caps) của cả 3 loại report (Input/Output/Feature) của một collection.
/// Chỉ đọc report descriptor mà Windows đã phân tích sẵn (preparsed data): KHÔNG gửi gì tới thiết bị.
pub fn read_report_fields(dev: &DiscoveredDevice) -> Option<Vec<ReportField>> {
    let hid = load_hid_lib().ok()?;
    let handle = SafeHidHandle::open_sync(&dev.path_u16).ok()?;
    unsafe {
        let mut preparsed: *mut c_void = null_mut();
        if (hid.get_preparsed_data)(handle.handle, &mut preparsed) == 0 {
            return None;
        }
        let mut caps: HIDP_CAPS = std::mem::zeroed();
        let ok = (hid.get_caps)(preparsed, &mut caps) == HIDP_STATUS_SUCCESS;
        let mut out = Vec::new();
        if ok {
            let groups = [
                (HIDP_INPUT, caps.number_input_value_caps, caps.number_input_button_caps),
                (HIDP_OUTPUT, caps.number_output_value_caps, caps.number_output_button_caps),
                (HIDP_FEATURE, caps.number_feature_value_caps, caps.number_feature_button_caps),
            ];
            for (rt, n_value, n_button) in groups {
                if let (Some(get_value_caps), true) = (hid.get_value_caps, n_value > 0) {
                    let mut buf: Vec<HIDP_VALUE_CAPS> = vec![std::mem::zeroed(); n_value as usize];
                    let mut len = n_value;
                    if get_value_caps(rt, buf.as_mut_ptr(), &mut len, preparsed) == HIDP_STATUS_SUCCESS {
                        out.extend(buf.iter().take(len as usize).map(|c| ReportField {
                            report_type: rt,
                            report_id: c.report_id,
                            usage_page: c.usage_page,
                        }));
                    }
                }
                if let (Some(get_button_caps), true) = (hid.get_button_caps, n_button > 0) {
                    let mut buf: Vec<HIDP_BUTTON_CAPS> = vec![std::mem::zeroed(); n_button as usize];
                    let mut len = n_button;
                    if get_button_caps(rt, buf.as_mut_ptr(), &mut len, preparsed) == HIDP_STATUS_SUCCESS {
                        out.extend(buf.iter().take(len as usize).map(|c| ReportField {
                            report_type: rt,
                            report_id: c.report_id,
                            usage_page: c.usage_page,
                        }));
                    }
                }
            }
            out.sort();
            out.dedup();
        }
        (hid.free_preparsed_data)(preparsed);
        if ok { Some(out) } else { None }
    }
}

pub struct SafeHidHandle {
    pub handle: HANDLE,
}

impl SafeHidHandle {
    pub fn open_read_write_retry(path_u16: &[u16], retries: usize, delay_ms: u64) -> Result<Self, BatteryError> {
        let mut attempt = 0;
        loop {
            match Self::open_read_write(path_u16) {
                Ok(h) => return Ok(h),
                Err(BatteryError::AccessDenied(msg)) => {
                    if attempt < retries {
                        attempt += 1;
                        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
                        continue;
                    }
                    return Err(BatteryError::AccessDenied(msg));
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub fn open_read_write(path_u16: &[u16]) -> Result<Self, BatteryError> {
        let handle = unsafe {
            CreateFileW(
                path_u16.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null_mut(),
                OPEN_EXISTING,
                0x40000000, // FILE_FLAG_OVERLAPPED (allows timeout!)
                null_mut(),
            )
        };

        if handle == INVALID_HANDLE_VALUE {
            let err = unsafe { GetLastError() };
            if err == 5 {
                return Err(BatteryError::AccessDenied("Thiết bị bị chặn hoặc đang được ứng dụng khác (DS4Windows / Steam / HidHide) mở độc quyền".into()));
            }
            return Err(BatteryError::IoError(format!("Không thể mở thiết bị HID (Win32 Error: {})", err)));
        }

        Ok(Self { handle })
    }

    /// Mở handle ĐỒNG BỘ (không FILE_FLAG_OVERLAPPED) để gọi HidD_GetFeature / HidD_GetInputReport.
    /// Thử quyền đọc+ghi trước; chuột/bàn phím bị Windows giữ độc quyền thì lùi về quyền truy vấn (0).
    pub fn open_sync(path_u16: &[u16]) -> Result<Self, BatteryError> {
        for access in [GENERIC_READ | GENERIC_WRITE, 0] {
            let handle = unsafe {
                CreateFileW(
                    path_u16.as_ptr(),
                    access,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    null_mut(),
                    OPEN_EXISTING,
                    0,
                    null_mut(),
                )
            };
            if handle != INVALID_HANDLE_VALUE {
                return Ok(Self { handle });
            }
        }
        Err(BatteryError::IoError(format!("Không thể mở thiết bị HID (Win32 Error: {})", unsafe { GetLastError() })))
    }

    /// Huỷ thao tác overlapped đang chờ và ĐỢI huỷ xong trước khi giải phóng OVERLAPPED/event,
    /// tránh kernel ghi vào vùng nhớ stack đã bị giải phóng.
    unsafe fn cancel_pending(&self, overlapped: &mut OVERLAPPED) {
        CancelIo(self.handle);
        let mut transferred = 0u32;
        GetOverlappedResult(self.handle, overlapped, &mut transferred, 1);
    }

    pub fn read_timeout(&self, buf: &mut [u8], timeout_ms: u32) -> Result<usize, BatteryError> {
        let h_event = unsafe { CreateEventW(null_mut(), 1, 0, null()) };
        if h_event.is_null() {
            return Err(BatteryError::IoError("CreateEventW failed".into()));
        }

        let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
        overlapped.h_event = h_event;

        let mut bytes_read = 0u32;
        let res = unsafe {
            ReadFile(
                self.handle,
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut bytes_read,
                &mut overlapped,
            )
        };

        if res == 0 {
            let err = unsafe { GetLastError() };
            if err == 997 { // ERROR_IO_PENDING
                let wait = unsafe { WaitForSingleObject(h_event, timeout_ms) };
                if wait == 0 { // WAIT_OBJECT_0
                    let mut transferred = 0u32;
                    if unsafe { GetOverlappedResult(self.handle, &mut overlapped, &mut transferred, 0) } != 0 {
                        unsafe { CloseHandle(h_event) };
                        return Ok(transferred as usize);
                    } else {
                        unsafe { CloseHandle(h_event) };
                        return Err(BatteryError::IoError(format!("GetOverlappedResult failed: {}", unsafe { GetLastError() })));
                    }
                } else {
                    unsafe {
                        self.cancel_pending(&mut overlapped);
                        CloseHandle(h_event);
                    }
                    return Err(BatteryError::Timeout);
                }
            } else {
                unsafe { CloseHandle(h_event) };
                return Err(BatteryError::IoError(format!("ReadFile failed: {}", err)));
            }
        }

        unsafe { CloseHandle(h_event) };
        Ok(bytes_read as usize)
    }

    pub fn write_timeout(&self, buf: &[u8], timeout_ms: u32) -> Result<usize, BatteryError> {
        let h_event = unsafe { CreateEventW(null_mut(), 1, 0, null()) };
        if h_event.is_null() {
            return Err(BatteryError::IoError("CreateEventW failed".into()));
        }

        let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
        overlapped.h_event = h_event;

        let mut bytes_written = 0u32;
        let res = unsafe {
            WriteFile(
                self.handle,
                buf.as_ptr(),
                buf.len() as u32,
                &mut bytes_written,
                &mut overlapped,
            )
        };

        if res == 0 {
            let err = unsafe { GetLastError() };
            if err == 997 { // ERROR_IO_PENDING
                let wait = unsafe { WaitForSingleObject(h_event, timeout_ms) };
                if wait == 0 {
                    let mut transferred = 0u32;
                    if unsafe { GetOverlappedResult(self.handle, &mut overlapped, &mut transferred, 0) } != 0 {
                        unsafe { CloseHandle(h_event) };
                        return Ok(transferred as usize);
                    } else {
                        unsafe { CloseHandle(h_event) };
                        return Err(BatteryError::IoError(format!("GetOverlappedResult failed: {}", unsafe { GetLastError() })));
                    }
                } else {
                    unsafe {
                        self.cancel_pending(&mut overlapped);
                        CloseHandle(h_event);
                    }
                    return Err(BatteryError::Timeout);
                }
            } else {
                unsafe { CloseHandle(h_event) };
                return Err(BatteryError::IoError(format!("WriteFile failed: {}", err)));
            }
        }

        unsafe { CloseHandle(h_event) };
        Ok(bytes_written as usize)
    }
}

impl Drop for SafeHidHandle {
    fn drop(&mut self) {
        if self.handle != INVALID_HANDLE_VALUE && !self.handle.is_null() {
            unsafe { CloseHandle(self.handle) };
            self.handle = INVALID_HANDLE_VALUE;
        }
    }
}
