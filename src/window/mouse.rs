use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MouseInfo {
    pub is_connected: bool,
    pub name: String,
    pub vendor: String,
    pub has_side_buttons: bool,
    pub buttons_count: u32,
}

impl Default for MouseInfo {
    fn default() -> Self {
        Self {
            is_connected: false,
            name: "Aucune souris externe".to_string(),
            vendor: "".to_string(),
            has_side_buttons: false,
            buttons_count: 0,
        }
    }
}

#[cfg(windows)]
pub fn detect_connected_mouse() -> MouseInfo {
    use windows_sys::Win32::UI::Input::{
        GetRawInputDeviceList, GetRawInputDeviceInfoW, RAWINPUTDEVICELIST,
        RIDI_DEVICENAME, RIDI_DEVICEINFO, RID_DEVICE_INFO, RIM_TYPEMOUSE,
    };

    let mut count: u32 = 0;
    let size = std::mem::size_of::<RAWINPUTDEVICELIST>() as u32;

    unsafe {
        let _ = GetRawInputDeviceList(std::ptr::null_mut(), &mut count, size);
        if count == 0 {
            return MouseInfo::default();
        }

        let mut list = vec![std::mem::zeroed::<RAWINPUTDEVICELIST>(); count as usize];
        if GetRawInputDeviceList(list.as_mut_ptr(), &mut count, size) == u32::MAX {
            return MouseInfo::default();
        }

        let mut best_mouse: Option<MouseInfo> = None;

        for item in list {
            if item.dwType == RIM_TYPEMOUSE {
                // Get device path
                let mut name_len: u32 = 0;
                GetRawInputDeviceInfoW(item.hDevice, RIDI_DEVICENAME, std::ptr::null_mut(), &mut name_len);
                let path = if name_len > 0 {
                    let mut name_buf = vec![0u16; name_len as usize];
                    GetRawInputDeviceInfoW(item.hDevice, RIDI_DEVICENAME, name_buf.as_mut_ptr() as _, &mut name_len);
                    String::from_utf16_lossy(&name_buf)
                } else {
                    String::new()
                };

                // Get device info (buttons count)
                let mut info: RID_DEVICE_INFO = std::mem::zeroed();
                info.cbSize = std::mem::size_of::<RID_DEVICE_INFO>() as u32;
                let mut info_size = info.cbSize;
                let mut btn_count = 3;
                if GetRawInputDeviceInfoW(item.hDevice, RIDI_DEVICEINFO, &mut info as *mut _ as _, &mut info_size) != u32::MAX {
                    btn_count = info.Anonymous.mouse.dwNumberOfButtons;
                }

                let path_upper = path.to_uppercase();

                // Skip virtual desktop / terminal server drivers
                if path_upper.contains("ROOT#RDP") || path_upper.contains("VMBUS") || path_upper.contains("VMWARE") {
                    continue;
                }

                // Identify vendor & model from USB VID / PID
                let (vendor, friendly_name) = if path_upper.contains("VID_046D") {
                    if path_upper.contains("PID_C53F") {
                        ("Logitech".to_string(), "Logitech G305 / LIGHTSPEED Wireless".to_string())
                    } else if path_upper.contains("PID_C52B") || path_upper.contains("PID_C539") || path_upper.contains("PID_C547") {
                        ("Logitech".to_string(), "Logitech LIGHTSPEED Gaming".to_string())
                    } else {
                        ("Logitech".to_string(), "Souris Logitech Gaming".to_string())
                    }
                } else if path_upper.contains("VID_1532") {
                    ("Razer".to_string(), "Souris Razer Gaming".to_string())
                } else if path_upper.contains("VID_1B1C") {
                    ("Corsair".to_string(), "Souris Corsair Gaming".to_string())
                } else if path_upper.contains("VID_1038") {
                    ("SteelSeries".to_string(), "Souris SteelSeries Gaming".to_string())
                } else if path_upper.contains("VID_258A") {
                    ("Glorious".to_string(), "Souris Glorious Gaming".to_string())
                } else if path_upper.contains("VID_1E7D") {
                    ("Roccat".to_string(), "Souris Roccat Gaming".to_string())
                } else if path_upper.contains("VID_045E") {
                    ("Microsoft".to_string(), "Souris Microsoft".to_string())
                } else if path_upper.contains("VID_0B05") {
                    ("ASUS ROG".to_string(), "Souris ASUS ROG Gaming".to_string())
                } else if path_upper.contains("VID_0951") || path_upper.contains("VID_03F0") {
                    ("HyperX/HP".to_string(), "Souris HyperX Gaming".to_string())
                } else if path_upper.contains("VID_1D57") || path_upper.contains("VID_3057") {
                    ("Zowie/BenQ".to_string(), "Souris Zowie Gaming".to_string())
                } else if path_upper.contains("VID_09DA") {
                    ("Bloody/A4Tech".to_string(), "Souris Bloody Gaming".to_string())
                } else if path_upper.contains("VID_342D") {
                    ("Pulsar".to_string(), "Souris Pulsar Gaming".to_string())
                } else if path_upper.contains("VID_3399") {
                    ("Endgame Gear".to_string(), "Souris Endgame Gear".to_string())
                } else if path_upper.contains("VID_413C") {
                    ("Dell".to_string(), "Souris Dell Optique".to_string())
                } else if path_upper.contains("VID_17EF") {
                    ("Lenovo".to_string(), "Souris Lenovo Optique".to_string())
                } else if btn_count >= 5 {
                    ("Standard".to_string(), "Souris Optique Avancée (Boutons Latéraux)".to_string())
                } else {
                    ("Standard".to_string(), "Souris USB / Sans-fil".to_string())
                };

                let has_side = btn_count >= 5 || vendor != "Standard";

                let current = MouseInfo {
                    is_connected: true,
                    name: friendly_name,
                    vendor,
                    has_side_buttons: has_side,
                    buttons_count: btn_count,
                };

                // Prioritize gaming mouse / mouse with side buttons
                if best_mouse.as_ref().is_none_or(|m| !m.has_side_buttons && current.has_side_buttons) {
                    best_mouse = Some(current);
                }
            }
        }

        best_mouse.unwrap_or_default()
    }
}

#[cfg(not(windows))]
pub fn detect_connected_mouse() -> MouseInfo {
    MouseInfo::default()
}
