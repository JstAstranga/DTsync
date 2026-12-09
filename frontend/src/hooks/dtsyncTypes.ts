import type {
  ActiveGameWindow,
  AlmanaxDay,
  AudioFocusMode,
  CaptureStatusPayload,
  CloneProgressState,
  CustomPresetData,
  DailyPlannerState,
  DetectedAccountStatus,
  DeviceInfo,
  DeviceVitals,
  DiagnosticReport,
  DiscoveredLanDevice,
  DisplayModeId,
  LogEntry,
  MouseInfo,
  MultiDeviceItem,
  QrPairingData,
  QrPairingStatus,
  QualityPresetId,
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
import type { CameraZoomId } from './hotkeyUtils';

export type { CameraZoomId };

export type MirrorScreenPolicy = 'keep_on' | 'after_unlock' | 'immediate';

export type ActiveModalId =
  | null
  | 'wifi'
  | 'team'
  | 'delete-team'
  | 'delete-clone'
  | 'remove-device'
  | 'save-preset'
  | 'usb-guide'
  | 'account-guide'
  | 'fairplay'
  | 'almanax-detail'
  | 'diagnostic'
  | 'shortcuts'
  | 'update';

export type GuideBrand = 'samsung' | 'xiaomi' | 'pixel' | 'honor';
export type WifiTabMode = 'auto' | 'qr' | 'manual';

export interface DeleteCloneTarget {
  userId: number;
  slot: number;
  name: string;
  serial?: string;
}

export interface RemoveDeviceTarget {
  serial: string;
  name: string;
  isWifi: boolean;
  savedId?: string;
}

export interface DtsyncContextValue {
  activeRightTab: RightTabId;
  setActiveRightTab: (tab: RightTabId) => void;
  isAlmanaxDrawerOpen: boolean;
  setAlmanaxDrawerOpen: (open: boolean) => void;
  almanaxMultiplier: number;
  setAlmanaxMultiplier: (mult: number) => void;
  selectedAlmanaxDay: AlmanaxDay | null;
  openAlmanaxDetailModal: (day: AlmanaxDay) => void;
  activeModal: ActiveModalId;
  openModal: (id: ActiveModalId) => void;
  closeModal: () => void;
  editingTeam: TeamPreset | null;
  openTeamModal: (team?: TeamPreset | null) => void;
  deletingTeam: TeamPreset | null;
  openDeleteTeamModal: (team: TeamPreset) => void;
  deletingClone: DeleteCloneTarget | null;
  openDeleteCloneModal: (target: DeleteCloneTarget) => void;
  removingDevice: RemoveDeviceTarget | null;
  openRemoveDeviceModal: (target: RemoveDeviceTarget) => void;
  confirmRemoveDevice: () => void;

  deviceInfo: DeviceInfo;
  multiDevices: MultiDeviceItem[];
  mouseInfo: MouseInfo;
  accountsDetected: DetectedAccountStatus[];
  runningAccounts: Record<string, boolean>;
  accountAliases: Record<string, string>;
  accountOrder: number[];
  savedDevices: SavedDevice[];
  lanScanResults: DiscoveredLanDevice[];
  isScanningLan: boolean;
  collapsedDevices: Record<string, boolean>;
  toggleDeviceCollapse: (serial: string) => void;
  targetDeviceSerial: string;
  setTargetDeviceSerial: (serial: string) => void;
  applyAllDevices: boolean;
  setApplyAllDevices: (apply: boolean) => void;
  deviceSourceFilter: string;
  setDeviceSourceFilter: (serial: string) => void;

  isMirrorActive: boolean;
  deviceMirrorStates: Record<string, boolean>;
  isScreenOff: boolean;
  isWifiMode: boolean;
  isBatteryProtected: boolean;
  isBatteryUnrestricted: boolean;
  isMuted: boolean;
  isAutoRotation: boolean;
  isLayoutPersistent: boolean;
  isAutoMaximize: boolean;
  isAutoTileAfterLaunch: boolean;
  isPhysicalKeyboard: boolean;
  isImePolicyLocal: boolean;
  isHoverFocus: boolean;
  isSwapXbuttons: boolean;
  isMultiMonitorTiling: boolean;
  isFpsThrottling: boolean;
  videoCodec: VideoCodecId;
  qualityPreset: QualityPresetId | string;
  displayMode: DisplayModeId;
  cameraZoom: CameraZoomId;
  setCameraZoom: (zoom: CameraZoomId) => void;
  customPresets: Record<string, CustomPresetData>;
  teams: TeamPreset[];
  activeTeamId: string;
  almanaxDays: AlmanaxDay[];

  cycleHotkey: string;
  slotHotkeys: Record<number, string>;
  rebindingCycle: boolean;
  rebindingSlot: number | null;
  startRebindCycle: () => void;
  startRebindSlot: (slot: number) => void;

  wifiTabMode: WifiTabMode;
  setWifiTabMode: (mode: WifiTabMode) => void;
  wifiDetectedIp: string;
  guideBrand: GuideBrand;
  setGuideBrand: (brand: GuideBrand) => void;
  qrData: QrPairingData | null;
  qrStatus: QrPairingStatus;
  cloneProgress: CloneProgressState | null;
  cloneTipSlot: number | null;
  dismissCloneTip: () => void;

  dailyPlanner: DailyPlannerState;
  toggleDailyTaskCheck: (taskId: string, slot: number) => void;
  checkAlmanaxForTeam: (slotCount: number) => void;
  addDailyTask: (title: string) => void;
  removeDailyTask: (taskId: string) => void;
  resetDailyPlanner: () => void;

  showToast: (
    message: string,
    type?: ToastMessage['type'],
    durationMs?: number,
    actions?: ToastAction[],
  ) => void;
  dismissToast: (id: number) => void;
  updateAvailable: UpdateAvailableInfo | null;
  updateCheckResult: UpdateCheckResult | null;
  updateProgress: UpdateProgressState | null;
  isCheckingUpdate: boolean;
  checkForUpdate: () => void;
  downloadAppUpdate: () => void;
  installAppUpdate: (confirmCloseSessions?: boolean) => void;
  pcRecAudio: boolean;
  togglePcRecAudio: () => void;
  accountClasses: Record<string, string>;
  setAccountClass: (uid: number, classId: string, serial?: string) => void;
  teamNotes: Record<string, string>;
  setTeamNote: (teamId: string, note: string) => void;
  activateComfortMode: () => void;
  isZenMirrorMode: boolean;
  setZenMirrorMode: (enabled: boolean) => void;
  audioFocusMode: AudioFocusMode;
  setAudioFocusMode: (mode: AudioFocusMode) => void;
  audioDuckLevel: string;
  setAudioDuckLevel: (level: string) => void;
  mirrorAudioDup: boolean;
  toggleMirrorAudioDup: () => void;
  lowLatencyIdr: boolean;
  toggleLowLatencyIdr: () => void;
  autoUsbWifiCodec: boolean;
  toggleAutoUsbWifiCodec: () => void;
  minimizeToTray: boolean;
  toggleMinimizeToTray: () => void;
  renderDriverD3d11: boolean;
  toggleRenderDriverD3d11: () => void;
  lowLatencyEncoder: boolean;
  toggleLowLatencyEncoder: () => void;
  flexDisplay: boolean;
  toggleFlexDisplay: () => void;
  livePreviewDock: boolean;
  toggleLivePreviewDock: () => void;
  audioPingGlow: boolean;
  toggleAudioPingGlow: () => void;
  bypassCharging: boolean;
  toggleBypassCharging: () => void;
  flushTabletRam: (explicitSerial?: string) => void;
  isFlushingRam: boolean;
  lastRamFlushSummary: string | null;
  antiRightClickBack: boolean;
  toggleAntiRightClickBack: () => void;
  autoDnd: boolean;
  toggleAutoDnd: () => void;
  streamerPrivacy: boolean;
  toggleStreamerPrivacy: () => void;
  isolateClipboard: boolean;
  toggleIsolateClipboard: () => void;
  instantReplay: boolean;
  toggleInstantReplay: () => void;
  saveInstantReplay: (askFolder?: boolean) => void;
  isStartingRecording: boolean;
  win11ColoredBorders: boolean;
  toggleWin11ColoredBorders: () => void;
  keepGameOnClose: boolean;
  toggleKeepGameOnClose: () => void;
  mirrorCrop: string;
  setMirrorCrop: (crop: string) => void;
  mirrorOrientation: string;
  setMirrorOrientation: (orient: string) => void;
  mirrorScreenPolicy: MirrorScreenPolicy;
  setMirrorScreenPolicy: (policy: MirrorScreenPolicy) => void;
  hasPendingNextLaunchChanges: boolean;
  dismissPendingNextLaunchChanges: () => void;
  applyAndRelaunch: () => void;
  gamepadUhid: boolean;
  toggleGamepadUhid: () => void;
  isMiniHudMode: boolean;
  setMiniHudMode: (enabled: boolean) => void;
  activeGameWindows: ActiveGameWindow[];
  refreshActiveWindows: () => void;
  takeScreenshotClipboard: (explicitSerial?: string) => void;
  togglePip: (userId?: number, enabled?: boolean, deviceSerial?: string) => void;

  sendAction: (action: string, payload?: Record<string, unknown>) => void;
  launchAccount: (userId: number, name: string, slot?: number, deviceSerial?: string) => void;
  restartAccount: (userId: number, name: string, slot?: number, deviceSerial?: string) => void;
  stopAccount: (userId: number, deviceSerial?: string) => void;
  focusAccount: (userId: number, slot?: number, deviceSerial?: string) => void;
  saveAccountAlias: (userId: number, alias: string, deviceSerial?: string) => void;
  reorderAccounts: (newOrder: number[]) => void;
  launchAll: () => void;
  launchDeviceAll: (serial: string) => void;
  launchQuickSession: (serial?: string) => void;
  stopAll: () => void;
  restartAll: () => void;
  toggleMirror: () => void;
  toggleDeviceMirror: (serial: string) => void;
  focusMirror: (serial?: string) => void;
  disconnectDevice: (serial: string) => void;
  resumeDevice: (serial: string) => void;
  disconnectAllDevices: () => void;
  refreshDevicesAndAccounts: () => void;
  toggleTabletScreen: () => void;
  toggleWifi: () => void;
  toggleBatteryProtect: () => void;
  toggleBatteryUnrestricted: () => void;
  toggleMute: () => void;
  toggleAutoRotation: () => void;
  rotateScreen: (rotation: 0 | 1) => void;
  toggleLayoutPersistence: () => void;
  toggleAutoMaximize: () => void;
  toggleAutoTileAfterLaunch: () => void;
  togglePhysicalKeyboard: () => void;
  toggleImePolicyLocal: () => void;
  toggleHoverFocus: () => void;
  toggleSwapXbuttons: () => void;
  toggleMultiMonitorTiling: () => void;
  toggleFpsThrottling: () => void;
  triggerPowerButton: () => void;
  triggerPurgeCache: () => void;
  triggerResetAdb: () => void;
  tileWindows: (mode?: 'grid' | 'focus') => void;
  resetPlacements: () => void;
  captureStatus: CaptureStatusPayload;
  takeScreenshot: (slot?: number, askFolder?: boolean, explicitSerial?: string) => void;
  takeTeamScreenshots: () => void;
  toggleRecording: (askFolder?: boolean, explicitSerial?: string) => void;
  chooseCaptureDir: () => void;
  openCaptureDir: () => void;
  diagnosticReport: DiagnosticReport | null;
  isRunningDiagnostic: boolean;
  runHardwareDiagnostic: () => void;
  exportConfig: () => void;
  importConfig: () => void;
  selectCodec: (codec: VideoCodecId) => void;
  selectPreset: (preset: QualityPresetId) => void;
  selectDisplayMode: (mode: DisplayModeId) => void;
  applyCustomPreset: (name: string) => void;
  saveCustomPreset: (name: string) => void;
  deleteCustomPreset: (name: string) => void;
  cycleNext: () => void;
  cyclePrev: () => void;
  renameDevice: (serial: string, customName: string) => void;
  createClone: (deviceSerial?: string, slot?: number) => void;
  confirmDeleteClone: () => void;
  installDofus: (userId: number, slot?: number, deviceSerial?: string) => void;
  openPlayStore: (pkg?: string) => void;
  loadAlmanaxData: (forceRefresh?: boolean) => void;
  openWifiConnectModal: (initialTab?: WifiTabMode | unknown) => void;
  usbDebugStatus: UsbDebugStatus | null;
  isTestingUsb: boolean;
  checkUsbDebugging: () => void;
  detectWifiIp: () => void;
  startLanDeviceScan: () => void;
  connectWifiDirect: (ip: string, port?: number) => void;
  pairWirelessDebugging: (ip: string, pairPort: number, code: string, connectPort?: number) => void;
  regenerateQrCode: () => void;
  connectSavedDevice: (dev: SavedDevice) => void;
  deleteSavedDevice: (id: string) => void;
  toggleDeviceAutoConnect: (id: string, enabled: boolean) => void;
  toggleAutoConnectAll: (enabled: boolean) => void;
  setActiveTeam: (teamId: string) => void;
  saveTeam: (team: TeamPreset) => void;
  deleteTeam: (teamId: string) => void;
  launchActiveTeam: () => void;
  stopActiveTeam: () => void;
  restartActiveTeam: () => void;
}

export interface DtsyncLogsContextValue {
  logs: LogEntry[];
  isLogsOpen: boolean;
  setIsLogsOpen: (open: boolean) => void;
  logsHeight: number;
  setLogsHeight: (h: number) => void;
  appendLog: (msg: string) => void;
  clearLogs: () => void;
  showToast: (message: string, type?: ToastMessage['type'], durationMs?: number) => void;
}

export interface DtsyncTelemetryContextValue {
  vitals: DeviceVitals;
  liveFps: string;
}

export interface DtsyncToastsContextValue {
  toasts: ToastMessage[];
  dismissToast: (id: number) => void;
}

export interface DtsyncWifiDraftContextValue {
  wifiPairIp: string;
  setWifiPairIp: (ip: string) => void;
  wifiPort: string;
  setWifiPort: (port: string) => void;
  wifiPairCode: string;
  setWifiPairCode: (code: string) => void;
  wifiPairPort: string;
  setWifiPairPort: (port: string) => void;
}
