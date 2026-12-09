use std::path::Path;

#[cfg(windows)]
pub fn pick_folder_dialog(initial_dir: Option<&str>, title: &str) -> Option<String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows_sys::Win32::UI::Shell::{
        BIF_EDITBOX, BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW,
        SHBrowseForFolderW, SHGetPathFromIDListW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW;

    const BFFM_INITIALIZED: u32 = 1;
    const BFFM_SETSELECTIONW: u32 = 0x0400 + 103;

    unsafe extern "system" fn browse_cb(
        hwnd: HWND,
        msg: u32,
        _lparam: LPARAM,
        data: LPARAM,
    ) -> i32 {
        if msg == BFFM_INITIALIZED && data != 0 {
            unsafe {
                SendMessageW(hwnd, BFFM_SETSELECTIONW, 1, data);
            }
        }
        0
    }

    let mut title_w: Vec<u16> = std::ffi::OsStr::new(title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let initial_w: Option<Vec<u16>> = initial_dir.map(|d| {
        std::ffi::OsStr::new(d)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    });
    let mut display_buf = [0u16; 260];

    unsafe {
        let hr = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let should_uninit = hr == 0 || hr == 1; // S_OK or S_FALSE
        struct ComUninitGuard(bool);
        impl Drop for ComUninitGuard {
            fn drop(&mut self) {
                if self.0 {
                    unsafe {
                        CoUninitialize();
                    }
                }
            }
        }
        let _com_guard = ComUninitGuard(should_uninit);

        let mut bi: BROWSEINFOW = std::mem::zeroed();
        bi.pszDisplayName = display_buf.as_mut_ptr();
        bi.lpszTitle = title_w.as_ptr();
        bi.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE | BIF_EDITBOX;
        if let Some(ref init) = initial_w {
            bi.lpfn = Some(browse_cb);
            bi.lParam = init.as_ptr() as LPARAM;
        }
        let _ = &mut title_w;

        let pidl = SHBrowseForFolderW(&bi);
        if !pidl.is_null() {
            let mut path_buf = [0u16; 1024];
            let ok = SHGetPathFromIDListW(pidl, path_buf.as_mut_ptr());
            CoTaskMemFree(pidl as *const core::ffi::c_void);
            if ok != 0 {
                let len = path_buf.iter().position(|&c| c == 0).unwrap_or(0);
                if len > 0 {
                    return Some(
                        OsString::from_wide(&path_buf[..len])
                            .to_string_lossy()
                            .to_string(),
                    );
                }
            }
        }
        None
    }
}

#[cfg(not(windows))]
pub fn pick_folder_dialog(_initial_dir: Option<&str>, _title: &str) -> Option<String> {
    None
}

#[cfg(windows)]
fn run_json_file_dialog(save: bool, default_name: &str, title_str: &str) -> Option<String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_OVERWRITEPROMPT,
        OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };

    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    let filter: Vec<u16> = "Fichier JSON (*.json)\0*.json\0Tous (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title: Vec<u16> = std::ffi::OsStr::new(title_str)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let def_ext: Vec<u16> = "json\0".encode_utf16().collect();
    let mut file_buf = [0u16; 1024];
    if save {
        for (i, ch) in default_name.encode_utf16().take(file_buf.len() - 1).enumerate() {
            file_buf[i] = ch;
        }
    }

    unsafe {
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.lpstrFile = file_buf.as_mut_ptr();
        ofn.nMaxFile = file_buf.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        if save {
            ofn.lpstrDefExt = def_ext.as_ptr();
            ofn.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
        } else {
            ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
        }
        let ok = if save {
            GetSaveFileNameW(&mut ofn)
        } else {
            GetOpenFileNameW(&mut ofn)
        };
        if ok != 0 {
            let len = file_buf.iter().position(|&c| c == 0).unwrap_or(0);
            if len > 0 {
                return Some(
                    OsString::from_wide(&file_buf[..len])
                        .to_string_lossy()
                        .to_string(),
                );
            }
        }
        None
    }
}

#[cfg(windows)]
pub fn pick_save_json_dialog(default_name: &str) -> Option<String> {
    run_json_file_dialog(true, default_name, "Exporter la configuration DTSync")
}

#[cfg(not(windows))]
pub fn pick_save_json_dialog(_default_name: &str) -> Option<String> {
    None
}

#[cfg(windows)]
pub fn pick_open_json_dialog() -> Option<String> {
    run_json_file_dialog(false, "", "Importer une configuration DTSync")
}

#[cfg(not(windows))]
pub fn pick_open_json_dialog() -> Option<String> {
    None
}

#[cfg(windows)]
fn resolve_explorer_exe() -> Option<std::path::PathBuf> {
    if let Some(sys_root) = std::env::var_os("SystemRoot") {
        let candidate = std::path::PathBuf::from(sys_root).join("explorer.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let fallback = std::path::PathBuf::from(r"C:\Windows\explorer.exe");
    fallback.is_file().then_some(fallback)
}

#[cfg(windows)]
fn shell_execute_open(target: &std::ffi::OsStr) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let op: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
    let target_w: Vec<u16> = target.encode_wide().chain(Some(0)).collect();
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            target_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn open_folder_in_explorer(dir: &Path) {
    #[cfg(windows)]
    if let Some(explorer) = resolve_explorer_exe() {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new(explorer)
            .arg(dir)
            .creation_flags(0x08000000)
            .spawn();
    }
    #[cfg(not(windows))]
    let _ = dir;
}

/// Opens a captured screenshot or video file with the default system viewer.
pub fn open_file_in_viewer(file_path: &Path) {
    if !file_path.is_file() {
        return;
    }
    let allowed_ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .is_some_and(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg" | "mkv" | "mp4"));
    if !allowed_ext {
        return;
    }
    #[cfg(windows)]
    shell_execute_open(file_path.as_os_str());
    #[cfg(not(windows))]
    let _ = file_path;
}

/// Opens an HTTPS URL in the user's default system browser without spawning a shell.
pub fn open_external_url(url: &str) {
    if !url.starts_with("https://") {
        return;
    }
    #[cfg(windows)]
    shell_execute_open(std::ffi::OsStr::new(url));
    #[cfg(not(windows))]
    let _ = url;
}
