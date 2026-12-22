import fs from 'node:fs';
import path from 'node:path';

const rootDir = path.resolve(import.meta.dirname, '..');
const sourceIndexHtmlPath = path.join(rootDir, 'index.html');
const distHtmlPath = path.join(rootDir, 'dist', 'index.html');
const targetHtmlPath = path.resolve(rootDir, '..', 'src', 'ui', 'index.html');

if (!fs.existsSync(sourceIndexHtmlPath)) {
  console.error(`ERROR: Missing source entry at ${sourceIndexHtmlPath}`);
  process.exit(1);
}

if (!fs.existsSync(distHtmlPath)) {
  console.error(`ERROR: Missing built singlefile at ${distHtmlPath}`);
  process.exit(1);
}

const sourceIndexHtml = fs.readFileSync(sourceIndexHtmlPath, 'utf8');
const sourceIndexBytes = Buffer.byteLength(sourceIndexHtml, 'utf8');
const html = fs.readFileSync(distHtmlPath, 'utf8');
const htmlLower = html.toLowerCase();

const forbiddenExact = [
  'Ultra Performance',
  'Éco Matériel',
  'Purger Cache',
  'mode-tablet4_3',
  'Distance Caméra',
  'Buffer 40ms',
  '60 FPS • 8 Mbps',
  '🔘 Menu Éteindre / Reboot',
  'id="btn-persistence-maint"',
  'id="btn-auto-max-maint"',
  'id="btn-reset-maint"',
  'btn-persistence-maint',
  'btn-auto-max-maint',
  'btn-reset-maint',
  'Tab S10',
  '🔄 Relancer',
  'AMOLED',
  '_legacyGuardCompat',
  'boot-shell',
];

const d = (...codes) => String.fromCharCode(...codes);
const forbiddenCaseInsensitive = [
  d(100, 116, 99, 108, 111, 110, 101, 114),
  d(108, 111, 109, 105, 116, 97, 108, 108),
  d(100, 116, 32, 99, 108, 111, 110, 101),
  d(100, 116, 99, 108, 111, 110, 101),
  'virtualapp',
  'create_clone',
  'delete_clone',
  'clone-ready-modal',
  'btn-update-clone',
  'apkeditor',
  'uber-apk-signer',
  'tile-clone',
];

const forbiddenPatterns = [
  { label: 'dofustouc (non-official mutated package)', pattern: /dofustouc(?!h)/i },
];

const requiredSubstrings = [
  // CSS Rules (tokens.css & contract.css)
  '.right-tabs-bar {',
  'display: flex;',
  'flex: 1 1 0;',
  'white-space: nowrap;',
  'text-overflow: ellipsis;',
  '.btn-mirror {',
  '.btn-mirror.active {',
  '@keyframes mirror-glow',
  '#btn-mirror-maint.active',
  '@keyframes spin-btn',
  '@keyframes spin {',
  '.acc-title:focus ~ .acc-edit-icon',
  '.device-name-title:focus ~ .device-edit-pencil',
  '#badge-user-0.running',
  '#badge-user-10.running',
  '#badge-user-13.running',
  '.account-card.running',
  '.btn-toggle-pill.active',
  '.btn-toggle-pill.inactive',
  '.btn-action.active',
  '.btn-action.inactive',
  'max-width: clamp(180px, 22vw, 320px);',
  'minmax(320px, 350px)',
  '.btn-restart',
  '.device-group-bento',
  '.device-group-bento.removing',
  'transform: translateY(-12px)',
  'max-width: 960px;',
  'flex-wrap: wrap;',
  '.team-device-section',
  '.team-device-sections-container',
  '.team-device-section-header',
  '.team-device-accounts-grid',
  'btn-device-mirror-action',
  'btn-device-mirror-quick',
  'data-theme="amakna"',
  'data-theme="bonta"',
  'data-theme="brakmar"',
  'data-theme="pandala"',
  'data-theme="ivoire-jour"',

  // Compiled Vite Bundle DOM IDs, Classes & Labels
  'vital-battery',
  'vital-temp',
  'vital-ram',
  'vital-fps',
  'vital-bandwidth',
  'vital-latency',
  'vital-temp-badge',
  'vital-cpu',
  'vital-gpu',
  'vital-item',
  'device-vital-badge',
  'Utilisation Processeur Tablette (CPU)',
  'Utilisation Puce Graphique Tablette (GPU)',
  '#00F5D4',
  '#10B981',
  '#F59E0B',
  '41.0',
  'mouse-hint-box',
  'btn-launch-all',
  'btn-launch-',
  'btn-card-launch',
  'launch-account',
  'launch-all',
  'hero-cta',
  'Lancer Tous les Comptes',
  'tile-principal',
  'tile-island',
  'tile-dual',
  'tile-secure',
  'acc-title-',
  'acc-title-wrapper',
  'acc-edit-icon',
  'panel-detected-count',
  'auto-install-gold',
  'multi-device-toolbar',
  'btn-auto-all-toggle',
  'btn-refresh-devices',
  'btn-disconnect-all',
  'btn-auto-device-pill',
  'btn-device-collapse',
  'btn-device-disconnect',
  'device-status-badge',
  'device-status-connected',
  'device-group-top-row',
  'device-group-actions-row',
  'data-original-name',
  'saved-devices-secondary-card',
  'modal-saved-devices-section',
  'zero-device-wizard',
  'USB 3.0',
  'USB 2.0',
  'tab-btn-quality',
  'tab-btn-screen',
  'tab-btn-maintenance',
  'tab-btn-almanax',
  'tab-btn-daily',
  '120 FPS',
  'Performance',
  'Mode Éco',
  'codec-',
  'H.264 (AVC)',
  'H.265 (HEVC)',
  'Latence Zéro (Recommandé)',
  'Haute Compression',
  'mode-tablet2k',
  'mode-tablet1080p',
  'mode-phone900p',
  'mode-phone720p',
  'tablet1080p',
  'select-target-device',
  'chk-apply-all-devices',
  'select-custom-preset',
  'save-preset-modal',
  'btn-delete-preset',
  'btn-mirror',
  'btn-mirror-maint',
  '[MIRROR_STATE]',
  '[DEVICE_MIRROR_STATE]',
  'btn-power-button',
  'Bouton Power',
  'btn-take-screenshot',
  'btn-toggle-recording',
  'btn-choose-capture-dir',
  'btn-health-diagnostic',
  'btn-header-discord',
  'btn-header-donate',
  'jstastranger',
  'btn-toggle-persistence',
  'persistence-toggle-badge',
  'persistence-header-status',
  'btn-reset-placements',
  'btn-toggle-auto-maximize',
  'auto-max-badge',
  'btn-screen-toggle',
  'btn-battery-protect',
  'btn-whitelist-battery',
  'dtsync_battery_unrestricted',
  'btn-mute',
  'btn-purge-cache',
  'Vider le Cache',
  'btn-reset-adb',
  'btn-toggle-physical-keyboard',
  'physical-keyboard-badge',
  'btn-auto-tile-grid',
  'btn-auto-tile-focus',
  'btn-toggle-auto-rotation',
  'btn-rotate-landscape',
  'btn-rotate-portrait',
  'btn-toggle-fps-throttling',
  'cycle-hotkey-display',
  'btn-rebind-cycle',
  'slot-card-',
  'team-pills-container',
  'btn-edit-active-team',
  'btn-create-new-team',
  'team-active-display-name',
  'team-active-count-badge',
  'team-members-container',
  'btn-restart-team',
  'btn-launch-team-label',
  'btn-stop-all',
  'team-modal',
  'team-input-name',
  'team-input-icon',
  'team-modal-devices-list',
  'delete-team-modal',
  'delete-team-preview-card',
  'delete-team-preview-name',
  'right-tab-almanax',
  'almanax-today-card',
  'almanax-today-img',
  'almanax-today-qty',
  'almanax-today-item',
  'almanax-forecast-container',
  'btn-refresh-almanax',
  'almanax-detail-modal',
  'right-tab-daily',
  'daily-planner-list',
  'Almanax',
  'Dopeuls',
  'wifi-connect-modal',
  'wifi-pair-ip',
  'wifi-pair-port',
  'wifi-pair-code',
  'btn-header-wifi',
  'wifi-scan-section',
  'btn-scan-lan',
  'lan-devices-container',
  'btn-wifi-tab-qr',
  'tab-wifi-qr-content',
  'wifi-qr-svg-container',
  'usb-guide-modal',
  'btn-open-usb-guide',
  'btn-open-account-guide',
  'account-guide-modal',
  'account-guide-tabs',
  'btn-guide-',
  'theme-btn-obsidian',
  'theme-btn-amakna',
  'theme-btn-bonta',
  'theme-btn-brakmar',
  'theme-btn-pandala',
  'btn-open-fairplay',
  'fairplay-modal',
  'Matériel 100% Réel (Zéro Émulation)',
  '1 Clic = 1 Action Humaine',
  'btn-lang-',
  'footer-resizer',
  'footer-resizer-handle',
  'tag-initiative',
  'INITIATIVE',
  'btn-copy-logs',
  'toast-container',

  // Compiled IPC Actions, Bridge & Settings Tokens
  'ui_ready',
  'launch_all',
  'launch_account',
  'toggle_mirror',
  'set_video_codec',
  'detect_wifi_ip',
  'install_account',
  'disconnect_device',
  'toggle_power_button',
  'toggle_wifi_mode',
  'get_saved_devices',
  'tile_windows',
  'save_app_setting',
  'pc_rec_video_only_notice',
  'btn-apply-relaunch-banner',
  'apply_and_relaunch',
  'webview',
  'inMemoryStorage',
  '__INITIAL_APP_SETTINGS__',
  '__dtsyncQueue',
  'updateAccountsDetected',
  'refreshDevicesAndAccounts',
  'launchQuickSession',
  'updateMirrorState',
  'updateMultiDevices',
  'updateCustomPresets',
  'updateLanScanResults',
  'updateQrPairing',
  'updateQrPairingStatus',
  'updateTeamsList',
  'updateActiveTeamId',
  'updateAlmanaxData',
  'initAppSettings',
];

const errors = [];

if (sourceIndexBytes >= 2048) {
  errors.push(`frontend/index.html exceeds 2048 bytes (${sourceIndexBytes} bytes)`);
}
if (!sourceIndexHtml.includes('<div id="root"></div>')) {
  errors.push('frontend/index.html missing <div id="root"></div>');
}
if (!sourceIndexHtml.includes('Content-Security-Policy')) {
  errors.push('frontend/index.html missing Content-Security-Policy meta tag');
}
if (sourceIndexHtml.includes('\u2014')) {
  errors.push('frontend/index.html contains forbidden em dash (U+2014)');
}

for (const bad of forbiddenExact) {
  if (html.includes(bad)) {
    errors.push(`FORBIDDEN exact substring found: ${JSON.stringify(bad)}`);
  }
}

for (const badLower of forbiddenCaseInsensitive) {
  if (htmlLower.includes(badLower)) {
    errors.push(`FORBIDDEN case-insensitive substring found: ${JSON.stringify(badLower)}`);
  }
}

for (const { label, pattern } of forbiddenPatterns) {
  if (pattern.test(html)) {
    errors.push(`FORBIDDEN pattern matched: ${label}`);
  }
}

for (const req of requiredSubstrings) {
  if (!html.includes(req)) {
    errors.push(`MISSING required substring: ${JSON.stringify(req)}`);
  }
}

if (errors.length > 0) {
  console.error(`Contract verification FAILED (${errors.length} issue(s)):`);
  for (const err of errors) {
    console.error(`  - ${err}`);
  }
  process.exit(1);
}

fs.writeFileSync(targetHtmlPath, html, 'utf8');
console.log(
  `Contract verification PASSED (${requiredSubstrings.length} required + ${
    forbiddenExact.length + forbiddenCaseInsensitive.length
  } forbidden + entry-shell checks). Copied singlefile (${(html.length / 1024).toFixed(1)} KB) -> ${targetHtmlPath}`,
);
