# Implementation Plan: Mobile, ADB & scrcpy Hardware Reliability

**Branch**: `001-mobile-hardware-reliability` | **Date**: 2026-12-01 | **Spec**: [spec.md](./spec.md)

## Summary

Harden physical Android multi-tablet & multi-account reliability across ADB, scrcpy process lifecycle, Wi-Fi auto-connect, screen power management, Android 14/15/16 OEM compatibility, optional virtual-display IME policy toggling, and out-of-date clone detection.

## Technical Context

**Language/Version**: Rust (Edition 2024, Tokio async) + TypeScript / React 19
**Primary Dependencies**: `tokio`, `serde`, `serde_json`, `anyhow`, `windows` (Win32), `wry`/`tao`, Tailwind CSS v4
**Storage**: `%LOCALAPPDATA%\DTSync\` atomic JSON persistence (`settings.json`, `devices.json`)
**Testing**: `cargo test --locked`, `cargo clippy --locked --all-targets -- -D warnings`, `vitest`, `tsc --noEmit`, `verify-contract.mjs`
**Target Platform**: Windows 10/11 controlling real Android phones/tablets via ADB + scrcpy

## Constitution Check

* **I. Real Android Hardware Only**: PASS — physical devices only, no emulators.
* **II. Fair-Play Golden Rule**: PASS — 1 human click = 1 action; `whitelist_battery_apps` & `needs_update` only inspect/configure Android package health.
* **III. Zero Proprietary Assets & Credential Privacy**: PASS — no binaries or credentials stored/logged.
* **IV. Hardware Safety & Deterministic Control**: PASS — explicit device serial targeting, restore prior `stay_on_while_plugged_in` & `protect_battery` safely.
* **V. Quality Gates & Multilingual Parity**: PASS — FR/EN/ES keys kept aligned across `translations.ts`, strict zero clippy warnings & green tests.

## Concrete Architecture Changes

1. **Process & Package Target Safety (`src/scrcpy/process.rs`, `src/scrcpy/mod.rs`, `src/adb/packages.rs`)**
   - `already_running`: focus window cleanly without calling `adb.launch_package` (`am force-stop`).
   - `resolve_account_target`: keep `user_id` intact when `account_packages` maps non-clone packages (preserving `User 10` Work Profile).
   - `stop_package_sync`: add exact package stop helper and call from `stop_device_instance_inner` & `stop_instance` sync fallbacks.
   - `install_apk_file`: pass `--user 0` on `adb install`.
2. **Polling & Multi-Tablet Wi-Fi / Screen Safety (`src/polling.rs`, `src/scrcpy/mirror.rs`, `src/scrcpy/screen.rs`)**
   - Remove `break;` in Wi-Fi auto-connect loop.
   - Guard `recover_usb_and_preserve_wifi_async` against active scrcpy instances/mirrors and known USB statuses in `all_statuses`.
   - Use per-serial screen-off tracking cleanly in `is_device_screen_off(&serial)` / `polling.rs`, replace 600ms mirror `Alt+O` keybd_event with ADB `input keyevent 223` (`KEYCODE_SLEEP`), and restore prior `stay_on_while_plugged_in` on last-instance/mirror shutdown.
3. **Optional Virtual Keyboard IME Lock (`src/scrcpy/builder.rs`, `src/scrcpy/mod.rs`, `src/window/settings.rs`, `src/ipc/workspace.rs`, `frontend/`)**
   - Add `ime_policy_local: bool` (`dtsync_ime_policy_local`, default `true`) in `StreamComfortOptions`, persisted in settings, toggled via `set_ime_policy_local` / `toggle_ime_policy_local`, exposed as a switch in `SystemTab.tsx`.
   - Pass `--display-ime-policy=local` on `--new-display` instances ONLY when `comfort.ime_policy_local` is `true` (keeping primary mirror free of `--display-ime-policy`).
4. **Android 14/15/16, OAuth & Vitals Optimization (`src/adb/{mod,oauth,vitals,wifi,packages,users}.rs`, `src/storage.rs`, `src/ipc/`)**
   - Add `ADB_MDNS_AUTO_CONNECT=0` on `run_async` / `list_devices_and_statuses_async` / `connect_wifi_endpoint`.
   - Add `storage::resolve_system32_exe("arp.exe" | "ping.exe")` helper in `adb/wifi.rs`.
   - Compact `dumpsys activity activities` in `adb/oauth.rs` with targeted shell grep (`topResumedActivity=|mResumedActivity=|ResumedActivity:`).
   - Add Mali/MediaTek/Tensor GPU sysfs paths & `is_plugged` (`AC/USB powered`) in `adb/vitals.rs`, remove cold-start 120ms sleep, and preserve prior `protect_battery` value when disabling 80% protection on One UI 7+.
   - Add `max-bframes=0` + adaptive `--audio-buffer` (`30` USB / `50` Wi-Fi) when audio forwarding is active in `scrcpy/builder.rs`.
   - Add `needs_update` detection comparing `com.ankama.dofustouch` vs `com.ankama.dofustouc1..3` `versionCode` during account detection + `whitelist_battery_apps` action (`SystemTab.tsx` / `DevicesSidebar.tsx`).
