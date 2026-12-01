# Implementation Plan: Practical Quality-of-Life & Multi-Account Workflow Features

**Branch**: `003-practical-qol-features` | **Date**: 2026-12-01 | **Spec**: [spec.md](./spec.md)

## Summary

Implement pragmatic, strictly Fair-Play Quality-of-Life enhancements across Rust (`team.rs`, `hooks.rs`, `tiling.rs`, `process.rs`, `ipc/`, `main.rs`, `settings.rs`) and React (`dtsync.ts`, `translations.ts`, `useDtsyncIpc.ts`, `TeamAndDeviceModals.tsx`, `SystemTab.tsx`, `FormatTab.tsx`, `WifiConnectModal.tsx`, `InfoModals.tsx`, `AlmanaxTab.tsx`, `AlmanaxDrawer.tsx`, `DevicesSidebar.tsx`, `almanax.ts`).

## Phased Rollout

1. **Backend QoL Core**: Extend `TeamPreset`, `launch_team`, crash watchdog event, `QuickAction` (`Ctrl+Shift+G/M/H`), `hover_focus` + `swap_xbuttons` hooks, `multi_monitor_tiling` tiling math, `take_team_screenshots`, and `open_capture_dir` toast trigger.
2. **Frontend QoL Wiring & FR/EN/ES Copy**: Update TypeScript interfaces, `translations.ts`, `useDtsyncIpc.ts`, modals, and tabs; add aggregated HDV summary & team multiplier sync to Almanax.
3. **Verification**: Add Rust & Vitest unit tests covering all new features and run `npm test`, `npm run build`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked`.
