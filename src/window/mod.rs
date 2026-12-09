pub mod aliases;
pub mod audio;
pub mod focus;
pub mod hooks;
pub mod mouse;
pub mod overlay;
pub mod placement;
pub mod preview_dock;
pub mod settings;
pub mod team;
pub mod tiling;
pub mod tray;

pub use aliases::*;
pub use audio::*;
pub use focus::*;
pub use hooks::*;
pub use mouse::*;
pub use overlay::*;
pub use placement::*;
pub use preview_dock::*;
pub use settings::*;
pub use team::*;
pub use tiling::*;
pub use tray::*;

pub struct WindowManager;

impl WindowManager {
    pub fn focus_account(user_id: u32) { focus::focus_account(user_id); }
    pub fn cycle_next() { focus::cycle_next(); }
    pub fn cycle_prev() { focus::cycle_prev(); }
    pub fn focus_window(hwnd: isize) { focus::focus_window(hwnd); }
    pub fn list_game_windows() -> Vec<(isize, String)> { focus::list_game_windows() }
    pub fn is_game_or_dashboard_active() -> bool { focus::is_game_or_dashboard_active() }
    pub fn record_all_open_game_windows() { placement::record_all_open_game_windows(); }
    pub fn start_periodic_placement_recorder() { placement::start_periodic_placement_recorder(); }
    pub fn is_layout_persistence_enabled() -> bool { placement::is_layout_persistence_enabled() }
    pub fn set_layout_persistence_enabled(enabled: bool) { placement::set_layout_persistence_enabled(enabled); }
    pub fn toggle_layout_persistence() -> bool { placement::toggle_layout_persistence() }
    pub fn reset_window_placements() -> anyhow::Result<()> { placement::reset_window_placements() }
    pub fn init_layout_persistence() -> bool { placement::init_layout_persistence() }
    pub fn is_auto_maximize_enabled() -> bool { placement::is_auto_maximize_enabled() }
    pub fn set_auto_maximize_enabled(enabled: bool) { placement::set_auto_maximize_enabled(enabled); }
    pub fn toggle_auto_maximize() -> bool { placement::toggle_auto_maximize() }
}
