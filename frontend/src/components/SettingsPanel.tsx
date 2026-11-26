import React, { useState } from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync, type CameraZoomId } from '../hooks/useDtsyncIpc';
import { DailyTasksTab } from './DailyTasksTab';
import { classifyAlmanaxBonus } from '../types/dtsync';
import {
  IconActivity,
  IconBook,
  IconCalendar,
  IconCamera,
  IconCheckSquare,
  IconDownload,
  IconFocusLayout,
  IconFolder,
  IconGrid,
  IconMonitor,
  IconSliders,
  IconUpload,
  IconVideo,
  IconZap,
} from './Icons';
import type { DisplayModeId, QualityPresetId } from '../types/dtsync';

function bitrateMbpsFor(preset: QualityPresetId, displayMode: DisplayModeId): string {
  const is2k = displayMode === 'tablet2k';
  switch (preset) {
    case 'ultra':
      return is2k ? '16' : '8';
    case 'perf':
      return is2k ? '12' : '6';
    case 'balanced':
      return is2k ? '8' : '4';
    case 'eco':
      return is2k ? '6' : '3';
  }
}

interface PillSwitchRowProps {
  id: string;
  label: string;
  sublabel?: string;
  checked: boolean;
  onToggle: () => void;
  badgeId?: string;
  badgeText?: string;
}

const PillSwitchRow: React.FC<PillSwitchRowProps> = ({
  id,
  label,
  sublabel,
  checked,
  onToggle,
  badgeId,
  badgeText,
}) => (
  <button
    id={id}
    type="button"
    role="switch"
    aria-checked={checked}
    onClick={onToggle}
    className="switch-row w-full text-left"
  >
    <div className="min-w-0 flex-1">
      <div className="flex items-center gap-2">
        <span className="text-[13px] font-medium text-[var(--text-primary)] truncate">
          {label}
        </span>
        {badgeId && (
          <span
            id={badgeId}
            className={`px-1.5 py-0.5 rounded text-[11px] font-semibold uppercase ${
              checked
                ? 'bg-[var(--accent-muted)] text-[var(--accent)] border border-[var(--accent-border)]'
                : 'bg-[var(--bg-inset)] text-[var(--text-muted)] border border-[var(--border-subtle)]'
            }`}
          >
            {badgeText ?? (checked ? 'ON' : 'OFF')}
          </span>
        )}
      </div>
      {sublabel && (
        <div className="text-[11px] text-[var(--text-secondary)] mt-0.5">{sublabel}</div>
      )}
    </div>
    <span className={`switch-track ${checked ? 'on' : ''}`}>
      <span className="switch-thumb" />
    </span>
  </button>
);

export const SettingsPanel: React.FC = () => {
  const { t } = useI18n();
  const {
    activeRightTab,
    setActiveRightTab,
    setAlmanaxDrawerOpen,
    almanaxMultiplier,
    setAlmanaxMultiplier,
    almanaxDays,
    loadAlmanaxData,
    openAlmanaxDetailModal,
    multiDevices,
    deviceInfo,
    accountsDetected,
    teams,
    activeTeamId,
    dailyPlanner,
    checkAlmanaxForTeam,
    targetDeviceSerial,
    setTargetDeviceSerial,
    applyAllDevices,
    setApplyAllDevices,
    customPresets,
    applyCustomPreset,
    deleteCustomPreset,
    openModal,
    videoCodec,
    selectCodec,
    qualityPreset,
    selectPreset,
    displayMode,
    selectDisplayMode,
    cameraZoom,
    setCameraZoom,
    isLayoutPersistent,
    toggleLayoutPersistence,
    isAutoMaximize,
    toggleAutoMaximize,
    isAutoTileAfterLaunch,
    toggleAutoTileAfterLaunch,
    tileWindows,
    resetPlacements,
    mouseInfo,
    isAutoRotation,
    toggleAutoRotation,
    rotateScreen,
    isScreenOff,
    toggleTabletScreen,
    isBatteryProtected,
    toggleBatteryProtect,
    isPhysicalKeyboard,
    togglePhysicalKeyboard,
    isFpsThrottling,
    toggleFpsThrottling,
    isMuted,
    toggleMute,
    isMirrorActive,
    toggleMirror,
    triggerPowerButton,
    triggerPurgeCache,
    triggerResetAdb,
    cycleHotkey,
    slotHotkeys,
    rebindingCycle,
    rebindingSlot,
    startRebindCycle,
    startRebindSlot,
    captureStatus,
    takeScreenshot,
    toggleRecording,
    chooseCaptureDir,
    openCaptureDir,
    runHardwareDiagnostic,
    exportConfig,
    importConfig,
    activateComfortMode,
  } = useDtsync();

  const [selectedPresetName, setSelectedPresetName] = useState('');
  const [almanaxTabTimedOut, setAlmanaxTabTimedOut] = useState(false);
  const todayAlmanax = almanaxDays[0] ?? null;
  const readyFleetCount =
    multiDevices.length > 0
      ? multiDevices
          .flatMap((d) => d.accounts || [])
          .filter((a) => a.state === 'Ready' || a.action_type === 'launch').length
      : accountsDetected.filter((a) => a.state === 'Ready' || a.action_type === 'launch').length;
  const activePresetTeam =
    activeTeamId && activeTeamId !== 'all' ? teams.find((item) => item.id === activeTeamId) : null;
  const almanaxTeamScale = Math.max(
    1,
    (activePresetTeam ? activePresetTeam.members.length : readyFleetCount) || 4,
  );
  const allTeamAlmanaxDone = Array.from({ length: almanaxTeamScale }, (_, idx) =>
    Boolean(dailyPlanner.checks[`almanax_${idx + 1}`]),
  ).every(Boolean);
  const activeCodecText = videoCodec === 'h265' ? 'H.265' : 'H.264';
  const isUserCustomPreset = Boolean(selectedPresetName && customPresets[selectedPresetName]);

  React.useEffect(() => {
    if (activeRightTab !== 'almanax' || almanaxDays.length > 0) {
      setAlmanaxTabTimedOut(false);
      return;
    }
    const timer = window.setTimeout(() => setAlmanaxTabTimedOut(true), 6000);
    return () => window.clearTimeout(timer);
  }, [activeRightTab, almanaxDays.length]);

  const handleOpenAlmanaxTabAndDrawer = () => {
    setActiveRightTab('almanax');
    setAlmanaxDrawerOpen(true);
    loadAlmanaxData(false);
  };

  return (
    <aside className="w-[292px] xl:w-[360px] shrink-0 bg-[var(--bg-panel)] border-l border-[var(--border-subtle)] flex flex-col min-h-0">
      {/* Top Target Device & Preset Picker */}
      <div className="p-2.5 border-b border-[var(--border-subtle)] flex flex-col gap-2 shrink-0">
        <div className="flex items-center gap-2">
          <select
            id="select-target-device"
            value={targetDeviceSerial}
            disabled={applyAllDevices}
            onChange={(e) => setTargetDeviceSerial(e.target.value)}
            aria-label="Appareil cible"
            className={`flex-1 min-w-0 h-8 px-2.5 rounded-md text-[12px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-primary)] ${
              applyAllDevices ? 'opacity-55 cursor-not-allowed' : 'cursor-pointer'
            }`}
          >
            <option value="">{t('target_all_option', 'Tous les appareils')}</option>
            {multiDevices.length > 0 ? (
              multiDevices.map((d) => (
                <option key={d.serial} value={d.serial}>
                  {d.custom_name || d.model || d.serial}
                </option>
              ))
            ) : deviceInfo.is_connected ? (
              <option value={deviceInfo.serial}>{deviceInfo.model || deviceInfo.serial}</option>
            ) : null}
          </select>

          <label className="flex items-center gap-1.5 text-[12px] text-[var(--text-secondary)] shrink-0 cursor-pointer">
            <input
              id="chk-apply-all-devices"
              type="checkbox"
              checked={applyAllDevices}
              onChange={(e) => setApplyAllDevices(e.target.checked)}
              className="w-3.5 h-3.5 accent-[var(--accent)] cursor-pointer"
            />
            <span>{t('target_chk_all', 'Tous')}</span>
          </label>
        </div>

        <div className="flex items-center gap-1.5">
          <select
            id="select-custom-preset"
            value={selectedPresetName}
            onChange={(e) => {
              const val = e.target.value;
              setSelectedPresetName(val);
              if (val) applyCustomPreset(val);
            }}
            aria-label="Profils prédéfinis"
            className="flex-1 min-w-0 h-8 px-2.5 rounded-md text-[12px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
          >
            <option value="">{t('preset_placeholder', 'Profils : Choisir...')}</option>
            <option value="eco_30">{t('preset_eco', 'Éco Batterie 30 FPS')}</option>
            <option value="balanced_45">{t('preset_balanced', 'Équilibré 45 FPS')}</option>
            <option value="perf_60">{t('preset_perf', 'Performance 60 FPS')}</option>
            <option value="ultra_120">{t('preset_ultra', 'Ultra 120 FPS')}</option>
            {Object.keys(customPresets).map((name) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </select>

          <button
            type="button"
            onClick={() => openModal('save-preset')}
            className="h-8 px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer shrink-0"
          >
            {t('btn_save_short', 'Sauver')}
          </button>

          <button
            type="button"
            disabled={!selectedPresetName}
            onClick={() => selectedPresetName && applyCustomPreset(selectedPresetName)}
            className={`h-8 px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] border border-[var(--border-subtle)] shrink-0 ${
              selectedPresetName
                ? 'hover:bg-[var(--bg-card-hover)] text-[var(--accent)] cursor-pointer'
                : 'text-[var(--text-muted)] opacity-50 cursor-not-allowed'
            }`}
          >
            {t('btn_apply_short', 'Appliquer')}
          </button>

          {isUserCustomPreset ? (
            <button
              id="btn-delete-preset"
              type="button"
              onClick={() => {
                deleteCustomPreset(selectedPresetName);
                setSelectedPresetName('');
              }}
              className="h-8 px-2 rounded-md text-[11px] bg-[var(--bg-card)] hover:border-red-500/40 border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-red-400 cursor-pointer shrink-0"
              title="Supprimer ce profil personnalisé"
            >
              ✕
            </button>
          ) : (
            <button
              id="btn-delete-preset"
              type="button"
              disabled
              className="hidden"
              aria-hidden="true"
            />
          )}
        </div>
      </div>

      {/* 5 Clean Underline Tabs */}
      <nav className="right-tabs-bar" aria-label="Configuration">
        <button
          id="tab-btn-quality"
          type="button"
          onClick={() => {
            setAlmanaxDrawerOpen(false);
            setActiveRightTab('quality');
          }}
          className={`right-tab-btn tab-label-ellipsis ${activeRightTab === 'quality' ? 'active' : ''}`}
        >
          <IconZap size={12} />
          <span>{t('tab_quality', 'Qualité')}</span>
        </button>

        <button
          id="tab-btn-screen"
          type="button"
          onClick={() => {
            setAlmanaxDrawerOpen(false);
            setActiveRightTab('screen');
          }}
          className={`right-tab-btn tab-label-ellipsis ${activeRightTab === 'screen' ? 'active' : ''}`}
        >
          <IconMonitor size={12} />
          <span>{t('tab_screen', 'Format')}</span>
        </button>

        <button
          id="tab-btn-maintenance"
          type="button"
          onClick={() => {
            setAlmanaxDrawerOpen(false);
            setActiveRightTab('maintenance');
          }}
          className={`right-tab-btn tab-label-ellipsis ${activeRightTab === 'maintenance' ? 'active' : ''}`}
        >
          <IconSliders size={12} />
          <span>{t('tab_maintenance', 'Système')}</span>
        </button>

        <button
          id="tab-btn-almanax"
          type="button"
          onClick={handleOpenAlmanaxTabAndDrawer}
          className={`right-tab-btn tab-label-ellipsis ${activeRightTab === 'almanax' ? 'active' : ''}`}
          title="Ouvrir l'Almanax et les offrandes"
        >
          <IconCalendar size={12} />
          <span>{t('tab_almanax', 'Almanax')}</span>
        </button>

        <button
          id="tab-btn-daily"
          type="button"
          onClick={() => {
            setAlmanaxDrawerOpen(false);
            setActiveRightTab('daily');
          }}
          className={`right-tab-btn tab-label-ellipsis ${activeRightTab === 'daily' ? 'active' : ''}`}
        >
          <IconCheckSquare size={12} />
          <span>{t('tab_daily', 'Tâches')}</span>
        </button>
      </nav>

      {/* Active Tab Content */}
      <div className="flex-1 overflow-y-auto p-3 flex flex-col gap-3">
        {activeRightTab === 'quality' && (
          <div className="flex flex-col gap-3">
            <div>
              <div className="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-1.5">
                {t('codec_header', 'Codec Vidéo')}
              </div>
              <div className="grid grid-cols-2 gap-2">
                <button
                  id="codec-h264"
                  type="button"
                  onClick={() => selectCodec('h264')}
                  className={`p-2.5 rounded-lg border text-left cursor-pointer transition-colors ${
                    videoCodec === 'h264'
                      ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
                      : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)]'
                  }`}
                >
                  <div className="text-[13px] font-semibold text-[var(--text-primary)]">
                    H.264 (AVC)
                  </div>
                  <div className="text-[11px] text-[var(--text-secondary)] mt-0.5">
                    {t('sub_codec_h264', 'Latence Zéro (Recommandé)')}
                  </div>
                </button>

                <button
                  id="codec-h265"
                  type="button"
                  onClick={() => selectCodec('h265')}
                  className={`p-2.5 rounded-lg border text-left cursor-pointer transition-colors ${
                    videoCodec === 'h265'
                      ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
                      : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)]'
                  }`}
                >
                  <div className="text-[13px] font-semibold text-[var(--text-primary)]">
                    H.265 (HEVC)
                  </div>
                  <div className="text-[11px] text-[var(--text-secondary)] mt-0.5">
                    {t('sub_codec_h265', 'Haute Compression')}
                  </div>
                </button>
              </div>
            </div>

            <div>
              <div className="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-1.5">
                {t('fluidity_header', 'Profils de Fluidité')}
              </div>
              <div className="flex flex-col gap-1.5">
                {(
                  [
                    {
                      id: 'eco' as QualityPresetId,
                      title: t('title_preset_eco', 'Mode Éco'),
                      desc: `30 FPS · ${bitrateMbpsFor('eco', displayMode)} Mbps · ${activeCodecText}`,
                    },
                    {
                      id: 'balanced' as QualityPresetId,
                      title: t('title_preset_balanced', 'Équilibré'),
                      desc: `45 FPS · ${bitrateMbpsFor('balanced', displayMode)} Mbps · ${activeCodecText}`,
                    },
                    {
                      id: 'perf' as QualityPresetId,
                      title: t('title_preset_perf', 'Performance'),
                      desc: `60 FPS · ${bitrateMbpsFor('perf', displayMode)} Mbps · ${activeCodecText} · ${t('zero_latency', 'Zéro Latence (0ms)')}`,
                    },
                    {
                      id: 'ultra' as QualityPresetId,
                      title: t('title_preset_ultra', '120 FPS'),
                      desc: `120 FPS · ${bitrateMbpsFor('ultra', displayMode)} Mbps · ${activeCodecText} · ${t('screens_120hz', 'Écrans 120Hz / 144Hz')}`,
                    },
                  ] as const
                ).map((item) => {
                  const active = qualityPreset === item.id;
                  return (
                    <button
                      key={item.id}
                      type="button"
                      onClick={() => selectPreset(item.id)}
                      className={`p-2.5 rounded-lg border text-left cursor-pointer transition-colors flex items-center justify-between gap-2 ${
                        active
                          ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
                          : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)]'
                      }`}
                    >
                      <div className="min-w-0">
                        <div className="text-[13px] font-semibold text-[var(--text-primary)]">
                          {item.title}
                        </div>
                        <div className="text-[11px] text-[var(--text-secondary)] mt-0.5">
                          {item.desc}
                        </div>
                      </div>
                      {active && (
                        <span className="w-2 h-2 rounded-full bg-[var(--accent)] shrink-0" />
                      )}
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
        )}

        {activeRightTab === 'screen' && (
          <div className="flex flex-col gap-3">
            <div>
              <div className="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-1.5">
                {t('format_header', 'Format & Résolution')}
              </div>
              <div className="grid grid-cols-2 gap-2">
                {(
                  [
                    {
                      id: 'tablet2k' as DisplayModeId,
                      cls: 'mode-tablet2k',
                      label: t('mode_tablet2k', 'Tablette 2K'),
                      sub: t('sub_mode_tablet2k', 'Tab Haut de Gamme'),
                    },
                    {
                      id: 'tablet1080p' as DisplayModeId,
                      cls: 'mode-tablet1080p',
                      label: t('mode_tablet1080p', 'Tablette 1080p'),
                      sub: t('sub_mode_tablet1080p', 'Standard Recommandé'),
                    },
                    {
                      id: 'phone900p' as DisplayModeId,
                      cls: 'mode-phone900p',
                      label: t('mode_phone900p', 'Format 900p'),
                      sub: t('sub_mode_phone900p', 'Idéal Multi-Comptes'),
                    },
                    {
                      id: 'phone720p' as DisplayModeId,
                      cls: 'mode-phone720p',
                      label: t('mode_phone720p', 'Compact 720p'),
                      sub: t('sub_mode_phone720p', 'Basse Conso / Petits Appareils'),
                    },
                  ] as const
                ).map((mode) => {
                  const active = displayMode === mode.id;
                  return (
                    <button
                      key={mode.id}
                      type="button"
                      onClick={() => selectDisplayMode(mode.id)}
                      className={`${mode.cls} p-2.5 rounded-lg border text-left cursor-pointer transition-colors ${
                        active
                          ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
                          : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)]'
                      }`}
                    >
                      <div className="text-[13px] font-semibold text-[var(--text-primary)]">
                        {mode.label}
                      </div>
                      <div className="text-[11px] text-[var(--text-secondary)] mt-0.5">
                        {mode.sub}
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-2.5 flex flex-col gap-2">
              <div className="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                {t('zoom_header', "Angle d'Affichage En Jeu")}
              </div>
              <div className="grid grid-cols-3 gap-1.5">
                {(
                  [
                    { id: 'wide_black_bars' as CameraZoomId, label: t('zoom_wide', 'Éloigné'), hint: t('zoom_wide_hint', 'Grand angle') },
                    { id: 'normal' as CameraZoomId, label: t('zoom_normal', 'Standard'), hint: t('zoom_normal_hint', 'Équilibré') },
                    { id: 'close' as CameraZoomId, label: t('zoom_close', 'Rapproché'), hint: t('zoom_close_hint', 'Gros plan') },
                  ] as const
                ).map((opt) => {
                  const active = cameraZoom === opt.id;
                  return (
                    <button
                      key={opt.id}
                      type="button"
                      onClick={() => setCameraZoom(opt.id)}
                      className={`py-2 px-2 rounded-md border text-center cursor-pointer transition-colors ${
                        active
                          ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                          : 'bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
                      }`}
                    >
                      <div className="text-[12px] font-semibold">{opt.label}</div>
                      <div className="text-[11px] text-[var(--text-muted)]">{opt.hint}</div>
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="flex flex-col gap-2">
              <div className="flex items-center justify-between">
                <span className="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                  {t('persistence_header', 'Mémorisation des Fenêtres')}
                </span>
                <span
                  id="persistence-header-status"
                  className="text-[11px] text-[var(--accent)] font-medium"
                >
                  {isLayoutPersistent
                    ? t('persistence_on', 'Mémorisation active')
                    : t('persistence_off', 'Désactivée')}
                </span>
              </div>

              <PillSwitchRow
                id="btn-toggle-persistence"
                label={t('persistence_title', 'Mémoriser taille & position').replace(/^🔘\s*/, '')}
                sublabel={t('persistence_sub', 'Restaure exactement taille et position de chaque compte')}
                checked={isLayoutPersistent}
                onToggle={toggleLayoutPersistence}
                badgeId="persistence-toggle-badge"
              />

              <PillSwitchRow
                id="btn-toggle-auto-maximize"
                label={t('auto_max_title', 'Agrandir automatiquement').replace(/^⛶\s*/, '')}
                sublabel={t('auto_max_sub', "Ajuste le cadre à l'écran lors de l'ouverture")}
                checked={isAutoMaximize}
                onToggle={toggleAutoMaximize}
                badgeId="auto-max-badge"
              />

              <PillSwitchRow
                id="btn-toggle-auto-tile-after-launch"
                label="Grille auto au lancement"
                sublabel="Dispose automatiquement les comptes en grille après ouverture"
                checked={isAutoTileAfterLaunch}
                onToggle={toggleAutoTileAfterLaunch}
              />

              <div className="grid grid-cols-3 gap-1.5 pt-1">
                <button
                  id="btn-auto-tile-grid"
                  type="button"
                  onClick={() => tileWindows('grid')}
                  className="py-2 px-2 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] flex items-center justify-center gap-1 cursor-pointer"
                >
                  <IconGrid size={12} />
                  <span>{t('tile_grid_btn', 'Grille')}</span>
                </button>
                <button
                  id="btn-auto-tile-focus"
                  type="button"
                  onClick={() => tileWindows('focus')}
                  className="py-2 px-2 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] flex items-center justify-center gap-1 cursor-pointer"
                >
                  <IconFocusLayout size={12} />
                  <span>{t('tile_focus_btn', 'Focus')}</span>
                </button>
                <button
                  id="btn-reset-placements"
                  type="button"
                  onClick={resetPlacements}
                  className="py-2 px-2 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
                >
                  {t('reset_short_btn', 'Réinit.')}
                </button>
              </div>
            </div>
          </div>
        )}

        {activeRightTab === 'maintenance' && (
          <div className="flex flex-col gap-2.5">
            <div
              id="mouse-hint-box"
              style={mouseInfo?.is_connected ? undefined : { display: 'none' }}
              aria-hidden={!mouseInfo?.is_connected}
              className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-2.5 flex items-center justify-between gap-2 text-[11.5px]"
            >
              <div className="min-w-0">
                <div className="font-semibold text-[var(--text-primary)] truncate">
                  🖱️ {mouseInfo?.name || 'Souris détectée'}
                </div>
                <div className="text-[11px] text-[var(--text-muted)]">
                  {mouseInfo?.has_side_buttons
                    ? 'Boutons latéraux (Avant/Arrière) actifs pour naviguer entre comptes'
                    : 'Navigation clavier (² / F1-F8) active'}
                </div>
              </div>
              <span className="px-1.5 py-0.5 rounded bg-[var(--accent-muted)] text-[var(--accent)] text-[10.5px] font-semibold shrink-0">
                {mouseInfo?.has_side_buttons ? 'XButton OK' : 'Active'}
              </span>
            </div>

            {/* Captures & Enregistrement Vidéo */}
            <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-2.5 flex flex-col gap-2">
              <div className="flex items-center justify-between">
                <span className="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                  {t('capture_hdr', 'Capture & Vidéo')}
                </span>
                <button
                  type="button"
                  onClick={chooseCaptureDir}
                  className="text-[11px] text-[var(--accent)] hover:underline cursor-pointer bg-transparent border-0 p-0"
                >
                  {t('choose_folder_btn', 'Choisir dossier')}
                </button>
              </div>
              <div className="flex items-center gap-1.5 text-[11px] text-[var(--text-secondary)] bg-[var(--bg-inset)] border border-[var(--border-subtle)] rounded px-2 py-1.5">
                <IconFolder size={12} />
                <span className="truncate flex-1" title={captureStatus.capture_dir}>
                  {captureStatus.capture_dir || t('capture_default_dir', 'Demandé au premier enregistrement')}
                </span>
                {captureStatus.capture_dir && (
                  <button
                    type="button"
                    onClick={openCaptureDir}
                    className="text-[11px] text-[var(--accent)] cursor-pointer bg-transparent border-0 p-0 shrink-0"
                  >
                    {t('open_short_btn', 'Ouvrir')}
                  </button>
                )}
              </div>
              <div className="grid grid-cols-2 gap-1.5">
                <button
                  type="button"
                  onClick={() => takeScreenshot(undefined, false)}
                  className="py-1.5 px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] flex items-center justify-center gap-1.5 cursor-pointer"
                >
                  <IconCamera size={12} className="text-[var(--accent)]" />
                  <span>{t('capture_png_btn', 'Capture PNG')}</span>
                </button>
                <button
                  type="button"
                  onClick={() => toggleRecording(false)}
                  className={`py-1.5 px-2.5 rounded-md text-[12px] font-medium border flex items-center justify-center gap-1.5 cursor-pointer ${
                    captureStatus.is_recording
                      ? 'bg-red-500/15 border-red-500/50 text-red-300'
                      : 'bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-primary)]'
                  }`}
                >
                  <IconVideo size={12} className="text-[var(--accent)]" />
                  <span>
                    {captureStatus.is_recording
                      ? t('capture_rec_stop_btn', 'Arrêter REC')
                      : t('capture_rec_btn', 'Enregistrer')}
                  </span>
                </button>
              </div>
            </div>

            <div className="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
              {t('screen_orient_hdr', 'Écran & Orientation')}
            </div>

            <PillSwitchRow
              id="btn-toggle-auto-rotation"
              label={t('auto_rot_label', 'Rotation automatique')}
              checked={isAutoRotation}
              onToggle={toggleAutoRotation}
            />

            <div className="grid grid-cols-2 gap-2">
              <button
                id="btn-rotate-landscape"
                type="button"
                onClick={() => rotateScreen(1)}
                className="py-2 px-2.5 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
              >
                {t('rot_landscape', 'Paysage (16:9)')}
              </button>
              <button
                id="btn-rotate-portrait"
                type="button"
                onClick={() => rotateScreen(0)}
                className="py-2 px-2.5 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
              >
                {t('rot_portrait', 'Portrait (9:16)')}
              </button>
            </div>

            <div className="flex items-center justify-between pt-1">
              <span className="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                {t('header_power_hardware', 'Énergie & Matériel')}
              </span>
              <button
                id="btn-comfort-session"
                type="button"
                onClick={activateComfortMode}
                className="px-2 py-0.5 rounded text-[10.5px] font-semibold bg-[var(--accent-muted)] hover:opacity-90 border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer transition-opacity"
                title={t('comfort_session_title', 'Active en 1 clic : Écran tablette OFF + Charge limitée 80% + Éco FPS arrière-plan')}
              >
                {t('comfort_session_btn', 'Confort Session')}
              </button>
            </div>

            <PillSwitchRow
              id="btn-screen-toggle"
              label={t('screen_off_label', 'Éteindre dalle tablette (Alt+O)')}
              sublabel={t('screen_off_sub', "Éteint l'écran physique pendant le jeu PC")}
              checked={isScreenOff}
              onToggle={toggleTabletScreen}
            />

            <PillSwitchRow
              id="btn-battery-protect"
              label={t('battery_protect_label', 'Bypass USB 80%')}
              sublabel={t('battery_protect_sub', 'Limite la chauffe USB lors des longues sessions')}
              checked={isBatteryProtected}
              onToggle={toggleBatteryProtect}
            />

            <PillSwitchRow
              id="btn-toggle-physical-keyboard"
              label={t('phys_kbd_label', 'Clavier physique UHID')}
              sublabel={t('uhid_sub', 'Saisie directe sans clavier virtuel Android')}
              checked={isPhysicalKeyboard}
              onToggle={togglePhysicalKeyboard}
              badgeId="physical-keyboard-badge"
            />

            <PillSwitchRow
              id="btn-toggle-fps-throttling"
              label={t('fps_throttle_label', 'Éco arrière-plan')}
              sublabel={t('fps_throttle_sub', 'Réduit la charge des comptes inactifs')}
              checked={isFpsThrottling}
              onToggle={toggleFpsThrottling}
            />

            <PillSwitchRow
              id="btn-mute"
              label={t('label_mute', 'Couper le son tablette').replace(/^🔇\s*/, '')}
              checked={isMuted}
              onToggle={toggleMute}
            />

            <div className="grid grid-cols-2 gap-2 pt-0.5">
              <button
                id="btn-mirror-maint"
                type="button"
                onClick={toggleMirror}
                style={isMirrorActive ? { borderColor: '#EF4444' } : undefined}
                className={`btn-mirror ${
                  isMirrorActive ? 'active' : ''
                } py-2 px-2.5 rounded-lg text-[12px] font-medium flex items-center justify-center gap-1.5 cursor-pointer`}
              >
                <IconMonitor size={13} />
                <span>
                  {isMirrorActive
                    ? t('btn_stop_mirror_label', 'Arrêter Miroir')
                    : t('btn_mirror_hub', 'Miroir Appareil').replace(/^📱\s*/, '')}
                </span>
              </button>

              <button
                id="btn-power-button"
                type="button"
                onClick={triggerPowerButton}
                className="py-2 px-2.5 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer text-left"
              >
                <div>{t('btn_power_short', 'Bouton Power')}</div>
                <div className="text-[11px] text-[var(--text-secondary)]">
                  {t('btn_power_state', 'Allumer / Veille')}
                </div>
              </button>
            </div>

            <div className="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)] pt-1">
              {t('diag_backup_hdr', 'Diagnostic & Sauvegarde')}
            </div>

            <div className="grid grid-cols-2 gap-2">
              <button
                type="button"
                onClick={runHardwareDiagnostic}
                className="py-2 px-2.5 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-strong)] text-[var(--accent)] flex items-center justify-center gap-1.5 cursor-pointer"
              >
                <IconActivity size={12} />
                <span>{t('btn_diag_1click', 'Diagnostic 1-clic')}</span>
              </button>

              <button
                type="button"
                onClick={() => openModal('usb-guide')}
                className="py-2 px-2.5 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] flex items-center justify-center gap-1.5 cursor-pointer"
              >
                <IconBook size={12} />
                <span>{t('btn_usb_tuto', 'Tuto Débogage USB')}</span>
              </button>

              <button
                id="btn-purge-cache"
                type="button"
                onClick={triggerPurgeCache}
                className="py-2 px-2.5 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
              >
                {t('label_purge_cache', 'Vider le Cache').replace(/^🧹\s*/, '')}
              </button>

              <button
                id="btn-reset-adb"
                type="button"
                onClick={triggerResetAdb}
                className="py-2 px-2.5 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
              >
                {t('label_reset_adb', 'Redétecter USB').replace(/^🔄\s*/, '')}
              </button>

              <button
                type="button"
                onClick={exportConfig}
                className="py-2 px-2.5 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center justify-center gap-1.5 cursor-pointer"
              >
                <IconDownload size={12} />
                <span>{t('btn_export_cfg', 'Exporter Config')}</span>
              </button>

              <button
                type="button"
                onClick={importConfig}
                className="py-2 px-2.5 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center justify-center gap-1.5 cursor-pointer"
              >
                <IconUpload size={12} />
                <span>{t('btn_import_cfg', 'Importer Config')}</span>
              </button>
            </div>

            <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-2.5 flex flex-col gap-2">
              <div className="flex items-center justify-between">
                <span className="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                  {t('slots_direct_title', 'Accès Direct Comptes')}
                </span>
                <span className="text-[11px] text-[var(--text-secondary)]">
                  {t('slots_direct_hint', 'Cliquer pour changer')}
                </span>
              </div>

              <div className="flex items-center justify-between bg-[var(--bg-inset)] border border-[var(--border-subtle)] rounded px-2.5 py-2">
                <div>
                  <div className="text-[12px] font-medium text-[var(--text-primary)]">
                    {t('cycle_label', 'Défilement Comptes')}
                  </div>
                  <div className="text-[11px] text-[var(--text-secondary)]">
                    {t('cycle_sub', 'Shift+Touche = inverse')}
                  </div>
                </div>
                <button
                  id="btn-rebind-cycle"
                  type="button"
                  onClick={startRebindCycle}
                  className="px-2.5 py-1 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[12px] font-mono font-semibold text-[var(--accent)] cursor-pointer"
                >
                  <span id="cycle-hotkey-display">
                    {rebindingCycle ? t('press_key_prompt', 'Appuyez...') : cycleHotkey}
                  </span>
                </button>
              </div>

              <div className="grid grid-cols-4 gap-1.5">
                {[1, 2, 3, 4, 5, 6, 7, 8].map((slot) => (
                  <button
                    key={slot}
                    id={`slot-card-${slot}`}
                    type="button"
                    onClick={() => startRebindSlot(slot)}
                    className="py-1.5 px-1 rounded bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] flex flex-col items-center cursor-pointer"
                  >
                    <span className="text-[11px] text-[var(--text-muted)]">C{slot}</span>
                    <span
                      id={`slot-${slot}-key-display`}
                      className="text-[12px] font-mono font-semibold text-[var(--text-primary)]"
                    >
                      {rebindingSlot === slot ? '...' : slotHotkeys[slot] || `F${slot}`}
                    </span>
                  </button>
                ))}
              </div>
            </div>
          </div>
        )}

        {activeRightTab === 'almanax' && (
          <div id="right-tab-almanax" className="flex flex-col gap-2.5">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                {t('almanax_title_hdr', 'Offrandes Almanax')}
              </span>
              <div className="flex items-center gap-1.5">
                <button
                  id="btn-refresh-almanax"
                  type="button"
                  onClick={() => loadAlmanaxData(true)}
                  className="px-2 py-1 rounded text-[11px] bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
                >
                  {t('btn_refresh_devices', 'Actualiser').replace(/^🔄\s*/, '')}
                </button>
                <button
                  type="button"
                  onClick={() => setAlmanaxDrawerOpen(true)}
                  className="px-2 py-1 rounded text-[11px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer"
                >
                  {t('open_drawer_btn', 'Ouvrir volet')}
                </button>
              </div>
            </div>

            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center bg-[var(--bg-inset)] border border-[var(--border-subtle)] rounded-md p-0.5">
                <button
                  type="button"
                  onClick={() => setAlmanaxMultiplier(1)}
                  className={`px-2 py-0.5 rounded text-[11px] font-semibold cursor-pointer ${
                    almanaxMultiplier === 1
                      ? 'bg-[var(--bg-card)] text-[var(--accent)] border border-[var(--border-subtle)]'
                      : 'text-[var(--text-muted)]'
                  }`}
                >
                  {t('almanax_1p', '1 Perso')}
                </button>
                <button
                  type="button"
                  onClick={() => setAlmanaxMultiplier(almanaxTeamScale === 1 ? 4 : almanaxTeamScale)}
                  className={`px-2 py-0.5 rounded text-[11px] font-semibold cursor-pointer ${
                    almanaxMultiplier > 1
                      ? 'bg-[var(--bg-card)] text-[var(--accent)] border border-[var(--border-subtle)]'
                      : 'text-[var(--text-muted)]'
                  }`}
                >
                  Team x{almanaxTeamScale === 1 ? 4 : almanaxTeamScale}
                </button>
              </div>
              <button
                type="button"
                onClick={() => checkAlmanaxForTeam(almanaxTeamScale)}
                className={`px-2 py-0.5 rounded text-[11px] font-medium border cursor-pointer ${
                  allTeamAlmanaxDone
                    ? 'bg-emerald-500/15 border-emerald-500/45 text-emerald-300'
                    : 'bg-[var(--bg-card)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
                }`}
              >
                {allTeamAlmanaxDone ? t('almanax_done_btn', '✓ Fait') : t('almanax_mark_done', 'Fait ?')}
              </button>
            </div>

            {todayAlmanax ? (
              <button
                id="almanax-today-card"
                type="button"
                onClick={() => openAlmanaxDetailModal(todayAlmanax)}
                className="rounded-xl bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] p-3 text-left flex items-center gap-3 cursor-pointer"
              >
                <img
                  id="almanax-today-img"
                  src={todayAlmanax.item_icon_url}
                  alt={todayAlmanax.item_name}
                  className="w-11 h-11 rounded-lg bg-[var(--bg-inset)] p-1 object-contain border border-[var(--border-subtle)] shrink-0"
                />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center justify-between gap-1.5">
                    <div className="text-[11px] font-semibold text-[var(--accent)] truncate">
                      {todayAlmanax.day_label || "Aujourd'hui"} · {todayAlmanax.meryde_name}
                    </div>
                    {classifyAlmanaxBonus(todayAlmanax.bonus_title, todayAlmanax.bonus_desc) && (
                      <span className="px-1.5 rounded text-[9.5px] font-semibold bg-emerald-500/15 border border-emerald-500/35 text-emerald-300 shrink-0">
                        {
                          classifyAlmanaxBonus(todayAlmanax.bonus_title, todayAlmanax.bonus_desc)
                            ?.badge
                        }
                      </span>
                    )}
                  </div>
                  <div className="text-[13px] font-semibold text-[var(--text-primary)] truncate">
                    <span id="almanax-today-qty" className="tabular-nums">
                      {todayAlmanax.item_quantity * almanaxMultiplier}x{' '}
                    </span>
                    <span id="almanax-today-item">{todayAlmanax.item_name}</span>
                  </div>
                  <div className="text-[11px] text-[var(--text-muted)] truncate mt-0.5">
                    {todayAlmanax.bonus_title}
                  </div>
                </div>
              </button>
            ) : (
              <div
                id="almanax-today-card"
                className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-4 text-center flex flex-col items-center gap-2 text-[12px] text-[var(--text-muted)]"
              >
                <img id="almanax-today-img" alt="" className="hidden" />
                <span id="almanax-today-qty" className="hidden" />
                <span id="almanax-today-item">
                  {almanaxTabTimedOut
                    ? t('almanax_offline_msg', 'Impossible de charger les offrandes Almanax (hors ligne ou site indisponible).')
                    : t('almanax_loading_short', "Chargement de l'Almanax...")}
                </span>
                {almanaxTabTimedOut && (
                  <button
                    type="button"
                    onClick={() => {
                      setAlmanaxTabTimedOut(false);
                      loadAlmanaxData(true);
                    }}
                    className="px-3 py-1 rounded-md text-[11.5px] font-semibold bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer"
                  >
                    {t('retry_btn', 'Réessayer')}
                  </button>
                )}
              </div>
            )}

            <div id="almanax-forecast-container" className="flex flex-col gap-1.5">
              {almanaxDays.slice(1).map((day) => {
                const highlight = classifyAlmanaxBonus(day.bonus_title, day.bonus_desc);
                return (
                  <button
                    key={day.date}
                    type="button"
                    onClick={() => openAlmanaxDetailModal(day)}
                    className="rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] p-2 flex items-center gap-2.5 text-left cursor-pointer"
                  >
                    <img
                      src={day.item_icon_url}
                      alt={day.item_name}
                      className="w-8 h-8 rounded bg-[var(--bg-inset)] p-0.5 object-contain shrink-0"
                    />
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-1">
                        <span className="text-[12px] font-semibold text-[var(--text-primary)] truncate">
                          {day.item_quantity * almanaxMultiplier}x {day.item_name}
                        </span>
                        {highlight && (
                          <span className="px-1 rounded text-[9.5px] font-semibold bg-emerald-500/15 border border-emerald-500/35 text-emerald-300 shrink-0">
                            {highlight.badge}
                          </span>
                        )}
                      </div>
                      <div className="text-[11px] text-[var(--text-muted)] truncate">
                        {day.day_label} · {day.bonus_title}
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>
          </div>
        )}

        {activeRightTab === 'daily' && <DailyTasksTab />}
      </div>
    </aside>
  );
};
