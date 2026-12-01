# Tasks: UI/UX Unslop & Visual Polish

**Input**: Design documents from `/specs/002-ui-unslop-polish/`
**Prerequisites**: plan.md, spec.md

## Phase 1: Vector Icons & Emoji-Free Localization

- [X] T001 Add `IconChevronUp` to `frontend/src/components/Icons.tsx`
- [X] T002 Remove decorative emoji prefixes across FR/EN/ES keys in `frontend/src/i18n/translations.ts`, localize FR `btn_donate` to `'Soutenir'`, and keep legacy `#dtsync-contract-template` compatibility in `frontend/index.html`

## Phase 2: Component Polish, Hit Targets & Quiet Chrome

- [X] T003 Remove `.replace(/^...\s*/, '')` runtime hacks from `AlmanaxDrawer.tsx`, `DevicesSidebar.tsx`, `FooterJournal.tsx`, `TeamComposer.tsx`, and `SystemTab.tsx`
- [X] T004 Upgrade `DevicesSidebar.tsx` reorder controls (`↑`/`↓`) to `IconChevronUp` / `IconChevronDown` with `w-6 h-6` (`24x24px`) hit targets and localize `HeaderTelemetry.tsx` `'Soutenir'` fallback
- [X] T005 Enforce `tabular-nums` alignment and quiet chrome spacing on telemetry/cards across `HeaderTelemetry.tsx`, `DevicesSidebar.tsx`, `TeamComposer.tsx`, and `DailyTasksTab.tsx`

## Phase 3: Verification

- [X] T006 Add Spec 002 assertions in `frontend/src/__tests__/app.render.test.tsx` & `frontend/src/__tests__/i18n.test.ts` (`btn_donate`, zero emoji prefixes in select options/actions, SVG reorder buttons), then run `npm test`, `npm run build`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked`
