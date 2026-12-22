import React from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import { act, fireEvent, render } from '@testing-library/react';
import App from '../App';
import indexHtmlRaw from '../../index.html?raw';
import { I18nProvider } from '../components/I18nProvider';
import { ThemeProvider } from '../components/ThemeProvider';
import {
  DtsyncProvider,
  useDtsync,
  useDtsyncLogs,
  useDtsyncTelemetry,
  useDtsyncToasts,
  useDtsyncWifiDraft,
} from '../hooks/useDtsyncIpc';
import { clampPort, keyEventToVk } from '../hooks/hotkeyUtils';
import {
  cleanupDtsyncTestEnvironment,
  getWindowBridge,
  installIpcSpy,
  makeAccount,
  makeDevice,
  makeSavedDevice,
} from './testUtils';

afterEach(() => {
  cleanupDtsyncTestEnvironment();
});

describe('IPC, Modular Hooks & index.html Contract', () => {
  it('defers saved Wi-Fi auto-connect until first multiDevices snapshot and drains pre-mount queue without toggles', () => {
    const spy = installIpcSpy();
    const win = getWindowBridge();
    win.__dtsyncQueue = [
      ['updateBatteryProtectState', [true]],
      ['updateMuteState', [true]],
    ];

    try {
      render(<App />);

      expect(spy.posted.some((p) => p.action === 'toggle_battery_protect')).toBe(false);
      expect(spy.posted.some((p) => p.action === 'toggle_mute')).toBe(false);
      expect(spy.posted.some((p) => p.action === 'set_app_setting')).toBe(false);

      act(() => {
        win.updateSavedDevices?.([
          makeSavedDevice({
            id: '192.168.1.99:5555',
            name: 'Tab Online',
            ip: '192.168.1.99',
            auto_connect: true,
          }),
        ]);
      });
      expect(spy.posted.some((p) => p.action === 'connect_saved_device')).toBe(false);

      act(() => {
        win.updateMultiDevices?.([
          makeDevice({
            serial: '192.168.1.99:5555',
            model: 'SM-T220',
            manufacturer: 'samsung',
            connection_type: 'Wi-Fi',
            battery_percent: 80,
            temperature_c: 31,
            latency_ms: 8,
            accounts: [],
          }),
        ]);
      });
      expect(spy.posted.some((p) => p.action === 'connect_saved_device')).toBe(false);
    } finally {
      spy.restore();
      delete win.__dtsyncQueue;
    }
  });

  it('maps AZERTY digits, Space, and port clamping cleanly without NaN or wrong VK codes', () => {
    expect(keyEventToVk({ key: '&', code: 'Digit1', keyCode: 49 } as KeyboardEvent)).toEqual({
      vk: 0x31,
      label: '1',
    });
    expect(keyEventToVk({ key: 'é', code: 'Digit2', keyCode: 50 } as KeyboardEvent)).toEqual({
      vk: 0x32,
      label: '2',
    });
    expect(keyEventToVk({ key: 'Spacebar', code: 'Space', keyCode: 32 } as KeyboardEvent)).toEqual({
      vk: 0x20,
      label: 'Space',
    });
    expect(clampPort('', 5555)).toBe(5555);
    expect(clampPort('abc', 37000)).toBe(37000);
    expect(clampPort('99999', 5555)).toBe(5555);
    expect(clampPort('38123', 37000)).toBe(38123);
  });

  it('applies v1.3.0 regressions: warm autoUsbWifiCodec toggle, single screenshot toast, Mini-HUD RecordingPill, and deviceSourceFilter reset', async () => {
    const spy = installIpcSpy();
    const win = getWindowBridge();

    try {
      const { container } = render(<App />);

      act(() => {
        win.updateMultiDevices?.([
          makeDevice({
            serial: 'USB_WARM_1',
            model: 'SM-X920',
            custom_name: 'Tab Warm',
            connection_type: 'USB 3.0',
            battery_percent: 82,
            temperature_c: 32.0,
            accounts: [makeAccount({ color_hex: '#00F5D4' })],
          }),
        ]);
      });

      fireEvent.click(container.querySelector('#codec-h265') as HTMLButtonElement);
      spy.posted.length = 0;
      const autoCodecBtn = container.querySelector('#btn-toggle-auto-codec') as HTMLButtonElement;
      expect(autoCodecBtn).not.toBeNull();
      fireEvent.click(autoCodecBtn);
      expect(spy.posted).toContainEqual({
        action: 'set_video_codec',
        codec: 'h264',
        device_serial: 'USB_WARM_1',
      });

      act(() => {
        win.updateCaptureStatus?.({
          capture_dir: 'C:\\Captures',
          is_recording: true,
          recording_file: 'C:\\Captures\\clip.mkv',
          recording_serial: 'USB_WARM_1',
          recording_started_epoch_ms: Date.now() - 4000,
          last_screenshot_file: 'C:\\Captures\\shot1.png',
        });
      });
      expect(container.querySelectorAll('#toast-container [role="status"]').length).toBe(0);

      act(() => {
        win.updateCaptureSaved?.({ path: 'C:\\Captures\\shot1.png', count: 1 });
      });
      expect(container.querySelectorAll('#toast-container [role="status"]').length).toBe(1);

      spy.posted.length = 0;
      fireEvent.click(container.querySelector('#btn-toggle-mini-hud') as HTMLButtonElement);
      expect(spy.posted).toContainEqual({ action: 'set_mini_hud_mode', enabled: true });
      const hud = container.querySelector('#mini-hud-bar');
      expect(hud).not.toBeNull();
      expect(hud?.querySelector('#btn-header-rec-stop')).not.toBeNull();

      fireEvent.click(container.querySelector('#btn-exit-mini-hud') as HTMLButtonElement);
      const filterBtn = Array.from(container.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Tab Warm'),
      ) as HTMLButtonElement;
      expect(filterBtn).toBeDefined();
      fireEvent.click(filterBtn);
      act(() => {
        win.updateMultiDevices?.([]);
        win.updateMultiDevices?.([
          makeDevice({
            serial: 'USB_NEXT_2',
            model: 'SM-T220',
            custom_name: 'Tab Two',
            connection_type: 'USB 2.0',
            battery_percent: 90,
            temperature_c: 30.0,
            accounts: [],
          }),
        ]);
      });
      expect(container.textContent).toContain('Tab Two');
    } finally {
      spy.restore();
    }
  });

  it('integrates modular useDtsyncIpc context hooks, initial sync handshake, __INITIAL_APP_SETTINGS__, and log/toast/preset flows', () => {
    function BadConsumer({ hook }: { hook: 'main' | 'logs' | 'telemetry' | 'toasts' | 'wifi' }) {
      if (hook === 'main') useDtsync();
      if (hook === 'logs') useDtsyncLogs();
      if (hook === 'telemetry') useDtsyncTelemetry();
      if (hook === 'toasts') useDtsyncToasts();
      if (hook === 'wifi') useDtsyncWifiDraft();
      return null;
    }

    for (const hook of ['main', 'logs', 'telemetry', 'toasts', 'wifi'] as const) {
      expect(() => render(<BadConsumer hook={hook} />)).toThrow(/DtsyncProvider/);
    }

    window.__INITIAL_APP_SETTINGS__ = {
      dtsync_video_codec: 'h265',
      dtsync_auto_maximize: 'true',
      dtsync_lang: 'en',
    };

    const spy = installIpcSpy();
    try {
      let latestMain!: ReturnType<typeof useDtsync>;
      let latestLogs!: ReturnType<typeof useDtsyncLogs>;
      let latestTelemetry!: ReturnType<typeof useDtsyncTelemetry>;
      let latestToasts!: ReturnType<typeof useDtsyncToasts>;
      let latestWifi!: ReturnType<typeof useDtsyncWifiDraft>;

      const Probe: React.FC = () => {
        latestMain = useDtsync();
        latestLogs = useDtsyncLogs();
        latestTelemetry = useDtsyncTelemetry();
        latestToasts = useDtsyncToasts();
        latestWifi = useDtsyncWifiDraft();
        return null;
      };

      render(
        <ThemeProvider>
          <I18nProvider>
            <DtsyncProvider>
              <Probe />
            </DtsyncProvider>
          </I18nProvider>
        </ThemeProvider>,
      );

      // Verify initial sync handshake including ui_ready
      const actions = spy.posted.map((p) => p.action);
      expect(actions).toEqual(
        expect.arrayContaining([
          'ui_ready',
          'get_app_settings',
          'get_saved_devices',
          'get_custom_presets',
          'get_teams',
          'get_capture_status',
          'fetch_almanax',
          'get_active_windows',
        ]),
      );

      // Hydrated initial settings + telemetry defaults
      expect(latestMain.videoCodec).toBe('h265');
      expect(latestMain.isAutoMaximize).toBe(true);
      expect(latestTelemetry.vitals.battery_percent).toBeNull();

      // useToastAndLogs + Wi-Fi log markers
      act(() => {
        latestLogs.showToast('Ping test', 'info');
        latestLogs.appendLog('[WIFI_IP:192.168.1.55]');
        latestLogs.appendLog('[WIFI_MODAL_OPEN]');
      });
      expect(latestToasts.toasts.length).toBe(1);
      expect(latestWifi.wifiPairIp).toBe('192.168.1.55');
      expect(latestMain.activeModal).toBe('wifi');

      act(() => {
        latestToasts.dismissToast(latestToasts.toasts[0].id);
        latestLogs.appendLog('[WIFI_MODAL_CLOSE]');
        latestLogs.clearLogs();
      });
      expect(latestToasts.toasts.length).toBe(0);
      expect(latestMain.activeModal).toBeNull();
      expect(latestLogs.logs.length).toBe(0);

      // useCustomPresets triggers hasPendingNextLaunchChanges only when session is active
      act(() => {
        getWindowBridge().updateMultiDevices?.([
          makeDevice({
            serial: 'TAB_HOOK',
            accounts: [makeAccount({ is_running: true })],
          }),
        ]);
      });
      act(() => {
        latestMain.applyCustomPreset('perf_60');
      });
      expect(latestMain.videoCodec).toBe('h264');
      expect(latestMain.qualityPreset).toBe('perf');
      expect(latestMain.hasPendingNextLaunchChanges).toBe(true);
    } finally {
      spy.restore();
    }
  });

  it('verifies frontend/index.html is clean (< 2048 bytes, no boot-shell, no _legacyGuardCompat, CSP intact, zero U+2014)', () => {
    const byteLength = new TextEncoder().encode(indexHtmlRaw).length;

    expect(byteLength).toBeLessThan(2048);
    expect(indexHtmlRaw).toContain('<div id="root"></div>');
    expect(indexHtmlRaw).toContain('http-equiv="Content-Security-Policy"');
    expect(indexHtmlRaw).toContain('src="/src/main.tsx"');
    expect(indexHtmlRaw).not.toContain('boot-shell');
    expect(indexHtmlRaw).not.toContain('_legacyGuardCompat');
    expect(indexHtmlRaw).not.toContain('\u2014');
  });
});
