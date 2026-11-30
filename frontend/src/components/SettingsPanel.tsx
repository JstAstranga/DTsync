import React, { useState } from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync, type CameraZoomId } from '../hooks/useDtsyncIpc';
import { DailyTasksTab } from './DailyTasksTab';
import { classifyAlmanaxBonus } from '../types/dtsync';
import {
  IconActivity,
  IconBook,
  IconCalendar,
  IconCheckSquare,
  IconDownload,
  IconFocusLayout,
  IconGrid,
  IconMonitor,
  IconSliders,
  IconUpload,
  IconZap,
} from './Icons';
import type { AudioFocusMode, DisplayModeId, QualityPresetId, RightTabId } from '../types/dtsync';

const ALMANAX_FILTER_TAGS = [
  'Tous',
  'XP',
  'Drop',
  'Économie',
  'Alchimiste',
  'Paysan',
  'Chasseur',
  'Mineur',
  'Bûcheron',
  'Pêcheur',
  'Forgeron',
  'Tailleur',
  'Cordonnier',
  'Bijoutier',
  'Bricoleur',
] as const;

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

interface HelpTipProps {
  id: string;
  text: string;
  openId: string | null;
  onToggle: (id: string) => void;
}

const HelpTip: React.FC<HelpTipProps> = ({ id, text, openId, onToggle }) => {
  const isOpen = openId === id;
  return (
    <button
      id={`help-tip-${id}`}
      type="button"
      title={text}
      aria-label={text}
      aria-expanded={isOpen}
      onClick={(e) => {
        e.stopPropagation();
        onToggle(id);
      }}
      className={`inline-flex items-center justify-center w-4 h-4 rounded-full text-[10px] font-bold border shrink-0 cursor-pointer transition-colors ${
        isOpen
          ? 'bg-[var(--accent)] text-[var(--cta-text)] border-[var(--accent)]'
          : 'bg-[var(--bg-inset)] text-[var(--text-muted)] hover:text-[var(--text-primary)] border-[var(--border-subtle)]'
      }`}
    >
      ?
    </button>
  );
};

interface PillSwitchRowProps {
  id: string;
  label: string;
  sublabel?: string;
  checked: boolean;
  onToggle: () => void;
  badgeId?: string;
  badgeText?: string;
  helpId?: string;
  helpText?: string;
  openHelpId?: string | null;
  onToggleHelp?: (id: string) => void;
}

const PillSwitchRow: React.FC<PillSwitchRowProps> = ({
  id,
  label,
  sublabel,
  checked,
  onToggle,
  badgeId,
  badgeText,
  helpId,
  helpText,
  openHelpId,
  onToggleHelp,
}) => (
  <div className="flex flex-col gap-1">
    <div className="switch-row w-full">
      <button
        id={id}
        type="button"
        role="switch"
        aria-checked={checked}
        onClick={onToggle}
        className="min-w-0 flex-1 flex items-center justify-between gap-3 text-left bg-transparent border-0 p-0 cursor-pointer"
      >
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-1.5">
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
      {helpId && helpText && onToggleHelp && (
        <HelpTip id={helpId} text={helpText} openId={openHelpId ?? null} onToggle={onToggleHelp} />
      )}
    </div>
    {helpId && helpText && openHelpId === helpId && (
      <div
        id={`help-box-${helpId}`}
        className="px-2.5 py-1.5 rounded-md bg-[var(--bg-inset)] border border-[var(--accent-border)] text-[11px] text-[var(--text-secondary)] leading-snug"
      >
        {helpText}
      </div>
    )}
  </div>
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
    deviceMirrorStates,
    deviceSourceFilter,
    toggleMirror,
    toggleDeviceMirror,
    triggerPowerButton,
    triggerPurgeCache,
    triggerResetAdb,
    cycleHotkey,
    slotHotkeys,
    rebindingCycle,
    rebindingSlot,
    startRebindCycle,
    startRebindSlot,
    runHardwareDiagnostic,
    exportConfig,
    importConfig,
    activateComfortMode,
    audioFocusMode,
    setAudioFocusMode,
    audioDuckLevel,
    setAudioDuckLevel,
    mirrorAudioDup,
    toggleMirrorAudioDup,
    lowLatencyIdr,
    toggleLowLatencyIdr,
    autoUsbWifiCodec,
    toggleAutoUsbWifiCodec,
    minimizeToTray,
    toggleMinimizeToTray,
    renderDriverD3d11,
    toggleRenderDriverD3d11,
    win11ColoredBorders,
    toggleWin11ColoredBorders,
    keepGameOnClose,
    toggleKeepGameOnClose,
    mirrorCrop,
    setMirrorCrop,
    mirrorOrientation,
    setMirrorOrientation,
    gamepadUhid,
    toggleGamepadUhid,
  } = useDtsync();

  const [selectedPresetName, setSelectedPresetName] = useState('');
  const [almanaxTabTimedOut, setAlmanaxTabTimedOut] = useState(false);
  const [almanaxRange, setAlmanaxRange] = useState<7 | 30>(30);
  const [almanaxTagFilter, setAlmanaxTagFilter] = useState<string>('Tous');
  const [almanaxQuery, setAlmanaxQuery] = useState('');
  const [openHelpId, setOpenHelpId] = useState<string | null>(null);
  const toggleHelpTip = (id: string) => setOpenHelpId((prev) => (prev === id ? null : id));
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
  const activeCodecText =
    videoCodec === 'av1' ? 'AV1' : videoCodec === 'h265' ? 'H.265' : 'H.264';
  const filteredForecastDays = React.useMemo(() => {
    const q = almanaxQuery.trim().toLowerCase();
    return almanaxDays.slice(1, 1 + almanaxRange).filter((day) => {
      if (almanaxTagFilter !== 'Tous') {
        const hay = `${day.bonus_title} ${day.bonus_desc}`.toLowerCase();
        const hasTag = (day.tags || []).includes(almanaxTagFilter);
        if (!hasTag && !hay.includes(almanaxTagFilter.toLowerCase())) return false;
      }
      if (q) {
        const text = `${day.item_name} ${day.bonus_title} ${day.bonus_desc} ${(day.tags || []).join(' ')}`.toLowerCase();
        if (!text.includes(q)) return false;
      }
      return true;
    });
  }, [almanaxDays, almanaxRange, almanaxTagFilter, almanaxQuery]);
  const isUserCustomPreset = Boolean(selectedPresetName && customPresets[selectedPresetName]);

  React.useEffect(() => {
    if (activeRightTab !== 'almanax' || almanaxDays.length > 0) {
      setAlmanaxTabTimedOut(false);
      return;
    }
    const timer = window.setTimeout(() => setAlmanaxTabTimedOut(true), 6000);
    return () => window.clearTimeout(timer);
  }, [activeRightTab, almanaxDays.length]);

  const handleOpenAlmanaxTab = () => {
    setActiveRightTab('almanax');
    loadAlmanaxData(false);
  };

  const tabOrder: RightTabId[] = ['quality', 'screen', 'maintenance', 'almanax', 'daily'];
  const handleTabKeyDown = (e: React.KeyboardEvent, currentTab: RightTabId) => {
    const idx = tabOrder.indexOf(currentTab);
    if (idx === -1) return;
    let nextIdx: number | null = null;
    if (e.key === 'ArrowRight') nextIdx = (idx + 1) % tabOrder.length;
    else if (e.key === 'ArrowLeft') nextIdx = (idx - 1 + tabOrder.length) % tabOrder.length;
    else if (e.key === 'Home') nextIdx = 0;
    else if (e.key === 'End') nextIdx = tabOrder.length - 1;
    if (nextIdx === null) return;
    e.preventDefault();
    const nextTab = tabOrder[nextIdx];
    setAlmanaxDrawerOpen(false);
    setActiveRightTab(nextTab);
    if (nextTab === 'almanax') loadAlmanaxData(false);
    const idMap: Record<RightTabId, string> = {
      quality: 'tab-btn-quality',
      screen: 'tab-btn-screen',
      maintenance: 'tab-btn-maintenance',
      almanax: 'tab-btn-almanax',
      daily: 'tab-btn-daily',
    };
    document.getElementById(idMap[nextTab])?.focus();
  };

  const maintMirrorTarget =
    !applyAllDevices && targetDeviceSerial
      ? targetDeviceSerial
      : deviceSourceFilter !== 'all'
        ? deviceSourceFilter
        : '';
  const isMaintMirrorActive = maintMirrorTarget
    ? Boolean(deviceMirrorStates[maintMirrorTarget])
    : isMirrorActive;

  return (
    <aside className="w-[292px] xl:w-[360px] shrink-0 bg-[var(--bg-panel)] border-l border-[var(--border-subtle)] flex flex-col min-h-0">
      {/* Top Target Device & Preset Picker */}
      <div className="p-2.5 border-b border-[var(--border-subtle)] flex flex-col gap-2 shrink-0">
        <div className="flex items-center gap-2">
          <select
            id="select-target-device"
            value={applyAllDevices ? '' : targetDeviceSerial}
            disabled={applyAllDevices}
            onChange={(e) => setTargetDeviceSerial(e.target.value)}
            aria-label={t('target_all_option', 'Appareil cible')}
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
            aria-label={t('preset_placeholder', 'Profils prédéfinis')}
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

          {isUserCustomPreset ? (
            <button
              id="btn-delete-preset"
              type="button"
              onClick={() => {
                deleteCustomPreset(selectedPresetName);
                setSelectedPresetName('');
              }}
              className="h-8 px-2 rounded-md text-[11px] bg-[var(--bg-card)] hover:border-red-500/40 border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-red-400 cursor-pointer shrink-0"
              title={t('btn_del_team', 'Supprimer ce profil personnalisé')}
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
      <nav className="right-tabs-bar" role="tablist" aria-label="Configuration">
        <button
          id="tab-btn-quality"
          type="button"
          role="tab"
          aria-selected={activeRightTab === 'quality'}
          aria-controls="right-tab-quality"
          tabIndex={activeRightTab === 'quality' ? 0 : -1}
          onKeyDown={(e) => handleTabKeyDown(e, 'quality')}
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
          role="tab"
          aria-selected={activeRightTab === 'screen'}
          aria-controls="right-tab-screen"
          tabIndex={activeRightTab === 'screen' ? 0 : -1}
          onKeyDown={(e) => handleTabKeyDown(e, 'screen')}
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
          role="tab"
          aria-selected={activeRightTab === 'maintenance'}
          aria-controls="right-tab-maintenance"
          tabIndex={activeRightTab === 'maintenance' ? 0 : -1}
          onKeyDown={(e) => handleTabKeyDown(e, 'maintenance')}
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
          role="tab"
          aria-selected={activeRightTab === 'almanax'}
          aria-controls="right-tab-almanax"
          tabIndex={activeRightTab === 'almanax' ? 0 : -1}
          onKeyDown={(e) => handleTabKeyDown(e, 'almanax')}
          onClick={handleOpenAlmanaxTab}
          className={`right-tab-btn tab-label-ellipsis ${activeRightTab === 'almanax' ? 'active' : ''}`}
          title={t('almanax_forecast_sub', "Ouvrir l'Almanax et les offrandes")}
        >
          <IconCalendar size={12} />
          <span>{t('tab_almanax', 'Almanax')}</span>
        </button>

        <button
          id="tab-btn-daily"
          type="button"
          role="tab"
          aria-selected={activeRightTab === 'daily'}
          aria-controls="right-tab-daily"
          tabIndex={activeRightTab === 'daily' ? 0 : -1}
          onKeyDown={(e) => handleTabKeyDown(e, 'daily')}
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
          <div id="right-tab-quality" role="tabpanel" aria-labelledby="tab-btn-quality" className="flex flex-col gap-3">
            <div>
              <div className="text-[11px] font-semibold text-[var(--text-muted)] mb-1.5">
                {t('codec_header', 'Codec Vidéo')}
              </div>
              <div className="grid grid-cols-3 gap-1.5">
                <div className="relative">
                  <button
                    id="codec-h264"
                    type="button"
                    onClick={() => {
                      setSelectedPresetName('');
                      selectCodec('h264');
                    }}
                    className={`w-full h-full p-2 pr-7 rounded-lg border text-left cursor-pointer transition-colors ${
                      videoCodec === 'h264'
                        ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
                        : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)]'
                    }`}
                  >
                    <div className="text-[12px] font-semibold text-[var(--text-primary)] truncate">
                      H.264 (AVC)
                    </div>
                    <div className="text-[10.5px] font-medium text-[var(--accent)] mt-0.5 leading-tight">
                      {t('codec_hint_usb', 'Idéal en USB')}
                    </div>
                    <div className="text-[10.5px] text-[var(--text-secondary)] leading-tight">
                      {t('sub_codec_h264', 'Latence Zéro (Recommandé)')}
                    </div>
                  </button>
                  <div className="absolute top-2 right-2">
                    <HelpTip
                      id="codec-h264"
                      text={t(
                        'tip_codec_h264',
                        'Standard universel à latence minimale. Le meilleur choix en câble USB ou sur tablette plus ancienne.',
                      )}
                      openId={openHelpId}
                      onToggle={toggleHelpTip}
                    />
                  </div>
                </div>

                <div className="relative">
                  <button
                    id="codec-h265"
                    type="button"
                    onClick={() => {
                      setSelectedPresetName('');
                      selectCodec('h265');
                    }}
                    className={`w-full h-full p-2 pr-7 rounded-lg border text-left cursor-pointer transition-colors ${
                      videoCodec === 'h265'
                        ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
                        : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)]'
                    }`}
                  >
                    <div className="text-[12px] font-semibold text-[var(--text-primary)] truncate">
                      H.265 (HEVC)
                    </div>
                    <div className="text-[10.5px] font-medium text-[var(--accent)] mt-0.5 leading-tight">
                      {t('codec_hint_wifi', 'Optimal Wi-Fi')}
                    </div>
                    <div className="text-[10.5px] text-[var(--text-secondary)] leading-tight">
                      {t('sub_codec_h265', 'Haute Compression')}
                    </div>
                  </button>
                  <div className="absolute top-2 right-2">
                    <HelpTip
                      id="codec-h265"
                      text={t(
                        'tip_codec_h265',
                        'Compresse environ 30 % de plus que H.264 : optimal en Wi-Fi sur tablette moderne pour éviter les ralentissements.',
                      )}
                      openId={openHelpId}
                      onToggle={toggleHelpTip}
                    />
                  </div>
                </div>

                <div className="relative">
                  <button
                    id="codec-av1"
                    type="button"
                    onClick={() => {
                      setSelectedPresetName('');
                      selectCodec('av1');
                    }}
                    className={`w-full h-full p-2 pr-7 rounded-lg border text-left cursor-pointer transition-colors ${
                      videoCodec === 'av1'
                        ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
                        : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)]'
                    }`}
                  >
                    <div className="text-[12px] font-semibold text-[var(--text-primary)] truncate">
                      AV1
                    </div>
                    <div className="text-[10.5px] font-medium text-[var(--accent)] mt-0.5 leading-tight">
                      {t('codec_hint_av1', 'Wi-Fi moderne')}
                    </div>
                    <div className="text-[10.5px] text-[var(--text-secondary)] leading-tight">
                      {t('sub_codec_av1', 'Wi-Fi récent')}
                    </div>
                  </button>
                  <div className="absolute top-2 right-2">
                    <HelpTip
                      id="codec-av1"
                      text={t(
                        'tip_codec_av1',
                        'Le plus léger en débit Wi-Fi, mais exige une tablette et un PC récents compatibles AV1. Sinon utilisez H.265 ou H.264.',
                      )}
                      openId={openHelpId}
                      onToggle={toggleHelpTip}
                    />
                  </div>
                </div>
              </div>
              {(openHelpId === 'codec-h264' ||
                openHelpId === 'codec-h265' ||
                openHelpId === 'codec-av1') && (
                <div
                  id="codec-help-banner"
                  className="mt-1.5 px-2.5 py-1.5 rounded-md bg-[var(--bg-inset)] border border-[var(--accent-border)] text-[11px] text-[var(--text-secondary)] leading-snug"
                >
                  {openHelpId === 'codec-h264'
                    ? t(
                        'tip_codec_h264',
                        'Standard universel à latence minimale. Le meilleur choix en câble USB ou sur tablette plus ancienne.',
                      )
                    : openHelpId === 'codec-h265'
                      ? t(
                          'tip_codec_h265',
                          'Compresse environ 30 % de plus que H.264 : optimal en Wi-Fi sur tablette moderne pour éviter les ralentissements.',
                        )
                      : t(
                          'tip_codec_av1',
                          'Le plus léger en débit Wi-Fi, mais exige une tablette et un PC récents compatibles AV1. Sinon utilisez H.265 ou H.264.',
                        )}
                </div>
              )}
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
                      onClick={() => {
                        setSelectedPresetName('');
                        selectPreset(item.id);
                      }}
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

            <div className="flex flex-col gap-2">
              <PillSwitchRow
                id="btn-toggle-auto-codec"
                label={t('auto_codec_label', 'Profil auto USB / Wi-Fi')}
                sublabel={t(
                  'auto_codec_sub',
                  'H.264 en USB, H.265 + Anti-coupure en Wi-Fi',
                )}
                checked={autoUsbWifiCodec}
                onToggle={toggleAutoUsbWifiCodec}
                helpId="auto-codec"
                helpText={t(
                  'tip_auto_codec',
                  'Bascule automatiquement vers H.264 dès que la tablette est en USB (latence minimale) et vers H.265 + IDR 1s dès qu’elle passe en Wi-Fi.',
                )}
                openHelpId={openHelpId}
                onToggleHelp={toggleHelpTip}
              />

              <PillSwitchRow
                id="btn-toggle-low-latency-idr"
                label={t('low_latency_idr_label', 'Anti-coupure Wi-Fi (IDR 1s)')}
                sublabel={t(
                  'low_latency_idr_sub',
                  'Rattrapage instantané en cas de perte de paquets',
                )}
                checked={lowLatencyIdr}
                onToggle={toggleLowLatencyIdr}
                helpId="low-latency-idr"
                helpText={t(
                  'tip_low_latency_idr',
                  'En Wi-Fi uniquement, envoie une image complète chaque seconde pour éviter les images figées après micro-coupure (ignoré sur câble USB pour une fluidité maximale).',
                )}
                openHelpId={openHelpId}
                onToggleHelp={toggleHelpTip}
              />

              <PillSwitchRow
                id="btn-toggle-render-d3d11"
                label={t('render_d3d11_label', 'Rendu Direct3D')}
                sublabel={t(
                  'render_d3d11_sub',
                  'Accélération vidéo matérielle sous Windows',
                )}
                checked={renderDriverD3d11}
                onToggle={toggleRenderDriverD3d11}
                helpId="render-d3d11"
                helpText={t(
                  'tip_render_d3d11',
                  'Active Direct3D 11 + décodage matériel D3D11VA zéro-copie sous Windows pour une fluidité optimale. Laissez activé sauf écran noir sur ancien PC.',
                )}
                openHelpId={openHelpId}
                onToggleHelp={toggleHelpTip}
              />
            </div>
          </div>
        )}

        {activeRightTab === 'screen' && (
          <div id="right-tab-screen" role="tabpanel" aria-labelledby="tab-btn-screen" className="flex flex-col gap-3">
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
                      onClick={() => {
                        setSelectedPresetName('');
                        selectDisplayMode(mode.id);
                      }}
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
                      onClick={() => {
                        setSelectedPresetName('');
                        setCameraZoom(opt.id);
                      }}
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
                label={t('auto_tile_launch_label', 'Grille auto au lancement')}
                sublabel={t(
                  'auto_tile_launch_sub',
                  'Dispose automatiquement les comptes en grille après ouverture',
                )}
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

              <PillSwitchRow
                id="btn-toggle-win11-borders"
                label={t('win11_borders_label', 'Bordures actives Win11')}
                sublabel={t(
                  'win11_borders_sub',
                  'Colore la bordure du compte actif selon sa classe',
                )}
                checked={win11ColoredBorders}
                onToggle={toggleWin11ColoredBorders}
                helpId="win11-borders"
                helpText={t(
                  'tip_win11_borders',
                  'Sur Windows 11, entoure d’une bordure colorée la fenêtre active (sans effet sur Windows 10).',
                )}
                openHelpId={openHelpId}
                onToggleHelp={toggleHelpTip}
              />

              {/* Miroir Pro Controls */}
              <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-2.5 flex flex-col gap-2">
                <div className="flex items-center justify-between gap-1.5">
                  <span className="text-[11px] font-semibold text-[var(--text-muted)]">
                    {t('mirror_pro_hdr', 'Miroir Pro & Contrôles')}
                  </span>
                  <HelpTip
                    id="mirror-pro"
                    text={t(
                      'tip_mirror_pro',
                      'Verrouille l’orientation, recadre les bandes noires (W:H:X:Y) ou active une manette PC en mode Miroir.',
                    )}
                    openId={openHelpId}
                    onToggle={toggleHelpTip}
                  />
                </div>
                {openHelpId === 'mirror-pro' && (
                  <div
                    id="help-box-mirror-pro"
                    className="px-2 py-1.5 rounded bg-[var(--bg-inset)] border border-[var(--accent-border)] text-[11px] text-[var(--text-secondary)] leading-snug"
                  >
                    {t(
                      'tip_mirror_pro',
                      'Verrouille l’orientation, recadre les bandes noires (W:H:X:Y) ou active une manette PC en mode Miroir.',
                    )}
                  </div>
                )}
                <div className="grid grid-cols-2 gap-1.5">
                  <div>
                    <label
                      htmlFor="select-mirror-orientation"
                      className="block text-[11px] text-[var(--text-secondary)] mb-1"
                    >
                      {t('mirror_orient_label', 'Orientation Miroir')}
                    </label>
                    <select
                      id="select-mirror-orientation"
                      value={mirrorOrientation}
                      onChange={(e) => setMirrorOrientation(e.target.value)}
                      className="w-full h-8 px-2 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] text-[11.5px] cursor-pointer"
                    >
                      <option value="">{t('mirror_orient_auto', 'Libre (Auto)')}</option>
                      <option value="@90">@90° (Verrouillé)</option>
                      <option value="@180">@180° (Verrouillé)</option>
                      <option value="@270">@270° (Verrouillé)</option>
                      <option value="0">0°</option>
                      <option value="90">90°</option>
                      <option value="180">180°</option>
                      <option value="270">270°</option>
                    </select>
                  </div>
                  <div>
                    <label
                      htmlFor="input-mirror-crop"
                      className="block text-[11px] text-[var(--text-secondary)] mb-1"
                    >
                      {t('mirror_crop_label', 'Recadrage (W:H:X:Y)')}
                    </label>
                    <input
                      id="input-mirror-crop"
                      type="text"
                      value={mirrorCrop}
                      onChange={(e) => {
                        const sanitized = e.target.value.replace(/[^0-9:]/g, '');
                        setMirrorCrop(sanitized);
                      }}
                      placeholder={t('mirror_crop_placeholder', 'ex. 1920:1080:0:0')}
                      className="w-full h-8 px-2 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] font-mono text-[11.5px]"
                    />
                  </div>
                </div>

                <PillSwitchRow
                  id="btn-toggle-gamepad-uhid"
                  label={t('gamepad_uhid_label', 'Manette UHID')}
                  sublabel={t(
                    'gamepad_uhid_sub',
                    'Relais manette USB/Bluetooth natif vers Android',
                  )}
                  checked={gamepadUhid}
                  onToggle={toggleGamepadUhid}
                />
              </div>
            </div>
          </div>
        )}

        {activeRightTab === 'maintenance' && (
          <div id="right-tab-maintenance" role="tabpanel" aria-labelledby="tab-btn-maintenance" className="flex flex-col gap-2.5">
            <div
              id="mouse-hint-box"
              style={mouseInfo?.is_connected ? undefined : { display: 'none' }}
              aria-hidden={!mouseInfo?.is_connected}
              className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-2.5 flex items-center justify-between gap-2 text-[12px]"
            >
              <div className="min-w-0">
                <div className="font-semibold text-[var(--text-primary)] truncate">
                  {mouseInfo?.name || t('mouse_detected_fallback', 'Souris détectée')}
                </div>
                <div className="text-[11px] text-[var(--text-muted)]">
                  {mouseInfo?.has_side_buttons
                    ? t(
                        'mouse_side_desc',
                        'Boutons latéraux (Avant/Arrière) actifs pour naviguer entre comptes',
                      )
                    : t('mouse_kbd_desc', 'Navigation clavier (² / F1-F8) active')}
                </div>
              </div>
              <span className="px-1.5 py-0.5 rounded bg-[var(--accent-muted)] text-[var(--accent)] text-[11px] font-semibold shrink-0">
                {mouseInfo?.has_side_buttons ? 'XButton OK' : 'Active'}
              </span>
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
              sublabel={
                isScreenOff
                  ? t('screen_off_active_sub', 'Dalle physique éteinte (cliquer pour rallumer)')
                  : t('screen_off_sub', "Éteint l'écran physique pendant le jeu PC")
              }
              checked={isScreenOff}
              onToggle={toggleTabletScreen}
            />

            <PillSwitchRow
              id="btn-battery-protect"
              label={t('battery_protect_label', 'Limite Charge 80%')}
              sublabel={t('battery_protect_sub', 'Plafonne la charge sur câble USB / chargeur (sans effet en Wi-Fi sur batterie)')}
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
              id="btn-toggle-minimize-to-tray"
              label={t('minimize_tray_label', 'Réduire dans le Systray')}
              sublabel={t(
                'minimize_tray_sub',
                'Cache dans la zone de notification à la fermeture (X)',
              )}
              checked={minimizeToTray}
              onToggle={toggleMinimizeToTray}
              helpId="minimize-tray"
              helpText={t(
                'tip_minimize_tray',
                'Lorsque cette option est active, fermer la fenêtre réduit DTSync près de l’horloge Windows. Faites clic droit sur l’icône pour quitter.',
              )}
              openHelpId={openHelpId}
              onToggleHelp={toggleHelpTip}
            />

            <PillSwitchRow
              id="btn-toggle-keep-game-on-close"
              label={t('keep_game_on_close_label', 'Protéger le jeu si scrcpy ferme')}
              sublabel={t(
                'keep_game_on_close_sub',
                'Empêche Android de fermer la session virtuelle',
              )}
              checked={keepGameOnClose}
              onToggle={toggleKeepGameOnClose}
              helpId="keep-game-on-close"
              helpText={t(
                'tip_keep_game_on_close',
                'Multi-comptes uniquement : si une fenêtre scrcpy ferme par erreur, Android ramène le jeu sur l’écran de la tablette au lieu de le fermer.',
              )}
              openHelpId={openHelpId}
              onToggleHelp={toggleHelpTip}
            />

            <PillSwitchRow
              id="btn-mute"
              label={t('label_mute', 'Couper le son tablette').replace(/^🔇\s*/, '')}
              checked={isMuted}
              onToggle={toggleMute}
            />

            {/* Smart Audio Focus */}
            <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-2.5 flex flex-col gap-2">
              <div className="flex items-center justify-between gap-1.5">
                <span className="text-[11px] font-semibold text-[var(--text-muted)]">
                  {t('audio_focus_hdr', 'Focus Audio Intelligent')}
                </span>
                <HelpTip
                  id="audio-focus"
                  text={t(
                    'tip_audio_focus',
                    'Transfère le son Android vers le PC et baisse le volume des fenêtres inactives pour n’entendre que le compte actif.',
                  )}
                  openId={openHelpId}
                  onToggle={toggleHelpTip}
                />
              </div>
              {openHelpId === 'audio-focus' && (
                <div
                  id="help-box-audio-focus"
                  className="px-2 py-1.5 rounded bg-[var(--bg-inset)] border border-[var(--accent-border)] text-[11px] text-[var(--text-secondary)] leading-snug"
                >
                  {t(
                    'tip_audio_focus',
                    'Transfère le son Android vers le PC et baisse le volume des fenêtres inactives pour n’entendre que le compte actif.',
                  )}
                </div>
              )}
              <select
                id="select-audio-focus-mode"
                value={audioFocusMode}
                onChange={(e) => setAudioFocusMode(e.target.value as AudioFocusMode)}
                aria-label={t('audio_focus_hdr', 'Focus Audio Intelligent')}
                className="w-full h-8 px-2 rounded-md text-[12px] bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer"
              >
                <option value="off">{t('audio_focus_off', 'Désactivé (Muet)')}</option>
                <option value="active_only">
                  {t('audio_focus_active', 'Fenêtre active uniquement')}
                </option>
                <option value="mirror_pc">{t('audio_focus_mirror', 'Miroir vers PC')}</option>
              </select>

              {audioFocusMode !== 'off' && (
                <div className="flex flex-col gap-2">
                  <div className="flex items-center justify-between gap-2 text-[11px]">
                    <span className="text-[var(--text-secondary)]">
                      {t('audio_duck_label', 'Volume arrière-plan :')}
                    </span>
                    <div className="flex items-center gap-1">
                      <button
                        id="btn-duck-12"
                        type="button"
                        onClick={() => setAudioDuckLevel('0.12')}
                        className={`px-2 py-0.5 rounded border cursor-pointer ${
                          audioDuckLevel !== '0'
                            ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)] font-semibold'
                            : 'bg-[var(--bg-inset)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
                        }`}
                      >
                        12%
                      </button>
                      <button
                        id="btn-duck-mute"
                        type="button"
                        onClick={() => setAudioDuckLevel('0')}
                        className={`px-2 py-0.5 rounded border cursor-pointer ${
                          audioDuckLevel === '0'
                            ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)] font-semibold'
                            : 'bg-[var(--bg-inset)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
                        }`}
                      >
                        {t('audio_duck_mute', 'Muet')}
                      </button>
                    </div>
                  </div>

                  <PillSwitchRow
                    id="btn-toggle-mirror-audio-dup"
                    label={t('mirror_audio_dup_label', 'Dupliquer son sur tablette')}
                    sublabel={t(
                      'mirror_audio_dup_sub',
                      'Garde aussi le son sur les haut-parleurs Android',
                    )}
                    checked={mirrorAudioDup}
                    onToggle={toggleMirrorAudioDup}
                    helpId="mirror-audio-dup"
                    helpText={t(
                      'tip_mirror_audio_dup',
                      'Garde aussi le son sur les haut-parleurs de la tablette quand l’audio passe vers le PC en mode Miroir.',
                    )}
                    openHelpId={openHelpId}
                    onToggleHelp={toggleHelpTip}
                  />
                </div>
              )}
            </div>

            <div className="grid grid-cols-2 gap-2 pt-0.5">
              <button
                id="btn-mirror-maint"
                type="button"
                onClick={() =>
                  maintMirrorTarget ? toggleDeviceMirror(maintMirrorTarget) : toggleMirror()
                }
                style={isMaintMirrorActive ? { borderColor: '#EF4444' } : undefined}
                className={`btn-mirror ${
                  isMaintMirrorActive ? 'active' : ''
                } py-2 px-2.5 rounded-lg text-[12px] font-medium flex items-center justify-center gap-1.5 cursor-pointer`}
              >
                <IconMonitor size={13} />
                <span>
                  {isMaintMirrorActive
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
                      {todayAlmanax.day_label || t('today_label', "Aujourd'hui")} · {todayAlmanax.meryde_name}
                    </div>
                    {classifyAlmanaxBonus(todayAlmanax.bonus_title, todayAlmanax.bonus_desc) && (
                      <span className="px-1.5 rounded text-[10.5px] font-semibold bg-emerald-500/15 border border-emerald-500/35 text-emerald-300 shrink-0">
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

            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center bg-[var(--bg-inset)] border border-[var(--border-subtle)] rounded-md p-0.5">
                <button
                  type="button"
                  onClick={() => setAlmanaxRange(7)}
                  className={`px-2 py-0.5 rounded text-[11px] font-semibold cursor-pointer ${
                    almanaxRange === 7
                      ? 'bg-[var(--bg-card)] text-[var(--accent)] border border-[var(--border-subtle)]'
                      : 'text-[var(--text-muted)]'
                  }`}
                >
                  {t('almanax_range_7d', '7j')}
                </button>
                <button
                  type="button"
                  onClick={() => setAlmanaxRange(30)}
                  className={`px-2 py-0.5 rounded text-[11px] font-semibold cursor-pointer ${
                    almanaxRange === 30
                      ? 'bg-[var(--bg-card)] text-[var(--accent)] border border-[var(--border-subtle)]'
                      : 'text-[var(--text-muted)]'
                  }`}
                >
                  {t('almanax_range_30d', '30j')}
                </button>
              </div>
              <input
                id="almanax-tab-search"
                type="text"
                value={almanaxQuery}
                onChange={(e) => setAlmanaxQuery(e.target.value)}
                placeholder={t('almanax_filter_placeholder', 'Filtrer métier, bonus...')}
                className="flex-1 min-w-0 h-7 px-2 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[11.5px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)]"
              />
            </div>

            <div className="flex items-center gap-1 flex-wrap">
              {ALMANAX_FILTER_TAGS.map((tag) => (
                <button
                  key={tag}
                  type="button"
                  onClick={() => setAlmanaxTagFilter(tag)}
                  className={`px-1.5 py-0.5 rounded text-[10.5px] font-medium border cursor-pointer ${
                    almanaxTagFilter === tag
                      ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                      : 'bg-[var(--bg-card)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
                  }`}
                >
                  {tag === 'Tous' ? t('almanax_filter_all', 'Tous') : tag}
                </button>
              ))}
            </div>

            <div id="almanax-forecast-container" className="flex flex-col gap-1.5">
              {filteredForecastDays.map((day) => {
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

        {activeRightTab === 'daily' && (
          <div id="right-tab-daily-panel" role="tabpanel" aria-labelledby="tab-btn-daily">
            <DailyTasksTab />
          </div>
        )}
      </div>
    </aside>
  );
};
