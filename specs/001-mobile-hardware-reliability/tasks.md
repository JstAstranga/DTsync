# Tasks: Mobile, ADB & scrcpy Hardware Reliability

**Input**: Design documents from `/specs/001-mobile-hardware-reliability/`
**Prerequisites**: plan.md, spec.md

## Phase 1: Foundational Helpers

- [X] T001 Add `resolve_system32_exe(exe_name: &str)` in `src/storage.rs` and refactor `resolve_system32_curl` to use it
- [X] T002 Add `pub fn stop_package_sync(&self, serial: &str, user_id: u32, package: &str)` in `src/adb/packages.rs`
- [X] T003 Add `ime_policy_local: bool` (default `true`) to `ScrcpyComfortOptions` in `src/scrcpy/builder.rs` and `dtsync_ime_policy_local` default in `src/window/settings.rs`

## Phase 2: User Story 1 - Safe Multi-Account Launch, Stop & Profile Targeting (Priority: P1)

- [X] T004 [US1] Prevent `already_running` branch in `src/scrcpy/process.rs` (`launch_instance_with_slot`) from calling `adb.launch_package` (`am force-stop`); focus existing window cleanly
- [X] T005 [US1] Fix `resolve_account_target` in `src/scrcpy/mod.rs` so non-clone packages keep their true `user_id` (`User 10` Work Profile) instead of collapsing to `0`
- [X] T006 [US1] Update non-Tokio fallbacks in `stop_device_instance_inner` and `stop_instance` in `src/scrcpy/mod.rs` to call `stop_package_sync`
- [X] T007 [US1] Pass `--user 0` on clone APK install in `src/adb/packages.rs` (`install_apk_file`)

## Phase 3: User Story 2 - Multi-Tablet Wi-Fi Auto-Connect, ADB Server Safety & Screen State (Priority: P1)

- [X] T008 [US2] Remove `break;` in Wi-Fi auto-connect loop and guard `recover_usb_and_preserve_wifi_async` against active scrcpy instances/mirrors in `src/polling.rs`
- [X] T009 [US2] Replace global screen-off leakage with per-serial lookup in `src/polling.rs` and `src/scrcpy/screen.rs` (`is_device_screen_off`)
- [X] T010 [US2] Replace mirror 600ms `send_alt_o_to_mirror_for` focus-steal in `src/scrcpy/mirror.rs` with non-intrusive ADB `input keyevent 223` (`KEYCODE_SLEEP`) and record/restore `stay_on_while_plugged_in` cleanly in `src/scrcpy/process.rs` / `src/scrcpy/screen.rs`

## Phase 4: User Story 3 - Optional Virtual IME Lock, Android 14/15/16 OEM & Clone Update Detection (Priority: P2)

- [X] T011 [US3] Wire `comfort.ime_policy_local` in `src/scrcpy/builder.rs`, `src/ipc/workspace.rs`, `frontend/src/hooks/useDtsyncIpc.ts`, `frontend/src/components/settings/SystemTab.tsx`, and `frontend/src/i18n/translations.ts` (FR/EN/ES parity)
- [X] T012 [US3] Set `ADB_MDNS_AUTO_CONNECT=0` consistently in `src/adb/mod.rs` / `src/adb/device.rs` / `src/adb/wifi.rs` and resolve `arp.exe`/`ping.exe` via `storage::resolve_system32_exe`
- [X] T013 [US3] Shrink `get_resumed_entries` OAuth `dumpsys` payload in `src/adb/oauth.rs`, add adaptive Wi-Fi `--audio-buffer=50` in `src/scrcpy/builder.rs`, and add Mali/MediaTek/Tensor GPU sysfs + `is_plugged` AC/USB parsing + skip cold-start sleep in `src/adb/vitals.rs`
- [X] T014 [US3] Preserve prior `protect_battery` mode on Samsung One UI 7+ disable, classify `Private Space` vs `Second Space` cleanly in `src/adb/users.rs`, add `needs_update` clone vs official versionCode check + `whitelist_battery_apps` action (`src/adb/packages.rs`, `src/ipc/accounts.rs`, `frontend/`)

## Phase 5: Verification

- [X] T015 Add Rust unit tests (`tests/unit_tests.rs`) and Vitest tests (`frontend/src/__tests__/app.render.test.tsx`) for all Spec 001 requirements, then run `npm test`, `npm run build`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked`
