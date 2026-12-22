import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render } from '@testing-library/react';
import App from '../App';
import { ALL_APP_THEMES } from '../theme/themes';

function installIpcSpy() {
  const win = window as unknown as {
    chrome?: { webview?: { postMessage?: (raw: string) => void } };
    ipc?: { postMessage?: (raw: string) => void };
  };
  const prevChrome = win.chrome;
  const prevIpc = win.ipc;
  const posted: Array<Record<string, unknown>> = [];
  win.chrome = {
    webview: {
      postMessage: (raw: string) => {
        try {
          posted.push(JSON.parse(raw) as Record<string, unknown>);
        } catch {
          // ignore non-JSON
        }
      },
    },
  };
  return {
    posted,
    restore: () => {
      win.chrome = prevChrome;
      win.ipc = prevIpc;
    },
  };
}

afterEach(() => {
  cleanup();
  for (const k of [
    'dtsync_lang',
    'dtsync_theme',
    'dtsync_layout_persistence',
    'dtsync_auto_maximize',
    'dtsync_physical_keyboard',
    'dtsync_battery_protect',
    'dtsync_fps_throttling',
    'dtsync_auto_rotation',
    'dtsync_video_codec',
    'dtsync_quality_preset',
    'dtsync_display_mode',
  ]) {
    window.localStorage?.removeItem(k);
    if (window.inMemoryStorage) delete window.inMemoryStorage[k];
    if (window.__INITIAL_APP_SETTINGS__) delete window.__INITIAL_APP_SETTINGS__[k];
  }
  (window as unknown as Record<string, unknown>)._isEditingDeviceName = false;
  (window as unknown as Record<string, unknown>)._editingDeviceSerial = null;
});

describe('Migrated DOM, layout, and window.* bridge contract', () => {
  it('renders header vitals placeholders, thermal amber threshold, header links, and button DOM order', () => {
    const spy = installIpcSpy();
    try {
      const { container } = render(<App />);

      // Initial placeholders
      expect(container.querySelector('#vital-battery')?.textContent).toBe('--%');
      expect(container.querySelector('#vital-temp')?.textContent).toBe('-- °C');
      expect(container.querySelector('#vital-ram')?.textContent).toBe('-- Go');
      expect(container.querySelector('#vital-fps')?.textContent).toBe('--');
      expect(container.querySelector('#vital-bandwidth')?.textContent).toBe('-- Mbps');
      expect(container.querySelector('#vital-latency')?.textContent).toBe('-- ms');
      expect(container.querySelector('#vital-temp-badge')).not.toBeNull();
      expect(container.querySelector('#vital-cpu')?.textContent).toBe('--');
      expect(container.querySelector('#vital-gpu')?.textContent).toBe('--');
      expect(container.querySelectorAll('.vital-item').length).toBeGreaterThanOrEqual(8);
      expect(container.querySelector('[title="Utilisation Processeur Tablette (CPU)"]')).not.toBeNull();
      expect(container.querySelector('[title="Utilisation Puce Graphique Tablette (GPU)"]')).not.toBeNull();

      // Thermal threshold >= 40.5 -> amber var(--status-warn)
      const win = window as unknown as {
        updateVitals?: (v: Record<string, unknown>) => void;
      };
      act(() => {
        win.updateVitals?.({
          battery_percent: 78,
          is_charging: false,
          temperature_c: 41.0,
          free_ram_gb: '3.5',
          cpu_load_percent: 25,
          gpu_load_percent: 40,
          latency_ms: 5,
          live_bandwidth_mbps: '6.2 Mbps',
        });
      });
      const vitalTemp = container.querySelector('#vital-temp') as HTMLElement;
      expect(vitalTemp.textContent).toBe('41.0 °C');
      expect(vitalTemp.style.color).toBe('var(--status-warn)');
      expect(container.querySelector('#vital-cpu')?.textContent).toBe('25%');
      expect(container.querySelector('#vital-gpu')?.textContent).toBe('40%');
      expect(container.querySelector('#toast-container')?.textContent).toContain('41.0');

      // Header button DOM order: btn-open-usb-guide < btn-header-wifi < btn-health-diagnostic
      const usbGuideBtn = container.querySelector('#btn-open-usb-guide') as HTMLElement;
      const wifiBtn = container.querySelector('#btn-header-wifi') as HTMLElement;
      const healthBtn = container.querySelector('#btn-health-diagnostic') as HTMLElement;
      expect(usbGuideBtn).not.toBeNull();
      expect(wifiBtn).not.toBeNull();
      expect(healthBtn).not.toBeNull();
      expect(
        Boolean(usbGuideBtn.compareDocumentPosition(wifiBtn) & Node.DOCUMENT_POSITION_FOLLOWING),
      ).toBe(true);
      expect(
        Boolean(wifiBtn.compareDocumentPosition(healthBtn) & Node.DOCUMENT_POSITION_FOLLOWING),
      ).toBe(true);
      expect(wifiBtn.textContent).toContain('Connecter via Wi-Fi');

      // Support menu: Discord handle & PayPal Donate IPC
      const discordBtn = container.querySelector('#btn-header-discord') as HTMLButtonElement;
      const donateBtn = container.querySelector('#btn-header-donate') as HTMLButtonElement;
      expect(discordBtn).not.toBeNull();
      expect(discordBtn.textContent).toContain('jstastranger');
      expect(donateBtn).not.toBeNull();
      spy.posted.length = 0;
      fireEvent.click(donateBtn);
      expect(spy.posted).toContainEqual({ action: 'open_external_url', id: 'paypal_donate' });

      // Header Fair-Play modal & compliance rules
      fireEvent.click(container.querySelector('#btn-open-fairplay') as HTMLButtonElement);
      const fairplayModal = container.querySelector('#fairplay-modal');
      expect(fairplayModal).not.toBeNull();
      expect(fairplayModal?.textContent).toContain('Matériel 100% Réel (Zéro Émulation)');
      expect(fairplayModal?.textContent).toContain('1 Clic = 1 Action Humaine');
      fireEvent.keyDown(window, { key: 'Escape' });

      // Language buttons and theme buttons
      expect(container.querySelector('#btn-lang-fr')).not.toBeNull();
      expect(container.querySelector('#btn-lang-en')).not.toBeNull();
      expect(container.querySelector('#btn-lang-es')).not.toBeNull();
      for (const themeId of ['obsidian', 'amakna', 'bonta', 'brakmar', 'pandala']) {
        expect(container.querySelector(`#theme-btn-${themeId}`)).not.toBeNull();
      }
      expect(ALL_APP_THEMES).toContain('ivoire-jour');
      const themeSelect = container.querySelector('#header-theme-select') as HTMLSelectElement;
      fireEvent.change(themeSelect, { target: { value: 'ivoire-jour' } });
      expect(document.documentElement.getAttribute('data-theme')).toBe('ivoire-jour');
      fireEvent.change(themeSelect, { target: { value: 'obsidian' } });
    } finally {
      spy.restore();
    }
  });

  it('renders sidebar toolbar, scroll/shrink layout, device & account cards, SVG pencil icons, and _isEditingDeviceName guard', () => {
    const spy = installIpcSpy();
    try {
      const { container } = render(<App />);

      // Zero-device empty state
      expect(container.querySelector('#multi-device-toolbar')).not.toBeNull();
      expect(container.querySelector('#btn-auto-all-toggle')?.className).toContain('btn-toggle-pill');
      expect(container.querySelector('#btn-refresh-devices')).not.toBeNull();
      expect(container.querySelector('#btn-disconnect-all')?.className).toContain('btn-disconnect-all');
      expect(container.querySelector('.zero-device-wizard')).not.toBeNull();
      expect(container.textContent).toContain('Aucun appareil Android détecté pour le moment.');

      const win = window as unknown as {
        updateMultiDevices?: (list: unknown[]) => void;
        updateSavedDevices?: (list: unknown[]) => void;
        updateAccountAliases?: (aliases: Record<string, string>) => void;
        _isEditingDeviceName?: boolean;
      };

      // Populate saved devices + multi-device snapshot (USB 3.0 + Wi-Fi) with all profile states
      act(() => {
        win.updateSavedDevices?.([
          {
            id: '192.168.1.90:5555',
            name: 'Tab Salon',
            model: 'SM-T220',
            ip: '192.168.1.90',
            port: 5555,
            connection_type: 'Wi-Fi',
            last_seen: 1700000000,
            auto_connect: false,
          },
        ]);
        win.updateMultiDevices?.([
          {
            serial: 'USB_TAB_1',
            model: 'Galaxy Tab S9',
            custom_name: '',
            manufacturer: 'Samsung',
            form_factor: 'tablet',
            connection_type: 'USB 3.0',
            usb_speed: 'USB 3.0',
            is_connected: true,
            is_mirror_active: false,
            is_paused: false,
            battery_percent: 88,
            temperature_c: 33.2,
            latency_ms: 3,
            accounts: [
              {
                slot: 1,
                user_id: 0,
                display_name: 'Compte 1',
                kind_desc: 'Principal',
                color_hex: '#00F5D4',
                state: 'Ready',
                status_badge: 'Prêt',
                can_auto_install: false,
                action_type: 'launch',
                is_running: true,
              },
              {
                slot: 2,
                user_id: 10,
                display_name: 'Compte 2',
                kind_desc: 'Island',
                color_hex: '#10B981',
                state: 'NeedInstall',
                status_badge: 'À configurer',
                can_auto_install: true,
                action_type: 'install',
                is_running: false,
              },
              {
                slot: 3,
                user_id: 13,
                display_name: 'Compte 3',
                kind_desc: 'Dual App',
                color_hex: '#F59E0B',
                state: 'ProfileMissing',
                status_badge: 'À créer',
                can_auto_install: false,
                action_type: 'guide_dual',
                is_running: false,
              },
              {
                slot: 4,
                user_id: 150,
                display_name: 'Compte 4',
                kind_desc: 'Dossier Sécurisé',
                color_hex: '#38BDF8',
                state: 'ProfileMissing',
                status_badge: 'À créer',
                can_auto_install: false,
                action_type: 'guide_secure',
                is_running: false,
              },
            ],
          },
          {
            serial: '192.168.1.44:5555',
            model: 'Pixel Tablet',
            custom_name: '',
            manufacturer: 'Google',
            form_factor: 'tablet',
            connection_type: null as unknown as string,
            is_connected: true,
            is_mirror_active: true,
            is_paused: false,
            battery_percent: 72,
            temperature_c: 35.0,
            latency_ms: 14,
            accounts: [
              {
                slot: 1,
                user_id: 0,
                display_name: "Iop d'Epée",
                kind_desc: 'Principal',
                color_hex: '#00F5D4',
                state: 'Ready',
                status_badge: 'Prêt',
                can_auto_install: false,
                action_type: 'launch',
                is_running: false,
              },
            ],
          },
        ]);
      });

      // Scroll / shrink layout classes
      const bento = container.querySelector('.device-group-bento') as HTMLElement;
      expect(bento).not.toBeNull();
      expect(bento.className).toContain('shrink-0');
      expect(bento.getAttribute('data-original-name')).toBe('Galaxy Tab S9');
      const scrollContainer = bento.parentElement as HTMLElement;
      expect(scrollContainer.className).toContain('flex-1');
      expect(scrollContainer.className).toContain('min-h-0');
      expect(scrollContainer.className).toContain('overflow-y-auto');

      // Device header, actions, USB 3.0, Wi-Fi ADB, saved secondary card
      expect(container.querySelector('.device-group-top-row')).not.toBeNull();
      expect(container.querySelector('.device-group-actions-row')).not.toBeNull();
      expect(container.querySelector('.device-status-badge.device-status-connected')).not.toBeNull();
      expect(container.querySelectorAll('.device-vital-badge').length).toBeGreaterThanOrEqual(3);
      expect(container.textContent).toContain('USB 3.0');
      expect(container.textContent).toContain('Wi-Fi ADB');
      expect(container.textContent).toContain('Lancer tous');
      expect(container.querySelector('.saved-devices-secondary-card')).not.toBeNull();
      expect(container.querySelector('.btn-auto-device-pill')).not.toBeNull();
      expect(container.querySelector('.btn-device-mirror-action.btn-device-mirror-quick')).not.toBeNull();
      expect(container.querySelector('.btn-device-disconnect')).not.toBeNull();
      expect(container.querySelector('.btn-remove-device')).not.toBeNull();

      // Remove device modal
      fireEvent.click(container.querySelector('.btn-remove-device') as HTMLButtonElement);
      expect(container.querySelector('#remove-device-modal')).not.toBeNull();
      fireEvent.keyDown(window, { key: 'Escape' });

      // Collapse button toggles aria-expanded
      const collapseBtn = container.querySelector('.btn-device-collapse') as HTMLButtonElement;
      expect(collapseBtn.getAttribute('aria-expanded')).toBe('true');
      fireEvent.click(collapseBtn);
      expect(collapseBtn.getAttribute('aria-expanded')).toBe('false');
      fireEvent.click(collapseBtn);

      // Account cards: native profile tiles, badges, launch buttons, data attributes, restart SVG
      expect(container.querySelector('.tile-principal')).not.toBeNull();
      expect(container.querySelector('.tile-island')).not.toBeNull();
      expect(container.querySelector('.tile-dual')).not.toBeNull();
      expect(container.querySelector('.tile-secure')).not.toBeNull();
      expect(container.querySelector('.tile-clone')).toBeNull();
      expect(container.querySelector('#badge-user-0.running')).not.toBeNull();
      expect(container.querySelector('#acc-title-0')).not.toBeNull();
      expect(container.querySelector('#acc-title-10')).not.toBeNull();
      expect(container.querySelector('#acc-title-13')).not.toBeNull();
      expect(container.querySelector('.acc-title-wrapper')).not.toBeNull();

      const launchBtn0 = container.querySelector('#btn-launch-0') as HTMLButtonElement;
      expect(launchBtn0).not.toBeNull();
      expect(launchBtn0.className).toContain('btn-card-launch');
      expect(launchBtn0.className).toContain('launch-account');
      expect(launchBtn0.getAttribute('data-user-id')).toBe('0');
      expect(launchBtn0.getAttribute('data-action')).toBe('launch_account');

      const restartBtn = container.querySelector('.btn-restart') as HTMLButtonElement;
      expect(restartBtn).not.toBeNull();
      expect(restartBtn.querySelector('svg')).not.toBeNull();

      // Pencil icon MUST be SVG and zero pencil emoji in rendered DOM
      const accPencil = container.querySelector('.acc-edit-icon');
      const devPencil = container.querySelector('.device-edit-pencil');
      expect(accPencil?.querySelector('svg')).not.toBeNull();
      expect(devPencil?.querySelector('svg')).not.toBeNull();
      expect(container.innerHTML).not.toContain('✏️');

      // NeedInstall & ProfileMissing actions
      const installGoldBtn = container.querySelector('.auto-install-gold') as HTMLButtonElement;
      expect(installGoldBtn).not.toBeNull();
      spy.posted.length = 0;
      fireEvent.click(installGoldBtn);
      expect(spy.posted.some((p) => p.action === 'install_account' && p.user_id === 10)).toBe(true);

      const dualGuideBtn = container.querySelector('.tile-dual button') as HTMLButtonElement;
      const configureDualBtn = Array.from(
        container.querySelectorAll('.tile-dual button'),
      ).find((b) => b.textContent?.includes('Configurer (Guide)')) as HTMLButtonElement;
      expect(dualGuideBtn).not.toBeNull();
      expect(configureDualBtn).toBeDefined();
      fireEvent.click(configureDualBtn);
      expect(container.querySelector('#account-guide-modal')).not.toBeNull();
      expect(container.querySelector('#guide-tab-dual')?.getAttribute('aria-selected')).toBe('true');
      fireEvent.keyDown(window, { key: 'Escape' });

      // Cross-device drag-and-drop isolation: dragging a card from device 1 onto device 2 does NOT reorder
      const cardDev1 = container.querySelector('#btn-launch-0')?.closest('.account-card') as HTMLElement;
      const cardDev2 = container.querySelector('#btn-launch-0-1')?.closest('.account-card') as HTMLElement;
      expect(cardDev1).not.toBeNull();
      expect(cardDev2).not.toBeNull();
      spy.posted.length = 0;
      fireEvent.dragStart(cardDev1);
      fireEvent.dragOver(cardDev2);
      fireEvent.drop(cardDev2);
      expect(spy.posted.some((p) => p.action === 'save_account_order')).toBe(false);

      // Per-device disconnect & Disconnect All buttons emit proper IPC actions
      spy.posted.length = 0;
      fireEvent.click(container.querySelector('.btn-device-disconnect') as HTMLButtonElement);
      expect(spy.posted.some((p) => p.action === 'disconnect_device')).toBe(true);
      spy.posted.length = 0;
      fireEvent.click(container.querySelector('#btn-disconnect-all') as HTMLButtonElement);
      expect(spy.posted).toContainEqual({ action: 'disconnect_all_devices' });

      // Inline account alias editing with apostrophe safety
      fireEvent.click(container.querySelector('#acc-title-0') as HTMLButtonElement);
      const aliasInput = container.querySelector('#acc-title-0') as HTMLInputElement;
      expect(aliasInput.tagName).toBe('INPUT');
      spy.posted.length = 0;
      fireEvent.change(aliasInput, { target: { value: "Cra \"Flèche\" d'Or" } });
      fireEvent.keyDown(aliasInput, { key: 'Enter' });
      expect(spy.posted).toContainEqual({
        action: 'save_account_alias',
        user_id: 0,
        alias: "Cra \"Flèche\" d'Or",
        name: "Cra \"Flèche\" d'Or",
        device_serial: 'USB_TAB_1',
        serial: 'USB_TAB_1',
      });

      // Apostrophe-safe launch & restart payloads on second device
      act(() => {
        win.updateAccountAliases?.({ '192.168.1.44:5555:0': "Maître d'Armes" });
      });
      const dev2LaunchBtn = container.querySelector('#btn-launch-0-1') as HTMLButtonElement;
      expect(dev2LaunchBtn).not.toBeNull();
      spy.posted.length = 0;
      fireEvent.click(dev2LaunchBtn);
      expect(spy.posted).toContainEqual({
        action: 'launch_account',
        user_id: 0,
        name: "Maître d'Armes",
        slot: 2,
        device_serial: '192.168.1.44:5555',
        serial: '192.168.1.44:5555',
      });

      // _isEditingDeviceName guard prevents wipe while renaming
      const deviceTitleBtn = container.querySelector('.device-name-title') as HTMLButtonElement;
      fireEvent.click(deviceTitleBtn);
      expect(win._isEditingDeviceName).toBe(true);
      act(() => {
        win.updateMultiDevices?.([
          {
            serial: 'USB_TAB_1',
            model: 'Galaxy Tab S9',
            custom_name: 'RemoteOverwrite',
            manufacturer: 'Samsung',
            form_factor: 'tablet',
            connection_type: 'USB 3.0',
            is_connected: true,
            is_mirror_active: false,
            is_paused: false,
            battery_percent: 87,
            temperature_c: 33.0,
            latency_ms: 3,
            accounts: [],
          },
        ]);
      });
      expect(container.querySelector('input.device-name-title')).not.toBeNull();
      fireEvent.keyDown(container.querySelector('input.device-name-title') as HTMLInputElement, {
        key: 'Escape',
      });
      expect(win._isEditingDeviceName).toBe(false);

      // Forbidden legacy strings must never appear
      const fullText = container.textContent || '';
      for (const bad of [
        'Ultra Performance',
        'Éco Matériel',
        'Purger Cache',
        'Distance Caméra',
        'Buffer 40ms',
        '60 FPS • 8 Mbps',
        'Menu Éteindre / Reboot',
        'Tab S10',
        '🔄 Relancer',
        'AMOLED',
      ]) {
        expect(fullText).not.toContain(bad);
      }
      expect(container.querySelector('#btn-persistence-maint')).toBeNull();
      expect(container.querySelector('#btn-auto-max-maint')).toBeNull();
      expect(container.querySelector('#btn-reset-maint')).toBeNull();
      expect(container.querySelector('.mode-tablet4_3')).toBeNull();
    } finally {
      spy.restore();
    }
  });

  it('renders Team Hub, Settings tabs, mouse hint box visibility, and modals in beginner order', () => {
    const spy = installIpcSpy();
    try {
      const { container } = render(<App />);
      const win = window as unknown as {
        updateMultiDevices?: (list: unknown[]) => void;
        updateMouseInfo?: (m: unknown) => void;
        updateLanScanResults?: (list: unknown[], scanning?: boolean) => void;
        updateQrPairing?: (d: unknown) => void;
        updateQrPairingStatus?: (s: string) => void;
        updateTeamsList?: (list: unknown[]) => void;
        updateActiveTeamId?: (id: string) => void;
        updateAlmanaxData?: (days: unknown[]) => void;
        appendLog?: (msg: string) => void;
        toggleLogs?: (force?: boolean) => void;
      };

      act(() => {
        win.updateMultiDevices?.([
          {
            serial: 'TAB_MAIN',
            model: 'Galaxy Tab S9',
            custom_name: '',
            manufacturer: 'Samsung',
            form_factor: 'tablet',
            connection_type: 'USB 3.0',
            is_connected: true,
            is_mirror_active: false,
            is_paused: false,
            battery_percent: 85,
            temperature_c: 32.0,
            latency_ms: 4,
            accounts: [
              {
                slot: 1,
                user_id: 0,
                display_name: 'Compte 1',
                kind_desc: 'Principal',
                color_hex: '#00F5D4',
                state: 'Ready',
                status_badge: 'Prêt',
                can_auto_install: false,
                action_type: 'launch',
              },
            ],
          },
        ]);
      });

      // Team Hub DOM elements
      expect(container.querySelector('#team-pills-container')).not.toBeNull();
      expect(container.querySelector('#btn-edit-active-team')).not.toBeNull();
      expect(container.querySelector('#btn-create-new-team')).not.toBeNull();
      expect(container.querySelector('#team-active-display-name')).not.toBeNull();
      expect(container.querySelector('#team-active-count-badge')).not.toBeNull();
      expect(container.querySelector('#team-members-container.team-device-sections-container')).not.toBeNull();
      expect(container.querySelector('.team-device-section')).not.toBeNull();
      expect(container.querySelector('.team-device-section-header')).not.toBeNull();
      expect(container.querySelector('.team-device-accounts-grid')).not.toBeNull();
      expect(container.querySelector('#btn-restart-team')).not.toBeNull();
      expect(container.querySelector('#btn-stop-all')).not.toBeNull();
      expect(container.querySelector('#btn-mirror.btn-mirror')).not.toBeNull();
      expect(container.querySelector('#btn-take-screenshot')).not.toBeNull();
      expect(container.querySelector('#btn-toggle-recording')).not.toBeNull();
      expect(container.querySelector('#btn-choose-capture-dir')).not.toBeNull();

      const launchAllBtn = container.querySelector('#btn-launch-all.hero-cta.launch-all') as HTMLButtonElement;
      expect(launchAllBtn).not.toBeNull();
      expect(launchAllBtn.getAttribute('data-action')).toBe('launch_all');
      expect(container.querySelector('#btn-launch-team-label')?.textContent).toContain('Lancer Tous les Comptes');

      // Team modal & Delete team modal
      fireEvent.click(container.querySelector('#btn-create-new-team') as HTMLButtonElement);
      expect(container.querySelector('#team-modal')).not.toBeNull();
      expect(container.querySelector('#team-input-name')).not.toBeNull();
      expect(container.querySelector('#team-input-icon')).not.toBeNull();
      expect(container.querySelector('#team-modal-devices-list')).not.toBeNull();
      fireEvent.keyDown(window, { key: 'Escape' });

      act(() => {
        win.updateTeamsList?.([
          {
            id: 'team_custom_1',
            name: 'Team Donjon',
            icon: 'sword',
            members: [{ device_serial: 'TAB_MAIN', user_id: 0, slot: 1, account_name: 'Compte 1' }],
          },
        ]);
        win.updateActiveTeamId?.('team_custom_1');
      });
      expect(container.querySelector('#team-active-display-name')?.textContent).toContain('Team Donjon');
      const delTeamBtn = Array.from(container.querySelectorAll('button')).find(
        (b) => b.textContent?.trim() === 'Supprimer',
      ) as HTMLButtonElement;
      expect(delTeamBtn).toBeDefined();
      fireEvent.click(delTeamBtn);
      expect(container.querySelector('#delete-team-modal')).not.toBeNull();
      expect(container.querySelector('#delete-team-preview-card')).not.toBeNull();
      expect(container.querySelector('#delete-team-preview-name')?.textContent).toContain('Team Donjon');
      fireEvent.keyDown(window, { key: 'Escape' });

      // Settings Header & Right Tabs Bar
      expect(container.querySelector('#select-target-device')).not.toBeNull();
      expect(container.querySelector('#chk-apply-all-devices')).not.toBeNull();
      expect(container.querySelector('#select-custom-preset')).not.toBeNull();
      expect(container.querySelector('#btn-delete-preset')).not.toBeNull();
      const savePresetBtn = Array.from(container.querySelectorAll('button')).find(
        (b) => b.textContent?.trim() === 'Sauver',
      ) as HTMLButtonElement;
      fireEvent.click(savePresetBtn);
      expect(container.querySelector('#save-preset-modal')).not.toBeNull();
      fireEvent.keyDown(window, { key: 'Escape' });

      const tabsBar = container.querySelector('.right-tabs-bar');
      expect(tabsBar).not.toBeNull();
      expect(container.querySelector('#tab-btn-quality')?.textContent).toContain('Qualité');
      expect(container.querySelector('#tab-btn-screen')?.textContent).toContain('Format');
      expect(container.querySelector('#tab-btn-maintenance')?.textContent).toContain('Système');
      expect(container.querySelector('#tab-btn-almanax')?.textContent).toContain('Almanax');
      expect(container.querySelector('#tab-btn-daily')?.textContent).toContain('Tâches');

      // Quality Tab
      const qTab = container.querySelector('#right-tab-quality');
      expect(qTab?.querySelector('#codec-h264')?.textContent).toContain('H.264 (AVC)');
      expect(qTab?.querySelector('#codec-h264')?.textContent).toContain('Latence minimale (Recommandé)');
      expect(qTab?.querySelector('#codec-h265')?.textContent).toContain('H.265 (HEVC)');
      expect(qTab?.querySelector('#codec-h265')?.textContent).toContain('Haute Compression');
      expect(qTab?.querySelector('#codec-av1')).not.toBeNull();
      expect(qTab?.textContent).toContain('120 FPS');
      expect(qTab?.textContent).toContain('Écrans 120Hz / 144Hz');
      expect(qTab?.textContent).toContain('Performance');
      expect(qTab?.textContent).toContain('60 FPS · 6 Mbps · H.264 · Latence minimale');
      expect(qTab?.textContent).toContain('Équilibré');
      expect(qTab?.textContent).toContain('45 FPS · 4 Mbps · H.264');
      expect(qTab?.textContent).toContain('Mode Éco');
      expect(qTab?.textContent).toContain('30 FPS · 3 Mbps · H.264');

      // Format Tab
      fireEvent.click(container.querySelector('#tab-btn-screen') as HTMLButtonElement);
      const sTab = container.querySelector('#right-tab-screen');
      expect(sTab?.querySelector('.mode-tablet2k')).not.toBeNull();
      expect(sTab?.querySelector('.mode-tablet1080p')).not.toBeNull();
      expect(sTab?.querySelector('.mode-phone900p')).not.toBeNull();
      expect(sTab?.querySelector('.mode-phone720p')).not.toBeNull();
      expect(sTab?.querySelector('#btn-toggle-persistence')).not.toBeNull();
      expect(sTab?.querySelector('#persistence-toggle-badge')).not.toBeNull();
      expect(sTab?.querySelector('#persistence-header-status')).not.toBeNull();
      expect(sTab?.querySelector('#btn-toggle-auto-maximize')).not.toBeNull();
      expect(sTab?.querySelector('#auto-max-badge')).not.toBeNull();
      expect(sTab?.querySelector('#btn-auto-tile-focus')).not.toBeNull();
      expect(sTab?.querySelector('#btn-reset-placements')).not.toBeNull();
      spy.posted.length = 0;
      fireEvent.click(sTab?.querySelector('#btn-auto-tile-grid') as HTMLButtonElement);
      expect(spy.posted).toContainEqual({ action: 'tile_windows', mode: 'grid' });

      // System Tab + Mouse Hint Box hidden -> visible
      fireEvent.click(container.querySelector('#tab-btn-maintenance') as HTMLButtonElement);
      const mTab = container.querySelector('#right-tab-maintenance');
      const mouseBox = mTab?.querySelector('#mouse-hint-box') as HTMLElement;
      expect(mouseBox).not.toBeNull();
      expect(mouseBox.style.display).toBe('none');
      act(() => {
        win.updateMouseInfo?.({ is_connected: true, name: 'Logitech G305', has_side_buttons: true });
      });
      expect(mouseBox.style.display).not.toBe('none');
      expect(mouseBox.textContent).toContain('Logitech G305');

      expect(mTab?.querySelector('#btn-toggle-auto-rotation')).not.toBeNull();
      expect(mTab?.querySelector('#btn-rotate-landscape')).not.toBeNull();
      expect(mTab?.querySelector('#btn-rotate-portrait')).not.toBeNull();
      expect(mTab?.querySelector('#btn-screen-toggle')).not.toBeNull();
      expect(mTab?.querySelector('#btn-battery-protect')).not.toBeNull();
      expect(mTab?.querySelector('#btn-toggle-physical-keyboard')).not.toBeNull();
      expect(mTab?.querySelector('#physical-keyboard-badge')).not.toBeNull();
      expect(mTab?.querySelector('#btn-toggle-fps-throttling')).not.toBeNull();
      expect(mTab?.querySelector('#btn-mute')).not.toBeNull();
      expect(mTab?.querySelector('#btn-mirror-maint')).not.toBeNull();
      expect(mTab?.querySelector('#btn-power-button')?.textContent).toContain('Bouton Power');
      expect(mTab?.querySelector('#btn-purge-cache')?.textContent).toContain('Vider le Cache');
      expect(mTab?.querySelector('#btn-reset-adb')).not.toBeNull();
      expect(mTab?.querySelector('#cycle-hotkey-display')).not.toBeNull();
      expect(mTab?.querySelector('#btn-rebind-cycle')).not.toBeNull();
      expect(mTab?.querySelector('#slot-card-1')).not.toBeNull();
      expect(mTab?.querySelector('#slot-1-key-display')?.textContent).toBe('F1');

      // Wi-Fi Modal beginner tab order + LAN scan + QR SVG
      fireEvent.click(container.querySelector('#btn-header-wifi') as HTMLButtonElement);
      const wifiModal = container.querySelector('#wifi-connect-modal') as HTMLElement;
      expect(wifiModal).not.toBeNull();
      const qrTabBtn = wifiModal.querySelector('#btn-wifi-tab-qr') as HTMLElement;
      const usbTabBtn = wifiModal.querySelector('#btn-wifi-tab-usb') as HTMLElement;
      const manTabBtn = wifiModal.querySelector('#btn-wifi-tab-manual') as HTMLElement;
      expect(qrTabBtn.textContent).toContain('1. QR Code');
      expect(usbTabBtn.textContent).toContain('2. Câble USB');
      expect(manTabBtn.textContent).toContain('3. Code à 6 chiffres');
      expect(
        Boolean(qrTabBtn.compareDocumentPosition(usbTabBtn) & Node.DOCUMENT_POSITION_FOLLOWING),
      ).toBe(true);
      expect(
        Boolean(usbTabBtn.compareDocumentPosition(manTabBtn) & Node.DOCUMENT_POSITION_FOLLOWING),
      ).toBe(true);
      expect(wifiModal.querySelector('#wifi-qr-svg-container')).not.toBeNull();
      expect(wifiModal.querySelector('#modal-saved-devices-section')).not.toBeNull();

      act(() => {
        win.updateQrPairing?.({ svg: '<svg><rect width="10" height="10"/></svg>', payload: 'WIFI:T:ADB;S:dtsync-1;P:123456;;' });
        win.updateQrPairingStatus?.('success');
      });
      expect(wifiModal.querySelector('#wifi-qr-svg-container img')).not.toBeNull();

      fireEvent.click(usbTabBtn);
      expect(wifiModal.querySelector('#usb-debug-test-banner')).not.toBeNull();
      expect(wifiModal.querySelector('#btn-test-usb-debug')).not.toBeNull();
      expect(wifiModal.querySelector('#btn-enable-wifi-usb-modal')).not.toBeNull();
      expect(wifiModal.querySelector('#wifi-scan-section')).not.toBeNull();
      expect(wifiModal.querySelector('#btn-scan-lan')).not.toBeNull();
      expect(wifiModal.querySelector('#lan-devices-container')).not.toBeNull();
      act(() => {
        win.updateLanScanResults?.(
          [{ ip: '192.168.1.77', adb_port: 5555, mdns_name: 'Galaxy Tab', latency_ms: 4 }],
          false,
        );
      });
      expect(wifiModal.querySelector('#lan-devices-container')?.textContent).toContain('192.168.1.77:5555');

      fireEvent.click(manTabBtn);
      expect(wifiModal.textContent).toContain('Comment obtenir le code');
      expect(wifiModal.querySelector('#wifi-pair-ip')).not.toBeNull();
      expect(wifiModal.querySelector('#wifi-pair-port')).not.toBeNull();
      expect(wifiModal.querySelector('#wifi-pair-code')).not.toBeNull();
      fireEvent.keyDown(window, { key: 'Escape' });

      // USB Guide modal brand tabs (expand tutorial when device is already connected)
      fireEvent.click(container.querySelector('#btn-open-usb-guide') as HTMLButtonElement);
      const usbModal = container.querySelector('#usb-guide-modal') as HTMLElement;
      expect(usbModal).not.toBeNull();
      const showTutoBtn = Array.from(usbModal.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Tutoriel') || b.textContent?.includes('tuto'),
      ) as HTMLButtonElement;
      if (showTutoBtn && !usbModal.querySelector('#btn-guide-samsung')) {
        fireEvent.click(showTutoBtn);
      }
      expect(usbModal.querySelector('#btn-guide-samsung')).not.toBeNull();
      expect(usbModal.querySelector('#btn-guide-xiaomi')).not.toBeNull();
      expect(usbModal.querySelector('#btn-guide-pixel')).not.toBeNull();
      expect(usbModal.querySelector('#btn-guide-honor')).not.toBeNull();
      fireEvent.click(usbModal.querySelector('#btn-guide-xiaomi') as HTMLButtonElement);
      fireEvent.keyDown(window, { key: 'Escape' });

      // Account guide modal
      fireEvent.click(container.querySelector('#btn-open-account-guide') as HTMLButtonElement);
      const accGuideModal = container.querySelector('#account-guide-modal') as HTMLElement;
      expect(accGuideModal).not.toBeNull();
      expect(accGuideModal.querySelector('#account-guide-tabs')).not.toBeNull();
      expect(accGuideModal.textContent).toContain('Island');
      fireEvent.keyDown(window, { key: 'Escape' });

      // Almanax tab & detail modal
      act(() => {
        win.updateAlmanaxData?.([
          {
            date: '2026-12-06',
            day_offset: 0,
            day_label: "Aujourd'hui",
            meryde_name: 'Meryde Test',
            meryde_desc: 'Desc',
            bonus_title: 'XP',
            bonus_desc: '+50%',
            quest_name: 'Q1',
            item_name: 'Bois de Frêne',
            item_quantity: 10,
            item_icon_url: 'https://example.com/wood.png',
          },
        ]);
      });
      fireEvent.click(container.querySelector('#tab-btn-almanax') as HTMLButtonElement);
      expect(container.querySelector('#right-tab-almanax')).not.toBeNull();
      expect(container.querySelector('#almanax-today-card')).not.toBeNull();
      expect(container.querySelector('#almanax-today-img')).not.toBeNull();
      expect(container.querySelector('#almanax-today-qty')).not.toBeNull();
      expect(container.querySelector('#almanax-today-item')?.textContent).toContain('Bois de Frêne');
      expect(container.querySelector('#almanax-forecast-container')).not.toBeNull();
      expect(container.querySelector('#btn-refresh-almanax')).not.toBeNull();
      fireEvent.click(container.querySelector('#almanax-today-card') as HTMLButtonElement);
      expect(container.querySelector('#almanax-detail-modal')).not.toBeNull();
      fireEvent.keyDown(window, { key: 'Escape' });

      // Daily tab
      fireEvent.click(container.querySelector('#tab-btn-daily') as HTMLButtonElement);
      const dailyList = container.querySelector('#daily-planner-list');
      expect(dailyList).not.toBeNull();
      expect(dailyList?.textContent).toContain('Almanax');
      expect(dailyList?.textContent).toContain('Dopeuls');

      // Footer log drawer + resizer + INITIATIVE tag
      act(() => {
        win.toggleLogs?.(true);
        win.appendLog?.('[INITIATIVE] Ordre mis à jour');
      });
      expect(container.querySelector('#footer-resizer')).not.toBeNull();
      expect(container.querySelector('.footer-resizer-handle')).not.toBeNull();
      expect(container.querySelector('#log-drawer')?.className).toContain('open');
      expect(container.querySelector('#btn-copy-logs')).not.toBeNull();
      expect(container.querySelector('.tag-initiative')?.textContent).toBe('INITIATIVE');
    } finally {
      spy.restore();
    }
  });

  it('exercises all window.* bridge callbacks and storage fallbacks cleanly', () => {
    const spy = installIpcSpy();
    try {
      const { container } = render(<App />);
      const win = window as unknown as Record<string, ((...args: unknown[]) => void) | undefined>;

      const bridgeNames = [
        'updateMirrorState',
        'updateLayoutPersistence',
        'updateAutoMaximize',
        'updateTabletScreenState',
        'updateWifiState',
        'updateBatteryProtectState',
        'updateMuteState',
        'updateAutoRotationState',
        'updateMultiDevices',
        'updateCustomPresets',
        'updateLanScanResults',
        'updateQrPairing',
        'updateQrPairingStatus',
        'updateTeamsList',
        'updateActiveTeamId',
        'updateAlmanaxData',
        'updateAccountsDetected',
        'initAppSettings',
        'appendLog',
        'toggleLogs',
      ];
      for (const fn of bridgeNames) {
        expect(typeof win[fn]).toBe('function');
      }

      act(() => {
        win.initAppSettings?.({
          dtsync_layout_persistence: 'false',
          dtsync_auto_maximize: 'true',
          dtsync_physical_keyboard: 'false',
        });
        win.updateMirrorState?.(true);
        win.updateLayoutPersistence?.(true);
        win.updateAutoMaximize?.(false);
        win.updateTabletScreenState?.(true);
        win.updateWifiState?.(true);
        win.updateBatteryProtectState?.(true);
        win.updateMuteState?.(true);
        win.updateAutoRotationState?.(false);
        win.updateCustomPresets?.({ Donjon4: { preset: 'perf', codec: 'h264', mode: 'tablet1080p', zoom: 'normal' } });
        win.updateAccountsDetected?.([
          {
            slot: 1,
            user_id: 0,
            display_name: 'Compte 1',
            kind_desc: 'Principal',
            color_hex: '#00F5D4',
            state: 'Ready',
            status_badge: 'Prêt',
            can_auto_install: false,
            action_type: 'launch',
          },
        ]);
      });

      // Mirror active state propagated to TeamComposer + System tab
      expect(container.querySelector('#btn-mirror')?.className).toContain('active');
      expect(container.querySelector('#btn-header-wifi')?.textContent).toContain('Wi-Fi connecté');
      expect(container.querySelector('#btn-header-screen-off')).not.toBeNull();
      expect(container.querySelector('#select-custom-preset')?.textContent).toContain('Donjon4');

      fireEvent.click(container.querySelector('#tab-btn-screen') as HTMLButtonElement);
      expect(container.querySelector('#persistence-toggle-badge')?.textContent).toBe('ON');
      expect(container.querySelector('#auto-max-badge')?.textContent).toBe('OFF');

      fireEvent.click(container.querySelector('#tab-btn-maintenance') as HTMLButtonElement);
      expect(container.querySelector('#btn-mirror-maint')?.className).toContain('active');
      expect(container.querySelector('#btn-battery-protect')?.getAttribute('aria-checked')).toBe('true');
      expect(container.querySelector('#btn-mute')?.getAttribute('aria-checked')).toBe('true');
      expect(container.querySelector('#btn-toggle-auto-rotation')?.getAttribute('aria-checked')).toBe('false');
      expect(container.querySelector('#physical-keyboard-badge')?.textContent).toBe('OFF');

      // Test window.ipc.postMessage primary path as well
      const ipcSpy = vi.fn();
      (window as unknown as { ipc?: { postMessage: (s: string) => void } }).ipc = {
        postMessage: ipcSpy,
      };
      fireEvent.click(container.querySelector('#btn-power-button') as HTMLButtonElement);
      expect(ipcSpy).toHaveBeenCalledWith(
        JSON.stringify({ action: 'toggle_power_button', apply_all: true }),
      );
    } finally {
      spy.restore();
    }
  });
});
