import React, { useState } from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync } from '../hooks/useDtsyncIpc';
import { DailyTasksTab } from './DailyTasksTab';
import { QualityTab } from './settings/QualityTab';
import { FormatTab } from './settings/FormatTab';
import { SystemTab } from './settings/SystemTab';
import { AlmanaxTab } from './settings/AlmanaxTab';
import {
  IconCalendar,
  IconCheckSquare,
  IconMonitor,
  IconSliders,
  IconX,
  IconZap,
} from './Icons';
import type { RightTabId } from '../types/dtsync';

export const SettingsPanel: React.FC = () => {
  const { t } = useI18n();
  const {
    deviceInfo,
    multiDevices,
    targetDeviceSerial,
    setTargetDeviceSerial,
    applyAllDevices,
    setApplyAllDevices,
    deviceSourceFilter,
    customPresets,
    applyCustomPreset,
    deleteCustomPreset,
    activeRightTab,
    setActiveRightTab,
    setAlmanaxDrawerOpen,
    loadAlmanaxData,
    isMirrorActive,
    deviceMirrorStates,
    openModal,
  } = useDtsync();

  const [selectedPresetName, setSelectedPresetName] = useState('');
  const [openHelpId, setOpenHelpId] = useState<string | null>(null);
  const toggleHelpTip = (id: string) => setOpenHelpId((prev) => (prev === id ? null : id));
  const clearPreset = () => setSelectedPresetName('');
  const isUserCustomPreset = Boolean(selectedPresetName && customPresets[selectedPresetName]);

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
              className="h-8 px-2 rounded-md text-[11px] bg-[var(--bg-card)] hover:border-red-500/40 border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-red-400 cursor-pointer shrink-0 flex items-center justify-center"
              title={t('btn_del_team', 'Supprimer ce profil personnalisé')}
              aria-label={t('btn_del_team', 'Supprimer ce profil personnalisé')}
            >
              <IconX size={12} />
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
          <QualityTab
            openHelpId={openHelpId}
            onToggleHelp={toggleHelpTip}
            onClearPreset={clearPreset}
          />
        )}

        {activeRightTab === 'screen' && (
          <FormatTab
            openHelpId={openHelpId}
            onToggleHelp={toggleHelpTip}
            onClearPreset={clearPreset}
          />
        )}

        {activeRightTab === 'maintenance' && (
          <SystemTab
            openHelpId={openHelpId}
            onToggleHelp={toggleHelpTip}
            maintMirrorTarget={maintMirrorTarget}
            isMaintMirrorActive={isMaintMirrorActive}
          />
        )}

        {activeRightTab === 'almanax' && <AlmanaxTab />}

        {activeRightTab === 'daily' && (
          <div id="right-tab-daily-panel" role="tabpanel" aria-labelledby="tab-btn-daily">
            <DailyTasksTab />
          </div>
        )}
      </div>
    </aside>
  );
};
