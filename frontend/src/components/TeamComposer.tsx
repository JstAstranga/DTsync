import React, { useMemo } from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync, useDtsyncTelemetry } from '../hooks/useDtsyncIpc';
import {
  IconBook,
  IconCamera,
  IconFocusLayout,
  IconFolder,
  IconGrid,
  IconMonitor,
  IconPlay,
  IconRefresh,
  IconSmartphone,
  IconStop,
  IconVideo,
  IconWifi,
} from './Icons';
import {
  resolveAccountAlias,
  resolveAccountClass,
  type MultiDeviceItem,
  type TeamMember,
  type TeamPreset,
} from '../types/dtsync';

function compactFolderLabel(fullPath: string, emptyLabel: string): string {
  if (!fullPath) return emptyLabel;
  const parts = fullPath.split(/[\\/]/).filter(Boolean);
  if (parts.length <= 2) return fullPath;
  return `...\\${parts.slice(-2).join('\\')}`;
}

const ZenVitalsReadout: React.FC = React.memo(() => {
  const { vitals } = useDtsyncTelemetry();
  return (
    <div className="flex items-center gap-3 text-[12px] tabular-nums text-[var(--text-secondary)]">
      <span>
        BAT{' '}
        <strong className="text-[var(--text-primary)]">
          {typeof vitals.battery_percent === 'number' ? `${vitals.battery_percent}%` : '--%'}
        </strong>
      </span>
      <span>
        TMP{' '}
        <strong className="text-[var(--text-primary)]">
          {typeof vitals.temperature_c === 'number'
            ? `${vitals.temperature_c.toFixed(1)} °C`
            : '-- °C'}
        </strong>
      </span>
    </div>
  );
});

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
    takeScreenshot,
    takeTeamScreenshots,
    takeScreenshotClipboard,
    togglePip,
    toggleRecording,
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
    isScreenOff,
    toggleTabletScreen,
    isBatteryProtected,
    toggleBatteryProtect,
    activateComfortMode,
    isZenMirrorMode,
    setZenMirrorMode,
  } = useDtsync();

  const effectiveDevices = useMemo<MultiDeviceItem[]>(() => {
    if (multiDevices.length > 0) return multiDevices;
    if (deviceInfo.is_connected) {
      return [
        {
          serial: deviceInfo.serial || 'primary',
          model: deviceInfo.model || 'Android Device',
          custom_name: '',
          manufacturer: deviceInfo.manufacturer || '',
          form_factor: deviceInfo.form_factor || 'tablet',
          connection_type: deviceInfo.connection_type || 'USB',
          is_connected: true,
          is_mirror_active: isMirrorActive,
          is_paused: false,
          battery_percent: null,
          temperature_c: null,
          latency_ms: null,
          accounts: accountsDetected,
        },
      ];
    }
    return [];
  }, [multiDevices, deviceInfo, accountsDetected, isMirrorActive]);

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
    for (const dev of effectiveDevices) {
      for (const acc of dev.accounts || []) {
        const uid = acc.user_id ?? (acc.slot - 1) * 10;
        const scopedKey = `${dev.serial}:${uid}`;
        const active = Boolean(
          acc.is_running ||
            runningAccounts[scopedKey] ||
            (multiDevices.length <= 1 &&
              runningAccounts[scopedKey] === undefined &&
              runningAccounts[String(uid)]),
        );
        if (active) runningKeys.add(scopedKey);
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
  const primaryDevice = effectiveDevices[0] ?? null;
  const primaryDisplayName = primaryDevice
    ? primaryDevice.custom_name || primaryDevice.model || primaryDevice.serial
    : t('no_device_short', 'Aucun appareil');

  const globalReadySlotMap = useMemo(() => {
    const map = new Map<string, number>();
    let globalIdx = 1;
    for (const dev of effectiveDevices) {
      const ready = (dev.accounts || []).filter(
        (a) => a.state === 'Ready' || a.action_type === 'launch',
      );
      if (accountOrder.length > 0) {
        ready.sort((a, b) => {
          const ia = accountOrder.indexOf(a.user_id ?? (a.slot - 1) * 10);
          const ib = accountOrder.indexOf(b.user_id ?? (b.slot - 1) * 10);
          return (ia === -1 ? 999 : ia) - (ib === -1 ? 999 : ib);
        });
      }
      for (const acc of ready) {
        const uid = acc.user_id ?? (acc.slot - 1) * 10;
        map.set(`${dev.serial}:${uid}`, globalIdx);
        globalIdx += 1;
      }
    }
    return map;
  }, [effectiveDevices, accountOrder]);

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
          <section
            id="zen-mirror-cockpit"
            className="flex-1 min-h-0 overflow-y-auto flex flex-col gap-3"
          >
            <div className="rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] p-4 flex flex-col gap-3">
              <div className="flex items-center justify-between gap-2 flex-wrap">
                <div>
                  <div className="text-[15px] font-semibold text-[var(--text-primary)]">
                    {t('zen_mirror_title', 'Cockpit Miroir Zen')}
                  </div>
                  <p className="text-[12px] text-[var(--text-secondary)] mt-0.5">
                    {t(
                      'zen_mirror_desc',
                      'Mode épuré pour jouer sur un appareil avec contrôles matériels essentiels.',
                    )}
                  </p>
                </div>
                <button
                  id="btn-exit-zen-mirror"
                  type="button"
                  onClick={() => setZenMirrorMode(false)}
                  className="px-3 py-1.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer shrink-0"
                >
                  {t('zen_mirror_exit_btn', 'Vue Multi-Comptes')}
                </button>
              </div>

              <div className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] p-3 flex items-center justify-between gap-3 flex-wrap">
                <div className="flex items-center gap-2 min-w-0">
                  <span
                    className={`w-2.5 h-2.5 rounded-full shrink-0 ${
                      focusedMirrorActive ? 'bg-[var(--status-ok)]' : 'bg-[var(--text-muted)]'
                    }`}
                  />
                  <div className="min-w-0">
                    <div className="text-[13px] font-semibold text-[var(--text-primary)] truncate">
                      {primaryDisplayName}
                    </div>
                    <div className="text-[11px] text-[var(--text-secondary)]">
                      {focusedMirrorActive
                        ? t('zen_mirror_status_on', 'Miroir actif')
                        : t('zen_mirror_status_off', 'Miroir arrêté')}
                    </div>
                  </div>
                </div>

                <ZenVitalsReadout />
              </div>

              <button
                type="button"
                onClick={toggleMirror}
                className={`btn-mirror ${
                  focusedMirrorActive ? 'active' : ''
                } w-full py-3 px-4 rounded-lg text-[14px] font-semibold flex items-center justify-center gap-2 cursor-pointer transition-colors`}
              >
                <IconMonitor size={16} />
                <span>
                  {focusedMirrorActive
                    ? t('btn_stop_mirror_label', 'Arrêter Miroir')
                    : t('btn_mirror_label', 'Miroir')}
                </span>
              </button>

              <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
                <button
                  type="button"
                  onClick={toggleTabletScreen}
                  className={`py-2 px-3 rounded-lg text-[12px] font-medium border cursor-pointer transition-colors ${
                    isScreenOff
                      ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                      : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-primary)]'
                  }`}
                >
                  {t('screen_off_label', 'Éteindre dalle tablette (Alt+O)')}
                </button>
                <button
                  type="button"
                  onClick={toggleBatteryProtect}
                  className={`py-2 px-3 rounded-lg text-[12px] font-medium border cursor-pointer transition-colors ${
                    isBatteryProtected
                      ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                      : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-primary)]'
                  }`}
                >
                  {t('battery_protect_label', 'Limite Charge 80%')}
                </button>
                <button
                  type="button"
                  onClick={activateComfortMode}
                  className="py-2 px-3 rounded-lg text-[12px] font-semibold bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer transition-colors"
                >
                  {t('comfort_session_btn', 'Confort Session')}
                </button>
              </div>

              <div className="pt-2 border-t border-[var(--border-subtle)] flex items-center justify-between gap-2 flex-wrap">
                <div className="flex items-center gap-1.5 flex-wrap">
                  <button
                    type="button"
                    onClick={() => takeScreenshot(undefined, false, focusedSerial || undefined)}
                    className="h-8 px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] flex items-center gap-1.5 cursor-pointer"
                  >
                    <IconCamera size={13} className="text-[var(--accent)]" />
                    <span>{t('btn_screenshot', 'Capture')}</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => takeScreenshotClipboard(focusedSerial || undefined)}
                    className="h-8 px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer"
                    title={t(
                      'btn_screenshot_clipboard_title',
                      'Copier une capture PNG directe dans le presse-papier',
                    )}
                  >
                    {t('btn_screenshot_clipboard', 'Copier PNG')}
                  </button>
                  <button
                    type="button"
                    onClick={() => togglePip()}
                    className="h-8 px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--accent)] cursor-pointer"
                    title={t('btn_pip_toggle_title', 'Épingler la fenêtre active en coin')}
                  >
                    {t('btn_pip_toggle', 'PiP')}
                  </button>
                  <button
                    type="button"
                    onClick={() => toggleRecording(false, focusedSerial || undefined)}
                    className={`h-8 px-3 rounded-md text-[12px] font-medium border flex items-center gap-1.5 cursor-pointer ${
                      captureStatus.is_recording
                        ? 'bg-red-500/15 border-red-500/50 text-red-300'
                        : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-primary)]'
                    }`}
                  >
                    {captureStatus.is_recording ? (
                      <>
                        <IconStop size={12} />
                        <span>{t('btn_record_stop', 'Arrêter')}</span>
                      </>
                    ) : (
                      <>
                        <IconVideo size={13} className="text-[var(--accent)]" />
                        <span>{t('btn_record_start', 'Enregistrer')}</span>
                      </>
                    )}
                  </button>
                </div>

                <button
                  type="button"
                  onClick={openCaptureDir}
                  className="h-8 px-2.5 rounded-md text-[11px] bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] flex items-center gap-1.5 cursor-pointer"
                >
                  <IconFolder size={12} />
                  <span>
                    {compactFolderLabel(
                      captureStatus.capture_dir,
                      t('no_folder_chosen', 'Aucun dossier choisi'),
                    )}
                  </span>
                </button>
              </div>
            </div>
          </section>
        )}

        <div className={isZenMirrorMode ? 'hidden' : 'flex-1 min-h-0 flex flex-col gap-3'}>
        {/* Team Header & Presets */}
        <section className="rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] p-3.5 flex flex-col gap-3 shrink-0">
          <div className="flex items-center justify-between gap-2 flex-wrap">
            <div className="flex items-center gap-2 min-w-0">
              <span className="px-2 py-0.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[11px] font-semibold text-[var(--accent)]">
                {t('team_active_badge', 'Équipe active')}
              </span>
              <h1
                id="team-active-display-name"
                className="text-[15px] font-semibold text-[var(--text-primary)] truncate"
              >
                {activeTeam.icon ? `${activeTeam.icon} ${activeTeam.name}` : activeTeam.name}
              </h1>
              <span
                id="team-active-count-badge"
                className="px-2 py-0.5 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[12px] font-medium text-[var(--text-secondary)] tabular-nums"
              >
                {selectedCount} / {totalReadyCount}
              </span>
            </div>

            <div className="flex items-center gap-1.5 shrink-0 flex-wrap">
              <button
                id="btn-toggle-zen-mirror"
                type="button"
                onClick={() => setZenMirrorMode(!isZenMirrorMode)}
                className="px-2.5 py-1 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--accent)] flex items-center gap-1.5 cursor-pointer transition-colors"
                title={t('zen_mirror_desc', 'Mode épuré pour jouer sur un appareil')}
              >
                <IconMonitor size={12} />
                <span>{t('zen_mirror_btn', 'Miroir Zen')}</span>
              </button>
              <button
                id="btn-open-account-guide"
                type="button"
                onClick={() => openModal('account-guide')}
                className="px-2.5 py-1 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center gap-1.5 cursor-pointer transition-colors"
              >
                <IconBook size={12} />
                <span>{t('nav_guides_accounts', 'Guide comptes')}</span>
              </button>

              {!isFleetAll && (
                <button
                  type="button"
                  onClick={() => openDeleteTeamModal(activeTeam)}
                  className="px-2 py-1 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:border-red-500/40 border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-red-400 cursor-pointer"
                >
                  {t('btn_del_team', 'Supprimer')}
                </button>
              )}

              {!isFleetAll ? (
                <button
                  id="btn-edit-active-team"
                  type="button"
                  onClick={() => openTeamModal(activeTeam)}
                  className="px-2.5 py-1 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
                >
                  {t('btn_edit_team', 'Modifier')}
                </button>
              ) : (
                <button
                  id="btn-edit-active-team"
                  type="button"
                  onClick={() => openTeamModal(null)}
                  className="hidden"
                  aria-hidden="true"
                />
              )}

              <button
                id="btn-create-new-team"
                type="button"
                onClick={() => openTeamModal(null)}
                className="px-2.5 py-1 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer"
              >
                + {t('btn_new_team', 'Nouvelle Team')}
              </button>
            </div>
          </div>

          <div id="team-pills-container" className="flex items-center gap-1.5 flex-wrap">
            <button
              type="button"
              onClick={() => setActiveTeam('all')}
              className={`px-2.5 py-1 rounded-md text-[12px] font-medium border transition-colors cursor-pointer ${
                isFleetAll
                  ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                  : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
              }`}
            >
              {t('fleet_all_name', 'Flotte Complète')}
              <span className="ml-1.5 text-[11px] opacity-80 tabular-nums">
                ({totalReadyCount})
              </span>
            </button>

            {teams.map((tm) => {
              const isActive = !isFleetAll && tm.id === activeTeam.id;
              return (
                <button
                  key={tm.id}
                  type="button"
                  onClick={() => setActiveTeam(tm.id)}
                  className={`px-2.5 py-1 rounded-md text-[12px] font-medium border transition-colors cursor-pointer ${
                    isActive
                      ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                      : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
                  }`}
                >
                  {tm.icon ? `${tm.icon} ${tm.name}` : tm.name}
                  <span className="ml-1.5 text-[11px] opacity-80 tabular-nums">
                    ({tm.members.length})
                  </span>
                </button>
              );
            })}
          </div>

          <div className="flex items-center gap-2 pt-0.5">
            <input
              id="team-note-input"
              type="text"
              value={teamNotes[activeTeam.id] || ''}
              onChange={(e) => setTeamNote(activeTeam.id, e.target.value)}
              placeholder={t(
                'team_memo_placeholder',
                'Mémo équipe (ex. Zaap Brakmar · Donjon Bworker · Sorts PvM)...',
              )}
              aria-label={t('team_memo_placeholder', 'Mémo rapide de la team active')}
              className="flex-1 h-7 px-2.5 rounded-md text-[12px] bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--accent-border)]"
            />
          </div>
        </section>

        {/* Source Device Filter & Layout Quick Actions */}
        <div className="flex items-center gap-1.5 flex-wrap shrink-0">
          <button
            type="button"
            onClick={() => setDeviceSourceFilter('all')}
            className={`px-2.5 py-1 rounded-md text-[12px] font-medium border cursor-pointer transition-colors ${
              deviceSourceFilter === 'all'
                ? 'bg-[var(--bg-card)] border-[var(--accent-border)] text-[var(--accent)]'
                : 'bg-[var(--bg-panel)] border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
            }`}
          >
            {t('all_devices_filter', 'Tous les appareils')} ({effectiveDevices.length})
          </button>

          {effectiveDevices.map((dev) => {
            const active = deviceSourceFilter === dev.serial;
            const name = dev.custom_name || dev.model || dev.serial;
            const connTag = (dev.connection_type || '').toLowerCase().includes('wi-fi')
              ? 'Wi-Fi'
              : 'USB';
            return (
              <button
                key={dev.serial}
                type="button"
                onClick={() => setDeviceSourceFilter(dev.serial)}
                className={`px-2.5 py-1 rounded-md text-[12px] font-medium border cursor-pointer transition-colors ${
                  active
                    ? 'bg-[var(--bg-card)] border-[var(--accent-border)] text-[var(--accent)]'
                    : 'bg-[var(--bg-panel)] border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                }`}
              >
                {name} ({connTag})
              </button>
            );
          })}

          <div className="ml-auto flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => tileWindows('grid')}
              className="px-2 py-1 rounded-md text-[11px] font-medium bg-[var(--bg-panel)] hover:bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center gap-1 cursor-pointer"
              title="Agencer toutes les fenêtres en grille équilibrée"
            >
              <IconGrid size={12} />
              <span>{t('btn_grid_short', 'Grille')}</span>
            </button>
            <button
              type="button"
              onClick={() => tileWindows('focus')}
              className="px-2 py-1 rounded-md text-[11px] font-medium bg-[var(--bg-panel)] hover:bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center gap-1 cursor-pointer"
              title="Fenêtre principale à 72% + vignettes empilées sur le côté"
            >
              <IconFocusLayout size={12} />
              <span>{t('btn_focus_layout', 'Focus')}</span>
            </button>
            <button
              id="btn-capture-team"
              type="button"
              onClick={takeTeamScreenshots}
              className="px-2 py-1 rounded-md text-[11px] font-medium bg-[var(--bg-panel)] hover:bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center gap-1 cursor-pointer"
              title={t('btn_capture_team', 'Capture Équipe')}
            >
              <IconCamera size={12} />
              <span>{t('btn_capture_team', 'Capture Équipe')}</span>
            </button>
            <span className="text-[12px] text-[var(--text-secondary)] pl-1">
              {totalRunningCount > 0
                ? `${totalRunningCount} ${t('in_game_suffix', 'en jeu')}`
                : t('ready_short', 'Prêt')}
            </span>
          </div>
        </div>

        {/* Team Members Checklist */}
        <div
          id="team-members-container"
          className="team-device-sections-container flex-1 min-h-0 overflow-y-auto pr-1"
        >
          {filteredDevices.length === 0 ? (
            <div className="rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] p-5 flex flex-col items-center text-center gap-3.5">
              <div className="w-10 h-10 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] flex items-center justify-center text-[var(--accent)]">
                <IconSmartphone size={20} />
              </div>
              <div className="flex flex-col gap-1">
                <div className="text-[15px] font-semibold text-[var(--text-primary)]">
                  {t('no_device_short', 'Aucun appareil connecté')}
                </div>
                <p className="text-[12px] text-[var(--text-secondary)] max-w-md leading-relaxed">
                  {t('zero_center_desc', 'Branchez votre appareil Android en USB (avec Débogage USB activé) ou connectez-le sans fil en 10 secondes via QR Code.')}
                </p>
              </div>
              <div
                id="zero-device-guided-steps"
                className="w-full max-w-lg grid grid-cols-3 gap-2 text-left"
              >
                {[
                  { num: '1', text: t('zero_step_1', 'Brancher en USB ou Wi-Fi') },
                  { num: '2', text: t('zero_step_2', 'Autoriser le débogage RSA') },
                  { num: '3', text: t('zero_step_3', 'Lancer vos comptes en 1 clic') },
                ].map((step) => (
                  <div
                    key={step.num}
                    className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] px-2.5 py-2 flex items-center gap-2"
                  >
                    <span className="w-5 h-5 rounded-full bg-[var(--bg-card)] border border-[var(--accent-border)] text-[11px] font-semibold text-[var(--accent)] flex items-center justify-center shrink-0">
                      {step.num}
                    </span>
                    <span className="text-[11px] font-medium text-[var(--text-secondary)] leading-tight">
                      {step.text}
                    </span>
                  </div>
                ))}
              </div>
              <div className="flex flex-wrap items-center justify-center gap-2">
                <button
                  type="button"
                  onClick={openWifiConnectModal}
                  className="px-3.5 py-2 rounded-lg text-[12.5px] font-semibold bg-[var(--cta-bg)] hover:bg-[var(--cta-bg-hover)] text-[var(--cta-text)] flex items-center gap-1.5 cursor-pointer transition-colors"
                >
                  <IconWifi size={14} />
                  <span>{t('btn_wifi_qr', 'Connecter via Wi-Fi / QR')}</span>
                </button>
                <button
                  type="button"
                  onClick={() => openModal('usb-guide')}
                  className="px-3.5 py-2 rounded-lg text-[12.5px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-strong)] text-[var(--text-primary)] flex items-center gap-1.5 cursor-pointer"
                >
                  <IconBook size={14} className="text-[var(--accent)]" />
                  <span>{t('btn_usb_guide_steps', 'Guide USB étape par étape')}</span>
                </button>
              </div>
              {savedDevices.length > 0 && (
                <div className="w-full max-w-md pt-2 border-t border-[var(--border-subtle)] flex flex-col gap-1.5 text-left">
                  <div className="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                    {t('saved_wifi_devices', 'Appareils Wi-Fi mémorisés')}
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    {savedDevices.slice(0, 4).map((sd) => (
                      <button
                        key={sd.id}
                        type="button"
                        onClick={() => connectSavedDevice(sd)}
                        className="px-2.5 py-1 rounded-md text-[11.5px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--accent)] flex items-center gap-1.5 cursor-pointer"
                      >
                        <IconWifi size={12} />
                        <span>{sd.name || sd.model || sd.ip}</span>
                      </button>
                    ))}
                  </div>
                </div>
              )}
            </div>
          ) : (
            filteredDevices.map((dev) => {
              const readyAccounts = (dev.accounts || []).filter(
                (a) => a.state === 'Ready' || a.action_type === 'launch',
              );
              const deviceTitle = dev.custom_name || dev.model || dev.serial;
              const isMirroring = deviceMirrorStates[dev.serial] ?? dev.is_mirror_active;

              return (
                <div key={dev.serial} className="team-device-section">
                  <div className="team-device-section-header">
                    <div className="flex items-center gap-2">
                      <span className="w-2 h-2 rounded-full bg-[var(--status-ok)]" />
                      <span className="text-[13px] font-semibold text-[var(--text-primary)]">
                        {deviceTitle}
                      </span>
                      <span className="text-[11px] text-[var(--text-muted)] tabular-nums">
                        ({readyAccounts.length} {t('ready_plural', 'prêts')})
                      </span>
                    </div>

                    <button
                      type="button"
                      onClick={() => toggleDeviceMirror(dev.serial)}
                      className={`btn-device-mirror-action btn-mirror ${
                        isMirroring ? 'active' : ''
                      } px-2.5 py-0.5 rounded text-[11px] font-medium flex items-center gap-1 cursor-pointer`}
                    >
                      <IconMonitor size={12} />
                      <span>
                        {isMirroring
                          ? t('zen_mirror_status_on', 'Miroir actif')
                          : t('btn_mirror_label', 'Miroir')}
                      </span>
                    </button>
                  </div>

                  <div className="team-device-accounts-grid">
                    {(dev.accounts || []).length === 0 ? (
                      <div className="text-[12px] text-[var(--text-muted)] py-2">
                        {t('no_ready_accounts', 'Aucun compte prêt détecté sur cet appareil.')}
                      </div>
                    ) : (
                      (dev.accounts || []).map((acc, idx) => {
                        const uid = acc.user_id ?? (acc.slot - 1) * 10;
                        const cleanDefault = `${t('account_prefix', 'Compte')} ${acc.slot}`;
                        const cleanName = resolveAccountAlias(
                          accountAliases,
                          dev.serial,
                          uid,
                          cleanDefault,
                        );
                        const checked = isMemberChecked(dev.serial, uid);
                        const scopedKey = `${dev.serial}:${uid}`;
                        const isRunning = Boolean(
                          acc.is_running ||
                            runningAccounts[scopedKey] ||
                            (multiDevices.length <= 1 &&
                              runningAccounts[scopedKey] === undefined &&
                              runningAccounts[String(uid)]),
                        );
                        const globalSlotNum = globalReadySlotMap.get(scopedKey) ?? (idx + 1);
                        const hotkey = slotHotkeys[globalSlotNum] || `F${globalSlotNum}`;
                        const isReady = acc.state === 'Ready' || acc.action_type === 'launch';
                        const classMeta = resolveAccountClass(accountClasses, dev.serial, uid);

                        return (
                          <div
                            key={`${dev.serial}-${acc.slot}-${uid}`}
                            className={`rounded-lg px-2.5 py-2 border flex items-center justify-between gap-2 transition-colors ${
                              isRunning
                                ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
                                : checked
                                  ? 'bg-[var(--bg-inset)] border-[var(--border-strong)]'
                                  : 'bg-[var(--bg-inset)] border-[var(--border-subtle)] opacity-80'
                            }`}
                          >
                            <div className="flex items-center gap-2 min-w-0 flex-1">
                              <input
                                id={`team-chk-${dev.serial}-${uid}`}
                                type="checkbox"
                                checked={checked && isReady}
                                disabled={!isReady}
                                aria-label={cleanName}
                                onChange={() =>
                                  toggleMemberInActiveTeam(dev.serial, uid, acc.slot, cleanName)
                                }
                                className="w-3.5 h-3.5 accent-[var(--accent)] cursor-pointer shrink-0"
                              />

                              <button
                                type="button"
                                disabled={!isReady}
                                onClick={() =>
                                  isRunning
                                    ? focusAccount(uid, globalSlotNum, dev.serial)
                                    : launchAccount(uid, cleanName, globalSlotNum, dev.serial)
                                }
                                className="px-1.5 py-0.5 rounded bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] font-mono text-[11px] font-semibold text-[var(--text-secondary)] hover:text-[var(--accent)] cursor-pointer shrink-0 disabled:opacity-50"
                                title={
                                  isRunning
                                    ? `${t('acc_show', 'Afficher')} (${hotkey})`
                                    : `${t('acc_launch', 'Lancer')} (${hotkey})`
                                }
                              >
                                {hotkey}
                              </button>

                              {classMeta && (
                                <span
                                  className="px-1.5 py-0.5 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[11px] font-semibold flex items-center gap-1 shrink-0"
                                  title={classMeta.name}
                                >
                                  <span
                                    className="w-2 h-2 rounded-full shrink-0"
                                    style={{ backgroundColor: classMeta.color }}
                                  />
                                  <span className="text-[var(--text-secondary)]">{classMeta.name}</span>
                                </span>
                              )}

                              <label
                                htmlFor={`team-chk-${dev.serial}-${uid}`}
                                className="flex items-center gap-2 min-w-0 flex-1 cursor-pointer"
                              >
                                <span className="text-[13px] font-medium text-[var(--text-primary)] truncate">
                                  {cleanName}
                                </span>

                                <span className="text-[11px] text-[var(--text-muted)] truncate">
                                  {acc.kind_desc || `Slot ${acc.slot}`}
                                </span>
                              </label>
                            </div>

                            <div className="flex items-center gap-1.5 shrink-0">
                              <span
                                className={`text-[11px] font-medium px-1.5 py-0.5 rounded ${
                                  isRunning
                                    ? 'bg-[var(--bg-panel)] text-[var(--accent)]'
                                    : isReady
                                      ? 'text-[var(--status-ok)]'
                                      : 'text-[var(--text-secondary)]'
                                }`}
                              >
                                {isRunning
                                  ? t('acc_running', 'En jeu')
                                  : isReady
                                    ? t('acc_ready', 'Prêt')
                                    : acc.status_badge || t('acc_need_activate', 'À configurer')}
                              </span>

                              {isReady && (
                                <button
                                  type="button"
                                  onClick={() =>
                                    isRunning
                                      ? focusAccount(uid, globalSlotNum, dev.serial)
                                      : launchAccount(uid, cleanName, globalSlotNum, dev.serial)
                                  }
                                  className="px-2.5 py-0.5 rounded text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer"
                                >
                                  {isRunning
                                    ? t('acc_show', 'Afficher')
                                    : t('acc_launch', 'Lancer')}
                                </button>
                              )}
                            </div>
                          </div>
                        );
                      })
                    )}
                  </div>
                </div>
              );
            })
          )}
        </div>

        {/* Bottom Primary CTA + Capture / Screen Record / Mirror Bar */}
        <section className="rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] p-3 flex flex-col gap-2.5 shrink-0">
          <button
            id="btn-launch-all"
            type="button"
            data-action="launch_all"
            onClick={isFleetAll ? launchAll : launchActiveTeam}
            className="hero-cta launch-all w-full py-2.5 px-4 rounded-lg text-[14px] font-semibold bg-[var(--cta-bg)] hover:bg-[var(--cta-bg-hover)] text-[var(--cta-text)] flex items-center justify-center gap-2 cursor-pointer transition-colors"
          >
            <IconPlay size={14} />
            <span id="btn-launch-team-label">
              {isFleetAll
                ? t('btn_launch_team', 'Lancer Tous les Comptes')
                : `${activeTeam.name} (${selectedCount})`}
            </span>
          </button>

          <div className="flex flex-wrap items-center gap-2">
            <button
              id="btn-restart-team"
              type="button"
              onClick={restartActiveTeam}
              className="flex-1 min-w-[84px] py-1.5 px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center justify-center gap-1.5 cursor-pointer whitespace-nowrap"
            >
              <IconRefresh size={13} />
              <span>{t('btn_restart_team', 'Relancer')}</span>
            </button>

            <button
              id="btn-stop-all"
              type="button"
              onClick={stopActiveTeam}
              className="flex-1 min-w-[84px] py-1.5 px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:border-red-500/40 border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-red-400 flex items-center justify-center gap-1.5 cursor-pointer whitespace-nowrap"
            >
              <IconStop size={12} />
              <span>{t('btn_stop_team', 'Tout fermer')}</span>
            </button>

            <button
              id="btn-mirror"
              type="button"
              onClick={toggleMirror}
              className={`btn-mirror ${
                focusedMirrorActive ? 'active' : ''
              } flex-1 min-w-[84px] py-1.5 px-2.5 rounded-md text-[12px] font-medium flex items-center justify-center gap-1.5 cursor-pointer whitespace-nowrap`}
            >
              <IconMonitor size={13} />
              <span>
                {focusedMirrorActive
                  ? t('btn_stop_mirror_label', 'Arrêter Miroir')
                  : t('btn_mirror_label', 'Miroir')}
              </span>
            </button>
          </div>

          {/* Media Toolbar: Screenshot + Screen Record + Remembered Save Path */}
          <div className="pt-2 border-t border-[var(--border-subtle)] flex items-center justify-between gap-2 flex-wrap">
            <div className="flex items-center gap-1.5">
              <button
                id="btn-take-screenshot"
                type="button"
                onClick={() => takeScreenshot(undefined, false, focusedSerial || undefined)}
                className="h-7 px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] flex items-center gap-1.5 cursor-pointer whitespace-nowrap"
                title={
                  captureStatus.capture_dir
                    ? `Enregistrer dans : ${captureStatus.capture_dir}`
                    : 'Choisir où sauvegarder puis capturer l’écran'
                }
              >
                <IconCamera size={13} className="text-[var(--accent)]" />
                <span>{t('btn_screenshot', 'Capture')}</span>
              </button>

              <button
                id="btn-screenshot-clipboard"
                type="button"
                onClick={() => takeScreenshotClipboard(focusedSerial || undefined)}
                className="h-7 px-2 rounded-md text-[11.5px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer whitespace-nowrap"
                title={t(
                  'btn_screenshot_clipboard_title',
                  'Copier une capture PNG directe dans le presse-papier',
                )}
              >
                {t('btn_screenshot_clipboard', 'Copier PNG')}
              </button>

              <button
                id="btn-toggle-pip"
                type="button"
                onClick={() => togglePip()}
                className="h-7 px-2 rounded-md text-[11.5px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--accent)] cursor-pointer whitespace-nowrap"
                title={t('btn_pip_toggle_title', 'Épingler la fenêtre active en coin')}
              >
                {t('btn_pip_toggle', 'PiP')}
              </button>

              <button
                id="btn-toggle-recording"
                type="button"
                onClick={() => toggleRecording(false, focusedSerial || undefined)}
                className={`h-7 px-2.5 rounded-md text-[12px] font-medium border flex items-center gap-1.5 cursor-pointer whitespace-nowrap ${
                  captureStatus.is_recording
                    ? 'bg-red-500/15 border-red-500/50 text-red-300'
                    : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-primary)]'
                }`}
                title="Enregistrer l'écran Android en vidéo (.mkv)"
              >
                {captureStatus.is_recording ? (
                  <>
                    <IconStop size={12} />
                    <span>{t('btn_record_stop', 'Arrêter')}</span>
                  </>
                ) : (
                  <>
                    <IconVideo size={13} className="text-[var(--accent)]" />
                    <span>{t('btn_record_start', 'Enregistrer')}</span>
                  </>
                )}
              </button>
            </div>

            <div className="flex items-center gap-1.5 min-w-0">
              <button
                id="btn-open-capture-dir"
                type="button"
                onClick={openCaptureDir}
                className="h-7 px-2 rounded-md text-[11px] bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center gap-1.5 min-w-0 max-w-[200px] cursor-pointer"
                title={
                  captureStatus.capture_dir
                    ? `Ouvrir le dossier : ${captureStatus.capture_dir}`
                    : 'Choisir le dossier de sauvegarde'
                }
              >
                <IconFolder size={12} />
                <span className="truncate">
                  {compactFolderLabel(
                    captureStatus.capture_dir,
                    t('no_folder_chosen', 'Aucun dossier choisi'),
                  )}
                </span>
              </button>

              <button
                id="btn-choose-capture-dir"
                type="button"
                onClick={chooseCaptureDir}
                className="h-7 px-2 rounded-md text-[11px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--accent)] cursor-pointer whitespace-nowrap"
                title="Choisir un autre dossier de sauvegarde (mémorisé automatiquement)"
              >
                {t('change_folder', 'Changer dossier')}
              </button>
            </div>
          </div>
        </section>
        </div>
      </div>
    </main>
  );
};
