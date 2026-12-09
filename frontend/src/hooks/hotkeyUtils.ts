import type {
  ActiveGameWindow,
  DeviceInfo,
  DeviceVitals,
  MouseInfo,
  MultiDeviceItem,
} from '../types/dtsync';

export type CameraZoomId = 'wide_black_bars' | 'normal' | 'close';

export function parseSavedHotkey(
  raw: string | null | undefined,
  fallbackName: string,
  fallbackVk: number,
): {
  name: string;
  vk: number;
} {
  if (!raw) return { name: fallbackName, vk: fallbackVk };
  try {
    if (raw.startsWith('{')) {
      const parsed = JSON.parse(raw) as { name?: string; key_name?: string; vk?: number };
      const name = parsed.name || parsed.key_name || fallbackName;
      const vk = typeof parsed.vk === 'number' ? parsed.vk : fallbackVk;
      return { name, vk };
    }
  } catch {
    // Use raw label when stored as plain string
  }
  return { name: raw, vk: fallbackVk };
}

/** Map a browser KeyboardEvent to its Win32 virtual-key code (AZERTY-safe). */
export function keyEventToVk(e: KeyboardEvent): { vk: number; label: string } {
  if (e.key === '²' || e.code === 'Backquote') {
    return { vk: 0xde, label: e.key === '²' ? '²' : '`' };
  }
  if (e.key === 'Tab' || e.code === 'Tab') {
    return { vk: 0x09, label: 'Tab' };
  }
  if (e.key === ' ' || e.code === 'Space') {
    return { vk: 0x20, label: 'Space' };
  }
  if (/^F([1-9]|1[0-2])$/i.test(e.key)) {
    const fn = parseInt(e.key.slice(1), 10);
    return { vk: 0x6f + fn, label: `F${fn}` };
  }

  // Handle AZERTY / ISO number row via physical e.code so `&`/`é` map to '1'..'0' (0x30..0x39).
  const topDigitMatch = /^Digit([0-9])$/.exec(e.code || '');
  if (topDigitMatch) {
    const d = topDigitMatch[1];
    return { vk: 0x30 + Number(d), label: d };
  }

  const numpadMatch = /^Numpad([0-9])$/.exec(e.code || '');
  if (numpadMatch) {
    const d = numpadMatch[1];
    return { vk: 0x60 + Number(d), label: `Num${d}` };
  }

  const keyLetterMatch = /^Key([A-Z])$/.exec(e.code || '');
  if (keyLetterMatch) {
    const ch = keyLetterMatch[1];
    return { vk: ch.charCodeAt(0), label: ch };
  }

  if (e.key.length === 1) {
    const upper = e.key.toUpperCase();
    const code = upper.charCodeAt(0);
    if (code >= 0x30 && code <= 0x5a) {
      return { vk: code, label: upper };
    }
  }
  return { vk: e.keyCode || 0x09, label: e.key || 'Key' };
}

export function isValidIpv4Client(raw: string): boolean {
  const parts = raw.trim().split('.');
  if (parts.length !== 4) return false;
  return parts.every((p) => /^\d{1,3}$/.test(p) && Number(p) >= 0 && Number(p) <= 255);
}

export function isValidPortClient(port: number): boolean {
  return Number.isInteger(port) && port >= 1 && port <= 65535;
}

export function normalizeZoom(raw: string | null | undefined): CameraZoomId {
  if (raw === 'normal' || raw === 'close' || raw === 'wide_black_bars') return raw;
  return 'wide_black_bars';
}

export function normalizeQualityPreset(raw: string | null | undefined): string {
  if (!raw) return 'perf';
  const lower = raw.trim().toLowerCase();
  if (lower === 'performance' || lower === 'perf') return 'perf';
  if (lower === 'ultra' || lower === 'balanced' || lower === 'eco') return lower;
  return raw;
}

export function clampPort(raw: string, fallback: number): number {
  const parsed = parseInt((raw || '').trim(), 10);
  if (!Number.isFinite(parsed) || parsed < 1 || parsed > 65535) {
    return fallback;
  }
  return parsed;
}

export function shallowEqualVitals(a: DeviceVitals, b: DeviceVitals): boolean {
  return (
    a.battery_percent === b.battery_percent &&
    a.is_charging === b.is_charging &&
    a.is_plugged === b.is_plugged &&
    a.is_battery_protected_80 === b.is_battery_protected_80 &&
    a.thermal_status === b.thermal_status &&
    a.temperature_c === b.temperature_c &&
    a.free_ram_gb === b.free_ram_gb &&
    a.ram_total_gb === b.ram_total_gb &&
    a.ram_free_mb === b.ram_free_mb &&
    a.ram_total_mb === b.ram_total_mb &&
    a.battery_current_ma === b.battery_current_ma &&
    a.bypass_charging_requested === b.bypass_charging_requested &&
    a.bypass_charging_active === b.bypass_charging_active &&
    a.cpu_load_percent === b.cpu_load_percent &&
    a.gpu_load_percent === b.gpu_load_percent &&
    a.latency_ms === b.latency_ms &&
    a.live_bandwidth_mbps === b.live_bandwidth_mbps &&
    a.is_layout_persistence_enabled === b.is_layout_persistence_enabled &&
    a.is_auto_maximize_enabled === b.is_auto_maximize_enabled &&
    a.connection_type === b.connection_type &&
    a.usb_speed === b.usb_speed
  );
}

export function shallowEqualDeviceInfo(a: DeviceInfo, b: DeviceInfo): boolean {
  return (
    a.is_connected === b.is_connected &&
    a.serial === b.serial &&
    a.model === b.model &&
    a.manufacturer === b.manufacturer &&
    a.android_version === b.android_version &&
    a.form_factor === b.form_factor &&
    a.connection_type === b.connection_type &&
    a.resolution_summary === b.resolution_summary &&
    a.is_tablet === b.is_tablet &&
    a.hw_serial === b.hw_serial &&
    a.wifi_ip === b.wifi_ip
  );
}

export function shallowEqualMouseInfo(a: MouseInfo, b: MouseInfo): boolean {
  return (
    a.is_connected === b.is_connected &&
    a.name === b.name &&
    a.vendor === b.vendor &&
    a.has_side_buttons === b.has_side_buttons &&
    a.buttons_count === b.buttons_count
  );
}

export function areActiveGameWindowsEqual(a: ActiveGameWindow[], b: ActiveGameWindow[]): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i += 1) {
    const x = a[i];
    const y = b[i];
    if (
      x.hwnd !== y.hwnd ||
      x.title !== y.title ||
      x.slot !== y.slot ||
      x.is_mirror !== y.is_mirror ||
      x.pid !== y.pid ||
      x.is_foreground !== y.is_foreground ||
      x.is_pip !== y.is_pip
    ) {
      return false;
    }
  }
  return true;
}

export function areMultiDevicesEqual(a: MultiDeviceItem[], b: MultiDeviceItem[]): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i += 1) {
    const x = a[i];
    const y = b[i];
    if (
      x.serial !== y.serial ||
      x.model !== y.model ||
      x.custom_name !== y.custom_name ||
      x.manufacturer !== y.manufacturer ||
      x.form_factor !== y.form_factor ||
      x.connection_type !== y.connection_type ||
      x.is_connected !== y.is_connected ||
      x.is_mirror_active !== y.is_mirror_active ||
      x.is_paused !== y.is_paused ||
      x.oauth_active !== y.oauth_active ||
      x.battery_percent !== y.battery_percent ||
      x.temperature_c !== y.temperature_c ||
      x.latency_ms !== y.latency_ms ||
      x.usb_speed !== y.usb_speed
    ) {
      return false;
    }
    const ax = x.accounts || [];
    const ay = y.accounts || [];
    if (ax.length !== ay.length) return false;
    for (let j = 0; j < ax.length; j += 1) {
      const ca = ax[j];
      const cb = ay[j];
      if (
        ca.slot !== cb.slot ||
        ca.user_id !== cb.user_id ||
        ca.state !== cb.state ||
        ca.action_type !== cb.action_type ||
        ca.is_running !== cb.is_running ||
        ca.needs_update !== cb.needs_update ||
        ca.profile_name !== cb.profile_name ||
        ca.can_auto_install !== cb.can_auto_install ||
        ca.kind_desc !== cb.kind_desc ||
        ca.color_hex !== cb.color_hex ||
        ca.display_name !== cb.display_name ||
        ca.status_badge !== cb.status_badge
      ) {
        return false;
      }
    }
  }
  return true;
}

export function areBooleanRecordsEqual(
  a: Record<string, boolean>,
  b: Record<string, boolean>,
): boolean {
  const keysA = Object.keys(a);
  const keysB = Object.keys(b);
  if (keysA.length !== keysB.length) return false;
  for (const k of keysA) {
    if (a[k] !== b[k]) return false;
  }
  return true;
}
