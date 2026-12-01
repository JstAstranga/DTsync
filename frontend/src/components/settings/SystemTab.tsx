import React from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsync } from '../../hooks/useDtsyncIpc';
import { IconActivity, IconBook, IconDownload, IconMonitor, IconUpload } from '../Icons';
import { HelpTip, PillSwitchRow } from './SharedControls';
import type { AudioFocusMode } from '../../types/dtsync';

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
    isBatteryProtected,
    toggleBatteryProtect,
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
    toggleDeviceMirror,
    toggleMirror,
    triggerPowerButton,
    runHardwareDiagnostic,
    openModal,
    triggerPurgeCache,
    triggerResetAdb,
    exportConfig,
    importConfig,
    cycleHotkey,
    slotHotkeys,
    rebindingCycle,
    rebindingSlot,
    startRebindCycle,
    startRebindSlot,
  } = useDtsync();

  return (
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
          'Empêche Android de mettre DOFUS Touch et ses clones en veille quand vous jouez sur PC',
        )}
        openHelpId={openHelpId}
        onToggleHelp={onToggleHelp}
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
        id="btn-toggle-ime-policy-local"
        label={t('ime_local_label', 'Clavier virtuel dans la fenêtre')}
        sublabel={t('ime_local_sub', 'Ouvre le clavier Android dans la fenêtre PC au lieu de la tablette')}
        checked={isImePolicyLocal}
        onToggle={toggleImePolicyLocal}
      />

      <PillSwitchRow
        id="btn-toggle-hover-focus"
        label={t('hover_focus_label', 'Focus au survol souris')}
        sublabel={t('hover_focus_sub', 'Active une fenêtre de jeu en passant le curseur dessus (sans clic)')}
        checked={isHoverFocus}
        onToggle={toggleHoverFocus}
      />

      <PillSwitchRow
        id="btn-toggle-swap-xbuttons"
        label={t('swap_xbuttons_label', 'Inverser boutons latéraux souris')}
        sublabel={t('swap_xbuttons_sub', 'Inverse Suivant / Précédent sur les boutons pouce XButton1/XButton2')}
        checked={isSwapXbuttons}
        onToggle={toggleSwapXbuttons}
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
        onToggleHelp={onToggleHelp}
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
        onToggleHelp={onToggleHelp}
      />

      <PillSwitchRow
        id="btn-mute"
        label={t('label_mute', 'Couper le son tablette')}
        checked={isMuted}
        onToggle={toggleMute}
      />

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
            onToggle={onToggleHelp}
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
          <option value="off">{t('audio_focus_off', 'Désactivé (Tous les sons)')}</option>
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
              onToggleHelp={onToggleHelp}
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
          {t('label_purge_cache', 'Vider le Cache')}
        </button>

        <button
          id="btn-reset-adb"
          type="button"
          onClick={triggerResetAdb}
          className="py-2 px-2.5 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
        >
          {t('label_reset_adb', 'Redétecter USB')}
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
  );
};
