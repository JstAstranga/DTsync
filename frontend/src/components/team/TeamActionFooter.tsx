import React from 'react';
import { useI18n } from '../I18nProvider';
import {
  IconCamera,
  IconFolder,
  IconMonitor,
  IconPlay,
  IconRefresh,
  IconStop,
  IconVideo,
} from '../Icons';
import type { CaptureStatusPayload, TeamPreset } from '../../types/dtsync';

function compactFolderLabel(fullPath: string, emptyLabel: string): string {
  if (!fullPath) return emptyLabel;
  const parts = fullPath.split(/[\\/]/).filter(Boolean);
  if (parts.length <= 2) return fullPath;
  return `...\\${parts.slice(-2).join('\\')}`;
}

export interface TeamActionFooterProps {
  isFleetAll: boolean;
  activeTeam: TeamPreset;
  selectedCount: number;
  focusedSerial: string;
  focusedMirrorActive: boolean;
  captureStatus: CaptureStatusPayload;
  pcAudioEnabled?: boolean;
  isStartingRecording: boolean;
  instantReplay: boolean;
  launchAll: () => void;
  launchActiveTeam: () => void;
  restartActiveTeam: () => void;
  stopActiveTeam: () => void;
  toggleMirror: () => void;
  takeScreenshot: (slot?: number, clipboardOnly?: boolean, serial?: string) => void;
  takeScreenshotClipboard: (serial?: string) => void;
  togglePip: () => void;
  toggleRecording: (replayOnly?: boolean, serial?: string) => void;
  toggleInstantReplay: () => void;
  saveInstantReplay: (auto?: boolean) => void;
  openCaptureDir: () => void;
  chooseCaptureDir: () => void;
}

export const TeamActionFooter: React.FC<TeamActionFooterProps> = ({
  isFleetAll,
  activeTeam,
  selectedCount,
  focusedSerial,
  focusedMirrorActive,
  captureStatus,
  pcAudioEnabled = false,
  isStartingRecording,
  instantReplay,
  launchAll,
  launchActiveTeam,
  restartActiveTeam,
  stopActiveTeam,
  toggleMirror,
  takeScreenshot,
  takeScreenshotClipboard,
  togglePip,
  toggleRecording,
  toggleInstantReplay,
  saveInstantReplay,
  openCaptureDir,
  chooseCaptureDir,
}) => {
  const { t } = useI18n();

  return (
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
          className="flex-1 min-w-[84px] py-1.5 px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:border-[var(--status-err-border)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--status-err)] flex items-center justify-center gap-1.5 cursor-pointer whitespace-nowrap"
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
        <div className="flex items-center gap-1.5 flex-wrap">
          <button
            id="btn-take-screenshot"
            type="button"
            onClick={() => takeScreenshot(undefined, false, focusedSerial || undefined)}
            className="h-7 px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] flex items-center gap-1.5 cursor-pointer whitespace-nowrap"
            title={
              captureStatus.capture_dir
                ? `${t('capture_save_in_prefix', 'Enregistrer dans')} : ${captureStatus.capture_dir}`
                : t('capture_choose_and_shoot', 'Choisir où sauvegarder puis capturer l’écran')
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
            disabled={isStartingRecording}
            onClick={() => toggleRecording(false, focusedSerial || undefined)}
            className={`h-7 px-2.5 rounded-md text-[12px] font-medium border flex items-center gap-1.5 whitespace-nowrap ${
              isStartingRecording
                ? 'opacity-70 cursor-wait bg-[var(--bg-card)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
                : captureStatus.is_recording
                  ? 'cursor-pointer bg-[var(--status-err-bg)] border-[var(--status-err-border)] text-[var(--status-err)]'
                  : 'cursor-pointer bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-primary)]'
            }`}
            title={
              pcAudioEnabled
                ? t(
                    'pc_rec_audio_active_notice',
                    'Enregistrement PC et Replay 30 s : vidéo H.264 + audio du jeu AAC (.mp4).',
                  )
                : t(
                    'rec_start_title',
                    'Enregistrer la fenêtre de jeu PC en vidéo H.264 (.mp4, 0 % charge tablette)',
                  )
            }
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
            id="btn-toggle-instant-replay"
            type="button"
            aria-pressed={instantReplay}
            onClick={toggleInstantReplay}
            className={`h-7 px-2 rounded-md text-[11.5px] font-medium border cursor-pointer whitespace-nowrap transition-colors ${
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
              id="btn-save-instant-replay"
              type="button"
              onClick={() => saveInstantReplay(false)}
              className="h-7 px-2.5 rounded-md text-[11.5px] font-semibold bg-[var(--cta-bg)] hover:bg-[var(--cta-bg-hover)] text-[var(--cta-text)] cursor-pointer whitespace-nowrap transition-colors"
              title={t('instant_replay_save_title', 'Sauvegarder les 30 dernières secondes en .mp4')}
            >
              {t('instant_replay_save_btn', 'Clip 30 s')}
            </button>
          )}
        </div>

        <div className="flex items-center gap-1.5 min-w-0">
          <button
            id="btn-open-capture-dir"
            type="button"
            onClick={openCaptureDir}
            className="h-7 px-2 rounded-md text-[11px] bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center gap-1.5 min-w-0 max-w-[200px] cursor-pointer"
            title={
              captureStatus.capture_dir
                ? `${t('btn_folder', 'Dossier')} : ${captureStatus.capture_dir}`
                : t('capture_dir_choose_prompt', 'Choisir le dossier de sauvegarde')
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
            title={t(
              'capture_dir_choose_another_title',
              'Choisir un autre dossier de sauvegarde (mémorisé automatiquement)',
            )}
          >
            {t('change_folder', 'Changer dossier')}
          </button>
        </div>
      </div>
    </section>
  );
};
