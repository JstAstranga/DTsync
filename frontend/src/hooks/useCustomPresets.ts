import { useCallback, useMemo, useState } from 'react';
import type { Dispatch, MutableRefObject, SetStateAction } from 'react';
import type {
  CustomPresetData,
  DisplayModeId,
  QualityPresetId,
  ToastMessage,
  VideoCodecId,
} from '../types/dtsync';
import { postIpcAction, safeSetStorage } from '../utils/storage';
import type { ActiveModalId } from './dtsyncTypes';
import { normalizeZoom, type CameraZoomId } from './hotkeyUtils';

interface UseCustomPresetsParams {
  showToast: (msg: string, type?: ToastMessage['type'], durationMs?: number) => void;
  sendAction: (action: string, payload?: Record<string, unknown>) => void;
  applyAllDevicesRef: MutableRefObject<boolean>;
  multiDevicesCount: number;
  videoCodecRef: MutableRefObject<VideoCodecId>;
  qualityPresetRef: MutableRefObject<string>;
  displayModeRef: MutableRefObject<DisplayModeId>;
  cameraZoomRef: MutableRefObject<CameraZoomId>;
  setQualityPreset: Dispatch<SetStateAction<string>>;
  setVideoCodec: Dispatch<SetStateAction<VideoCodecId>>;
  setDisplayMode: Dispatch<SetStateAction<DisplayModeId>>;
  setCameraZoomState: Dispatch<SetStateAction<CameraZoomId>>;
  scheduleApplyConfigAll: (payload: Record<string, unknown>) => void;
  setActiveModal: Dispatch<SetStateAction<ActiveModalId>>;
  markPendingNextLaunchChange: () => void;
}

export function useCustomPresets({
  showToast,
  sendAction,
  applyAllDevicesRef,
  multiDevicesCount,
  videoCodecRef,
  qualityPresetRef,
  displayModeRef,
  cameraZoomRef,
  setQualityPreset,
  setVideoCodec,
  setDisplayMode,
  setCameraZoomState,
  scheduleApplyConfigAll,
  setActiveModal,
  markPendingNextLaunchChange,
}: UseCustomPresetsParams) {
  const [customPresets, setCustomPresets] = useState<Record<string, CustomPresetData>>({});

  const applyCustomPreset = useCallback(
    (name: string) => {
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
        const presetChanged = qualityPresetRef.current !== builtIn.preset;
        const codecChanged = Boolean(builtIn.codec && videoCodecRef.current !== builtIn.codec);
        qualityPresetRef.current = builtIn.preset;
        setQualityPreset(builtIn.preset);
        safeSetStorage('dtsync_quality_preset', builtIn.preset);
        sendAction('set_preset', { preset: builtIn.preset });
        if (builtIn.codec) {
          videoCodecRef.current = builtIn.codec;
          setVideoCodec(builtIn.codec);
          safeSetStorage('dtsync_video_codec', builtIn.codec);
          sendAction('set_video_codec', { codec: builtIn.codec });
        }
        if (applyAllDevicesRef.current && multiDevicesCount > 1) {
          scheduleApplyConfigAll({
            codec: builtIn.codec || videoCodecRef.current,
            preset: builtIn.preset,
            mode: displayModeRef.current,
            zoom: cameraZoomRef.current,
          });
        }
        if (presetChanged || codecChanged) markPendingNextLaunchChange();
        showToast(`Profil « ${builtIn.label} » appliqué`, 'success');
        return;
      }

      const data = customPresets[name];
      if (!data) return;
      const nextPreset = (data.preset || name) as QualityPresetId;
      const nextCodec: VideoCodecId =
        data.codec === 'h264' || data.codec === 'h265' || data.codec === 'av1'
          ? data.codec
          : videoCodecRef.current;
      const nextMode = (data.mode || displayModeRef.current) as DisplayModeId;
      const nextZoom = data.zoom ? normalizeZoom(data.zoom) : cameraZoomRef.current;
      const launchChanged =
        qualityPresetRef.current !== nextPreset ||
        videoCodecRef.current !== nextCodec ||
        (Boolean(data.mode) && displayModeRef.current !== nextMode) ||
        (Boolean(data.zoom) && cameraZoomRef.current !== nextZoom);
      qualityPresetRef.current = nextPreset;
      videoCodecRef.current = nextCodec;
      setQualityPreset(nextPreset);
      setVideoCodec(nextCodec);
      safeSetStorage('dtsync_quality_preset', nextPreset);
      safeSetStorage('dtsync_video_codec', nextCodec);
      if (data.mode) {
        displayModeRef.current = nextMode;
        setDisplayMode(nextMode);
      }
      safeSetStorage('dtsync_display_mode', nextMode);
      if (data.zoom) {
        cameraZoomRef.current = nextZoom;
        setCameraZoomState(nextZoom);
      }
      safeSetStorage('dtsync_camera_zoom', nextZoom);
      sendAction('set_preset', { preset: nextPreset });
      sendAction('set_video_codec', { codec: nextCodec });
      sendAction('set_display_mode', { mode: nextMode });
      if (data.zoom) sendAction('set_camera_zoom', { zoom: nextZoom });
      if (applyAllDevicesRef.current && multiDevicesCount > 1) {
        scheduleApplyConfigAll({
          codec: nextCodec,
          preset: nextPreset,
          mode: nextMode,
          zoom: nextZoom,
        });
      }
      if (launchChanged) markPendingNextLaunchChange();
      showToast(`Profil "${name}" appliqué`, 'success');
    },
    [
      applyAllDevicesRef,
      cameraZoomRef,
      customPresets,
      displayModeRef,
      markPendingNextLaunchChange,
      multiDevicesCount,
      scheduleApplyConfigAll,
      sendAction,
      setCameraZoomState,
      setDisplayMode,
      setQualityPreset,
      setVideoCodec,
      showToast,
      videoCodecRef,
    ],
  );

  const saveCustomPreset = useCallback(
    (name: string) => {
      const clean = name.trim();
      if (!clean) return;
      const presetData: CustomPresetData = {
        preset: String(qualityPresetRef.current),
        codec: videoCodecRef.current,
        mode: displayModeRef.current,
        zoom: cameraZoomRef.current,
      };
      postIpcAction('save_custom_preset', { preset_name: clean, preset_data: presetData });
      setActiveModal(null);
      showToast(`Profil "${clean}" enregistré`, 'success');
    },
    [cameraZoomRef, displayModeRef, qualityPresetRef, setActiveModal, showToast, videoCodecRef],
  );

  const deleteCustomPreset = useCallback(
    (name: string) => {
      if (!name) return;
      postIpcAction('delete_custom_preset', { preset_name: name });
      showToast(`Profil "${name}" supprimé`, 'info');
    },
    [showToast],
  );

  const publicApi = useMemo(
    () => ({
      customPresets,
      applyCustomPreset,
      saveCustomPreset,
      deleteCustomPreset,
    }),
    [customPresets, applyCustomPreset, saveCustomPreset, deleteCustomPreset],
  );

  return { setCustomPresets, publicApi };
}
