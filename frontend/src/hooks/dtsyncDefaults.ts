import type {
  CaptureStatusPayload,
  DailyPlannerState,
  DailyTask,
  DeviceInfo,
  DeviceVitals,
  MouseInfo,
} from '../types/dtsync';
import { safeGetStorage } from '../utils/storage';

export const DEFAULT_DAILY_TASKS: DailyTask[] = [
  { id: 'almanax', title: 'Almanax', default: true },
  { id: 'dopeuls', title: 'Dopeuls', default: true },
  { id: 'kolizeum', title: 'Kolizéum / Quêtes Journa', default: true },
];

export const SLOT_HOTKEY_DEFAULTS: ReadonlyArray<readonly [number, string, number]> = [
  [1, 'F1', 0x70],
  [2, 'F2', 0x71],
  [3, 'F3', 0x72],
  [4, 'F4', 0x73],
  [5, 'F5', 0x74],
  [6, 'F6', 0x75],
  [7, 'F7', 0x76],
  [8, 'F8', 0x77],
];

export const DEFAULT_DEVICE_INFO: DeviceInfo = {
  is_connected: false,
  serial: '',
  model: '',
  manufacturer: '',
  android_version: '',
  form_factor: '',
  connection_type: '',
  resolution_summary: '',
  is_tablet: false,
};

export const DEFAULT_VITALS: DeviceVitals = {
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
};

export const DEFAULT_MOUSE_INFO: MouseInfo = {
  is_connected: false,
  name: '',
  vendor: '',
  has_side_buttons: false,
  buttons_count: 0,
};

export const DEFAULT_CAPTURE_STATUS: CaptureStatusPayload = {
  capture_dir: '',
  is_recording: false,
  recording_file: null,
  recording_serial: null,
  recording_started_epoch_ms: null,
  last_screenshot_file: null,
};

export function getTodayIsoDate(): string {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(
    now.getDate(),
  ).padStart(2, '0')}`;
}

export function loadInitialPlanner(): DailyPlannerState {
  const today = getTodayIsoDate();
  try {
    const raw =
      safeGetStorage('dtsync_daily_planner') || safeGetStorage('krosmosync_daily_planner');
    if (raw) {
      const parsed = JSON.parse(raw) as DailyPlannerState;
      if (parsed && Array.isArray(parsed.tasks)) {
        if (parsed.date !== today) {
          return { date: today, tasks: parsed.tasks, checks: {} };
        }
        return { date: today, tasks: parsed.tasks, checks: parsed.checks || {} };
      }
    }
  } catch {
    // Recreate clean planner if stored JSON is unreadable
  }
  return { date: today, tasks: DEFAULT_DAILY_TASKS, checks: {} };
}

export function readInitialJsonRecord(storageKey: string): Record<string, string> {
  try {
    const raw = safeGetStorage(storageKey);
    return raw ? (JSON.parse(raw) as Record<string, string>) : {};
  } catch {
    return {};
  }
}
