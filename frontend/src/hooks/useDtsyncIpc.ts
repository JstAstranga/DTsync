import React, { createContext, useContext, useEffect, useMemo, useRef } from 'react';
import type { Dispatch, SetStateAction } from 'react';
import { postIpcAction } from '../utils/storage';
import { useI18n } from '../components/I18nProvider';
import { useTheme } from '../components/ThemeProvider';
import { keyEventToVk, type CameraZoomId } from './hotkeyUtils';
import type {
  ActiveModalId,
  DeleteCloneTarget,
  DtsyncContextValue,
  DtsyncLogsContextValue,
  DtsyncTelemetryContextValue,
  DtsyncToastsContextValue,
  DtsyncWifiDraftContextValue,
  GuideBrand,
  MirrorScreenPolicy,
  RemoveDeviceTarget,
  WifiTabMode,
} from './dtsyncTypes';
import { useToastAndLogs, type AppendLogHandlers } from './useToastAndLogs';
import { useDevicesAndWifi } from './useDevicesAndWifi';
import { useSettingsState } from './useSettingsState';
import { useCaptureAndModals } from './useCaptureAndModals';
import { useCustomPresets } from './useCustomPresets';
import { useTeamsAndPlanner } from './useTeamsAndPlanner';
import { useHotkeysAndShortcuts } from './useHotkeysAndShortcuts';
import { useWindowBridge } from './useWindowBridge';

export { keyEventToVk, type CameraZoomId };
export type {
  MirrorScreenPolicy,
  ActiveModalId,
  GuideBrand,
  WifiTabMode,
  DeleteCloneTarget,
  RemoveDeviceTarget,
  DtsyncContextValue,
  DtsyncLogsContextValue,
  DtsyncTelemetryContextValue,
  DtsyncToastsContextValue,
  DtsyncWifiDraftContextValue,
};

const DtsyncLogsContext = createContext<DtsyncLogsContextValue | null>(null);
const DtsyncTelemetryContext = createContext<DtsyncTelemetryContextValue | null>(null);
const DtsyncToastsContext = createContext<DtsyncToastsContextValue | null>(null);
const DtsyncWifiDraftContext = createContext<DtsyncWifiDraftContextValue | null>(null);
const DtsyncContext = createContext<DtsyncContextValue | null>(null);

export const DtsyncProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const { t, hydrateLang } = useI18n();
  const { hydrateTheme } = useTheme();
  const tRef = useRef(t);
  tRef.current = t;
  const hydrateLangRef = useRef(hydrateLang);
  hydrateLangRef.current = hydrateLang;
  const hydrateThemeRef = useRef(hydrateTheme);
  hydrateThemeRef.current = hydrateTheme;

  const logHandlersRef = useRef<AppendLogHandlers | null>(null);
  const setActiveModalRef = useRef<Dispatch<SetStateAction<ActiveModalId>> | null>(null);

  const toastAndLogs = useToastAndLogs({ tRef, logHandlersRef });

  const devices = useDevicesAndWifi({
    showToast: toastAndLogs.showToast,
    tRef,
    setActiveModalRef,
  });

  const hasActiveSession =
    Object.values(devices.publicApi.runningAccounts).some(Boolean) ||
    devices.publicApi.isMirrorActive ||
    Object.values(devices.publicApi.deviceMirrorStates).some(Boolean);

  const settings = useSettingsState({
    showToast: toastAndLogs.showToast,
    tRef,
    getTargetPayload: devices.getTargetPayload,
    sendAction: devices.sendAction,
    applyAllDevicesRef: devices.applyAllDevicesRef,
    multiDevicesRef: devices.multiDevicesRef,
    multiDevices: devices.multiDevices,
    deviceSourceFilter: devices.publicApi.deviceSourceFilter,
    deviceInfo: devices.deviceInfo,
    hasActiveSession,
  });

  const captureAndModals = useCaptureAndModals({
    showToast: toastAndLogs.showToast,
    getTargetPayload: devices.getTargetPayload,
    targetDeviceSerialRef: devices.targetDeviceSerialRef,
    setTargetDeviceSerial: devices.setTargetDeviceSerial,
    setDeviceSourceFilterState: devices.setDeviceSourceFilterState,
    setIsTestingUsb: devices.wifi.setIsTestingUsb,
  });
  setActiveModalRef.current = captureAndModals.setActiveModal;

  logHandlersRef.current = {
    setDeviceMirrorStates: devices.setDeviceMirrorStates,
    setIsMirrorActive: devices.setIsMirrorActive,
    setIsFlushingRam: devices.setIsFlushingRam,
    setLastRamFlushSummary: devices.setLastRamFlushSummary,
    ramFlushTimerRef: devices.ramFlushTimerRef,
    setActiveModal: captureAndModals.setActiveModal,
    setWifiDetectedIp: devices.wifi.setWifiDetectedIp,
    setWifiPairIp: devices.wifi.setWifiPairIp,
  };

  const customPresetsHook = useCustomPresets({
    showToast: toastAndLogs.showToast,
    sendAction: devices.sendAction,
    applyAllDevicesRef: devices.applyAllDevicesRef,
    multiDevicesCount: devices.multiDevices.length,
    videoCodecRef: settings.videoCodecRef,
    qualityPresetRef: settings.qualityPresetRef,
    displayModeRef: settings.displayModeRef,
    cameraZoomRef: settings.cameraZoomRef,
    setQualityPreset: settings.setQualityPreset,
    setVideoCodec: settings.setVideoCodec,
    setDisplayMode: settings.setDisplayMode,
    setCameraZoomState: settings.setCameraZoomState,
    scheduleApplyConfigAll: settings.scheduleApplyConfigAll,
    setActiveModal: captureAndModals.setActiveModal,
    markPendingNextLaunchChange: settings.markPendingNextLaunchChange,
  });

  const teamsAndPlanner = useTeamsAndPlanner({
    showToast: toastAndLogs.showToast,
    tRef,
    setActiveModal: captureAndModals.setActiveModal,
    setEditingTeam: captureAndModals.setEditingTeam,
    setDeletingTeam: captureAndModals.setDeletingTeam,
  });

  const hotkeys = useHotkeysAndShortcuts({
    showToast: toastAndLogs.showToast,
    tRef,
    multiDevicesRef: devices.multiDevicesRef,
    deviceInfoRef: devices.deviceInfoRef,
    accountsDetectedRef: devices.accountsDetectedRef,
    accountOrderRef: devices.accountOrderRef,
    toggleTabletScreen: devices.toggleTabletScreen,
    focusAccount: devices.focusAccount,
    activeModalRef: captureAndModals.activeModalRef,
    setActiveModal: captureAndModals.setActiveModal,
    closeModal: captureAndModals.closeModal,
    cloneTipSlotRef: captureAndModals.cloneTipSlotRef,
    setCloneTipSlot: captureAndModals.setCloneTipSlot,
    isAlmanaxDrawerOpenRef: teamsAndPlanner.isAlmanaxDrawerOpenRef,
    setAlmanaxDrawerOpen: teamsAndPlanner.setAlmanaxDrawerOpen,
  });

  useWindowBridge({
    tRef,
    appendLog: toastAndLogs.appendLog,
    showToast: toastAndLogs.showToast,
    hydratorTargets: {
      hydrateThemeRef,
      hydrateLangRef,
      ...settings.hydratorSetters,
      scopedAliasesRef: devices.scopedAliasesRef,
      setAccountAliases: devices.setAccountAliases,
      setTeamNotes: teamsAndPlanner.setTeamNotes,
      setAccountClasses: teamsAndPlanner.setAccountClasses,
      setCycleHotkey: hotkeys.setCycleHotkey,
      setSlotHotkeys: hotkeys.setSlotHotkeys,
    },
    setVitals: devices.setVitals,
    setLiveFps: devices.setLiveFps,
    setActiveGameWindows: devices.setActiveGameWindows,
    setIsScreenOff: devices.setIsScreenOff,
    setDeviceInfo: devices.setDeviceInfo,
    setIsWifiMode: devices.setIsWifiMode,
    setMouseInfo: devices.setMouseInfo,
    setIsMirrorActive: devices.setIsMirrorActive,
    setAlmanaxDays: teamsAndPlanner.setAlmanaxDays,
    setSelectedAlmanaxDay: captureAndModals.setSelectedAlmanaxDay,
    setActiveModal: captureAndModals.setActiveModal,
    setAccountsDetected: devices.setAccountsDetected,
    setRunningAccounts: devices.setRunningAccounts,
    setCustomPresets: customPresetsHook.setCustomPresets,
    setLanScanResults: devices.wifi.setLanScanResults,
    setIsScanningLan: devices.wifi.setIsScanningLan,
    setSavedDevices: devices.setSavedDevices,
    setTeams: teamsAndPlanner.setTeams,
    setActiveTeamIdState: teamsAndPlanner.setActiveTeamIdState,
    setQrData: devices.wifi.setQrData,
    setQrStatus: devices.wifi.setQrStatus,
    setAccountAliases: devices.setAccountAliases,
    scopedAliasesRef: devices.scopedAliasesRef,
    setAccountOrder: devices.setAccountOrder,
    setAlmanaxDrawerOpen: teamsAndPlanner.setAlmanaxDrawerOpen,
    setActiveRightTabState: teamsAndPlanner.setActiveRightTabState,
    setIsLogsOpenState: toastAndLogs.setIsLogsOpenState,
    setCloneTipSlot: captureAndModals.setCloneTipSlot,
    setCloneProgress: captureAndModals.setCloneProgress,
    cloneClearTimerRef: captureAndModals.cloneClearTimerRef,
    setCaptureStatus: captureAndModals.setCaptureStatus,
    setIsStartingRecording: captureAndModals.setIsStartingRecording,
    recordingStartTimerRef: captureAndModals.recordingStartTimerRef,
    wasRecordingRef: captureAndModals.wasRecordingRef,
    setUpdateAvailable: captureAndModals.setUpdateAvailable,
    setUpdateCheckResult: captureAndModals.setUpdateCheckResult,
    setUpdateProgress: captureAndModals.setUpdateProgress,
    setIsCheckingUpdate: captureAndModals.setIsCheckingUpdate,
    setDiagnosticReport: captureAndModals.setDiagnosticReport,
    setIsRunningDiagnostic: captureAndModals.setIsRunningDiagnostic,
    setUsbDebugStatus: devices.wifi.setUsbDebugStatus,
    setIsTestingUsb: devices.wifi.setIsTestingUsb,
    setIsMuted: devices.setIsMuted,
    setGuideBrand: devices.wifi.setGuideBrand,
    multiDevicesRef: devices.multiDevicesRef,
    deviceInfoRef: devices.deviceInfoRef,
    savedDevicesRef: devices.savedDevicesRef,
    wifiPairIpRef: devices.wifi.wifiPairIpRef,
    wifiDetectedIpRef: devices.wifi.wifiDetectedIpRef,
    wifiPairPortRef: devices.wifi.wifiPairPortRef,
    wifiPairCodeRef: devices.wifi.wifiPairCodeRef,
    wifiPortRef: devices.wifi.wifiPortRef,
    multiDevicesArrivedRef: devices.multiDevicesArrivedRef,
    pendingMultiDevicesRef: devices.pendingMultiDevicesRef,
    autoConnectRefs: devices.autoConnectRefs,
    flushStartupAutoConnect: devices.flushStartupAutoConnect,
    applyMultiDevicesPayload: devices.applyMultiDevicesPayload,
    openWifiConnectModal: devices.wifi.openWifiConnectModal,
    openAlmanaxDetailModal: captureAndModals.openAlmanaxDetailModal,
    loadAlmanaxData: teamsAndPlanner.loadAlmanaxData,
    connectSavedDevice: devices.wifi.connectSavedDevice,
    deleteSavedDevice: devices.wifi.deleteSavedDevice,
    refreshDevicesAndAccounts: devices.refreshDevicesAndAccounts,
    toggleMirror: devices.toggleMirror,
    toggleDeviceMirror: devices.toggleDeviceMirror,
    toggleTabletScreen: devices.toggleTabletScreen,
    toggleWifi: devices.toggleWifi,
    toggleMute: devices.toggleMute,
    launchAccount: devices.launchAccount,
    resetPlacements: devices.resetPlacements,
    triggerPowerButton: devices.triggerPowerButton,
    triggerPurgeCache: devices.triggerPurgeCache,
    triggerResetAdb: devices.triggerResetAdb,
    regenerateQrCode: devices.wifi.regenerateQrCode,
    disconnectDevice: devices.disconnectDevice,
    disconnectAllDevices: devices.disconnectAllDevices,
    pairWirelessDebugging: devices.wifi.pairWirelessDebugging,
    connectWifiDirect: devices.wifi.connectWifiDirect,
    ...settings.bridgeActions,
  });

  // Initial backend sync calls
  useEffect(() => {
    postIpcAction('ui_ready');
    postIpcAction('get_app_settings');
    postIpcAction('get_saved_devices');
    postIpcAction('get_custom_presets');
    postIpcAction('get_teams');
    postIpcAction('get_capture_status');
    postIpcAction('fetch_almanax', { force: false });
    postIpcAction('get_active_windows');
  }, []);

  const logsValue = useMemo<DtsyncLogsContextValue>(
    () => ({
      logs: toastAndLogs.logs,
      isLogsOpen: toastAndLogs.isLogsOpen,
      setIsLogsOpen: toastAndLogs.setIsLogsOpen,
      logsHeight: toastAndLogs.logsHeight,
      setLogsHeight: toastAndLogs.setLogsHeight,
      appendLog: toastAndLogs.appendLog,
      clearLogs: toastAndLogs.clearLogs,
      showToast: toastAndLogs.showToast,
    }),
    [
      toastAndLogs.logs,
      toastAndLogs.isLogsOpen,
      toastAndLogs.setIsLogsOpen,
      toastAndLogs.logsHeight,
      toastAndLogs.setLogsHeight,
      toastAndLogs.appendLog,
      toastAndLogs.clearLogs,
      toastAndLogs.showToast,
    ],
  );

  const telemetryValue = useMemo<DtsyncTelemetryContextValue>(
    () => ({ vitals: devices.vitals, liveFps: devices.liveFps }),
    [devices.vitals, devices.liveFps],
  );

  const mainValue = useMemo<DtsyncContextValue>(
    () => ({
      ...toastAndLogs.publicApi,
      ...devices.publicApi,
      ...settings.publicApi,
      ...customPresetsHook.publicApi,
      ...teamsAndPlanner.publicApi,
      ...captureAndModals.publicApi,
      ...hotkeys.publicApi,
    }),
    [
      toastAndLogs.publicApi,
      devices.publicApi,
      settings.publicApi,
      customPresetsHook.publicApi,
      teamsAndPlanner.publicApi,
      captureAndModals.publicApi,
      hotkeys.publicApi,
    ],
  );

  const toastsValue = useMemo<DtsyncToastsContextValue>(
    () => ({ toasts: toastAndLogs.toasts, dismissToast: toastAndLogs.dismissToast }),
    [toastAndLogs.toasts, toastAndLogs.dismissToast],
  );

  const wifiDraftValue = useMemo<DtsyncWifiDraftContextValue>(
    () => ({
      wifiPairIp: devices.wifi.wifiPairIp,
      setWifiPairIp: devices.wifi.setWifiPairIp,
      wifiPort: devices.wifi.wifiPort,
      setWifiPort: devices.wifi.setWifiPort,
      wifiPairCode: devices.wifi.wifiPairCode,
      setWifiPairCode: devices.wifi.setWifiPairCode,
      wifiPairPort: devices.wifi.wifiPairPort,
      setWifiPairPort: devices.wifi.setWifiPairPort,
    }),
    [
      devices.wifi.wifiPairIp,
      devices.wifi.setWifiPairIp,
      devices.wifi.wifiPort,
      devices.wifi.setWifiPort,
      devices.wifi.wifiPairCode,
      devices.wifi.setWifiPairCode,
      devices.wifi.wifiPairPort,
      devices.wifi.setWifiPairPort,
    ],
  );

  return React.createElement(
    DtsyncLogsContext.Provider,
    { value: logsValue },
    React.createElement(
      DtsyncTelemetryContext.Provider,
      { value: telemetryValue },
      React.createElement(
        DtsyncToastsContext.Provider,
        { value: toastsValue },
        React.createElement(
          DtsyncWifiDraftContext.Provider,
          { value: wifiDraftValue },
          React.createElement(DtsyncContext.Provider, { value: mainValue }, children),
        ),
      ),
    ),
  );
};

export function useDtsyncWifiDraft(): DtsyncWifiDraftContextValue {
  const ctx = useContext(DtsyncWifiDraftContext);
  if (!ctx) throw new Error('useDtsyncWifiDraft must be used inside <DtsyncProvider>');
  return ctx;
}

export function useDtsyncToasts(): DtsyncToastsContextValue {
  const ctx = useContext(DtsyncToastsContext);
  if (!ctx) throw new Error('useDtsyncToasts must be used inside <DtsyncProvider>');
  return ctx;
}

export function useDtsyncLogs(): DtsyncLogsContextValue {
  const ctx = useContext(DtsyncLogsContext);
  if (!ctx) throw new Error('useDtsyncLogs must be used inside <DtsyncProvider>');
  return ctx;
}

export function useDtsyncTelemetry(): DtsyncTelemetryContextValue {
  const ctx = useContext(DtsyncTelemetryContext);
  if (!ctx) throw new Error('useDtsyncTelemetry must be used inside <DtsyncProvider>');
  return ctx;
}

export function useDtsync(): DtsyncContextValue {
  const ctx = useContext(DtsyncContext);
  if (!ctx) throw new Error('useDtsync must be used inside <DtsyncProvider>');
  return ctx;
}
