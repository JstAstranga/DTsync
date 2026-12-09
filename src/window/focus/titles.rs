#[cfg(windows)]
use super::registry::{list_game_windows, update_tracked_window_title};

#[cfg(windows)]
pub fn update_game_window_titles_order(
    order: &[u32],
    aliases: &std::collections::HashMap<u32, String>,
    pids: Option<&std::collections::HashMap<u32, u32>>,
) {
    update_game_window_titles_order_with_classes(order, aliases, pids, None);
}

pub fn class_display_label(class_id: &str) -> &'static str {
    match class_id {
        "iop" => "Iop",
        "cra" => "Crâ",
        "eni" => "Eniripsa",
        "panda" => "Pandawa",
        "feca" => "Féca",
        "sacri" => "Sacrieur",
        "enu" => "Enutrof",
        "sram" => "Sram",
        "xel" => "Xélor",
        "eca" => "Ecaflip",
        "osa" => "Osamodas",
        "sadi" => "Sadida",
        "zob" => "Zobal",
        "roub" => "Roublard",
        "steam" => "Steamer",
        _ => "",
    }
}

pub fn update_game_window_titles_order_with_classes(
    order: &[u32],
    aliases: &std::collections::HashMap<u32, String>,
    pids: Option<&std::collections::HashMap<u32, u32>>,
    classes: Option<&std::collections::HashMap<String, String>>,
) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

        let windows = list_game_windows();
        if windows.is_empty() {
            return;
        }

        let find_window_for_uid = |uid: u32, alias_name: &str| -> Option<HWND> {
            let target_pid = pids.and_then(|m| m.get(&uid).copied());
            windows.iter().find_map(|(h, t)| {
                let hwnd = *h as HWND;
                if let Some(expected_pid) = target_pid {
                    let mut proc_id = 0u32;
                    unsafe {
                        GetWindowThreadProcessId(hwnd, &mut proc_id);
                    }
                    if proc_id != 0 && proc_id == expected_pid {
                        return Some(hwnd);
                    }
                }
                let matches_name = (!alias_name.is_empty() && t.contains(alias_name))
                    || match uid {
                        0 => t.contains("Principal") || t.contains("User 0") || t.contains("Ctrl+1") || t.contains("(F1)"),
                        2 => t.contains("Clone 1") || t.contains("dtsync1") || t.contains("User 2") || t.contains("Ctrl+2") || t.contains("(F2)"),
                        3 => t.contains("Clone 2") || t.contains("dtsync2") || t.contains("User 3") || t.contains("User 13") || t.contains("Ctrl+3") || t.contains("(F3)") || t.contains("Clone ("),
                        4 => t.contains("Clone 3") || t.contains("dtsync3") || t.contains("User 4") || t.contains("Ctrl+4") || t.contains("(F4)"),
                        10 => t.contains("Clone 1") || t.contains("User 10") || t.contains("(F2)"),
                        13 => t.contains("Clone 2") || t.contains("Clone (") || t.contains("User 13") || t.contains("(F3)"),
                        other => t.contains(&format!("User {}", other)),
                    };
                if matches_name {
                    Some(hwnd)
                } else {
                    None
                }
            })
        };

        let mut uid_to_hwnd: std::collections::HashMap<u32, (HWND, u32)> =
            std::collections::HashMap::new();
        for &uid in order.iter() {
            let alias = aliases.get(&uid).map(|s| s.as_str()).unwrap_or("");
            if let Some(hwnd) = find_window_for_uid(uid, alias) {
                let mut proc_id = 0u32;
                unsafe {
                    GetWindowThreadProcessId(hwnd, &mut proc_id);
                }
                uid_to_hwnd.insert(uid, (hwnd, proc_id));
            }
        }

        for (idx, &uid) in order.iter().enumerate() {
            let slot = (idx + 1) as u8;
            let alias = aliases.get(&uid).cloned().unwrap_or_else(|| match uid {
                0 => "Principal".to_string(),
                2 => "Clone 1".to_string(),
                3 => "Clone 2".to_string(),
                4 => "Clone 3".to_string(),
                10 => "Clone 1".to_string(),
                13 => "Clone 2".to_string(),
                other => format!("User {}", other),
            });
            let scoped_serial = uid_to_hwnd
                .get(&uid)
                .and_then(|&(_, proc_id)| super::super::placement::lookup_pid_user(proc_id))
                .map(|(ser, _)| ser);
            let class_tag = classes
                .and_then(|map| {
                    scoped_serial
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .and_then(|ser| map.get(&format!("{}:{}", ser, uid)))
                        .or_else(|| map.get(&uid.to_string()))
                })
                .map(|cid| class_display_label(cid))
                .filter(|lbl| !lbl.is_empty());
            let new_title = if let Some(c_lbl) = class_tag {
                format!("DTSync - {} · {} (F{})", alias, c_lbl, slot)
            } else {
                format!("DTSync - {} (F{})", alias, slot)
            };

            if let Some(&(hwnd, _)) = uid_to_hwnd.get(&uid) {
                let mut wide: Vec<u16> = new_title.encode_utf16().collect();
                wide.push(0);
                unsafe {
                    use windows_sys::Win32::UI::WindowsAndMessaging::{
                        SendMessageTimeoutW, SMTO_ABORTIFHUNG, WM_SETTEXT,
                    };
                    let mut result: usize = 0;
                    let _ = SendMessageTimeoutW(
                        hwnd,
                        WM_SETTEXT,
                        0,
                        wide.as_ptr() as isize,
                        SMTO_ABORTIFHUNG,
                        150,
                        &mut result,
                    );
                }
                update_tracked_window_title(hwnd as isize, new_title);
            }
        }

        let ordered_hwnds: Vec<isize> = order
            .iter()
            .filter_map(|uid| uid_to_hwnd.get(uid).map(|&(h, _)| h as isize))
            .collect();
        if ordered_hwnds.len() > 1 {
            enqueue_taskbar_reorder(ordered_hwnds);
        }
    }
}

#[cfg(windows)]
unsafe fn apply_exstyle_and_frame(hwnd: windows_sys::Win32::Foundation::HWND, style: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, SWP_FRAMECHANGED, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    };
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
        SetWindowPos(
            hwnd,
            0 as _,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

#[cfg(windows)]
fn enqueue_taskbar_reorder(ordered_hwnds: Vec<isize>) {
    use std::sync::mpsc::{self, SyncSender};
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowLongPtrW, IsIconic, IsWindow, IsWindowVisible,
        SetForegroundWindow, SetWindowPos, ShowWindow, GWL_EXSTYLE, HWND_TOP, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOWMINNOACTIVE, SW_SHOWNA, WS_EX_APPWINDOW,
        WS_EX_TOOLWINDOW,
    };

    static REORDER_TX: OnceLock<SyncSender<Vec<isize>>> = OnceLock::new();
    let tx = REORDER_TX.get_or_init(|| {
        let (sender, receiver) = mpsc::sync_channel::<Vec<isize>>(4);
        let _ = std::thread::Builder::new()
            .name("dtsync-taskbar-reorder".to_string())
            .spawn(move || {
                while let Ok(mut batch) = receiver.recv() {
                    while let Ok(newer) = receiver.try_recv() {
                        batch = newer;
                    }
                    let fg = unsafe { GetForegroundWindow() };

                    struct HiddenWindowsRestoreGuard {
                        entries: Vec<(HWND, isize, bool)>,
                    }
                    impl Drop for HiddenWindowsRestoreGuard {
                        fn drop(&mut self) {
                            for &(hwnd, orig_style, was_iconic) in &self.entries {
                                unsafe {
                                    if IsWindow(hwnd) == 0 {
                                        continue;
                                    }
                                    apply_exstyle_and_frame(hwnd, orig_style);
                                    ShowWindow(
                                        hwnd,
                                        if was_iconic {
                                            SW_SHOWMINNOACTIVE
                                        } else {
                                            SW_SHOWNA
                                        },
                                    );
                                }
                            }
                        }
                    }

                    let mut hidden_guard = HiddenWindowsRestoreGuard {
                        entries: Vec::with_capacity(batch.len()),
                    };
                    for &h_val in &batch {
                        let hwnd = h_val as HWND;
                        if unsafe { IsWindow(hwnd) == 0 } {
                            continue;
                        }
                        unsafe {
                            let orig_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                            let was_iconic = IsIconic(hwnd) != 0;
                            hidden_guard.entries.push((hwnd, orig_style, was_iconic));
                            ShowWindow(hwnd, SW_HIDE);
                            let tool_style = (orig_style | WS_EX_TOOLWINDOW as isize)
                                & !(WS_EX_APPWINDOW as isize);
                            apply_exstyle_and_frame(hwnd, tool_style);
                        }
                    }

                    std::thread::sleep(std::time::Duration::from_millis(30));

                    let iconic_flags: Vec<(HWND, bool)> = hidden_guard
                        .entries
                        .iter()
                        .map(|&(hwnd, _, was_iconic)| (hwnd, was_iconic))
                        .collect();
                    for &(hwnd, was_iconic) in &iconic_flags {
                        if unsafe { IsWindow(hwnd) == 0 } {
                            continue;
                        }
                        unsafe {
                            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                            let app_style = (style & !(WS_EX_TOOLWINDOW as isize))
                                | (WS_EX_APPWINDOW as isize);
                            apply_exstyle_and_frame(hwnd, app_style);
                            ShowWindow(
                                hwnd,
                                if was_iconic {
                                    SW_SHOWMINNOACTIVE
                                } else {
                                    SW_SHOWNA
                                },
                            );
                        }
                        std::thread::sleep(std::time::Duration::from_millis(20));
                    }
                    hidden_guard.entries.clear();

                    for &h_val in batch.iter().rev() {
                        let hwnd = h_val as HWND;
                        if unsafe { IsWindow(hwnd) == 0 || IsIconic(hwnd) != 0 } {
                            continue;
                        }
                        unsafe {
                            SetWindowPos(
                                hwnd,
                                HWND_TOP,
                                0,
                                0,
                                0,
                                0,
                                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                            );
                        }
                    }
                    if !fg.is_null() && unsafe { IsWindowVisible(fg) } != 0 {
                        unsafe {
                            SetForegroundWindow(fg);
                        }
                    }
                }
            });
        sender
    });
    let _ = tx.try_send(ordered_hwnds);
}

#[cfg(not(windows))]
pub fn update_game_window_titles_order(
    _order: &[u32],
    _aliases: &std::collections::HashMap<u32, String>,
    _pids: Option<&std::collections::HashMap<u32, u32>>,
) {}
