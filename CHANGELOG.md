# Changelog

All notable changes to **DTSync** are documented in this file.

## [0.1.1] - 2026-11-26

### Fixed
- Fixed **`turn_screen_off`** IPC handling from **Confort Session**, plus per-device screen-off tracking, mirror `Alt+O` targeting, and reaper cleanup so one tablet never wakes or kills another tablet's screen-off state.
- Fixed Windows mouse cursor lag on app close by cleanly unhooking `WH_MOUSE_LL` / `WH_KEYBOARD_LL` (`stop_global_input_hook`) before teardown, removing redundant `EnumWindows` / working-set trims on exit, and parallelizing per-device exit cleanup (`stop_all_on_exit`).
- Fixed **`Couper Son`** (`toggle_mute`) desynchronization by deterministically setting/reading Android `STREAM_MUSIC` mute state (`set_media_muted` / `parse_music_audio_state`) and syncing real tablet mute state (`UserEvent::MuteState` -> `window.updateMuteState`) in the background poll loop.
- Fixed multi-tablet targeting (`device_serial` / `apply_all`), global sequential **`F1`-`F8`** slot assignment, cross-device `restart_game` display isolation, `delete_clone` cross-device safety, and per-device window placement memory (`dev_<serial>__user_<uid>`).
- Added dedicated background focus worker for global `WH_KEYBOARD_LL` / `WH_MOUSE_LL` hooks (`F1`-`F8` + `²`/`Shift+²`), bundled portable mini-JRE (`tools/jre/`) resolution in `cloner` (`find_java_executable`) + Java **17+** major version check, Second Space (`User 11/12`) exclusion, Xiaomi/OEM Bypass 80% guard, `dtsync1..3` package resolution, and mDNS retry on Wi-Fi pairing.
- Completed FR/EN/ES I18n parity, modal & drawer keyboard `Tab` focus traps, client IPv4/port Wi-Fi validation, offline Almanax retry in the right panel, and optimistic team-preset checkbox state.

### Added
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
