import React from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render } from '@testing-library/react';
import App from '../App';
import { DtsyncProvider, useDtsync } from '../hooks/useDtsyncIpc';
import { I18nProvider } from '../components/I18nProvider';
import { ThemeProvider } from '../components/ThemeProvider';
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

describe('M4 Frontend UX, Guards, Apply & Relaunch, Dynamic Shortcuts, Audio Opt-in & Updater', () => {
  it('guards slot hotkeys against Ctrl/Alt/Meta modifiers and open modals or Almanax drawer', () => {
    const spy = installIpcSpy();
    try {
      const { container } = render(<App />);
      const win = getWindowBridge();

      act(() => {
        win.updateMultiDevices?.([
          makeDevice({
            serial: 'TAB_HK',
            accounts: [makeAccount({ slot: 1, user_id: 0, state: 'Ready' })],
          }),
        ]);
      });

      spy.posted.length = 0;
      fireEvent.keyDown(window, { key: 'F1', code: 'F1', ctrlKey: true });
      fireEvent.keyDown(window, { key: 'F1', code: 'F1', altKey: true });
      fireEvent.keyDown(window, { key: 'F1', code: 'F1', metaKey: true });
      expect(spy.posted.some((p) => p.action === 'focus_account')).toBe(false);

      // Open shortcuts modal: F1 must be ignored while modal is open
      fireEvent.click(container.querySelector('#btn-header-shortcuts') as HTMLButtonElement);
      expect(container.querySelector('#shortcuts-modal')).not.toBeNull();
      fireEvent.keyDown(window, { key: 'F1', code: 'F1' });
      expect(spy.posted.some((p) => p.action === 'focus_account')).toBe(false);
      fireEvent.keyDown(window, { key: 'Escape' });

      // Open Almanax drawer: F1 must be ignored while drawer is open
      fireEvent.click(container.querySelector('#tab-btn-almanax') as HTMLButtonElement);
      const openDrawerBtn = Array.from(
        container.querySelectorAll('#right-tab-almanax button'),
      ).find((b) => b.textContent?.includes('Ouvrir volet')) as HTMLButtonElement;
      fireEvent.click(openDrawerBtn);
      expect(container.querySelector('#almanax-slide-drawer')?.classList.contains('open')).toBe(true);
      fireEvent.keyDown(window, { key: 'F1', code: 'F1' });
      expect(spy.posted.some((p) => p.action === 'focus_account')).toBe(false);
      fireEvent.keyDown(window, { key: 'Escape' });

      // Open Official Account Guide modal via window bridge: F1 must be ignored while modal is open
      act(() => {
        (window as unknown as { openAccountGuideModal?: (tab?: string) => void }).openAccountGuideModal?.('island');
      });
      expect(container.querySelector('#account-guide-modal')).not.toBeNull();
      expect(container.querySelector('#guide-tab-island')?.getAttribute('aria-selected')).toBe('true');
      fireEvent.keyDown(window, { key: 'F1', code: 'F1' });
      expect(spy.posted.some((p) => p.action === 'focus_account')).toBe(false);
      fireEvent.keyDown(window, { key: 'Escape' });
      expect(container.querySelector('#account-guide-modal')).toBeNull();

      // Plain F1 when idle focuses slot 1
      fireEvent.keyDown(window, { key: 'F1', code: 'F1' });
      expect(spy.posted).toContainEqual({
        action: 'focus_account',
        user_id: 0,
        slot: 1,
        device_serial: 'TAB_HK',
        serial: 'TAB_HK',
      });
    } finally {
      spy.restore();
    }
  });

  it('re-arms Almanax 6s retry timer, sanitizes item_icon_url, and unifies Done status across Tab & Drawer', () => {
    vi.useFakeTimers();
    const { container } = render(<App />);

    fireEvent.click(container.querySelector('#tab-btn-almanax') as HTMLButtonElement);
    act(() => {
      vi.advanceTimersByTime(6050);
    });
    const retryBtn = Array.from(container.querySelectorAll('#right-tab-almanax button')).find((b) =>
      b.textContent?.includes('Réessayer'),
    ) as HTMLButtonElement;
    expect(retryBtn).toBeDefined();

    fireEvent.click(retryBtn);
    expect(container.querySelector('#right-tab-almanax')?.textContent).toContain('Chargement');
    act(() => {
      vi.advanceTimersByTime(6050);
    });
    expect(
      Array.from(container.querySelectorAll('#right-tab-almanax button')).some((b) =>
        b.textContent?.includes('Réessayer'),
      ),
    ).toBe(true);

    // Unsafe URL is blocked on #almanax-today-img & detail modal; todayChecked unifies Done badge
    act(() => {
      getWindowBridge().updateAlmanaxData?.([
        makeAlmanaxDay({
          item_icon_url: 'http://insecure.example.com/icon.png',
        }),
      ]);
    });
    const todayImg = container.querySelector('#almanax-today-img') as HTMLImageElement;
    expect(todayImg.getAttribute('src')).toBeNull();

    // Check almanax_1 in Daily tab and verify AlmanaxTab shows "Fait"
    fireEvent.click(container.querySelector('#tab-btn-daily') as HTMLButtonElement);
    const almanaxChk = container.querySelector('#daily-planner-list input[type="checkbox"]') as HTMLInputElement;
    fireEvent.click(almanaxChk);
    fireEvent.click(container.querySelector('#tab-btn-almanax') as HTMLButtonElement);
    expect(container.querySelector('#right-tab-almanax')?.textContent).toContain('Fait');
  });

  it('persists custom preset fields, uses isWifiConnection for auto-codec, clears legacy class keys, and clears alias', () => {
    const spy = installIpcSpy();
    try {
      window.localStorage?.setItem(
        'dtsync_account_classes',
        JSON.stringify({ 'TAB_A:0': 'iop', '0': 'iop' }),
      );
      window.localStorage?.setItem(
        'dtsync_scoped_account_aliases',
        JSON.stringify({ 'TAB_A:0': 'MonIop', '0': 'LegacyIop' }),
      );

      let latest!: ReturnType<typeof useDtsync>;
      const Probe: React.FC = () => {
        latest = useDtsync();
        return null;
      };

      const { container } = render(
        <ThemeProvider>
          <I18nProvider>
            <DtsyncProvider>
              <Probe />
            </DtsyncProvider>
          </I18nProvider>
        </ThemeProvider>,
      );

      // Custom preset persists all 4 video settings
      act(() => {
        getWindowBridge().updateCustomPresets?.({
          Donjon: { preset: 'eco', codec: 'h265', mode: 'phone900p', zoom: 'wide' },
        });
      });
      act(() => {
        latest.applyCustomPreset('Donjon');
      });
      expect(window.localStorage?.getItem('dtsync_quality_preset')).toBe('eco');
      expect(window.localStorage?.getItem('dtsync_video_codec')).toBe('h265');
      expect(window.localStorage?.getItem('dtsync_display_mode')).toBe('phone900p');
      expect(window.localStorage?.getItem('dtsync_camera_zoom')).toBe('wide_black_bars');

      // Clearing scoped classId deletes ONLY the scoped key so other devices keep their legacy fallback
      act(() => {
        latest.setAccountClass(0, '', 'TAB_A');
      });
      const storedClasses = JSON.parse(window.localStorage?.getItem('dtsync_account_classes') || '{}');
      expect(storedClasses['TAB_A:0']).toBeUndefined();
      expect(storedClasses['0']).toBe('iop');

      // Auto-codec detects Wi-Fi via serial containing ':' even when connection_type is empty
      act(() => {
        latest.selectCodec('h264');
        latest.toggleAutoUsbWifiCodec();
        getWindowBridge().updateMultiDevices?.([
          makeDevice({
            serial: '192.168.1.44:5555',
            connection_type: '',
            accounts: [makeAccount({ slot: 1, user_id: 0 })],
          }),
        ]);
      });
      expect(latest.videoCodec).toBe('h265');

      // Clearing alias via saveAccountAlias deletes BOTH scoped and legacy fallback keys optimistically
      act(() => {
        latest.saveAccountAlias(0, '', 'TAB_A');
      });
      expect(latest.accountAliases['TAB_A:0']).toBeUndefined();
      expect(latest.accountAliases['0']).toBe('LegacyIop');

      // Clearing alias input in AccountCard sends save_account_alias with empty string
      const { container: appContainer } = render(<App />);
      act(() => {
        getWindowBridge().updateMultiDevices?.([
          makeDevice({
            serial: 'TAB_A',
            accounts: [makeAccount({ slot: 1, user_id: 0 })],
          }),
        ]);
      });
      fireEvent.click(appContainer.querySelector('#acc-title-0') as HTMLButtonElement);
      const aliasInput = appContainer.querySelector('#acc-title-0') as HTMLInputElement;
      spy.posted.length = 0;
      fireEvent.change(aliasInput, { target: { value: '' } });
      fireEvent.keyDown(aliasInput, { key: 'Enter' });
      expect(spy.posted).toContainEqual({
        action: 'save_account_alias',
        user_id: 0,
        alias: '',
        name: '',
        device_serial: 'TAB_A',
        serial: 'TAB_A',
      });
      expect(container).toBeTruthy();
    } finally {
      spy.restore();
    }
  });

  it('resolves focusedDevice in ZenMirrorCockpit, toggles screen button label/aria-pressed, shows Team modal aliases/empty state, and pauses Journal auto-scroll', () => {
    window.localStorage?.setItem('dtsync_account_classes', JSON.stringify({ 'TAB_2:0': 'panda' }));
    const { container } = render(<App />);
    const win = getWindowBridge();

    // Team modal empty state when 0 devices
    fireEvent.click(container.querySelector('#btn-create-new-team') as HTMLButtonElement);
    expect(container.querySelector('#team-modal-devices-list')?.textContent).toContain(
      'Aucun appareil ni compte prêt',
    );
    fireEvent.keyDown(window, { key: 'Escape' });

    // Multi-device + focusedSerial -> ZenMirrorCockpit shows second device name and toggles screen label
    act(() => {
      win.updateAccountAliases?.({ 'TAB_2:0': 'PandaTwo' });
      win.updateMultiDevices?.([
        makeDevice({ serial: 'TAB_1', custom_name: 'FirstTab', accounts: [] }),
        makeDevice({
          serial: 'TAB_2',
          custom_name: 'SecondTab',
          accounts: [makeAccount({ slot: 1, user_id: 0, state: 'NeedInstall', action_type: 'launch' })],
        }),
      ]);
    });

    const tab2Btn = Array.from(container.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('SecondTab (USB)'),
    ) as HTMLButtonElement;
    fireEvent.click(tab2Btn);

    fireEvent.click(container.querySelector('#btn-create-new-team') as HTMLButtonElement);
    const teamListText = container.querySelector('#team-modal-devices-list')?.textContent || '';
    expect(teamListText).toContain('PandaTwo');
    expect(teamListText).toContain('Pandawa');
    fireEvent.keyDown(window, { key: 'Escape' });

    fireEvent.click(container.querySelector('#btn-toggle-zen-mirror') as HTMLButtonElement);
    const cockpit = container.querySelector('#zen-mirror-cockpit') as HTMLElement;
    expect(cockpit.textContent).toContain('SecondTab');
    const zenScreenBtn = container.querySelector('#btn-zen-screen-toggle') as HTMLButtonElement;
    expect(zenScreenBtn.getAttribute('aria-pressed')).toBe('false');
    expect(zenScreenBtn.textContent).toContain('Éteindre dalle');
    act(() => {
      win.updateTabletScreenState?.(true);
    });
    expect(zenScreenBtn.getAttribute('aria-pressed')).toBe('true');
    expect(zenScreenBtn.textContent).toContain('Rallumer dalle');
    fireEvent.click(container.querySelector('#btn-exit-zen-mirror') as HTMLButtonElement);

    // Journal smart auto-scroll pauses when user scrolls up > 24 px from bottom
    act(() => {
      win.toggleLogs?.(true);
    });
    const logScroller = container.querySelector('#log-drawer .overflow-y-auto') as HTMLDivElement;
    Object.defineProperty(logScroller, 'scrollHeight', { value: 500, configurable: true });
    Object.defineProperty(logScroller, 'clientHeight', { value: 100, configurable: true });
    Object.defineProperty(logScroller, 'scrollTop', { value: 400, writable: true, configurable: true });

    act(() => {
      win.appendLog?.('[INFO] Ligne 1');
    });
    expect(logScroller.scrollTop).toBe(500);

    // Scroll up (> 24px from bottom: 500 - 100 - 100 = 300 > 24)
    logScroller.scrollTop = 100;
    fireEvent.scroll(logScroller);
    act(() => {
      win.appendLog?.('[INFO] Ligne 2');
    });
    expect(logScroller.scrollTop).toBe(100);
  });

  it('supports R2.1 Apply & Relaunch, R2.2 Dynamic Shortcuts + Jump, R2.3 PC Audio Opt-in, and R2.4 In-App Updater', () => {
    const spy = installIpcSpy();
    try {
      window.localStorage?.setItem('dtsync_account_classes', JSON.stringify({ 'TAB_A:0': 'iop' }));
      const { container } = render(<App />);
      const win = getWindowBridge();

      act(() => {
        win.updateAccountAliases?.({ 'TAB_A:0': 'MonAlias' });
        win.updateMultiDevices?.([
          makeDevice({
            serial: 'TAB_A',
            is_mirror_active: true,
            accounts: [makeAccount({ slot: 1, user_id: 0, is_running: true })],
          }),
        ]);
      });

      // R2.1: Modify launch-time setting -> #btn-apply-relaunch-banner appears, sends apply_and_relaunch, dismisses banner
      fireEvent.click(container.querySelector('#codec-h265') as HTMLButtonElement);
      const applyRelaunchBtn = container.querySelector('#btn-apply-relaunch-banner') as HTMLButtonElement;
      expect(applyRelaunchBtn).not.toBeNull();
      spy.posted.length = 0;
      fireEvent.click(applyRelaunchBtn);
      expect(spy.posted).toContainEqual({
        action: 'apply_and_relaunch',
        device_serial: 'TAB_A',
        serial: 'TAB_A',
      });
      expect(container.querySelector('#next-launch-notice-banner')).toBeNull();

      // R2.2: Dynamic #shortcuts-modal displays "F1 · Iop · MonAlias" and jumps to #slots-direct-section
      fireEvent.click(container.querySelector('#btn-header-shortcuts') as HTMLButtonElement);
      const shortcutsModal = container.querySelector('#shortcuts-modal') as HTMLElement;
      expect(shortcutsModal.textContent).toContain('F1 · Iop · MonAlias');
      fireEvent.click(container.querySelector('#btn-customize-hotkeys') as HTMLButtonElement);
      expect(container.querySelector('#shortcuts-modal')).toBeNull();
      expect(container.querySelector('#right-tab-maintenance')).not.toBeNull();
      expect(container.querySelector('#slots-direct-section')).not.toBeNull();

      // R2.3: Opt-in PC Audio toggle sends save_app_setting + set_pc_rec_audio, updates notice & RecordingPill
      const pcAudioBtn = container.querySelector('#btn-toggle-pc-rec-audio') as HTMLButtonElement;
      expect(pcAudioBtn.getAttribute('aria-checked')).toBe('false');
      expect(container.querySelector('#pc-recording-video-only-notice')?.textContent).toContain(
        'sans audio système PC',
      );
      spy.posted.length = 0;
      fireEvent.click(pcAudioBtn);
      expect(pcAudioBtn.getAttribute('aria-checked')).toBe('true');
      expect(spy.posted).toContainEqual({
        action: 'save_app_setting',
        key: 'dtsync_pc_rec_audio',
        value: 'true',
      });
      expect(spy.posted).toContainEqual({
        action: 'set_pc_rec_audio',
        enabled: true,
      });
      expect(container.querySelector('#pc-recording-video-only-notice')?.textContent).toContain(
        'audio du jeu AAC',
      );

      act(() => {
        win.updateCaptureStatus?.({
          capture_dir: 'C:\\Captures',
          is_recording: true,
          recording_file: 'C:\\Captures\\clip.mp4',
          recording_serial: 'TAB_A',
          recording_started_epoch_ms: Date.now() - 1000,
          last_screenshot_file: null,
          pc_rec_audio_enabled: true,
        });
      });
      expect(container.querySelector('#btn-header-rec-stop')?.textContent).toContain('AAC');

      // Mini-HUD RecordingPill must also show AAC badge & dynamic AAC tooltip
      fireEvent.click(container.querySelector('#btn-toggle-mini-hud') as HTMLButtonElement);
      const miniHudRecBtn = container.querySelector('#mini-hud-bar #btn-header-rec-stop') as HTMLButtonElement;
      expect(miniHudRecBtn).not.toBeNull();
      expect(miniHudRecBtn.textContent).toContain('AAC');
      expect(miniHudRecBtn.getAttribute('title')).toContain('audio du jeu AAC');
      fireEvent.click(container.querySelector('#btn-exit-mini-hud') as HTMLButtonElement);

      // R2.4: Updater flow (unverified release -> #btn-update-github, verified -> #btn-download-update -> verifying -> installing -> ready -> install)
      spy.posted.length = 0;
      fireEvent.click(container.querySelector('#btn-check-update') as HTMLButtonElement);
      expect(spy.posted).toContainEqual({ action: 'check_for_update' });
      expect(container.querySelector('#update-modal')).not.toBeNull();

      // Release missing download_url / sha256_url must gate #btn-download-update and show #btn-update-github
      act(() => {
        win.updateAppUpdateAvailable?.({
          version: '1.4.0',
          url: 'https://github.com/JstAstranga/DTsync/releases/tag/v1.4.0',
        });
      });
      expect(container.querySelector('#btn-download-update')).toBeNull();
      const githubFallbackBtn = container.querySelector('#btn-update-github') as HTMLButtonElement;
      expect(githubFallbackBtn).not.toBeNull();
      spy.posted.length = 0;
      fireEvent.click(githubFallbackBtn);
      expect(spy.posted).toContainEqual({ action: 'open_external_url', id: 'github_releases' });

      act(() => {
        win.updateAppUpdateAvailable?.({
          version: '1.4.0',
          url: 'https://github.com/JstAstranga/DTsync/releases/tag/v1.4.0',
          download_url: 'https://github.com/JstAstranga/DTsync/releases/download/v1.4.0/DTSync.zip',
          sha256_url: 'https://github.com/JstAstranga/DTsync/releases/download/v1.4.0/SHA256SUMS.txt',
        });
      });
      expect(spy.posted.some((p) => p.action === 'install_app_update' || p.action === 'download_app_update')).toBe(false);
      const headerUpdateBtn = container.querySelector('#btn-header-update') as HTMLButtonElement;
      expect(headerUpdateBtn).not.toBeNull();
      expect(headerUpdateBtn.textContent).toContain('Mettre à jour (v1.4.0)');

      spy.posted.length = 0;
      fireEvent.click(container.querySelector('#btn-download-update') as HTMLButtonElement);
      expect(spy.posted).toContainEqual({
        action: 'download_app_update',
        version: '1.4.0',
        download_url: 'https://github.com/JstAstranga/DTsync/releases/download/v1.4.0/DTSync.zip',
        sha256_url: 'https://github.com/JstAstranga/DTsync/releases/download/v1.4.0/SHA256SUMS.txt',
      });

      act(() => {
        win.updateAppUpdateProgress?.({ state: 'verifying', percent: 90, version: '1.4.0' });
      });
      expect(container.querySelector('[role="progressbar"]')).not.toBeNull();

      act(() => {
        win.updateAppUpdateProgress?.({ state: 'installing', percent: 95, version: '1.4.0' });
      });
      expect(container.querySelector('#update-modal')?.textContent).toContain('Installation en cours...');

      act(() => {
        win.updateAppUpdateProgress?.({ state: 'ready', percent: 100, version: '1.4.0' });
      });
      expect(spy.posted.some((p) => p.action === 'install_app_update')).toBe(false);
      const installBtn = container.querySelector('#btn-install-update') as HTMLButtonElement;
      expect(installBtn.disabled).toBe(true);
      const confirmChk = container.querySelector('#chk-confirm-close-update') as HTMLInputElement;
      fireEvent.click(confirmChk);
      expect(installBtn.disabled).toBe(false);

      spy.posted.length = 0;
      fireEvent.click(installBtn);
      expect(spy.posted).toContainEqual({
        action: 'install_app_update',
        version: '1.4.0',
        confirm_close_sessions: true,
      });
    } finally {
      spy.restore();
    }
  });

  it('shows Apply & Relaunch banner when only a mirror is active and uses high-contrast Pandawa border in ivoire-jour', () => {
    const spy = installIpcSpy();
    try {
      window.localStorage?.setItem('dtsync_account_classes', JSON.stringify({ 'TAB_M:0': 'panda' }));
      const { container } = render(<App />);
      const win = getWindowBridge();

      act(() => {
        win.initAppSettings?.({ dtsync_theme: 'ivoire-jour', dtsync_pc_rec_audio: 'false' });
        win.updateMultiDevices?.([
          makeDevice({
            serial: 'TAB_M',
            is_mirror_active: true,
            accounts: [makeAccount({ slot: 1, user_id: 0, is_running: false })],
          }),
        ]);
      });

      expect(document.documentElement.getAttribute('data-theme')).toBe('ivoire-jour');
      fireEvent.click(container.querySelector('#codec-h265') as HTMLButtonElement);
      const bannerBtn = container.querySelector('#btn-apply-relaunch-banner') as HTMLButtonElement;
      expect(bannerBtn).not.toBeNull();
      spy.posted.length = 0;
      fireEvent.click(bannerBtn);
      expect(spy.posted).toContainEqual({
        action: 'apply_and_relaunch',
        device_serial: 'TAB_M',
        serial: 'TAB_M',
      });
      expect(container.querySelector('#next-launch-notice-banner')).toBeNull();

      // Wi-Fi QR & Manual tabs honor active language (EN)
      fireEvent.click(container.querySelector('#btn-lang-en') as HTMLButtonElement);
      fireEvent.click(container.querySelector('#btn-header-wifi') as HTMLButtonElement);
      expect(container.querySelector('#tab-wifi-qr-content')?.textContent).toContain('Easiest method (Android 11+)');
      fireEvent.click(container.querySelector('#btn-wifi-tab-manual') as HTMLButtonElement);
      expect(container.querySelector('#tab-wifi-manual-content')?.textContent).toContain(
        'How to get the 6-digit code on your tablet?',
      );
      fireEvent.keyDown(window, { key: 'Escape' });
    } finally {
      spy.restore();
    }
  });
});
