export type ThemeId =
  | 'obsidian'
  | 'slate'
  | 'tactical'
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
export type VideoCodecId = 'h264' | 'h265';
export type DisplayModeId = 'tablet2k' | 'tablet1080p' | 'phone900p' | 'phone720p';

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
  is_battery_protected_80: boolean;
  thermal_status: string;
  temperature_c: number | null;
  free_ram_gb: string | null;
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

export interface HotkeyBinding {
  vk: number;
  name: string;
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

export interface ToastMessage {
  id: number;
  message: string;
  type: 'info' | 'success' | 'warn' | 'almanax';
}

export interface CaptureStatusPayload {
  capture_dir: string;
  is_recording: boolean;
  recording_file: string | null;
  recording_serial: string | null;
  recording_started_epoch_ms: number | null;
  last_screenshot_file: string | null;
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
