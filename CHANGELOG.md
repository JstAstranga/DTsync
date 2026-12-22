# Changelog

All notable changes to **DTSync** are documented in this file.

## [Unreleased]

### Fixed & Hardened
- **Config Import UTF-8 Safety & Device Names Backup**: Replaced byte-index `String::truncate()` with character-safe `truncate_chars()` in `config_io.rs` (prevents instant-abort panics on accented team names or aliases), added `avant-import.json` backup before import, and included `device_names` in export/import bundles (`version: 2`).
- **Updater Security**: Counted actual decompressed bytes instead of untrusted ZIP header sizes in `extract_zip_safe`, rejected symlink entries, verified redirect allowlist on `api.github.com`, and scoped WebView2 exit wait strictly to child processes of `$parentPid`.
- **Storage Durability**: Added `File::create_new(true)` + `sync_all()` in `atomic_write_bytes` and removed the non-atomic `std::fs::write` fallback.
- **ADB & Multi-Device Safety**: Routed remaining direct `adb.exe` spawns (`scrcpy/screen.rs`, `capture/mod.rs`, `ipc/devices/wifi_pairing.rs`) through companion SHA-256 verification and `ADB_LIBUSB=0`; added shell argument quoting and non-doubling timeout handling in `shell_with_tcp_addr_or_fallback`; stopped `disable_wifi_mode` from resetting unrelated USB tablets; targeted exact Wi-Fi serial in `toggle_wifi_mode`; emitted QR pairing timeout status after 120 s; checked all `all_statuses` entries for `unauthorized`; and switched `vitals` cache invalidation to per-serial.
- **Audio, Recovery & Polling**: Added `WAVE_FORMAT_EXTENSIBLE` `SubFormat` + 24-bit/32-bit int PCM + `nBlockAlign` handling in `wasapi_audio.rs`; added `doze_added` ownership field and full duplicate-record clearing + error logging in `crash_recovery_journal.json`; added mirror unlock watcher generation guard; made `placement` debouncer restartable; split exit stop vs hardware-restore timeouts; added 12 s per-device poll timeout; purged >14-day Almanax cache at startup; avoided duplicate `pm list users` in `detect_accounts_detailed`; and switched Replay ring buffer to lazy allocation.
- **Frontend Safety, UX & Accessibility**: Defaulted `applyAllDevices` to `false` to prevent accidental multi-device broadcasts; fixed fake "Device ready" message in USB guide modal when disconnected; stopped clearing unscoped alias/class fallbacks across devices; converted `setAccountClass` & `setTeamNote` to functional updaters; scoped `AccountClassPicker` outside-click close to its own container; stopped auto-refilling cleared Wi-Fi IP input; fixed `WifiManualLanTab` 390 px layout + numeric input hints; cleaned up `FooterJournal` resize listeners on unmount; fixed WCAG AA contrast on `slate`, `nord-frost`, and `dracula` status colors; and corrected `en.ts` Secure Folder descriptions.

### Added
- **Global Instant Replay Hotkey (`Ctrl+Shift+R`)**: Save the 30-second Instant Replay clip directly while playing.
- **Localized Almanax Fetch Helper**: Added `fetch_day_html_async_lang(date, lang)` supporting `fr`/`en`/`es`.

### Removed
- **Complete APK Cloner, JRE & JAR Removal**: Removed the entire local APK cloner subsystem (`src/cloner/`), OAuth clone routing, `tools/APKEditor.jar`, `tools/uber-apk-signer.jar`, and the bundled portable `tools/jre/` mini-JRE. `package_dtsync.ps1` now explicitly purges stale `jre/`, `APKEditor.jar`, `uber-apk-signer.jar`, and pre-refactor `v1.0.2`-`v1.2.0` ZIPs before generating `tools/manifest.sha256` and fails the ZIP safety audit if any `.jar`, `jre/`, or `clone_keystore` entry is present.

### Changed
- **100% Official Native Multi-Profile Workflow**: DTSync now runs strictly the unmodified official Google Play Store `com.ankama.dofustouch` APK across native attached Android profiles (Main `User 0`, Island / Work Profile, OEM Dual App / App Cloner, Samsung Secure Folder `User 150`, and additional Android devices for 4+ accounts), with strict User 0 read-only protection.
- **Built-In 5-Tab Setup Guide & Docs**: Replaced cloning flows with an in-app 5-tab official multi-profile setup guide and updated `README.md`, `README.en.md`, `docs/GUIDE_COMPLET_A_A_Z.md`, `docs/CGU_ANKAMA_ET_CONFORMITE.md`, `SECURITY.md`, `LICENSE`, `tools/README.md`, and Spec-Kit Constitution (`v2.0.0`) / Spec `004-native-multiprofile-no-cloner`.

## [1.5.0] - 2026-12-12

### Added & Changed
- Native ADB TCP framing (`127.0.0.1:5037`) with `track-devices-l` push updates and Windows `ADB_LIBUSB=0` compatibility.
- PC video capture 60 FPS via MediaFoundation + WASAPI AAC game audio + 30 s Instant Replay ring buffer.
- Multi-monitor maximized main window placement persistence, fast clean exit, and explicit header update button.
- Modular Rust IPC/scrcpy/window architecture and React hook extraction.

## [1.3.0] - 2026-12-04

### Fixed
- **scrcpy Ports, Mirror & Recording**: Protected uncommitted scrcpy/mirror/screen-off port allocations with a 15s reservation TTL during concurrent launches; verified exact PID ownership in scrcpy & mirror exit watchers; skipped redundant tablet wakeups when manually relaunching mirror; restored `svc power stayon` atomically; drained `spawn_child_reaper` stderr without blocking; stopped headless MKV recordings gracefully via `CTRL_C_EVENT`/`CTRL_BREAK_EVENT` so MP4/MKV headers finalize; bypassed PNG roundtrip on clipboard screenshots (`BGRA -> CF_DIB`); and preserved `-d` display targeting on screenshots.
- **ADB Polling & Cloner Reliability**: Kept USB paused devices paused instead of overriding `active_serial`; cleared `tracked_connected_serials` on disconnect; enabled background Wi-Fi `auto_connect` even when another tablet is already connected over USB (skipping already connected endpoints with bounded semaphore concurrency); re-resolved `active_serial` and `vitals` after `DeviceDeduplicator`; debounced `MultiDevicesList("[]")` on single-tick glitches; retried incomplete `get_device_info` fallbacks; preserved secondary identical-model mDNS tablets; scanned all `/sys/class/power_supply/*/online` entries for USB-PD charging; fixed APK clone User 0 updates (`uid < 10`); fixed checked integer offsets and 4-byte `style_pad` in AXML binary XML patching; and eliminated stray `"java"`/`"explorer.exe"` CWD lookups.
- **Security, IPC & Test Isolation**: Added WebView2 navigation/new-window guards, strict CSP `<meta>` tag, 256 KB IPC payload cap, Ankama domain allowlist for Almanax icons, full IPC validation across `serial`/`device_serial`/`endpoint`/`ip`/`teams`, immediate QR pairing loop cancellation on abort, hotkey reload on settings import, and full temp-directory isolation (`dtsync_config_path`, `saved_devices.json`, `last_wifi_ip.txt`) so unit tests never touch user AppData.
- **Win32 Focus, Mini-HUD & UI/A11y**: Fixed `PIP_SAVED_RECTS` against minimized `-32000` rects and restored iconic windows before PiP; preserved iconic/foreground state during taskbar reordering; scoped multi-tablet `window_placements.json` keys so shared `user_0` windows never thrash; added native compact floating window resize + `<RecordingPill>` in Mini-HUD mode; eliminated duplicate/premature screenshot toasts and keystroke fan-out from Wi-Fi modal inputs; fixed warm Auto USB/Wi-Fi codec switching and disconnected `deviceSourceFilter` resets; kept game timers alerting across right-panel tab switches; fixed `[SUCCESS]` log parsing and clipboard log translations; improved `nord-frost` WCAG AA contrast and `<1280px` panel sizing; and completed FR/EN/ES localization.

## [1.2.0] - 2026-11-30

### Performance & Event-Driven Engine
- **Zero-Polling Idle Architecture**: Replaced timer polling loops with native Windows **`WM_DEVICECHANGE`** USB plug/unplug detection and **`SetWinEventHook` + in-memory `WindowRegistry`** window tracking (~0% idle CPU usage).
- **Parallel Multi-Device Polling**: Added parallel per-device `JoinSet` polling in `src/polling.rs`, offloaded Wi-Fi auto-connect probes off the main poll loop, and preserved the 20s account detection cache TTL.
- **Sibling-Batched ADB & Faster scrcpy Launch**: Consolidated pre-launch account/package ADB calls into batched queries, bypassed clipboard auto-sync on secondary accounts (`--no-clipboard-autosync`), enabled **`Direct3D11`** (`D3D11VA` zero-copy), scoped **1s IDR** keyframes strictly to Wi-Fi, and tuned Tablet 2K `WideBlackBars` DPI (`315`).
- **Faster Local Cloning & PNG Capture**: Upgraded APK cloning with stack-chunked streaming SHA-1, batched Adler-32, `crc32fast`, raw zip entry copy, and temporary directory cleanup, plus row-by-row zlib PNG compression and Release **LTO** (`lto = true`).

### Security, Reliability & Win32 Lifecycle
- **Atomic File Storage & Safe Guards**: Centralized corruption-safe `.corrupt` archiving and atomic write-before-replace across settings, window placements, teams, aliases, and saved devices; guarded OAuth/Play Protect rollback recovery on ADB errors; hardened GitHub release checks to `%SystemRoot%\System32\curl.exe` over HTTPS-only; and added RAII GDI/COM/dialog guards for captures.
- **Win32 Hooks, MTA Audio & Port Isolation**: Synchronized global input hook start/stop and `GetAsyncKeyState` polling, switched Focus Audio COM worker to multithreaded `COINIT_MULTITHREADED` with `IMMDeviceEnumerator` caching and generation invalidation, isolated scrcpy Mirror (`27220..=27250`) and screen-off (`27197..=27216`) ports, and updated live Windows systray tooltips on language change.

### UI, UX & Frontend Architecture
- **Exact Calendar Dates & Improved Almanax**: Replaced relative `Dans X jours` / `+Nj` suffixes with exact localized calendar dates (`Aujourd'hui · 1 Déc.`, `Demain · 2 Déc.`, `3 Déc.`), aligned filtered clipboard copying on both panel and drawer, and kept background clarity cleanly selectable.
- **AZERTY Hotkeys, Persistent Timers & Render Isolation**: Fixed AZERTY number-row (`&`/`é`/...) and `Space` Win32 hotkey mapping, preserved `dtsync_auto_maximize = false` and disconnected battery-protection state, persisted Daily timers across tab switches in `localStorage`, added live `Mini-HUD` Wi-Fi latency badge + `isScreenOff` label toggle, and isolated 2s telemetry updates (`HeaderTelemetry`, `MiniHudBar`, `TeamComposer`) with selective CSS minification.

## [1.1.0] - 2026-11-27

### Fixed
- Fixed **`turn_screen_off`** IPC handling from **Confort Session**, plus per-device screen-off tracking, mirror `Alt+O` targeting, and reaper cleanup so one tablet never wakes or kills another tablet's screen-off state.
- Fixed Windows mouse cursor lag on app close by cleanly unhooking `WH_MOUSE_LL` / `WH_KEYBOARD_LL` (`stop_global_input_hook`) before teardown, removing redundant `EnumWindows` / working-set trims on exit, and parallelizing per-device exit cleanup (`stop_all_on_exit`).
- Fixed **`Couper Son`** (`toggle_mute`) desynchronization by deterministically setting/reading Android `STREAM_MUSIC` mute state (`set_media_muted` / `parse_music_audio_state`) and syncing real tablet mute state (`UserEvent::MuteState` -> `window.updateMuteState`) in the background poll loop.
- Added automatic per-device fallback to **H.264** (with a clear French warning log) whenever a tablet lacks hardware/software **H.265** or **AV1** encoding support (e.g., `SM-T220` returning `Could not create default video encoder for h265`), while keeping H.265/AV1 active on capable tablets.
- Fixed `Rendu Direct3D` scrcpy backend (`--render-driver=direct3d11` instead of `--render-driver=direct3d`, which previously selected D3D9 and disabled zero-copy `D3D11VA` hardware decoding) and scoped `Anti-coupure Wi-Fi (IDR 1s)` (`i-frame-interval=1`) strictly to Wi-Fi endpoints so USB links stay stutter-free.
- Made **`Limite Charge 80%`** (`set_battery_protection_80`) strictly idempotent and One UI 7/8/9 aware (`ro.build.version.oneui`, `battery_protection_default_value`, plus 1-shot `dumpsys battery` MaximumMode proof check) so Samsung tablets on Android 15/16/17 stay capped at 80% instead of reverting to Basic (`3`).
- Fixed Mirror 30-second sleep/lock timeout (`--stay-awake` in `build_mirror_args` and `svc power stayon true` in `turn_tablet_screen_on`) and added automatic `adb reconnect offline` recovery plus full ADB server restart fallback on **Redétecter USB**.
- Aligned package version to **`1.1.0`** across `Cargo.toml`, `frontend/package.json`, `CHANGELOG.md`, and portable packaging, sanitized test fixtures against real hardware serials/local paths, and placed **Focus Audio Intelligent** + **Protéger le jeu si scrcpy ferme** inside the **Système** tab.
- Fixed multi-tablet targeting (`device_serial` / `apply_all`), global sequential **`F1`-`F8`** slot assignment, cross-device `restart_game` display isolation, `delete_clone` cross-device safety, and per-device window placement memory (`dev_<serial>__user_<uid>`).
- Added dedicated background focus worker for global `WH_KEYBOARD_LL` / `WH_MOUSE_LL` hooks (`F1`-`F8` + `²`/`Shift+²`), bundled portable mini-JRE (`tools/jre/`) resolution in `cloner` (`find_java_executable`) + Java **17+** major version check, Second Space (`User 11/12`) exclusion, Xiaomi/OEM Bypass 80% guard, `dtsync1..3` package resolution, and mDNS retry on Wi-Fi pairing.
- Completed FR/EN/ES I18n parity, modal & drawer keyboard `Tab` focus traps, client IPv4/port Wi-Fi validation, offline Almanax retry in the right panel, and optimistic team-preset checkbox state.

- Fixed Mirror reconnect loop (`stop_mirror("")` tracking + bounded backoff) and eliminated screen flashes during crash recovery (`src/scrcpy/mirror.rs`).
- Separated Mirror ports (`27220:27250`) from screen-off keeper ports (`27197..=27216`), captured early `screen_off` `scrcpy` stderr diagnostics, awaited clean `stayon false` / `power_off_tablet_async` teardown on exit, added graceful `WM_CLOSE` handling before recording stop fallback, serialized `window/placement.rs` disk writes, and stopped orphaned `scrcpy.exe` processes in `package_dtsync.ps1`.
- Reduced 2s ADB/disk/socket overhead via single-pass `adb devices -l` parsing, sysfs battery fast-path + TTL-cached vitals/USB/Wi-Fi probes, memory-cached device names/OAuth package lists, exact-IP `saved_devices` matching, non-blocking `tokio::spawn` game launch, device-scoped `device_account_slots`, consumed `SavedDevice.auto_connect`, proactive `>= 41.5°C` thermal alerts, and cooler initial defaults (`1080p` / `Performance 60 FPS`).
- Fixed `AlmanaxDrawer` (`7j` / `30j` range selector, unrestricted profession filter tags, and dynamic clipboard copy toast), removed `VK_MENU` injection from focus switching (O(1) PID hook set), hardened OLED screen-off teardown & `scrcpy` Wi-Fi/port cleanup (`rearm_screen_off_serials`, `keep_game_on_close`, crash recovery for Play Protect / OAuth restore), decoupled sysfs battery percentage/status parsing from missing temperature reads, synchronized placement/team/alias disk writes under dedicated mutexes with `.corrupt` archiving, added EU DST (`CET`/`CEST`) Paris Almanax calculation + HTML entity decoding, isolated WebView2 `UserDataFolder`, moved `<HelpTip>` out of nested `<button>` trees, and stopped 1s recording timer ticks from re-rendering `HeaderTelemetry` via `RecordingPill`.

### Added
- **Global Quick Hotkeys, Systray & Auto Codec Profile**: `Ctrl+Shift+P` (PiP toggle) and `Ctrl+Shift+S` (Clipboard PNG screenshot) active across Mirror and multi-account windows; Windows **System Tray** icon (`Afficher DTSync`, `Mode Mini-HUD`, `Quitter DTSync`) localized in FR/EN/ES with optional **Réduire dans le Systray** and clean `HICON` disposal; opt-in **Profil auto USB / Wi-Fi** (H.264 over USB, H.265 + IDR 1s over Wi-Fi); interactive `?` beginner tooltips across codecs and advanced stream options; clickable **`Dalle OFF`** header pill; Windows PE `VERSIONINFO` metadata; and automatic Wi-Fi port update in `saved_devices.json` after mDNS rediscovery.
- **Mode Miroir Zen** (`#zen-mirror-cockpit`) & **Mini-Barre HUD** (`#mini-hud-bar`) with slot aliases, class color dots, `Grille`/`Focus`/`Confort` quick actions, and live active window switching (`window.updateActiveWindows`), plus **Nuit Ambre Doux** (`ambre-nuit`) low-blue-light theme.
- **Focus Audio Intelligent** (per-window COM `ISimpleAudioVolume` auto-ducking + opt-in `scrcpy` playback forwarding & Mirror `--audio-dup`), **AV1** codec, **IDR 1s** Wi-Fi recovery (`--video-codec-options=i-frame-interval=1`), Direct3D render driver, Mirror **crop / orientation lock / UHID gamepad**, `--no-vd-destroy-content`, Win11 colored active borders (`DwmSetWindowAttribute`), Always-on-Top **PiP**, and unplugged-monitor reachability fallback.
- **Almanax 30-Day** parallel forecast with profession/bonus tags & filtering, manual client-side **Timers** (`00:00 UTC` reset + custom countdowns), per-display `--display-id` video recording, and 1-click **Clipboard PNG Screenshot** (`screenshot_clipboard`).
- 1-click **15-Class Picker Popover** scoped per device/account (`${serial}:${uid}`) with badges across Accounts, Team Hub, Daily Tasks, and optional game window titles.
- Dynamic **`Team xN`** Almanax multiplier tied to the active Team preset, 1-click **Almanax Team** check, and `XP+` / `Craft+` / `Drop+` / `Éco+` highlight badges.
- Per-Team quick **scratchpad** note bar and **Auto-Tile on Launch** toggle, plus `cargo build --release` CI verification.

## [0.1.0] - 2026-11-26

### Added
- Native Windows host written in Rust (`tao` / `wry` WebView2) + React 19 / Tailwind CSS v4 frontend.
- Multi-device USB & wireless Wi-Fi ADB orchestration (`QR Code`, `1-click USB -> Wi-Fi`, `6-digit pairing`, `LAN scanner`, saved devices with `auto_connect`).
- Multi-account management up to 4 accounts per Android device (Main User 0, attached Work/Island/Shelter/Dual App profiles, plus 1-click local isolated slots).
- Automatic OAuth account-isolation router so browser login returns cleanly to the intended clone on Android.
- Real-time hardware telemetry (`BAT`, `TMP`, `CPU`, `GPU`, `RAM`, live `FPS`, `NET`, `LAT`) with One UI 6.1+ (`sdk >= 34`) battery protection mapping.
- **Almanax Companion** (`Today` + 7-day forecast, dynamic team multiplier, 7-day shopping list copy, offline cache fallback, daily checklist sync) and **Daily Team Planner**.
- Integrated **PNG Screenshot** (with clickable `Ouvrir` / `Dossier` toast) and **`.mkv` Video Recording**.
- **Confort Session** 1-click button (`Screen Off` + `80% Battery Limit` + `Background FPS Eco`), `?` keyboard shortcuts overview modal, `↑`/`↓` keyboard initiative ordering + optional class color dots, and non-blocking GitHub Releases update notification.
- Full FR/EN/ES localization, 11 selectable color themes, Vitest + React Testing Library suite, and GitHub Actions Windows CI workflow.
