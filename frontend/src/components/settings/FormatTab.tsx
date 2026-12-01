import React from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsync, type CameraZoomId } from '../../hooks/useDtsyncIpc';
import { IconFocusLayout, IconGrid } from '../Icons';
import { HelpTip, PillSwitchRow } from './SharedControls';
import type { DisplayModeId } from '../../types/dtsync';

interface FormatTabProps {
  openHelpId: string | null;
  onToggleHelp: (id: string) => void;
  onClearPreset: () => void;
}

export const FormatTab: React.FC<FormatTabProps> = ({
  openHelpId,
  onToggleHelp,
  onClearPreset,
}) => {
  const { t } = useI18n();
  const {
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
    isMultiMonitorTiling,
    toggleMultiMonitorTiling,
    tileWindows,
    resetPlacements,
    win11ColoredBorders,
    toggleWin11ColoredBorders,
    mirrorOrientation,
    setMirrorOrientation,
    mirrorCrop,
    setMirrorCrop,
    gamepadUhid,
    toggleGamepadUhid,
  } = useDtsync();

  return (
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
                  onClearPreset();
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
                  onClearPreset();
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
          label={t('auto_max_title', 'Agrandir automatiquement')}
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

        <PillSwitchRow
          id="btn-toggle-multi-monitor-tiling"
          label={t('multi_monitor_tiling_label', 'Mosaïque multi-écrans')}
          sublabel={t('multi_monitor_tiling_sub', 'Répartit les fenêtres de jeu sur tous les écrans PC actifs')}
          checked={isMultiMonitorTiling}
          onToggle={toggleMultiMonitorTiling}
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
          onToggleHelp={onToggleHelp}
        />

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
              onToggle={onToggleHelp}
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
  );
};
