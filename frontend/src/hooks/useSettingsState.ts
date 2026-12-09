import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { MutableRefObject } from 'react';
import type { DeviceInfo, MultiDeviceItem, ToastMessage } from '../types/dtsync';
import { postIpcAction } from '../utils/storage';
import { useDisplayVideoSettings, usePersistedBool } from './useDisplayVideoSettings';

interface UseSettingsStateParams {
  showToast: (msg: string, type?: ToastMessage['type'], durationMs?: number) => void;
  tRef: MutableRefObject<(key: string, fallback?: string) => string>;
  getTargetPayload: () => Record<string, unknown>;
  sendAction: (action: string, payload?: Record<string, unknown>) => void;
  applyAllDevicesRef: MutableRefObject<boolean>;
  multiDevicesRef: MutableRefObject<MultiDeviceItem[]>;
  multiDevices: MultiDeviceItem[];
  deviceSourceFilter: string;
  deviceInfo: DeviceInfo;
  hasActiveSession: boolean;
}

export function useSettingsState(params: UseSettingsStateParams) {
  const { showToast, tRef, getTargetPayload, applyAllDevicesRef, hasActiveSession } = params;
  const hasActiveSessionRef = useRef(hasActiveSession);
  hasActiveSessionRef.current = hasActiveSession;
  const [hasPendingNextLaunchChanges, setHasPendingNextLaunchChanges] = useState(false);

  useEffect(() => {
    if (!hasActiveSession) {
      setHasPendingNextLaunchChanges(false);
    }
  }, [hasActiveSession]);

  const markPendingNextLaunchChange = useCallback(() => {
    if (hasActiveSessionRef.current) {
      setHasPendingNextLaunchChanges(true);
    }
  }, []);

  const dismissPendingNextLaunchChanges = useCallback(() => {
    setHasPendingNextLaunchChanges(false);
  }, []);

  const applyAndRelaunch = useCallback(() => {
    const target = applyAllDevicesRef.current ? {} : getTargetPayload();
    postIpcAction('apply_and_relaunch', target);
    setHasPendingNextLaunchChanges(false);
  }, [applyAllDevicesRef, getTargetPayload]);

  const displayVideo = useDisplayVideoSettings({
    ...params,
    hasActiveSessionRef,
    markPendingNextLaunchChange,
  });

  const minimizeToTrayState = usePersistedBool('dtsync_minimize_to_tray', false);
  const livePreviewDockState = usePersistedBool('dtsync_live_preview_dock', false);
  const audioPingGlowState = usePersistedBool('dtsync_audio_ping_glow', false);
  const bypassChargingState = usePersistedBool('dtsync_bypass_charging', false);
  const antiRightClickBackState = usePersistedBool('dtsync_anti_right_click_back', false, undefined, markPendingNextLaunchChange);
  const autoDndState = usePersistedBool('dtsync_auto_dnd', false);
  const streamerPrivacyState = usePersistedBool('dtsync_streamer_privacy', false);
  const isolateClipboardState = usePersistedBool('dtsync_isolate_clipboard', false, undefined, markPendingNextLaunchChange);
  const instantReplayState = usePersistedBool('dtsync_instant_replay', false);
  const pcRecAudioState = usePersistedBool('dtsync_pc_rec_audio', false);
  const win11ColoredBordersState = usePersistedBool('dtsync_win11_colored_borders', true);
  const keepGameOnCloseState = usePersistedBool('dtsync_keep_game_on_close', false, undefined, markPendingNextLaunchChange);
  const gamepadUhidState = usePersistedBool('dtsync_gamepad_uhid', false, undefined, markPendingNextLaunchChange);

  const batteryProtectState = usePersistedBool('dtsync_battery_protect', false);
  const batteryUnrestrictedState = usePersistedBool('dtsync_battery_unrestricted', false);
  const autoRotationState = usePersistedBool('dtsync_auto_rotation', true);
  const layoutPersistentState = usePersistedBool('dtsync_layout_persistence', true);
  const autoMaximizeState = usePersistedBool('dtsync_auto_maximize', false);
  const autoTileAfterLaunchState = usePersistedBool('dtsync_auto_tile_after_launch', false, undefined, markPendingNextLaunchChange);
  const physicalKeyboardState = usePersistedBool('dtsync_physical_keyboard', true);
  const imePolicyLocalState = usePersistedBool('dtsync_ime_policy_local', true);
  const hoverFocusState = usePersistedBool('dtsync_hover_focus', false);
  const swapXbuttonsState = usePersistedBool('dtsync_swap_xbuttons', false);
  const multiMonitorTilingState = usePersistedBool('dtsync_multi_monitor_tiling', false);
  const fpsThrottlingState = usePersistedBool(
    'dtsync_fps_throttling',
    true,
    'krosmosync_fps_throttling',
  );

  const toggleBatteryProtect = useCallback(() => {
    const next = !batteryProtectState.ref.current;
    batteryProtectState.setAndPersist(next);
    postIpcAction('toggle_battery_protect', { enabled: next, ...getTargetPayload() });
  }, [batteryProtectState, getTargetPayload]);

  const toggleBypassCharging = useCallback(() => {
    const next = !bypassChargingState.ref.current;
    bypassChargingState.setAndPersist(next);
    postIpcAction('toggle_bypass_charging', { enabled: next, ...getTargetPayload() });
  }, [bypassChargingState, getTargetPayload]);

  const toggleAutoDnd = useCallback(() => {
    const next = !autoDndState.ref.current;
    autoDndState.setAndPersist(next);
    postIpcAction('toggle_auto_dnd', { enabled: next, ...getTargetPayload() });
  }, [autoDndState, getTargetPayload]);

  const toggleInstantReplay = useCallback(() => {
    const next = !instantReplayState.ref.current;
    instantReplayState.setAndPersist(next);
    postIpcAction('toggle_instant_replay', { enabled: next });
  }, [instantReplayState]);

  const saveInstantReplay = useCallback((askFolder = false) => {
    postIpcAction('save_instant_replay', { ask_folder: askFolder });
  }, []);

  const togglePcRecAudio = useCallback(() => {
    const next = !pcRecAudioState.ref.current;
    pcRecAudioState.setAndPersist(next);
    postIpcAction('set_pc_rec_audio', { enabled: next });
  }, [pcRecAudioState]);

  const toggleBatteryUnrestricted = useCallback(() => {
    const next = !batteryUnrestrictedState.ref.current;
    batteryUnrestrictedState.setAndPersist(next);
    postIpcAction('set_battery_unrestricted', { enabled: next, ...getTargetPayload() });
    showToast(
      next
        ? tRef.current('toast_battery_unrestricted_on', 'Batterie sans limite (Doze) activée')
        : tRef.current('toast_battery_unrestricted_off', 'Optimisation batterie Android rétablie'),
      next ? 'success' : 'info',
    );
  }, [batteryUnrestrictedState, getTargetPayload, showToast, tRef]);

  const toggleAutoRotation = useCallback(() => {
    const next = !autoRotationState.ref.current;
    autoRotationState.setAndPersist(next);
    postIpcAction('toggle_auto_rotation', { enabled: next, ...getTargetPayload() });
  }, [autoRotationState, getTargetPayload]);

  const toggleLayoutPersistence = useCallback(() => {
    const next = !layoutPersistentState.ref.current;
    layoutPersistentState.setAndPersist(next);
    postIpcAction('set_layout_persistence', { enabled: next });
  }, [layoutPersistentState]);

  const toggleAutoMaximize = useCallback(() => {
    const next = !autoMaximizeState.ref.current;
    autoMaximizeState.setAndPersist(next);
    postIpcAction('set_auto_maximize', { enabled: next });
    markPendingNextLaunchChange();
  }, [autoMaximizeState, markPendingNextLaunchChange]);

  const togglePhysicalKeyboard = useCallback(() => {
    const next = !physicalKeyboardState.ref.current;
    physicalKeyboardState.setAndPersist(next);
    postIpcAction('set_physical_keyboard', { enabled: next });
    markPendingNextLaunchChange();
  }, [physicalKeyboardState, markPendingNextLaunchChange]);

  const toggleImePolicyLocal = useCallback(() => {
    const next = !imePolicyLocalState.ref.current;
    imePolicyLocalState.setAndPersist(next);
    postIpcAction('set_ime_policy_local', { enabled: next });
    markPendingNextLaunchChange();
  }, [imePolicyLocalState, markPendingNextLaunchChange]);

  const toggleHoverFocus = useCallback(() => {
    const next = !hoverFocusState.ref.current;
    hoverFocusState.setAndPersist(next);
    postIpcAction('set_hover_focus', { enabled: next });
  }, [hoverFocusState]);

  const toggleSwapXbuttons = useCallback(() => {
    const next = !swapXbuttonsState.ref.current;
    swapXbuttonsState.setAndPersist(next);
    postIpcAction('set_swap_xbuttons', { enabled: next });
  }, [swapXbuttonsState]);

  const toggleMultiMonitorTiling = useCallback(() => {
    const next = !multiMonitorTilingState.ref.current;
    multiMonitorTilingState.setAndPersist(next);
    postIpcAction('set_multi_monitor_tiling', { enabled: next });
  }, [multiMonitorTilingState]);

  const toggleFpsThrottling = useCallback(() => {
    const next = !fpsThrottlingState.ref.current;
    fpsThrottlingState.setAndPersist(next);
    postIpcAction('set_background_throttling', { enabled: next });
  }, [fpsThrottlingState]);

  const activateComfortMode = useCallback(() => {
    const targetPayload = getTargetPayload();
    if (!batteryProtectState.ref.current) {
      batteryProtectState.setAndPersist(true);
      postIpcAction('toggle_battery_protect', { enabled: true, ...targetPayload });
    }
    if (!fpsThrottlingState.ref.current) {
      fpsThrottlingState.setAndPersist(true);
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
  }, [batteryProtectState, fpsThrottlingState, getTargetPayload, showToast, tRef]);

  const publicApi = useMemo(
    () => ({
      ...displayVideo.publicSlice,
      activateComfortMode,
      isBatteryProtected: batteryProtectState.value,
      isBatteryUnrestricted: batteryUnrestrictedState.value,
      isAutoRotation: autoRotationState.value,
      isLayoutPersistent: layoutPersistentState.value,
      isAutoMaximize: autoMaximizeState.value,
      isAutoTileAfterLaunch: autoTileAfterLaunchState.value,
      isPhysicalKeyboard: physicalKeyboardState.value,
      isImePolicyLocal: imePolicyLocalState.value,
      isHoverFocus: hoverFocusState.value,
      isSwapXbuttons: swapXbuttonsState.value,
      isMultiMonitorTiling: multiMonitorTilingState.value,
      isFpsThrottling: fpsThrottlingState.value,
      minimizeToTray: minimizeToTrayState.value,
      toggleMinimizeToTray: minimizeToTrayState.toggle,
      livePreviewDock: livePreviewDockState.value,
      toggleLivePreviewDock: livePreviewDockState.toggle,
      audioPingGlow: audioPingGlowState.value,
      toggleAudioPingGlow: audioPingGlowState.toggle,
      bypassCharging: bypassChargingState.value,
      toggleBypassCharging,
      antiRightClickBack: antiRightClickBackState.value,
      toggleAntiRightClickBack: antiRightClickBackState.toggle,
      autoDnd: autoDndState.value,
      toggleAutoDnd,
      streamerPrivacy: streamerPrivacyState.value,
      toggleStreamerPrivacy: streamerPrivacyState.toggle,
      isolateClipboard: isolateClipboardState.value,
      toggleIsolateClipboard: isolateClipboardState.toggle,
      instantReplay: instantReplayState.value,
      toggleInstantReplay,
      saveInstantReplay,
      pcRecAudio: pcRecAudioState.value,
      togglePcRecAudio,
      win11ColoredBorders: win11ColoredBordersState.value,
      toggleWin11ColoredBorders: win11ColoredBordersState.toggle,
      keepGameOnClose: keepGameOnCloseState.value,
      toggleKeepGameOnClose: keepGameOnCloseState.toggle,
      gamepadUhid: gamepadUhidState.value,
      toggleGamepadUhid: gamepadUhidState.toggle,
      toggleBatteryProtect,
      toggleBatteryUnrestricted,
      toggleAutoRotation,
      toggleLayoutPersistence,
      toggleAutoMaximize,
      toggleAutoTileAfterLaunch: autoTileAfterLaunchState.toggle,
      togglePhysicalKeyboard,
      toggleImePolicyLocal,
      toggleHoverFocus,
      toggleSwapXbuttons,
      toggleMultiMonitorTiling,
      toggleFpsThrottling,
      hasPendingNextLaunchChanges,
      dismissPendingNextLaunchChanges,
      applyAndRelaunch,
    }),
    [
      displayVideo.publicSlice, activateComfortMode, batteryProtectState.value,
      batteryUnrestrictedState.value, autoRotationState.value, layoutPersistentState.value,
      autoMaximizeState.value, autoTileAfterLaunchState.value, autoTileAfterLaunchState.toggle,
      physicalKeyboardState.value, imePolicyLocalState.value, hoverFocusState.value,
      swapXbuttonsState.value, multiMonitorTilingState.value, fpsThrottlingState.value,
      minimizeToTrayState.value, minimizeToTrayState.toggle, livePreviewDockState.value,
      livePreviewDockState.toggle, audioPingGlowState.value, audioPingGlowState.toggle,
      bypassChargingState.value, toggleBypassCharging, antiRightClickBackState.value,
      antiRightClickBackState.toggle, autoDndState.value, toggleAutoDnd,
      streamerPrivacyState.value, streamerPrivacyState.toggle, isolateClipboardState.value,
      isolateClipboardState.toggle, instantReplayState.value, toggleInstantReplay,
      saveInstantReplay, pcRecAudioState.value, togglePcRecAudio, win11ColoredBordersState.value,
      win11ColoredBordersState.toggle, keepGameOnCloseState.value, keepGameOnCloseState.toggle,
      gamepadUhidState.value, gamepadUhidState.toggle, toggleBatteryProtect,
      toggleBatteryUnrestricted, toggleAutoRotation, toggleLayoutPersistence, toggleAutoMaximize,
      togglePhysicalKeyboard, toggleImePolicyLocal, toggleHoverFocus, toggleSwapXbuttons,
      toggleMultiMonitorTiling, toggleFpsThrottling, hasPendingNextLaunchChanges,
      dismissPendingNextLaunchChanges, applyAndRelaunch,
    ],
  );

  return {
    markPendingNextLaunchChange,
    videoCodecRef: displayVideo.videoCodecRef,
    qualityPresetRef: displayVideo.qualityPresetRef,
    displayModeRef: displayVideo.displayModeRef,
    cameraZoomRef: displayVideo.cameraZoomRef,
    setVideoCodec: displayVideo.setVideoCodec,
    setQualityPreset: displayVideo.setQualityPreset,
    setDisplayMode: displayVideo.setDisplayMode,
    setCameraZoomState: displayVideo.setCameraZoomState,
    scheduleApplyConfigAll: displayVideo.scheduleApplyConfigAll,
    hydratorSetters: {
      ...displayVideo.hydratorSetters,
      setMinimizeToTray: minimizeToTrayState.setValue,
      setLivePreviewDock: livePreviewDockState.setValue,
      setAudioPingGlow: audioPingGlowState.setValue,
      setWin11ColoredBorders: win11ColoredBordersState.setValue,
      setKeepGameOnClose: keepGameOnCloseState.setValue,
      setGamepadUhid: gamepadUhidState.setValue,
      setIsLayoutPersistent: layoutPersistentState.setValue,
      setIsAutoMaximize: autoMaximizeState.setValue,
      setIsAutoRotation: autoRotationState.setValue,
      setIsPhysicalKeyboard: physicalKeyboardState.setValue,
      setIsImePolicyLocal: imePolicyLocalState.setValue,
      setIsHoverFocus: hoverFocusState.setValue,
      setIsSwapXbuttons: swapXbuttonsState.setValue,
      setIsMultiMonitorTiling: multiMonitorTilingState.setValue,
      setIsBatteryProtected: batteryProtectState.setValue,
      setIsBatteryUnrestricted: batteryUnrestrictedState.setValue,
      isBatteryUnrestrictedRef: batteryUnrestrictedState.ref,
      setBypassCharging: bypassChargingState.setValue,
      bypassChargingRef: bypassChargingState.ref,
      setAntiRightClickBack: antiRightClickBackState.setValue,
      setAutoDnd: autoDndState.setValue,
      autoDndRef: autoDndState.ref,
      setStreamerPrivacy: streamerPrivacyState.setValue,
      setIsolateClipboard: isolateClipboardState.setValue,
      setInstantReplay: instantReplayState.setValue,
      instantReplayRef: instantReplayState.ref,
      setPcRecAudio: pcRecAudioState.setValue,
      setIsFpsThrottling: fpsThrottlingState.setValue,
      setIsAutoTileAfterLaunch: autoTileAfterLaunchState.setValue,
    },
    bridgeActions: {
      toggleBatteryProtect,
      toggleBatteryUnrestricted,
      toggleLayoutPersistence,
      toggleAutoMaximize,
      togglePhysicalKeyboard,
      toggleImePolicyLocal,
      selectCodec: displayVideo.selectCodec,
      setIsBatteryProtected: batteryProtectState.setValue,
      setIsBatteryUnrestricted: batteryUnrestrictedState.setValue,
      isBatteryUnrestrictedRef: batteryUnrestrictedState.ref,
      setIsLayoutPersistent: layoutPersistentState.setValue,
      setIsAutoMaximize: autoMaximizeState.setValue,
      setIsAutoRotation: autoRotationState.setValue,
      setIsMiniHudModeState: displayVideo.setIsMiniHudModeState,
      setInstantReplay: instantReplayState.setValue,
      instantReplayRef: instantReplayState.ref,
      setPcRecAudio: pcRecAudioState.setValue,
    },
    publicApi,
  };
}
