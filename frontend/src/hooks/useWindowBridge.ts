import { useEffect, useRef } from 'react';
import type {
  CustomPresetData,
  DiscoveredLanDevice,
  MultiDeviceItem,
  QrPairingData,
  QrPairingStatus,
  SavedDevice,
  TeamPreset,
  VideoCodecId,
} from '../types/dtsync';
import { postIpcAction, safeGetStorage } from '../utils/storage';
import type { GuideBrand } from './dtsyncTypes';
import { parseSavedHotkey } from './hotkeyUtils';
import { applyAppSettings } from './settingsHydrator';
import {
  registerModalAndActionWindowHandlers,
  registerTelemetryWindowHandlers,
  type WindowBridgeParams,
} from './windowBridgeHandlers';

export type { WindowBridgeParams };

export function useWindowBridge(params: WindowBridgeParams): void {
  const apiRef = useRef<WindowBridgeParams>(params);
  apiRef.current = params;
  const thermalWarnedRef = useRef(false);

  useEffect(() => {
    const win = window as unknown as Record<string, unknown>;
    const applySettings = (settings: Record<string, string>) => {
      applyAppSettings(settings, apiRef.current.hydratorTargets);
    };

    registerTelemetryWindowHandlers(win, apiRef, thermalWarnedRef);
    registerModalAndActionWindowHandlers(win, apiRef);

    win.flushPendingMultiDevices = () => {
      if ((win._isEditingDeviceName as boolean) === true) return;
      const queued = apiRef.current.pendingMultiDevicesRef.current;
      if (queued) {
        apiRef.current.pendingMultiDevicesRef.current = null;
        apiRef.current.applyMultiDevicesPayload(queued);
      }
    };
    win.updateMultiDevices = (list: MultiDeviceItem[]) => {
      const nextArr = Array.isArray(list) ? list : [];
      const editingSerial = win._editingDeviceSerial as string | null | undefined;
      if ((win._isEditingDeviceName as boolean) === true) {
        const editedDeviceMissing =
          Boolean(editingSerial) && !nextArr.some((d) => d.serial === editingSerial);
        if (!editedDeviceMissing) {
          apiRef.current.pendingMultiDevicesRef.current = nextArr;
          return;
        }
        win._isEditingDeviceName = false;
        win._editingDeviceSerial = null;
      }
      apiRef.current.pendingMultiDevicesRef.current = null;
      apiRef.current.applyMultiDevicesPayload(nextArr);
    };

    win.updateCustomPresets = (presets: Record<string, CustomPresetData>) => {
      apiRef.current.setCustomPresets(presets || {});
    };
    win.updateLanScanResults = (list: DiscoveredLanDevice[], stillScanning = false) => {
      apiRef.current.setLanScanResults(Array.isArray(list) ? list : []);
      apiRef.current.setIsScanningLan(Boolean(stillScanning));
    };
    win.updateSavedDevices = (list: SavedDevice[]) => {
      const api = apiRef.current;
      const nextList = Array.isArray(list) ? list : [];
      api.setSavedDevices(nextList);
      if (!api.autoConnectRefs.startupAutoConnectDoneRef.current && nextList.length > 0) {
        if (api.multiDevicesArrivedRef.current) {
          api.flushStartupAutoConnect(
            nextList,
            api.multiDevicesRef.current,
            api.deviceInfoRef.current.wifi_ip || '',
          );
        } else {
          api.autoConnectRefs.pendingSavedAutoConnectRef.current = nextList;
          if (api.autoConnectRefs.startupAutoConnectTimerRef.current === null) {
            api.autoConnectRefs.startupAutoConnectTimerRef.current = window.setTimeout(() => {
              api.autoConnectRefs.startupAutoConnectTimerRef.current = null;
              if (api.autoConnectRefs.pendingSavedAutoConnectRef.current) {
                api.flushStartupAutoConnect(
                  api.autoConnectRefs.pendingSavedAutoConnectRef.current,
                  api.multiDevicesRef.current,
                  api.deviceInfoRef.current.wifi_ip || '',
                );
              }
            }, 2200);
          }
        }
      }
    };
    win.updateTeamsList = (list: TeamPreset[]) => {
      apiRef.current.setTeams(Array.isArray(list) ? list : []);
    };
    win.updateActiveTeamId = (id: string) => apiRef.current.setActiveTeamIdState(id || 'all');
    win.updateQrPairing = (data: QrPairingData) => {
      apiRef.current.setQrData(data || null);
      apiRef.current.setQrStatus('waiting');
    };
    win.updateQrPairingStatus = (status: QrPairingStatus) => {
      apiRef.current.setQrStatus(status || 'waiting');
      if (status === 'success') {
        apiRef.current.showToast(
          apiRef.current.tRef.current('toast_wifi_qr_ok', 'Appairage Wi-Fi QR réussi !'),
          'success',
        );
      }
    };
    win.updateLayoutPersistence = (enabled: boolean) =>
      apiRef.current.setIsLayoutPersistent(Boolean(enabled));
    win.updateAutoMaximize = (enabled: boolean) =>
      apiRef.current.setIsAutoMaximize(Boolean(enabled));
    win.updateAccountAliases = (aliases: Record<string, string>) => {
      apiRef.current.setAccountAliases({
        ...(aliases || {}),
        ...apiRef.current.scopedAliasesRef.current,
      });
    };
    win.updateAccountOrder = (order: number[]) => {
      if (Array.isArray(order) && order.length > 0) apiRef.current.setAccountOrder(order);
    };
    win.initAppSettings = applySettings;

    win.connectSavedDevice = (idOrDev: string | SavedDevice) => {
      const api = apiRef.current;
      if (typeof idOrDev === 'string') {
        const found = api.savedDevicesRef.current.find(
          (d) => d.id === idOrDev || d.ip === idOrDev,
        );
        if (found) api.connectSavedDevice(found);
      } else if (idOrDev) {
        api.connectSavedDevice(idOrDev);
      }
    };
    win.deleteSavedDevice = (id: string) => apiRef.current.deleteSavedDevice(id);
    win.refreshDevicesAndAccounts = () => apiRef.current.refreshDevicesAndAccounts();
    win.toggleMirror = () => apiRef.current.toggleMirror();
    win.toggleDeviceMirror = (serial: string) => apiRef.current.toggleDeviceMirror(serial);
    win.toggleTabletScreen = () => apiRef.current.toggleTabletScreen();
    win.toggleWifi = () => apiRef.current.toggleWifi();
    win.updateWifiState = (enabled: boolean) => apiRef.current.setIsWifiMode(Boolean(enabled));
    win.toggleBatteryProtect = () => apiRef.current.toggleBatteryProtect();
    win.updateBatteryProtectState = (enabled: boolean) =>
      apiRef.current.setIsBatteryProtected(Boolean(enabled));
    win.toggleBatteryUnrestricted = () => apiRef.current.toggleBatteryUnrestricted();
    win.updateBatteryUnrestrictedState = (enabled: boolean) => {
      const next = Boolean(enabled);
      apiRef.current.isBatteryUnrestrictedRef.current = next;
      apiRef.current.setIsBatteryUnrestricted(next);
    };
    win.toggleMute = () => apiRef.current.toggleMute();
    win.updateMuteState = (enabled: boolean) => apiRef.current.setIsMuted(Boolean(enabled));
    win.toggleLayoutPersistence = () => apiRef.current.toggleLayoutPersistence();
    win.toggleAutoMaximize = () => apiRef.current.toggleAutoMaximize();
    win.togglePhysicalKeyboard = () => apiRef.current.togglePhysicalKeyboard();
    win.toggleImePolicyLocal = () => apiRef.current.toggleImePolicyLocal();
    win.updateInstanceCrashed = (payload: {
      serial?: string;
      user_id: number;
      slot?: number;
      name?: string;
    }) => {
      const api = apiRef.current;
      if (!payload || typeof payload.user_id !== 'number') return;
      const slotNum = payload.slot || 1;
      const labelName = payload.name || `Compte ${slotNum}`;
      const msg = api.tRef
        .current('toast_crash_title', 'Session fermée de façon inattendue : {name} (F{slot})')
        .replace('{name}', labelName)
        .replace('{slot}', String(slotNum));
      api.showToast(msg, 'warn', 9000, [
        {
          label: api.tRef.current('btn_crash_relaunch', 'Relancer'),
          onClick: () =>
            api.launchAccount(payload.user_id, labelName, slotNum, payload.serial || undefined),
        },
      ]);
    };
    win.updateCaptureSaved = (payload: { path?: string; count?: number }) => {
      const api = apiRef.current;
      const cnt = payload?.count ?? 1;
      const msg =
        cnt > 1
          ? api.tRef
              .current('toast_multi_capture_saved', '{count} capture(s) enregistrée(s)')
              .replace('{count}', String(cnt))
          : api.tRef.current('toast_capture_saved', 'Capture enregistrée.');
      api.showToast(msg, 'success', 5500, [
        {
          label: api.tRef.current('btn_open_file', 'Ouvrir'),
          onClick: () => postIpcAction('open_capture_file'),
        },
        {
          label: api.tRef.current('btn_open_folder', 'Dossier'),
          onClick: () => postIpcAction('open_capture_dir'),
        },
      ]);
    };
    win.resetPlacements = () => apiRef.current.resetPlacements();
    win.triggerPowerButton = () => apiRef.current.triggerPowerButton();
    win.triggerPurgeCache = () => apiRef.current.triggerPurgeCache();
    win.triggerResetAdb = () => apiRef.current.triggerResetAdb();
    win.switchGuideBrand = (b: GuideBrand) => apiRef.current.setGuideBrand(b);
    win.regenerateQrCode = () => apiRef.current.regenerateQrCode();
    win.disconnectDevice = (serial: string) => apiRef.current.disconnectDevice(serial);
    win.disconnectAllDevices = () => apiRef.current.disconnectAllDevices();
    win.setVideoCodec = (codec: VideoCodecId) => apiRef.current.selectCodec(codec);
    win.triggerPairWifiConnect = () => {
      const api = apiRef.current;
      const ipInput = document.getElementById('wifi-pair-ip') as HTMLInputElement | null;
      const portInput = document.getElementById('wifi-pair-port') as HTMLInputElement | null;
      const codeInput = document.getElementById('wifi-pair-code') as HTMLInputElement | null;
      const ip = (
        ipInput?.value ||
        api.wifiPairIpRef.current ||
        api.wifiDetectedIpRef.current ||
        ''
      ).trim();
      const pairPort = parseInt(portInput?.value || api.wifiPairPortRef.current || '37000', 10);
      const code = (codeInput?.value || api.wifiPairCodeRef.current || '').trim();
      const connectPort = parseInt(api.wifiPortRef.current || '5555', 10);
      if (!ip) return;
      if (code) api.pairWirelessDebugging(ip, pairPort, code, connectPort);
      else api.connectWifiDirect(ip, connectPort);
    };

    // Hydrate from pre-injected window.__INITIAL_APP_SETTINGS__ once on mount
    if (window.__INITIAL_APP_SETTINGS__) {
      applySettings(window.__INITIAL_APP_SETTINGS__);
    }

    // Drain any Rust evaluate_script calls queued before React mounted
    const queue = win.__dtsyncQueue as Array<[string, unknown[]]> | undefined;
    if (Array.isArray(queue) && queue.length > 0) {
      win.__dtsyncQueue = [];
      for (const [fnName, args] of queue) {
        const fn = win[fnName];
        if (typeof fn === 'function') {
          (fn as (...a: unknown[]) => void)(...(args || []));
        }
      }
    }

    // Push saved initial hotkeys if Rust has not received them yet
    const initCycle = parseSavedHotkey(
      safeGetStorage('dtsync_cycle_hotkey') || safeGetStorage('krosmosync_cycle_hotkey'),
      '²',
      0xde,
    );
    postIpcAction('set_cycle_hotkey', { vk: initCycle.vk, key_name: initCycle.name });
  }, []);
}
