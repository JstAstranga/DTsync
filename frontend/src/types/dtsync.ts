export type ThemeId =
  | 'obsidian'
  | 'slate'
  | 'tactical'
  | 'ivoire-jour'
  | 'ambre-nuit'
  | 'amakna'
  | 'bonta'
  | 'brakmar'
  | 'pandala'
  | 'tokyo-night'
  | 'nord-frost'
  | 'catppuccin'
  | 'dracula';

export type LangCode = 'fr' | 'en' | 'es';

export type RightTabId = 'quality' | 'screen' | 'maintenance' | 'almanax' | 'daily';

export type QualityPresetId = 'eco' | 'balanced' | 'perf' | 'ultra';
export type VideoCodecId = 'h264' | 'h265' | 'av1';
export type AudioFocusMode = 'off' | 'active_only' | 'mirror_pc';
export type DisplayModeId = 'tablet2k' | 'tablet1080p' | 'phone900p' | 'phone720p';

export interface ActiveGameWindow {
  hwnd: number;
  title: string;
  slot: number;
  is_mirror: boolean;
  pid: number;
  is_foreground: boolean;
  is_pip: boolean;
}

export type AccountDetectionState =
  | 'Ready'
  | 'NeedInstall'
  | 'MissingClone'
  | 'SamsungNoClone'
  | 'NotInstalled';

export interface DetectedAccountStatus {
  slot: number;
  user_id: number | null;
  display_name: string;
  kind_desc: string;
  color_hex: string;
  state: AccountDetectionState;
  status_badge: string;
  can_auto_install: boolean;
  action_type: string;
  is_running?: boolean;
  needs_update?: boolean;
  profile_name?: string;
}

export interface MultiDeviceItem {
  serial: string;
  model: string;
  custom_name: string;
  manufacturer: string;
  form_factor: string;
  connection_type: string;
  is_connected: boolean;
  is_mirror_active: boolean;
  is_paused: boolean;
  battery_percent: number | null;
  temperature_c: number | null;
  latency_ms: number | null;
  usb_speed?: string | null;
  oauth_active?: boolean;
  accounts: DetectedAccountStatus[];
}

export interface DeviceInfo {
  is_connected: boolean;
  serial: string;
  model: string;
  manufacturer: string;
  android_version: string;
  form_factor: string;
  connection_type: string;
  resolution_summary: string;
  is_tablet: boolean;
  hw_serial?: string;
  wifi_ip?: string;
}

export interface DeviceVitals {
  battery_percent: number | null;
  is_charging: boolean;
  is_plugged?: boolean;
  is_battery_protected_80: boolean;
  thermal_status: string;
  temperature_c: number | null;
  free_ram_gb: string | null;
  ram_total_gb?: string | null;
  ram_free_mb?: number | null;
  ram_total_mb?: number | null;
  battery_current_ma?: number | null;
  bypass_charging_requested?: boolean;
  bypass_charging_active?: boolean;
  cpu_load_percent: number | null;
  gpu_load_percent: number | null;
  latency_ms: number | null;
  live_bandwidth_mbps: string | null;
  is_layout_persistence_enabled?: boolean | null;
  is_auto_maximize_enabled?: boolean | null;
  connection_type?: string | null;
  usb_speed?: string | null;
}

export interface MouseInfo {
  is_connected: boolean;
  name: string;
  vendor: string;
  has_side_buttons: boolean;
  buttons_count: number;
}

export interface SavedDevice {
  id: string;
  name: string;
  model: string;
  ip: string;
  port: number;
  connection_type: string;
  last_seen: number;
  auto_connect: boolean;
}

export interface DiscoveredLanDevice {
  ip: string;
  mac: string;
  vendor: string;
  is_adb_open: boolean;
  adb_port: number;
  mdns_name: string | null;
  latency_ms: number | null;
  status: string;
}

export interface TeamMember {
  device_serial: string;
  user_id: number;
  slot: number;
  account_name?: string | null;
}

export interface TeamPreset {
  id: string;
  name: string;
  icon: string;
  members: TeamMember[];
  layout_mode?: 'grid' | 'focus' | '';
  quality_preset?: QualityPresetId | '';
  audio_focus_mode?: AudioFocusMode | '';
  auto_comfort?: boolean;
}

export interface AlmanaxDay {
  date: string;
  day_offset: number;
  day_label: string;
  meryde_name: string;
  meryde_desc: string;
  bonus_title: string;
  bonus_desc: string;
  quest_name: string;
  item_name: string;
  item_quantity: number;
  item_icon_url: string;
  tags?: string[];
}

export interface CustomPresetData {
  preset: string;
  codec: string;
  mode: string;
  zoom?: string;
}

export interface QrPairingData {
  service: string;
  password: string;
  svg: string;
}

export type QrPairingStatus = 'waiting' | 'pairing' | 'connecting' | 'success' | 'error';

export type LogCategory = 'all' | 'system' | 'game' | 'alert';

export interface LogEntry {
  id: number;
  time: string;
  tag: string;
  tagClass: string;
  lineClass: string;
  text: string;
  categories: LogCategory[];
  lastLineColor: string;
}

export interface DailyTask {
  id: string;
  title: string;
  default?: boolean;
}

export interface DailyPlannerState {
  date: string;
  tasks: DailyTask[];
  checks: Record<string, boolean>;
}

export interface CloneProgressState {
  slot: number;
  serial: string;
  percent: number;
  label: string;
}

export interface ToastAction {
  label: string;
  onClick: () => void;
}

export interface ToastMessage {
  id: number;
  message: string;
  type: 'info' | 'success' | 'warn' | 'almanax';
  actions?: ToastAction[];
}

export interface UpdateAvailableInfo {
  version: string;
  url: string;
  notes_url?: string;
  download_url?: string;
  sha256_url?: string;
  published_at?: string;
}

export interface UpdateCheckResult {
  up_to_date: boolean;
  latest_version?: string;
  error?: string;
}

export interface UpdateProgressState {
  state: 'downloading' | 'verifying' | 'ready' | 'installing' | 'error';
  percent: number;
  version?: string;
  staged_dir?: string;
  error?: string;
}

export interface DofusClassMeta {
  id: string;
  name: string;
  color: string;
  lightBorder?: boolean;
}

export const DOFUS_CLASSES: DofusClassMeta[] = [
  { id: 'iop', name: 'Iop', color: '#E05252' },
  { id: 'cra', name: 'Crâ', color: '#22C55E' },
  { id: 'eni', name: 'Eniripsa', color: '#F472B6' },
  { id: 'panda', name: 'Pandawa', color: '#E5E7EB', lightBorder: true },
  { id: 'feca', name: 'Féca', color: '#38BDF8' },
  { id: 'sacri', name: 'Sacrieur', color: '#B91C1C' },
  { id: 'enu', name: 'Enutrof', color: '#FACC15' },
  { id: 'sram', name: 'Sram', color: '#A855F7' },
  { id: 'xel', name: 'Xélor', color: '#6366F1' },
  { id: 'eca', name: 'Ecaflip', color: '#F97316' },
  { id: 'osa', name: 'Osamodas', color: '#60A5FA' },
  { id: 'sadi', name: 'Sadida', color: '#16A34A' },
  { id: 'zob', name: 'Zobal', color: '#FB7185' },
  { id: 'roub', name: 'Roublard', color: '#DC2626' },
  { id: 'steam', name: 'Steamer', color: '#06B6D4' },
];

export function getClassSwatchStyle(
  cls: Pick<DofusClassMeta, 'color' | 'lightBorder'> | undefined,
): { backgroundColor: string; border: string } {
  if (!cls) {
    return { backgroundColor: 'var(--border-strong)', border: '1px solid transparent' };
  }
  return {
    backgroundColor: cls.color,
    border: cls.lightBorder ? '1px solid var(--text-muted)' : '1px solid var(--border-strong)',
  };
}

export function resolveAccountClass(
  accountClasses: Record<string, string>,
  serial: string,
  uid: number,
): DofusClassMeta | undefined {
  const classId = (serial && accountClasses[`${serial}:${uid}`]) || accountClasses[String(uid)];
  if (!classId) return undefined;
  return DOFUS_CLASSES.find((c) => c.id === classId);
}

export function resolveAccountAlias(
  accountAliases: Record<string, string>,
  serial: string,
  uid: number,
  fallback: string,
): string {
  const scoped = serial ? accountAliases[`${serial}:${uid}`] : undefined;
  if (scoped && scoped.trim()) return scoped;
  const legacy = accountAliases[String(uid)];
  if (legacy && legacy.trim()) return legacy;
  return fallback;
}

export interface AlmanaxBonusHighlight {
  badge: string;
  tone: 'xp' | 'craft' | 'drop' | 'eco';
}

export function classifyAlmanaxBonus(title: string, desc: string): AlmanaxBonusHighlight | null {
  const txt = `${title} ${desc}`.toLowerCase();
  if (txt.includes('expérience') || txt.includes('experience') || txt.includes('xp')) {
    return { badge: 'XP+', tone: 'xp' };
  }
  if (
    txt.includes('économie') ||
    txt.includes('economie') ||
    txt.includes('ingrédient') ||
    txt.includes('ingredient') ||
    txt.includes('kamas')
  ) {
    return { badge: 'Éco+', tone: 'eco' };
  }
  if (
    txt.includes('métier') ||
    txt.includes('metier') ||
    txt.includes('craft') ||
    txt.includes('récolte') ||
    txt.includes('recolte') ||
    txt.includes('forgemagie')
  ) {
    return { badge: 'Craft+', tone: 'craft' };
  }
  if (txt.includes('butin') || txt.includes('drop') || txt.includes('prospection')) {
    return { badge: 'Drop+', tone: 'drop' };
  }
  return null;
}

export interface CaptureStatusPayload {
  capture_dir: string;
  is_recording: boolean;
  recording_file: string | null;
  recording_serial: string | null;
  recording_started_epoch_ms: number | null;
  last_screenshot_file: string | null;
  replay_enabled?: boolean;
  replay_buffered_secs?: number;
  pc_rec_audio_enabled?: boolean;
}

export interface DiagnosticCheckItem {
  label: string;
  status: 'ok' | 'warn' | 'err' | string;
  detail: string;
}

export interface DiagnosticReport {
  summary: string;
  level: 'ok' | 'warn' | 'err' | string;
  checks: DiagnosticCheckItem[];
}

export type UsbDebugState =
  | 'usb_ready'
  | 'unauthorized'
  | 'wifi_only'
  | 'offline'
  | 'not_detected';

export interface UsbDebugStatus {
  state: UsbDebugState;
  model: string;
  usb_serial: string;
  wifi_serial: string;
  detail: string;
}
