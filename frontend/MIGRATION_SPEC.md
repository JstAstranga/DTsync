# DTSync React Migration Specification (`frontend/MIGRATION_SPEC.md`)

Authoritative contract audited from `C:\Users\A stranger\Desktop\krosmosync-rust`:
- Legacy UI: `src/ui/index.html`
- Backend & IPC: `src/main.rs`, `src/ipc/mod.rs`, `src/adb/*.rs`, `src/window/*.rs`, `src/almanax/mod.rs`, `src/scrcpy/*.rs`
- HTML Regression Suite: `tests/unit_tests.rs` (49 tests against `krosmosync_rust::ui::HTML_CONTENT`)
- Visual Reference: `prototype_unslop_interactive.html` and `.user_uploaded/media_1795548745879_4113ce5e.png`

Rule reminder for `@react-architect` and `@verifier`: **Do NOT modify `tests/unit_tests.rs`, `Cargo.toml`, or Rust backend files.** The compiled single-file bundle output copied to `src/ui/index.html` must pass 100% of existing `cargo test` assertions untouched while delivering full React functionality and the Unslop visual redesign.

---

## 1. Build, Single-File Bundling & `tests/unit_tests.rs` Compatibility

`src/ui/mod.rs` compiles the UI directly via `pub const HTML_CONTENT: &str = include_str!("index.html");`.
`package_dtsync.ps1` and Cargo depend on `src/ui/index.html` being a self-contained HTML document for Wry/WebView2.

### CRITICAL GOTCHA: Vite + `vite-plugin-singlefile` vs `tests/unit_tests.rs`

`tests/unit_tests.rs` performs **compile-time literal substring checks** (`HTML_CONTENT.contains(...)` and `!HTML_CONTENT.contains(...)`) on raw `src/ui/index.html`. Standard Vite production settings will break these tests in three ways:
1. **CSS minification strips whitespace and rewrites rules**: Tests assert literal CSS rules with spaces (e.g. `.right-tabs-bar {`, `display: flex;`, `max-width: 960px;`, `flex-wrap: wrap;`, `@keyframes mirror-glow`). Default `esbuild`/LightningCSS minification turns `.right-tabs-bar {` into `.right-tabs-bar{`, failing `cargo test`.
2. **JSX compilation eliminates raw HTML attribute/text pairs**: Tests assert literal HTML fragments such as `vital-battery">-- %`, `style="display: none;`, `id="btn-launch-all"`, `data-user-id="0"`. In React, JSX compiles into `jsx("span", { id: "vital-battery", children: "-- %" })`, so those raw HTML substrings disappear from the compiled bundle.
3. **JS minification/mangling/transpiling destroys literal JS function & expression checks**: Tests assert exact source strings inside `<script>`, such as `function loadAlmanaxData(`, `window.updateLayoutPersistence = function(`, `handleLaunchAccount(${effectiveUid}, '${safeDisplayNameJs}'`, `if (document.querySelector('.device-group-bento'))`, and `.replace(/\\/g, '\\\\').replace(/'/g, "\\'")`.

### Recommended Vite Strategy (No Test Modification Required)

1. **`vite.config.ts` configuration**:
   - Use `vite-plugin-singlefile` (`viteSingleFile()`), `assetsInlineLimit: 100_000_000`.
   - Set `build.minify: false` and `build.cssMinify: false` so bundled CSS preserves rule formatting (`selector {`, `prop: value;`) and bundled/injected JS keeps function names, property names, and template/expression patterns unmangled.
   - Keep `src/styles/contract.css` (unminified, containing all required theme variables, responsive media queries, keyframes, and legacy class selectors checked by `tests/unit_tests.rs`).
2. **Initial DOM Skeleton in `frontend/index.html` (`<div id="root">`) + Live React Parity**:
   - Place a lightweight, semantic initial HTML shell inside `<div id="root">` in `frontend/index.html` containing every static placeholder fragment required by `tests/unit_tests.rs` (`vital-battery">-- %`, `id="mouse-hint-box" style="display: none; ..."`, `#theme-btn-obsidian`, `#theme-btn-amakna`, `#btn-launch-all`, `#btn-launch-0`/`10`/`13`, etc.).
   - When WebView2 boots, `ReactDOM.createRoot(document.getElementById('root')!).render(<App />)` cleanly replaces `<div id="root">` contents with the live React tree using the **exact same DOM IDs, `data-*` attributes, and class names**, preventing duplicate IDs at runtime while guaranteeing compile-time `HTML_CONTENT.contains(...)` checks succeed.
   - Note: React's rendered components must also keep those exact runtime IDs (`#btn-mirror-maint`, `#log-drawer`, `#wifi-connect-modal`, `#device-group-bento`, etc.) because Rust's `DTSYNC_CAPTURE_TAB` scripts and contract JS helpers query the live DOM.
3. **Unmangled Global Bridge Contract Layer (`src/bridge/contract.ts` + inline/unmangled classic script)**:
   - Expose all Rust-invoked `window.*` functions and legacy global signatures verbatim (see Section 4.1 & Section 5.4) and wire them directly into the React state store (e.g. Zustand or custom event bus).
   - Where `tests/unit_tests.rs` checks exact implementation patterns inside `<script>` (template strings for `handleLaunchAccount` / `sendAction('restart_account', ...)`, `.device-group-bento` removal & drag-drop guard `if (draggedCard.parentNode !== card.parentNode) return;`, `lastColon = rest.lastIndexOf(':')`, `safeDisplayNameJs`, etc.), implement the actual runtime helper cleanly in unminified JS or ensure the verbatim unmangled contract implementation runs cleanly with React state synchronization (so both static source assertions and runtime behavior are genuine, not dead code).
4. **Automated Post-Build Contract Guard (`frontend/scripts/verify-contract.mjs`)**:
   - After `vite build` writes `dist/index.html` (and before/after copying to `src/ui/index.html`), run a script that verifies:
     - All **forbidden substrings** in Section 5.1 return `0` matches (especially `"Tab S10"` from prototype mock data, `"AMOLED"`, `"virtualapp"`, and all legacy third-party cloner branding). Note: Vite comments or third-party library banners could accidentally contain banned tokens if unguarded, so verify the final singlefile output.
     - All **required substrings** in Sections 5.2, 5.3, and 5.4 are present.
   - Copy output to `C:\Users\A stranger\Desktop\krosmosync-rust\src\ui\index.html` in UTF-8 (no BOM).

---

## 2. Target Visual Design (`prototype_unslop_interactive.html` & `media_1795548745879_4113ce5e.png`)

### 2.1 Theme System (11 Total Themes)

DT Hub / DTSync supports 3 Unslop surface variants plus 8 legacy themes:
- **Unslop Variants** (header variant selector / pills; V1 is default):
  1. `obsidian` (**V1, default** in `src/window/settings.rs` as `krosmosync_theme = "obsidian"`):
     - Deep navy-black surfaces & crisp neutral borders: `#07090E` (window/root background), `#0D111A` (panel/card surface), `#131824` (elevated surface/row), `#1C2333` (neutral hairline border), `#00E5C0` (teal/mint accent).
     - Toggle switch thumb when ON: `#07090E`.
  2. `slate` (**V2**):
     - Toggle switch thumb when ON: `#0D0E11`. Inspect `prototype_unslop_interactive.html` `[data-theme="slate"]` for exact CSS surface/text/accent tokens.
  3. `tactical` (**V3**):
     - Toggle switch thumb when ON: `#000000`. Inspect `prototype_unslop_interactive.html` `[data-theme="tactical"]` for exact CSS surface/text/accent tokens.
- **8 Legacy Themes** (available in `#header-theme-select` and `<button id="theme-btn-...">` triggers):
  - `tokyo-night`, `nord-frost`, `catppuccin`, `dracula`
  - `amakna` (`data-theme="amakna"`, `#theme-btn-amakna`)
  - `bonta` (`data-theme="bonta"`, `#theme-btn-bonta`)
  - `brakmar` (`data-theme="brakmar"`, `#theme-btn-brakmar`)
  - `pandala` (`data-theme="pandala"`, `#theme-btn-pandala`)
  - Inspect `src/ui/index.html` `[data-theme="..."]` blocks for exact palette variables for all 8 legacy themes and `[data-theme="obsidian"]` fallbacks.

### 2.2 Visual Rules & Prototype Refinements

- **Pill Toggle Switches**: 44x24px pill track (`border-radius: 999px`). When ON (`active`), track uses the theme accent and the circular thumb is dark (`#07090E` in V1, `#0D0E11` in V2, `#000000` in V3). Must preserve `.btn-toggle-pill.active` / `.btn-toggle-pill.inactive` (and `.btn-action.active` / `.btn-action.inactive` compatibility).
- **Neutral Structural Borders**: Use `#1C2333` (in V1) for card, drawer, and strip borders without neon cyan/blue border bleed on resting panels.
- **Underline Tabs**: Right panel uses clean underline active indicators inside `.right-tabs-bar` (single row, `display: flex`, `flex: 1 1 0`, `white-space: nowrap`, `text-overflow: ellipsis` so labels never clip or wrap onto two lines).
- **Prototype Mock Text Prohibition**: NEVER include `"Tab S10"` (from `prototype_unslop_interactive.html`'s `"Tablette Samsung Tab S10 Ultra"` mock copy) anywhere in `src/ui/index.html` or React code; `test_ultra_120_fps_preset_label_no_tab_s10` explicitly forbids `"Tab S10"`.
- **Prototype Tab Count Reconciliation**: `prototype_unslop_interactive.html` visually highlights 4 controls (`Système`, `Qualité`, `Format`, `📜 Almanax ➔`), whereas `src/ui/index.html` and `tests/unit_tests.rs` require **all 5 tabs** (`⚡ Qualité`, `💻 Format`, `⚙️ Système`, `📜 Almanax`, `📋 Tâches`). Keep all 5 tabs in `.right-tabs-bar` cleanly sized without clipping, and support the sliding Almanax drawer trigger (`📜 Almanax ➔` / `Glisser ➔`).
- **Compact Team Checklist**: Center Team Hub renders clean rows without cluttered role nicknames, preserving device groupings (`.team-device-sections-container`, `.team-device-section`, `.team-device-section-header`, `.team-device-accounts-grid`).
- **Collapsed 1-Line Bottom Log Bar**: Footer journal starts collapsed as a clean 1-line summary bar (`initJournalState`), expandable upward via `#footer-resizer` / `.footer-resizer-handle` (`initJournalResizer`).
- **Responsive Layout**: Must preserve `max-width: 960px;` and `flex-wrap: wrap;` media rules, `max-width: clamp(180px, 22vw, 320px);` on header/title truncation, and `minmax(320px, 350px)` grid sizing where tested.

---

## 3. Complete Feature Parity Inventory (`src/ui/index.html`)

### 3.1 Top Header, Vitals Strip & Mouse Box
- **Branding & Controls**: App identity, active device badge / Wi-Fi button (`#btn-wifi-connect`), Theme selector (`#header-theme-select` + V1/V2/V3 switch + accessible/hidden `#theme-btn-obsidian`, `#theme-btn-amakna`, `#theme-btn-bonta`, `#theme-btn-brakmar`, `#theme-btn-pandala`), Language switcher (`#btn-lang-fr`, `#btn-lang-en`, `#btn-lang-es`), Fair-Play button (`#btn-open-fairplay`), USB Guide button (`#btn-open-usb-guide`).
- **Vitals Strip** (`.device-vitals-strip`, `.vitals-strip-title`, `.vital-item`):
  - `#vital-battery` (initial `-- %`)
  - `#vital-temp` (initial `-- °C`) + `#vital-temp-badge`: thermal color coding using `#00f5d4`/`#00F5D4` (cool/ideal), `#10b981`/`#10B981` (normal), `#f59e0b`/`#F59E0B` (warm >= `41.0` °C / critical). Verify exact thresholds in `src/ui/index.html`.
  - `#vital-ram` (initial `-- Go`)
  - `#vital-fps` (initial `-- FPS`)
  - `#vital-bandwidth` (initial `-- Mbps`)
  - `#vital-latency` (initial `-- ms`)
  - `#vital-cpu` (tooltip/title contains `Utilisation Processeur Tablette (CPU)`)
  - `#vital-gpu` (tooltip/title contains `Utilisation Puce Graphique Tablette (GPU)`)
- **Hardware Mouse Detection Banner**: `#mouse-hint-box` (initial `style="display: none;..."`). Hidden via `box.style.display = 'none';` whenever `!mouse || !mouse.is_connected`. Displays mouse name, vendor, side button info when connected.

### 3.2 Left Column: Multi-Device Bento, Saved Devices & Accounts
- **Top Multi-Device Toolbar** (`#multi-device-toolbar`):
  - Global Auto-Connect toggle (`#btn-auto-all-toggle`, `toggleAutoConnectAll`)
  - Refresh devices/accounts (`#btn-refresh-devices`, `refreshDevicesAndAccounts` -> sends `refresh_devices` / `refresh_accounts`)
  - Disconnect all (`#btn-disconnect-all`, `disconnectAllDevices()` -> `disconnect_all`)
  - USB troubleshooting guide trigger (`#btn-open-usb-guide`)
  - Detected account counter (`#panel-detected-count`) & Multi-account guide trigger (`#btn-open-account-guide`)
- **0-Device State**:
  - `.zero-device-wizard` guiding USB debugging & Wi-Fi pairing.
  - Displays `"Aucun appareil Android avec ADB ouvert détecté"` when no active ADB device exists (`.device-group-bento` absent).
  - `#saved-devices-secondary-card` renders `SavedDevice[]` (`updateSavedDevices`, `renderSavedDevicesLeftColumn`) with 1-click connect (`window.connectSavedDevice`), auto-connect toggle, and delete (`window.deleteSavedDevice`).
- **Connected Device Bento Cards** (`.device-group-bento`):
  - Exit animation: `targetBento.classList.add('removing')` (`transform: translateY(-12px)`), followed by `targetBento.parentNode.removeChild(targetBento)` (and `listContainer.innerHTML = '';` when empty).
  - Header top row (`.device-group-top-row`) & actions row (`.device-group-actions-row`):
    - Inline editable device name (`.device-name-title` + `.device-edit-pencil`, `.device-name-title:focus ~ .device-edit-pencil`). Tracks `data-original-name` and `window._isEditingDeviceName` (prevents 2s poll from overwriting DOM mid-edit; `Escape` restores original; `Enter`/blur dispatches `rename_device` only if modified).
    - Status badge (`.device-status-badge`, `.device-status-connected`, `🟢 Connecté`).
    - Connection badge: `⚡ USB 3.0`, `🔌 USB 2.0`, or Wi-Fi indicator checking `(dev.connection_type || '').toLowerCase().includes('wi-fi')` safely.
    - Compact vitals badge (`.device-vital-badge` for battery, temp, latency).
    - Device quick actions: Per-device mirror toggle (`.btn-device-mirror-action`, `.btn-device-mirror-quick`, `toggleDeviceMirror(serial)` synced with `dev.is_mirror_active`), Auto-connect pill (`#btn-auto-device-pill`, `toggleDeviceAutoConnect`), Collapse (`#btn-device-collapse`, `toggleDeviceCollapse`), Disconnect/Pause (`#btn-device-disconnect`, `disconnectDevice(serial)` -> `disconnect_device`), Device-level install (`triggerDeviceInstall(...)`).
- **Account Cards Inside Each Device**:
  - `.account-card` (adds `.running` when active; profile classes `.tile-principal`, `.tile-island`, `.tile-clone`; running badges `#badge-user-0.running`, `#badge-user-10.running`, `#badge-user-13.running`).
  - Drag-and-drop reordering restricted strictly within the same parent container: `if (draggedCard.parentNode !== card.parentNode) return;`, dispatching `set_account_order`.
  - Inline alias editing: `#acc-title-0`, `#acc-title-10`, `#acc-title-13`, `.acc-title-wrapper`, `.acc-edit-icon` (`✏️`), `.acc-title:focus ~ .acc-edit-icon`, `focusAccountTitle`, `saveCustomAccountName`, `loadCustomAccountNames`, `handleAccountNameKey` -> dispatches `save_account_alias`.
  - Escaping rule: `safeDisplayNameJs` escapes `\` and `'` via `.replace(/\\/g, '\\\\').replace(/'/g, "\\'")` before building string-interpolated action calls or equivalent handlers.
  - Per-account actions depending on `DetectedAccountStatus.action_type` / `state`:
    - `Ready` / `launch`: Primary launch (`#btn-launch-0`, `#btn-launch-10`, `#btn-launch-13`, `data-user-id`, `data-action="launch_account"`, `.btn-card-launch`, `.launch-account`, `handleLaunchAccount`), Restart (`.btn-restart` -> `restart_account`), Stop (`stop_account`), Focus (`focus_account`).
    - `MissingClone` / `clone`: 1-click auto-clone (`⚡ Cloner en 1 clic` / `⚡ Activer en 1 clic` -> `create_clone`) + `📖 Guide manuel` (`openAccountGuideModal`). Clone progress bar updates dynamically from `appendLog` messages (see Section 4.2) and requests `refresh_accounts` 900ms after completion. Plus delete clone trigger (`DeleteCloneModal` -> `delete_clone`).
    - `NeedInstall` / `install`: Auto-install APK (`.auto-install-gold`, `triggerAutoInstallDofus` -> `install_account`).
    - `NotInstalled` / `playstore`: Open Play Store (`open_playstore`) + `📖 Guide manuel`.
    - `SamsungNoClone`: Explanation/guide badge + Play Store / Secure Folder instructions via Account Guide modal.

### 3.3 Center Column: Team Hub
- **Team Selector Bar**: `#team-pills-container` listing presets (`team_pvm`, `team_pvp`, `team_drop`, plus user-created teams), `#btn-edit-active-team` (opens `#team-modal` in edit mode), `#btn-create-new-team` (opens `#team-modal` in create mode), delete trigger (`openDeleteTeamModal`).
- **Active Team Header & Member List**:
  - `#team-active-display-name`, `#team-active-count-badge`
  - Source / device filter (All devices vs specific device serial)
  - `#team-members-container` using `.team-device-sections-container`, `.team-device-section`, `.team-device-section-header`, `.team-device-accounts-grid`
  - Clean member checklist rows (compact design matching `prototype_unslop_interactive.html`, without role nickname clutter) showing account status & slot order.
- **Team Action Buttons**:
  - `#btn-launch-team-label` (`handleLaunchActiveTeam` -> `launch_team`)
  - `#btn-restart-team` (`restart_team`)
  - `#btn-stop-all` (`handleStopActiveTeam` -> `stop_team` / `stop_all`)
  - Hero Launch All CTA: `#btn-launch-all` (`data-action="launch_all"`, `.hero-cta`, `.launch-all`, `▶ Lancer Tous les Comptes`, `handleLaunchAll` -> `launch_all`).

### 3.4 Right Column: Preset Bar + 5 Tabs + Quick Almanax Card
- **Top Config Toolbar (Above/Inside Right Column)**:
  - `#select-target-device` (select active device vs target)
  - `#chk-apply-all-devices` (`apply_config_all_devices` when applying preset/codec/mode/zoom globally)
  - Custom Presets: `#select-custom-preset` (`applySelectedPreset()`), save button (`promptSaveCurrentPreset()` -> opens `#save-preset-modal` -> `save_custom_preset`), delete button (`#btn-delete-preset` -> `delete_custom_preset`).
- **Tab Bar (`.right-tabs-bar`)**: all 5 tabs mandatory:
  1. `⚡ Qualité` (Quality presets & Codec):
     - **Presets**:
       - `ultra`: `120 FPS`, `Écrans 120Hz / 144Hz` (Note: `"Ultra Performance"` and `"Tab S10"` are FORBIDDEN)
       - `perf`: `Performance`, `60 FPS • 6 Mbps • H.264 • Zéro Latence (0ms)` (Note: `"60 FPS • 8 Mbps"` is FORBIDDEN)
       - `balanced`: `45 FPS • 4 Mbps • H.264 • Zéro Latence (0ms)`
       - `eco`: `Mode Éco`, `30 FPS • 3 Mbps • H.264 • Zéro Latence (0ms)` (Note: `"Éco Matériel"` is FORBIDDEN)
     - **Startup Preset Synchronization Note**: `src/window/settings.rs` defaults `app_settings.json` keys `dtsync_display_mode="tablet2k"` and `dtsync_quality_preset="ultra"`, whereas `ScrcpyManager::new` defaults structs to `Performance`/`Tablet1080p` if unset, and legacy `index.html` initializes JS vars to `'perf'`/`'tablet1080p'` before `window.__INITIAL_APP_SETTINGS__` / `initAppSettings` runs. React must read `window.__INITIAL_APP_SETTINGS__` immediately on mount and also handle subsequent `window.initAppSettings(settings)` updates from Rust without drifting out of sync.
     - **Video Codec**: `#codec-h264` (`H.264 (AVC)`, `Latence Zéro (Recommandé)`) and `#codec-h265` (`H.265 (HEVC)`, `Haute Compression`) -> `setVideoCodec('h264'|'h265')`.
  2. `💻 Format` (Display mode, Camera Zoom, Orientation):
     - Resolution/DPI cards: `.mode-tablet2k`, `.mode-tablet1080p` (`tablet1080p`), `.mode-phone900p`, `.mode-phone720p` (`set_display_mode`).
       - **CRITICAL**: Do NOT include `mode-tablet4_3` in the UI/HTML (explicitly forbidden by `tests/unit_tests.rs`).
     - Camera Zoom slider (`set_camera_zoom`). **CRITICAL**: Do NOT include literal text `"Distance Caméra"` (explicitly forbidden by `tests/unit_tests.rs`; verify replacement wording in `src/ui/index.html`).
     - Screen Orientation controls: `#btn-toggle-auto-rotation` (`toggle_auto_rotation`, `updateAutoRotationState`), `#btn-rotate-landscape`, `#btn-rotate-portrait` (`rotate_screen`).
  3. `⚙️ Système` (Mirroring, Window Management, Hardware, Shortcuts, Fair-Play):
     - **Mirroring**: `#btn-mirror` & `#btn-mirror-maint` (`.btn-mirror`, `.btn-mirror.active`, `toggleMirror()`, `window.updateMirrorState`). Note: when mirror is active, `btnMaint.style.borderColor = "#EF4444"` check must pass in `tests/unit_tests.rs`!
     - **Windowing**:
       - `#btn-toggle-persistence` + `#persistence-toggle-badge` + `#persistence-header-status` (`toggleLayoutPersistence()`, `updateLayoutPersistenceUI(`, `window.updateLayoutPersistence`)
       - `#btn-toggle-auto-maximize` + `#auto-max-badge` (`toggleAutoMaximize()`, `updateAutoMaximizeUI(`, `window.updateAutoMaximize`)
       - `#btn-auto-tile-grid` (`sendAction('tile_windows')`)
       - `#btn-reset-placements` (`resetPlacements()` -> `reset_window_placements`)
       - Note forbidden legacy IDs: do NOT recreate `btn-persistence-maint`, `btn-auto-max-maint`, `btn-reset-maint`.
     - **Input & Performance**:
       - `#btn-toggle-physical-keyboard` + `#physical-keyboard-badge` (`togglePhysicalKeyboard()` -> `toggle_physical_keyboard`)
       - `#btn-toggle-fps-throttling` (`set_background_throttling`)
     - **Hardware / Android Controls**:
       - `#btn-screen-toggle` (`toggleTabletScreen()`, `window.updateTabletScreenState` -> `toggle_tablet_screen`)
       - `#btn-power-button` (`triggerPowerButton()`, label `🔘 Bouton Power (On / Off)`, description `bouton physique Marche / Arrêt` -> `toggle_power_button`; `"🔘 Menu Éteindre / Reboot"` is FORBIDDEN)
       - `#btn-battery-protect` (`toggleBatteryProtect()`, `updateBatteryProtectState` -> `toggle_battery_protect`)
       - `#btn-mute` (`toggleMute()`, `updateMuteState` -> `toggle_mute`)
       - `#btn-purge-cache` (`Vider le Cache`, `triggerPurgeCache()` -> `purge_cache`; `"Purger Cache"` is FORBIDDEN)
       - `#btn-reset-adb` (`triggerResetAdb()` -> `reset_adb`)
       - Wi-Fi toggle inside System/Header: `toggleWifi()`, `updateWifiState`, `🔌 Déconnecter Wi-Fi` / `📶 Connexion Wi-Fi sans fil` -> `toggle_wifi_mode`
     - **Global Hotkeys & Quick Actions**:
       - Cycle hotkey: `#cycle-hotkey-display` + `#btn-rebind-cycle` (`set_cycle_hotkey`; default `²` / VK `0xDE`)
       - Slot hotkeys 1..4: `#slot-card-1`..`4`, `#slot-1-key-display`..`4` (`startRebindingSlotHotkey`, `initSlotHotkeys` -> `set_slot_hotkey`; defaults `F1`..`F4` / VK `0x70`..`0x73`)
       - Quick session / clipboard paste: `launchQuickSession`, `paste_to_active_window`
       - Local dashboard `keydown` shortcuts: `F1`, `F2`, `F3`, `Alt+O`, `Escape` (verify exact bindings in `src/ui/index.html` `keydown` listener).
     - **Fair-Play CTA**: `#btn-open-fairplay` opens `#fairplay-modal`.
  4. `📜 Almanax` (`#tab-btn-almanax`, `#right-tab-almanax`, `switchRightTab('almanax')`):
     - Today card `#almanax-today-card` (`#almanax-today-img`, `#almanax-today-qty`, `#almanax-today-item`, quest name, meryde name/desc, bonus title/desc), clicking opens `#almanax-detail-modal` (`openAlmanaxDetailModal`).
     - Multi-day forecast `#almanax-forecast-container` (next days including Team x4 total offering qty helper).
     - Refresh `#btn-refresh-almanax` (`loadAlmanaxData(force)` -> `fetch_almanax`).
     - **Quick Almanax Widget + Sliding Drawer** (from `prototype_unslop_interactive.html`):
       - Quick card in main view with `Glisser ➔` / `📜 Almanax ➔` button opening the sliding Almanax drawer.
       - Drawer supports `1 Perso` vs `Team x4` item quantity multiplier toggle and 8-day offering cards, plus opening the detail modal.
  5. `📋 Tâches` (`#tab-btn-daily`, `#right-tab-daily`):
     - `#daily-planner-list`, `initDailyPlanner`, daily tracking items including `Almanax` and `Dopeuls` (with persistent reset/completion state via `safeGetStorage`/`safeSetStorage`).

### 3.5 Footer Resizable Journal & Toasts
- `#log-drawer`, `#footer-resizer`, `.footer-resizer-handle`, `toggleLogs()`, `initJournalResizer`, `initJournalState`
- Default state starts collapsed to a compact 1-line status bar (matching `prototype_unslop_interactive.html`), drag-resizable vertically and toggleable open/closed (`DTSYNC_CAPTURE_TAB=logs` also inspects `#log-drawer`).
- Severity/category filter pills & tags including `.tag-initiative` / `INITIATIVE`, plus `#btn-copy-logs` (`copyLogsToClipboard`).
- `#toast-container` for transient notifications positioned cleanly so it never overlaps the header or collapsed footer.

### 3.6 All Modals (9 Modals + Sliding Almanax Drawer)
Inspect `src/ui/index.html` for exact modal contents and field names:
1. **USB Connection Guide Modal** (`#usb-guide-modal`, `#btn-open-usb-guide`, `openUsbGuideModal()`, `closeUsbGuideModal()`).
2. **Multi-Account / Clone / Island Guide Modal** (`#account-guide-modal`, `#btn-open-account-guide`, `openAccountGuideModal()`, `closeAccountGuideModal()`, brand tabs `#btn-guide-samsung`, `#btn-guide-xiaomi`, `#btn-guide-pixel`, `#btn-guide-honor`, `switchGuideBrand`). Must also expose `window.openIslandGuideModal` and `window.openCloneGuideModal` because `src/main.rs` `DTSYNC_CAPTURE_TAB` calls them!
3. **Delete Clone Confirmation Modal** (confirms uninstalling a cloned profile via `delete_clone` with `slot`/`user_id`/`device_serial`/`package`).
4. **Team Create / Edit Modal** (`#team-modal`, `#team-input-name`, `#team-input-icon`, `#team-modal-devices-list`, `handleSaveTeamModal` -> `save_team`).
5. **Delete Team Confirmation Modal** (`#delete-team-modal`, `#delete-team-preview-card`, `#delete-team-preview-name`, `openDeleteTeamModal`, `confirmDeleteTeamAction`, `closeDeleteTeamModal` -> `delete_team`).
6. **Wi-Fi Wireless Connect / Pairing Modal** (`#wifi-connect-modal`, `openWifiConnectModal()`, `closeWifiConnectModal()`):
   - Saved devices section (`#modal-saved-devices-section`)
   - Method tabs including QR Pairing (`#btn-wifi-tab-qr`, `#tab-wifi-qr-content`, `#wifi-qr-svg-container`, `switchWifiMethodTab(`, `regenerateQrCode()`, `window.updateQrPairing`, `window.updateQrPairingStatus` -> `start_qr_pairing` / `cancel_qr_pairing`)
   - Manual 6-digit pairing (`#wifi-pair-ip`, `#wifi-pair-port`, `#wifi-pair-code`, `triggerPairWifiConnect()` -> `pair_wireless_debugging` & `connect_wifi_direct`)
   - LAN Scanner section (`#wifi-scan-section`, `#btn-scan-lan`, `#lan-devices-container`, `startLanDeviceScan()`, `window.updateLanScanResults`, `selectLanDeviceIp(`, `connectToLanDevice(` -> `scan_lan_devices`, `connect_wifi_direct`)
   - USB 1-click Wi-Fi transition (`toggle_wifi_mode` / `detect_wifi_ip`).
7. **Save Custom Preset Modal** (`#save-preset-modal`, `promptSaveCurrentPreset()`, saves via `save_custom_preset`).
8. **Fair-Play Compliance Modal** (`#fairplay-modal`, `#btn-open-fairplay`, contains `"Matériel 100% Réel (Zéro Émulation)"` and `"1 Clic = 1 Action Humaine"`).
9. **Almanax Detail Modal** (`#almanax-detail-modal`, `openAlmanaxDetailModal(`, `closeAlmanaxDetailModal(`; triggered by clicking Almanax cards or `window._autoOpenDetail = true` during capture mode).

### 3.7 I18N (`fr` / `en` / `es`) & Safe Storage Synchronization
- **I18N**: Full FR / EN / ES translation dictionaries (`setLanguage`, `#btn-lang-fr`, `#btn-lang-en`, `#btn-lang-es`). Language persists in `krosmosync_lang` (`app_settings.json` + storage). Inspect `src/ui/index.html` `I18N` object for the complete key table.
- **Safe Storage Engine**:
  - Must provide `function safeGetStorage` and `function safeSetStorage` backed by `window.inMemoryStorage` pre-seeded from `window.__INITIAL_APP_SETTINGS__` (and graceful `localStorage` try/catch fallback because WebView2 custom HTML origin or restricted origins can throw on `localStorage`).
  - Every `safeSetStorage(key, value)` mirrors persistent keys back to Rust via `sendAction('save_app_setting', { key, value })`.
  - Known `app_settings.json` keys (`src/window/settings.rs:33-43`):
    - `dtsync_display_mode` (default `"tablet2k"`)
    - `dtsync_quality_preset` (default `"ultra"`)
    - `dtsync_video_codec` (default `"h264"`)
    - `krosmosync_theme` (default `"obsidian"`)
    - `krosmosync_lang` (default `"fr"`)
    - `dtsync_layout_persistence` (default `"true"`)
    - `dtsync_auto_maximize` (default `"true"`)
    - `dtsync_auto_rotation` (default `"true"`)
    - `dtsync_physical_keyboard` (default `"true"`)
    - `dtsync_battery_protect` (default `"false"`)
    - `krosmosync_fps_throttling` (default `"true"`)
  - Inspect `src/ui/index.html` for additional client-side storage keys (e.g., daily planner state, collapsed devices, aliases fallback, custom presets cache).

---

## 4. Exact Rust <-> JS IPC & Data Contract

### 4.1 Rust -> JS Initialization & Script Calls (`src/main.rs`)

1. **WebView Initialization Script** (`src/main.rs:142-145`):
   - Sets `window.__INITIAL_APP_SETTINGS__ = <HashMap<String, String> JSON>;` before the page loads.
   - Window background color is `(10, 15, 29, 255)` (`#0A0F1D`).

2. **Startup `evaluate_script` Calls** (`src/main.rs:181-201`, `277-284`):
   - `window.updateLayoutPersistence(<bool>);`
   - `window.updateAutoMaximize(<bool>);`
   - `window.updateAccountAliases(<Record<string, string>>);`
   - `window.updateAccountOrder(<number[]>);` (default `[0, 10, 13]` in `src/window/aliases.rs:69`)
   - `window.updateSavedDevices(<SavedDevice[]>);`
   - `if (window.initAppSettings) window.initAppSettings(<Record<string, string>>);`
   - `UserEvent::TeamsList` & `UserEvent::ActiveTeamId` also pushed at startup.

3. **Debug / Visual Capture Env Hook (`DTSYNC_CAPTURE_TAB` in `src/main.rs:203-255`)**:
   - `'almanax'`: calls `switchRightTab('almanax')` (and sets `window._autoOpenDetail = true` in a sub-case)
   - `'screen'`: calls `switchRightTab('screen')`
   - `'maintenance'`: calls `switchRightTab('maintenance')`
   - `'guide_accounts'`: calls `openAccountGuideModal()`
   - `'guide_island'`: calls `openIslandGuideModal()`
   - `'guide_clone'`: calls `openCloneGuideModal()`
   - `'guide_usb'`: calls `openUsbGuideModal()`
   - `'wifi'`: calls `openWifiConnectModal()` and scrolls `#wifi-connect-modal .modal-body-content`
   - `'logs'`: calls `toggleLogs()` and updates `#log-drawer` / `window.appendLog(...)`

4. **All 24 `UserEvent` Runtime Calls (`src/main.rs:569-693`)**:
   - `window.appendLog(msg: string)`
   - `window.updateVitals(vitals: DeviceVitals)`
   - `window.updateAccountState(userId: number, isRunning: boolean)` *(Note: Rust also calls `window.updateTabletScreenState(true)` when the last running account exits and mirror is inactive)*
   - `window.updateLiveFps(fps: string)`
   - `window.updateTabletScreenState(isScreenOn: boolean)`
   - `window.updateDeviceInfo(info: DeviceInfo)`
   - `window.updateMouseInfo(mouse: MouseInfo)`
   - `window.updateMirrorState(isActive: boolean)`
   - `window.updateLayoutPersistence(enabled: boolean)`
   - `window.updateAutoMaximize(enabled: boolean)`
   - `window.updateAlmanaxData(days: AlmanaxDay[])`
   - `window.updateAccountsDetected(accounts: DetectedAccountStatus[])`
   - `window.updateAutoRotationState(enabled: boolean)`
   - `window.updateAccountAliases(aliases: Record<number, string>)`
   - `window.updateAccountOrder(order: number[])`
   - `window.updateMultiDevices(devices: MultiDeviceItem[])`
   - `window.updateCustomPresets(presets: Record<string, CustomPresetData>)` *(Sent when frontend requests `get_custom_presets`, saves, or deletes)*
   - `window.updateLanScanResults(devices: DiscoveredLanDevice[], isScanning: boolean)` *(Rust passes `false` as 2nd arg)*
   - `window.updateSavedDevices(devices: SavedDevice[])`
   - `window.updateTeamsList(teams: TeamPreset[])` *(Guarded with `if (window.updateTeamsList)`)*
   - `window.updateActiveTeamId(teamId: string)` *(Guarded with `if (window.updateActiveTeamId)`)*
   - `window.initAppSettings(settings: Record<string, string>)` *(Guarded with `if (window.initAppSettings)`)*
   - `window.updateQrPairing(payload: { service: string; password: string; svg: string })` *(Guarded)*
   - `window.updateQrPairingStatus(status: string)` *(Guarded)*

### 4.2 Structured Control Tags Embedded Inside `UserEvent::Log` (`window.appendLog`)

Backend modules (`src/ipc/mod.rs` & mirror/wifi flows) emit special control prefixes through `UserEvent::Log` -> `window.appendLog(msg)`. `appendLog` MUST intercept and parse these **in addition to / before** printing logs (`src/ui/index.html:7603-7665` pattern):

1. `[DEVICE_MIRROR_STATE] <serial>:<bool>`
   - Parsed with `const lastColon = rest.lastIndexOf(':');` (MUST use `lastIndexOf` because Wi-Fi serials contain `ip:port` colons!).
   - Updates `is_mirror_active` on matching device card/store and calls `updateAllMirrorButtons(...)`.
2. `[MIRROR_STATE] <bool>`
   - Parses `true` / `false` and forwards to `window.updateMirrorState(bool)`.
3. `[WIFI_MODAL_OPEN]`
   - Opens `#wifi-connect-modal` (`openWifiConnectModal()`).
4. `[WIFI_IP:<ip>]`
   - Extracts `<ip>` and pre-fills `#wifi-pair-ip` (and Wi-Fi direct endpoint input if present).
5. `[WIFI_MODAL_CLOSE]`
   - Closes `#wifi-connect-modal` (`closeWifiConnectModal()`).
6. **Live Clone Progress Strings** (matched on `msg` text with `Compte\s*(\d+)` or `slot\s*(\d+)`):
   - `"Démarrage du clonage"` -> 10%
   - `"Étape 1/4"` / `"Extraction de l'APK"` / `"Extraction de "` / `"Téléchargement"` -> 25%
   - `"Étape 2/4"` / `"Mutation"` -> 50%
   - `"Étape 3/4"` / `"ZipAlign"` / `"Signature"` -> 75%
   - `"Étape 4/4"` / `"Déploiement"` -> 90%
   - `"opérationnel"` / `"installé avec succès"` / (`"Clone"` && `"prêt"`) -> 100%, then `setTimeout(() => sendAction('refresh_accounts'), 900)`.
7. **Log Severity/Category Tag Parsing** (to color/filter badges in journal):
   - `[ERROR]` / `[ERREUR]`, `[CLONAGE]`, `[WARN]`, `[SUCCESS]` / `[SUCCÈS]` / `[ÉTAPE]` / `[ETAPE]`, `[TÉLÉCHARGEMENT]`, `[VERIF]`, `[INITIATIVE]` (`.tag-initiative`), `[ACTION]` / `[CLIC]`, `[AFFICHAGE]`, `[SCRCPY]`.

*(Backend also parses `[LIVE_FPS] `, `[SESSION_CLOSED] `, `[ACCOUNT_STATE] `, `[SCREEN_STATE] ` internally in Rust before dispatching `UserEvent`s.)*

### 4.3 Exact JSON TypeScript Interfaces for Rust Payloads

```ts
export interface DeviceInfo {
  is_connected: boolean;
  serial: string;
  model: string;
  manufacturer: string;
  android_version: string;
  form_factor: string;
  connection_type: string;
  resolution_summary: string;
  is_tablet: boolean;
  hw_serial: string;
  wifi_ip: string;
}

export interface DeviceVitals {
  battery_percent: number | null;
  is_charging: boolean;
  is_battery_protected_80: boolean;
  thermal_status: string;
  temperature_c: number | null;
  free_ram_gb: string | null;
  cpu_load_percent: number | null;
  gpu_load_percent: number | null;
  latency_ms: number | null;
  live_bandwidth_mbps: string | null;
  is_layout_persistence_enabled: boolean | null;
  connection_type: string | null;
  usb_speed: string | null;
  // Note: Rust DeviceVitals does NOT serialize is_auto_maximize_enabled;
  // treat optional/missing gracefully (auto-maximize arrives via updateAutoMaximize).
}

export interface DetectedAccountStatus {
  slot: number;
  user_id: number | null;
  display_name: string;
  kind_desc: string;
  color_hex: string;
  state: 'Ready' | 'NeedInstall' | 'MissingClone' | 'SamsungNoClone' | 'NotInstalled';
  status_badge: string;
  can_auto_install: boolean;
  action_type: 'launch' | 'clone' | 'install' | 'playstore';
  // Legacy UI also checks optional runtime/fallback fields defensively:
  is_running?: boolean;
  profile_name?: string;
}

export interface MultiDeviceItem {
  serial: string;
  model: string;
  custom_name: string;
  manufacturer: string;
  form_factor: string;
  connection_type: string;
  is_connected: boolean;
  is_mirror_active: boolean;
  is_paused: boolean;
  battery_percent: number | null;
  temperature_c: number | null;
  latency_ms: number | null;
  accounts: DetectedAccountStatus[];
  // Optional legacy field checked defensively:
  usb_speed?: string | null;
}

export interface SavedDevice {
  id: string;
  name: string;
  model: string;
  ip: string;
  port: number;
  connection_type: string;
  last_seen: number;
  auto_connect: boolean;
}

export interface DiscoveredLanDevice {
  ip: string;
  mac: string;
  vendor: string;
  is_adb_open: boolean;
  adb_port: number;
  mdns_name: string | null;
  latency_ms: number | null;
  status: string;
}

export interface MouseInfo {
  is_connected: boolean;
  name: string;
  vendor: string;
  has_side_buttons: boolean;
  buttons_count: number;
}

export interface TeamMember {
  device_serial: string;
  user_id: number;
  slot: number;
  account_name?: string | null;
}

export interface TeamPreset {
  id: string;
  name: string;
  icon: string;
  members: TeamMember[];
}

export interface AlmanaxDay {
  date: string;
  day_offset: number;
  day_label: string;
  meryde_name: string;
  meryde_desc: string;
  bonus_title: string;
  bonus_desc: string;
  quest_name: string;
  item_name: string;
  item_quantity: number;
  item_icon_url: string;
}

export interface QrPairingPayload {
  service: string;
  password: string;
  svg: string;
}
```

### 4.4 JS -> Rust IPC Transport & All Actions (`src/ipc/mod.rs`)

**Transport**:
```js
function sendAction(action, payload = {}) {
  const msg = JSON.stringify({ action, ...payload });
  if (window.ipc && typeof window.ipc.postMessage === 'function') {
    window.ipc.postMessage(msg);
  } else if (window.chrome && window.chrome.webview && typeof window.chrome.webview.postMessage === 'function') {
    window.chrome.webview.postMessage(msg);
  }
}
```
Note: `window.chrome.webview.postMessage` fallback MUST remain referenced verbatim in the bundle (`tests/unit_tests.rs`).

**`IpcMessage` Allowed Optional Fields** (`src/ipc/mod.rs:62-99`):
`action`, `id`, `user_id`, `name`, `alias`, `preset`, `mode`, `zoom`, `codec`, `enabled`, `dates`, `rotation`, `order`, `slot`, `package`, `endpoint`, `ip`, `port`, `code`, `pair_port`, `force`, `serial`, `device_serial`, `custom_name`, `preset_name`, `preset_data`, `team`, `team_id`, `vk`, `key_name`, `text`, `key`, `value`, `settings`, `apply_to_all`.

**All Backend Match Arms** (`action.to_lowercase().replace('-', "_")`):

| Category | Action(s) | Payload Fields |
|---|---|---|
| Account Launch / Stop | `launch`, `launch_all`, `launch_account` | `{ user_id?, name?, slot?, device_serial?, serial? }` |
| | `restart_account` | `{ user_id, name }` *(UI also passes `device_serial`, `slot`)* |
| | `stop_account` | `{ user_id, device_serial?, serial? }` |
| | `focus_account` | `{ slot?, user_id? }` |
| | `restart_all`, `stop_all` | `{}` |
| Accounts & Profiles | `refresh_accounts` | `{}` |
| | `set_account_order` \| `reorder_accounts` | `{ order: number[] }` |
| | `save_account_alias` \| `set_account_alias` | `{ user_id, name \| alias }` |
| | `install_account` \| `auto_install_dofus` | `{ user_id?, slot?, package?, device_serial?, serial? }` |
| | `create_clone` \| `auto_clone_account` \| `clone_account` | `{ slot?, device_serial?, serial? }` |
| | `delete_clone` \| `uninstall_clone` | `{ slot?, user_id?, device_serial?, serial?, package? }` |
| | `open_playstore` | `{ package? }` |
| | `auto_install_chrome` | `{}` |
| Devices & Mirroring | `refresh_devices` | `{}` |
| | `rename_device` | `{ device_serial? \| serial?, custom_name }` |
| | `disconnect_device` \| `pause_device` | `{ device_serial? \| serial? \| endpoint? }` |
| | `resume_device` | `{ device_serial? \| serial? \| endpoint? }` |
| | `disconnect_all` \| `disconnect_all_devices` | `{}` |
| | `launch_mirror`, `stop_mirror`, `toggle_mirror` | `{ device_serial? \| serial? }` |
| Wi-Fi, LAN & Saved | `toggle_wifi_mode` \| `enable_wifi_mode` \| `connect_wifi` \| `wifi_mode` \| `disconnect_wifi` \| `disable_wifi_mode` | `{}` |
| | `open_wifi_modal`, `detect_wifi_ip` | `{}` |
| | `scan_lan_devices` \| `start_lan_scan` | `{}` |
| | `connect_wifi_direct` | `{ endpoint?, ip?, port? }` |
| | `pair_wireless_debugging` | `{ ip, pair_port, code, port? }` |
| | `start_qr_pairing`, `cancel_qr_pairing` | `{}` |
| | `get_saved_devices` | `{}` |
| | `connect_saved_device` | `{ ip, port? }` |
| | `delete_saved_device` | `{ id? \| ip? \| endpoint? }` |
| | `set_device_auto_connect` \| `toggle_device_auto_connect` | `{ id? \| ip? \| endpoint?, enabled }` |
| Quality / Video / Zoom | `set_preset` | `{ preset }` (`"ultra"`\|`"120"`\|`"120fps"`, `"performance"`\|`"perf"`, `"balanced"`, `"eco"`) |
| | `set_video_codec` | `{ codec }` (`"h264"` \| `"h265"`) |
| | `set_display_mode` | `{ mode }` (`"tablet2k"`, `"tablet4_3"`, `"phone900p"`, `"phone720p"`, `"tablet1080p"`) |
| | `set_camera_zoom` | `{ zoom }` |
| | `apply_config_all_devices` | `{ preset?, codec?, mode?, zoom? }` |
| Custom Presets | `get_custom_presets` | `{}` |
| | `save_custom_preset` | `{ preset_name, preset_data }` |
| | `delete_custom_preset` | `{ preset_name }` |
| Windowing & Input | `toggle_layout_persistence` \| `toggle_persistence` \| `layout_persistence_toggle` | `{}` |
| | `set_layout_persistence` \| `set_persistence` | `{ enabled? }` |
| | `toggle_auto_maximize` \| `auto_maximize_toggle` | `{}` |
| | `set_auto_maximize` | `{ enabled? }` |
| | `tile_windows` \| `auto_tile` \| `arrange_grid` \| `tile_grid` | `{}` |
| | `reset_window_placements` \| `reset_placements` \| `reset_layout` | `{}` |
| | `toggle_physical_keyboard` \| `physical_keyboard_toggle` \| `toggle_keyboard` | `{}` |
| | `set_physical_keyboard` | `{ enabled? }` |
| | `set_background_throttling` \| `toggle_background_throttling` | `{ enabled? }` |
| | `set_cycle_hotkey` | `{ vk, key_name? }` |
| | `set_slot_hotkey` | `{ slot, vk, key_name? }` |
| | `cycle_next`, `cycle_prev`, `paste_to_active_window` | `{}` |
| Hardware & System | `toggle_tablet_screen` | `{}` |
| | `toggle_power_button` \| `power_menu` \| `power_button` \| `toggle_power` \| `power` | `{}` |
| | `toggle_battery_protect` | `{}` |
| | `toggle_mute` | `{}` |
| | `toggle_auto_rotation` | `{ enabled? }` |
| | `rotate_screen` | `{ rotation }` (`0`..`3`) |
| | `purge_cache`, `reset_adb` | `{}` |
| Settings & Storage | `save_app_setting` | `{ key, value }` |
| | `save_app_settings` | `{ settings: Record<string, string> }` |
| | `get_app_settings` | `{}` |
| Teams | `get_teams` | `{}` |
| | `save_team` | `{ team: TeamPreset }` |
| | `delete_team` | `{ id \| team_id }` |
| | `set_active_team` | `{ id \| team_id }` |
| | `launch_team`, `stop_team`, `restart_team` | `{ id? \| team_id? }` |
| Almanax | `fetch_almanax` \| `get_almanax` \| `refresh_almanax` | `{ dates?: string[], force?: boolean }` |

---

## 5. Complete `tests/unit_tests.rs` Substring Contract

Every string below is checked directly against `krosmosync_rust::ui::HTML_CONTENT` (`src/ui/index.html`) across the 49 HTML tests in `tests/unit_tests.rs`. Any build missing a required item or containing a forbidden item will fail `cargo test`.

### 5.1 Forbidden Strings (Must NOT Exist Anywhere in Built `src/ui/index.html`)
Case-sensitive `!html.contains(...)`:
- `"Ultra Performance"`
- `"Éco Matériel"`
- `"Purger Cache"`
- `"mode-tablet4_3"`
- `"Distance Caméra"`
- `"Buffer 40ms"`
- `"60 FPS • 8 Mbps"`
- `"🔘 Menu Éteindre / Reboot"`
- `"id=\"btn-persistence-maint\""`
- `"id=\"btn-auto-max-maint\""`
- `"id=\"btn-reset-maint\""`
- `"Tab S10"` *(watch out for `prototype_unslop_interactive.html` copy!)*
- `"🔄 Relancer"`
- `"AMOLED"`

Case-insensitive `!html.to_lowercase().contains(...)`:
- Legacy third-party cloner identifiers (enforced via `verify-contract.mjs` & `unit_tests.rs`)
- `"virtualapp"`

### 5.2 Required Literal CSS Substrings
Must appear verbatim (including spaces/braces/colons; use `build.cssMinify: false`):
- `.right-tabs-bar {`, `display: flex;`, `flex: 1 1 0;`, `white-space: nowrap;`, `text-overflow: ellipsis;`
- `.btn-mirror {`, `.btn-mirror.active {`, `@keyframes mirror-glow`, `#btn-mirror-maint.active`
- `@keyframes spin-btn`, `@keyframes spin {`
- `.acc-title:focus ~ .acc-edit-icon`, `.device-name-title:focus ~ .device-edit-pencil`
- `#badge-user-0.running`, `#badge-user-10.running`, `#badge-user-13.running`, `.account-card.running`
- `.btn-toggle-pill.active`, `.btn-toggle-pill.inactive`, `.btn-action.active`, `.btn-action.inactive`
- `max-width: clamp(180px, 22vw, 320px);`, `minmax(320px, 350px)`, `.btn-restart`
- `.device-group-bento`, `.device-group-bento.removing`, `transform: translateY(-12px)`
- `max-width: 960px;`, `flex-wrap: wrap;`
- `.team-device-section`, `.team-device-sections-container`, `.team-device-section-header`, `.team-device-accounts-grid`
- `btn-device-mirror-action`, `btn-device-mirror-quick`
- `data-theme="amakna"`, `data-theme="bonta"`, `data-theme="brakmar"`, `data-theme="pandala"`

### 5.3 Required Literal HTML Attributes, Classes, IDs & Text Substrings
Must exist verbatim in `src/ui/index.html` (initial `<div id="root">` HTML skeleton before React replaces `#root` + matching runtime elements):

- **Vitals & Mouse**:
  `vital-battery">-- %`, `vital-temp">-- °C`, `vital-ram">-- Go`, `vital-fps">-- FPS`, `vital-bandwidth">-- Mbps`, `vital-latency">-- ms`, `id="vital-temp-badge"`, `id="vital-cpu"`, `id="vital-gpu"`, `vital-item`, `device-vital-badge`, `device-vitals-strip`, `vitals-strip-title`, `Utilisation Processeur Tablette (CPU)`, `Utilisation Puce Graphique Tablette (GPU)`, `#00f5d4` or `#00F5D4`, `#10b981` or `#10B981`, `#f59e0b` or `#F59E0B`, `#F59E0B`, `41.0`, `id="mouse-hint-box"`, `style="display: none;`
- **Launch & Account Cards**:
  `id="btn-launch-all"`, `id="btn-launch-0"`, `id="btn-launch-10"`, `id="btn-launch-13"`, `data-user-id="0"`, `data-user-id="10"`, `data-user-id="13"`, `data-action="launch_all"`, `data-action="launch_account"`, `btn-card-launch`, `launch-account`, `launch-all`, `hero-cta`, `▶ Lancer Tous les Comptes`, `tile-principal`, `tile-island`, `tile-clone`, `id="acc-title-0"`, `id="acc-title-10"`, `id="acc-title-13"`, `acc-title-wrapper`, `acc-edit-icon`, `✏️`, `panel-detected-count`, `auto-install-gold`, `create_clone`, `⚡ Cloner en 1 clic` or `⚡ Activer en 1 clic`, `📖 Guide manuel`, `🟢 Connecté`
- **Multi-Device & Saved Devices**:
  `multi-device-toolbar`, `id="btn-auto-all-toggle"`, `id="btn-refresh-devices"`, `id="btn-disconnect-all"`, `btn-auto-device-pill`, `btn-device-collapse`, `btn-device-disconnect`, `disconnect_device`, `device-status-badge`, `device-status-connected`, `device-group-top-row`, `device-group-actions-row`, `data-original-name`, `Aucun appareil Android avec ADB ouvert détecté`, `saved-devices-secondary-card`, `modal-saved-devices-section`, `zero-device-wizard`, `⚡ USB 3.0`, `🔌 USB 2.0`
- **Presets, Codecs, Format & Target**:
  `⚡ Qualité`, `💻 Format`, `⚙️ Système`, `📜 Almanax`, `📋 Tâches`, `120 FPS`, `Écrans 120Hz / 144Hz`, `Performance`, `Mode Éco`, `60 FPS • 6 Mbps • H.264 • Zéro Latence (0ms)`, `45 FPS • 4 Mbps • H.264 • Zéro Latence (0ms)`, `30 FPS • 3 Mbps • H.264 • Zéro Latence (0ms)`, `id="codec-h264"`, `id="codec-h265"`, `H.264 (AVC)`, `H.265 (HEVC)`, `Latence Zéro (Recommandé)`, `Haute Compression`, `mode-tablet2k`, `mode-tablet1080p`, `mode-phone900p`, `mode-phone720p`, `tablet1080p`, `id="select-target-device"`, `id="chk-apply-all-devices"`, `id="select-custom-preset"`, `id="save-preset-modal"`, `id="btn-delete-preset"`
- **System, Mirror, Windowing & Shortcuts**:
  `id="btn-mirror"`, `btn-mirror-maint`, `[MIRROR_STATE]`, `[DEVICE_MIRROR_STATE]`, `id="btn-power-button"`, `🔘 Bouton Power (On / Off)`, `bouton physique Marche / Arrêt`, `toggle_power_button`, `🔌 Déconnecter Wi-Fi`, `📶 Connexion Wi-Fi sans fil`, `toggle_wifi_mode`, `id="btn-toggle-persistence"`, `id="persistence-toggle-badge"`, `id="persistence-header-status"`, `id="btn-reset-placements"`, `id="btn-toggle-auto-maximize"`, `id="auto-max-badge"`, `id="btn-screen-toggle"`, `id="btn-battery-protect"`, `id="btn-mute"`, `id="btn-purge-cache"`, `Vider le Cache`, `id="btn-reset-adb"`, `id="btn-toggle-physical-keyboard"`, `id="physical-keyboard-badge"`, `id="btn-auto-tile-grid"`, `btn-toggle-auto-rotation`, `btn-rotate-landscape`, `btn-rotate-portrait`, `btn-toggle-fps-throttling`, `cycle-hotkey-display`, `btn-rebind-cycle`, `id="slot-card-1"`, `id="slot-1-key-display"`
- **Teams**:
  `id="team-pills-container"`, `id="btn-edit-active-team"`, `id="btn-create-new-team"`, `id="team-active-display-name"`, `id="team-active-count-badge"`, `id="team-members-container"`, `id="btn-restart-team"`, `id="btn-launch-team-label"`, `id="btn-stop-all"`, `id="team-modal"`, `id="team-input-name"`, `id="team-input-icon"`, `id="team-modal-devices-list"`, `id="delete-team-modal"`, `id="delete-team-preview-card"`, `id="delete-team-preview-name"`
- **Almanax, Daily Planner, Wi-Fi, Guides, Fair-Play, Themes, I18N, Logs**:
  `id="tab-btn-almanax"`, `id="right-tab-almanax"`, `almanax-today-card`, `id="almanax-today-img"`, `id="almanax-today-qty"`, `id="almanax-today-item"`, `id="almanax-forecast-container"`, `id="btn-refresh-almanax"`, `id="almanax-detail-modal"`, `id="tab-btn-daily"`, `id="right-tab-daily"`, `id="daily-planner-list"`, `Almanax`, `Dopeuls`, `id="wifi-connect-modal"`, `id="wifi-pair-ip"`, `id="wifi-pair-port"`, `id="wifi-pair-code"`, `id="btn-wifi-connect"`, `id="wifi-scan-section"`, `id="btn-scan-lan"`, `id="lan-devices-container"`, `id="btn-wifi-tab-qr"`, `id="tab-wifi-qr-content"`, `id="wifi-qr-svg-container"`, `id="usb-guide-modal"`, `id="btn-open-usb-guide"`, `id="btn-open-account-guide"`, `id="account-guide-modal"`, `btn-guide-samsung`, `btn-guide-xiaomi`, `btn-guide-pixel`, `btn-guide-honor`, `id="theme-btn-obsidian"`, `id="theme-btn-amakna"`, `id="theme-btn-bonta"`, `id="theme-btn-brakmar"`, `id="theme-btn-pandala"`, `id="btn-open-fairplay"`, `id="fairplay-modal"`, `Matériel 100% Réel (Zéro Émulation)`, `1 Clic = 1 Action Humaine`, `id="btn-lang-fr"`, `id="btn-lang-en"`, `id="btn-lang-es"`, `footer-resizer`, `footer-resizer-handle`, `tag-initiative`, `INITIATIVE`, `btn-copy-logs`, `id="toast-container"`

### 5.4 Required Literal JS Function Names, `window.*` Assignments & Source Expressions
Must appear unmangled inside `<script>` in `src/ui/index.html` (`build.minify: false`):
- `handleLaunchAccount`, `handleLaunchAll`, `window.chrome.webview.postMessage`
- `function toggleMirror()`, `window.updateMirrorState`, `btnMaint.style.borderColor = "#EF4444"`
- `setVideoCodec`
- `function openWifiConnectModal()`, `function closeWifiConnectModal()`, `function triggerPairWifiConnect()`
- `window.connectSavedDevice`, `window.deleteSavedDevice`, `window.updateSavedDevices`, `renderSavedDevicesLeftColumn`, `refreshDevicesAndAccounts`
- `function updateLayoutPersistenceUI(`, `function toggleLayoutPersistence()`, `function resetPlacements()`, `window.updateLayoutPersistence = function(`
- `function updateAutoMaximizeUI(`, `function toggleAutoMaximize()`, `window.updateAutoMaximize = function(`
- `function toggleTabletScreen()`, `window.updateTabletScreenState = function(`
- `function toggleWifi()`, `window.updateWifiState` or `function updateWifiState(`, `function toggleBatteryProtect()`, `function updateBatteryProtectState(`
- `function toggleMute()`, `function updateMuteState(`, `function triggerPowerButton()`, `function triggerPurgeCache()`, `function triggerResetAdb()`
- `togglePhysicalKeyboard()`, `updateAutoRotationState`
- `saveCustomAccountName`, `loadCustomAccountNames`, `handleAccountNameKey`, `focusAccountTitle`, `.acc-edit-icon, input`
- `if (!mouse || !mouse.is_connected) {`, `box.style.display = 'none';`
- `function loadAlmanaxData(`, `window.updateAlmanaxData`, `switchRightTab('almanax')`
- `function openAccountGuideModal(`, `function closeAccountGuideModal(`, `switchGuideBrand`, `function openAlmanaxDetailModal(`, `function closeAlmanaxDetailModal(`
- `updateAccountsDetected`, `triggerAutoInstallDofus`
- `initJournalResizer`, `initJournalState`, `copyLogsToClipboard`
- `function openUsbGuideModal(`, `function closeUsbGuideModal(`
- `window.updateMultiDevices`, `window.updateCustomPresets`, `promptSaveCurrentPreset()`, `applySelectedPreset()`
- `toggleAutoConnectAll`, `toggleDeviceAutoConnect`, `toggleDeviceCollapse`
- `startLanDeviceScan()`, `window.updateLanScanResults`, `selectLanDeviceIp(`, `connectToLanDevice(`, `disconnectDevice(`, `disconnectAllDevices()`
- `switchWifiMethodTab(`, `regenerateQrCode()`, `window.updateQrPairing`, `window.updateQrPairingStatus`
- `window.updateTeamsList`, `window.updateActiveTeamId`, `handleLaunchActiveTeam`, `handleStopActiveTeam`, `handleSaveTeamModal`
- `openDeleteTeamModal`, `confirmDeleteTeamAction`, `closeDeleteTeamModal`
- `toggleDeviceMirror(`, `updateAllMirrorButtons(`
- `handleLaunchAccount(`, `targetBento.classList.add('removing')`, `targetBento.parentNode.removeChild(targetBento)`, `listContainer.innerHTML = '';`
- `if (document.querySelector('.device-group-bento'))`, `!document.querySelector('.device-group-bento')`, `if (draggedCard.parentNode !== card.parentNode) return;`
- `dev.is_mirror_active`, `lastColon = rest.lastIndexOf(':')`, `window._isEditingDeviceName`, `triggerDeviceInstall(`, `(dev.connection_type || '').toLowerCase().includes('wi-fi')`
- `safeDisplayNameJs`, `.replace(/\\/g, '\\\\').replace(/'/g, "\\'")`
- ``handleLaunchAccount(${effectiveUid}, '${safeDisplayNameJs}'``
- ``sendAction('restart_account', { user_id: ${effectiveUid}, name: '${safeDisplayNameJs}'``
- `initDailyPlanner`, `function safeGetStorage`, `function safeSetStorage`, `window.inMemoryStorage`, `window.__INITIAL_APP_SETTINGS__`, `setLanguage`
- `startRebindingSlotHotkey`, `initSlotHotkeys`, `launchQuickSession`, `window.initAppSettings`
- `detect_wifi_ip`, `sendAction('get_saved_devices')`, `sendAction('tile_windows')`, `sendAction('save_app_setting'`

---

## 6. Verification Acceptance Criteria (`@react-architect` -> `@verifier`)

1. `npm run build` in `frontend/` emits a single self-contained `dist/index.html` cleanly copied to `src/ui/index.html` with zero missing `MIGRATION_SPEC.md` items and zero forbidden strings (`postbuild` check passes).
2. `cargo test` in `C:\Users\A stranger\Desktop\krosmosync-rust` passes 100% of unit and integration tests without modifying `tests/unit_tests.rs`.
3. `cargo build --release` and `package_dtsync.ps1` succeed.
4. Runtime checks on `DTSync.exe` confirm:
   - V1 (`obsidian`) renders `#07090E` / `#0D111A` / `#131824` / `#1C2333` / `#00E5C0` faithfully vs `prototype_unslop_interactive.html` & `media_1795548745879_4113ce5e.png`.
   - Zero clipped labels across `.right-tabs-bar` (all 5 tabs) and Almanax drawer/widget (`📜 Almanax ➔`, `Glisser ➔`).
   - All `DTSYNC_CAPTURE_TAB` targets (`almanax`, `screen`, `maintenance`, `guide_accounts`, `guide_island`, `guide_clone`, `guide_usb`, `wifi`, `logs`) open and render cleanly without console errors.
