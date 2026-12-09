import React from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsync } from '../../hooks/useDtsyncIpc';
import { SystemScreenPowerSection } from './SystemScreenPowerSection';
import { SystemInputAudioSection } from './SystemInputAudioSection';
import { SystemDiagHotkeysSection } from './SystemDiagHotkeysSection';

interface SystemTabProps {
  openHelpId: string | null;
  onToggleHelp: (id: string) => void;
  maintMirrorTarget: string;
  isMaintMirrorActive: boolean;
}

export const SystemTab: React.FC<SystemTabProps> = ({
  openHelpId,
  onToggleHelp,
  maintMirrorTarget,
  isMaintMirrorActive,
}) => {
  const { t } = useI18n();
  const {
    mouseInfo,
    isAutoRotation,
    toggleAutoRotation,
    rotateScreen,
    activateComfortMode,
    isScreenOff,
    toggleTabletScreen,
    mirrorScreenPolicy,
    setMirrorScreenPolicy,
    isBatteryProtected,
    toggleBatteryProtect,
    bypassCharging,
    toggleBypassCharging,
    flushTabletRam,
    isFlushingRam,
    lastRamFlushSummary,
    autoDnd,
    toggleAutoDnd,
    antiRightClickBack,
    toggleAntiRightClickBack,
    gamepadUhid,
    toggleGamepadUhid,
    isBatteryUnrestricted,
    toggleBatteryUnrestricted,
    isPhysicalKeyboard,
    togglePhysicalKeyboard,
    isImePolicyLocal,
    toggleImePolicyLocal,
    isHoverFocus,
    toggleHoverFocus,
    isSwapXbuttons,
    toggleSwapXbuttons,
    isFpsThrottling,
    toggleFpsThrottling,
    minimizeToTray,
    toggleMinimizeToTray,
    keepGameOnClose,
    toggleKeepGameOnClose,
    isMuted,
    toggleMute,
    audioFocusMode,
    setAudioFocusMode,
    audioDuckLevel,
    setAudioDuckLevel,
    mirrorAudioDup,
    toggleMirrorAudioDup,
    pcRecAudio,
    togglePcRecAudio,
    captureStatus,
    toggleDeviceMirror,
    toggleMirror,
    triggerPowerButton,
    runHardwareDiagnostic,
    openModal,
    triggerPurgeCache,
    triggerResetAdb,
    exportConfig,
    importConfig,
    checkForUpdate,
    cycleHotkey,
    slotHotkeys,
    rebindingCycle,
    rebindingSlot,
    startRebindCycle,
    startRebindSlot,
  } = useDtsync();

  const isPcAudioActive = Boolean(captureStatus.pc_rec_audio_enabled ?? pcRecAudio);

  return (
    <div
      id="right-tab-maintenance"
      role="tabpanel"
      aria-labelledby="tab-btn-maintenance"
      className="flex flex-col gap-2.5"
    >
      <SystemScreenPowerSection
        openHelpId={openHelpId}
        onToggleHelp={onToggleHelp}
        maintMirrorTarget={maintMirrorTarget}
        isMaintMirrorActive={isMaintMirrorActive}
        isAutoRotation={isAutoRotation}
        toggleAutoRotation={toggleAutoRotation}
        rotateScreen={rotateScreen}
        activateComfortMode={activateComfortMode}
        isScreenOff={isScreenOff}
        toggleTabletScreen={toggleTabletScreen}
        mirrorScreenPolicy={mirrorScreenPolicy}
        setMirrorScreenPolicy={setMirrorScreenPolicy}
        autoDnd={autoDnd}
        toggleAutoDnd={toggleAutoDnd}
        toggleDeviceMirror={toggleDeviceMirror}
        toggleMirror={toggleMirror}
        triggerPowerButton={triggerPowerButton}
        isBatteryProtected={isBatteryProtected}
        toggleBatteryProtect={toggleBatteryProtect}
        bypassCharging={bypassCharging}
        toggleBypassCharging={toggleBypassCharging}
        isBatteryUnrestricted={isBatteryUnrestricted}
        toggleBatteryUnrestricted={toggleBatteryUnrestricted}
        flushTabletRam={flushTabletRam}
        isFlushingRam={isFlushingRam}
        lastRamFlushSummary={lastRamFlushSummary}
      />

      <SystemInputAudioSection
        openHelpId={openHelpId}
        onToggleHelp={onToggleHelp}
        mouseInfo={mouseInfo}
        isPhysicalKeyboard={isPhysicalKeyboard}
        togglePhysicalKeyboard={togglePhysicalKeyboard}
        isImePolicyLocal={isImePolicyLocal}
        toggleImePolicyLocal={toggleImePolicyLocal}
        antiRightClickBack={antiRightClickBack}
        toggleAntiRightClickBack={toggleAntiRightClickBack}
        isHoverFocus={isHoverFocus}
        toggleHoverFocus={toggleHoverFocus}
        isSwapXbuttons={isSwapXbuttons}
        toggleSwapXbuttons={toggleSwapXbuttons}
        gamepadUhid={gamepadUhid}
        toggleGamepadUhid={toggleGamepadUhid}
        isFpsThrottling={isFpsThrottling}
        toggleFpsThrottling={toggleFpsThrottling}
        minimizeToTray={minimizeToTray}
        toggleMinimizeToTray={toggleMinimizeToTray}
        keepGameOnClose={keepGameOnClose}
        toggleKeepGameOnClose={toggleKeepGameOnClose}
        isMuted={isMuted}
        toggleMute={toggleMute}
        audioFocusMode={audioFocusMode}
        setAudioFocusMode={setAudioFocusMode}
        audioDuckLevel={audioDuckLevel}
        setAudioDuckLevel={setAudioDuckLevel}
        mirrorAudioDup={mirrorAudioDup}
        toggleMirrorAudioDup={toggleMirrorAudioDup}
        pcRecAudio={pcRecAudio}
        togglePcRecAudio={togglePcRecAudio}
      >
        <div
          id="pc-recording-video-only-notice"
          className={`px-2.5 py-1.5 rounded-lg border text-[11px] leading-snug ${
            isPcAudioActive
              ? 'bg-[var(--status-ok-bg)] border-[var(--status-ok-border)] text-[var(--status-ok)]'
              : 'bg-[var(--bg-inset)] border-[var(--border-subtle)] text-[var(--text-muted)]'
          }`}
        >
          {isPcAudioActive
            ? t(
                'pc_rec_audio_active_notice',
                'Enregistrement PC et Replay 30 s : vidéo H.264 + audio du jeu AAC (.mp4).',
              )
            : t(
                'pc_rec_video_only_notice',
                'Enregistrement PC et Replay 30 s : piste vidéo H.264 seule (.mp4), sans audio système PC.',
              )}
        </div>
      </SystemInputAudioSection>

      <SystemDiagHotkeysSection
        runHardwareDiagnostic={runHardwareDiagnostic}
        openModal={openModal}
        triggerPurgeCache={triggerPurgeCache}
        triggerResetAdb={triggerResetAdb}
        exportConfig={exportConfig}
        importConfig={importConfig}
        checkForUpdate={checkForUpdate}
        cycleHotkey={cycleHotkey}
        slotHotkeys={slotHotkeys}
        rebindingCycle={rebindingCycle}
        rebindingSlot={rebindingSlot}
        startRebindCycle={startRebindCycle}
        startRebindSlot={startRebindSlot}
      />
    </div>
  );
};
