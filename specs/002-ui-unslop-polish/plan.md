# Implementation Plan: UI/UX Unslop & Visual Polish

**Branch**: `002-ui-unslop-polish` | **Date**: 2026-12-01 | **Spec**: [spec.md](./spec.md)

## Summary

Execute an ordered Unslop pass across `frontend/src/i18n/translations.ts`, `Icons.tsx`, `HeaderTelemetry.tsx`, `DevicesSidebar.tsx`, `TeamComposer.tsx`, `SettingsPanel.tsx`, `QualityTab.tsx`, `FormatTab.tsx`, `SystemTab.tsx`, `AlmanaxDrawer.tsx`, `DailyTasksTab.tsx`, and `FooterJournal.tsx` while keeping `verify-contract.mjs`, `i18n.test.ts`, and `tests/unit_tests.rs` 100% green.

## Technical Context

- **Stack**: React 19 + TypeScript + Tailwind CSS v4 + Vite singlefile (`src/ui/index.html`) + Vitest
- **Constraints**: Preserve `#dtsync-contract-template` IDs/substrings; maintain 100% FR/EN/ES key symmetry in `translations.ts`.

## Implementation Phases

1. **Icons & Clean Localization**: Add `IconChevronUp` to `Icons.tsx`, strip all decorative emoji prefixes from `translations.ts` (`fr`/`en`/`es`), localize `btn_donate` (`'Soutenir'`), and preserve `#dtsync-contract-template` legacy token in `frontend/index.html`.
2. **TSX Component Unslop**: Remove all runtime `.replace(/^...\s*/, '')` hacks; replace raw `↑`/`↓` glyphs in `DevicesSidebar.tsx` with `IconChevronUp` / `IconChevronDown` at `w-6 h-6`; apply `tabular-nums` to telemetry/timer counters and clean header/card borders.
3. **Verification**: Extend Vitest (`i18n.test.ts` + `app.render.test.tsx`) & Rust unit tests, then run `npm test`, `npm run build`, `cargo clippy`, and `cargo test`.
