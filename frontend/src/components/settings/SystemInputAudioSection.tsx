import React from 'react';
import { useI18n } from '../I18nProvider';
import { HelpTip, NextLaunchBadge, PillSwitchRow } from './SharedControls';
import type { AudioFocusMode, MouseInfo } from '../../types/dtsync';

export interface SystemInputAudioSectionProps {
  openHelpId: string | null;
  onToggleHelp: (id: string) => void;
  mouseInfo: MouseInfo;
  isPhysicalKeyboard: boolean;
  togglePhysicalKeyboard: () => void;
  isImePolicyLocal: boolean;
  toggleImePolicyLocal: () => void;
  antiRightClickBack: boolean;
  toggleAntiRightClickBack: () => void;
  isHoverFocus: boolean;
  toggleHoverFocus: () => void;
  isSwapXbuttons: boolean;
  toggleSwapXbuttons: () => void;
  gamepadUhid: boolean;
  toggleGamepadUhid: () => void;
  isFpsThrottling: boolean;
  toggleFpsThrottling: () => void;
  minimizeToTray: boolean;
  toggleMinimizeToTray: () => void;
  keepGameOnClose: boolean;
  toggleKeepGameOnClose: () => void;
  isMuted: boolean;
  toggleMute: () => void;
  audioFocusMode: AudioFocusMode;
  setAudioFocusMode: (mode: AudioFocusMode) => void;
  audioDuckLevel: string;
  setAudioDuckLevel: (level: string) => void;
  mirrorAudioDup: boolean;
  toggleMirrorAudioDup: () => void;
  pcRecAudio: boolean;
  togglePcRecAudio: () => void;
  children?: React.ReactNode;
}

export const SystemInputAudioSection: React.FC<SystemInputAudioSectionProps> = ({
  openHelpId,
  onToggleHelp,
  mouseInfo,
  isPhysicalKeyboard,
  togglePhysicalKeyboard,
  isImePolicyLocal,
  toggleImePolicyLocal,
  antiRightClickBack,
  toggleAntiRightClickBack,
  isHoverFocus,
  toggleHoverFocus,
  isSwapXbuttons,
  toggleSwapXbuttons,
  gamepadUhid,
  toggleGamepadUhid,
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
  children,
}) => {
  const { t } = useI18n();

  return (
    <>
      <div className="rounded-xl bg-[var(--bg-panel)]/70 border border-[var(--border-subtle)] p-2.5 flex flex-col gap-2">
        <div className="text-[11px] font-semibold text-[var(--text-muted)]">
          {t('hdr_input_controls', 'Souris & Clavier')}
        </div>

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

        <PillSwitchRow
          id="btn-toggle-physical-keyboard"
          label={t('phys_kbd_label', 'Clavier physique UHID')}
          sublabel={t('uhid_sub', 'Saisie directe sans clavier virtuel Android')}
          checked={isPhysicalKeyboard}
          onToggle={togglePhysicalKeyboard}
          badgeId="physical-keyboard-badge"
          nextLaunch
        />

        <PillSwitchRow
          id="btn-toggle-ime-policy-local"
          label={t('ime_local_label', 'Clavier virtuel dans la fenêtre')}
          sublabel={t('ime_local_sub', 'Ouvre le clavier Android dans la fenêtre PC au lieu de la tablette')}
          checked={isImePolicyLocal}
          onToggle={toggleImePolicyLocal}
          nextLaunch
        />

        <PillSwitchRow
          id="btn-toggle-anti-right-click-back"
          label={t('anti_rc_back_label', 'Garde Anti-clic droit Retour')}
          sublabel={t(
            'anti_rc_back_sub',
            'Ignore le clic droit accidentel en combat (Shift+Clic droit = Retour Android)',
          )}
          checked={antiRightClickBack}
          onToggle={toggleAntiRightClickBack}
          nextLaunch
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
          id="btn-toggle-gamepad-uhid"
          label={t('gamepad_uhid_label', 'Manette UHID')}
          sublabel={t('gamepad_uhid_sub', 'Relais manette USB/Bluetooth natif vers Android')}
          checked={gamepadUhid}
          onToggle={toggleGamepadUhid}
          nextLaunch
        />
      </div>

      <div className="rounded-xl bg-[var(--bg-panel)]/70 border border-[var(--border-subtle)] p-2.5 flex flex-col gap-2">
        <div className="text-[11px] font-semibold text-[var(--text-muted)]">
          {t('hdr_audio_windows', 'Audio & Fenêtres')}
        </div>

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
          sublabel={t('minimize_tray_sub', 'Cache dans la zone de notification à la fermeture (X)')}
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
          sublabel={t('keep_game_on_close_sub', 'Empêche Android de fermer la session virtuelle')}
          checked={keepGameOnClose}
          onToggle={toggleKeepGameOnClose}
          nextLaunch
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

        <PillSwitchRow
          id="btn-toggle-pc-rec-audio"
          label={t('pc_rec_audio_label', 'Capture audio du jeu (WASAPI)')}
          sublabel={t(
            'pc_rec_audio_sub',
            'Enregistre aussi le son de la fenêtre scrcpy en AAC dans les vidéos .mp4 et le Replay 30 s',
          )}
          checked={pcRecAudio}
          onToggle={togglePcRecAudio}
        />

        <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-2.5 flex flex-col gap-2">
          <div className="flex items-center justify-between gap-1.5">
            <span className="text-[11px] font-semibold text-[var(--text-muted)]">
              {t('audio_focus_hdr', 'Focus Audio Intelligent')}
            </span>
            <div className="flex items-center gap-1.5 shrink-0">
              <NextLaunchBadge />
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
                    onClick={() => setAudioDuckLevel('0.20')}
                    className={`px-2 py-0.5 rounded border cursor-pointer tabular-nums ${
                      audioDuckLevel !== '0'
                        ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)] font-semibold'
                        : 'bg-[var(--bg-inset)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
                    }`}
                  >
                    20%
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
                sublabel={t('mirror_audio_dup_sub', 'Garde aussi le son sur les haut-parleurs Android')}
                checked={mirrorAudioDup}
                onToggle={toggleMirrorAudioDup}
                nextLaunch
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

        {children}
      </div>
    </>
  );
};
