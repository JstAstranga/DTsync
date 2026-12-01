import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import type {
  ActiveGameWindow,
  AlmanaxDay,
  AudioFocusMode,
  CaptureStatusPayload,
  CloneProgressState,
  CustomPresetData,
  DailyPlannerState,
  DailyTask,
  DetectedAccountStatus,
  DeviceInfo,
  DeviceVitals,
  DiagnosticReport,
  DiscoveredLanDevice,
  DisplayModeId,
  LangCode,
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
  UsbDebugStatus,
  VideoCodecId,
} from '../types/dtsync';
import { hydrateLocalStorage, postIpcAction, safeGetStorage, safeSetStorage } from '../utils/storage';
import { buildEffectiveDevices, sortAccountsByOrder } from '../utils/devices';
import { useI18n } from '../components/I18nProvider';
import {
  areActiveGameWindowsEqual,
  areBooleanRecordsEqual,
  areMultiDevicesEqual,
  isValidIpv4Client,
  isValidPortClient,
  keyEventToVk,
  normalizeQualityPreset,
  normalizeZoom,
  parseSavedHotkey,
  shallowEqualDeviceInfo,
  shallowEqualMouseInfo,
  shallowEqualVitals,
  type CameraZoomId,
} from './hotkeyUtils';
import { parseLogEntry } from './logParser';

export { keyEventToVk, type CameraZoomId };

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
  | 'shortcuts';

export type GuideBrand = 'samsung' | 'xiaomi' | 'pixel' | 'honor';
export type WifiTabMode = 'auto' | 'qr' | 'manual';

interface DeleteCloneTarget {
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
  wifiPairIp: string;
  setWifiPairIp: (ip: string) => void;
  wifiPort: string;
  setWifiPort: (port: string) => void;
  wifiPairCode: string;
  setWifiPairCode: (code: string) => void;
  wifiPairPort: string;
  setWifiPairPort: (port: string) => void;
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
  win11ColoredBorders: boolean;
  toggleWin11ColoredBorders: () => void;
  keepGameOnClose: boolean;
  toggleKeepGameOnClose: () => void;
  mirrorCrop: string;
  setMirrorCrop: (crop: string) => void;
  mirrorOrientation: string;
  setMirrorOrientation: (orient: string) => void;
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

const DEFAULT_DAILY_TASKS: DailyTask[] = [
  { id: 'almanax', title: 'Almanax', default: true },
  { id: 'dopeuls', title: 'Dopeuls', default: true },
  { id: 'kolizeum', title: 'Kolizéum / Quêtes Journa', default: true },
];

function getTodayIsoDate(): string {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(
    now.getDate(),
  ).padStart(2, '0')}`;
}

function loadInitialPlanner(): DailyPlannerState {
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
        return {
          date: today,
          tasks: parsed.tasks,
          checks: parsed.checks || {},
        };
      }
    }
  } catch {
    // Recreate clean planner if stored JSON is unreadable
  }
  return { date: today, tasks: DEFAULT_DAILY_TASKS, checks: {} };
}

const DEFAULT_DEVICE_INFO: DeviceInfo = {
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

const DEFAULT_VITALS: DeviceVitals = {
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

const DEFAULT_MOUSE_INFO: MouseInfo = {
  is_connected: false,
  name: '',
  vendor: '',
  has_side_buttons: false,
  buttons_count: 0,
};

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

const DEFAULT_CAPTURE_STATUS: CaptureStatusPayload = {
  capture_dir: '',
  is_recording: false,
  recording_file: null,
  recording_serial: null,
  recording_started_epoch_ms: null,
  last_screenshot_file: null,
};

const DtsyncLogsContext = createContext<DtsyncLogsContextValue | null>(null);
const DtsyncTelemetryContext = createContext<DtsyncTelemetryContextValue | null>(null);
const DtsyncToastsContext = createContext<DtsyncToastsContextValue | null>(null);
const DtsyncContext = createContext<DtsyncContextValue | null>(null);

function readInitialScopedAliases(): Record<string, string> {
  try {
    const raw = safeGetStorage('dtsync_scoped_account_aliases');
    return raw ? (JSON.parse(raw) as Record<string, string>) : {};
  } catch {
    return {};
  }
}

export const DtsyncProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const { t } = useI18n();
  const tRef = useRef(t);
  tRef.current = t;
  const [activeRightTab, setActiveRightTabState] = useState<RightTabId>('quality');
  const [isAlmanaxDrawerOpen, setAlmanaxDrawerOpen] = useState(false);
  const [almanaxMultiplier, setAlmanaxMultiplier] = useState<number>(1);
  const [selectedAlmanaxDay, setSelectedAlmanaxDay] = useState<AlmanaxDay | null>(null);

  const [activeModal, setActiveModal] = useState<ActiveModalId>(null);
  const [editingTeam, setEditingTeam] = useState<TeamPreset | null>(null);
  const [deletingTeam, setDeletingTeam] = useState<TeamPreset | null>(null);
  const [deletingClone, setDeletingClone] = useState<DeleteCloneTarget | null>(null);
  const [removingDevice, setRemovingDevice] = useState<RemoveDeviceTarget | null>(null);

  // Always start collapsed (1-line 32px footer strip) matching prototype UX
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [isLogsOpen, setIsLogsOpenState] = useState<boolean>(false);
  const [logsHeight, setLogsHeightState] = useState<number>(() => {
    const raw = safeGetStorage('dtsync_journal_height') || safeGetStorage('dtsync_logs_height');
    const parsed = raw ? parseInt(raw, 10) : 210;
    return Number.isFinite(parsed) && parsed >= 120 && parsed <= 520 ? parsed : 210;
  });

  const [deviceInfo, setDeviceInfo] = useState<DeviceInfo>(DEFAULT_DEVICE_INFO);
  const [multiDevices, setMultiDevices] = useState<MultiDeviceItem[]>([]);
  const [vitals, setVitals] = useState<DeviceVitals>(DEFAULT_VITALS);
  const [liveFps, setLiveFps] = useState<string>('--');
  const [mouseInfo, setMouseInfo] = useState<MouseInfo>(DEFAULT_MOUSE_INFO);
  const [accountsDetected, setAccountsDetected] = useState<DetectedAccountStatus[]>([]);
  const [runningAccounts, setRunningAccounts] = useState<Record<string, boolean>>({});
  const scopedAliasesRef = useRef<Record<string, string>>(readInitialScopedAliases());
  const [accountAliases, setAccountAliases] = useState<Record<string, string>>(() =>
    readInitialScopedAliases(),
  );
  const [isZenMirrorMode, setIsZenMirrorModeState] = useState<boolean>(
    () => safeGetStorage('dtsync_zen_mirror') === 'true',
  );
  const [audioFocusMode, setAudioFocusModeState] = useState<AudioFocusMode>(
    () => (safeGetStorage('dtsync_audio_focus_mode') as AudioFocusMode) || 'off',
  );
  const [audioDuckLevel, setAudioDuckLevelState] = useState<string>(
    () => safeGetStorage('dtsync_audio_duck_level') || '0.12',
  );
  const [mirrorAudioDup, setMirrorAudioDup] = useState<boolean>(
    () => safeGetStorage('dtsync_mirror_audio_dup') === 'true',
  );
  const [lowLatencyIdr, setLowLatencyIdr] = useState<boolean>(
    () => safeGetStorage('dtsync_low_latency_idr') !== 'false',
  );
  const [autoUsbWifiCodec, setAutoUsbWifiCodec] = useState<boolean>(
    () => safeGetStorage('dtsync_auto_usb_wifi_codec') === 'true',
  );
  const [minimizeToTray, setMinimizeToTray] = useState<boolean>(
    () => safeGetStorage('dtsync_minimize_to_tray') === 'true',
  );
  const [renderDriverD3d11, setRenderDriverD3d11] = useState<boolean>(
    () => safeGetStorage('dtsync_render_driver_d3d11') === 'true',
  );
  const [win11ColoredBorders, setWin11ColoredBorders] = useState<boolean>(
    () => safeGetStorage('dtsync_win11_colored_borders') !== 'false',
  );
  const [keepGameOnClose, setKeepGameOnClose] = useState<boolean>(
    () => safeGetStorage('dtsync_keep_game_on_close') === 'true',
  );
  const [mirrorCrop, setMirrorCropState] = useState<string>(
    () => safeGetStorage('dtsync_mirror_crop') || '',
  );
  const [mirrorOrientation, setMirrorOrientationState] = useState<string>(
    () => safeGetStorage('dtsync_mirror_orientation') || '',
  );
  const [gamepadUhid, setGamepadUhid] = useState<boolean>(
    () => safeGetStorage('dtsync_gamepad_uhid') === 'true',
  );
  const [isMiniHudMode, setIsMiniHudModeState] = useState<boolean>(
    () => safeGetStorage('dtsync_mini_hud_mode') === 'true',
  );
  const [activeGameWindows, setActiveGameWindows] = useState<ActiveGameWindow[]>([]);
  const [accountClasses, setAccountClasses] = useState<Record<string, string>>(() => {
    try {
      const raw = safeGetStorage('dtsync_account_classes');
      return raw ? (JSON.parse(raw) as Record<string, string>) : {};
    } catch {
      return {};
    }
  });
  const [teamNotes, setTeamNotes] = useState<Record<string, string>>(() => {
    try {
      const raw = safeGetStorage('dtsync_team_notes');
      return raw ? (JSON.parse(raw) as Record<string, string>) : {};
    } catch {
      return {};
    }
  });
  const [updateAvailable, setUpdateAvailable] = useState<UpdateAvailableInfo | null>(null);
  const [accountOrder, setAccountOrder] = useState<number[]>([0, 10, 13, 14]);
  const [savedDevices, setSavedDevices] = useState<SavedDevice[]>([]);
  const [lanScanResults, setLanScanResults] = useState<DiscoveredLanDevice[]>([]);
  const [isScanningLan, setIsScanningLan] = useState(false);
  const [collapsedDevices, setCollapsedDevices] = useState<Record<string, boolean>>({});
  const [targetDeviceSerial, setTargetDeviceSerial] = useState<string>('');
  const [applyAllDevices, setApplyAllDevices] = useState<boolean>(true);
  const [deviceSourceFilter, setDeviceSourceFilterState] = useState<string>('all');
  const setDeviceSourceFilter = useCallback((serial: string) => {
    setDeviceSourceFilterState(serial);
    if (serial && serial !== 'all') {
      postIpcAction('set_active_device', { device_serial: serial, serial });
    }
  }, []);

  const [isMirrorActive, setIsMirrorActive] = useState(false);
  const [deviceMirrorStates, setDeviceMirrorStates] = useState<Record<string, boolean>>({});
  const [isScreenOff, setIsScreenOff] = useState(false);
  const [isWifiMode, setIsWifiMode] = useState(false);
  const [isBatteryProtected, setIsBatteryProtected] = useState(
    () => safeGetStorage('dtsync_battery_protect') === 'true',
  );
  const [isBatteryUnrestricted, setIsBatteryUnrestricted] = useState(
    () => safeGetStorage('dtsync_battery_unrestricted') === 'true',
  );
  const [isMuted, setIsMuted] = useState(false);
  const [isAutoRotation, setIsAutoRotation] = useState(
    () => safeGetStorage('dtsync_auto_rotation') !== 'false',
  );
  const [isLayoutPersistent, setIsLayoutPersistent] = useState(
    () => safeGetStorage('dtsync_layout_persistence') !== 'false',
  );
  const [isAutoMaximize, setIsAutoMaximize] = useState(
    () => safeGetStorage('dtsync_auto_maximize') === 'true',
  );
  const [isAutoTileAfterLaunch, setIsAutoTileAfterLaunch] = useState(
    () => safeGetStorage('dtsync_auto_tile_after_launch') === 'true',
  );
  const [isPhysicalKeyboard, setIsPhysicalKeyboard] = useState(
    () => safeGetStorage('dtsync_physical_keyboard') !== 'false',
  );
  const [isImePolicyLocal, setIsImePolicyLocal] = useState(
    () => safeGetStorage('dtsync_ime_policy_local') !== 'false',
  );
  const [isHoverFocus, setIsHoverFocus] = useState(
    () => safeGetStorage('dtsync_hover_focus') === 'true',
  );
  const [isSwapXbuttons, setIsSwapXbuttons] = useState(
    () => safeGetStorage('dtsync_swap_xbuttons') === 'true',
  );
  const [isMultiMonitorTiling, setIsMultiMonitorTiling] = useState(
    () => safeGetStorage('dtsync_multi_monitor_tiling') === 'true',
  );
  const [isFpsThrottling, setIsFpsThrottling] = useState(
    () => (safeGetStorage('dtsync_fps_throttling') ?? safeGetStorage('krosmosync_fps_throttling')) !== 'false',
  );

  const [videoCodec, setVideoCodec] = useState<VideoCodecId>(
    () =>
      ((safeGetStorage('dtsync_video_codec') || safeGetStorage('dtsync_codec')) as VideoCodecId) ||
      'h264',
  );
  const [qualityPreset, setQualityPreset] = useState<string>(
    () => normalizeQualityPreset(safeGetStorage('dtsync_quality_preset') || safeGetStorage('dtsync_preset')),
  );
  const [displayMode, setDisplayMode] = useState<DisplayModeId>(
    () => (safeGetStorage('dtsync_display_mode') as DisplayModeId) || 'tablet1080p',
  );
  const [cameraZoom, setCameraZoomState] = useState<CameraZoomId>(() =>
    normalizeZoom(safeGetStorage('dtsync_camera_zoom')),
  );
  const [customPresets, setCustomPresets] = useState<Record<string, CustomPresetData>>({});
  const [teams, setTeams] = useState<TeamPreset[]>([]);
  const [activeTeamId, setActiveTeamIdState] = useState<string>('all');
  const [almanaxDays, setAlmanaxDays] = useState<AlmanaxDay[]>([]);

  const [cycleHotkey, setCycleHotkey] = useState<string>(() => {
    const parsed = parseSavedHotkey(
      safeGetStorage('dtsync_cycle_hotkey') || safeGetStorage('krosmosync_cycle_hotkey'),
      '²',
      0xde,
    );
    return parsed.name;
  });
  const [slotHotkeys, setSlotHotkeys] = useState<Record<number, string>>(() => ({
    1: parseSavedHotkey(
      safeGetStorage('dtsync_slot_hotkey_1') || safeGetStorage('krosmosync_slot_1_hotkey'),
      'F1',
      0x70,
    ).name,
    2: parseSavedHotkey(
      safeGetStorage('dtsync_slot_hotkey_2') || safeGetStorage('krosmosync_slot_2_hotkey'),
      'F2',
      0x71,
    ).name,
    3: parseSavedHotkey(
      safeGetStorage('dtsync_slot_hotkey_3') || safeGetStorage('krosmosync_slot_3_hotkey'),
      'F3',
      0x72,
    ).name,
    4: parseSavedHotkey(
      safeGetStorage('dtsync_slot_hotkey_4') || safeGetStorage('krosmosync_slot_4_hotkey'),
      'F4',
      0x73,
    ).name,
    5: parseSavedHotkey(
      safeGetStorage('dtsync_slot_hotkey_5') || safeGetStorage('krosmosync_slot_5_hotkey'),
      'F5',
      0x74,
    ).name,
    6: parseSavedHotkey(
      safeGetStorage('dtsync_slot_hotkey_6') || safeGetStorage('krosmosync_slot_6_hotkey'),
      'F6',
      0x75,
    ).name,
    7: parseSavedHotkey(
      safeGetStorage('dtsync_slot_hotkey_7') || safeGetStorage('krosmosync_slot_7_hotkey'),
      'F7',
      0x76,
    ).name,
    8: parseSavedHotkey(
      safeGetStorage('dtsync_slot_hotkey_8') || safeGetStorage('krosmosync_slot_8_hotkey'),
      'F8',
      0x77,
    ).name,
  }));
  const [rebindingCycle, setRebindingCycle] = useState(false);
  const [rebindingSlot, setRebindingSlot] = useState<number | null>(null);

  const [wifiTabMode, setWifiTabMode] = useState<WifiTabMode>('qr');
  const [wifiDetectedIp, setWifiDetectedIp] = useState('');
  const [wifiPairIp, setWifiPairIp] = useState('');
  const [wifiPort, setWifiPort] = useState('5555');
  const [wifiPairCode, setWifiPairCode] = useState('');
  const [wifiPairPort, setWifiPairPort] = useState('');
  const [guideBrand, setGuideBrand] = useState<GuideBrand>('samsung');
  const [qrData, setQrData] = useState<QrPairingData | null>(null);
  const [qrStatus, setQrStatus] = useState<QrPairingStatus>('waiting');
  const [cloneProgress, setCloneProgress] = useState<CloneProgressState | null>(null);
  const [cloneTipSlot, setCloneTipSlot] = useState<number | null>(null);

  const [dailyPlanner, setDailyPlanner] = useState<DailyPlannerState>(() => loadInitialPlanner());
  const [toasts, setToasts] = useState<ToastMessage[]>([]);
  const [captureStatus, setCaptureStatus] = useState<CaptureStatusPayload>(DEFAULT_CAPTURE_STATUS);
  const [diagnosticReport, setDiagnosticReport] = useState<DiagnosticReport | null>(null);
  const [isRunningDiagnostic, setIsRunningDiagnostic] = useState(false);
  const [usbDebugStatus, setUsbDebugStatus] = useState<UsbDebugStatus | null>(null);
  const [isTestingUsb, setIsTestingUsb] = useState(false);

  const logIdRef = useRef(0);
  const toastIdRef = useRef(0);
  const thermalWarnedRef = useRef(false);
  const startupAutoConnectDoneRef = useRef(false);
  const multiDevicesArrivedRef = useRef(false);
  const pendingSavedAutoConnectRef = useRef<SavedDevice[] | null>(null);
  const startupAutoConnectTimerRef = useRef<number | null>(null);
  const cloneClearTimerRef = useRef<number | null>(null);
  const pendingMultiDevicesRef = useRef<MultiDeviceItem[] | null>(null);
  const applyConfigAllTimerRef = useRef<number | null>(null);
  const pendingApplyConfigPayloadRef = useRef<Record<string, unknown> | null>(null);
  const lastFocusedBeforeModalRef = useRef<HTMLElement | null>(null);
  const wasDialogOpenRef = useRef(false);

  // Mutable ref snapshot so window.* handlers registered once never trigger stale state resets
  const liveRef = useRef({
    targetDeviceSerial,
    applyAllDevices,
    deviceSourceFilter,
    savedDevices,
    wifiDetectedIp,
    wifiPairIp,
    wifiPort,
    wifiPairCode,
    wifiPairPort,
    activeModal,
    cloneTipSlot,
    isAlmanaxDrawerOpen,
    rebindingCycle,
    rebindingSlot,
    isWifiMode,
    isBatteryProtected,
    isBatteryUnrestricted,
    isMuted,
    isAutoRotation,
    isLayoutPersistent,
    isAutoMaximize,
    isPhysicalKeyboard,
    isImePolicyLocal,
    isHoverFocus,
    isSwapXbuttons,
    isMultiMonitorTiling,
    isFpsThrottling,
    videoCodec,
    qualityPreset,
    displayMode,
    cameraZoom,
    cloneProgress,
    multiDevices,
    deviceInfo,
    accountsDetected,
    accountOrder,
    cycleHotkey,
    slotHotkeys,
  });
  liveRef.current = {
    targetDeviceSerial,
    applyAllDevices,
    deviceSourceFilter,
    savedDevices,
    wifiDetectedIp,
    wifiPairIp,
    wifiPort,
    wifiPairCode,
    wifiPairPort,
    activeModal,
    cloneTipSlot,
    isAlmanaxDrawerOpen,
    rebindingCycle,
    rebindingSlot,
    isWifiMode,
    isBatteryProtected,
    isBatteryUnrestricted,
    isMuted,
    isAutoRotation,
    isLayoutPersistent,
    isAutoMaximize,
    isPhysicalKeyboard,
    isImePolicyLocal,
    isHoverFocus,
    isSwapXbuttons,
    isMultiMonitorTiling,
    isFpsThrottling,
    videoCodec,
    qualityPreset,
    displayMode,
    cameraZoom,
    cloneProgress,
    multiDevices,
    deviceInfo,
    accountsDetected,
    accountOrder,
    cycleHotkey,
    slotHotkeys,
  };

  const toastTimersRef = useRef<Record<number, number>>({});

  useEffect(() => {
    const timers = toastTimersRef.current;
    return () => {
      Object.values(timers).forEach((tid) => window.clearTimeout(tid));
    };
  }, []);

  const dismissToast = useCallback((id: number) => {
    const tid = toastTimersRef.current[id];
    if (tid) {
      window.clearTimeout(tid);
      delete toastTimersRef.current[id];
    }
    setToasts((prev) => prev.filter((item) => item.id !== id));
  }, []);

  const showToast = useCallback(
    (
      message: string,
      type: ToastMessage['type'] = 'info',
      durationMs = 3600,
      actions?: ToastAction[],
    ) => {
      toastIdRef.current += 1;
      const id = toastIdRef.current;
      setToasts((prev) => [...prev.slice(-3), { id, message, type, actions }]);
      toastTimersRef.current[id] = window.setTimeout(() => {
        delete toastTimersRef.current[id];
        setToasts((prev) => prev.filter((item) => item.id !== id));
      }, durationMs);
    },
    [],
  );

  const dismissCloneTip = useCallback(() => {
    setCloneTipSlot(null);
  }, []);

  const sendAction = useCallback((action: string, payload: Record<string, unknown> = {}) => {
    const { targetDeviceSerial: tSerial, applyAllDevices: allDevs } = liveRef.current;
    const targetPayload =
      tSerial && !payload.device_serial && !payload.serial && !allDevs
        ? { ...payload, device_serial: tSerial }
        : payload;
    postIpcAction(action, targetPayload);
  }, []);

  const checkUsbDebugging = useCallback(() => {
    setIsTestingUsb(true);
    postIpcAction('check_usb_debugging');
  }, []);

  const openModal = useCallback((id: ActiveModalId) => {
    setActiveModal(id);
    if (id === 'usb-guide') {
      setIsTestingUsb(true);
      postIpcAction('check_usb_debugging');
    }
  }, []);

  const closeModal = useCallback(() => {
    setActiveModal((prev) => {
      if (prev === 'wifi') postIpcAction('cancel_qr_pairing');
      return null;
    });
  }, []);

  const setActiveRightTab = useCallback((tab: RightTabId) => {
    setActiveRightTabState(tab);
  }, []);

  const openAlmanaxDetailModal = useCallback((day: AlmanaxDay) => {
    setSelectedAlmanaxDay(day);
    setActiveModal('almanax-detail');
  }, []);

  const openTeamModal = useCallback((team: TeamPreset | null = null) => {
    setEditingTeam(team);
    setActiveModal('team');
  }, []);

  const openDeleteTeamModal = useCallback((team: TeamPreset) => {
    setDeletingTeam(team);
    setActiveModal('delete-team');
  }, []);

  const openDeleteCloneModal = useCallback((target: DeleteCloneTarget) => {
    setDeletingClone(target);
    setActiveModal('delete-clone');
  }, []);

  const openRemoveDeviceModal = useCallback((target: RemoveDeviceTarget) => {
    setRemovingDevice(target);
    setActiveModal('remove-device');
  }, []);

  const confirmRemoveDevice = useCallback(() => {
    if (!removingDevice) return;
    const { serial, name, savedId } = removingDevice;
    postIpcAction('remove_device', {
      device_serial: serial,
      serial,
      ...(savedId ? { id: savedId } : {}),
    });
    if (liveRef.current.targetDeviceSerial === serial) {
      setTargetDeviceSerial('');
    }
    setDeviceSourceFilterState((prev) => (prev === serial ? 'all' : prev));
    setRemovingDevice(null);
    setActiveModal(null);
    showToast(`Appareil « ${name} » supprimé de DTSync`, 'info');
  }, [removingDevice, showToast]);

  const setIsLogsOpen = useCallback((open: boolean) => {
    setIsLogsOpenState(open);
  }, []);

  const setLogsHeight = useCallback((h: number) => {
    const clamped = Math.max(120, Math.min(520, Math.round(h)));
    setLogsHeightState(clamped);
    safeSetStorage('dtsync_journal_height', String(clamped));
  }, []);

  const clearLogs = useCallback(() => {
    setLogs([]);
  }, []);

  const appendLog = useCallback((msg: string) => {
    const text = String(msg ?? '');

    if (text.startsWith('[DEVICE_MIRROR_STATE] ')) {
      const rest = text.slice('[DEVICE_MIRROR_STATE] '.length).trim();
      const lastColon = rest.lastIndexOf(':');
      if (lastColon > 0) {
        const serial = rest.slice(0, lastColon);
        const active = rest.slice(lastColon + 1) === 'true';
        setDeviceMirrorStates((prev) => ({ ...prev, [serial]: active }));
      }
      return;
    }

    if (text.startsWith('[MIRROR_STATE] ')) {
      const active = text.slice('[MIRROR_STATE] '.length).trim() === 'true';
      setIsMirrorActive(active);
      return;
    }

    if (text === '[WIFI_MODAL_OPEN]') {
      setActiveModal('wifi');
      return;
    }

    if (text.startsWith('[WIFI_IP:') && text.endsWith(']')) {
      const detectedIp = text.slice('[WIFI_IP:'.length, -1).trim();
      setWifiDetectedIp(detectedIp);
      setWifiPairIp(detectedIp);
      return;
    }

    if (text === '[WIFI_MODAL_CLOSE]') {
      setActiveModal((prev) => (prev === 'wifi' ? null : prev));
      return;
    }

    logIdRef.current += 1;
    const entry = parseLogEntry(logIdRef.current, text);
    setLogs((prev) => [...prev.slice(-249), entry]);
  }, []);

  useEffect(() => {
    if (!rebindingCycle && rebindingSlot === null) return;

    const handleKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === 'Escape') {
        setRebindingCycle(false);
        setRebindingSlot(null);
        return;
      }
      if (
        e.key === 'Shift' ||
        e.key === 'Control' ||
        e.key === 'Alt' ||
        e.key === 'Meta' ||
        e.key === 'AltGraph'
      ) {
        showToast(
          tRef.current(
            'toast_hotkey_invalid_mod',
            'Choisissez une touche principale (pas Ctrl/Alt/Shift seul).',
          ),
          'warn',
        );
        return;
      }
      const { vk, label } = keyEventToVk(e);
      if (vk === 0) return;
      const upperLabel = label.toUpperCase();
      if (rebindingCycle) {
        const dupSlot = Object.entries(liveRef.current.slotHotkeys).find(
          ([, v]) => String(v).toUpperCase() === upperLabel,
        );
        if (dupSlot) {
          showToast(
            tRef.current('toast_hotkey_dup', 'Cette touche est déjà utilisée par un autre raccourci.'),
            'warn',
          );
          return;
        }
        setCycleHotkey(label);
        safeSetStorage('dtsync_cycle_hotkey', JSON.stringify({ vk, name: label }));
        postIpcAction('set_cycle_hotkey', { vk, key_name: label });
        setRebindingCycle(false);
        showToast(`Raccourci cycle: ${label}`, 'success');
      } else if (rebindingSlot !== null) {
        const slot = rebindingSlot;
        const dupCycle = liveRef.current.cycleHotkey.toUpperCase() === upperLabel;
        const dupOtherSlot = Object.entries(liveRef.current.slotHotkeys).find(
          ([s, v]) => Number(s) !== slot && String(v).toUpperCase() === upperLabel,
        );
        if (dupCycle || dupOtherSlot) {
          showToast(
            tRef.current('toast_hotkey_dup', 'Cette touche est déjà utilisée par un autre raccourci.'),
            'warn',
          );
          return;
        }
        setSlotHotkeys((prev) => ({ ...prev, [slot]: label }));
        safeSetStorage(`dtsync_slot_hotkey_${slot}`, JSON.stringify({ vk, name: label }));
        postIpcAction('set_slot_hotkey', { slot, vk, key_name: label });
        setRebindingSlot(null);
        showToast(`Raccourci C${slot}: ${label}`, 'success');
      }
    };

    window.addEventListener('keydown', handleKeyDown, true);
    return () => window.removeEventListener('keydown', handleKeyDown, true);
  }, [rebindingCycle, rebindingSlot, showToast]);

  const startRebindCycle = useCallback(() => {
    setRebindingSlot(null);
    setRebindingCycle(true);
  }, []);

  const startRebindSlot = useCallback((slot: number) => {
    setRebindingCycle(false);
    setRebindingSlot(slot);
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
      } else {
        nextScoped[scopedKey] = clean;
      }
      scopedAliasesRef.current = nextScoped;
      safeSetStorage('dtsync_scoped_account_aliases', JSON.stringify(nextScoped));
      setAccountAliases((prev) => {
        const next = { ...prev };
        if (!clean) {
          delete next[scopedKey];
        } else {
          next[scopedKey] = clean;
        }
        return next;
      });
    } else {
      setAccountAliases((prev) => {
        const next = { ...prev };
        if (!clean) {
          delete next[String(userId)];
        } else {
          next[String(userId)] = clean;
        }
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

  const setZenMirrorMode = useCallback((enabled: boolean) => {
    setIsZenMirrorModeState(enabled);
    safeSetStorage('dtsync_zen_mirror', String(enabled));
  }, []);

  const setAudioFocusMode = useCallback((mode: AudioFocusMode) => {
    setAudioFocusModeState(mode);
    safeSetStorage('dtsync_audio_focus_mode', mode);
  }, []);

  const setAudioDuckLevel = useCallback((level: string) => {
    setAudioDuckLevelState(level);
    safeSetStorage('dtsync_audio_duck_level', level);
  }, []);

  const toggleMirrorAudioDup = useCallback(() => {
    setMirrorAudioDup((prev) => {
      const next = !prev;
      safeSetStorage('dtsync_mirror_audio_dup', String(next));
      return next;
    });
  }, []);

  const toggleLowLatencyIdr = useCallback(() => {
    setLowLatencyIdr((prev) => {
      const next = !prev;
      safeSetStorage('dtsync_low_latency_idr', String(next));
      return next;
    });
  }, []);

  const toggleAutoUsbWifiCodec = useCallback(() => {
    setAutoUsbWifiCodec((prev) => {
      const next = !prev;
      safeSetStorage('dtsync_auto_usb_wifi_codec', String(next));
      return next;
    });
  }, []);

  const toggleMinimizeToTray = useCallback(() => {
    setMinimizeToTray((prev) => {
      const next = !prev;
      safeSetStorage('dtsync_minimize_to_tray', String(next));
      return next;
    });
  }, []);

  const toggleRenderDriverD3d11 = useCallback(() => {
    setRenderDriverD3d11((prev) => {
      const next = !prev;
      safeSetStorage('dtsync_render_driver_d3d11', String(next));
      return next;
    });
  }, []);

  const toggleWin11ColoredBorders = useCallback(() => {
    setWin11ColoredBorders((prev) => {
      const next = !prev;
      safeSetStorage('dtsync_win11_colored_borders', String(next));
      return next;
    });
  }, []);

  const toggleKeepGameOnClose = useCallback(() => {
    setKeepGameOnClose((prev) => {
      const next = !prev;
      safeSetStorage('dtsync_keep_game_on_close', String(next));
      return next;
    });
  }, []);

  const setMirrorCrop = useCallback((crop: string) => {
    const clean = crop.trim();
    setMirrorCropState(clean);
    safeSetStorage('dtsync_mirror_crop', clean);
  }, []);

  const setMirrorOrientation = useCallback((orient: string) => {
    setMirrorOrientationState(orient);
    safeSetStorage('dtsync_mirror_orientation', orient);
  }, []);

  const toggleGamepadUhid = useCallback(() => {
    setGamepadUhid((prev) => {
      const next = !prev;
      safeSetStorage('dtsync_gamepad_uhid', String(next));
      return next;
    });
  }, []);

  const setMiniHudMode = useCallback((enabled: boolean) => {
    setIsMiniHudModeState(enabled);
    safeSetStorage('dtsync_mini_hud_mode', String(enabled));
    if (enabled) {
      postIpcAction('get_active_windows');
    }
  }, []);

  const refreshActiveWindows = useCallback(() => {
    postIpcAction('get_active_windows');
  }, []);

  const reorderAccounts = useCallback((newOrder: number[]) => {
    setAccountOrder(newOrder);
    postIpcAction('set_account_order', { order: newOrder });
  }, []);

  const launchAll = useCallback(() => postIpcAction('launch_all'), []);

  const launchDeviceAll = useCallback((serial: string) => {
    postIpcAction('launch_all', { device_serial: serial, serial });
  }, []);

  const getTargetPayload = useCallback((): Record<string, unknown> => {
    const { targetDeviceSerial: tSerial, applyAllDevices: allDevs } = liveRef.current;
    if (allDevs || !tSerial) {
      return { apply_all: true };
    }
    return { device_serial: tSerial, serial: tSerial };
  }, []);

  const takeScreenshotClipboard = useCallback(
    (explicitSerial?: string) => {
      const payload = explicitSerial
        ? { device_serial: explicitSerial, serial: explicitSerial }
        : getTargetPayload();
      postIpcAction('screenshot_clipboard', payload);
      showToast(tRef.current('toast_png_copied', 'Capture PNG copiée dans le presse-papier'), 'success');
    },
    [getTargetPayload, showToast],
  );

  const togglePip = useCallback((userId?: number, enabled?: boolean, deviceSerial?: string) => {
    postIpcAction('toggle_pip', {
      ...(typeof userId === 'number' ? { user_id: userId } : {}),
      ...(typeof enabled === 'boolean' ? { enabled } : {}),
      ...(deviceSerial ? { device_serial: deviceSerial, serial: deviceSerial } : {}),
    });
  }, []);

  const launchQuickSession = useCallback((serial?: string) => {
    postIpcAction('launch_all', {
      ...(serial ? { device_serial: serial, serial } : {}),
      auto_tile: true,
    });
  }, []);

  const stopAll = useCallback(() => postIpcAction('stop_all'), []);
  const restartAll = useCallback(() => postIpcAction('restart_all'), []);

  const toggleMirror = useCallback(() => {
    const { deviceSourceFilter: srcFilter, targetDeviceSerial: tSerial, applyAllDevices: allDevs } =
      liveRef.current;
    const effectiveSerial =
      srcFilter && srcFilter !== 'all' ? srcFilter : tSerial && !allDevs ? tSerial : '';
    postIpcAction(
      'toggle_mirror',
      effectiveSerial ? { device_serial: effectiveSerial, serial: effectiveSerial } : {},
    );
  }, []);

  const toggleDeviceMirror = useCallback((serial: string) => {
    postIpcAction('toggle_mirror', { device_serial: serial, serial });
  }, []);

  const disconnectDevice = useCallback((serial: string) => {
    postIpcAction('disconnect_device', { device_serial: serial, serial });
  }, []);

  const resumeDevice = useCallback((serial: string) => {
    postIpcAction('resume_device', { device_serial: serial, serial });
  }, []);

  const disconnectAllDevices = useCallback(() => {
    postIpcAction('disconnect_all_devices');
  }, []);

  const refreshDevicesAndAccounts = useCallback(() => {
    postIpcAction('refresh_devices');
    postIpcAction('refresh_accounts');
    postIpcAction('get_saved_devices');
  }, []);

  const toggleTabletScreen = useCallback(() => {
    postIpcAction('toggle_tablet_screen', getTargetPayload());
  }, [getTargetPayload]);

  const toggleWifi = useCallback(() => {
    const next = !liveRef.current.isWifiMode;
    setIsWifiMode(next);
    postIpcAction('toggle_wifi_mode', { enabled: next, ...getTargetPayload() });
  }, [getTargetPayload]);

  const toggleBatteryProtect = useCallback(() => {
    const next = !liveRef.current.isBatteryProtected;
    liveRef.current.isBatteryProtected = next;
    setIsBatteryProtected(next);
    safeSetStorage('dtsync_battery_protect', String(next));
    postIpcAction('toggle_battery_protect', { enabled: next, ...getTargetPayload() });
  }, [getTargetPayload]);

  const toggleBatteryUnrestricted = useCallback(() => {
    const next = !liveRef.current.isBatteryUnrestricted;
    liveRef.current.isBatteryUnrestricted = next;
    setIsBatteryUnrestricted(next);
    safeSetStorage('dtsync_battery_unrestricted', String(next));
    postIpcAction('set_battery_unrestricted', { enabled: next, ...getTargetPayload() });
    showToast(
      next
        ? tRef.current('toast_battery_unrestricted_on', 'Batterie sans limite (Doze) activée')
        : tRef.current('toast_battery_unrestricted_off', 'Optimisation batterie Android rétablie'),
      next ? 'success' : 'info',
    );
  }, [getTargetPayload, showToast]);

  const toggleMute = useCallback(() => {
    const next = !liveRef.current.isMuted;
    setIsMuted(next);
    postIpcAction('toggle_mute', { enabled: next, ...getTargetPayload() });
  }, [getTargetPayload]);

  const toggleAutoRotation = useCallback(() => {
    const next = !liveRef.current.isAutoRotation;
    setIsAutoRotation(next);
    safeSetStorage('dtsync_auto_rotation', String(next));
    postIpcAction('toggle_auto_rotation', { enabled: next, ...getTargetPayload() });
  }, [getTargetPayload]);

  const rotateScreen = useCallback(
    (rotation: 0 | 1) => {
      postIpcAction('rotate_screen', { rotation, ...getTargetPayload() });
    },
    [getTargetPayload],
  );

  const toggleLayoutPersistence = useCallback(() => {
    const next = !liveRef.current.isLayoutPersistent;
    setIsLayoutPersistent(next);
    safeSetStorage('dtsync_layout_persistence', String(next));
    postIpcAction('set_layout_persistence', { enabled: next });
  }, []);

  const toggleAutoMaximize = useCallback(() => {
    const next = !liveRef.current.isAutoMaximize;
    setIsAutoMaximize(next);
    safeSetStorage('dtsync_auto_maximize', String(next));
    postIpcAction('set_auto_maximize', { enabled: next });
  }, []);

  const toggleAutoTileAfterLaunch = useCallback(() => {
    setIsAutoTileAfterLaunch((prev) => {
      const next = !prev;
      safeSetStorage('dtsync_auto_tile_after_launch', String(next));
      return next;
    });
  }, []);

  const togglePhysicalKeyboard = useCallback(() => {
    const next = !liveRef.current.isPhysicalKeyboard;
    setIsPhysicalKeyboard(next);
    safeSetStorage('dtsync_physical_keyboard', String(next));
    postIpcAction('set_physical_keyboard', { enabled: next });
  }, []);

  const toggleImePolicyLocal = useCallback(() => {
    const next = !liveRef.current.isImePolicyLocal;
    setIsImePolicyLocal(next);
    safeSetStorage('dtsync_ime_policy_local', String(next));
    postIpcAction('set_ime_policy_local', { enabled: next });
  }, []);

  const toggleHoverFocus = useCallback(() => {
    const next = !liveRef.current.isHoverFocus;
    setIsHoverFocus(next);
    safeSetStorage('dtsync_hover_focus', String(next));
    postIpcAction('set_hover_focus', { enabled: next });
  }, []);

  const toggleSwapXbuttons = useCallback(() => {
    const next = !liveRef.current.isSwapXbuttons;
    setIsSwapXbuttons(next);
    safeSetStorage('dtsync_swap_xbuttons', String(next));
    postIpcAction('set_swap_xbuttons', { enabled: next });
  }, []);

  const toggleMultiMonitorTiling = useCallback(() => {
    const next = !liveRef.current.isMultiMonitorTiling;
    setIsMultiMonitorTiling(next);
    safeSetStorage('dtsync_multi_monitor_tiling', String(next));
    postIpcAction('set_multi_monitor_tiling', { enabled: next });
  }, []);

  const toggleFpsThrottling = useCallback(() => {
    const next = !liveRef.current.isFpsThrottling;
    setIsFpsThrottling(next);
    safeSetStorage('dtsync_fps_throttling', String(next));
    postIpcAction('set_background_throttling', { enabled: next });
  }, []);

  const setAccountClass = useCallback((uid: number, classId: string, serial?: string) => {
    setAccountClasses((prev) => {
      const next = { ...prev };
      const scopedKey = serial ? `${serial}:${uid}` : String(uid);
      if (!classId) {
        delete next[scopedKey];
        if (!serial) {
          delete next[String(uid)];
        }
      } else {
        next[scopedKey] = classId;
      }
      const serialized = JSON.stringify(next);
      safeSetStorage('dtsync_account_classes', serialized);
      postIpcAction('set_account_class', {
        user_id: uid,
        name: classId,
        ...(serial ? { device_serial: serial, serial } : {}),
      });
      return next;
    });
  }, []);

  const setTeamNote = useCallback((teamId: string, note: string) => {
    const cleanId = teamId || 'all';
    setTeamNotes((prev) => {
      const next = { ...prev };
      if (!note.trim()) {
        delete next[cleanId];
      } else {
        next[cleanId] = note;
      }
      const serialized = JSON.stringify(next);
      safeSetStorage('dtsync_team_notes', serialized);
      return next;
    });
  }, []);

  const activateComfortMode = useCallback(() => {
    const targetPayload = getTargetPayload();
    if (!liveRef.current.isBatteryProtected) {
      setIsBatteryProtected(true);
      safeSetStorage('dtsync_battery_protect', 'true');
      postIpcAction('toggle_battery_protect', { enabled: true, ...targetPayload });
    }
    if (!liveRef.current.isFpsThrottling) {
      setIsFpsThrottling(true);
      safeSetStorage('dtsync_fps_throttling', 'true');
      postIpcAction('set_background_throttling', { enabled: true });
    }
    postIpcAction('turn_screen_off', targetPayload);
    showToast(
      tRef.current(
        'toast_comfort_enabled',
        'Mode Confort Session activé (Écran OFF · Charge 80% · Éco FPS).',
      ),
      'success',
    );
  }, [getTargetPayload, showToast]);

  const triggerPowerButton = useCallback(() => {
    postIpcAction('toggle_power_button', getTargetPayload());
  }, [getTargetPayload]);

  const triggerPurgeCache = useCallback(() => {
    postIpcAction('purge_cache', getTargetPayload());
    showToast(tRef.current('toast_cache_purging', 'Cache en cours de purge...'), 'info');
  }, [getTargetPayload, showToast]);

  const triggerResetAdb = useCallback(() => {
    postIpcAction('reset_adb');
    showToast(tRef.current('toast_adb_reset', 'Serveur ADB réinitialisé'), 'info');
  }, [showToast]);

  const tileWindows = useCallback((mode: 'grid' | 'focus' = 'grid') => {
    postIpcAction(mode === 'focus' ? 'tile_focus' : 'tile_windows', { mode });
  }, []);

  const resetPlacements = useCallback(() => {
    postIpcAction('reset_window_placements');
    showToast(tRef.current('toast_placements_reset', 'Positions mémorisées réinitialisées'), 'success');
  }, [showToast]);

  const takeScreenshot = useCallback(
    (slot?: number, askFolder = false, explicitSerial?: string) => {
      const payload = explicitSerial
        ? { device_serial: explicitSerial, serial: explicitSerial }
        : getTargetPayload();
      postIpcAction('take_screenshot', {
        ...(typeof slot === 'number' ? { slot } : {}),
        ask_folder: askFolder,
        ...payload,
      });
    },
    [getTargetPayload],
  );

  const takeTeamScreenshots = useCallback(() => {
    postIpcAction('take_team_screenshots');
  }, []);

  const toggleRecording = useCallback(
    (askFolder = false, explicitSerial?: string) => {
      const payload = explicitSerial
        ? { device_serial: explicitSerial, serial: explicitSerial }
        : getTargetPayload();
      postIpcAction('toggle_recording', { ask_folder: askFolder, ...payload });
    },
    [getTargetPayload],
  );

  const chooseCaptureDir = useCallback(() => {
    postIpcAction('choose_capture_dir');
  }, []);

  const openCaptureDir = useCallback(() => {
    postIpcAction('open_capture_dir');
  }, []);

  const runHardwareDiagnostic = useCallback(() => {
    setIsRunningDiagnostic(true);
    setActiveModal('diagnostic');
    postIpcAction('run_hardware_diagnostic');
  }, []);

  const exportConfig = useCallback(() => {
    postIpcAction('export_config');
  }, []);

  const importConfig = useCallback(() => {
    postIpcAction('import_config');
  }, []);

  const scheduleApplyConfigAll = useCallback((payload: Record<string, unknown>) => {
    pendingApplyConfigPayloadRef.current = payload;
    if (applyConfigAllTimerRef.current !== null) {
      window.clearTimeout(applyConfigAllTimerRef.current);
    }
    applyConfigAllTimerRef.current = window.setTimeout(() => {
      applyConfigAllTimerRef.current = null;
      const latest = pendingApplyConfigPayloadRef.current;
      pendingApplyConfigPayloadRef.current = null;
      if (latest) {
        postIpcAction('apply_config_all_devices', latest);
      }
    }, 16);
  }, []);

  const setCameraZoom = useCallback(
    (zoom: CameraZoomId) => {
      setCameraZoomState(zoom);
      safeSetStorage('dtsync_camera_zoom', zoom);
      sendAction('set_camera_zoom', { zoom });
      if (liveRef.current.applyAllDevices && liveRef.current.multiDevices.length > 1) {
        scheduleApplyConfigAll({
          codec: liveRef.current.videoCodec,
          preset: liveRef.current.qualityPreset,
          mode: liveRef.current.displayMode,
          zoom,
        });
      }
    },
    [sendAction, scheduleApplyConfigAll],
  );

  const selectCodec = useCallback(
    (codec: VideoCodecId) => {
      setVideoCodec(codec);
      safeSetStorage('dtsync_video_codec', codec);
      sendAction('set_video_codec', { codec });
      if (liveRef.current.applyAllDevices && liveRef.current.multiDevices.length > 1) {
        scheduleApplyConfigAll({
          codec,
          preset: liveRef.current.qualityPreset,
          mode: liveRef.current.displayMode,
          zoom: liveRef.current.cameraZoom,
        });
      }
    },
    [sendAction, scheduleApplyConfigAll],
  );

  const selectPreset = useCallback(
    (preset: QualityPresetId) => {
      setQualityPreset(preset);
      safeSetStorage('dtsync_quality_preset', preset);
      sendAction('set_preset', { preset });
      if (liveRef.current.applyAllDevices && liveRef.current.multiDevices.length > 1) {
        scheduleApplyConfigAll({
          codec: liveRef.current.videoCodec,
          preset,
          mode: liveRef.current.displayMode,
          zoom: liveRef.current.cameraZoom,
        });
      }
    },
    [sendAction, scheduleApplyConfigAll],
  );

  const selectDisplayMode = useCallback(
    (mode: DisplayModeId) => {
      setDisplayMode(mode);
      safeSetStorage('dtsync_display_mode', mode);
      sendAction('set_display_mode', { mode });
      if (liveRef.current.applyAllDevices && liveRef.current.multiDevices.length > 1) {
        scheduleApplyConfigAll({
          codec: liveRef.current.videoCodec,
          preset: liveRef.current.qualityPreset,
          mode,
          zoom: liveRef.current.cameraZoom,
        });
      }
    },
    [sendAction, scheduleApplyConfigAll],
  );

  const lastAutoCodecConnRef = useRef<'usb' | 'wifi' | null>(null);
  useEffect(() => {
    const activeDev =
      (deviceSourceFilter !== 'all'
        ? multiDevices.find((d) => d.serial === deviceSourceFilter)
        : undefined) ?? multiDevices[0];
    const connRaw = activeDev
      ? activeDev.connection_type || ''
      : deviceInfo.is_connected
        ? deviceInfo.connection_type || ''
        : '';
    const connKind: 'usb' | 'wifi' | null = connRaw.toLowerCase().includes('wi-fi')
      ? 'wifi'
      : connRaw.trim()
        ? 'usb'
        : null;
    if (!autoUsbWifiCodec || !connKind) {
      lastAutoCodecConnRef.current = connKind;
      return;
    }
    if (lastAutoCodecConnRef.current !== connKind) {
      lastAutoCodecConnRef.current = connKind;
      if (connKind === 'usb') {
        if (liveRef.current.videoCodec !== 'h264') {
          selectCodec('h264');
        }
      } else {
        if (liveRef.current.videoCodec === 'h264') {
          selectCodec('h265');
        }
        setLowLatencyIdr(true);
        safeSetStorage('dtsync_low_latency_idr', 'true');
      }
    }
  }, [autoUsbWifiCodec, deviceSourceFilter, multiDevices, deviceInfo, selectCodec]);

  const applyCustomPreset = useCallback(
    (name: string) => {
      // Built-in quick presets OR saved custom presets
      const builtInMap: Record<
        string,
        { preset: QualityPresetId; codec?: VideoCodecId; mode?: DisplayModeId; label: string }
      > = {
        ultra_120: { preset: 'ultra', codec: 'h264', label: 'Ultra 120 FPS' },
        perf_60: { preset: 'perf', codec: 'h264', label: 'Performance 60 FPS' },
        balanced_45: { preset: 'balanced', codec: 'h264', label: 'Équilibré 45 FPS' },
        eco_30: { preset: 'eco', codec: 'h264', label: 'Éco Batterie 30 FPS' },
      };
      const builtIn = builtInMap[name];
      if (builtIn) {
        setQualityPreset(builtIn.preset);
        safeSetStorage('dtsync_quality_preset', builtIn.preset);
        sendAction('set_preset', { preset: builtIn.preset });
        if (builtIn.codec) {
          setVideoCodec(builtIn.codec);
          safeSetStorage('dtsync_video_codec', builtIn.codec);
          sendAction('set_video_codec', { codec: builtIn.codec });
        }
        if (liveRef.current.applyAllDevices && multiDevices.length > 1) {
          scheduleApplyConfigAll({
            codec: builtIn.codec || liveRef.current.videoCodec,
            preset: builtIn.preset,
            mode: liveRef.current.displayMode,
            zoom: liveRef.current.cameraZoom,
          });
        }
        showToast(`Profil « ${builtIn.label} » appliqué`, 'success');
        return;
      }

      const data = customPresets[name];
      if (!data) return;
      const nextPreset = (data.preset || name) as QualityPresetId;
      const nextCodec: VideoCodecId =
        data.codec === 'h264' || data.codec === 'h265' || data.codec === 'av1'
          ? data.codec
          : liveRef.current.videoCodec;
      const nextMode = (data.mode || liveRef.current.displayMode) as DisplayModeId;
      const nextZoom = data.zoom ? normalizeZoom(data.zoom) : liveRef.current.cameraZoom;
      setQualityPreset(nextPreset);
      setVideoCodec(nextCodec);
      if (data.mode) setDisplayMode(nextMode);
      if (data.zoom) setCameraZoomState(nextZoom);
      sendAction('set_preset', { preset: nextPreset });
      sendAction('set_video_codec', { codec: nextCodec });
      sendAction('set_display_mode', { mode: nextMode });
      if (data.zoom) sendAction('set_camera_zoom', { zoom: nextZoom });
      if (liveRef.current.applyAllDevices && multiDevices.length > 1) {
        scheduleApplyConfigAll({
          codec: nextCodec,
          preset: nextPreset,
          mode: nextMode,
          zoom: nextZoom,
        });
      }
      showToast(`Profil "${name}" appliqué`, 'success');
    },
    [customPresets, multiDevices.length, sendAction, showToast, scheduleApplyConfigAll],
  );

  const saveCustomPreset = useCallback(
    (name: string) => {
      const clean = name.trim();
      if (!clean) return;
      const presetData: CustomPresetData = {
        preset: String(liveRef.current.qualityPreset),
        codec: liveRef.current.videoCodec,
        mode: liveRef.current.displayMode,
        zoom: liveRef.current.cameraZoom,
      };
      postIpcAction('save_custom_preset', {
        preset_name: clean,
        preset_data: presetData,
      });
      setActiveModal(null);
      showToast(`Profil "${clean}" enregistré`, 'success');
    },
    [showToast],
  );

  const deleteCustomPreset = useCallback(
    (name: string) => {
      if (!name) return;
      postIpcAction('delete_custom_preset', { preset_name: name });
      showToast(`Profil "${name}" supprimé`, 'info');
    },
    [showToast],
  );

  const cycleNext = useCallback(() => postIpcAction('cycle_next'), []);
  const cyclePrev = useCallback(() => postIpcAction('cycle_prev'), []);

  const renameDevice = useCallback((serial: string, customName: string) => {
    postIpcAction('rename_device', {
      device_serial: serial,
      serial,
      custom_name: customName.trim(),
    });
  }, []);

  const createClone = useCallback((deviceSerial?: string, slot?: number) => {
    setCloneProgress({
      slot: slot ?? 2,
      serial: deviceSerial || '',
      percent: 5,
      label: 'Initialisation du clonage...',
    });
    postIpcAction('create_clone', {
      ...(typeof slot === 'number' ? { slot } : {}),
      ...(deviceSerial ? { device_serial: deviceSerial, serial: deviceSerial } : {}),
    });
  }, []);

  const confirmDeleteClone = useCallback(() => {
    if (!deletingClone) return;
    postIpcAction('delete_clone', {
      user_id: deletingClone.userId,
      slot: deletingClone.slot,
      ...(deletingClone.serial
        ? { device_serial: deletingClone.serial, serial: deletingClone.serial }
        : {}),
    });
    setDeletingClone(null);
    setActiveModal(null);
  }, [deletingClone]);

  const installDofus = useCallback((userId: number, slot?: number, deviceSerial?: string) => {
    postIpcAction('install_account', {
      user_id: userId,
      ...(typeof slot === 'number' ? { slot } : {}),
      ...(deviceSerial ? { device_serial: deviceSerial, serial: deviceSerial } : {}),
    });
  }, []);

  const openPlayStore = useCallback((pkg = 'com.ankama.dofustouch') => {
    postIpcAction('open_playstore', { package: pkg });
  }, []);

  const loadAlmanaxData = useCallback((forceRefresh = false) => {
    postIpcAction('fetch_almanax', { force: forceRefresh });
  }, []);

  const openWifiConnectModal = useCallback((initialTab?: WifiTabMode | unknown) => {
    const targetTab: WifiTabMode =
      initialTab === 'auto' || initialTab === 'manual' || initialTab === 'qr' ? initialTab : 'qr';
    setWifiTabMode(targetTab);
    setActiveModal('wifi');
    setIsTestingUsb(true);
    if (targetTab === 'qr') {
      setQrStatus('waiting');
      postIpcAction('start_qr_pairing');
    }
    postIpcAction('open_wifi_modal');
    postIpcAction('detect_wifi_ip');
    postIpcAction('get_saved_devices');
    postIpcAction('check_usb_debugging');
  }, []);

  const detectWifiIp = useCallback(() => {
    postIpcAction('detect_wifi_ip');
  }, []);

  const startLanDeviceScan = useCallback(() => {
    setIsScanningLan(true);
    postIpcAction('scan_lan_devices');
  }, []);

  const connectWifiDirect = useCallback(
    (ip: string, port = 5555) => {
      const cleanIp = ip.trim();
      const parsedPort = Number.isFinite(port) ? Math.trunc(port) : 5555;
      if (!isValidIpv4Client(cleanIp) || !isValidPortClient(parsedPort)) {
        const curLang = safeGetStorage('dtsync_lang') || 'fr';
        const msg =
          curLang === 'en'
            ? 'Enter a valid IPv4 address and port (e.g. 192.168.1.45:5555).'
            : curLang === 'es'
              ? 'Introduce una IPv4 y un puerto válidos (ej. 192.168.1.45:5555).'
              : 'Saisissez une adresse IPv4 et un port valides (ex. 192.168.1.45:5555).';
        showToast(msg, 'warn', 5000);
        return;
      }
      postIpcAction('connect_wifi_direct', {
        ip: cleanIp,
        port: parsedPort,
        endpoint: `${cleanIp}:${parsedPort}`,
      });
    },
    [showToast],
  );

  const pairWirelessDebugging = useCallback(
    (ip: string, pairPort: number, code: string, connectPort = 5555) => {
      const cleanIp = ip.trim();
      const cleanCode = code.trim();
      const cleanPairPort = Number.isFinite(pairPort) ? Math.trunc(pairPort) : 0;
      const cleanConnPort = Number.isFinite(connectPort) ? Math.trunc(connectPort) : 5555;
      if (
        !isValidIpv4Client(cleanIp) ||
        !isValidPortClient(cleanPairPort) ||
        !/^\d{6}$/.test(cleanCode) ||
        !isValidPortClient(cleanConnPort)
      ) {
        const curLang = safeGetStorage('dtsync_lang') || 'fr';
        const msg =
          curLang === 'en'
            ? 'Check the IPv4 address, pairing port, and 6-digit pairing code.'
            : curLang === 'es'
              ? 'Verifica la IPv4, el puerto de emparejamiento y el código de 6 dígitos.'
              : "Vérifiez l'adresse IP, le port d'appairage et le code à 6 chiffres.";
        showToast(msg, 'warn', 5000);
        return;
      }
      postIpcAction('pair_wireless_debugging', {
        ip: cleanIp,
        pair_port: cleanPairPort,
        port: cleanConnPort,
        code: cleanCode,
      });
    },
    [showToast],
  );

  const regenerateQrCode = useCallback(() => {
    setQrStatus('waiting');
    postIpcAction('start_qr_pairing');
  }, []);

  const connectSavedDevice = useCallback((dev: SavedDevice) => {
    postIpcAction('connect_saved_device', {
      id: dev.id,
      ip: dev.ip,
      port: dev.port || 5555,
    });
  }, []);

  const deleteSavedDevice = useCallback((id: string) => {
    postIpcAction('delete_saved_device', { id });
  }, []);

  const toggleDeviceAutoConnect = useCallback((id: string, enabled: boolean) => {
    postIpcAction('set_device_auto_connect', { id, enabled });
  }, []);

  const toggleAutoConnectAll = useCallback((enabled: boolean) => {
    liveRef.current.savedDevices.forEach((dev) => {
      postIpcAction('set_device_auto_connect', { id: dev.id, enabled });
    });
  }, []);

  const setActiveTeam = useCallback((teamId: string) => {
    setActiveTeamIdState(teamId || 'all');
    postIpcAction('set_active_team', { id: teamId || 'all', team_id: teamId || 'all' });
  }, []);

  const saveTeam = useCallback((team: TeamPreset) => {
    setTeams((prev) => {
      const idx = prev.findIndex((t) => t.id === team.id);
      if (idx >= 0) {
        const next = [...prev];
        next[idx] = team;
        return next;
      }
      return [...prev, team];
    });
    postIpcAction('save_team', { team });
    setActiveModal(null);
    setEditingTeam(null);
  }, []);

  const deleteTeam = useCallback((teamId: string) => {
    postIpcAction('delete_team', { id: teamId, team_id: teamId });
    setDeletingTeam(null);
    setActiveModal(null);
  }, []);

  const launchActiveTeam = useCallback(() => {
    if (activeTeamId === 'all' || !activeTeamId) {
      postIpcAction('launch_all');
      return;
    }
    postIpcAction('launch_team', { id: activeTeamId, team_id: activeTeamId });
  }, [activeTeamId]);

  const stopActiveTeam = useCallback(() => {
    if (activeTeamId === 'all' || !activeTeamId) {
      postIpcAction('stop_all');
      return;
    }
    postIpcAction('stop_team', { id: activeTeamId, team_id: activeTeamId });
  }, [activeTeamId]);

  const restartActiveTeam = useCallback(() => {
    if (activeTeamId === 'all' || !activeTeamId) {
      postIpcAction('restart_all');
      return;
    }
    postIpcAction('restart_team', { id: activeTeamId, team_id: activeTeamId });
  }, [activeTeamId]);

  const toggleDailyTaskCheck = useCallback((taskId: string, slot: number) => {
    const checkKey = `${taskId}_${slot}`;
    setDailyPlanner((prev) => {
      const next: DailyPlannerState = {
        ...prev,
        checks: {
          ...prev.checks,
          [checkKey]: !prev.checks[checkKey],
        },
      };
      safeSetStorage('dtsync_daily_planner', JSON.stringify(next));
      return next;
    });
  }, []);

  const checkAlmanaxForTeam = useCallback((slotCount: number) => {
    const total = Math.max(1, Math.min(12, Math.trunc(slotCount)));
    setDailyPlanner((prev) => {
      const allDone = Array.from({ length: total }, (_, idx) => Boolean(prev.checks[`almanax_${idx + 1}`])).every(Boolean);
      const nextChecks = { ...prev.checks };
      for (let i = 1; i <= total; i++) {
        nextChecks[`almanax_${i}`] = !allDone;
      }
      const next: DailyPlannerState = { ...prev, checks: nextChecks };
      safeSetStorage('dtsync_daily_planner', JSON.stringify(next));
      return next;
    });
  }, []);

  const addDailyTask = useCallback((title: string) => {
    const clean = title.trim();
    if (!clean) return;
    setDailyPlanner((prev) => {
      const next: DailyPlannerState = {
        ...prev,
        tasks: [...prev.tasks, { id: `task_${Date.now()}`, title: clean, default: false }],
      };
      safeSetStorage('dtsync_daily_planner', JSON.stringify(next));
      return next;
    });
  }, []);

  const removeDailyTask = useCallback((taskId: string) => {
    setDailyPlanner((prev) => {
      const next: DailyPlannerState = {
        ...prev,
        tasks: prev.tasks.filter((t) => t.id !== taskId),
      };
      safeSetStorage('dtsync_daily_planner', JSON.stringify(next));
      return next;
    });
  }, []);

  const resetDailyPlanner = useCallback(() => {
    const next: DailyPlannerState = {
      date: getTodayIsoDate(),
      tasks: DEFAULT_DAILY_TASKS,
      checks: {},
    };
    setDailyPlanner(next);
    safeSetStorage('dtsync_daily_planner', JSON.stringify(next));
    showToast(tRef.current('toast_planner_reset', 'Planificateur journalier réinitialisé'), 'info');
  }, [showToast]);

  // Register global window.* callbacks ONCE on mount using stable callbacks + liveRef
  useEffect(() => {
    const win = window as unknown as Record<string, unknown>;

    const applySettings = (settings: Record<string, string>) => {
      if (!settings) return;
      if (!window.__INITIAL_APP_SETTINGS__) window.__INITIAL_APP_SETTINGS__ = {};
      Object.assign(window.__INITIAL_APP_SETTINGS__, settings);

      const themeVal = settings.dtsync_theme || settings.krosmosync_theme;
      if (themeVal && typeof win.setAppTheme === 'function') {
        (win.setAppTheme as (t: string) => void)(themeVal);
      }
      const langVal = settings.dtsync_lang || settings.krosmosync_lang;
      if ((langVal === 'fr' || langVal === 'en' || langVal === 'es') && typeof win.setLanguage === 'function') {
        (win.setLanguage as (l: LangCode) => void)(langVal);
      }
      const codecVal = settings.dtsync_video_codec || settings.dtsync_codec;
      if (codecVal === 'h264' || codecVal === 'h265' || codecVal === 'av1') setVideoCodec(codecVal);
      const presetVal = settings.dtsync_quality_preset || settings.dtsync_preset;
      if (presetVal) setQualityPreset(normalizeQualityPreset(presetVal));
      if (settings.dtsync_display_mode) setDisplayMode(settings.dtsync_display_mode as DisplayModeId);
      if (settings.dtsync_zen_mirror !== undefined) {
        setIsZenMirrorModeState(settings.dtsync_zen_mirror === 'true');
      }
      if (settings.dtsync_mini_hud_mode !== undefined) {
        setIsMiniHudModeState(settings.dtsync_mini_hud_mode === 'true');
      }
      if (
        settings.dtsync_audio_focus_mode === 'off' ||
        settings.dtsync_audio_focus_mode === 'active_only' ||
        settings.dtsync_audio_focus_mode === 'mirror_pc'
      ) {
        setAudioFocusModeState(settings.dtsync_audio_focus_mode);
      }
      if (settings.dtsync_audio_duck_level !== undefined) {
        setAudioDuckLevelState(settings.dtsync_audio_duck_level || '0.12');
      }
      if (settings.dtsync_mirror_audio_dup !== undefined) {
        setMirrorAudioDup(settings.dtsync_mirror_audio_dup === 'true');
      }
      if (settings.dtsync_low_latency_idr !== undefined) {
        setLowLatencyIdr(settings.dtsync_low_latency_idr !== 'false');
      }
      if (settings.dtsync_auto_usb_wifi_codec !== undefined) {
        setAutoUsbWifiCodec(settings.dtsync_auto_usb_wifi_codec === 'true');
      }
      if (settings.dtsync_minimize_to_tray !== undefined) {
        setMinimizeToTray(settings.dtsync_minimize_to_tray === 'true');
      }
      if (settings.dtsync_render_driver_d3d11 !== undefined) {
        setRenderDriverD3d11(settings.dtsync_render_driver_d3d11 === 'true');
      }
      if (settings.dtsync_win11_colored_borders !== undefined) {
        setWin11ColoredBorders(settings.dtsync_win11_colored_borders !== 'false');
      }
      if (settings.dtsync_keep_game_on_close !== undefined) {
        setKeepGameOnClose(settings.dtsync_keep_game_on_close === 'true');
      }
      if (settings.dtsync_mirror_crop !== undefined) {
        setMirrorCropState(settings.dtsync_mirror_crop);
      }
      if (settings.dtsync_mirror_orientation !== undefined) {
        setMirrorOrientationState(settings.dtsync_mirror_orientation);
      }
      if (settings.dtsync_gamepad_uhid !== undefined) {
        setGamepadUhid(settings.dtsync_gamepad_uhid === 'true');
      }
      if (settings.dtsync_scoped_account_aliases) {
        try {
          const parsedAliases = JSON.parse(settings.dtsync_scoped_account_aliases) as Record<string, string>;
          if (parsedAliases && typeof parsedAliases === 'object') {
            scopedAliasesRef.current = parsedAliases;
            setAccountAliases((prev) => ({ ...prev, ...parsedAliases }));
          }
        } catch {
          // Ignore invalid JSON scoped aliases
        }
      }
      if (settings.dtsync_camera_zoom) setCameraZoomState(normalizeZoom(settings.dtsync_camera_zoom));
      if (settings.dtsync_layout_persistence !== undefined) {
        setIsLayoutPersistent(settings.dtsync_layout_persistence !== 'false');
      }
      if (settings.dtsync_auto_maximize !== undefined) {
        setIsAutoMaximize(settings.dtsync_auto_maximize === 'true');
      }
      if (settings.dtsync_auto_rotation !== undefined) {
        setIsAutoRotation(settings.dtsync_auto_rotation !== 'false');
      }
      if (settings.dtsync_physical_keyboard !== undefined) {
        setIsPhysicalKeyboard(settings.dtsync_physical_keyboard !== 'false');
      }
      if (settings.dtsync_ime_policy_local !== undefined) {
        setIsImePolicyLocal(settings.dtsync_ime_policy_local !== 'false');
      }
      if (settings.dtsync_hover_focus !== undefined) {
        setIsHoverFocus(settings.dtsync_hover_focus === 'true');
      }
      if (settings.dtsync_swap_xbuttons !== undefined) {
        setIsSwapXbuttons(settings.dtsync_swap_xbuttons === 'true');
      }
      if (settings.dtsync_multi_monitor_tiling !== undefined) {
        setIsMultiMonitorTiling(settings.dtsync_multi_monitor_tiling === 'true');
      }
      if (settings.dtsync_battery_protect !== undefined) {
        setIsBatteryProtected(settings.dtsync_battery_protect === 'true');
      }
      if (settings.dtsync_battery_unrestricted !== undefined) {
        const unrestricted = settings.dtsync_battery_unrestricted === 'true';
        liveRef.current.isBatteryUnrestricted = unrestricted;
        setIsBatteryUnrestricted(unrestricted);
      }
      const fpsThrottlingRaw = settings.dtsync_fps_throttling ?? settings.krosmosync_fps_throttling;
      if (fpsThrottlingRaw !== undefined) {
        setIsFpsThrottling(fpsThrottlingRaw !== 'false');
      }
      if (settings.dtsync_auto_tile_after_launch !== undefined) {
        const enabled = settings.dtsync_auto_tile_after_launch === 'true';
        setIsAutoTileAfterLaunch(enabled);
        hydrateLocalStorage('dtsync_auto_tile_after_launch', String(enabled));
      }
      if (settings.dtsync_team_notes) {
        try {
          const parsedNotes = JSON.parse(settings.dtsync_team_notes) as Record<string, string>;
          if (parsedNotes && typeof parsedNotes === 'object') {
            setTeamNotes(parsedNotes);
            hydrateLocalStorage('dtsync_team_notes', JSON.stringify(parsedNotes));
          }
        } catch {
          // Ignore invalid JSON team notes
        }
      }
      if (settings.dtsync_account_classes) {
        try {
          const parsedCls = JSON.parse(settings.dtsync_account_classes) as Record<string, string>;
          if (parsedCls && typeof parsedCls === 'object') {
            setAccountClasses(parsedCls);
            hydrateLocalStorage('dtsync_account_classes', JSON.stringify(parsedCls));
          }
        } catch {
          // Ignore invalid JSON account classes
        }
      }

      const cycleRaw = settings.dtsync_cycle_hotkey || settings.krosmosync_cycle_hotkey;
      if (cycleRaw) {
        const parsed = parseSavedHotkey(cycleRaw, '²', 0xde);
        setCycleHotkey(parsed.name);
      }

      const slotDefaults: Array<[number, string, number]> = [
        [1, 'F1', 0x70],
        [2, 'F2', 0x71],
        [3, 'F3', 0x72],
        [4, 'F4', 0x73],
        [5, 'F5', 0x74],
        [6, 'F6', 0x75],
        [7, 'F7', 0x76],
        [8, 'F8', 0x77],
      ];
      const nextSlots: Record<number, string> = {
        1: 'F1',
        2: 'F2',
        3: 'F3',
        4: 'F4',
        5: 'F5',
        6: 'F6',
        7: 'F7',
        8: 'F8',
      };
      slotDefaults.forEach(([slot, defName, defVk]) => {
        const raw =
          settings[`dtsync_slot_hotkey_${slot}`] ||
          settings[`dtsync_slot_${slot}_hotkey`] ||
          settings[`krosmosync_slot_${slot}_hotkey`];
        const parsed = parseSavedHotkey(raw, defName, defVk);
        nextSlots[slot] = parsed.name;
      });
      setSlotHotkeys(nextSlots);
    };

    win.appendLog = appendLog;
    win.updateVitals = (v: DeviceVitals) => {
      const next = v || DEFAULT_VITALS;
      setVitals((prev) => (shallowEqualVitals(prev, next) ? prev : next));
      const hasLiveDevice =
        next.battery_percent !== null ||
        next.temperature_c !== null ||
        liveRef.current.multiDevices.length > 0 ||
        liveRef.current.deviceInfo.is_connected;
      if (hasLiveDevice && typeof next.is_battery_protected_80 === 'boolean') {
        setIsBatteryProtected(next.is_battery_protected_80);
      }
      if (typeof next.temperature_c === 'number') {
        if (next.temperature_c >= 40.5 && !thermalWarnedRef.current) {
          thermalWarnedRef.current = true;
          showToast(
            tRef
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
      if (payload) {
        setCaptureStatus((prev) => {
          if (payload.last_screenshot_file && payload.last_screenshot_file !== prev.last_screenshot_file) {
            showToast(tRef.current('toast_capture_saved', 'Capture enregistrée.'), 'success', 4800, [
              { label: tRef.current('btn_open', 'Ouvrir'), onClick: () => postIpcAction('open_capture_file') },
              { label: tRef.current('btn_folder', 'Dossier'), onClick: () => postIpcAction('open_capture_dir') },
            ]);
          } else if (prev.is_recording && !payload.is_recording) {
            showToast(tRef.current('toast_video_saved', 'Vidéo enregistrée avec succès.'), 'success', 4800, [
              { label: tRef.current('btn_folder', 'Dossier'), onClick: () => postIpcAction('open_capture_dir') },
            ]);
          }
          return payload;
        });
      }
    };
    win.updateAppUpdateAvailable = (info: UpdateAvailableInfo) => {
      if (info?.version) {
        setUpdateAvailable(info);
      }
    };
    win.updateDiagnosticResult = (report: DiagnosticReport) => {
      setIsRunningDiagnostic(false);
      if (report) setDiagnosticReport(report);
    };
    win.updateUsbDebugStatus = (status: UsbDebugStatus) => {
      setIsTestingUsb(false);
      if (status) setUsbDebugStatus(status);
    };
    win.updateAccountState = (userId: number, isRunning: boolean, serial?: string) => {
      setRunningAccounts((prev) => {
        const next = { ...prev };
        if (serial) {
          next[`${serial}:${userId}`] = Boolean(isRunning);
        } else {
          next[String(userId)] = Boolean(isRunning);
        }
        return next;
      });
    };
    win.updateLiveFps = (fpsText: string) => {
      const next = fpsText || '--';
      setLiveFps((prev) => (prev === next ? prev : next));
    };
    win.updateActiveWindows = (list: ActiveGameWindow[]) => {
      const next = Array.isArray(list) ? list : [];
      setActiveGameWindows((prev) => (areActiveGameWindowsEqual(prev, next) ? prev : next));
    };
    win.updateTabletScreenState = (off: boolean) => setIsScreenOff(Boolean(off));
    win.updateDeviceInfo = (info: DeviceInfo) => {
      const safe = info || DEFAULT_DEVICE_INFO;
      setDeviceInfo((prev) => (shallowEqualDeviceInfo(prev, safe) ? prev : safe));
      const isWifiConn = Boolean(safe.is_connected && safe.connection_type?.toLowerCase().includes('wi-fi'));
      setIsWifiMode(isWifiConn);
    };
    win.updateMouseInfo = (info: MouseInfo) => {
      const safe = info || DEFAULT_MOUSE_INFO;
      setMouseInfo((prev) => (shallowEqualMouseInfo(prev, safe) ? prev : safe));
    };
    win.updateMirrorState = (active: boolean) => setIsMirrorActive(Boolean(active));
    win.updateAlmanaxData = (days: AlmanaxDay[]) => {
      const list = Array.isArray(days) ? days : [];
      setAlmanaxDays(list);
      if (win._autoOpenDetail && (list[1] || list[0])) {
        win._autoOpenDetail = false;
        setSelectedAlmanaxDay(list[1] || list[0]);
        setActiveModal('almanax-detail');
      }
    };
    win.updateAccountsDetected = (list: DetectedAccountStatus[]) => {
      setAccountsDetected(Array.isArray(list) ? list : []);
    };
    win.updateAutoRotationState = (auto: boolean) => setIsAutoRotation(Boolean(auto));
    const flushStartupAutoConnect = (
      nextList: SavedDevice[],
      connected: MultiDeviceItem[],
      currentWifiIp: string,
    ) => {
      if (startupAutoConnectDoneRef.current || nextList.length === 0) return;
      startupAutoConnectDoneRef.current = true;
      pendingSavedAutoConnectRef.current = null;
      if (startupAutoConnectTimerRef.current !== null) {
        window.clearTimeout(startupAutoConnectTimerRef.current);
        startupAutoConnectTimerRef.current = null;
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
    };

    const applyMultiDevicesPayload = (list: MultiDeviceItem[]) => {
      const arr = Array.isArray(list) ? list : [];
      multiDevicesArrivedRef.current = true;
      setMultiDevices((prev) => (areMultiDevicesEqual(prev, arr) ? prev : arr));
      if (pendingSavedAutoConnectRef.current) {
        flushStartupAutoConnect(
          pendingSavedAutoConnectRef.current,
          arr,
          liveRef.current.deviceInfo.wifi_ip || '',
        );
      }
      if (arr.length > 0) {
        setTargetDeviceSerial((prev) =>
          prev && arr.some((d) => d.serial === prev) ? prev : arr[0].serial,
        );
      } else {
        setTargetDeviceSerial('');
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
      setDeviceMirrorStates((prev) => {
        const merged: Record<string, boolean> = {};
        for (const [k, v] of Object.entries(prev)) {
          if (connectedSerials.has(k)) merged[k] = v;
        }
        Object.assign(merged, nextMirrors);
        return areBooleanRecordsEqual(prev, merged) ? prev : merged;
      });
      setRunningAccounts((prev) => {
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
    };

    win.flushPendingMultiDevices = () => {
      if ((win._isEditingDeviceName as boolean) === true) return;
      const queued = pendingMultiDevicesRef.current;
      if (queued) {
        pendingMultiDevicesRef.current = null;
        applyMultiDevicesPayload(queued);
      }
    };

    win.updateMultiDevices = (list: MultiDeviceItem[]) => {
      const nextArr = Array.isArray(list) ? list : [];
      const editingSerial = win._editingDeviceSerial as string | null | undefined;
      if ((win._isEditingDeviceName as boolean) === true) {
        const editedDeviceMissing =
          Boolean(editingSerial) && !nextArr.some((d) => d.serial === editingSerial);
        if (!editedDeviceMissing) {
          pendingMultiDevicesRef.current = nextArr;
          return;
        }
        win._isEditingDeviceName = false;
        win._editingDeviceSerial = null;
      }
      pendingMultiDevicesRef.current = null;
      applyMultiDevicesPayload(nextArr);
    };
    win.updateCustomPresets = (presets: Record<string, CustomPresetData>) => {
      setCustomPresets(presets || {});
    };
    win.updateLanScanResults = (list: DiscoveredLanDevice[], stillScanning = false) => {
      setLanScanResults(Array.isArray(list) ? list : []);
      setIsScanningLan(Boolean(stillScanning));
    };
    win.updateSavedDevices = (list: SavedDevice[]) => {
      const nextList = Array.isArray(list) ? list : [];
      setSavedDevices(nextList);
      if (!startupAutoConnectDoneRef.current && nextList.length > 0) {
        if (multiDevicesArrivedRef.current) {
          flushStartupAutoConnect(
            nextList,
            liveRef.current.multiDevices,
            liveRef.current.deviceInfo.wifi_ip || '',
          );
        } else {
          pendingSavedAutoConnectRef.current = nextList;
          if (startupAutoConnectTimerRef.current === null) {
            startupAutoConnectTimerRef.current = window.setTimeout(() => {
              startupAutoConnectTimerRef.current = null;
              if (pendingSavedAutoConnectRef.current) {
                flushStartupAutoConnect(
                  pendingSavedAutoConnectRef.current,
                  liveRef.current.multiDevices,
                  liveRef.current.deviceInfo.wifi_ip || '',
                );
              }
            }, 2200);
          }
        }
      }
    };
    win.updateTeamsList = (list: TeamPreset[]) => {
      setTeams(Array.isArray(list) ? list : []);
    };
    win.updateActiveTeamId = (id: string) => {
      setActiveTeamIdState(id || 'all');
    };
    win.updateQrPairing = (data: QrPairingData) => {
      setQrData(data || null);
      setQrStatus('waiting');
    };
    win.updateQrPairingStatus = (status: QrPairingStatus) => {
      setQrStatus(status || 'waiting');
      if (status === 'success') {
        showToast(tRef.current('toast_wifi_qr_ok', 'Appairage Wi-Fi QR réussi !'), 'success');
      }
    };
    win.updateLayoutPersistence = (enabled: boolean) => setIsLayoutPersistent(Boolean(enabled));
    win.updateAutoMaximize = (enabled: boolean) => setIsAutoMaximize(Boolean(enabled));
    win.updateAccountAliases = (aliases: Record<string, string>) => {
      setAccountAliases({ ...(aliases || {}), ...scopedAliasesRef.current });
    };
    win.updateAccountOrder = (order: number[]) => {
      if (Array.isArray(order) && order.length > 0) setAccountOrder(order);
    };
    win.initAppSettings = applySettings;

    win.switchRightTab = (tab: string) => {
      if (tab === 'almanax') {
        setAlmanaxDrawerOpen(true);
        setActiveRightTabState('almanax');
        postIpcAction('fetch_almanax', { force: false });
      } else if (
        tab === 'maintenance' ||
        tab === 'screen' ||
        tab === 'quality' ||
        tab === 'daily'
      ) {
        setAlmanaxDrawerOpen(false);
        setActiveRightTabState(tab as RightTabId);
      }
    };
    win.toggleLogs = (force?: boolean) => {
      setIsLogsOpenState((prev) => (typeof force === 'boolean' ? force : !prev));
    };
    win.openAccountGuideModal = () => setActiveModal('account-guide');
    win.closeAccountGuideModal = () => setActiveModal((p) => (p === 'account-guide' ? null : p));
    win.openIslandGuideModal = () => setActiveModal('account-guide');
    win.closeIslandGuideModal = () => setActiveModal((p) => (p === 'account-guide' ? null : p));
    win.openCloneGuideModal = () => setActiveModal('account-guide');
    win.closeCloneGuideModal = () => setActiveModal((p) => (p === 'account-guide' ? null : p));
    win.openCloneReadyModal = (slot = 4) => setCloneTipSlot(slot);
    win.updateCloneProgress = (payload: {
      slot: number;
      serial?: string;
      percent: number;
      label: string;
      completed?: boolean;
      failed?: boolean;
    }) => {
      if (!payload) return;
      if (payload.failed) {
        setCloneProgress(null);
        showToast(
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
        setCloneProgress({
          slot: completedSlot,
          serial: payload.serial || '',
          percent: 100,
          label: payload.label || 'Compte opérationnel !',
        });
        setCloneTipSlot(completedSlot);
        showToast(
          `DOFUS Touch #${cloneNum} prêt (Compte ${completedSlot}) ! À la 1re connexion, choisissez DOFUS Touch #${cloneNum} puis « Une seule fois ».`,
          'success',
          7500,
        );
        if (cloneClearTimerRef.current !== null) {
          window.clearTimeout(cloneClearTimerRef.current);
        }
        cloneClearTimerRef.current = window.setTimeout(() => {
          cloneClearTimerRef.current = null;
          setCloneProgress(null);
          postIpcAction('refresh_accounts');
        }, 900);
        return;
      }
      setCloneProgress({
        slot: payload.slot || 2,
        serial: payload.serial || '',
        percent: payload.percent || 10,
        label: payload.label || 'Initialisation...',
      });
    };
    win.openUsbGuideModal = () => setActiveModal('usb-guide');
    win.toggleMiniHudFromTray = () => {
      setIsMiniHudModeState((prev) => {
        const next = !prev;
        safeSetStorage('dtsync_mini_hud_mode', String(next));
        if (next) postIpcAction('get_active_windows');
        return next;
      });
    };
    win.closeUsbGuideModal = () => setActiveModal((p) => (p === 'usb-guide' ? null : p));
    win.openWifiConnectModal = openWifiConnectModal;
    win.closeWifiConnectModal = () => setActiveModal((p) => (p === 'wifi' ? null : p));
    win.openAlmanaxDetailModal = openAlmanaxDetailModal;
    win.closeAlmanaxDetailModal = () =>
      setActiveModal((p) => (p === 'almanax-detail' ? null : p));
    win.loadAlmanaxData = loadAlmanaxData;
    win.connectSavedDevice = (idOrDev: string | SavedDevice) => {
      if (typeof idOrDev === 'string') {
        const found = liveRef.current.savedDevices.find(
          (d) => d.id === idOrDev || d.ip === idOrDev,
        );
        if (found) connectSavedDevice(found);
      } else if (idOrDev) {
        connectSavedDevice(idOrDev);
      }
    };
    win.deleteSavedDevice = deleteSavedDevice;
    win.refreshDevicesAndAccounts = refreshDevicesAndAccounts;
    win.toggleMirror = toggleMirror;
    win.toggleDeviceMirror = toggleDeviceMirror;
    win.toggleTabletScreen = toggleTabletScreen;
    win.toggleWifi = toggleWifi;
    win.updateWifiState = (enabled: boolean) => setIsWifiMode(Boolean(enabled));
    win.toggleBatteryProtect = toggleBatteryProtect;
    win.updateBatteryProtectState = (enabled: boolean) => setIsBatteryProtected(Boolean(enabled));
    win.toggleBatteryUnrestricted = toggleBatteryUnrestricted;
    win.updateBatteryUnrestrictedState = (enabled: boolean) => {
      const next = Boolean(enabled);
      liveRef.current.isBatteryUnrestricted = next;
      setIsBatteryUnrestricted(next);
    };
    win.toggleMute = toggleMute;
    win.updateMuteState = (enabled: boolean) => setIsMuted(Boolean(enabled));
    win.toggleLayoutPersistence = toggleLayoutPersistence;
    win.toggleAutoMaximize = toggleAutoMaximize;
    win.togglePhysicalKeyboard = togglePhysicalKeyboard;
    win.toggleImePolicyLocal = toggleImePolicyLocal;
    win.updateInstanceCrashed = (payload: {
      serial?: string;
      user_id: number;
      slot?: number;
      name?: string;
    }) => {
      if (!payload || typeof payload.user_id !== 'number') return;
      const slotNum = payload.slot || 1;
      const labelName = payload.name || `Compte ${slotNum}`;
      const msg = tRef
        .current('toast_crash_title', 'Session fermée de façon inattendue : {name} (F{slot})')
        .replace('{name}', labelName)
        .replace('{slot}', String(slotNum));
      showToast(msg, 'warn', 9000, [
        {
          label: tRef.current('btn_crash_relaunch', 'Relancer'),
          onClick: () =>
            launchAccount(payload.user_id, labelName, slotNum, payload.serial || undefined),
        },
      ]);
    };
    win.updateCaptureSaved = (payload: { path?: string; count?: number }) => {
      const cnt = payload?.count ?? 1;
      const msg =
        cnt > 1
          ? tRef
              .current('toast_multi_capture_saved', '{count} capture(s) enregistrée(s)')
              .replace('{count}', String(cnt))
          : tRef.current('toast_capture_saved', 'Capture enregistrée.');
      showToast(msg, 'success', 5500, [
        {
          label: tRef.current('btn_open_file', 'Ouvrir'),
          onClick: () => postIpcAction('open_capture_file'),
        },
        {
          label: tRef.current('btn_open_folder', 'Dossier'),
          onClick: () => postIpcAction('open_capture_dir'),
        },
      ]);
    };
    win.resetPlacements = resetPlacements;
    win.triggerPowerButton = triggerPowerButton;
    win.triggerPurgeCache = triggerPurgeCache;
    win.triggerResetAdb = triggerResetAdb;
    win.switchGuideBrand = (b: GuideBrand) => setGuideBrand(b);
    win.regenerateQrCode = regenerateQrCode;
    win.disconnectDevice = disconnectDevice;
    win.disconnectAllDevices = disconnectAllDevices;
    win.setVideoCodec = selectCodec;
    win.triggerPairWifiConnect = () => {
      const ipInput = document.getElementById('wifi-pair-ip') as HTMLInputElement | null;
      const portInput = document.getElementById('wifi-pair-port') as HTMLInputElement | null;
      const codeInput = document.getElementById('wifi-pair-code') as HTMLInputElement | null;
      const ip = (
        ipInput?.value ||
        liveRef.current.wifiPairIp ||
        liveRef.current.wifiDetectedIp ||
        ''
      ).trim();
      const pairPort = parseInt(portInput?.value || liveRef.current.wifiPairPort || '37000', 10);
      const code = (codeInput?.value || liveRef.current.wifiPairCode || '').trim();
      const connectPort = parseInt(liveRef.current.wifiPort || '5555', 10);
      if (!ip) return;
      if (code) {
        pairWirelessDebugging(ip, pairPort, code, connectPort);
      } else {
        connectWifiDirect(ip, connectPort);
      }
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
    return () => {
      if (startupAutoConnectTimerRef.current !== null) {
        window.clearTimeout(startupAutoConnectTimerRef.current);
        startupAutoConnectTimerRef.current = null;
      }
      if (applyConfigAllTimerRef.current !== null) {
        window.clearTimeout(applyConfigAllTimerRef.current);
        applyConfigAllTimerRef.current = null;
      }
      if (cloneClearTimerRef.current !== null) {
        window.clearTimeout(cloneClearTimerRef.current);
        cloneClearTimerRef.current = null;
      }
    };
  }, [
    appendLog,
    showToast,
    openWifiConnectModal,
    openAlmanaxDetailModal,
    loadAlmanaxData,
    connectSavedDevice,
    deleteSavedDevice,
    refreshDevicesAndAccounts,
    toggleMirror,
    toggleDeviceMirror,
    toggleTabletScreen,
    toggleWifi,
    toggleBatteryProtect,
    toggleBatteryUnrestricted,
    toggleMute,
    toggleLayoutPersistence,
    toggleAutoMaximize,
    togglePhysicalKeyboard,
    toggleImePolicyLocal,
    launchAccount,
    resetPlacements,
    triggerPowerButton,
    triggerPurgeCache,
    triggerResetAdb,
    regenerateQrCode,
    disconnectDevice,
    disconnectAllDevices,
    selectCodec,
    pairWirelessDebugging,
    connectWifiDirect,
  ]);

  // Save & restore trigger focus across modal open/close cycles
  useEffect(() => {
    const isDialogOpen = Boolean(activeModal) || cloneTipSlot !== null;
    if (isDialogOpen && !wasDialogOpenRef.current) {
      const active = document.activeElement;
      if (active instanceof HTMLElement && !active.closest('.modal-backdrop')) {
        lastFocusedBeforeModalRef.current = active;
      }
    } else if (!isDialogOpen && wasDialogOpenRef.current) {
      const prev = lastFocusedBeforeModalRef.current;
      lastFocusedBeforeModalRef.current = null;
      if (prev && prev.isConnected) {
        window.requestAnimationFrame(() => prev.focus());
      }
    }
    wasDialogOpenRef.current = isDialogOpen;
  }, [activeModal, cloneTipSlot]);

  // Global dashboard keyboard shortcuts (dynamic slotHotkeys + F1-F8 focus, Alt+O screen off, Escape)
  useEffect(() => {
    const onGlobalKey = (e: KeyboardEvent) => {
      if (liveRef.current.rebindingCycle || liveRef.current.rebindingSlot !== null) return;
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') {
        if (e.key === 'Escape') {
          (e.target as HTMLElement).blur();
        }
        return;
      }
      if (e.key === 'Escape') {
        if (liveRef.current.cloneTipSlot !== null) {
          setCloneTipSlot(null);
        } else if (liveRef.current.activeModal) {
          closeModal();
        } else if (liveRef.current.isAlmanaxDrawerOpen) {
          setAlmanaxDrawerOpen(false);
        }
        return;
      }
      if (e.key === '?') {
        e.preventDefault();
        setActiveModal((prev) => (prev === 'shortcuts' ? null : 'shortcuts'));
        return;
      }
      if (e.altKey && e.key.toLowerCase() === 'o') {
        e.preventDefault();
        toggleTabletScreen();
        return;
      }

      // Build flattened ordered list of ready accounts across connected devices
      const orderedAccounts: Array<{ userId: number; slot: number; serial: string }> = [];
      const devs = buildEffectiveDevices(
        liveRef.current.multiDevices,
        liveRef.current.deviceInfo,
        liveRef.current.accountsDetected,
      );
      for (const dev of devs) {
        const sorted = sortAccountsByOrder(
          (dev.accounts || []).filter((a) => a.state === 'Ready'),
          liveRef.current.accountOrder,
        );
        for (const acc of sorted) {
          orderedAccounts.push({
            userId: acc.user_id ?? (acc.slot - 1) * 10,
            slot: acc.slot,
            serial: dev.serial,
          });
        }
      }

      const pressedKey = e.key.toUpperCase();
      const hotkeys = liveRef.current.slotHotkeys;
      for (let slotNum = 1; slotNum <= 8; slotNum++) {
        const configuredName = (hotkeys[slotNum] || `F${slotNum}`).toUpperCase();
        if (pressedKey === configuredName) {
          const target = orderedAccounts[slotNum - 1];
          if (target) {
            e.preventDefault();
            focusAccount(target.userId, target.slot, target.serial);
          }
          return;
        }
      }
    };
    window.addEventListener('keydown', onGlobalKey);
    return () => window.removeEventListener('keydown', onGlobalKey);
  }, [closeModal, toggleTabletScreen, focusAccount]);

  // Initial backend sync calls
  useEffect(() => {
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
      logs,
      isLogsOpen,
      setIsLogsOpen,
      logsHeight,
      setLogsHeight,
      appendLog,
      clearLogs,
      showToast,
    }),
    [logs, isLogsOpen, setIsLogsOpen, logsHeight, setLogsHeight, appendLog, clearLogs, showToast],
  );

  const telemetryValue = useMemo<DtsyncTelemetryContextValue>(
    () => ({
      vitals,
      liveFps,
    }),
    [vitals, liveFps],
  );

  const resolvedUsbDebugStatus = useMemo<UsbDebugStatus>(() => {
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
  }, [usbDebugStatus, multiDevices, deviceInfo]);

  const mainValue = useMemo<DtsyncContextValue>(
    () => ({
      activeRightTab,
      setActiveRightTab,
      isAlmanaxDrawerOpen,
      setAlmanaxDrawerOpen,
      almanaxMultiplier,
      setAlmanaxMultiplier,
      selectedAlmanaxDay,
      openAlmanaxDetailModal,
      activeModal,
      openModal,
      closeModal,
      editingTeam,
      openTeamModal,
      deletingTeam,
      openDeleteTeamModal,
      deletingClone,
      openDeleteCloneModal,
      removingDevice,
      openRemoveDeviceModal,
      confirmRemoveDevice,
      deviceInfo,
      multiDevices,
      mouseInfo,
      accountsDetected,
      runningAccounts,
      accountAliases,
      accountOrder,
      savedDevices,
      lanScanResults,
      isScanningLan,
      collapsedDevices,
      toggleDeviceCollapse,
      targetDeviceSerial,
      setTargetDeviceSerial,
      applyAllDevices,
      setApplyAllDevices,
      deviceSourceFilter,
      setDeviceSourceFilter,
      isMirrorActive,
      deviceMirrorStates,
      isScreenOff,
      isWifiMode,
      isBatteryProtected,
      isBatteryUnrestricted,
      isMuted,
      isAutoRotation,
      isLayoutPersistent,
      isAutoMaximize,
      isAutoTileAfterLaunch,
      isPhysicalKeyboard,
      isImePolicyLocal,
      isHoverFocus,
      isSwapXbuttons,
      isMultiMonitorTiling,
      isFpsThrottling,
      videoCodec,
      qualityPreset,
      displayMode,
      cameraZoom,
      setCameraZoom,
      customPresets,
      teams,
      activeTeamId,
      almanaxDays,
      cycleHotkey,
      slotHotkeys,
      rebindingCycle,
      rebindingSlot,
      startRebindCycle,
      startRebindSlot,
      wifiTabMode,
      setWifiTabMode,
      wifiDetectedIp,
      wifiPairIp,
      setWifiPairIp,
      wifiPort,
      setWifiPort,
      wifiPairCode,
      setWifiPairCode,
      wifiPairPort,
      setWifiPairPort,
      guideBrand,
      setGuideBrand,
      qrData,
      qrStatus,
      cloneProgress,
      cloneTipSlot,
      dismissCloneTip,
      dailyPlanner,
      toggleDailyTaskCheck,
      checkAlmanaxForTeam,
      addDailyTask,
      removeDailyTask,
      resetDailyPlanner,
      showToast,
      dismissToast,
      updateAvailable,
      accountClasses,
      setAccountClass,
      teamNotes,
      setTeamNote,
      activateComfortMode,
      isZenMirrorMode,
      setZenMirrorMode,
      audioFocusMode,
      setAudioFocusMode,
      audioDuckLevel,
      setAudioDuckLevel,
      mirrorAudioDup,
      toggleMirrorAudioDup,
      lowLatencyIdr,
      toggleLowLatencyIdr,
      autoUsbWifiCodec,
      toggleAutoUsbWifiCodec,
      minimizeToTray,
      toggleMinimizeToTray,
      renderDriverD3d11,
      toggleRenderDriverD3d11,
      win11ColoredBorders,
      toggleWin11ColoredBorders,
      keepGameOnClose,
      toggleKeepGameOnClose,
      mirrorCrop,
      setMirrorCrop,
      mirrorOrientation,
      setMirrorOrientation,
      gamepadUhid,
      toggleGamepadUhid,
      isMiniHudMode,
      setMiniHudMode,
      activeGameWindows,
      refreshActiveWindows,
      takeScreenshotClipboard,
      togglePip,
      sendAction,
      launchAccount,
      restartAccount,
      stopAccount,
      focusAccount,
      saveAccountAlias,
      reorderAccounts,
      launchAll,
      launchDeviceAll,
      launchQuickSession,
      stopAll,
      restartAll,
      toggleMirror,
      toggleDeviceMirror,
      disconnectDevice,
      resumeDevice,
      disconnectAllDevices,
      refreshDevicesAndAccounts,
      toggleTabletScreen,
      toggleWifi,
      toggleBatteryProtect,
      toggleBatteryUnrestricted,
      toggleMute,
      toggleAutoRotation,
      rotateScreen,
      toggleLayoutPersistence,
      toggleAutoMaximize,
      toggleAutoTileAfterLaunch,
      togglePhysicalKeyboard,
      toggleImePolicyLocal,
      toggleHoverFocus,
      toggleSwapXbuttons,
      toggleMultiMonitorTiling,
      toggleFpsThrottling,
      triggerPowerButton,
      triggerPurgeCache,
      triggerResetAdb,
      tileWindows,
      resetPlacements,
      captureStatus,
      takeScreenshot,
      takeTeamScreenshots,
      toggleRecording,
      chooseCaptureDir,
      openCaptureDir,
      diagnosticReport,
      isRunningDiagnostic,
      runHardwareDiagnostic,
      exportConfig,
      importConfig,
      selectCodec,
      selectPreset,
      selectDisplayMode,
      applyCustomPreset,
      saveCustomPreset,
      deleteCustomPreset,
      cycleNext,
      cyclePrev,
      renameDevice,
      createClone,
      confirmDeleteClone,
      installDofus,
      openPlayStore,
      loadAlmanaxData,
      openWifiConnectModal,
      usbDebugStatus: resolvedUsbDebugStatus,
      isTestingUsb,
      checkUsbDebugging,
      detectWifiIp,
      startLanDeviceScan,
      connectWifiDirect,
      pairWirelessDebugging,
      regenerateQrCode,
      connectSavedDevice,
      deleteSavedDevice,
      toggleDeviceAutoConnect,
      toggleAutoConnectAll,
      setActiveTeam,
      saveTeam,
      deleteTeam,
      launchActiveTeam,
      stopActiveTeam,
      restartActiveTeam,
    }),
    [
      activeRightTab,
      setActiveRightTab,
      isAlmanaxDrawerOpen,
      almanaxMultiplier,
      selectedAlmanaxDay,
      openAlmanaxDetailModal,
      activeModal,
      openModal,
      closeModal,
      editingTeam,
      openTeamModal,
      deletingTeam,
      openDeleteTeamModal,
      deletingClone,
      openDeleteCloneModal,
      removingDevice,
      openRemoveDeviceModal,
      confirmRemoveDevice,
      deviceInfo,
      multiDevices,
      mouseInfo,
      accountsDetected,
      runningAccounts,
      accountAliases,
      accountOrder,
      savedDevices,
      lanScanResults,
      isScanningLan,
      collapsedDevices,
      toggleDeviceCollapse,
      targetDeviceSerial,
      applyAllDevices,
      deviceSourceFilter,
      isMirrorActive,
      deviceMirrorStates,
      isScreenOff,
      isWifiMode,
      isBatteryProtected,
      isBatteryUnrestricted,
      isMuted,
      isAutoRotation,
      isLayoutPersistent,
      isAutoMaximize,
      isAutoTileAfterLaunch,
      isPhysicalKeyboard,
      isImePolicyLocal,
      isHoverFocus,
      isSwapXbuttons,
      isMultiMonitorTiling,
      isFpsThrottling,
      videoCodec,
      qualityPreset,
      displayMode,
      cameraZoom,
      setCameraZoom,
      customPresets,
      teams,
      activeTeamId,
      almanaxDays,
      cycleHotkey,
      slotHotkeys,
      rebindingCycle,
      rebindingSlot,
      startRebindCycle,
      startRebindSlot,
      wifiTabMode,
      wifiDetectedIp,
      wifiPairIp,
      wifiPort,
      wifiPairCode,
      wifiPairPort,
      guideBrand,
      qrData,
      qrStatus,
      cloneProgress,
      cloneTipSlot,
      dismissCloneTip,
      dailyPlanner,
      toggleDailyTaskCheck,
      checkAlmanaxForTeam,
      addDailyTask,
      removeDailyTask,
      resetDailyPlanner,
      showToast,
      dismissToast,
      updateAvailable,
      accountClasses,
      setAccountClass,
      teamNotes,
      setTeamNote,
      activateComfortMode,
      isZenMirrorMode,
      setZenMirrorMode,
      audioFocusMode,
      setAudioFocusMode,
      audioDuckLevel,
      setAudioDuckLevel,
      mirrorAudioDup,
      toggleMirrorAudioDup,
      lowLatencyIdr,
      toggleLowLatencyIdr,
      autoUsbWifiCodec,
      toggleAutoUsbWifiCodec,
      minimizeToTray,
      toggleMinimizeToTray,
      renderDriverD3d11,
      toggleRenderDriverD3d11,
      win11ColoredBorders,
      toggleWin11ColoredBorders,
      keepGameOnClose,
      toggleKeepGameOnClose,
      mirrorCrop,
      setMirrorCrop,
      mirrorOrientation,
      setMirrorOrientation,
      gamepadUhid,
      toggleGamepadUhid,
      isMiniHudMode,
      setMiniHudMode,
      activeGameWindows,
      refreshActiveWindows,
      takeScreenshotClipboard,
      togglePip,
      sendAction,
      launchAccount,
      restartAccount,
      stopAccount,
      focusAccount,
      saveAccountAlias,
      reorderAccounts,
      launchAll,
      launchDeviceAll,
      launchQuickSession,
      stopAll,
      restartAll,
      toggleMirror,
      toggleDeviceMirror,
      disconnectDevice,
      resumeDevice,
      disconnectAllDevices,
      refreshDevicesAndAccounts,
      toggleTabletScreen,
      toggleWifi,
      toggleBatteryProtect,
      toggleBatteryUnrestricted,
      toggleMute,
      toggleAutoRotation,
      rotateScreen,
      toggleLayoutPersistence,
      toggleAutoMaximize,
      toggleAutoTileAfterLaunch,
      togglePhysicalKeyboard,
      toggleImePolicyLocal,
      toggleHoverFocus,
      toggleSwapXbuttons,
      toggleMultiMonitorTiling,
      toggleFpsThrottling,
      triggerPowerButton,
      triggerPurgeCache,
      triggerResetAdb,
      tileWindows,
      resetPlacements,
      captureStatus,
      takeScreenshot,
      takeTeamScreenshots,
      toggleRecording,
      chooseCaptureDir,
      openCaptureDir,
      diagnosticReport,
      isRunningDiagnostic,
      runHardwareDiagnostic,
      exportConfig,
      importConfig,
      selectCodec,
      selectPreset,
      selectDisplayMode,
      applyCustomPreset,
      saveCustomPreset,
      deleteCustomPreset,
      cycleNext,
      cyclePrev,
      renameDevice,
      createClone,
      confirmDeleteClone,
      installDofus,
      openPlayStore,
      loadAlmanaxData,
      openWifiConnectModal,
      resolvedUsbDebugStatus,
      isTestingUsb,
      checkUsbDebugging,
      detectWifiIp,
      startLanDeviceScan,
      connectWifiDirect,
      pairWirelessDebugging,
      regenerateQrCode,
      connectSavedDevice,
      deleteSavedDevice,
      toggleDeviceAutoConnect,
      toggleAutoConnectAll,
      setActiveTeam,
      saveTeam,
      deleteTeam,
      launchActiveTeam,
      stopActiveTeam,
      restartActiveTeam,
    ],
  );

  const toastsValue = useMemo<DtsyncToastsContextValue>(
    () => ({
      toasts,
      dismissToast,
    }),
    [toasts, dismissToast],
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
        React.createElement(DtsyncContext.Provider, { value: mainValue }, children),
      ),
    ),
  );
};

export function useDtsyncToasts(): DtsyncToastsContextValue {
  const ctx = useContext(DtsyncToastsContext);
  if (!ctx) {
    throw new Error('useDtsyncToasts must be used inside <DtsyncProvider>');
  }
  return ctx;
}

export function useDtsyncLogs(): DtsyncLogsContextValue {
  const ctx = useContext(DtsyncLogsContext);
  if (!ctx) {
    throw new Error('useDtsyncLogs must be used inside <DtsyncProvider>');
  }
  return ctx;
}

export function useDtsyncTelemetry(): DtsyncTelemetryContextValue {
  const ctx = useContext(DtsyncTelemetryContext);
  if (!ctx) {
    throw new Error('useDtsyncTelemetry must be used inside <DtsyncProvider>');
  }
  return ctx;
}

export function useDtsync(): DtsyncContextValue {
  const ctx = useContext(DtsyncContext);
  if (!ctx) {
    throw new Error('useDtsync must be used inside <DtsyncProvider>');
  }
  return ctx;
}
