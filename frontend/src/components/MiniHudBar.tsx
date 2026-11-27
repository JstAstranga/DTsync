import React, { useEffect } from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync, useDtsyncTelemetry } from '../hooks/useDtsyncIpc';
import { IconCamera, IconMonitor } from './Icons';

export const MiniHudBar: React.FC = () => {
  const { t } = useI18n();
  const { vitals, liveFps } = useDtsyncTelemetry();
  const {
    isMiniHudMode,
    setMiniHudMode,
    isMirrorActive,
    toggleMirror,
    isScreenOff,
    toggleTabletScreen,
    takeScreenshotClipboard,
    togglePip,
    activeGameWindows,
    refreshActiveWindows,
    focusAccount,
  } = useDtsync();

  useEffect(() => {
    if (!isMiniHudMode) return;
    refreshActiveWindows();
    const timer = window.setInterval(refreshActiveWindows, 2500);
    return () => window.clearInterval(timer);
  }, [isMiniHudMode, refreshActiveWindows]);

  if (!isMiniHudMode) return null;

  const tempVal = vitals.temperature_c;
  const tempTone =
    typeof tempVal === 'number' && tempVal >= 41.5
      ? 'text-amber-300'
      : 'text-[var(--text-primary)]';

  return (
    <div
      id="mini-hud-bar"
      className="flex-1 min-h-0 bg-[var(--bg-base)] p-3 flex flex-col gap-2.5 overflow-y-auto"
    >
      <div className="rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] px-3 py-2 flex items-center justify-between gap-2 flex-wrap">
        <div className="flex items-center gap-3 text-[12px] tabular-nums flex-wrap">
          <span className="font-semibold text-[var(--accent)]">DTSync HUD</span>
          <span className="text-[var(--text-secondary)]">
            BAT{' '}
            <strong className="text-[var(--text-primary)]">
              {typeof vitals.battery_percent === 'number' ? `${vitals.battery_percent}%` : '--%'}
            </strong>
          </span>
          <span className="text-[var(--text-secondary)]">
            TMP{' '}
            <strong className={tempTone}>
              {typeof tempVal === 'number' ? `${tempVal.toFixed(1)} °C` : '-- °C'}
            </strong>
          </span>
          <span className="text-[var(--text-secondary)]">
            FPS{' '}
            <strong className="text-[var(--accent)]">
              {liveFps && liveFps !== '--' ? liveFps.replace(/\s*FPS$/i, '') : '--'}
            </strong>
          </span>
          <span className="text-[var(--text-secondary)]">
            LAT{' '}
            <strong className="text-[var(--text-primary)]">
              {typeof vitals.latency_ms === 'number' ? `${vitals.latency_ms} ms` : '-- ms'}
            </strong>
          </span>
        </div>

        <div className="flex items-center gap-1.5 flex-wrap">
          <button
            type="button"
            onClick={toggleMirror}
            className={`btn-mirror ${
              isMirrorActive ? 'active' : ''
            } h-7 px-2.5 rounded-md text-[11px] font-medium flex items-center gap-1 cursor-pointer`}
          >
            <IconMonitor size={12} />
            <span>
              {isMirrorActive
                ? t('btn_stop_mirror_label', 'Arrêter Miroir')
                : t('btn_mirror_label', 'Miroir')}
            </span>
          </button>

          <button
            type="button"
            onClick={toggleTabletScreen}
            className={`h-7 px-2.5 rounded-md text-[11px] font-medium border cursor-pointer ${
              isScreenOff
                ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-primary)]'
            }`}
          >
            {t('screen_off_label', 'Éteindre dalle tablette (Alt+O)')}
          </button>

          <button
            type="button"
            onClick={() => takeScreenshotClipboard()}
            className="h-7 px-2.5 rounded-md text-[11px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] flex items-center gap-1 cursor-pointer"
            title={t(
              'btn_screenshot_clipboard_title',
              'Copier une capture PNG directe dans le presse-papier',
            )}
          >
            <IconCamera size={12} className="text-[var(--accent)]" />
            <span>{t('btn_screenshot_clipboard', 'Copier PNG')}</span>
          </button>

          <button
            type="button"
            onClick={() => togglePip()}
            className="h-7 px-2.5 rounded-md text-[11px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer"
            title={t('btn_pip_toggle_title', 'Épingler la fenêtre active en coin')}
          >
            {t('btn_pip_toggle', 'PiP')}
          </button>

          <button
            id="btn-exit-mini-hud"
            type="button"
            onClick={() => setMiniHudMode(false)}
            className="h-7 px-3 rounded-md text-[11px] font-semibold bg-[var(--cta-bg)] hover:bg-[var(--cta-bg-hover)] text-[var(--cta-text)] cursor-pointer"
          >
            {t('btn_mini_hud_exit', 'Agrandir')}
          </button>
        </div>
      </div>

      <div className="rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] p-2.5 flex items-center gap-1.5 flex-wrap">
        {activeGameWindows.length === 0 ? (
          <span className="text-[12px] text-[var(--text-muted)]">
            {t('mini_hud_no_windows', 'Aucune fenêtre de jeu ouverte')}
          </span>
        ) : (
          activeGameWindows.map((win) => (
            <div
              key={win.hwnd}
              className={`flex items-center rounded-md border overflow-hidden ${
                win.is_foreground
                  ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
                  : 'bg-[var(--bg-card)] border-[var(--border-subtle)]'
              }`}
            >
              <button
                type="button"
                onClick={() => {
                  if (win.is_mirror) {
                    toggleMirror();
                  } else if (win.slot > 0) {
                    focusAccount(win.slot, win.slot);
                  }
                }}
                className="px-2.5 py-1 text-[11px] font-medium text-[var(--text-primary)] hover:text-[var(--accent)] flex items-center gap-1.5 cursor-pointer bg-transparent border-0"
              >
                <span
                  className={`w-1.5 h-1.5 rounded-full ${
                    win.is_foreground ? 'bg-[var(--status-ok)]' : 'bg-[var(--text-muted)]'
                  }`}
                />
                <span>{win.is_mirror ? t('btn_mirror_label', 'Miroir') : `F${win.slot}`}</span>
              </button>
              <button
                type="button"
                onClick={() => togglePip(win.is_mirror ? undefined : win.slot, !win.is_pip)}
                className={`px-1.5 py-1 text-[10.5px] border-l border-[var(--border-subtle)] cursor-pointer ${
                  win.is_pip
                    ? 'bg-[var(--accent)] text-[var(--cta-text)] font-semibold'
                    : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                }`}
                title={t('btn_pip_toggle_title', 'Épingler en PiP')}
              >
                PiP
              </button>
            </div>
          ))
        )}
      </div>
    </div>
  );
};
