import type { Dispatch, MutableRefObject, SetStateAction } from 'react';
import type {
  AudioFocusMode,
  DisplayModeId,
  LangCode,
  ThemeId,
  VideoCodecId,
} from '../types/dtsync';
import { hydrateLocalStorage } from '../utils/storage';
import type { MirrorScreenPolicy } from './dtsyncTypes';
import { SLOT_HOTKEY_DEFAULTS } from './dtsyncDefaults';
import {
  normalizeQualityPreset,
  normalizeZoom,
  parseSavedHotkey,
  type CameraZoomId,
} from './hotkeyUtils';

export interface SettingsHydratorTargets {
  hydrateThemeRef: MutableRefObject<(theme: ThemeId) => void>;
  hydrateLangRef: MutableRefObject<(lang: LangCode) => void>;
  setVideoCodec: Dispatch<SetStateAction<VideoCodecId>>;
  setQualityPreset: Dispatch<SetStateAction<string>>;
  setDisplayMode: Dispatch<SetStateAction<DisplayModeId>>;
  setIsZenMirrorModeState: Dispatch<SetStateAction<boolean>>;
  setIsMiniHudModeState: Dispatch<SetStateAction<boolean>>;
  setAudioFocusModeState: Dispatch<SetStateAction<AudioFocusMode>>;
  setAudioDuckLevelState: Dispatch<SetStateAction<string>>;
  setMirrorAudioDup: Dispatch<SetStateAction<boolean>>;
  setLowLatencyIdr: Dispatch<SetStateAction<boolean>>;
  setAutoUsbWifiCodec: Dispatch<SetStateAction<boolean>>;
  setMinimizeToTray: Dispatch<SetStateAction<boolean>>;
  setRenderDriverD3d11: Dispatch<SetStateAction<boolean>>;
  setLowLatencyEncoder: Dispatch<SetStateAction<boolean>>;
  setFlexDisplay: Dispatch<SetStateAction<boolean>>;
  setLivePreviewDock: Dispatch<SetStateAction<boolean>>;
  setAudioPingGlow: Dispatch<SetStateAction<boolean>>;
  setWin11ColoredBorders: Dispatch<SetStateAction<boolean>>;
  setKeepGameOnClose: Dispatch<SetStateAction<boolean>>;
  setMirrorCropState: Dispatch<SetStateAction<string>>;
  setMirrorOrientationState: Dispatch<SetStateAction<string>>;
  setMirrorScreenPolicyState: Dispatch<SetStateAction<MirrorScreenPolicy>>;
  setGamepadUhid: Dispatch<SetStateAction<boolean>>;
  scopedAliasesRef: MutableRefObject<Record<string, string>>;
  setAccountAliases: Dispatch<SetStateAction<Record<string, string>>>;
  setCameraZoomState: Dispatch<SetStateAction<CameraZoomId>>;
  setIsLayoutPersistent: Dispatch<SetStateAction<boolean>>;
  setIsAutoMaximize: Dispatch<SetStateAction<boolean>>;
  setIsAutoRotation: Dispatch<SetStateAction<boolean>>;
  setIsPhysicalKeyboard: Dispatch<SetStateAction<boolean>>;
  setIsImePolicyLocal: Dispatch<SetStateAction<boolean>>;
  setIsHoverFocus: Dispatch<SetStateAction<boolean>>;
  setIsSwapXbuttons: Dispatch<SetStateAction<boolean>>;
  setIsMultiMonitorTiling: Dispatch<SetStateAction<boolean>>;
  setIsBatteryProtected: Dispatch<SetStateAction<boolean>>;
  setIsBatteryUnrestricted: Dispatch<SetStateAction<boolean>>;
  isBatteryUnrestrictedRef: MutableRefObject<boolean>;
  setBypassCharging: Dispatch<SetStateAction<boolean>>;
  bypassChargingRef: MutableRefObject<boolean>;
  setAntiRightClickBack: Dispatch<SetStateAction<boolean>>;
  setAutoDnd: Dispatch<SetStateAction<boolean>>;
  autoDndRef: MutableRefObject<boolean>;
  setStreamerPrivacy: Dispatch<SetStateAction<boolean>>;
  setIsolateClipboard: Dispatch<SetStateAction<boolean>>;
  setInstantReplay: Dispatch<SetStateAction<boolean>>;
  instantReplayRef: MutableRefObject<boolean>;
  setPcRecAudio: Dispatch<SetStateAction<boolean>>;
  setIsFpsThrottling: Dispatch<SetStateAction<boolean>>;
  setIsAutoTileAfterLaunch: Dispatch<SetStateAction<boolean>>;
  setTeamNotes: Dispatch<SetStateAction<Record<string, string>>>;
  setAccountClasses: Dispatch<SetStateAction<Record<string, string>>>;
  setCycleHotkey: Dispatch<SetStateAction<string>>;
  setSlotHotkeys: Dispatch<SetStateAction<Record<number, string>>>;
}

export function applyAppSettings(
  settings: Record<string, string>,
  t: SettingsHydratorTargets,
): void {
  if (!settings) return;
  if (!window.__INITIAL_APP_SETTINGS__) window.__INITIAL_APP_SETTINGS__ = {};
  Object.assign(window.__INITIAL_APP_SETTINGS__, settings);

  const themeVal = settings.dtsync_theme || settings.krosmosync_theme;
  if (themeVal) t.hydrateThemeRef.current(themeVal as ThemeId);

  const langVal = settings.dtsync_lang || settings.krosmosync_lang;
  if (langVal === 'fr' || langVal === 'en' || langVal === 'es') t.hydrateLangRef.current(langVal);

  const codecVal = settings.dtsync_video_codec || settings.dtsync_codec;
  if (codecVal === 'h264' || codecVal === 'h265' || codecVal === 'av1') t.setVideoCodec(codecVal);

  const presetVal = settings.dtsync_quality_preset || settings.dtsync_preset;
  if (presetVal) t.setQualityPreset(normalizeQualityPreset(presetVal));
  if (settings.dtsync_display_mode) t.setDisplayMode(settings.dtsync_display_mode as DisplayModeId);

  if (settings.dtsync_zen_mirror !== undefined) {
    t.setIsZenMirrorModeState(settings.dtsync_zen_mirror === 'true');
  }
  if (settings.dtsync_mini_hud_mode !== undefined) {
    t.setIsMiniHudModeState(settings.dtsync_mini_hud_mode === 'true');
  }
  if (
    settings.dtsync_audio_focus_mode === 'off' ||
    settings.dtsync_audio_focus_mode === 'active_only' ||
    settings.dtsync_audio_focus_mode === 'mirror_pc'
  ) {
    t.setAudioFocusModeState(settings.dtsync_audio_focus_mode);
  }
  if (settings.dtsync_audio_duck_level !== undefined) {
    t.setAudioDuckLevelState(settings.dtsync_audio_duck_level || '0.20');
  }
  if (settings.dtsync_mirror_audio_dup !== undefined) {
    t.setMirrorAudioDup(settings.dtsync_mirror_audio_dup === 'true');
  }
  if (settings.dtsync_low_latency_idr !== undefined) {
    t.setLowLatencyIdr(settings.dtsync_low_latency_idr !== 'false');
  }
  if (settings.dtsync_auto_usb_wifi_codec !== undefined) {
    t.setAutoUsbWifiCodec(settings.dtsync_auto_usb_wifi_codec === 'true');
  }
  if (settings.dtsync_minimize_to_tray !== undefined) {
    t.setMinimizeToTray(settings.dtsync_minimize_to_tray === 'true');
  }
  if (settings.dtsync_render_driver_d3d11 !== undefined) {
    t.setRenderDriverD3d11(settings.dtsync_render_driver_d3d11 !== 'false');
  }
  if (settings.dtsync_low_latency_encoder !== undefined) {
    t.setLowLatencyEncoder(settings.dtsync_low_latency_encoder === 'true');
  }
  if (settings.dtsync_flex_display !== undefined) {
    t.setFlexDisplay(settings.dtsync_flex_display === 'true');
  }
  if (settings.dtsync_live_preview_dock !== undefined) {
    t.setLivePreviewDock(settings.dtsync_live_preview_dock === 'true');
  }
  if (settings.dtsync_audio_ping_glow !== undefined) {
    t.setAudioPingGlow(settings.dtsync_audio_ping_glow === 'true');
  }
  if (settings.dtsync_win11_colored_borders !== undefined) {
    t.setWin11ColoredBorders(settings.dtsync_win11_colored_borders !== 'false');
  }
  if (settings.dtsync_keep_game_on_close !== undefined) {
    t.setKeepGameOnClose(settings.dtsync_keep_game_on_close === 'true');
  }
  if (settings.dtsync_mirror_crop !== undefined) {
    t.setMirrorCropState(settings.dtsync_mirror_crop);
  }
  if (settings.dtsync_mirror_orientation !== undefined) {
    t.setMirrorOrientationState(settings.dtsync_mirror_orientation);
  }
  if (settings.dtsync_mirror_screen_policy !== undefined) {
    const p = settings.dtsync_mirror_screen_policy;
    t.setMirrorScreenPolicyState(p === 'after_unlock' || p === 'immediate' ? p : 'keep_on');
  }
  if (settings.dtsync_gamepad_uhid !== undefined) {
    t.setGamepadUhid(settings.dtsync_gamepad_uhid === 'true');
  }
  if (settings.dtsync_scoped_account_aliases) {
    try {
      const parsed = JSON.parse(settings.dtsync_scoped_account_aliases) as Record<string, string>;
      if (parsed && typeof parsed === 'object') {
        t.scopedAliasesRef.current = parsed;
        t.setAccountAliases((prev) => ({ ...prev, ...parsed }));
      }
    } catch {
      // Ignore invalid JSON scoped aliases
    }
  }
  if (settings.dtsync_camera_zoom) t.setCameraZoomState(normalizeZoom(settings.dtsync_camera_zoom));
  if (settings.dtsync_layout_persistence !== undefined) {
    t.setIsLayoutPersistent(settings.dtsync_layout_persistence !== 'false');
  }
  if (settings.dtsync_auto_maximize !== undefined) {
    t.setIsAutoMaximize(settings.dtsync_auto_maximize === 'true');
  }
  if (settings.dtsync_auto_rotation !== undefined) {
    t.setIsAutoRotation(settings.dtsync_auto_rotation !== 'false');
  }
  if (settings.dtsync_physical_keyboard !== undefined) {
    t.setIsPhysicalKeyboard(settings.dtsync_physical_keyboard !== 'false');
  }
  if (settings.dtsync_ime_policy_local !== undefined) {
    t.setIsImePolicyLocal(settings.dtsync_ime_policy_local !== 'false');
  }
  if (settings.dtsync_hover_focus !== undefined) {
    t.setIsHoverFocus(settings.dtsync_hover_focus === 'true');
  }
  if (settings.dtsync_swap_xbuttons !== undefined) {
    t.setIsSwapXbuttons(settings.dtsync_swap_xbuttons === 'true');
  }
  if (settings.dtsync_multi_monitor_tiling !== undefined) {
    t.setIsMultiMonitorTiling(settings.dtsync_multi_monitor_tiling === 'true');
  }
  if (settings.dtsync_battery_protect !== undefined) {
    t.setIsBatteryProtected(settings.dtsync_battery_protect === 'true');
  }
  if (settings.dtsync_battery_unrestricted !== undefined) {
    const unrestricted = settings.dtsync_battery_unrestricted === 'true';
    t.isBatteryUnrestrictedRef.current = unrestricted;
    t.setIsBatteryUnrestricted(unrestricted);
  }
  if (settings.dtsync_bypass_charging !== undefined) {
    const bc = settings.dtsync_bypass_charging === 'true';
    t.bypassChargingRef.current = bc;
    t.setBypassCharging(bc);
  }
  if (settings.dtsync_anti_right_click_back !== undefined) {
    t.setAntiRightClickBack(settings.dtsync_anti_right_click_back === 'true');
  }
  if (settings.dtsync_auto_dnd !== undefined) {
    const dnd = settings.dtsync_auto_dnd === 'true';
    t.autoDndRef.current = dnd;
    t.setAutoDnd(dnd);
  }
  if (settings.dtsync_streamer_privacy !== undefined) {
    t.setStreamerPrivacy(settings.dtsync_streamer_privacy === 'true');
  }
  if (settings.dtsync_isolate_clipboard !== undefined) {
    t.setIsolateClipboard(settings.dtsync_isolate_clipboard === 'true');
  }
  if (settings.dtsync_instant_replay !== undefined) {
    const ir = settings.dtsync_instant_replay === 'true';
    t.instantReplayRef.current = ir;
    t.setInstantReplay(ir);
  }
  if (settings.dtsync_pc_rec_audio !== undefined) {
    t.setPcRecAudio(settings.dtsync_pc_rec_audio === 'true');
  }
  const fpsThrottlingRaw = settings.dtsync_fps_throttling ?? settings.krosmosync_fps_throttling;
  if (fpsThrottlingRaw !== undefined) {
    t.setIsFpsThrottling(fpsThrottlingRaw !== 'false');
  }
  if (settings.dtsync_auto_tile_after_launch !== undefined) {
    const enabled = settings.dtsync_auto_tile_after_launch === 'true';
    t.setIsAutoTileAfterLaunch(enabled);
    hydrateLocalStorage('dtsync_auto_tile_after_launch', String(enabled));
  }
  if (settings.dtsync_team_notes) {
    try {
      const parsedNotes = JSON.parse(settings.dtsync_team_notes) as Record<string, string>;
      if (parsedNotes && typeof parsedNotes === 'object') {
        t.setTeamNotes(parsedNotes);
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
        t.setAccountClasses(parsedCls);
        hydrateLocalStorage('dtsync_account_classes', JSON.stringify(parsedCls));
      }
    } catch {
      // Ignore invalid JSON account classes
    }
  }

  const cycleRaw = settings.dtsync_cycle_hotkey || settings.krosmosync_cycle_hotkey;
  if (cycleRaw) {
    t.setCycleHotkey(parseSavedHotkey(cycleRaw, '²', 0xde).name);
  }

  const hasAnySlotKey = SLOT_HOTKEY_DEFAULTS.some(
    ([slot]) =>
      settings[`dtsync_slot_hotkey_${slot}`] !== undefined ||
      settings[`dtsync_slot_${slot}_hotkey`] !== undefined ||
      settings[`krosmosync_slot_${slot}_hotkey`] !== undefined,
  );
  if (hasAnySlotKey) {
    t.setSlotHotkeys((prev) => {
      const nextSlots: Record<number, string> = { ...prev };
      SLOT_HOTKEY_DEFAULTS.forEach(([slot, defName, defVk]) => {
        const raw =
          settings[`dtsync_slot_hotkey_${slot}`] ??
          settings[`dtsync_slot_${slot}_hotkey`] ??
          settings[`krosmosync_slot_${slot}_hotkey`];
        if (raw !== undefined) {
          nextSlots[slot] = parseSavedHotkey(raw, defName, defVk).name;
        }
      });
      return nextSlots;
    });
  }
}
