# Tasks: Practical Quality-of-Life & Multi-Account Workflow Features

**Input**: Design documents from `/specs/003-practical-qol-features/`
**Prerequisites**: plan.md, spec.md

## Phase 1: Backend Bundles, Watchdog, Hooks & Multi-Monitor Tiling

- [X] T001 Extend `TeamPreset` in `src/window/team.rs` with `layout_mode`, `quality_preset`, `audio_focus_mode`, `auto_comfort` (`#[serde(default)]`) and apply them in `src/ipc/accounts.rs` (`launch_team`)
- [X] T002 Emit `[INSTANCE_CRASHED]` -> `UserEvent::InstanceCrashed` in `src/scrcpy/process.rs`, `src/ipc/mod.rs`, and `src/main.rs` on unexpected exit
- [X] T003 Add `ToggleGridFocus`, `ToggleMute`, `ToggleMiniHud` quick shortcuts, opt-in `hover_focus` (debounced >= 180ms), and `swap_xbuttons` in `src/window/hooks.rs`, `src/window/focus.rs`, `src/window/settings.rs`, `src/ipc/workspace.rs`, and `src/main.rs`
- [X] T004 Add `calculate_multi_monitor_tiles` and `dtsync_multi_monitor_tiling` support in `src/window/tiling.rs`
- [X] T005 Add `take_team_screenshots` batch IPC handler & `UserEvent::CaptureSaved` notification in `src/ipc/devices.rs`, `src/ipc/mod.rs`, and `src/main.rs`

## Phase 2: Frontend UI Wiring & Localization

- [X] T006 Update `frontend/src/types/dtsync.ts` and `frontend/src/i18n/translations.ts` (FR/EN/ES parity) for all Spec 003 keys
- [X] T007 Wire `updateInstanceCrashed`, `updateCaptureSaved`, `takeTeamScreenshots`, `isHoverFocus`, `isSwapXbuttons`, `isMultiMonitorTiling`, and `launch_team` bundle state in `frontend/src/hooks/useDtsyncIpc.ts`
- [X] T008 Wire Team bundle fields in `TeamAndDeviceModals.tsx`, `SystemTab.tsx` (hover-focus + swap XButtons + team screenshot), `FormatTab.tsx` (multi-monitor tiling toggle), `WifiConnectModal.tsx` (per-device `auto_connect` toggle), `InfoModals.tsx` (diagnostic Copy/Export + shortcuts modal labels), `DevicesSidebar.tsx` (OAuth Auto badge), `almanax.ts` (HDV aggregated summary), and `AlmanaxTab.tsx`/`AlmanaxDrawer.tsx` (`Sync Équipe`)

## Phase 3: Verification

- [X] T009 Add Rust unit tests (`tests/unit_tests.rs`) and Vitest tests (`frontend/src/__tests__/app.render.test.tsx`) for Spec 003 features, then run `npm test`, `npm run build`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked`
