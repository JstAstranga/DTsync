import type { Dispatch, MutableRefObject, SetStateAction } from 'react';
import type {
  DeviceInfo,
  MultiDeviceItem,
  SavedDevice,
  UsbDebugStatus,
} from '../types/dtsync';
import { postIpcAction } from '../utils/storage';
import { areBooleanRecordsEqual, areMultiDevicesEqual } from './hotkeyUtils';

export interface StartupAutoConnectRefs {
  startupAutoConnectDoneRef: MutableRefObject<boolean>;
  pendingSavedAutoConnectRef: MutableRefObject<SavedDevice[] | null>;
  startupAutoConnectTimerRef: MutableRefObject<number | null>;
}

export function flushStartupAutoConnectList(
  nextList: SavedDevice[],
  connected: MultiDeviceItem[],
  currentWifiIp: string,
  refs: StartupAutoConnectRefs,
): void {
  if (refs.startupAutoConnectDoneRef.current || nextList.length === 0) return;
  refs.startupAutoConnectDoneRef.current = true;
  refs.pendingSavedAutoConnectRef.current = null;
  if (refs.startupAutoConnectTimerRef.current !== null) {
    window.clearTimeout(refs.startupAutoConnectTimerRef.current);
    refs.startupAutoConnectTimerRef.current = null;
  }
  nextList.forEach((dev) => {
    if (!dev.auto_connect || !dev.ip) return;
    const alreadyOnline =
      (currentWifiIp && currentWifiIp === dev.ip) ||
      connected.some(
        (d) => d.is_connected && (d.serial === dev.id || d.serial.startsWith(`${dev.ip}:`)),
      );
    if (!alreadyOnline) {
      postIpcAction('connect_saved_device', { ip: dev.ip, port: dev.port || 5555 });
    }
  });
}

export interface MultiDevicesSyncTargets {
  multiDevicesArrivedRef: MutableRefObject<boolean>;
  autoConnectRefs: StartupAutoConnectRefs;
  deviceInfoRef: MutableRefObject<DeviceInfo>;
  setMultiDevices: Dispatch<SetStateAction<MultiDeviceItem[]>>;
  setTargetDeviceSerial: Dispatch<SetStateAction<string>>;
  setDeviceSourceFilterState: Dispatch<SetStateAction<string>>;
  setDeviceMirrorStates: Dispatch<SetStateAction<Record<string, boolean>>>;
  setRunningAccounts: Dispatch<SetStateAction<Record<string, boolean>>>;
}

export function applyMultiDevicesUpdate(
  list: MultiDeviceItem[],
  targets: MultiDevicesSyncTargets,
): void {
  const arr = Array.isArray(list) ? list : [];
  targets.multiDevicesArrivedRef.current = true;
  targets.setMultiDevices((prev) => (areMultiDevicesEqual(prev, arr) ? prev : arr));

  if (targets.autoConnectRefs.pendingSavedAutoConnectRef.current) {
    flushStartupAutoConnectList(
      targets.autoConnectRefs.pendingSavedAutoConnectRef.current,
      arr,
      targets.deviceInfoRef.current.wifi_ip || '',
      targets.autoConnectRefs,
    );
  }

  if (arr.length > 0) {
    targets.setTargetDeviceSerial((prev) =>
      prev && arr.some((d) => d.serial === prev) ? prev : arr[0].serial,
    );
    targets.setDeviceSourceFilterState((prev) =>
      prev !== 'all' && !arr.some((d) => d.serial === prev) ? 'all' : prev,
    );
  } else {
    targets.setTargetDeviceSerial('');
    targets.setDeviceSourceFilterState('all');
  }

  const connectedSerials = new Set(arr.map((d) => d.serial));
  const nextMirrors: Record<string, boolean> = {};
  const nextScopedRunning: Record<string, boolean> = {};
  arr.forEach((d) => {
    if (typeof d.is_mirror_active === 'boolean') {
      nextMirrors[d.serial] = d.is_mirror_active;
    }
    (d.accounts || []).forEach((acc) => {
      if (typeof acc.is_running === 'boolean' && acc.user_id !== null) {
        nextScopedRunning[`${d.serial}:${acc.user_id}`] = acc.is_running;
      }
    });
  });

  targets.setDeviceMirrorStates((prev) => {
    const merged: Record<string, boolean> = {};
    for (const [k, v] of Object.entries(prev)) {
      if (connectedSerials.has(k)) merged[k] = v;
    }
    Object.assign(merged, nextMirrors);
    return areBooleanRecordsEqual(prev, merged) ? prev : merged;
  });

  targets.setRunningAccounts((prev) => {
    const merged: Record<string, boolean> = {};
    for (const [k, v] of Object.entries(prev)) {
      const colonIdx = k.lastIndexOf(':');
      if (colonIdx > 0) {
        const serial = k.slice(0, colonIdx);
        if (connectedSerials.has(serial)) merged[k] = v;
      } else if (arr.length <= 1 && arr.length > 0) {
        merged[k] = v;
      }
    }
    Object.assign(merged, nextScopedRunning);
    return areBooleanRecordsEqual(prev, merged) ? prev : merged;
  });
}

export function resolveUsbDebugStatusFallback(
  usbDebugStatus: UsbDebugStatus | null,
  multiDevices: MultiDeviceItem[],
  deviceInfo: DeviceInfo,
): UsbDebugStatus {
  if (usbDebugStatus) return usbDebugStatus;
  const usbDev = multiDevices.find((d) => d.is_connected && !d.serial.includes(':'));
  if (usbDev) {
    const model = usbDev.custom_name || usbDev.model || usbDev.serial;
    return {
      state: 'usb_ready',
      model,
      usb_serial: usbDev.serial,
      wifi_serial: '',
      detail: `Débogage USB activé et prêt sur ${model}.`,
    };
  }
  if (deviceInfo.connection_type?.includes('Autorisation')) {
    return {
      state: 'unauthorized',
      model: '',
      usb_serial: deviceInfo.serial || '',
      wifi_serial: '',
      detail:
        "Câble USB détecté : déverrouillez l'écran de votre appareil et acceptez « Toujours autoriser depuis cet ordinateur ».",
    };
  }
  const wifiDev = multiDevices.find((d) => d.is_connected && d.serial.includes(':'));
  if (wifiDev) {
    const model = wifiDev.custom_name || wifiDev.model || wifiDev.serial;
    return {
      state: 'wifi_only',
      model,
      usb_serial: '',
      wifi_serial: wifiDev.serial,
      detail: `Connecté en Wi-Fi (${model}) sans câble USB branché.`,
    };
  }
  return {
    state: 'not_detected',
    model: '',
    usb_serial: '',
    wifi_serial: '',
    detail: 'Débogage USB non activé ou aucun câble data détecté.',
  };
}
