import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { MutableRefObject } from 'react';
import type {
  AudioFocusMode,
  DeviceInfo,
  DisplayModeId,
  MultiDeviceItem,
  QualityPresetId,
  VideoCodecId,
} from '../types/dtsync';
import { postIpcAction, safeGetStorage, safeSetStorage } from '../utils/storage';
import { isWifiConnection } from '../utils/devices';
import type { MirrorScreenPolicy } from './dtsyncTypes';
import { normalizeQualityPreset, normalizeZoom, type CameraZoomId } from './hotkeyUtils';

export function usePersistedBool(
  key: string,
  defaultValue = false,
  fallbackKey?: string,
  onUserToggle?: () => void,
) {
  const [value, setValue] = useState<boolean>(() => {
    const raw = safeGetStorage(key) ?? (fallbackKey ? safeGetStorage(fallbackKey) : null);
    return defaultValue ? raw !== 'false' : raw === 'true';
  });
  const ref = useRef(value);
  ref.current = value;
  const onUserToggleRef = useRef(onUserToggle);
  onUserToggleRef.current = onUserToggle;

  const setAndPersist = useCallback(
    (next: boolean) => {
      ref.current = next;
      setValue(next);
      safeSetStorage(key, String(next));
    },
    [key],
  );

  const toggle = useCallback(() => {
    setAndPersist(!ref.current);
    onUserToggleRef.current?.();
  }, [setAndPersist]);

  return useMemo(() => ({ value, setValue, toggle, ref, setAndPersist }), [value, toggle, setAndPersist]);
}

interface UseDisplayVideoSettingsParams {
  sendAction: (action: string, payload?: Record<string, unknown>) => void;
  applyAllDevicesRef: MutableRefObject<boolean>;
  multiDevicesRef: MutableRefObject<MultiDeviceItem[]>;
  multiDevices: MultiDeviceItem[];
  deviceSourceFilter: string;
  deviceInfo: DeviceInfo;
  hasActiveSessionRef: MutableRefObject<boolean>;
  markPendingNextLaunchChange: () => void;
}

export function useDisplayVideoSettings({
  sendAction,
  applyAllDevicesRef,
  multiDevicesRef,
  multiDevices,
  deviceSourceFilter,
  deviceInfo,
  hasActiveSessionRef,
  markPendingNextLaunchChange,
}: UseDisplayVideoSettingsParams) {
  const [isZenMirrorMode, setIsZenMirrorModeState] = useState<boolean>(
    () => safeGetStorage('dtsync_zen_mirror') === 'true',
  );
  const [audioFocusMode, setAudioFocusModeState] = useState<AudioFocusMode>(
    () => (safeGetStorage('dtsync_audio_focus_mode') as AudioFocusMode) || 'off',
  );
  const [audioDuckLevel, setAudioDuckLevelState] = useState<string>(
    () => safeGetStorage('dtsync_audio_duck_level') || '0.20',
  );
  const mirrorAudioDupState = usePersistedBool('dtsync_mirror_audio_dup', false, undefined, markPendingNextLaunchChange);
  const lowLatencyIdrState = usePersistedBool('dtsync_low_latency_idr', true, undefined, markPendingNextLaunchChange);
  const autoUsbWifiCodecState = usePersistedBool('dtsync_auto_usb_wifi_codec', false);
  const renderDriverD3d11State = usePersistedBool('dtsync_render_driver_d3d11', true, undefined, markPendingNextLaunchChange);
  const lowLatencyEncoderState = usePersistedBool('dtsync_low_latency_encoder', false, undefined, markPendingNextLaunchChange);
  const flexDisplayState = usePersistedBool('dtsync_flex_display', false, undefined, markPendingNextLaunchChange);

  const [mirrorCrop, setMirrorCropState] = useState<string>(
    () => safeGetStorage('dtsync_mirror_crop') || '',
  );
  const [mirrorOrientation, setMirrorOrientationState] = useState<string>(
    () => safeGetStorage('dtsync_mirror_orientation') || '',
  );
  const [mirrorScreenPolicy, setMirrorScreenPolicyState] = useState<MirrorScreenPolicy>(() => {
    const saved = safeGetStorage('dtsync_mirror_screen_policy');
    return saved === 'after_unlock' || saved === 'immediate' ? saved : 'keep_on';
  });
  const [isMiniHudMode, setIsMiniHudModeState] = useState<boolean>(
    () => safeGetStorage('dtsync_mini_hud_mode') === 'true',
  );

  const [videoCodec, setVideoCodec] = useState<VideoCodecId>(
    () =>
      ((safeGetStorage('dtsync_video_codec') || safeGetStorage('dtsync_codec')) as VideoCodecId) ||
      'h264',
  );
  const [qualityPreset, setQualityPreset] = useState<string>(() =>
    normalizeQualityPreset(safeGetStorage('dtsync_quality_preset') || safeGetStorage('dtsync_preset')),
  );
  const [displayMode, setDisplayMode] = useState<DisplayModeId>(
    () => (safeGetStorage('dtsync_display_mode') as DisplayModeId) || 'tablet1080p',
  );
  const [cameraZoom, setCameraZoomState] = useState<CameraZoomId>(() =>
    normalizeZoom(safeGetStorage('dtsync_camera_zoom')),
  );

  const videoCodecRef = useRef(videoCodec);
  videoCodecRef.current = videoCodec;
  const qualityPresetRef = useRef(qualityPreset);
  qualityPresetRef.current = qualityPreset;
  const displayModeRef = useRef(displayMode);
  displayModeRef.current = displayMode;
  const cameraZoomRef = useRef(cameraZoom);
  cameraZoomRef.current = cameraZoom;
  const audioFocusModeRef = useRef(audioFocusMode);
  audioFocusModeRef.current = audioFocusMode;
  const mirrorOrientationRef = useRef(mirrorOrientation);
  mirrorOrientationRef.current = mirrorOrientation;
  const mirrorScreenPolicyRef = useRef(mirrorScreenPolicy);
  mirrorScreenPolicyRef.current = mirrorScreenPolicy;

  const mirrorCropDebounceRef = useRef<number | null>(null);
  const committedMirrorCropRef = useRef(mirrorCrop);
  if (mirrorCropDebounceRef.current === null) {
    committedMirrorCropRef.current = mirrorCrop;
  }
  const applyConfigAllTimerRef = useRef<number | null>(null);
  const pendingApplyConfigPayloadRef = useRef<Record<string, unknown> | null>(null);
  const lastAutoCodecConnRef = useRef<'usb' | 'wifi' | null>(null);

  useEffect(() => {
    return () => {
      if (mirrorCropDebounceRef.current !== null) {
        window.clearTimeout(mirrorCropDebounceRef.current);
        mirrorCropDebounceRef.current = null;
      }
      if (applyConfigAllTimerRef.current !== null) {
        window.clearTimeout(applyConfigAllTimerRef.current);
        applyConfigAllTimerRef.current = null;
      }
    };
  }, []);

  const setZenMirrorMode = useCallback((enabled: boolean) => {
    setIsZenMirrorModeState(enabled);
    safeSetStorage('dtsync_zen_mirror', String(enabled));
  }, []);

  const setAudioFocusMode = useCallback(
    (mode: AudioFocusMode) => {
      const changed = audioFocusModeRef.current !== mode;
      audioFocusModeRef.current = mode;
      setAudioFocusModeState(mode);
      safeSetStorage('dtsync_audio_focus_mode', mode);
      if (changed) markPendingNextLaunchChange();
    },
    [markPendingNextLaunchChange],
  );

  const setAudioDuckLevel = useCallback((level: string) => {
    setAudioDuckLevelState(level);
    safeSetStorage('dtsync_audio_duck_level', level);
  }, []);

  const setMirrorCrop = useCallback(
    (crop: string) => {
      const clean = crop.trim();
      setMirrorCropState(clean);
      if (mirrorCropDebounceRef.current !== null) window.clearTimeout(mirrorCropDebounceRef.current);
      mirrorCropDebounceRef.current = window.setTimeout(() => {
        mirrorCropDebounceRef.current = null;
        safeSetStorage('dtsync_mirror_crop', clean);
        const changed = clean !== committedMirrorCropRef.current;
        committedMirrorCropRef.current = clean;
        if (changed && hasActiveSessionRef.current) {
          markPendingNextLaunchChange();
        }
      }, 350);
    },
    [hasActiveSessionRef, markPendingNextLaunchChange],
  );

  const setMirrorOrientation = useCallback(
    (orient: string) => {
      const changed = mirrorOrientationRef.current !== orient;
      mirrorOrientationRef.current = orient;
      setMirrorOrientationState(orient);
      safeSetStorage('dtsync_mirror_orientation', orient);
      if (changed) markPendingNextLaunchChange();
    },
    [markPendingNextLaunchChange],
  );

  const setMirrorScreenPolicy = useCallback(
    (policy: MirrorScreenPolicy) => {
      const changed = mirrorScreenPolicyRef.current !== policy;
      mirrorScreenPolicyRef.current = policy;
      setMirrorScreenPolicyState(policy);
      safeSetStorage('dtsync_mirror_screen_policy', policy);
      if (changed) markPendingNextLaunchChange();
    },
    [markPendingNextLaunchChange],
  );

  const setMiniHudMode = useCallback((enabled: boolean) => {
    setIsMiniHudModeState(enabled);
    safeSetStorage('dtsync_mini_hud_mode', String(enabled));
    postIpcAction('set_mini_hud_mode', { enabled });
    if (enabled) postIpcAction('get_active_windows');
  }, []);

  const scheduleApplyConfigAll = useCallback((payload: Record<string, unknown>) => {
    pendingApplyConfigPayloadRef.current = payload;
    if (applyConfigAllTimerRef.current !== null) window.clearTimeout(applyConfigAllTimerRef.current);
    applyConfigAllTimerRef.current = window.setTimeout(() => {
      applyConfigAllTimerRef.current = null;
      const latest = pendingApplyConfigPayloadRef.current;
      pendingApplyConfigPayloadRef.current = null;
      if (latest) postIpcAction('apply_config_all_devices', latest);
    }, 16);
  }, []);

  const setCameraZoom = useCallback(
    (zoom: CameraZoomId) => {
      const changed = cameraZoomRef.current !== zoom;
      cameraZoomRef.current = zoom;
      setCameraZoomState(zoom);
      safeSetStorage('dtsync_camera_zoom', zoom);
      sendAction('set_camera_zoom', { zoom });
      if (applyAllDevicesRef.current && multiDevicesRef.current.length > 1) {
        scheduleApplyConfigAll({
          codec: videoCodecRef.current,
          preset: qualityPresetRef.current,
          mode: displayModeRef.current,
          zoom,
        });
      }
      if (changed) markPendingNextLaunchChange();
    },
    [applyAllDevicesRef, markPendingNextLaunchChange, multiDevicesRef, scheduleApplyConfigAll, sendAction],
  );

  const selectCodec = useCallback(
    (codec: VideoCodecId) => {
      const changed = videoCodecRef.current !== codec;
      videoCodecRef.current = codec;
      setVideoCodec(codec);
      safeSetStorage('dtsync_video_codec', codec);
      sendAction('set_video_codec', { codec });
      if (applyAllDevicesRef.current && multiDevicesRef.current.length > 1) {
        scheduleApplyConfigAll({
          codec,
          preset: qualityPresetRef.current,
          mode: displayModeRef.current,
          zoom: cameraZoomRef.current,
        });
      }
      if (changed) markPendingNextLaunchChange();
    },
    [applyAllDevicesRef, markPendingNextLaunchChange, multiDevicesRef, scheduleApplyConfigAll, sendAction],
  );

  const selectPreset = useCallback(
    (preset: QualityPresetId) => {
      const changed = qualityPresetRef.current !== preset;
      qualityPresetRef.current = preset;
      setQualityPreset(preset);
      safeSetStorage('dtsync_quality_preset', preset);
      sendAction('set_preset', { preset });
      if (applyAllDevicesRef.current && multiDevicesRef.current.length > 1) {
        scheduleApplyConfigAll({
          codec: videoCodecRef.current,
          preset,
          mode: displayModeRef.current,
          zoom: cameraZoomRef.current,
        });
      }
      if (changed) markPendingNextLaunchChange();
    },
    [applyAllDevicesRef, markPendingNextLaunchChange, multiDevicesRef, scheduleApplyConfigAll, sendAction],
  );

  const selectDisplayMode = useCallback(
    (mode: DisplayModeId) => {
      const changed = displayModeRef.current !== mode;
      displayModeRef.current = mode;
      setDisplayMode(mode);
      safeSetStorage('dtsync_display_mode', mode);
      sendAction('set_display_mode', { mode });
      if (applyAllDevicesRef.current && multiDevicesRef.current.length > 1) {
        scheduleApplyConfigAll({
          codec: videoCodecRef.current,
          preset: qualityPresetRef.current,
          mode,
          zoom: cameraZoomRef.current,
        });
      }
      if (changed) markPendingNextLaunchChange();
    },
    [applyAllDevicesRef, markPendingNextLaunchChange, multiDevicesRef, scheduleApplyConfigAll, sendAction],
  );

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
    const activeSerial = activeDev
      ? activeDev.serial
      : deviceInfo.is_connected
        ? deviceInfo.serial
        : '';
    const connKind: 'usb' | 'wifi' | null =
      activeDev || deviceInfo.is_connected
        ? isWifiConnection(connRaw, activeSerial)
          ? 'wifi'
          : connRaw.trim() || activeSerial
            ? 'usb'
            : null
        : null;
    if (!autoUsbWifiCodecState.value || !connKind) {
      lastAutoCodecConnRef.current = null;
      return;
    }
    if (lastAutoCodecConnRef.current !== connKind) {
      lastAutoCodecConnRef.current = connKind;
      if (connKind === 'usb') {
        if (videoCodecRef.current !== 'h264') selectCodec('h264');
      } else {
        if (videoCodecRef.current === 'h264') selectCodec('h265');
        if (!lowLatencyIdrState.ref.current) {
          lowLatencyIdrState.setAndPersist(true);
          markPendingNextLaunchChange();
        }
      }
    }
  }, [
    autoUsbWifiCodecState.value,
    deviceSourceFilter,
    multiDevices,
    deviceInfo,
    selectCodec,
    lowLatencyIdrState,
    markPendingNextLaunchChange,
  ]);

  const publicSlice = useMemo(
    () => ({
      videoCodec, qualityPreset, displayMode, cameraZoom, setCameraZoom, isZenMirrorMode,
      setZenMirrorMode, audioFocusMode, setAudioFocusMode, audioDuckLevel, setAudioDuckLevel,
      mirrorAudioDup: mirrorAudioDupState.value, toggleMirrorAudioDup: mirrorAudioDupState.toggle,
      lowLatencyIdr: lowLatencyIdrState.value, toggleLowLatencyIdr: lowLatencyIdrState.toggle,
      autoUsbWifiCodec: autoUsbWifiCodecState.value, toggleAutoUsbWifiCodec: autoUsbWifiCodecState.toggle,
      renderDriverD3d11: renderDriverD3d11State.value, toggleRenderDriverD3d11: renderDriverD3d11State.toggle,
      lowLatencyEncoder: lowLatencyEncoderState.value, toggleLowLatencyEncoder: lowLatencyEncoderState.toggle,
      flexDisplay: flexDisplayState.value, toggleFlexDisplay: flexDisplayState.toggle,
      mirrorCrop, setMirrorCrop, mirrorOrientation, setMirrorOrientation,
      mirrorScreenPolicy, setMirrorScreenPolicy, isMiniHudMode, setMiniHudMode,
      selectCodec, selectPreset, selectDisplayMode,
    }),
    [
      videoCodec, qualityPreset, displayMode, cameraZoom, setCameraZoom, isZenMirrorMode,
      setZenMirrorMode, audioFocusMode, setAudioFocusMode, audioDuckLevel, setAudioDuckLevel,
      mirrorAudioDupState.value, mirrorAudioDupState.toggle, lowLatencyIdrState.value,
      lowLatencyIdrState.toggle, autoUsbWifiCodecState.value, autoUsbWifiCodecState.toggle,
      renderDriverD3d11State.value, renderDriverD3d11State.toggle, lowLatencyEncoderState.value,
      lowLatencyEncoderState.toggle, flexDisplayState.value, flexDisplayState.toggle,
      mirrorCrop, setMirrorCrop, mirrorOrientation, setMirrorOrientation, mirrorScreenPolicy,
      setMirrorScreenPolicy, isMiniHudMode, setMiniHudMode, selectCodec, selectPreset,
      selectDisplayMode,
    ],
  );

  return {
    videoCodecRef,
    qualityPresetRef,
    displayModeRef,
    cameraZoomRef,
    setVideoCodec,
    setQualityPreset,
    setDisplayMode,
    setCameraZoomState,
    scheduleApplyConfigAll,
    selectCodec,
    setIsMiniHudModeState,
    hydratorSetters: {
      setVideoCodec,
      setQualityPreset,
      setDisplayMode,
      setIsZenMirrorModeState,
      setIsMiniHudModeState,
      setAudioFocusModeState,
      setAudioDuckLevelState,
      setMirrorAudioDup: mirrorAudioDupState.setValue,
      setLowLatencyIdr: lowLatencyIdrState.setValue,
      setAutoUsbWifiCodec: autoUsbWifiCodecState.setValue,
      setRenderDriverD3d11: renderDriverD3d11State.setValue,
      setLowLatencyEncoder: lowLatencyEncoderState.setValue,
      setFlexDisplay: flexDisplayState.setValue,
      setMirrorCropState,
      setMirrorOrientationState,
      setMirrorScreenPolicyState,
      setCameraZoomState,
    },
    publicSlice,
  };
}
