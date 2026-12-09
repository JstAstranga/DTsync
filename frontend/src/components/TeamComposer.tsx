import React, { useMemo } from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync } from '../hooks/useDtsyncIpc';
import { ZenMirrorCockpit } from './ZenMirrorCockpit';
import type { TeamMember, TeamPreset } from '../types/dtsync';
import {
  buildEffectiveDevices,
  buildGlobalReadySlotMap,
  isAccountSlotRunning,
} from '../utils/devices';
import { TeamHeaderAndPills } from './team/TeamHeaderAndPills';
import { TeamMembersGrid } from './team/TeamMembersGrid';
import { TeamActionFooter } from './team/TeamActionFooter';

export const TeamComposer: React.FC = () => {
  const { t } = useI18n();
  const {
    deviceInfo,
    multiDevices,
    accountsDetected,
    runningAccounts,
    accountAliases,
    teams,
    activeTeamId,
    setActiveTeam,
    saveTeam,
    openTeamModal,
    openDeleteTeamModal,
    openModal,
    deviceSourceFilter,
    setDeviceSourceFilter,
    isMirrorActive,
    deviceMirrorStates,
    toggleMirror,
    toggleDeviceMirror,
    launchAll,
    launchActiveTeam,
    stopActiveTeam,
    restartActiveTeam,
    launchAccount,
    focusAccount,
    slotHotkeys,
    captureStatus,
    pcRecAudio,
    takeScreenshot,
    takeTeamScreenshots,
    takeScreenshotClipboard,
    togglePip,
    toggleRecording,
    isStartingRecording,
    instantReplay,
    toggleInstantReplay,
    saveInstantReplay,
    chooseCaptureDir,
    openCaptureDir,
    tileWindows,
    openWifiConnectModal,
    savedDevices,
    connectSavedDevice,
    accountOrder,
    accountClasses,
    teamNotes,
    setTeamNote,
    isZenMirrorMode,
    setZenMirrorMode,
  } = useDtsync();

  const effectiveDevices = useMemo(
    () => buildEffectiveDevices(multiDevices, deviceInfo, accountsDetected, isMirrorActive),
    [multiDevices, deviceInfo, accountsDetected, isMirrorActive],
  );

  const isFleetAll = activeTeamId === 'all' || !activeTeamId;

  const activeTeam: TeamPreset = useMemo(() => {
    if (!isFleetAll) {
      const found = teams.find((item) => item.id === activeTeamId);
      if (found) return found;
    }
    const allMembers: TeamMember[] = effectiveDevices.flatMap((d) =>
      (d.accounts || [])
        .filter((a) => a.state === 'Ready' || a.action_type === 'launch')
        .map((a) => ({
          device_serial: d.serial,
          user_id: a.user_id ?? (a.slot - 1) * 10,
          slot: a.slot,
          account_name: `Compte ${a.slot}`,
        })),
    );
    return {
      id: 'all',
      name: t('fleet_all_name', 'Flotte Complète'),
      icon: '',
      members: allMembers,
    };
  }, [isFleetAll, teams, activeTeamId, effectiveDevices, t]);

  const filteredDevices = useMemo(() => {
    if (deviceSourceFilter === 'all') return effectiveDevices;
    return effectiveDevices.filter((d) => d.serial === deviceSourceFilter);
  }, [effectiveDevices, deviceSourceFilter]);

  const totalReadyCount = useMemo(
    () =>
      effectiveDevices
        .flatMap((d) => d.accounts || [])
        .filter((a) => a.state === 'Ready' || a.action_type === 'launch').length,
    [effectiveDevices],
  );

  const selectedCount = activeTeam.members.length;
  const totalRunningCount = useMemo(() => {
    const runningKeys = new Set<string>();
    const isSingleDev = multiDevices.length <= 1;
    for (const dev of effectiveDevices) {
      for (const acc of dev.accounts || []) {
        const uid = acc.user_id ?? (acc.slot - 1) * 10;
        const scopedKey = `${dev.serial}:${uid}`;
        if (isAccountSlotRunning(acc, dev.serial, runningAccounts, isSingleDev)) {
          runningKeys.add(scopedKey);
        }
      }
    }
    return runningKeys.size;
  }, [effectiveDevices, runningAccounts, multiDevices.length]);

  const focusedSerial = deviceSourceFilter !== 'all' ? deviceSourceFilter : '';
  const focusedMirrorActive = focusedSerial
    ? Boolean(deviceMirrorStates[focusedSerial])
    : isMirrorActive;
  const anyMirrorActive =
    isMirrorActive ||
    effectiveDevices.some((dev) => deviceMirrorStates[dev.serial] ?? dev.is_mirror_active);
  const focusedDevice =
    (focusedSerial ? effectiveDevices.find((d) => d.serial === focusedSerial) : undefined) ??
    effectiveDevices[0] ??
    null;
  const primaryDisplayName = focusedDevice
    ? focusedDevice.custom_name || focusedDevice.model || focusedDevice.serial
    : t('no_device_short', 'Aucun appareil');

  const globalReadySlotMap = useMemo(
    () => buildGlobalReadySlotMap(effectiveDevices, accountOrder),
    [effectiveDevices, accountOrder],
  );

  const isMemberChecked = (serial: string, userId: number): boolean => {
    if (isFleetAll) return true;
    return activeTeam.members.some(
      (m) =>
        (m.device_serial === serial || (!m.device_serial && effectiveDevices.length === 1)) &&
        m.user_id === userId,
    );
  };

  const toggleMemberInActiveTeam = (
    serial: string,
    userId: number,
    slot: number,
    accountName: string,
  ) => {
    if (isFleetAll) {
      const nextMembers = activeTeam.members.filter(
        (m) => !(m.device_serial === serial && m.user_id === userId),
      );
      const customId = `team_custom_${Date.now()}`;
      saveTeam({
        id: customId,
        name: t('team_my_team', 'Ma Team'),
        icon: '',
        members: nextMembers,
      });
      setActiveTeam(customId);
      return;
    }

    const exists = isMemberChecked(serial, userId);
    const nextMembers: TeamMember[] = exists
      ? activeTeam.members.filter(
          (m) =>
            !(
              (m.device_serial === serial || (!m.device_serial && effectiveDevices.length === 1)) &&
              m.user_id === userId
            ),
        )
      : [
          ...activeTeam.members,
          { device_serial: serial, user_id: userId, slot, account_name: accountName },
        ];
    saveTeam({ ...activeTeam, members: nextMembers });
  };

  return (
    <main className="flex-1 min-w-0 bg-[var(--bg-base)] flex flex-col min-h-0 overflow-hidden">
      <div className="team-hub-inner flex-1 min-h-0 flex flex-col gap-3 p-4">
        {anyMirrorActive && totalRunningCount === 0 && !isZenMirrorMode && (
          <div
            id="zen-mirror-suggest-banner"
            className="rounded-lg bg-[var(--accent-muted)] border border-[var(--accent-border)] px-3 py-1.5 flex items-center justify-between gap-2 shrink-0"
          >
            <span className="text-[12px] text-[var(--text-primary)]">
              {t('zen_mirror_suggest', 'Session Miroir active : passer en vue Zen ?')}
            </span>
            <button
              type="button"
              onClick={() => setZenMirrorMode(true)}
              className="px-2.5 py-1 rounded text-[11px] font-semibold bg-[var(--bg-panel)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer shrink-0"
            >
              {t('zen_mirror_btn', 'Miroir Zen')}
            </button>
          </div>
        )}

        {isZenMirrorMode && (
          <ZenMirrorCockpit
            primaryDisplayName={primaryDisplayName}
            focusedSerial={focusedSerial}
            focusedMirrorActive={focusedMirrorActive}
          />
        )}

        <div className={isZenMirrorMode ? 'hidden' : 'flex-1 min-h-0 flex flex-col gap-3'}>
          <TeamHeaderAndPills
            activeTeam={activeTeam}
            isFleetAll={isFleetAll}
            teams={teams}
            selectedCount={selectedCount}
            totalReadyCount={totalReadyCount}
            totalRunningCount={totalRunningCount}
            isZenMirrorMode={isZenMirrorMode}
            setZenMirrorMode={setZenMirrorMode}
            openModal={openModal}
            openDeleteTeamModal={openDeleteTeamModal}
            openTeamModal={openTeamModal}
            setActiveTeam={setActiveTeam}
            teamNotes={teamNotes}
            setTeamNote={setTeamNote}
            effectiveDevices={effectiveDevices}
            deviceSourceFilter={deviceSourceFilter}
            setDeviceSourceFilter={setDeviceSourceFilter}
            tileWindows={tileWindows}
            takeTeamScreenshots={takeTeamScreenshots}
          />

          <TeamMembersGrid
            filteredDevices={filteredDevices}
            savedDevices={savedDevices}
            deviceMirrorStates={deviceMirrorStates}
            runningAccounts={runningAccounts}
            isSingleDevice={multiDevices.length <= 1}
            accountOrder={accountOrder}
            accountAliases={accountAliases}
            accountClasses={accountClasses}
            globalReadySlotMap={globalReadySlotMap}
            slotHotkeys={slotHotkeys}
            isMemberChecked={isMemberChecked}
            toggleMemberInActiveTeam={toggleMemberInActiveTeam}
            toggleDeviceMirror={toggleDeviceMirror}
            focusAccount={focusAccount}
            launchAccount={launchAccount}
            openWifiConnectModal={openWifiConnectModal}
            openModal={openModal}
            connectSavedDevice={connectSavedDevice}
          />

          <TeamActionFooter
            isFleetAll={isFleetAll}
            activeTeam={activeTeam}
            selectedCount={selectedCount}
            focusedSerial={focusedSerial}
            focusedMirrorActive={focusedMirrorActive}
            captureStatus={captureStatus}
            pcAudioEnabled={Boolean(captureStatus.pc_rec_audio_enabled ?? pcRecAudio)}
            isStartingRecording={isStartingRecording}
            instantReplay={instantReplay}
            launchAll={launchAll}
            launchActiveTeam={launchActiveTeam}
            restartActiveTeam={restartActiveTeam}
            stopActiveTeam={stopActiveTeam}
            toggleMirror={toggleMirror}
            takeScreenshot={takeScreenshot}
            takeScreenshotClipboard={takeScreenshotClipboard}
            togglePip={togglePip}
            toggleRecording={toggleRecording}
            toggleInstantReplay={toggleInstantReplay}
            saveInstantReplay={saveInstantReplay}
            openCaptureDir={openCaptureDir}
            chooseCaptureDir={chooseCaptureDir}
          />
        </div>
      </div>
    </main>
  );
};
