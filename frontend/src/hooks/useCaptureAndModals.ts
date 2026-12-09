import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { Dispatch, MutableRefObject, SetStateAction } from 'react';
import type {
  AlmanaxDay,
  CaptureStatusPayload,
  CloneProgressState,
  DiagnosticReport,
  TeamPreset,
  ToastMessage,
  UpdateAvailableInfo,
  UpdateCheckResult,
  UpdateProgressState,
} from '../types/dtsync';
import { postIpcAction } from '../utils/storage';
import { DEFAULT_CAPTURE_STATUS } from './dtsyncDefaults';
import type {
  ActiveModalId,
  DeleteCloneTarget,
  RemoveDeviceTarget,
} from './dtsyncTypes';

interface UseCaptureAndModalsParams {
  showToast: (msg: string, type?: ToastMessage['type'], durationMs?: number) => void;
  getTargetPayload: () => Record<string, unknown>;
  targetDeviceSerialRef: MutableRefObject<string>;
  setTargetDeviceSerial: Dispatch<SetStateAction<string>>;
  setDeviceSourceFilterState: Dispatch<SetStateAction<string>>;
  setIsTestingUsb: Dispatch<SetStateAction<boolean>>;
}

export function useCaptureAndModals({
  showToast,
  getTargetPayload,
  targetDeviceSerialRef,
  setTargetDeviceSerial,
  setDeviceSourceFilterState,
  setIsTestingUsb,
}: UseCaptureAndModalsParams) {
  const [activeModal, setActiveModal] = useState<ActiveModalId>(null);
  const [selectedAlmanaxDay, setSelectedAlmanaxDay] = useState<AlmanaxDay | null>(null);
  const [editingTeam, setEditingTeam] = useState<TeamPreset | null>(null);
  const [deletingTeam, setDeletingTeam] = useState<TeamPreset | null>(null);
  const [deletingClone, setDeletingClone] = useState<DeleteCloneTarget | null>(null);
  const [removingDevice, setRemovingDevice] = useState<RemoveDeviceTarget | null>(null);
  const [cloneProgress, setCloneProgress] = useState<CloneProgressState | null>(null);
  const [cloneTipSlot, setCloneTipSlot] = useState<number | null>(null);
  const [captureStatus, setCaptureStatus] = useState<CaptureStatusPayload>(DEFAULT_CAPTURE_STATUS);
  const [isStartingRecording, setIsStartingRecording] = useState(false);
  const [diagnosticReport, setDiagnosticReport] = useState<DiagnosticReport | null>(null);
  const [isRunningDiagnostic, setIsRunningDiagnostic] = useState(false);
  const [updateAvailable, setUpdateAvailable] = useState<UpdateAvailableInfo | null>(null);
  const [updateCheckResult, setUpdateCheckResult] = useState<UpdateCheckResult | null>(null);
  const [updateProgress, setUpdateProgress] = useState<UpdateProgressState | null>(null);
  const [isCheckingUpdate, setIsCheckingUpdate] = useState(false);

  const recordingStartTimerRef = useRef<number | null>(null);
  const cloneClearTimerRef = useRef<number | null>(null);
  const wasRecordingRef = useRef(false);
  const activeModalRef = useRef(activeModal);
  activeModalRef.current = activeModal;
  const cloneTipSlotRef = useRef(cloneTipSlot);
  cloneTipSlotRef.current = cloneTipSlot;

  useEffect(() => {
    return () => {
      if (recordingStartTimerRef.current !== null) {
        window.clearTimeout(recordingStartTimerRef.current);
        recordingStartTimerRef.current = null;
      }
      if (cloneClearTimerRef.current !== null) {
        window.clearTimeout(cloneClearTimerRef.current);
        cloneClearTimerRef.current = null;
      }
    };
  }, []);

  const dismissCloneTip = useCallback(() => setCloneTipSlot(null), []);

  const openModal = useCallback(
    (id: ActiveModalId) => {
      setActiveModal(id);
      if (id === 'usb-guide') {
        setIsTestingUsb(true);
        postIpcAction('check_usb_debugging');
      }
    },
    [setIsTestingUsb],
  );

  const closeModal = useCallback(() => {
    setActiveModal((prev) => {
      if (prev === 'wifi') postIpcAction('cancel_qr_pairing');
      return null;
    });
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
    if (targetDeviceSerialRef.current === serial) {
      setTargetDeviceSerial('');
    }
    setDeviceSourceFilterState((prev) => (prev === serial ? 'all' : prev));
    setRemovingDevice(null);
    setActiveModal(null);
    showToast(`Appareil « ${name} » supprimé de DTSync`, 'info');
  }, [
    removingDevice,
    setDeviceSourceFilterState,
    setTargetDeviceSerial,
    showToast,
    targetDeviceSerialRef,
  ]);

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

  const takeTeamScreenshots = useCallback(() => postIpcAction('take_team_screenshots'), []);

  const takeScreenshotClipboard = useCallback(
    (explicitSerial?: string) => {
      const payload = explicitSerial
        ? { device_serial: explicitSerial, serial: explicitSerial }
        : getTargetPayload();
      postIpcAction('screenshot_clipboard', payload);
    },
    [getTargetPayload],
  );

  const toggleRecording = useCallback(
    (askFolder = false, explicitSerial?: string) => {
      const payload = explicitSerial
        ? { device_serial: explicitSerial, serial: explicitSerial }
        : getTargetPayload();
      if (!wasRecordingRef.current) {
        setIsStartingRecording(true);
        if (recordingStartTimerRef.current !== null) {
          window.clearTimeout(recordingStartTimerRef.current);
        }
        recordingStartTimerRef.current = window.setTimeout(() => {
          recordingStartTimerRef.current = null;
          setIsStartingRecording(false);
        }, 5000);
      }
      postIpcAction('toggle_recording', { ask_folder: askFolder, ...payload });
    },
    [getTargetPayload],
  );

  const chooseCaptureDir = useCallback(() => postIpcAction('choose_capture_dir'), []);
  const openCaptureDir = useCallback(() => postIpcAction('open_capture_dir'), []);

  const runHardwareDiagnostic = useCallback(() => {
    setIsRunningDiagnostic(true);
    setActiveModal('diagnostic');
    postIpcAction('run_hardware_diagnostic');
  }, []);

  const exportConfig = useCallback(() => postIpcAction('export_config'), []);
  const importConfig = useCallback(() => postIpcAction('import_config'), []);

  const checkForUpdate = useCallback(() => {
    setIsCheckingUpdate(true);
    setUpdateCheckResult(null);
    setActiveModal('update');
    postIpcAction('check_for_update');
  }, []);

  const downloadAppUpdate = useCallback(() => {
    if (!updateAvailable?.download_url || !updateAvailable?.sha256_url) return;
    setUpdateProgress({ state: 'downloading', percent: 0, version: updateAvailable.version });
    postIpcAction('download_app_update', {
      version: updateAvailable.version,
      download_url: updateAvailable.download_url,
      sha256_url: updateAvailable.sha256_url,
    });
  }, [updateAvailable]);

  const installAppUpdate = useCallback(
    (confirmCloseSessions = false) => {
      const version = updateProgress?.version || updateAvailable?.version || '';
      if (!version) return;
      postIpcAction('install_app_update', {
        version,
        confirm_close_sessions: confirmCloseSessions,
      });
    },
    [updateAvailable, updateProgress],
  );

  const publicApi = useMemo(
    () => ({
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
      confirmDeleteClone,
      removingDevice,
      openRemoveDeviceModal,
      confirmRemoveDevice,
      cloneProgress,
      cloneTipSlot,
      dismissCloneTip,
      createClone,
      installDofus,
      updateAvailable,
      updateCheckResult,
      updateProgress,
      isCheckingUpdate,
      checkForUpdate,
      downloadAppUpdate,
      installAppUpdate,
      captureStatus,
      isStartingRecording,
      takeScreenshot,
      takeTeamScreenshots,
      takeScreenshotClipboard,
      toggleRecording,
      chooseCaptureDir,
      openCaptureDir,
      diagnosticReport,
      isRunningDiagnostic,
      runHardwareDiagnostic,
      exportConfig,
      importConfig,
    }),
    [
      selectedAlmanaxDay, openAlmanaxDetailModal, activeModal, openModal, closeModal,
      editingTeam, openTeamModal, deletingTeam, openDeleteTeamModal, deletingClone,
      openDeleteCloneModal, confirmDeleteClone, removingDevice, openRemoveDeviceModal,
      confirmRemoveDevice, cloneProgress, cloneTipSlot, dismissCloneTip, createClone,
      installDofus, updateAvailable, updateCheckResult, updateProgress, isCheckingUpdate,
      checkForUpdate, downloadAppUpdate, installAppUpdate, captureStatus, isStartingRecording,
      takeScreenshot, takeTeamScreenshots, takeScreenshotClipboard, toggleRecording,
      chooseCaptureDir, openCaptureDir, diagnosticReport, isRunningDiagnostic,
      runHardwareDiagnostic, exportConfig, importConfig,
    ],
  );

  return {
    activeModal,
    activeModalRef,
    setActiveModal,
    closeModal,
    setSelectedAlmanaxDay,
    openAlmanaxDetailModal,
    setEditingTeam,
    setDeletingTeam,
    setCloneProgress,
    cloneTipSlotRef,
    setCloneTipSlot,
    cloneClearTimerRef,
    setCaptureStatus,
    setIsStartingRecording,
    recordingStartTimerRef,
    wasRecordingRef,
    setDiagnosticReport,
    setIsRunningDiagnostic,
    setUpdateAvailable,
    setUpdateCheckResult,
    setUpdateProgress,
    setIsCheckingUpdate,
    publicApi,
  };
}
