import type {
  DetectedAccountStatus,
  DeviceInfo,
  MultiDeviceItem,
} from '../types/dtsync';

export function buildEffectiveDevices(
  multiDevices: MultiDeviceItem[],
  deviceInfo: DeviceInfo,
  accountsDetected: DetectedAccountStatus[],
  isMirrorActive = false,
): MultiDeviceItem[] {
  if (multiDevices.length > 0) return multiDevices;
  if (!deviceInfo.is_connected) return [];
  return [
    {
      serial: deviceInfo.serial || 'primary',
      model: deviceInfo.model || 'Android Device',
      custom_name: '',
      manufacturer: deviceInfo.manufacturer || '',
      form_factor: deviceInfo.form_factor || 'tablet',
      connection_type: deviceInfo.connection_type || 'USB',
      is_connected: true,
      is_mirror_active: isMirrorActive,
      is_paused: false,
      battery_percent: null,
      temperature_c: null,
      latency_ms: null,
      accounts: accountsDetected,
    },
  ];
}

export function isWifiConnection(connectionType?: string | null, serial?: string): boolean {
  return (
    Boolean(serial && serial.includes(':')) ||
    (connectionType || '').toLowerCase().includes('wi-fi')
  );
}

export function sortAccountsByOrder(
  accounts: DetectedAccountStatus[],
  accountOrder: number[],
): DetectedAccountStatus[] {
  if (!accountOrder || accountOrder.length === 0) return accounts;
  return [...accounts].sort((a, b) => {
    const uidA = a.user_id ?? (a.slot - 1) * 10;
    const uidB = b.user_id ?? (b.slot - 1) * 10;
    const idxA = accountOrder.indexOf(uidA);
    const idxB = accountOrder.indexOf(uidB);
    if (idxA === -1 && idxB === -1) return a.slot - b.slot;
    if (idxA === -1) return 1;
    if (idxB === -1) return -1;
    return idxA - idxB;
  });
}

export function buildGlobalReadySlotMap(
  devices: MultiDeviceItem[],
  accountOrder: number[],
): Map<string, number> {
  const map = new Map<string, number>();
  let globalIdx = 1;
  for (const dev of devices) {
    const ready = sortAccountsByOrder(
      (dev.accounts || []).filter((a) => a.state === 'Ready' || a.action_type === 'launch'),
      accountOrder,
    );
    for (const acc of ready) {
      const uid = acc.user_id ?? (acc.slot - 1) * 10;
      map.set(`${dev.serial}:${uid}`, globalIdx);
      globalIdx += 1;
    }
  }
  return map;
}

export function isAccountSlotRunning(
  acc: DetectedAccountStatus,
  devSerial: string,
  runningAccounts: Record<string, boolean>,
  isSingleDevice: boolean,
): boolean {
  const uid = acc.user_id ?? (acc.slot - 1) * 10;
  const scopedKey = `${devSerial}:${uid}`;
  return Boolean(
    acc.is_running ||
      runningAccounts[scopedKey] ||
      (isSingleDevice &&
        runningAccounts[scopedKey] === undefined &&
        runningAccounts[String(uid)]),
  );
}

export function formatDurationMmSs(totalSeconds: number): string {
  const safe = Math.max(0, Math.floor(totalSeconds));
  const mm = String(Math.floor(safe / 60)).padStart(2, '0');
  const ss = String(safe % 60).padStart(2, '0');
  return `${mm}:${ss}`;
}

export function downloadTextFile(filename: string, content: string): void {
  const blob = new Blob([content], { type: 'text/plain;charset=utf-8' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}
