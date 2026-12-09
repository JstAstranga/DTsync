import { cleanup } from '@testing-library/react';
import type {
  AlmanaxDay,
  DetectedAccountStatus,
  DeviceVitals,
  MultiDeviceItem,
  SavedDevice,
  TeamPreset,
} from '../types/dtsync';

export const TEST_STORAGE_KEYS = [
  'dtsync_lang',
  'dtsync_theme',
  'krosmosync_theme',
  'dtsync_daily_timers',
  'dtsync_daily_planner',
  'dtsync_battery_protect',
  'dtsync_battery_unrestricted',
  'dtsync_bypass_charging',
  'dtsync_anti_right_click_back',
  'dtsync_auto_dnd',
  'dtsync_streamer_privacy',
  'dtsync_isolate_clipboard',
  'dtsync_instant_replay',
  'dtsync_pc_rec_audio',
  'dtsync_auto_maximize',
  'dtsync_auto_tile_after_launch',
  'dtsync_layout_persistence',
  'dtsync_physical_keyboard',
  'dtsync_ime_policy_local',
  'dtsync_gamepad_uhid',
  'dtsync_keep_game_on_close',
  'dtsync_fps_throttling',
  'krosmosync_fps_throttling',
  'dtsync_auto_rotation',
  'dtsync_hover_focus',
  'dtsync_swap_xbuttons',
  'dtsync_multi_monitor_tiling',
  'dtsync_minimize_to_tray',
  'dtsync_live_preview_dock',
  'dtsync_audio_ping_glow',
  'dtsync_win11_colored_borders',
  'dtsync_video_codec',
  'dtsync_codec',
  'dtsync_quality_preset',
  'dtsync_preset',
  'dtsync_display_mode',
  'dtsync_camera_zoom',
  'dtsync_auto_usb_wifi_codec',
  'dtsync_low_latency_idr',
  'dtsync_render_driver_d3d11',
  'dtsync_low_latency_encoder',
  'dtsync_flex_display',
  'dtsync_audio_focus_mode',
  'dtsync_audio_duck_level',
  'dtsync_mirror_audio_dup',
  'dtsync_mirror_crop',
  'dtsync_mirror_orientation',
  'dtsync_mirror_screen_policy',
  'dtsync_zen_mirror',
  'dtsync_mini_hud_mode',
  'dtsync_account_aliases',
  'dtsync_scoped_account_aliases',
  'dtsync_account_classes',
] as const;

export function cleanupDtsyncTestEnvironment(): void {
  cleanup();
  for (const key of TEST_STORAGE_KEYS) {
    window.localStorage?.removeItem(key);
    if (window.inMemoryStorage) delete window.inMemoryStorage[key];
    if (window.__INITIAL_APP_SETTINGS__) delete window.__INITIAL_APP_SETTINGS__[key];
  }
  const win = window as unknown as Record<string, unknown>;
  win._isEditingDeviceName = false;
  win._editingDeviceSerial = null;
  delete win.__dtsyncQueue;
  document.documentElement.setAttribute('data-theme', 'obsidian');
  document.documentElement.setAttribute('data-variant', 'v1');
}

export interface IpcSpyHandle {
  posted: Array<Record<string, unknown>>;
  restore: () => void;
}

export function installIpcSpy(): IpcSpyHandle {
  const win = window as unknown as {
    chrome?: { webview?: { postMessage?: (raw: unknown) => void } };
    ipc?: { postMessage?: (raw: string) => void };
  };
  const prevChrome = win.chrome;
  const prevIpc = win.ipc;
  const posted: Array<Record<string, unknown>> = [];
  win.chrome = {
    webview: {
      postMessage: (raw: unknown) => {
        if (typeof raw !== 'string') return;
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

export interface TestWindowBridge {
  updateMultiDevices?: (list: MultiDeviceItem[]) => void;
  updateSavedDevices?: (list: SavedDevice[]) => void;
  updateVitals?: (v: Partial<DeviceVitals> | Record<string, unknown>) => void;
  updateActiveWindows?: (list: unknown[]) => void;
  updateAlmanaxData?: (days: AlmanaxDay[]) => void;
  updateMouseInfo?: (m: unknown) => void;
  updateMirrorState?: (active: boolean) => void;
  updateLayoutPersistence?: (enabled: boolean) => void;
  updateAutoMaximize?: (enabled: boolean) => void;
  updateTabletScreenState?: (off: boolean) => void;
  updateWifiState?: (active: boolean) => void;
  updateBatteryProtectState?: (enabled: boolean) => void;
  updateMuteState?: (muted: boolean) => void;
  updateAutoRotationState?: (enabled: boolean) => void;
  updateCustomPresets?: (presets: Record<string, unknown>) => void;
  updateLanScanResults?: (list: unknown[], scanning?: boolean) => void;
  updateQrPairing?: (d: unknown) => void;
  updateQrPairingStatus?: (s: string) => void;
  updateTeamsList?: (list: TeamPreset[]) => void;
  updateActiveTeamId?: (id: string) => void;
  updateAccountsDetected?: (list: DetectedAccountStatus[]) => void;
  updateAccountAliases?: (aliases: Record<string, string>) => void;
  updateCaptureStatus?: (p: unknown) => void;
  updateCaptureSaved?: (p: { path?: string; count?: number }) => void;
  updateInstanceCrashed?: (p: { serial: string; user_id: number; slot: number; name: string }) => void;
  updateAppUpdateAvailable?: (info: {
    version: string;
    url: string;
    notes_url?: string;
    download_url?: string;
    sha256_url?: string;
    published_at?: string;
  }) => void;
  updateAppUpdateCheckResult?: (res: { up_to_date: boolean; latest_version?: string; error?: string }) => void;
  updateAppUpdateProgress?: (p: {
    state: 'downloading' | 'verifying' | 'ready' | 'installing' | 'error';
    percent: number;
    version?: string;
    staged_dir?: string;
    error?: string;
  }) => void;
  initAppSettings?: (s: Record<string, string>) => void;
  appendLog?: (msg: string) => void;
  toggleLogs?: (force?: boolean) => void;
  _isEditingDeviceName?: boolean;
  __dtsyncQueue?: Array<[string, unknown[]]>;
}

export function getWindowBridge(): TestWindowBridge {
  return window as unknown as TestWindowBridge;
}

export function makeAccount(
  overrides: Partial<DetectedAccountStatus> = {},
): DetectedAccountStatus {
  return {
    slot: 1,
    user_id: 0,
    display_name: 'Compte 1',
    kind_desc: 'Principal',
    color_hex: '#00E5C0',
    state: 'Ready',
    status_badge: 'Prêt',
    can_auto_install: false,
    action_type: 'launch',
    is_running: false,
    ...overrides,
  };
}

export function makeDevice(
  overrides: Partial<MultiDeviceItem> = {},
): MultiDeviceItem {
  return {
    serial: 'TAB_1',
    model: 'Galaxy Tab S9',
    custom_name: '',
    manufacturer: 'Samsung',
    form_factor: 'tablet',
    connection_type: 'USB 3.0',
    is_connected: true,
    is_mirror_active: false,
    is_paused: false,
    battery_percent: 85,
    temperature_c: 32.5,
    latency_ms: 4,
    accounts: [makeAccount()],
    ...overrides,
  };
}

export function makeVitals(
  overrides: Partial<DeviceVitals> = {},
): DeviceVitals {
  return {
    battery_percent: 82,
    is_charging: false,
    is_battery_protected_80: false,
    thermal_status: 'Normal',
    temperature_c: 33.0,
    free_ram_gb: '4.2',
    cpu_load_percent: 20,
    gpu_load_percent: 15,
    latency_ms: 5,
    live_bandwidth_mbps: '6.0 Mbps',
    ...overrides,
  };
}

export function makeAlmanaxDay(
  overrides: Partial<AlmanaxDay> = {},
): AlmanaxDay {
  return {
    date: '2026-12-01',
    day_offset: 0,
    day_label: "Aujourd'hui",
    meryde_name: 'Meryde',
    meryde_desc: '',
    bonus_title: 'Bonus XP',
    bonus_desc: '+50%',
    quest_name: 'Offrande',
    item_name: 'Bois de Frêne',
    item_quantity: 5,
    item_icon_url: 'https://example.com/item.png',
    tags: ['XP'],
    ...overrides,
  };
}

export function makeTeam(overrides: Partial<TeamPreset> = {}): TeamPreset {
  return {
    id: 'team_custom_1',
    name: 'Team Donjon',
    icon: 'sword',
    members: [{ device_serial: 'TAB_1', user_id: 0, slot: 1, account_name: 'Compte 1' }],
    ...overrides,
  };
}

export function makeSavedDevice(
  overrides: Partial<SavedDevice> = {},
): SavedDevice {
  return {
    id: '192.168.1.90:5555',
    name: 'Tab Salon',
    model: 'SM-T220',
    ip: '192.168.1.90',
    port: 5555,
    connection_type: 'Wi-Fi',
    last_seen: 1700000000,
    auto_connect: false,
    ...overrides,
  };
}
