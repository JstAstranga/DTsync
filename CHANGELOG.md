# Changelog

All notable changes to **DTSync** are documented in this file.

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
