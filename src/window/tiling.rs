#[cfg(windows)]
pub fn get_primary_work_area() -> (i32, i32, u32, u32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA};
    use windows_sys::Win32::Foundation::RECT;

    unsafe {
        let mut rect: RECT = std::mem::zeroed();
        if SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            &mut rect as *mut _ as *mut std::ffi::c_void,
            0,
        ) != 0 {
            let width = (rect.right - rect.left).max(800) as u32;
            let height = (rect.bottom - rect.top).max(600) as u32;
            (rect.left, rect.top, width, height)
        } else {
            use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
            let w = GetSystemMetrics(SM_CXSCREEN).max(800) as u32;
            let h = GetSystemMetrics(SM_CYSCREEN).max(600) as u32;
            (0, 0, w, h)
        }
    }
}

#[cfg(not(windows))]
pub fn get_primary_work_area() -> (i32, i32, u32, u32) {
    (0, 0, 1920, 1080)
}

pub fn calculate_tile_layout(
    monitor_width: u32,
    monitor_height: u32,
    count: usize,
    index: usize,
) -> (i32, i32, u32, u32) {
    if count <= 1 {
        return (0, 0, monitor_width, monitor_height);
    }

    if count == 2 {
        let half_w = monitor_width / 2;
        let target_h = ((half_w as u64 * 9) / 16) as u32;
        let y = if monitor_height > target_h {
            ((monitor_height - target_h) / 2) as i32
        } else {
            0
        };
        let h = target_h.min(monitor_height);
        if index == 0 {
            (0, y, half_w, h)
        } else {
            (half_w as i32, y, monitor_width - half_w, h)
        }
    } else if count == 3 {
        let half_w = monitor_width / 2;
        let target_h = ((half_w as u64 * 9) / 16) as u32;
        let half_h = monitor_height / 2;
        let row_h = target_h.min(half_h);
        let center_x = ((monitor_width - half_w) / 2) as i32;
        let y_bottom = if monitor_height > row_h * 2 {
            (monitor_height - row_h) as i32
        } else {
            row_h as i32
        };
        match index {
            0 => (0, 0, half_w, row_h),
            1 => (half_w as i32, 0, monitor_width - half_w, row_h),
            _ => (center_x, y_bottom, half_w, row_h),
        }
    } else if count <= 4 {
        let half_w = monitor_width / 2;
        let half_h = monitor_height / 2;
        let target_h = ((half_w as u64 * 9) / 16) as u32;
        let row_h = target_h.min(half_h);
        let col = (index % 2) as i32;
        let row = ((index / 2) % 2) as i32;
        let w = if col == 0 { half_w } else { monitor_width - half_w };
        let y = if row == 0 {
            0
        } else if monitor_height > row_h * 2 {
            (monitor_height - row_h) as i32
        } else {
            row_h as i32
        };
        (col * half_w as i32, y, w, row_h)
    } else {
        let cols = count.div_ceil(2).clamp(3, 4);
        let rows = count.div_ceil(cols);
        let cell_w = monitor_width / cols as u32;
        let cell_h = monitor_height / rows as u32;
        let col = index % cols;
        let row = (index / cols).min(rows - 1);
        let w = if col + 1 == cols { monitor_width - cell_w * col as u32 } else { cell_w };
        let h = if row + 1 == rows { monitor_height - cell_h * row as u32 } else { cell_h };
        (
            (col as u32 * cell_w) as i32,
            (row as u32 * cell_h) as i32,
            w,
            h,
        )
    }
}

pub fn calculate_focus_vignettes_layout(
    monitor_width: u32,
    monitor_height: u32,
    count: usize,
    index: usize,
) -> (i32, i32, u32, u32) {
    if count <= 1 {
        return (0, 0, monitor_width, monitor_height);
    }
    let main_w = (monitor_width * 72) / 100;
    let side_w = monitor_width - main_w;
    if index == 0 {
        let main_h = ((main_w as u64 * 9) / 16).min(monitor_height as u64) as u32;
        let y = ((monitor_height.saturating_sub(main_h)) / 2) as i32;
        return (0, y, main_w, main_h);
    }
    let side_count = (count - 1).max(1) as u32;
    let side_idx = (index - 1) as u32;
    let cell_h = monitor_height / side_count;
    let h = if side_idx + 1 == side_count {
        monitor_height - cell_h * side_idx
    } else {
        cell_h
    };
    (main_w as i32, (side_idx * cell_h) as i32, side_w, h)
}

pub fn calculate_tile_layout_workarea(
    work_x: i32,
    work_y: i32,
    work_w: u32,
    work_h: u32,
    count: usize,
    index: usize,
) -> (i32, i32, u32, u32) {
    let (rel_x, rel_y, w, h) = calculate_tile_layout(work_w, work_h, count, index);
    (work_x + rel_x, work_y + rel_y, w, h)
}

#[cfg(windows)]
pub fn tile_focus_vignettes() -> usize {
    use super::focus::{clear_all_pip_states, list_game_windows};
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, SetForegroundWindow, SetWindowPos, ShowWindow, HWND_NOTOPMOST,
        SW_RESTORE, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    };

    let mut games = list_game_windows();
    if games.is_empty() {
        return 0;
    }
    let fg = unsafe { GetForegroundWindow() } as isize;
    if let Some(pos) = games.iter().position(|(h, _)| *h == fg)
        && pos != 0
    {
        let active = games.remove(pos);
        games.insert(0, active);
    }

    clear_all_pip_states();
    let (wx, wy, ww, wh) = get_window_monitor_work_area(games[0].0);
    let count = games.len();
    for (idx, (hwnd_val, _)) in games.iter().enumerate() {
        let hwnd = *hwnd_val as HWND;
        let (rx, ry, w, h) = calculate_focus_vignettes_layout(ww, wh, count, idx);
        unsafe {
            ShowWindow(hwnd, SW_RESTORE);
            SetWindowPos(
                hwnd,
                HWND_NOTOPMOST,
                wx + rx,
                wy + ry,
                w as i32,
                h as i32,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
    unsafe {
        SetForegroundWindow(games[0].0 as HWND);
    }
    count
}

#[cfg(not(windows))]
pub fn tile_focus_vignettes() -> usize {
    0
}

#[cfg(windows)]
pub fn get_window_monitor_work_area(hwnd_val: isize) -> (i32, i32, u32, u32) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    unsafe {
        let hmon = MonitorFromWindow(hwnd_val as HWND, MONITOR_DEFAULTTONEAREST);
        if !hmon.is_null() {
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(hmon, &mut mi) != 0 {
                let r = mi.rcWork;
                let w = (r.right - r.left).max(800) as u32;
                let h = (r.bottom - r.top).max(600) as u32;
                return (r.left, r.top, w, h);
            }
        }
    }
    get_primary_work_area()
}

static MULTI_MONITOR_TILING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub fn set_multi_monitor_tiling_enabled(enabled: bool) {
    MULTI_MONITOR_TILING.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

pub fn is_multi_monitor_tiling_enabled() -> bool {
    MULTI_MONITOR_TILING.load(std::sync::atomic::Ordering::Relaxed)
}

/// Distributes `count` windows evenly across `monitors` work areas `(x, y, w, h)` in left-to-right order.
pub fn calculate_multi_monitor_tiles(
    monitors: &[(i32, i32, u32, u32)],
    count: usize,
) -> Vec<(i32, i32, u32, u32)> {
    if count == 0 || monitors.is_empty() {
        return Vec::new();
    }
    let m_len = monitors.len();
    let mut per_mon_counts = vec![0usize; m_len];
    for idx in 0..count {
        per_mon_counts[idx % m_len] += 1;
    }
    let mut per_mon_seen = vec![0usize; m_len];
    let mut rects = Vec::with_capacity(count);
    for idx in 0..count {
        let m_idx = idx % m_len;
        let sub_idx = per_mon_seen[m_idx];
        per_mon_seen[m_idx] += 1;
        let (wx, wy, ww, wh) = monitors[m_idx];
        rects.push(calculate_tile_layout_workarea(
            wx,
            wy,
            ww,
            wh,
            per_mon_counts[m_idx],
            sub_idx,
        ));
    }
    rects
}

#[cfg(windows)]
pub fn list_monitor_work_areas() -> Vec<(i32, i32, u32, u32)> {
    use windows_sys::Win32::Foundation::{LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
    };

    unsafe extern "system" fn enum_mon(
        hmon: HMONITOR,
        _hdc: HDC,
        _lprc: *mut RECT,
        lparam: LPARAM,
    ) -> i32 {
        if hmon.is_null() || lparam == 0 {
            return 1;
        }
        unsafe {
            let list = &mut *(lparam as *mut Vec<(i32, i32, u32, u32)>);
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(hmon, &mut mi) != 0 {
                let r = mi.rcWork;
                let w = (r.right - r.left).max(800) as u32;
                let h = (r.bottom - r.top).max(600) as u32;
                list.push((r.left, r.top, w, h));
            }
        }
        1
    }

    let mut monitors: Vec<(i32, i32, u32, u32)> = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(enum_mon),
            &mut monitors as *mut _ as LPARAM,
        );
    }
    monitors.sort_by_key(|(x, y, _, _)| (*x, *y));
    if monitors.is_empty() {
        monitors.push(get_primary_work_area());
    }
    monitors
}

#[cfg(windows)]
pub fn tile_all_game_windows() -> usize {
    use super::focus::{clear_all_pip_states, list_game_windows};
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, SetForegroundWindow, SetWindowPos, ShowWindow, HWND_NOTOPMOST,
        SW_RESTORE, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    };

    let games = list_game_windows();
    if games.is_empty() {
        return 0;
    }

    let prev_fg = unsafe { GetForegroundWindow() } as isize;
    let restore_fg = games
        .iter()
        .find(|(h, _)| *h == prev_fg)
        .map(|(h, _)| *h)
        .unwrap_or(games[0].0);

    clear_all_pip_states();
    let count = games.len();
    let multi_rects = if is_multi_monitor_tiling_enabled() {
        let mons = list_monitor_work_areas();
        if mons.len() >= 2 && count >= 2 {
            Some(calculate_multi_monitor_tiles(&mons, count))
        } else {
            None
        }
    } else {
        None
    };
    let (wx, wy, ww, wh) = get_window_monitor_work_area(games[0].0);

    for (idx, (hwnd_val, _)) in games.iter().enumerate() {
        let hwnd = *hwnd_val as HWND;
        let (x, y, w, h) = multi_rects
            .as_ref()
            .and_then(|r| r.get(idx).copied())
            .unwrap_or_else(|| calculate_tile_layout_workarea(wx, wy, ww, wh, count, idx));
        unsafe {
            ShowWindow(hwnd, SW_RESTORE);
            SetWindowPos(
                hwnd,
                HWND_NOTOPMOST,
                x,
                y,
                w as i32,
                h as i32,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
    unsafe {
        SetForegroundWindow(restore_fg as HWND);
    }

    count
}

#[cfg(not(windows))]
pub fn tile_all_game_windows() -> usize {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_window_tiling_single_account_takes_full_work_area() {
        let (x, y, w, h) = calculate_tile_layout(1920, 1080, 1, 0);
        assert_eq!((x, y, w, h), (0, 0, 1920, 1080));
    }

    #[test]
    fn test_window_tiling_two_accounts_split_work_area_50_50() {
        let (x0, y0, w0, h0) = calculate_tile_layout(1920, 1080, 2, 0);
        assert_eq!((x0, y0, w0, h0), (0, 270, 960, 540));

        let (x1, y1, w1, h1) = calculate_tile_layout(1920, 1080, 2, 1);
        assert_eq!((x1, y1, w1, h1), (960, 270, 960, 540));
    }

    #[test]
    fn test_window_tiling_three_accounts_balanced_16_9() {
        let (x0, y0, w0, h0) = calculate_tile_layout(1920, 1080, 3, 0);
        assert_eq!((x0, y0, w0, h0), (0, 0, 960, 540));

        let (x1, y1, w1, h1) = calculate_tile_layout(1920, 1080, 3, 1);
        assert_eq!((x1, y1, w1, h1), (960, 0, 960, 540));

        let (x2, y2, w2, h2) = calculate_tile_layout(1920, 1080, 3, 2);
        assert_eq!((x2, y2, w2, h2), (480, 540, 960, 540));
    }

    #[test]
    fn test_window_tiling_four_accounts_2x2_grid() {
        let (x0, y0, w0, h0) = calculate_tile_layout(1920, 1080, 4, 0);
        assert_eq!((x0, y0, w0, h0), (0, 0, 960, 540));

        let (x1, y1, w1, h1) = calculate_tile_layout(1920, 1080, 4, 1);
        assert_eq!((x1, y1, w1, h1), (960, 0, 960, 540));

        let (x2, y2, w2, h2) = calculate_tile_layout(1920, 1080, 4, 2);
        assert_eq!((x2, y2, w2, h2), (0, 540, 960, 540));

        let (x3, y3, w3, h3) = calculate_tile_layout(1920, 1080, 4, 3);
        assert_eq!((x3, y3, w3, h3), (960, 540, 960, 540));
    }

    #[test]
    fn test_window_tiling_workarea_offset_applied_accurately() {
        let (x, y, w, h) = calculate_tile_layout_workarea(50, 40, 1820, 1000, 2, 1);
        assert_eq!((x, y, w, h), (50 + 910, 40 + 244, 910, 511));
    }
}
