import React from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync, useDtsyncTelemetry } from '../hooks/useDtsyncIpc';
import { buildEffectiveDevices } from '../utils/devices';
import {
  IconCamera,
  IconFolder,
  IconMonitor,
  IconRefresh,
  IconStop,
  IconVideo,
} from './Icons';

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

interface ZenMirrorCockpitProps {
  primaryDisplayName: string;
  focusedSerial: string;
  focusedMirrorActive: boolean;
}

export const ZenMirrorCockpit: React.FC<ZenMirrorCockpitProps> = ({
  primaryDisplayName,
  focusedSerial,
  focusedMirrorActive,
}) => {
  const { t } = useI18n();
  const {
    multiDevices,
    deviceInfo,
    accountsDetected,
    setZenMirrorMode,
    toggleMirror,
    isScreenOff,
    toggleTabletScreen,
    isBatteryProtected,
    toggleBatteryProtect,
    activateComfortMode,
    captureStatus,
    pcRecAudio,
    takeScreenshot,
    takeScreenshotClipboard,
    togglePip,
    toggleRecording,
    isStartingRecording,
    instantReplay,
    toggleInstantReplay,
    saveInstantReplay,
    openCaptureDir,
  } = useDtsync();

  const effectiveDevices = buildEffectiveDevices(multiDevices, deviceInfo, accountsDetected);
  const focusedDevice = focusedSerial
    ? effectiveDevices.find((d) => d.serial === focusedSerial) ?? null
    : null;
  const resolvedDisplayName = focusedDevice
    ? focusedDevice.custom_name || focusedDevice.model || focusedDevice.serial
    : primaryDisplayName;
  const pcAudioActive = Boolean(captureStatus.pc_rec_audio_enabled ?? pcRecAudio);

  return (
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
                {resolvedDisplayName}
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
            id="btn-zen-screen-toggle"
            type="button"
            aria-pressed={isScreenOff}
            onClick={toggleTabletScreen}
            className={`py-2 px-3 rounded-lg text-[12px] font-medium border cursor-pointer transition-colors ${
              isScreenOff
                ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-primary)]'
            }`}
          >
            {isScreenOff
              ? t('screen_on_btn', 'Rallumer dalle (Alt+O)')
              : t('screen_off_btn', 'Éteindre dalle (Alt+O)')}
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
              disabled={isStartingRecording}
              onClick={() => toggleRecording(false, focusedSerial || undefined)}
              title={
                pcAudioActive
                  ? t('pc_rec_audio_active_notice', 'Enregistrement PC et Replay 30 s : vidéo H.264 + audio du jeu AAC (.mp4).')
                  : t('rec_start_title', "Enregistrer l'écran en vidéo H.264 (.mp4, piste vidéo seule sans audio PC)")
              }
              className={`h-8 px-3 rounded-md text-[12px] font-medium border flex items-center gap-1.5 ${
                isStartingRecording
                  ? 'opacity-70 cursor-wait bg-[var(--bg-card)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
                  : captureStatus.is_recording
                    ? 'cursor-pointer bg-[var(--status-err-bg)] border-[var(--status-err-border)] text-[var(--status-err)]'
                    : 'cursor-pointer bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-primary)]'
              }`}
            >
              {isStartingRecording ? (
                <>
                  <IconRefresh size={12} className="animate-spin" />
                  <span>{t('btn_record_starting', 'Démarrage...')}</span>
                </>
              ) : captureStatus.is_recording ? (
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
            <button
              type="button"
              onClick={toggleInstantReplay}
              className={`h-8 px-2.5 rounded-md text-[11.5px] font-medium border cursor-pointer transition-colors ${
                instantReplay
                  ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                  : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
              }`}
              title={t('instant_replay_title', 'Tampon Instant Replay 30 s en RAM PC (0 % charge tablette)')}
            >
              {t('instant_replay_toggle', 'Replay 30 s')}
            </button>
            {instantReplay && (
              <button
                type="button"
                onClick={() => saveInstantReplay(false)}
                className="h-8 px-2.5 rounded-md text-[11.5px] font-semibold bg-[var(--cta-bg)] hover:bg-[var(--cta-bg-hover)] text-[var(--cta-text)] cursor-pointer transition-colors"
                title={t('instant_replay_save_title', 'Sauvegarder les 30 dernières secondes en .mp4')}
              >
                {t('instant_replay_save_btn', 'Clip 30 s')}
              </button>
            )}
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
  );
};
