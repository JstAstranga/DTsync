# Feature Specification: UI/UX Unslop & Visual Polish

**Feature Branch**: `002-ui-unslop-polish`  
**Created**: 2026-12-01  
**Status**: In Progress  
**Input**: Multidisciplinary UI/UX & Unslop audit on DTSync v1.2.0 (`specs/002-ui-unslop-polish`)

## User Scenarios & Testing

### User Story 1 - Clean Vector Chrome & Emoji-Free Controls (Priority: P1)

Every button, dropdown `<select>`, section header, tab label, status badge, and filter pill uses crisp monochrome/tinted SVG icons from `Icons.tsx` instead of Unicode emojis (`⚡`, `🚀`, `🔄`, `🎮`, `📋`, `⚠️`, `🌙`, `📊`, `▶`, `↑`/`↓`), eliminating fragile `.replace(/^...\s*/, '')` runtime band-aids in TSX components.

**Why this priority**: Native Unicode emojis render inconsistently across Windows WebView2 fonts and break visual hierarchy; cleaning `translations.ts` directly eliminates string-stripping hacks and aligns every language (FR/EN/ES).

**Independent Test**: `i18n.test.ts`, `app.render.test.tsx`, `verify-contract.mjs`, and new Spec 002 Vitest + Rust assertions verify clean translations without emoji prefixes in `<select>` options, sidebar buttons, tabs, or journal filters.

**Acceptance Scenarios**:

1. **Given** any UI translation in `fr`, `en`, or `es`, **When** dropdown `<option>` items, tabs, preset cards, status pills, or toolbar buttons render, **Then** no decorative Unicode emoji prefixes appear in `translations.ts` values (and FR/EN/ES share 100% key parity).
2. **Given** `HeaderTelemetry.tsx` renders in French (`fr`), **When** the support button `#btn-header-donate` is displayed, **Then** it renders localized `"Soutenir"` instead of hardcoded `"Donate"` (while keeping `"Donate"` in EN and `"Donar"` in ES).

---

### User Story 2 - Ergonomic Hit Targets, Hierarchy & Tactile Craft (Priority: P1)

All interactive icon buttons (reorder arrows `↑`/`↓`, device mirror/edit/collapse actions, toast close button) meet accessible hit-target dimensions (`>= 24x24px` compact, `>= 28-32px` standard) with SVG icons (`IconChevronUp` / `IconChevronDown` or `IconArrowUp` / `IconArrowDown` where appropriate), numeric telemetry/counters use `tabular-nums`, and small uppercase/over-tracked section labels use cleaner typography and strict 4px spacing tokens.

**Why this priority**: Tiny `20x20px` raw glyph buttons violate Fitts's Law and create misclicks while multi-tabbing in combat.

**Independent Test**: Vitest & DOM class assertions confirm upgraded icon hit targets (`min-w-[24px] min-h-[24px]` / `w-6 h-6`), sentence/clean header typography, and clean icons.

---

### User Story 3 - Quiet Chrome & Single Primary Action Hierarchy (Priority: P2)

Secondary toolbars (`ThemeModal`, `DevicesSidebar`, `TeamComposer`, `SettingsPanel`) adopt quiet monochrome chrome (`1px` subtle borders, muted surface contrast) so the single primary action CTA (`#btn-launch-all`) stands out without competing glow/neon noise or duplicate redundant buttons.

**Independent Test**: CSS tokens and React components pass `npm test`, `npm run build` (`verify-contract.mjs`), `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked`.

## Requirements

- **FR-001**: Remove decorative Unicode emojis from UI copy in `frontend/src/i18n/translations.ts` (`fr`, `en`, `es`) and remove runtime `.replace(/^...\s*/, '')` band-aids in `AlmanaxDrawer.tsx`, `DevicesSidebar.tsx`, `FooterJournal.tsx`, `TeamComposer.tsx`, `SystemTab.tsx` (also clean remaining `.replace` if any in `QualityTab.tsx` / `FormatTab.tsx`).
- **FR-002**: Localize `btn_donate` in French to `'Soutenir'` (keeping EN `'Donate'`, ES `'Donar'`).
- **FR-003**: Replace raw `↑`/`↓` text arrows in `DevicesSidebar.tsx` account initiative controls with clean SVG icons and upgrade hit targets from `w-5 h-5` (`20px`) to `w-6 h-6` (`24px`) (and toast/close/edit buttons to comfortable hit areas).
- **FR-004**: Add `tabular-nums` alignment on telemetry vitals (`HeaderTelemetry.tsx` / `DevicesSidebar.tsx`), timers (`DailyTasksTab.tsx`), and slot/member counters (`TeamComposer.tsx`).
- **FR-005**: Apply quiet chrome spacing & typography refinements across `QualityTab.tsx`, `FormatTab.tsx`, `SystemTab.tsx`, `AlmanaxTab.tsx`, `DailyTasksTab.tsx`, and `frontend/src/index.css` while preserving 100% of `verify-contract.mjs` DOM IDs and `tests/unit_tests.rs` assertions.
- **FR-006**: Preserve `i18n` FR/EN/ES key symmetry and add automated tests verifying emoji-free UI strings and localized support button.

## Success Criteria

- **SC-001**: `npm test` (`i18n.test.ts` + `app.render.test.tsx`) passes 100% with new Spec 002 assertions.
- **SC-002**: `npm run build` (`tsc --noEmit`, `vite build`, `verify-contract.mjs`) passes with zero errors.
- **SC-003**: `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked` pass 100%.
