import React from 'react';
import { useI18n } from '../I18nProvider';
import {
  IconBook,
  IconCamera,
  IconFocusLayout,
  IconGrid,
  IconMonitor,
  TeamIconGlyph,
} from '../Icons';
import type { MultiDeviceItem, TeamPreset } from '../../types/dtsync';
import type { ActiveModalId } from '../../hooks/useDtsyncIpc';
import { isWifiConnection } from '../../utils/devices';

export interface TeamHeaderAndPillsProps {
  activeTeam: TeamPreset;
  isFleetAll: boolean;
  teams: TeamPreset[];
  selectedCount: number;
  totalReadyCount: number;
  totalRunningCount: number;
  isZenMirrorMode: boolean;
  setZenMirrorMode: (enabled: boolean) => void;
  openModal: (id: ActiveModalId) => void;
  openDeleteTeamModal: (team: TeamPreset) => void;
  openTeamModal: (team: TeamPreset | null) => void;
  setActiveTeam: (id: string) => void;
  teamNotes: Record<string, string>;
  setTeamNote: (teamId: string, note: string) => void;
  effectiveDevices: MultiDeviceItem[];
  deviceSourceFilter: string;
  setDeviceSourceFilter: (serial: string) => void;
  tileWindows: (mode: 'grid' | 'focus') => void;
  takeTeamScreenshots: () => void;
}

export const TeamHeaderAndPills: React.FC<TeamHeaderAndPillsProps> = ({
  activeTeam,
  isFleetAll,
  teams,
  selectedCount,
  totalReadyCount,
  totalRunningCount,
  isZenMirrorMode,
  setZenMirrorMode,
  openModal,
  openDeleteTeamModal,
  openTeamModal,
  setActiveTeam,
  teamNotes,
  setTeamNote,
  effectiveDevices,
  deviceSourceFilter,
  setDeviceSourceFilter,
  tileWindows,
  takeTeamScreenshots,
}) => {
  const { t } = useI18n();

  return (
    <>
      {/* Team Header & Presets */}
      <section className="rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] p-3.5 flex flex-col gap-3 shrink-0">
        <div className="flex items-center justify-between gap-2 flex-wrap">
          <div className="flex items-center gap-2 min-w-0">
            <span className="px-2 py-0.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[11px] font-semibold text-[var(--accent)]">
              {t('team_active_badge', 'Équipe active')}
            </span>
            <h1
              id="team-active-display-name"
              className="text-[15px] font-semibold text-[var(--text-primary)] truncate inline-flex items-center gap-1.5"
            >
              {activeTeam.icon && (
                <TeamIconGlyph icon={activeTeam.icon} size={14} className="text-[var(--accent)]" />
              )}
              <span>{activeTeam.name}</span>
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
              aria-pressed={isZenMirrorMode}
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
                className="px-2 py-1 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:border-[var(--status-err-border)] border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-[var(--status-err)] cursor-pointer"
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
                className={`px-2.5 py-1 rounded-md text-[12px] font-medium border transition-colors cursor-pointer inline-flex items-center gap-1.5 ${
                  isActive
                    ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                    : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
                }`}
              >
                {tm.icon && <TeamIconGlyph icon={tm.icon} size={12} />}
                <span>{tm.name}</span>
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
          const connTag = isWifiConnection(dev.connection_type, dev.serial) ? 'Wi-Fi' : 'USB';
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
            title={t('tile_grid_balanced_title', 'Agencer toutes les fenêtres en grille équilibrée')}
          >
            <IconGrid size={12} />
            <span>{t('btn_grid_short', 'Grille')}</span>
          </button>
          <button
            type="button"
            onClick={() => tileWindows('focus')}
            className="px-2 py-1 rounded-md text-[11px] font-medium bg-[var(--bg-panel)] hover:bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center gap-1 cursor-pointer"
            title={t(
              'tile_focus_vignettes_title',
              'Fenêtre principale à 72% + vignettes empilées sur le côté',
            )}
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
    </>
  );
};
