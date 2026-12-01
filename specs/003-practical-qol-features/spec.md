# Feature Specification: Practical Quality-of-Life & Multi-Account Workflow Features

**Feature Branch**: `003-practical-qol-features`  
**Created**: 2026-12-01  
**Status**: In Progress  
**Input**: Multidisciplinary Product, UI/UX & Engineering audit (`specs/003-practical-qol-features`)

## User Scenarios & Testing

### User Story 1 - Per-Team Automation Bundles & Crash Watchdog (Priority: P1)

A multi-account player can attach optional launch preferences (`layout_mode`, `quality_preset`, `audio_focus_mode`, `auto_comfort`) directly to each `TeamPreset`. Clicking Launch on a team applies its bundle automatically, and if an active game window drops unexpectedly (not stopped by user), a non-blocking toast with a 1-click **Relancer** action restores it immediately.

**Why this priority**: Saves repetitive setup steps at every session start and avoids wiping in a fight from silent scrcpy/ADB disconnects.

**Independent Test**: Rust serde roundtrip tests validate backward compatibility with legacy `teams.json` (`#[serde(default)]`); process crash monitor distinguishes clean user stop vs unexpected exit; Vitest validates Team editor bundle fields and crash-toast recovery button.

---

### User Story 2 - Window Ergonomics, Global Shortcuts, Passive Hover-Focus & 2-Monitor Tiling (Priority: P1)

Players gain optional **Passive Hover-Focus** (disabled by default, ~180ms debounce), **Swap Mouse Side Buttons** (`XButton1`/`XButton2`), **Multi-Monitor Balanced Tiling**, and three new global quick shortcuts (`Ctrl+Shift+G` Grid/Focus toggle, `Ctrl+Shift+M` Mute toggle, `Ctrl+Shift+H` Mini-HUD toggle).

**Why this priority**: Reduces repetitive clicking and mouse travel during turn-based tactical play while preserving strict Fair-Play `1 click = 1 action` compliance (focusing windows only, zero input broadcasting).

**Independent Test**: Pure unit tests in `tests/unit_tests.rs` verify `is_quick_shortcut_match` for `Ctrl+Shift+G/M/H`, swap xbutton mapping, hover-focus opt-in gate, and `calculate_multi_monitor_tiles`.

---

### User Story 3 - Wi-Fi Auto-Connect Controls, Batch Capture Toast Actions, Diagnostics Export & Almanax HDV Totals (Priority: P2)

1. `WifiConnectModal.tsx` exposes saved-device `auto_connect` switches directly inside the modal list.
2. Taking a screenshot or running batch **Capture Équipe** shows toast feedback with **Dossier** quick-open actions.
3. `HardwareDiagnosticModal` adds **Copier** and **Exporter (.txt)** buttons.
4. `AlmanaxTab.tsx` / `AlmanaxDrawer.tsx` add 1-click **Sync Équipe** (`xN`) multiplier sync and `copyAlmanaxShoppingList` appends an aggregated **HDV** resource total section.
5. Device cards / header display the active OAuth protection state clearly.

**Independent Test**: Vitest & `i18n.test.ts` + Rust unit tests pass across all new actions and localization keys.

## Requirements

- **FR-001**: Extend `TeamPreset` (`src/window/team.rs`, `frontend/src/types/dtsync.ts`, `TeamAndDeviceModals.tsx`) with optional `layout_mode`, `quality_preset`, `audio_focus_mode`, `auto_comfort` and apply them in `launch_team` (`src/ipc/accounts.rs`).
- **FR-002**: Emit `[INSTANCE_CRASHED]` -> `UserEvent::InstanceCrashed` -> frontend warn toast with `Relancer` `ToastAction` on unexpected non-user-stopped scrcpy exit (`src/scrcpy/process.rs`, `src/ipc/mod.rs`, `src/main.rs`, `useDtsyncIpc.ts`).
- **FR-003**: Extend `QuickAction` (`src/window/hooks.rs`, `src/main.rs`) with `ToggleGridFocus`, `ToggleMute`, `ToggleMiniHud`; add opt-in `hover_focus` (default `false`) and `swap_xbuttons` (default `false`); expose toggles in `SystemTab.tsx`.
- **FR-004**: Add `calculate_multi_monitor_tiles` + `dtsync_multi_monitor_tiling` support in `src/window/tiling.rs` & `FormatTab.tsx`.
- **FR-005**: Expose `auto_connect` toggles in `WifiConnectModal.tsx`; add `"take_team_screenshots"` (`src/ipc/devices.rs`) + capture toast actions; add Copy/Export in `InfoModals.tsx`; add Almanax **Sync Équipe** + HDV totals in `almanax.ts` / `AlmanaxTab.tsx` / `AlmanaxDrawer.tsx`; show per-device OAuth Auto badge in `DevicesSidebar.tsx`.

## Success Criteria

- **SC-001**: `npm test` and `npm run build` (`verify-contract.mjs` + `tsc` + `vite build`) pass 100%.
- **SC-002**: `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked` pass 100%.
