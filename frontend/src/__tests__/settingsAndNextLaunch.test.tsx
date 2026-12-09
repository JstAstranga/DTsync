import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render } from '@testing-library/react';
import App from '../App';
import { I18N } from '../i18n/translations';
import { parseLogEntry } from '../hooks/logParser';
import { translateLogMessage } from '../i18n/logTranslator';
import {
  cleanupDtsyncTestEnvironment,
  getWindowBridge,
  installIpcSpy,
  makeAccount,
  makeAlmanaxDay,
  makeDevice,
} from './testUtils';

afterEach(() => {
  vi.useRealTimers();
  cleanupDtsyncTestEnvironment();
});

describe('Settings Tabs, Live Controls & Wave 4 Next-Launch Indicators', () => {
  it('supports AV1 + Audio Focus controls, Mini-HUD toggle, Almanax 30d filter, manual timers, and ambre-nuit theme', () => {
    const { container } = render(<App />);

    // 1. ambre-nuit theme
    const themeSelect = container.querySelector('#header-theme-select') as HTMLSelectElement;
    fireEvent.change(themeSelect, { target: { value: 'ambre-nuit' } });
    expect(document.documentElement.getAttribute('data-theme')).toBe('ambre-nuit');

    // 2. AV1, auto USB/Wi-Fi profile & Comfort stream switches + ? help tips in Quality tab
    expect(container.querySelector('#codec-av1')).not.toBeNull();
    expect(container.querySelector('#btn-toggle-auto-codec')).not.toBeNull();
    expect(container.querySelector('#btn-toggle-low-latency-idr')).not.toBeNull();
    expect(container.querySelector('#btn-toggle-render-d3d11')).not.toBeNull();
    const av1HelpBtn = container.querySelector('#help-tip-codec-av1') as HTMLElement;
    expect(av1HelpBtn).not.toBeNull();
    fireEvent.click(av1HelpBtn);
    expect(container.querySelector('#codec-help-banner')?.textContent).toContain('AV1');

    // 3. System tab: minimize-to-tray, keep-game-on-close, and Audio Focus controls
    fireEvent.click(container.querySelector('#tab-btn-maintenance') as HTMLButtonElement);
    expect(container.querySelector('#btn-toggle-minimize-to-tray')).not.toBeNull();
    expect(container.querySelector('#btn-toggle-keep-game-on-close')).not.toBeNull();
    const audioSelect = container.querySelector('#select-audio-focus-mode') as HTMLSelectElement;
    expect(audioSelect).not.toBeNull();
    fireEvent.change(audioSelect, { target: { value: 'active_only' } });
    expect(container.querySelector('#btn-duck-12')).not.toBeNull();
    expect(container.querySelector('#btn-duck-mute')).not.toBeNull();
    expect(container.querySelector('#btn-toggle-mirror-audio-dup')).not.toBeNull();
    expect(container.querySelector('#btn-toggle-gamepad-uhid')).not.toBeNull();

    // Format tab: Win11 colored borders + Miroir Pro controls
    fireEvent.click(container.querySelector('#tab-btn-screen') as HTMLButtonElement);
    expect(container.querySelector('#btn-toggle-win11-borders')).not.toBeNull();
    expect(container.querySelector('#select-mirror-orientation')).not.toBeNull();
    expect(container.querySelector('#input-mirror-crop')).not.toBeNull();

    // 4. Mini-HUD toggle & window.updateActiveWindows
    const win = getWindowBridge();
    act(() => {
      win.updateActiveWindows?.([
        { hwnd: 101, title: 'DTSync - Compte 1 (F1)', slot: 1, is_mirror: false, pid: 10, is_foreground: true, is_pip: false },
      ]);
    });
    fireEvent.click(container.querySelector('#btn-toggle-mini-hud') as HTMLButtonElement);
    const hud = container.querySelector('#mini-hud-bar');
    expect(hud).not.toBeNull();
    expect(hud?.textContent).toContain('F1');
    fireEvent.click(container.querySelector('#btn-exit-mini-hud') as HTMLButtonElement);
    expect(container.querySelector('#mini-hud-bar')).toBeNull();

    // 5. Almanax 30d + profession tag filter
    act(() => {
      win.updateAlmanaxData?.([
        makeAlmanaxDay({
          date: '2026-11-27',
          day_offset: 0,
          day_label: "Aujourd'hui",
          meryde_name: 'M1',
          bonus_title: 'Récolte Alchimiste',
          bonus_desc: 'Bonus plantes',
          quest_name: 'Q1',
          item_name: 'Trèfle',
          item_quantity: 5,
          item_icon_url: 'https://example.com/1.png',
          tags: ['Alchimiste'],
        }),
        makeAlmanaxDay({
          date: '2026-11-28',
          day_offset: 1,
          day_label: 'Demain',
          meryde_name: 'M2',
          bonus_title: 'XP Combat',
          bonus_desc: 'XP +50%',
          quest_name: 'Q2',
          item_name: 'Laine',
          item_quantity: 2,
          item_icon_url: 'https://example.com/2.png',
          tags: ['XP'],
        }),
      ]);
    });
    fireEvent.click(container.querySelector('#tab-btn-almanax') as HTMLButtonElement);
    const searchInput = container.querySelector('#almanax-tab-search') as HTMLInputElement;
    fireEvent.change(searchInput, { target: { value: 'Laine' } });
    expect(container.querySelector('#almanax-forecast-container')?.textContent).toContain('Laine');
    const detailBtn = container.querySelector('#almanax-forecast-container button') as HTMLButtonElement;
    fireEvent.click(detailBtn);
    const detailModal = container.querySelector('#almanax-detail-modal');
    expect(detailModal).not.toBeNull();
    expect(detailModal?.parentElement?.classList.contains('modal-backdrop')).toBe(true);
    fireEvent.keyDown(window, { key: 'Escape' });
    expect(container.querySelector('#almanax-detail-modal')).toBeNull();

    // 6. Manual timers in Daily tab
    fireEvent.click(container.querySelector('#tab-btn-daily') as HTMLButtonElement);
    expect(container.querySelector('#daily-timers-section')).not.toBeNull();
    expect(container.querySelector('#daily-timers-section')?.textContent).toContain('00:00 UTC');

    // 7. Selecting a device tab (S10 ultra) must target that exact device on Mirror toggle
    const spy = installIpcSpy();
    try {
      act(() => {
        win.updateMultiDevices?.([
          makeDevice({
            serial: 'USB_S10',
            model: 'S10 ultra',
            manufacturer: 'samsung',
            connection_type: 'USB',
            temperature_c: 32,
            latency_ms: 3,
            accounts: [],
          }),
          makeDevice({
            serial: '192.0.2.10:5555',
            model: 'SM T220',
            manufacturer: 'samsung',
            connection_type: 'Wi-Fi',
            battery_percent: 70,
            temperature_c: 33,
            latency_ms: 12,
            accounts: [],
          }),
        ]);
      });
      const s10Tab = Array.from(container.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('S10 ultra (USB)'),
      ) as HTMLButtonElement;
      expect(s10Tab).toBeDefined();
      fireEvent.click(s10Tab);
      expect(spy.posted).toContainEqual({
        action: 'set_active_device',
        device_serial: 'USB_S10',
        serial: 'USB_S10',
      });
      spy.posted.length = 0;
      fireEvent.click(container.querySelector('#btn-mirror') as HTMLButtonElement);
      expect(spy.posted).toContainEqual({
        action: 'toggle_mirror',
        device_serial: 'USB_S10',
        serial: 'USB_S10',
      });

      act(() => {
        win.appendLog?.(
          '[CODEC-AUTO] Cette tablette (SM-T220) ne supporte pas le codec H.265 (HEVC). Bascule automatique vers H.264...',
        );
      });
      const logDrawer = container.querySelector('#log-drawer');
      expect(logDrawer?.textContent).toContain('CODEC');
      expect(logDrawer?.textContent).toContain('ne supporte pas le codec H.265');

      spy.posted.length = 0;
      fireEvent.click(container.querySelector('#btn-lang-en') as HTMLButtonElement);
      expect(spy.posted).toContainEqual({
        action: 'save_app_setting',
        key: 'dtsync_lang',
        value: 'en',
      });
      expect(logDrawer?.textContent).toContain('does not support H.265 (HEVC) codec');

      act(() => {
        win.appendLog?.(
          '[SUCCESS] Dofus Touch lancé avec succès pour Compte 1 (com.ankama.dofustouch) sur affichage 113 !',
        );
      });
      expect(logDrawer?.textContent).toContain(
        'DOFUS Touch launched successfully for Account 1 (com.ankama.dofustouch) on display 113!',
      );

      fireEvent.click(container.querySelector('#btn-lang-es') as HTMLButtonElement);
      expect(logDrawer?.textContent).toContain('no admite el códec H.265 (HEVC)');
      expect(logDrawer?.textContent).toContain(
        'DOFUS Touch iniciado con éxito para Cuenta 1 (com.ankama.dofustouch) en pantalla 113.',
      );
    } finally {
      spy.restore();
    }
  });

  it('preserves dtsync_auto_maximize=false, battery protection across disconnected vitals, and filtered Almanax copy', async () => {
    const clipboardWrites: string[] = [];
    Object.defineProperty(navigator, 'clipboard', {
      value: {
        writeText: vi.fn((text: string) => {
          clipboardWrites.push(text);
          return Promise.resolve();
        }),
      },
      configurable: true,
    });

    const { container } = render(<App />);
    const win = getWindowBridge();

    act(() => {
      win.initAppSettings?.({
        dtsync_auto_maximize: 'false',
        dtsync_battery_protect: 'true',
      });
      win.updateVitals?.({
        battery_percent: null,
        is_charging: false,
        is_battery_protected_80: false,
        thermal_status: 'Normal',
        temperature_c: null,
        free_ram_gb: null,
        cpu_load_percent: null,
        gpu_load_percent: null,
        latency_ms: null,
        live_bandwidth_mbps: null,
      });
      win.updateAlmanaxData?.([
        makeAlmanaxDay({
          date: '2026-12-01',
          day_offset: 0,
          day_label: "Aujourd'hui",
          meryde_name: 'M0',
          bonus_title: 'Récolte Alchimiste',
          bonus_desc: '',
          quest_name: 'Q0',
          item_name: 'Sauge',
          item_quantity: 5,
          item_icon_url: 'https://example.com/0.png',
          tags: ['Alchimiste'],
        }),
        makeAlmanaxDay({
          date: '2026-12-02',
          day_offset: 1,
          day_label: 'Demain',
          meryde_name: 'M1',
          bonus_title: 'Bonus XP',
          bonus_desc: '',
          quest_name: 'Q1',
          item_name: 'Laine de Bouftou',
          item_quantity: 3,
          item_icon_url: 'https://example.com/1.png',
          tags: ['XP'],
        }),
      ]);
    });

    fireEvent.click(container.querySelector('#tab-btn-screen') as HTMLButtonElement);
    expect(container.querySelector('#btn-toggle-auto-maximize')?.getAttribute('aria-checked')).toBe(
      'false',
    );

    fireEvent.click(container.querySelector('#tab-btn-maintenance') as HTMLButtonElement);
    expect(container.querySelector('#btn-battery-protect')?.getAttribute('aria-checked')).toBe(
      'true',
    );

    fireEvent.click(container.querySelector('#tab-btn-almanax') as HTMLButtonElement);
    fireEvent.change(container.querySelector('#almanax-tab-search') as HTMLInputElement, {
      target: { value: 'Laine' },
    });
    await act(async () => {
      fireEvent.click(container.querySelector('#btn-copy-almanax-tab-list') as HTMLButtonElement);
    });
    expect(clipboardWrites.length).toBeGreaterThan(0);
    expect(clipboardWrites[clipboardWrites.length - 1]).toContain('Laine de Bouftou');
    expect(clipboardWrites[clipboardWrites.length - 1]).not.toContain('Sauge');
  });

  it('hydrates and toggles #btn-whitelist-battery switch with dtsync_battery_unrestricted persistence and IPC payload', () => {
    const spy = installIpcSpy();
    try {
      const { container } = render(<App />);

      fireEvent.click(container.querySelector('#tab-btn-maintenance') as HTMLButtonElement);
      const batterySwitch = container.querySelector('#btn-whitelist-battery') as HTMLButtonElement;
      expect(batterySwitch).not.toBeNull();
      expect(batterySwitch.getAttribute('role')).toBe('switch');
      expect(batterySwitch.getAttribute('aria-checked')).toBe('false');

      act(() => {
        getWindowBridge().initAppSettings?.({ dtsync_battery_unrestricted: 'true' });
      });
      expect(batterySwitch.getAttribute('aria-checked')).toBe('true');

      spy.posted.length = 0;
      fireEvent.click(batterySwitch);
      expect(batterySwitch.getAttribute('aria-checked')).toBe('false');
      expect(window.localStorage?.getItem('dtsync_battery_unrestricted')).toBe('false');
      expect(spy.posted).toContainEqual({
        action: 'set_battery_unrestricted',
        enabled: false,
        apply_all: true,
      });

      spy.posted.length = 0;
      fireEvent.click(batterySwitch);
      expect(batterySwitch.getAttribute('aria-checked')).toBe('true');
      expect(window.localStorage?.getItem('dtsync_battery_unrestricted')).toBe('true');
      expect(spy.posted).toContainEqual({
        action: 'set_battery_unrestricted',
        enabled: true,
        apply_all: true,
      });

      const helpBtn = container.querySelector('#help-tip-whitelist-battery') as HTMLButtonElement;
      expect(helpBtn).not.toBeNull();
      fireEvent.click(helpBtn);
      expect(container.querySelector('#help-box-whitelist-battery')).not.toBeNull();
    } finally {
      spy.restore();
    }
  });

  it('wires RAM flush, Samsung Bypass Charging, opt-in Preview Dock, Audio Radar, and Light theme cleanly', () => {
    const spy = installIpcSpy();
    try {
      const { container } = render(<App />);

      const themeSelect = container.querySelector('#header-theme-select') as HTMLSelectElement;
      expect(themeSelect).not.toBeNull();
      fireEvent.change(themeSelect, { target: { value: 'ivoire-jour' } });
      expect(document.documentElement.getAttribute('data-theme')).toBe('ivoire-jour');
      fireEvent.change(themeSelect, { target: { value: 'obsidian' } });

      fireEvent.click(container.querySelector('#tab-btn-screen') as HTMLButtonElement);
      const previewDockBtn = container.querySelector('#btn-toggle-live-preview-dock') as HTMLButtonElement;
      const audioPingBtn = container.querySelector('#btn-toggle-audio-ping-glow') as HTMLButtonElement;
      const flexBtn = container.querySelector('#btn-toggle-flex-display') as HTMLButtonElement;
      expect(previewDockBtn?.getAttribute('aria-checked')).toBe('false');
      expect(audioPingBtn?.getAttribute('aria-checked')).toBe('false');
      expect(flexBtn?.getAttribute('aria-checked')).toBe('false');

      spy.posted.length = 0;
      fireEvent.click(previewDockBtn);
      expect(previewDockBtn.getAttribute('aria-checked')).toBe('true');
      expect(spy.posted).toContainEqual({
        action: 'save_app_setting',
        key: 'dtsync_live_preview_dock',
        value: 'true',
      });

      fireEvent.click(audioPingBtn);
      expect(audioPingBtn.getAttribute('aria-checked')).toBe('true');
      expect(spy.posted).toContainEqual({
        action: 'save_app_setting',
        key: 'dtsync_audio_ping_glow',
        value: 'true',
      });

      fireEvent.click(container.querySelector('#tab-btn-maintenance') as HTMLButtonElement);
      const bypassBtn = container.querySelector('#btn-toggle-bypass-charging') as HTMLButtonElement;
      const flushBtn = container.querySelector('#btn-flush-tablet-ram') as HTMLButtonElement;
      expect(bypassBtn?.getAttribute('aria-checked')).toBe('false');
      expect(flushBtn).not.toBeNull();

      spy.posted.length = 0;
      fireEvent.click(bypassBtn);
      expect(spy.posted.some((p) => p.action === 'toggle_bypass_charging' && p.enabled === true)).toBe(true);

      spy.posted.length = 0;
      fireEvent.click(flushBtn);
      expect(spy.posted.some((p) => p.action === 'flush_tablet_ram')).toBe(true);

      fireEvent.click(container.querySelector('#tab-btn-quality') as HTMLButtonElement);
      const d3d11Btn = container.querySelector('#btn-toggle-render-d3d11') as HTMLButtonElement;
      const lowLatBtn = container.querySelector('#btn-toggle-low-latency-encoder') as HTMLButtonElement;
      expect(d3d11Btn?.getAttribute('aria-checked')).toBe('true');
      expect(lowLatBtn?.getAttribute('aria-checked')).toBe('false');
    } finally {
      spy.restore();
    }
  });

  it('wires Round 2 opt-in features (Anti-RC, Auto-DND, Privacy, Clipboard, Replay 30s), live RAM feedback, theme-safe logs, and FR/EN/ES key parity', () => {
    const spy = installIpcSpy();
    try {
      const { container } = render(<App />);

      const replayToggle = container.querySelector('#btn-toggle-instant-replay') as HTMLButtonElement;
      expect(replayToggle).not.toBeNull();
      expect(replayToggle.getAttribute('aria-pressed')).toBe('false');
      expect(container.querySelector('#btn-save-instant-replay')).toBeNull();

      spy.posted.length = 0;
      fireEvent.click(replayToggle);
      expect(replayToggle.getAttribute('aria-pressed')).toBe('true');
      expect(spy.posted).toContainEqual({ action: 'toggle_instant_replay', enabled: true });

      const saveClipBtn = container.querySelector('#btn-save-instant-replay') as HTMLButtonElement;
      expect(saveClipBtn).not.toBeNull();
      spy.posted.length = 0;
      fireEvent.click(saveClipBtn);
      expect(spy.posted).toContainEqual({ action: 'save_instant_replay', ask_folder: false });

      fireEvent.click(container.querySelector('#tab-btn-screen') as HTMLButtonElement);
      const privacyBtn = container.querySelector('#btn-toggle-streamer-privacy') as HTMLButtonElement;
      const clipBtn = container.querySelector('#btn-toggle-isolate-clipboard') as HTMLButtonElement;
      expect(privacyBtn?.getAttribute('aria-checked')).toBe('false');
      expect(clipBtn?.getAttribute('aria-checked')).toBe('false');

      spy.posted.length = 0;
      fireEvent.click(privacyBtn);
      fireEvent.click(clipBtn);
      expect(spy.posted).toContainEqual({
        action: 'save_app_setting',
        key: 'dtsync_streamer_privacy',
        value: 'true',
      });
      expect(spy.posted).toContainEqual({
        action: 'save_app_setting',
        key: 'dtsync_isolate_clipboard',
        value: 'true',
      });

      fireEvent.click(container.querySelector('#tab-btn-maintenance') as HTMLButtonElement);
      const dndBtn = container.querySelector('#btn-toggle-auto-dnd') as HTMLButtonElement;
      const antiRcBtn = container.querySelector('#btn-toggle-anti-right-click-back') as HTMLButtonElement;
      const gamepadBtn = container.querySelector('#btn-toggle-gamepad-uhid') as HTMLButtonElement;
      expect(dndBtn?.getAttribute('aria-checked')).toBe('false');
      expect(antiRcBtn?.getAttribute('aria-checked')).toBe('false');
      expect(gamepadBtn).not.toBeNull();

      spy.posted.length = 0;
      fireEvent.click(dndBtn);
      fireEvent.click(antiRcBtn);
      expect(spy.posted.some((p) => p.action === 'toggle_auto_dnd' && p.enabled === true)).toBe(true);
      expect(spy.posted).toContainEqual({
        action: 'save_app_setting',
        key: 'dtsync_anti_right_click_back',
        value: 'true',
      });

      const flushBtn = container.querySelector('#btn-flush-tablet-ram') as HTMLButtonElement;
      fireEvent.click(flushBtn);
      expect(flushBtn.disabled).toBe(true);
      act(() => {
        getWindowBridge().appendLog?.('[RAM_FLUSH_DONE] 420|1');
      });
      expect(flushBtn.disabled).toBe(false);
      expect(flushBtn.textContent).toContain('+420 Mo');

      const errLog = parseLogEntry(1, '[ERROR] Test erreur');
      const warnLog = parseLogEntry(2, '[WARN] Test alerte');
      const okLog = parseLogEntry(3, '[SUCCESS] Test ok');
      expect(errLog.lineClass).toContain('var(--status-err)');
      expect(warnLog.lineClass).toContain('var(--status-warn)');
      expect(okLog.lineClass).toContain('var(--status-ok)');
      expect(errLog.lineClass).not.toContain('text-red-300');

      const frKeys = Object.keys(I18N.fr).sort();
      const enKeys = Object.keys(I18N.en).sort();
      const esKeys = Object.keys(I18N.es).sort();
      expect(enKeys).toEqual(frKeys);
      expect(esKeys).toEqual(frKeys);

      expect(translateLogMessage('[INFO] Éco arrière-plan : normal.', 'en')).toBe(
        'Background Eco: Normal.',
      );
    } finally {
      spy.restore();
    }
  });

  it('renders <NextLaunchBadge /> on launch-time controls and omits it on live controls across FR/EN/ES', () => {
    const { container } = render(<App />);

    // Quality tab: 2 section badges (Codec, Fluidity) + 4 PillSwitchRow badges = 6
    const qTab = container.querySelector('#right-tab-quality') as HTMLElement;
    expect(qTab.querySelectorAll('[data-next-launch-badge="true"]').length).toBe(6);
    for (const id of [
      '#btn-toggle-auto-codec',
      '#btn-toggle-low-latency-idr',
      '#btn-toggle-render-d3d11',
      '#btn-toggle-low-latency-encoder',
    ]) {
      expect(qTab.querySelector(`${id} [data-next-launch-badge="true"]`)).not.toBeNull();
    }
    expect(qTab.querySelector('[data-next-launch-badge="true"]')?.textContent).toBe('Au prochain lancement');

    // Format tab: 3 section badges (Format, Zoom, Mirror Pro) + 4 PillSwitchRow badges = 7
    fireEvent.click(container.querySelector('#tab-btn-screen') as HTMLButtonElement);
    const sTab = container.querySelector('#right-tab-screen') as HTMLElement;
    expect(sTab.querySelectorAll('[data-next-launch-badge="true"]').length).toBe(7);
    for (const launchId of [
      '#btn-toggle-auto-maximize',
      '#btn-toggle-auto-tile-after-launch',
      '#btn-toggle-isolate-clipboard',
      '#btn-toggle-flex-display',
    ]) {
      expect(sTab.querySelector(`${launchId} [data-next-launch-badge="true"]`)).not.toBeNull();
    }
    for (const liveId of [
      '#btn-toggle-persistence',
      '#btn-toggle-multi-monitor-tiling',
      '#btn-toggle-win11-borders',
      '#btn-toggle-live-preview-dock',
      '#btn-toggle-audio-ping-glow',
      '#btn-toggle-streamer-privacy',
    ]) {
      expect(sTab.querySelector(`${liveId} [data-next-launch-badge="true"]`)).toBeNull();
    }

    // System tab: Mirror Screen Policy (1) + 5 PillSwitchRow + Audio Focus (1) + Mirror Audio Dup (1 when audioFocus != off)
    fireEvent.click(container.querySelector('#tab-btn-maintenance') as HTMLButtonElement);
    const mTab = container.querySelector('#right-tab-maintenance') as HTMLElement;
    expect(mTab.querySelectorAll('[data-next-launch-badge="true"]').length).toBe(7);
    for (const launchId of [
      '#btn-toggle-physical-keyboard',
      '#btn-toggle-ime-policy-local',
      '#btn-toggle-anti-right-click-back',
      '#btn-toggle-gamepad-uhid',
      '#btn-toggle-keep-game-on-close',
    ]) {
      expect(mTab.querySelector(`${launchId} [data-next-launch-badge="true"]`)).not.toBeNull();
    }
    for (const liveId of [
      '#btn-toggle-auto-rotation',
      '#btn-screen-toggle',
      '#btn-toggle-auto-dnd',
      '#btn-battery-protect',
      '#btn-toggle-bypass-charging',
      '#btn-whitelist-battery',
      '#btn-toggle-hover-focus',
      '#btn-toggle-swap-xbuttons',
      '#btn-toggle-fps-throttling',
      '#btn-toggle-minimize-to-tray',
      '#btn-mute',
    ]) {
      expect(mTab.querySelector(`${liveId} [data-next-launch-badge="true"]`)).toBeNull();
    }

    // Enabling audioFocusMode reveals #btn-toggle-mirror-audio-dup with NextLaunchBadge
    fireEvent.change(mTab.querySelector('#select-audio-focus-mode') as HTMLSelectElement, {
      target: { value: 'mirror_pc' },
    });
    expect(mTab.querySelector('#btn-toggle-mirror-audio-dup [data-next-launch-badge="true"]')).not.toBeNull();

    // Check EN & ES badge text
    fireEvent.click(container.querySelector('#btn-lang-en') as HTMLButtonElement);
    expect(mTab.querySelector('[data-next-launch-badge="true"]')?.textContent).toBe('Next launch');

    fireEvent.click(container.querySelector('#btn-lang-es') as HTMLButtonElement);
    expect(mTab.querySelector('[data-next-launch-badge="true"]')?.textContent).toBe('Próximo inicio');
  });

  it('shows #next-launch-notice-banner ONLY when hasActiveSession && hasPendingNextLaunchChanges, dismisses cleanly, auto-clears on session end, and never forces restart', () => {
    vi.useFakeTimers();
    const spy = installIpcSpy();
    try {
      const { container } = render(<App />);
      const win = getWindowBridge();

      // 1. Idle (no active session): changing launch-time settings MUST NOT show banner
      expect(container.querySelector('#next-launch-notice-banner')).toBeNull();
      fireEvent.click(container.querySelector('#codec-h265') as HTMLButtonElement);
      expect(container.querySelector('#next-launch-notice-banner')).toBeNull();

      // 2. Start an active account session: banner still hidden until a launch-time setting changes
      act(() => {
        win.updateMultiDevices?.([
          makeDevice({
            serial: 'TAB_LIVE',
            accounts: [makeAccount({ slot: 1, user_id: 0, is_running: true })],
          }),
        ]);
      });
      expect(container.querySelector('#next-launch-notice-banner')).toBeNull();

      // 3. Toggle a LIVE setting while session is active: banner MUST stay hidden
      fireEvent.click(container.querySelector('#tab-btn-maintenance') as HTMLButtonElement);
      fireEvent.click(container.querySelector('#btn-toggle-hover-focus') as HTMLButtonElement);
      expect(container.querySelector('#next-launch-notice-banner')).toBeNull();

      // 4. Toggle a launch-time setting while session is active: banner appears with role="status" and NO stop/restart IPC
      spy.posted.length = 0;
      fireEvent.click(container.querySelector('#btn-toggle-physical-keyboard') as HTMLButtonElement);
      const banner = container.querySelector('#next-launch-notice-banner');
      expect(banner).not.toBeNull();
      expect(banner?.getAttribute('role')).toBe('status');
      expect(banner?.textContent).toContain('prochaine ouverture');
      expect(
        spy.posted.some((p) =>
          ['stop_all', 'stop_account', 'restart_all', 'restart_account'].includes(
            String(p.action),
          ),
        ),
      ).toBe(false);

      // 5. Banner is hidden on Almanax / Daily tabs and visible again on Quality / Format / System
      fireEvent.click(container.querySelector('#tab-btn-almanax') as HTMLButtonElement);
      expect(container.querySelector('#next-launch-notice-banner')).toBeNull();
      fireEvent.click(container.querySelector('#tab-btn-daily') as HTMLButtonElement);
      expect(container.querySelector('#next-launch-notice-banner')).toBeNull();
      fireEvent.click(container.querySelector('#tab-btn-quality') as HTMLButtonElement);
      expect(container.querySelector('#next-launch-notice-banner')).not.toBeNull();

      // 6. Dismiss button clears banner cleanly without restarting
      spy.posted.length = 0;
      fireEvent.click(container.querySelector('#btn-dismiss-next-launch-banner') as HTMLButtonElement);
      expect(container.querySelector('#next-launch-notice-banner')).toBeNull();
      expect(
        spy.posted.some((p) =>
          ['stop_all', 'stop_account', 'restart_all', 'restart_account'].includes(
            String(p.action),
          ),
        ),
      ).toBe(false);

      // 7. Debounced mirror crop change during active mirror session triggers banner
      act(() => {
        win.updateMultiDevices?.([
          makeDevice({
            serial: 'TAB_LIVE',
            is_mirror_active: true,
            accounts: [makeAccount({ slot: 1, user_id: 0, is_running: false })],
          }),
        ]);
      });
      fireEvent.click(container.querySelector('#tab-btn-screen') as HTMLButtonElement);
      const cropInput = container.querySelector('#input-mirror-crop') as HTMLInputElement;
      fireEvent.change(cropInput, { target: { value: '1920:1080:0:0' } });
      expect(container.querySelector('#next-launch-notice-banner')).toBeNull();
      act(() => {
        vi.advanceTimersByTime(400);
      });
      expect(container.querySelector('#next-launch-notice-banner')).not.toBeNull();

      // 8. When active session closes, banner auto-clears and does NOT reappear if a new session starts later
      act(() => {
        win.updateMultiDevices?.([
          makeDevice({
            serial: 'TAB_LIVE',
            is_mirror_active: false,
            accounts: [makeAccount({ slot: 1, user_id: 0, is_running: false })],
          }),
        ]);
      });
      expect(container.querySelector('#next-launch-notice-banner')).toBeNull();

      act(() => {
        win.updateMultiDevices?.([
          makeDevice({
            serial: 'TAB_LIVE',
            is_mirror_active: false,
            accounts: [makeAccount({ slot: 1, user_id: 0, is_running: true })],
          }),
        ]);
      });
      expect(container.querySelector('#next-launch-notice-banner')).toBeNull();
    } finally {
      spy.restore();
    }
  });
});
