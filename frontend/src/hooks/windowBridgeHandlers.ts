import type { Dispatch, MutableRefObject, SetStateAction } from 'react';
import type {
  ActiveGameWindow,
  AlmanaxDay,
  CaptureStatusPayload,
  CustomPresetData,
  DetectedAccountStatus,
  DeviceInfo,
  DeviceVitals,
  DiagnosticReport,
  DiscoveredLanDevice,
  MouseInfo,
  MultiDeviceItem,
  QrPairingData,
  QrPairingStatus,
  RightTabId,
  SavedDevice,
  TeamPreset,
  ToastAction,
  ToastMessage,
  UpdateAvailableInfo,
  UpdateCheckResult,
  UpdateProgressState,
  UsbDebugStatus,
  VideoCodecId,
} from '../types/dtsync';
import { postIpcAction, safeSetStorage } from '../utils/storage';
import type { StartupAutoConnectRefs } from './deviceSyncHelpers';
import { DEFAULT_DEVICE_INFO, DEFAULT_MOUSE_INFO, DEFAULT_VITALS } from './dtsyncDefaults';
import type { ActiveModalId, GuideBrand, WifiTabMode } from './dtsyncTypes';
import {
  areActiveGameWindowsEqual,
  shallowEqualDeviceInfo,
  shallowEqualMouseInfo,
  shallowEqualVitals,
} from './hotkeyUtils';
import type { SettingsHydratorTargets } from './settingsHydrator';

export interface WindowBridgeParams {
  tRef: MutableRefObject<(key: string, fallback?: string) => string>;
  appendLog: (msg: string) => void;
  showToast: (
    msg: string,
    type?: ToastMessage['type'],
    durationMs?: number,
    actions?: ToastAction[],
  ) => void;
  hydratorTargets: SettingsHydratorTargets;
  setVitals: Dispatch<SetStateAction<DeviceVitals>>;
  setLiveFps: Dispatch<SetStateAction<string>>;
  setActiveGameWindows: Dispatch<SetStateAction<ActiveGameWindow[]>>;
  setIsScreenOff: Dispatch<SetStateAction<boolean>>;
  setDeviceInfo: Dispatch<SetStateAction<DeviceInfo>>;
  setIsWifiMode: Dispatch<SetStateAction<boolean>>;
  setMouseInfo: Dispatch<SetStateAction<MouseInfo>>;
  setIsMirrorActive: Dispatch<SetStateAction<boolean>>;
  setAlmanaxDays: Dispatch<SetStateAction<AlmanaxDay[]>>;
  setSelectedAlmanaxDay: Dispatch<SetStateAction<AlmanaxDay | null>>;
  setActiveModal: Dispatch<SetStateAction<ActiveModalId>>;
  setAccountsDetected: Dispatch<SetStateAction<DetectedAccountStatus[]>>;
  setIsAutoRotation: Dispatch<SetStateAction<boolean>>;
  setRunningAccounts: Dispatch<SetStateAction<Record<string, boolean>>>;
  setCustomPresets: Dispatch<SetStateAction<Record<string, CustomPresetData>>>;
  setLanScanResults: Dispatch<SetStateAction<DiscoveredLanDevice[]>>;
  setIsScanningLan: Dispatch<SetStateAction<boolean>>;
  setSavedDevices: Dispatch<SetStateAction<SavedDevice[]>>;
  setTeams: Dispatch<SetStateAction<TeamPreset[]>>;
  setActiveTeamIdState: Dispatch<SetStateAction<string>>;
  setQrData: Dispatch<SetStateAction<QrPairingData | null>>;
  setQrStatus: Dispatch<SetStateAction<QrPairingStatus>>;
  setIsLayoutPersistent: Dispatch<SetStateAction<boolean>>;
  setIsAutoMaximize: Dispatch<SetStateAction<boolean>>;
  setAccountAliases: Dispatch<SetStateAction<Record<string, string>>>;
  scopedAliasesRef: MutableRefObject<Record<string, string>>;
  setAccountOrder: Dispatch<SetStateAction<number[]>>;
  setAlmanaxDrawerOpen: Dispatch<SetStateAction<boolean>>;
  setActiveRightTabState: Dispatch<SetStateAction<RightTabId>>;
  setIsLogsOpenState: Dispatch<SetStateAction<boolean>>;
  setCloneTipSlot: Dispatch<SetStateAction<number | null>>;
  setCloneProgress: Dispatch<SetStateAction<{
    slot: number;
    serial: string;
    percent: number;
    label: string;
  } | null>>;
  cloneClearTimerRef: MutableRefObject<number | null>;
  setIsMiniHudModeState: Dispatch<SetStateAction<boolean>>;
  setCaptureStatus: Dispatch<SetStateAction<CaptureStatusPayload>>;
  setIsStartingRecording: Dispatch<SetStateAction<boolean>>;
  recordingStartTimerRef: MutableRefObject<number | null>;
  wasRecordingRef: MutableRefObject<boolean>;
  setInstantReplay: Dispatch<SetStateAction<boolean>>;
  instantReplayRef: MutableRefObject<boolean>;
  setPcRecAudio: Dispatch<SetStateAction<boolean>>;
  setUpdateAvailable: Dispatch<SetStateAction<UpdateAvailableInfo | null>>;
  setUpdateCheckResult: Dispatch<SetStateAction<UpdateCheckResult | null>>;
  setUpdateProgress: Dispatch<SetStateAction<UpdateProgressState | null>>;
  setIsCheckingUpdate: Dispatch<SetStateAction<boolean>>;
  setDiagnosticReport: Dispatch<SetStateAction<DiagnosticReport | null>>;
  setIsRunningDiagnostic: Dispatch<SetStateAction<boolean>>;
  setUsbDebugStatus: Dispatch<SetStateAction<UsbDebugStatus | null>>;
  setIsTestingUsb: Dispatch<SetStateAction<boolean>>;
  setIsBatteryProtected: Dispatch<SetStateAction<boolean>>;
  setIsBatteryUnrestricted: Dispatch<SetStateAction<boolean>>;
  isBatteryUnrestrictedRef: MutableRefObject<boolean>;
  setIsMuted: Dispatch<SetStateAction<boolean>>;
  setGuideBrand: Dispatch<SetStateAction<GuideBrand>>;
  multiDevicesRef: MutableRefObject<MultiDeviceItem[]>;
  deviceInfoRef: MutableRefObject<DeviceInfo>;
  savedDevicesRef: MutableRefObject<SavedDevice[]>;
  wifiPairIpRef: MutableRefObject<string>;
  wifiDetectedIpRef: MutableRefObject<string>;
  wifiPairPortRef: MutableRefObject<string>;
  wifiPairCodeRef: MutableRefObject<string>;
  wifiPortRef: MutableRefObject<string>;
  multiDevicesArrivedRef: MutableRefObject<boolean>;
  pendingMultiDevicesRef: MutableRefObject<MultiDeviceItem[] | null>;
  autoConnectRefs: StartupAutoConnectRefs;
  flushStartupAutoConnect: (
    nextList: SavedDevice[],
    connected: MultiDeviceItem[],
    currentWifiIp: string,
  ) => void;
  applyMultiDevicesPayload: (list: MultiDeviceItem[]) => void;
  openWifiConnectModal: (initialTab?: WifiTabMode | unknown) => void;
  openAlmanaxDetailModal: (day: AlmanaxDay) => void;
  loadAlmanaxData: (forceRefresh?: boolean) => void;
  connectSavedDevice: (dev: SavedDevice) => void;
  deleteSavedDevice: (id: string) => void;
  refreshDevicesAndAccounts: () => void;
  toggleMirror: () => void;
  toggleDeviceMirror: (serial: string) => void;
  toggleTabletScreen: () => void;
  toggleWifi: () => void;
  toggleBatteryProtect: () => void;
  toggleBatteryUnrestricted: () => void;
  toggleMute: () => void;
  toggleLayoutPersistence: () => void;
  toggleAutoMaximize: () => void;
  togglePhysicalKeyboard: () => void;
  toggleImePolicyLocal: () => void;
  launchAccount: (userId: number, name: string, slot?: number, deviceSerial?: string) => void;
  resetPlacements: () => void;
  triggerPowerButton: () => void;
  triggerPurgeCache: () => void;
  triggerResetAdb: () => void;
  regenerateQrCode: () => void;
  disconnectDevice: (serial: string) => void;
  disconnectAllDevices: () => void;
  selectCodec: (codec: VideoCodecId) => void;
  pairWirelessDebugging: (ip: string, pairPort: number, code: string, connectPort?: number) => void;
  connectWifiDirect: (ip: string, port?: number) => void;
}

export function registerTelemetryWindowHandlers(
  win: Record<string, unknown>,
  apiRef: MutableRefObject<WindowBridgeParams>,
  thermalWarnedRef: MutableRefObject<boolean>,
): void {
  win.appendLog = (msg: string) => apiRef.current.appendLog(msg);
  win.updateVitals = (v: DeviceVitals) => {
    const api = apiRef.current;
    const next = v || DEFAULT_VITALS;
    api.setVitals((prev) => (shallowEqualVitals(prev, next) ? prev : next));
    const hasLiveDevice =
      next.battery_percent !== null ||
      next.temperature_c !== null ||
      api.multiDevicesRef.current.length > 0 ||
      api.deviceInfoRef.current.is_connected;
    if (hasLiveDevice && typeof next.is_battery_protected_80 === 'boolean') {
      api.setIsBatteryProtected(next.is_battery_protected_80);
    }
    if (typeof next.temperature_c === 'number') {
      if (next.temperature_c >= 40.5 && !thermalWarnedRef.current) {
        thermalWarnedRef.current = true;
        api.showToast(
          api.tRef
            .current(
              'toast_thermal_warn',
              "Chauffe détectée ({temp} °C) : pensez au Bypass 80% ou à éteindre l'écran de la tablette.",
            )
            .replace('{temp}', next.temperature_c.toFixed(1)),
          'warn',
          6000,
        );
      } else if (next.temperature_c <= 38.0 && thermalWarnedRef.current) {
        thermalWarnedRef.current = false;
      }
    }
  };
  win.updateCaptureStatus = (payload: CaptureStatusPayload) => {
    const api = apiRef.current;
    if (!payload) return;
    if (api.recordingStartTimerRef.current !== null) {
      window.clearTimeout(api.recordingStartTimerRef.current);
      api.recordingStartTimerRef.current = null;
    }
    api.setIsStartingRecording(false);
    const wasRecording = api.wasRecordingRef.current;
    api.wasRecordingRef.current = Boolean(payload.is_recording);
    api.setCaptureStatus(payload);
    if (typeof payload.replay_enabled === 'boolean') {
      api.instantReplayRef.current = payload.replay_enabled;
      api.setInstantReplay(payload.replay_enabled);
    }
    if (typeof payload.pc_rec_audio_enabled === 'boolean') {
      api.setPcRecAudio(payload.pc_rec_audio_enabled);
    }
    if (wasRecording && !payload.is_recording) {
      api.showToast(
        api.tRef.current('toast_video_saved', 'Vidéo enregistrée avec succès.'),
        'success',
        4800,
        [
          {
            label: api.tRef.current('btn_folder', 'Dossier'),
            onClick: () => postIpcAction('open_capture_dir'),
          },
        ],
      );
    }
  };
  win.updateAppUpdateAvailable = (info: UpdateAvailableInfo) => {
    const api = apiRef.current;
    api.setIsCheckingUpdate(false);
    if (info?.version) {
      api.setUpdateAvailable(info);
      api.setUpdateCheckResult({ up_to_date: false, latest_version: info.version });
    }
  };
  win.updateAppUpdateCheckResult = (res: UpdateCheckResult) => {
    const api = apiRef.current;
    api.setIsCheckingUpdate(false);
    if (res) api.setUpdateCheckResult(res);
  };
  win.updateAppUpdateProgress = (p: UpdateProgressState) => {
    if (p) apiRef.current.setUpdateProgress(p);
  };
  win.updateDiagnosticResult = (report: DiagnosticReport) => {
    apiRef.current.setIsRunningDiagnostic(false);
    if (report) apiRef.current.setDiagnosticReport(report);
  };
  win.updateUsbDebugStatus = (status: UsbDebugStatus) => {
    apiRef.current.setIsTestingUsb(false);
    if (status) apiRef.current.setUsbDebugStatus(status);
  };
  win.updateAccountState = (userId: number, isRunning: boolean, serial?: string) => {
    apiRef.current.setRunningAccounts((prev) => ({
      ...prev,
      [serial ? `${serial}:${userId}` : String(userId)]: Boolean(isRunning),
    }));
  };
  win.updateLiveFps = (fpsText: string) => {
    const next = fpsText || '--';
    apiRef.current.setLiveFps((prev) => (prev === next ? prev : next));
  };
  win.updateActiveWindows = (list: ActiveGameWindow[]) => {
    const next = Array.isArray(list) ? list : [];
    apiRef.current.setActiveGameWindows((prev) =>
      areActiveGameWindowsEqual(prev, next) ? prev : next,
    );
  };
  win.updateTabletScreenState = (off: boolean) => apiRef.current.setIsScreenOff(Boolean(off));
  win.updateDeviceInfo = (info: DeviceInfo) => {
    const safe = info || DEFAULT_DEVICE_INFO;
    apiRef.current.setDeviceInfo((prev) => (shallowEqualDeviceInfo(prev, safe) ? prev : safe));
    apiRef.current.setIsWifiMode(
      Boolean(safe.is_connected && safe.connection_type?.toLowerCase().includes('wi-fi')),
    );
  };
  win.updateMouseInfo = (info: MouseInfo) => {
    const safe = info || DEFAULT_MOUSE_INFO;
    apiRef.current.setMouseInfo((prev) => (shallowEqualMouseInfo(prev, safe) ? prev : safe));
  };
  win.updateMirrorState = (active: boolean) => apiRef.current.setIsMirrorActive(Boolean(active));
  win.updateAlmanaxData = (days: AlmanaxDay[]) => {
    const list = Array.isArray(days) ? days : [];
    apiRef.current.setAlmanaxDays(list);
    if (win._autoOpenDetail && (list[1] || list[0])) {
      win._autoOpenDetail = false;
      apiRef.current.setSelectedAlmanaxDay(list[1] || list[0]);
      apiRef.current.setActiveModal('almanax-detail');
    }
  };
  win.updateAccountsDetected = (list: DetectedAccountStatus[]) => {
    apiRef.current.setAccountsDetected(Array.isArray(list) ? list : []);
  };
  win.updateAutoRotationState = (auto: boolean) =>
    apiRef.current.setIsAutoRotation(Boolean(auto));
}

export function registerModalAndActionWindowHandlers(
  win: Record<string, unknown>,
  apiRef: MutableRefObject<WindowBridgeParams>,
): void {
  win.switchRightTab = (tab: string) => {
    if (tab === 'almanax') {
      apiRef.current.setAlmanaxDrawerOpen(true);
      apiRef.current.setActiveRightTabState('almanax');
      postIpcAction('fetch_almanax', { force: false });
    } else if (
      tab === 'maintenance' ||
      tab === 'screen' ||
      tab === 'quality' ||
      tab === 'daily'
    ) {
      apiRef.current.setAlmanaxDrawerOpen(false);
      apiRef.current.setActiveRightTabState(tab as RightTabId);
    }
  };
  win.toggleLogs = (force?: boolean) => {
    apiRef.current.setIsLogsOpenState((prev) => (typeof force === 'boolean' ? force : !prev));
  };
  const closeAccountGuide = () =>
    apiRef.current.setActiveModal((p) => (p === 'account-guide' ? null : p));
  win.openAccountGuideModal = () => apiRef.current.setActiveModal('account-guide');
  win.closeAccountGuideModal = closeAccountGuide;
  win.openIslandGuideModal = () => apiRef.current.setActiveModal('account-guide');
  win.closeIslandGuideModal = closeAccountGuide;
  win.openCloneGuideModal = () => apiRef.current.setActiveModal('account-guide');
  win.closeCloneGuideModal = closeAccountGuide;
  win.openCloneReadyModal = (slot = 4) => apiRef.current.setCloneTipSlot(slot);
  win.updateCloneProgress = (payload: {
    slot: number;
    serial?: string;
    percent: number;
    label: string;
    completed?: boolean;
    failed?: boolean;
  }) => {
    const api = apiRef.current;
    if (!payload) return;
    if (payload.failed) {
      api.setCloneProgress(null);
      api.showToast(
        payload.label ||
          'Échec de création ou activation du clone (vérifiez le dossier tools/jre et les Options développeur).',
        'warn',
        9000,
      );
      return;
    }
    if (payload.completed) {
      const completedSlot = payload.slot || 2;
      const cloneNum = Math.max(1, completedSlot - 1);
      api.setCloneProgress({
        slot: completedSlot,
        serial: payload.serial || '',
        percent: 100,
        label: payload.label || 'Compte opérationnel !',
      });
      api.setCloneTipSlot(completedSlot);
      api.showToast(
        `DOFUS Touch #${cloneNum} prêt (Compte ${completedSlot}) ! À la 1re connexion, choisissez DOFUS Touch #${cloneNum} puis « Une seule fois ».`,
        'success',
        7500,
      );
      if (api.cloneClearTimerRef.current !== null) {
        window.clearTimeout(api.cloneClearTimerRef.current);
      }
      api.cloneClearTimerRef.current = window.setTimeout(() => {
        api.cloneClearTimerRef.current = null;
        api.setCloneProgress(null);
        postIpcAction('refresh_accounts');
      }, 900);
      return;
    }
    api.setCloneProgress({
      slot: payload.slot || 2,
      serial: payload.serial || '',
      percent: payload.percent || 10,
      label: payload.label || 'Initialisation...',
    });
  };
  win.openUsbGuideModal = () => apiRef.current.setActiveModal('usb-guide');
  win.toggleMiniHudFromTray = () => {
    apiRef.current.setIsMiniHudModeState((prev) => {
      const next = !prev;
      safeSetStorage('dtsync_mini_hud_mode', String(next));
      postIpcAction('set_mini_hud_mode', { enabled: next });
      if (next) postIpcAction('get_active_windows');
      return next;
    });
  };
  win.closeUsbGuideModal = () =>
    apiRef.current.setActiveModal((p) => (p === 'usb-guide' ? null : p));
  win.openWifiConnectModal = (tab?: WifiTabMode | unknown) =>
    apiRef.current.openWifiConnectModal(tab);
  win.closeWifiConnectModal = () =>
    apiRef.current.setActiveModal((p) => (p === 'wifi' ? null : p));
  win.openAlmanaxDetailModal = (day: AlmanaxDay) => apiRef.current.openAlmanaxDetailModal(day);
  win.closeAlmanaxDetailModal = () =>
    apiRef.current.setActiveModal((p) => (p === 'almanax-detail' ? null : p));
  win.loadAlmanaxData = (force?: boolean) => apiRef.current.loadAlmanaxData(force);
}
