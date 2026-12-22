import React from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsyncTelemetry, type MirrorScreenPolicy } from '../../hooks/useDtsyncIpc';
import { IconMonitor, IconRefresh } from '../Icons';
import { HelpTip, NextLaunchBadge, PillSwitchRow } from './SharedControls';

const BypassLiveStatusBadge: React.FC<{ requested: boolean }> = React.memo(({ requested }) => {
  const { t } = useI18n();
  const { vitals } = useDtsyncTelemetry();
  if (!requested) return null;
  const active = Boolean(vitals.bypass_charging_active);
  const ma = typeof vitals.battery_current_ma === 'number' ? `${vitals.battery_current_ma} mA` : null;
  return (
    <div
      id="bypass-live-status-badge"
      className={`px-2.5 py-1.5 rounded-lg border text-[11px] font-medium flex items-center justify-between gap-2 ${
        active
          ? 'bg-[var(--status-ok-bg)] border-[var(--status-ok-border)] text-[var(--status-ok)]'
          : 'bg-[var(--status-warn-bg)] border-[var(--status-warn-border)] text-[var(--status-warn)]'
      }`}
    >
      <span>
        {active
          ? t('bypass_status_active', 'Bypass actif : alimentation directe carte mère')
          : t(
              'bypass_status_usb_fallback',
              'Port USB PC détecté : limite 80 % recommandée (chargeur PPS 25W+ requis)',
            )}
      </span>
      {ma && <span className="font-mono font-semibold shrink-0 tabular-nums">{ma}</span>}
    </div>
  );
});

export interface SystemScreenPowerSectionProps {
  openHelpId: string | null;
  onToggleHelp: (id: string) => void;
  maintMirrorTarget: string;
  isMaintMirrorActive: boolean;
  isAutoRotation: boolean;
  toggleAutoRotation: () => void;
  rotateScreen: (orientation: 0 | 1) => void;
  activateComfortMode: () => void;
  isScreenOff: boolean;
  toggleTabletScreen: () => void;
  mirrorScreenPolicy: MirrorScreenPolicy;
  setMirrorScreenPolicy: (policy: MirrorScreenPolicy) => void;
  autoDnd: boolean;
  toggleAutoDnd: () => void;
  toggleDeviceMirror: (serial: string) => void;
  toggleMirror: () => void;
  triggerPowerButton: () => void;
  isBatteryProtected: boolean;
  toggleBatteryProtect: () => void;
  bypassCharging: boolean;
  toggleBypassCharging: () => void;
  isBatteryUnrestricted: boolean;
  toggleBatteryUnrestricted: () => void;
  flushTabletRam: () => void;
  isFlushingRam: boolean;
  lastRamFlushSummary: string | null;
}

export const SystemScreenPowerSection: React.FC<SystemScreenPowerSectionProps> = ({
  openHelpId,
  onToggleHelp,
  maintMirrorTarget,
  isMaintMirrorActive,
  isAutoRotation,
  toggleAutoRotation,
  rotateScreen,
  activateComfortMode,
  isScreenOff,
  toggleTabletScreen,
  mirrorScreenPolicy,
  setMirrorScreenPolicy,
  autoDnd,
  toggleAutoDnd,
  toggleDeviceMirror,
  toggleMirror,
  triggerPowerButton,
  isBatteryProtected,
  toggleBatteryProtect,
  bypassCharging,
  toggleBypassCharging,
  isBatteryUnrestricted,
  toggleBatteryUnrestricted,
  flushTabletRam,
  isFlushingRam,
  lastRamFlushSummary,
}) => {
  const { t } = useI18n();

  return (
    <>
      <div className="rounded-xl bg-[var(--bg-panel)]/70 border border-[var(--border-subtle)] p-2.5 flex flex-col gap-2">
        <div className="flex items-center justify-between gap-2">
          <span className="text-[11px] font-semibold text-[var(--text-muted)]">
            {t('screen_orient_hdr', 'Écran & Orientation')}
          </span>
          <button
            id="btn-comfort-session"
            type="button"
            onClick={activateComfortMode}
            className="min-h-[24px] px-2.5 py-1 rounded text-[10.5px] font-semibold bg-[var(--accent-muted)] hover:opacity-90 border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer transition-opacity"
            title={t(
              'comfort_session_title',
              'Active en 1 clic : Écran tablette OFF + Charge limitée 80% + Éco FPS arrière-plan',
            )}
          >
            {t('comfort_session_btn', 'Confort Session')}
          </button>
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

        <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-2 flex flex-col gap-1.5">
          <div className="flex items-center justify-between gap-1.5">
            <span className="text-[12px] font-medium text-[var(--text-primary)]">
              {t('mirror_screen_policy_label', 'Écran tablette au Miroir')}
            </span>
            <div className="flex items-center gap-1.5 shrink-0">
              <NextLaunchBadge />
              <HelpTip
                id="mirror-screen-policy"
                text={t(
                  'mirror_screen_policy_tip',
                  'Contrôle la dalle physique au lancement du Miroir : Garder allumé permet de saisir le code librement, Après code éteint dès que déverrouillée, Immédiat éteint tout de suite.',
                )}
                openId={openHelpId}
                onToggle={onToggleHelp}
              />
            </div>
          </div>
          {openHelpId === 'mirror-screen-policy' && (
            <div
              id="help-box-mirror-screen-policy"
              className="px-2 py-1.5 rounded bg-[var(--bg-inset)] border border-[var(--accent-border)] text-[11px] text-[var(--text-secondary)] leading-snug"
            >
              {t(
                'mirror_screen_policy_tip',
                'Contrôle la dalle physique au lancement du Miroir : Garder allumé permet de saisir le code librement, Après code éteint dès que déverrouillée, Immédiat éteint tout de suite.',
              )}
            </div>
          )}
          <div
            className="grid grid-cols-3 gap-1"
            role="radiogroup"
            aria-label={t('mirror_screen_policy_label', 'Écran tablette au Miroir')}
          >
            {(
              [
                { id: 'keep_on', label: t('mirror_policy_keep_on', 'Garder allumé') },
                { id: 'after_unlock', label: t('mirror_policy_after_unlock', 'Après code') },
                { id: 'immediate', label: t('mirror_policy_immediate', 'Immédiat') },
              ] as const
            ).map((opt) => {
              const active = mirrorScreenPolicy === opt.id;
              return (
                <button
                  key={opt.id}
                  id={`btn-mirror-policy-${opt.id}`}
                  type="button"
                  role="radio"
                  aria-checked={active}
                  onClick={() => setMirrorScreenPolicy(opt.id as MirrorScreenPolicy)}
                  className={`py-1.5 px-1.5 rounded-md text-[11px] border cursor-pointer truncate ${
                    active
                      ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)] font-semibold'
                      : 'bg-[var(--bg-inset)] border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                  }`}
                >
                  {opt.label}
                </button>
              );
            })}
          </div>
        </div>

        <PillSwitchRow
          id="btn-toggle-auto-dnd"
          label={t('auto_dnd_label', 'Auto-DND Tablette (Ne pas déranger)')}
          sublabel={t(
            'auto_dnd_sub',
            'Coupe les bannières de notifications Android en jeu et les restaure à la fermeture',
          )}
          checked={autoDnd}
          onToggle={toggleAutoDnd}
        />

        <div className="grid grid-cols-2 gap-2 pt-0.5">
          <button
            id="btn-mirror-maint"
            type="button"
            onClick={() =>
              maintMirrorTarget ? toggleDeviceMirror(maintMirrorTarget) : toggleMirror()
            }
            className={`btn-mirror ${
              isMaintMirrorActive ? 'active' : ''
            } py-2 px-2.5 rounded-lg text-[12px] font-medium flex items-center justify-center gap-1.5 cursor-pointer`}
          >
            <IconMonitor size={13} />
            <span>
              {isMaintMirrorActive
                ? t('btn_stop_mirror_label', 'Arrêter Miroir')
                : t('btn_mirror_hub', 'Miroir Appareil')}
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
      </div>

      <div className="rounded-xl bg-[var(--bg-panel)]/70 border border-[var(--border-subtle)] p-2.5 flex flex-col gap-2">
        <div className="text-[11px] font-semibold text-[var(--text-muted)]">
          {t('header_power_hardware', 'Batterie & Mémoire RAM')}
        </div>

        <PillSwitchRow
          id="btn-battery-protect"
          label={t('battery_protect_label', 'Limite Charge 80%')}
          sublabel={t(
            'battery_protect_sub',
            'Plafonne la charge sur câble USB / chargeur (sans effet en Wi-Fi sur batterie)',
          )}
          checked={isBatteryProtected}
          onToggle={toggleBatteryProtect}
        />

        <PillSwitchRow
          id="btn-toggle-bypass-charging"
          label={t('bypass_charging_label', 'Bypass Charging Samsung (0 mA)')}
          sublabel={t(
            'bypass_charging_sub',
            'Alimente la tablette sans user la batterie (chargeur USB-PD PPS 25W+ requis)',
          )}
          checked={bypassCharging}
          onToggle={toggleBypassCharging}
          helpId="bypass-charging"
          helpText={t(
            'tip_bypass_charging',
            'Active le mode pass-through Samsung (0 mA vérifié en direct). Nécessite un chargeur USB-PD PPS >= 25W (Wi-Fi + chargeur ou hub PD). Sur port USB 3.0 PC standard, la limite 80% reste active.',
          )}
          openHelpId={openHelpId}
          onToggleHelp={onToggleHelp}
        />
        <BypassLiveStatusBadge requested={bypassCharging} />

        <PillSwitchRow
          id="btn-whitelist-battery"
          label={t('btn_whitelist_battery', 'Batterie sans limite (Doze)')}
          sublabel={t(
            'whitelist_battery_sub',
            'Empêche Android de suspendre DOFUS Touch en arrière-plan',
          )}
          checked={isBatteryUnrestricted}
          onToggle={toggleBatteryUnrestricted}
          helpId="whitelist-battery"
          helpText={t(
            'whitelist_battery_tip',
            'Empêche Android de mettre DOFUS Touch en veille sur vos profils natifs quand vous jouez sur PC',
          )}
          openHelpId={openHelpId}
          onToggleHelp={onToggleHelp}
        />

        <button
          id="btn-flush-tablet-ram"
          type="button"
          disabled={isFlushingRam}
          onClick={() => flushTabletRam()}
          className={`w-full py-2 px-3 rounded-lg text-left bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] transition-colors ${
            isFlushingRam ? 'opacity-70 cursor-wait' : 'cursor-pointer'
          }`}
        >
          <div className="flex items-center justify-between gap-2">
            <span className="text-[12.5px] font-semibold text-[var(--accent)] inline-flex items-center gap-1.5">
              {isFlushingRam && <IconRefresh size={12} className="animate-spin" />}
              <span>
                {isFlushingRam
                  ? t('ram_flush_busy', 'Nettoyage RAM en cours...')
                  : t('ram_flush_btn', 'Purger la RAM tablette (1 clic)')}
              </span>
            </span>
            {!isFlushingRam && lastRamFlushSummary && (
              <span className="px-1.5 py-0.5 rounded text-[10.5px] font-mono font-semibold bg-[var(--status-ok-bg)] text-[var(--status-ok)] border border-[var(--status-ok-border)] shrink-0">
                {lastRamFlushSummary}
              </span>
            )}
          </div>
          <div className="text-[11px] text-[var(--text-secondary)] mt-0.5">
            {t(
              'ram_flush_sub',
              'Ferme les jeux fantômes et apps inactives sur la tablette sans toucher vos fenêtres ouvertes',
            )}
          </div>
        </button>
      </div>
    </>
  );
};
