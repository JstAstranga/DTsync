import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { Dispatch, MutableRefObject, SetStateAction } from 'react';
import type {
  ActiveGameWindow,
  DetectedAccountStatus,
  DeviceInfo,
  DeviceVitals,
  MouseInfo,
  MultiDeviceItem,
  SavedDevice,
  ToastMessage,
} from '../types/dtsync';
import { postIpcAction, safeSetStorage } from '../utils/storage';
import {
  DEFAULT_DEVICE_INFO,
  DEFAULT_MOUSE_INFO,
  DEFAULT_VITALS,
  readInitialJsonRecord,
} from './dtsyncDefaults';
import type { ActiveModalId } from './dtsyncTypes';
import { applyMultiDevicesUpdate, flushStartupAutoConnectList } from './deviceSyncHelpers';
import { useWifiPairing } from './useWifiPairing';

interface UseDevicesAndWifiParams {
  showToast: (msg: string, type?: ToastMessage['type'], durationMs?: number) => void;
  tRef: MutableRefObject<(key: string, fallback?: string) => string>;
  setActiveModalRef: MutableRefObject<Dispatch<SetStateAction<ActiveModalId>> | null>;
}

export function useDevicesAndWifi({
  showToast,
  tRef,
  setActiveModalRef,
}: UseDevicesAndWifiParams) {
  const [deviceInfo, setDeviceInfo] = useState<DeviceInfo>(DEFAULT_DEVICE_INFO);
  const [multiDevices, setMultiDevices] = useState<MultiDeviceItem[]>([]);
  const [vitals, setVitals] = useState<DeviceVitals>(DEFAULT_VITALS);
  const [liveFps, setLiveFps] = useState<string>('--');
  const [mouseInfo, setMouseInfo] = useState<MouseInfo>(DEFAULT_MOUSE_INFO);
  const [accountsDetected, setAccountsDetected] = useState<DetectedAccountStatus[]>([]);
  const [runningAccounts, setRunningAccounts] = useState<Record<string, boolean>>({});
  const scopedAliasesRef = useRef<Record<string, string>>(
    readInitialJsonRecord('dtsync_scoped_account_aliases'),
  );
  const [accountAliases, setAccountAliases] = useState<Record<string, string>>(() =>
    readInitialJsonRecord('dtsync_scoped_account_aliases'),
  );
  const [accountOrder, setAccountOrder] = useState<number[]>([0, 10, 13, 14]);
  const [savedDevices, setSavedDevices] = useState<SavedDevice[]>([]);
  const [collapsedDevices, setCollapsedDevices] = useState<Record<string, boolean>>({});
  const [targetDeviceSerial, setTargetDeviceSerial] = useState<string>('');
  const [applyAllDevices, setApplyAllDevices] = useState<boolean>(true);
  const [deviceSourceFilter, setDeviceSourceFilterState] = useState<string>('all');

  const [isMirrorActive, setIsMirrorActive] = useState(false);
  const [deviceMirrorStates, setDeviceMirrorStates] = useState<Record<string, boolean>>({});
  const [isScreenOff, setIsScreenOff] = useState(false);
  const [isWifiMode, setIsWifiMode] = useState(false);
  const [isMuted, setIsMuted] = useState(false);
  const [activeGameWindows, setActiveGameWindows] = useState<ActiveGameWindow[]>([]);
  const [isFlushingRam, setIsFlushingRam] = useState(false);
  const [lastRamFlushSummary, setLastRamFlushSummary] = useState<string | null>(null);

  const ramFlushTimerRef = useRef<number | null>(null);
  const startupAutoConnectDoneRef = useRef(false);
  const multiDevicesArrivedRef = useRef(false);
  const pendingSavedAutoConnectRef = useRef<SavedDevice[] | null>(null);
  const startupAutoConnectTimerRef = useRef<number | null>(null);
  const pendingMultiDevicesRef = useRef<MultiDeviceItem[] | null>(null);

  const targetDeviceSerialRef = useRef(targetDeviceSerial);
  targetDeviceSerialRef.current = targetDeviceSerial;
  const applyAllDevicesRef = useRef(applyAllDevices);
  applyAllDevicesRef.current = applyAllDevices;
  const deviceSourceFilterRef = useRef(deviceSourceFilter);
  deviceSourceFilterRef.current = deviceSourceFilter;
  const savedDevicesRef = useRef(savedDevices);
  savedDevicesRef.current = savedDevices;
  const multiDevicesRef = useRef(multiDevices);
  multiDevicesRef.current = multiDevices;
  const deviceInfoRef = useRef(deviceInfo);
  deviceInfoRef.current = deviceInfo;
  const accountsDetectedRef = useRef(accountsDetected);
  accountsDetectedRef.current = accountsDetected;
  const accountOrderRef = useRef(accountOrder);
  accountOrderRef.current = accountOrder;
  const isWifiModeRef = useRef(isWifiMode);
  isWifiModeRef.current = isWifiMode;
  const isMutedRef = useRef(isMuted);
  isMutedRef.current = isMuted;

  const wifi = useWifiPairing({
    showToast,
    setActiveModalRef,
    multiDevices,
    deviceInfo,
    savedDevicesRef,
  });

  useEffect(() => {
    return () => {
      if (ramFlushTimerRef.current !== null) {
        window.clearTimeout(ramFlushTimerRef.current);
        ramFlushTimerRef.current = null;
      }
      if (startupAutoConnectTimerRef.current !== null) {
        window.clearTimeout(startupAutoConnectTimerRef.current);
        startupAutoConnectTimerRef.current = null;
      }
    };
  }, []);

  const setDeviceSourceFilter = useCallback((serial: string) => {
    setDeviceSourceFilterState(serial);
    if (serial && serial !== 'all') {
      postIpcAction('set_active_device', { device_serial: serial, serial });
    }
  }, []);

  const getTargetPayload = useCallback((): Record<string, unknown> => {
    if (applyAllDevicesRef.current || !targetDeviceSerialRef.current) {
      return { apply_all: true };
    }
    return {
      device_serial: targetDeviceSerialRef.current,
      serial: targetDeviceSerialRef.current,
    };
  }, []);

  const sendAction = useCallback((action: string, payload: Record<string, unknown> = {}) => {
    const tSerial = targetDeviceSerialRef.current;
    const allDevs = applyAllDevicesRef.current;
    const targetPayload =
      tSerial && !payload.device_serial && !payload.serial && !allDevs
        ? { ...payload, device_serial: tSerial }
        : payload;
    postIpcAction(action, targetPayload);
  }, []);

  const toggleDeviceCollapse = useCallback((serial: string) => {
    setCollapsedDevices((prev) => ({ ...prev, [serial]: !prev[serial] }));
  }, []);

  const launchAccount = useCallback(
    (userId: number, name: string, slot?: number, deviceSerial?: string) => {
      postIpcAction('launch_account', {
        user_id: userId,
        name,
        ...(typeof slot === 'number' ? { slot } : {}),
        ...(deviceSerial ? { device_serial: deviceSerial, serial: deviceSerial } : {}),
      });
    },
    [],
  );

  const restartAccount = useCallback(
    (userId: number, name: string, slot?: number, deviceSerial?: string) => {
      postIpcAction('restart_account', {
        user_id: userId,
        name,
        ...(typeof slot === 'number' ? { slot } : {}),
        ...(deviceSerial ? { device_serial: deviceSerial, serial: deviceSerial } : {}),
      });
    },
    [],
  );

  const stopAccount = useCallback((userId: number, deviceSerial?: string) => {
    postIpcAction('stop_account', {
      user_id: userId,
      ...(deviceSerial ? { device_serial: deviceSerial, serial: deviceSerial } : {}),
    });
  }, []);

  const focusAccount = useCallback((userId: number, slot?: number, deviceSerial?: string) => {
    postIpcAction('focus_account', {
      user_id: userId,
      ...(typeof slot === 'number' ? { slot } : {}),
      ...(deviceSerial ? { device_serial: deviceSerial, serial: deviceSerial } : {}),
    });
  }, []);

  const saveAccountAlias = useCallback((userId: number, alias: string, deviceSerial?: string) => {
    const clean = alias.trim();
    if (deviceSerial) {
      const nextScoped = { ...scopedAliasesRef.current };
      const scopedKey = `${deviceSerial}:${userId}`;
      if (!clean) {
        delete nextScoped[scopedKey];
        delete nextScoped[String(userId)];
      } else {
        nextScoped[scopedKey] = clean;
      }
      scopedAliasesRef.current = nextScoped;
      safeSetStorage('dtsync_scoped_account_aliases', JSON.stringify(nextScoped));
      setAccountAliases((prev) => {
        const next = { ...prev };
        if (!clean) {
          delete next[scopedKey];
          delete next[String(userId)];
        } else {
          next[scopedKey] = clean;
        }
        return next;
      });
    } else {
      setAccountAliases((prev) => {
        const next = { ...prev };
        if (!clean) delete next[String(userId)];
        else next[String(userId)] = clean;
        return next;
      });
    }
    postIpcAction('save_account_alias', {
      user_id: userId,
      alias: clean,
      name: clean,
      ...(deviceSerial ? { device_serial: deviceSerial, serial: deviceSerial } : {}),
    });
  }, []);

  const reorderAccounts = useCallback((newOrder: number[]) => {
    setAccountOrder(newOrder);
    postIpcAction('set_account_order', { order: newOrder });
  }, []);

  const launchAll = useCallback(() => postIpcAction('launch_all'), []);
  const launchDeviceAll = useCallback((serial: string) => {
    postIpcAction('launch_all', { device_serial: serial, serial });
  }, []);
  const launchQuickSession = useCallback((serial?: string) => {
    postIpcAction('launch_all', {
      ...(serial ? { device_serial: serial, serial } : {}),
      auto_tile: true,
    });
  }, []);
  const stopAll = useCallback(() => postIpcAction('stop_all'), []);
  const restartAll = useCallback(() => postIpcAction('restart_all'), []);
  const refreshActiveWindows = useCallback(() => postIpcAction('get_active_windows'), []);

  const togglePip = useCallback((userId?: number, enabled?: boolean, deviceSerial?: string) => {
    postIpcAction('toggle_pip', {
      ...(typeof userId === 'number' ? { user_id: userId } : {}),
      ...(typeof enabled === 'boolean' ? { enabled } : {}),
      ...(deviceSerial ? { device_serial: deviceSerial, serial: deviceSerial } : {}),
    });
  }, []);

  const resolveEffectiveMirrorSerial = useCallback((explicit?: string) => {
    if (explicit) return explicit;
    if (deviceSourceFilterRef.current && deviceSourceFilterRef.current !== 'all') {
      return deviceSourceFilterRef.current;
    }
    return targetDeviceSerialRef.current && !applyAllDevicesRef.current
      ? targetDeviceSerialRef.current
      : '';
  }, []);

  const toggleMirror = useCallback(() => {
    const s = resolveEffectiveMirrorSerial();
    postIpcAction('toggle_mirror', s ? { device_serial: s, serial: s } : {});
  }, [resolveEffectiveMirrorSerial]);

  const toggleDeviceMirror = useCallback((serial: string) => {
    postIpcAction('toggle_mirror', { device_serial: serial, serial });
  }, []);

  const focusMirror = useCallback(
    (serial?: string) => {
      const s = resolveEffectiveMirrorSerial(serial);
      postIpcAction('focus_mirror', s ? { device_serial: s, serial: s } : {});
    },
    [resolveEffectiveMirrorSerial],
  );

  const disconnectDevice = useCallback((serial: string) => {
    postIpcAction('disconnect_device', { device_serial: serial, serial });
  }, []);
  const resumeDevice = useCallback((serial: string) => {
    postIpcAction('resume_device', { device_serial: serial, serial });
  }, []);
  const disconnectAllDevices = useCallback(() => postIpcAction('disconnect_all_devices'), []);
  const refreshDevicesAndAccounts = useCallback(() => {
    postIpcAction('refresh_devices');
    postIpcAction('get_saved_devices');
  }, []);
  const toggleTabletScreen = useCallback(() => {
    postIpcAction('toggle_tablet_screen', getTargetPayload());
  }, [getTargetPayload]);

  const toggleWifi = useCallback(() => {
    const next = !isWifiModeRef.current;
    setIsWifiMode(next);
    postIpcAction('toggle_wifi_mode', { enabled: next, ...getTargetPayload() });
  }, [getTargetPayload]);

  const toggleMute = useCallback(() => {
    const next = !isMutedRef.current;
    setIsMuted(next);
    postIpcAction('toggle_mute', { enabled: next, ...getTargetPayload() });
  }, [getTargetPayload]);

  const rotateScreen = useCallback(
    (rotation: 0 | 1) => postIpcAction('rotate_screen', { rotation, ...getTargetPayload() }),
    [getTargetPayload],
  );

  const flushTabletRam = useCallback(
    (explicitSerial?: string) => {
      const payload = explicitSerial
        ? { device_serial: explicitSerial, serial: explicitSerial }
        : getTargetPayload();
      setIsFlushingRam(true);
      if (ramFlushTimerRef.current !== null) window.clearTimeout(ramFlushTimerRef.current);
      ramFlushTimerRef.current = window.setTimeout(() => {
        ramFlushTimerRef.current = null;
        setIsFlushingRam(false);
      }, 12000);
      postIpcAction('flush_tablet_ram', payload);
      showToast(tRef.current('toast_ram_flush_started', 'Nettoyage RAM tablette en cours...'), 'info');
    },
    [getTargetPayload, showToast, tRef],
  );

  const triggerPowerButton = useCallback(() => {
    postIpcAction('toggle_power_button', getTargetPayload());
  }, [getTargetPayload]);
  const triggerPurgeCache = useCallback(() => {
    postIpcAction('purge_cache', getTargetPayload());
    showToast(tRef.current('toast_cache_purging', 'Cache en cours de purge...'), 'info');
  }, [getTargetPayload, showToast, tRef]);
  const triggerResetAdb = useCallback(() => {
    postIpcAction('reset_adb');
    showToast(tRef.current('toast_adb_reset', 'Serveur ADB réinitialisé'), 'info');
  }, [showToast, tRef]);
  const tileWindows = useCallback((mode: 'grid' | 'focus' = 'grid') => {
    postIpcAction(mode === 'focus' ? 'tile_focus' : 'tile_windows', { mode });
  }, []);
  const resetPlacements = useCallback(() => {
    postIpcAction('reset_window_placements');
    showToast(tRef.current('toast_placements_reset', 'Positions mémorisées réinitialisées'), 'success');
  }, [showToast, tRef]);
  const renameDevice = useCallback((serial: string, customName: string) => {
    postIpcAction('rename_device', { device_serial: serial, serial, custom_name: customName.trim() });
  }, []);
  const openPlayStore = useCallback((pkg = 'com.ankama.dofustouch') => {
    postIpcAction('open_playstore', { package: pkg });
  }, []);

  const autoConnectRefs = useMemo(
    () => ({ startupAutoConnectDoneRef, pendingSavedAutoConnectRef, startupAutoConnectTimerRef }),
    [],
  );
  const flushStartupAutoConnect = useCallback(
    (nextList: SavedDevice[], connected: MultiDeviceItem[], currentWifiIp: string) =>
      flushStartupAutoConnectList(nextList, connected, currentWifiIp, autoConnectRefs),
    [autoConnectRefs],
  );
  const applyMultiDevicesPayload = useCallback(
    (list: MultiDeviceItem[]) =>
      applyMultiDevicesUpdate(list, {
        multiDevicesArrivedRef,
        autoConnectRefs,
        deviceInfoRef,
        setMultiDevices,
        setTargetDeviceSerial,
        setDeviceSourceFilterState,
        setDeviceMirrorStates,
        setRunningAccounts,
      }),
    [autoConnectRefs],
  );

  const publicApi = useMemo(
    () => ({
      deviceInfo, multiDevices, mouseInfo, accountsDetected, runningAccounts, accountAliases,
      accountOrder, savedDevices, collapsedDevices, toggleDeviceCollapse, targetDeviceSerial,
      setTargetDeviceSerial, applyAllDevices, setApplyAllDevices, deviceSourceFilter,
      setDeviceSourceFilter, isMirrorActive, deviceMirrorStates, isScreenOff, isWifiMode,
      isMuted, activeGameWindows, refreshActiveWindows, isFlushingRam, lastRamFlushSummary,
      flushTabletRam, togglePip, sendAction, launchAccount, restartAccount, stopAccount,
      focusAccount, saveAccountAlias, reorderAccounts, launchAll, launchDeviceAll,
      launchQuickSession, stopAll, restartAll, toggleMirror, toggleDeviceMirror, focusMirror,
      disconnectDevice, resumeDevice, disconnectAllDevices, refreshDevicesAndAccounts,
      toggleTabletScreen, toggleWifi, toggleMute, rotateScreen, triggerPowerButton,
      triggerPurgeCache, triggerResetAdb, tileWindows, resetPlacements, renameDevice, openPlayStore,
      ...wifi.publicApi,
    }),
    [
      deviceInfo, multiDevices, mouseInfo, accountsDetected, runningAccounts, accountAliases,
      accountOrder, savedDevices, collapsedDevices, toggleDeviceCollapse, targetDeviceSerial,
      applyAllDevices, deviceSourceFilter, setDeviceSourceFilter, isMirrorActive,
      deviceMirrorStates, isScreenOff, isWifiMode, isMuted, activeGameWindows,
      refreshActiveWindows, isFlushingRam, lastRamFlushSummary, flushTabletRam, togglePip,
      sendAction, launchAccount, restartAccount, stopAccount, focusAccount, saveAccountAlias,
      reorderAccounts, launchAll, launchDeviceAll, launchQuickSession, stopAll, restartAll,
      toggleMirror, toggleDeviceMirror, focusMirror, disconnectDevice, resumeDevice,
      disconnectAllDevices, refreshDevicesAndAccounts, toggleTabletScreen, toggleWifi,
      toggleMute, rotateScreen, triggerPowerButton, triggerPurgeCache, triggerResetAdb,
      tileWindows, resetPlacements, renameDevice, openPlayStore, wifi.publicApi,
    ],
  );

  return {
    vitals, setVitals, liveFps, setLiveFps,
    deviceInfo, setDeviceInfo, multiDevices, setMultiDevices,
    setMouseInfo, setAccountsDetected, setRunningAccounts,
    scopedAliasesRef, setAccountAliases, setAccountOrder,
    savedDevices, setSavedDevices, targetDeviceSerialRef, setTargetDeviceSerial,
    applyAllDevicesRef, setDeviceSourceFilterState, setIsMirrorActive,
    setDeviceMirrorStates, setIsScreenOff, setIsWifiMode, setIsMuted,
    setActiveGameWindows, setIsFlushingRam, setLastRamFlushSummary, ramFlushTimerRef,
    multiDevicesRef, deviceInfoRef, accountsDetectedRef, accountOrderRef,
    savedDevicesRef, multiDevicesArrivedRef, pendingMultiDevicesRef, autoConnectRefs,
    flushStartupAutoConnect, applyMultiDevicesPayload,
    getTargetPayload, sendAction, toggleTabletScreen, focusAccount,
    disconnectDevice, disconnectAllDevices, refreshDevicesAndAccounts,
    toggleMirror, toggleDeviceMirror, toggleWifi, toggleMute,
    launchAccount, resetPlacements, triggerPowerButton, triggerPurgeCache, triggerResetAdb,
    wifi,
    publicApi,
  };
}
