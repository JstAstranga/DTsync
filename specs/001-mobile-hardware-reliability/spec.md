# Feature Specification: Mobile, ADB & scrcpy Hardware Reliability

> **Superseding Note (2026-12-13):** Cloner-specific requirements in this historical specification (`FR-003`, `FR-004`, and the clone-update / OAuth-clone portions of `FR-008`) are superseded by [`specs/004-native-multiprofile-no-cloner/spec.md`](../004-native-multiprofile-no-cloner/spec.md) and Constitution `v2.0.0`, which prohibit APK cloning/modification and mandate 100% unmodified official Play Store APKs on native attached Android profiles.

**Feature Branch**: `001-mobile-hardware-reliability`
**Created**: 2026-12-01
**Status**: Approved
**Input**: User green light for Spec 001 (Mobile Engineer bug fixes & Android 14/15/16 improvements), keeping Android virtual keyboard confinement (`--display-ime-policy=local`) and UHID physical keyboard optional and toggleable by the user at any time.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Safe Multi-Account Launch, Stop & Profile Targeting (Priority: P1)

As a multi-account player on physical Android devices, clicking "Launch All" or interacting with individual clones / Work Profile slots must focus already-running windows without force-stopping them, stop only the targeted clone package, isolate clone APK installs to User 0, and preserve secondary profile IDs such as Work Profile (`User 10`).

**Why this priority**: Preventing live combat disconnections and cross-account closures is critical for session safety.

**Independent Test**: Verified by Rust unit tests covering `resolve_account_target`, `install_apk_file` CLI args, `stop_package_sync`, and `already_running` branch behavior.

**Acceptance Scenarios**:

1. **Given** an account instance is already running, **When** `launch_instance_with_slot` runs (`Launch All` or re-click), **Then** it focuses the window without invoking `am force-stop`.
2. **Given** a cloned package (`com.ankama.dofustouc1..3`) or Work Profile (`User 10`), **When** resolved, stopped, or installed via `install_apk_file`, **Then** installation targets `--user 0`, stopping hits the exact clone package, and `User 10` preserves `target_uid = 10`.

---

### User Story 2 - Multi-Tablet Wi-Fi Auto-Connect, ADB Server Safety & Per-Device Screen State (Priority: P1)

As a player with 2+ tablets, Wi-Fi auto-connect must reconnect every eligible saved tablet rather than stopping after the first one, USB probing must never kill `adb.exe` while active scrcpy sessions are running, and physical screen-off tracking must remain isolated per serial without stealing focus via global `Alt+O` key synthesis or leaving `stayon` permanently enabled.

**Why this priority**: Prevents silent multi-tablet Wi-Fi disconnects and focus stealing.

**Independent Test**: Tested with multi-device unit tests for per-serial screen-off queries, reconnect loop multi-target behavior, and stayon restoration guards.

**Acceptance Scenarios**:

1. **Given** 2 saved Wi-Fi devices with `auto_connect: true`, **When** idle reconnect triggers, **Then** both reachable devices are dialed instead of breaking after the first success.
2. **Given** an active scrcpy mirror or game window, **When** USB hardware probe finds an unmapped interface, **Then** `adb kill-server` is skipped cleanly.
3. **Given** physical screen is turned off or mirror initializes, **When** ensuring Display 0 sleep, **Then** global `keybd_event` `Alt+O` is avoided and screen state queries read per-device serial state.

---

### User Story 3 - Optional Virtual Keyboard Window Lock, Android 14/15/16 Compliance & Update Alerts (Priority: P2)

As a player on modern Android 14/15/16 tablets (Samsung One UI, Xiaomi HyperOS, Honor, Pixel), I need optional toggleable virtual-display IME confinement (`--display-ime-policy=local` ON/OFF anytime independently of UHID), battery-whitelist helper (`dumpsys deviceidle whitelist` + `RUN_ANY_IN_BACKGROUND`), clone outdated-version badges on Tuesday updates, and lightweight OAuth/vitals polling.

**Why this priority**: Keeps clones smooth at full FPS on aggressive OEMs and avoids surprises on weekly Play Store updates while preserving user control over keyboard behavior.

**Independent Test**: Tested with builder arg tests (`ime_policy_local: true/false`), vitals AC/USB plugged detection, version comparison helpers, and Vitest toggle checks in `SystemTab`.

**Acceptance Scenarios**:

1. **Given** the user toggles *Clavier virtuel dans fenêtre* ON or OFF in System settings, **When** launching virtual-display instances, **Then** `--display-ime-policy=local` is included only when enabled (never on `--display-id=0` mirror).
2. **Given** `com.ankama.dofustouch` has a higher `versionCode` than an installed clone `com.ankama.dofustouc1`, **When** accounts are detected, **Then** the clone reports `needs_update: true` and exposes a 1-click update action.

### Edge Cases

- What happens when `detect_accounts_detailed` runs offline or `dumpsys` omits `versionCode`? `needs_update` stays `false` with zero blocking failure.
- What happens when `User 150` (Knox Secure Folder) is detected? Preserved intact without crashing, and virtual-display IME toggle never touches primary mirror args.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: `launch_instance_with_slot` MUST return after focusing when `already_running` is true, without calling `adb.launch_package`.
- **FR-002**: `stop_device_instance_inner` and `stop_instance` non-Tokio fallbacks MUST call `adb.stop_package_sync(serial, target_uid, &pkg)`.
- **FR-003**: `resolve_account_target` MUST preserve secondary user IDs (e.g. `10`) unless the resolved package is a User-0 clone (`com.ankama.dofustouc*`).
- **FR-004**: `install_apk_file` MUST pass `--user 0` to `adb install` so clones stay isolated to User 0.
- **FR-005**: Wi-Fi auto-connect MUST attempt all eligible `auto_connect` saved devices without early `break`, and USB recovery MUST never kill `adb.exe` while active scrcpy sessions exist.
- **FR-006**: Physical screen-off state tracking MUST use per-device serial state rather than legacy global flags, avoid global `Alt+O` keystroke injection during mirror auto-sleep, and restore `stay_on_while_plugged_in` cleanly.
- **FR-007**: System settings MUST expose `dtsync_ime_policy_local` (default `true`, optional toggle ON/OFF anytime) controlling `--display-ime-policy=local` on `--new-display` instances alongside optional `dtsync_physical_keyboard`.
- **FR-008**: Android 14/15/16 improvements: set `ADB_MDNS_AUTO_CONNECT=0` consistently on ADB spawns, resolve `arp.exe`/`ping.exe` from `System32`, shrink OAuth `dumpsys` payload, add `is_plugged` / sysfs AC/USB detection + eliminate cold-start sleep, add `max-bframes=0` + adaptive audio buffer, add `whitelist_battery_apps` action, and surface `needs_update` for out-of-date clones.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: `cargo clippy --locked --all-targets -- -D warnings` passes with 0 warnings.
- **SC-002**: `cargo test --locked` and `npm test` + `npm run build` (`verify-contract.mjs`) pass with 0 failures.
