import React, { useEffect, useMemo } from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync, useDtsyncTelemetry } from '../hooks/useDtsyncIpc';
import { getClassSwatchStyle, resolveAccountAlias, resolveAccountClass, type DofusClassMeta } from '../types/dtsync';
import { buildEffectiveDevices, isWifiConnection, sortAccountsByOrder } from '../utils/devices';
import { IconCamera, IconMonitor } from './Icons';
import { RecordingPill } from './RecordingPill';

const MiniHudTelemetryStrip: React.FC = React.memo(() => {
  const { t } = useI18n();
  const { vitals, liveFps } = useDtsyncTelemetry();
  const { isWifiMode, multiDevices, deviceInfo } = useDtsync();

  const tempVal = vitals.temperature_c;
  const tempTone =
    typeof tempVal === 'number' && tempVal >= 41.5
      ? 'text-[var(--status-warn)]'
      : 'text-[var(--text-primary)]';

  const hasConnectedDev =
    deviceInfo.is_connected || multiDevices.some((d) => d.is_connected && !d.is_paused);
  const hasWifi =
    isWifiMode ||
    multiDevices.some(
      (d) => d.is_connected && !d.is_paused && isWifiConnection(d.connection_type, d.serial),
    );
  const latVal = typeof vitals.latency_ms === 'number' ? vitals.latency_ms : null;
  const isHighLatency = latVal !== null && latVal >= 60;

  return (
    <div className="flex items-center gap-3 text-[12px] tabular-nums flex-wrap">
      <span className="inline-flex items-center gap-1.5 font-semibold text-[var(--accent)]">
        {hasConnectedDev && (
          <span
            id="mini-hud-net-dot"
            title={
              isHighLatency
                ? t('hud_net_high_lat', 'Latence Wi-Fi/USB élevée ({ms} ms)').replace(
                    '{ms}',
                    String(latVal),
                  )
                : hasWifi
                  ? 'Wi-Fi'
                  : 'USB'
            }
            className={`w-2 h-2 rounded-full ${
              isHighLatency ? 'bg-[var(--status-warn)]' : 'bg-[var(--status-ok)]'
            }`}
          />
        )}
        <span>DTSync HUD</span>
        {hasConnectedDev && (
          <span
            className={`px-1.5 py-0.5 rounded text-[10px] font-semibold border ${
              isHighLatency
                ? 'bg-[var(--status-warn-bg)] border-[var(--status-warn-border)] text-[var(--status-warn)]'
                : 'bg-[var(--bg-inset)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
            }`}
          >
            {hasWifi ? 'Wi-Fi' : 'USB'}
          </span>
        )}
      </span>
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
        <strong className={isHighLatency ? 'text-[var(--status-warn)]' : 'text-[var(--text-primary)]'}>
          {latVal !== null ? `${latVal} ms` : '-- ms'}
        </strong>
      </span>
    </div>
  );
});

export interface MiniHudBarProps {
  pcRecAudioEnabled?: boolean;
}

export const MiniHudBar: React.FC<MiniHudBarProps> = ({ pcRecAudioEnabled }) => {
  const { t } = useI18n();
  const {
    isMiniHudMode,
    setMiniHudMode,
    isMirrorActive,
    toggleMirror,
    focusMirror,
    deviceSourceFilter,
    targetDeviceSerial,
    deviceMirrorStates,
    isScreenOff,
    toggleTabletScreen,
    captureStatus,
    pcRecAudio,
    toggleRecording,
    takeScreenshotClipboard,
    togglePip,
    tileWindows,
    activateComfortMode,
    flushTabletRam,
    livePreviewDock,
    toggleLivePreviewDock,
    activeGameWindows,
    refreshActiveWindows,
    focusAccount,
    multiDevices,
    deviceInfo,
    accountsDetected,
    accountAliases,
    accountClasses,
    accountOrder,
    slotHotkeys,
  } = useDtsync();

  useEffect(() => {
    if (!isMiniHudMode) return;
    refreshActiveWindows();
    const timer = window.setInterval(refreshActiveWindows, 2500);
    return () => window.clearInterval(timer);
  }, [isMiniHudMode, refreshActiveWindows]);

  const activeMirrorSerial = useMemo(() => {
    if (deviceSourceFilter && deviceSourceFilter !== 'all' && deviceMirrorStates[deviceSourceFilter]) {
      return deviceSourceFilter;
    }
    const activeDev = multiDevices.find(
      (d) => deviceMirrorStates[d.serial] || d.is_mirror_active,
    );
    if (activeDev?.serial) return activeDev.serial;
    if (targetDeviceSerial) return targetDeviceSerial;
    return multiDevices[0]?.serial;
  }, [deviceSourceFilter, deviceMirrorStates, multiDevices, targetDeviceSerial]);

  const slotMetaMap = useMemo(() => {
    const map = new Map<
      number,
      { uid: number; serial: string; alias: string; classMeta?: DofusClassMeta }
    >();
    const devs = buildEffectiveDevices(multiDevices, deviceInfo, accountsDetected);
    let globalIdx = 1;
    for (const dev of devs) {
      const ready = sortAccountsByOrder(
        (dev.accounts || []).filter((a) => a.state === 'Ready' || a.action_type === 'launch'),
        accountOrder,
      );
      for (const acc of ready) {
        const uid = acc.user_id ?? (acc.slot - 1) * 10;
        const alias = resolveAccountAlias(
          accountAliases,
          dev.serial,
          uid,
          `${t('account_prefix', 'Compte')} ${acc.slot}`,
        );
        const classMeta = resolveAccountClass(accountClasses, dev.serial, uid);
        map.set(globalIdx, {
          uid,
          serial: dev.serial,
          alias,
          classMeta,
        });
        globalIdx += 1;
      }
    }
    return map;
  }, [multiDevices, deviceInfo, accountsDetected, accountAliases, accountClasses, accountOrder, t]);

  const resolvedAudioEnabled =
    pcRecAudioEnabled ?? Boolean(captureStatus.pc_rec_audio_enabled ?? pcRecAudio);

  if (!isMiniHudMode) return null;

  return (
    <div
      id="mini-hud-bar"
      className="flex-1 min-h-0 bg-[var(--bg-base)] p-3 flex flex-col gap-2.5 overflow-y-auto"
    >
      <div className="rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] px-3 py-2 flex items-center justify-between gap-2 flex-wrap">
        <MiniHudTelemetryStrip />

        <div className="flex items-center gap-1.5 flex-wrap">
          <RecordingPill
            active={isMiniHudMode}
            isRecording={captureStatus.is_recording}
            startedEpochMs={captureStatus.recording_started_epoch_ms}
            audioEnabled={resolvedAudioEnabled}
            onStop={() => toggleRecording(false, activeMirrorSerial || undefined)}
            title={
              resolvedAudioEnabled
                ? t(
                    'pc_rec_audio_pill_hint',
                    'Enregistrement actif avec audio du jeu AAC (cliquer pour arrêter)',
                  )
                : t('rec_stop_title', "Arrêter l'enregistrement vidéo")
            }
          />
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
            aria-pressed={isScreenOff}
            onClick={toggleTabletScreen}
            className={`h-7 px-2.5 rounded-md text-[11px] font-medium border cursor-pointer ${
              isScreenOff
                ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-primary)]'
            }`}
            title={
              isScreenOff
                ? t('screen_on_label', 'Rallumer dalle (Alt+O)')
                : t('screen_off_label', 'Éteindre dalle tablette (Alt+O)')
            }
          >
            {isScreenOff
              ? t('screen_on_short', 'Dalle ON (Alt+O)')
              : t('screen_off_short', 'Dalle OFF (Alt+O)')}
          </button>

          <button
            type="button"
            onClick={() => flushTabletRam()}
            className="h-7 px-2.5 rounded-md text-[11px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer"
            title={t('ram_flush_sub', 'Ferme les jeux fantômes et apps inactives sur la tablette sans toucher vos fenêtres ouvertes')}
          >
            {t('ram_flush_short', 'Purger RAM')}
          </button>

          <button
            type="button"
            onClick={toggleLivePreviewDock}
            className={`h-7 px-2.5 rounded-md text-[11px] font-medium border cursor-pointer ${
              livePreviewDock
                ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-primary)]'
            }`}
            title={t('live_preview_dock_sub', 'Aperçu vidéo en direct des fenêtres ouvertes (optionnel)')}
          >
            {t('live_preview_dock_short', 'Miniatures')}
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
            type="button"
            onClick={() => tileWindows('grid')}
            className="h-7 px-2.5 rounded-md text-[11px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer"
            title={t('tile_grid_title', 'Agencer toutes les fenêtres en grille')}
          >
            {t('btn_grid_short', 'Grille')}
          </button>

          <button
            type="button"
            onClick={() => tileWindows('focus')}
            className="h-7 px-2.5 rounded-md text-[11px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer"
            title={t('tile_focus_title', 'Mettre le compte principal en grand + vignettes')}
          >
            {t('btn_focus_short', 'Focus')}
          </button>

          <button
            type="button"
            onClick={activateComfortMode}
            className="h-7 px-2.5 rounded-md text-[11px] font-semibold bg-[var(--accent-muted)] hover:opacity-90 border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer transition-opacity"
            title={t('comfort_session_title', 'Active en 1 clic : Écran tablette OFF + Charge limitée 80% + Éco FPS arrière-plan')}
          >
            {t('btn_comfort_short', 'Confort')}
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
          activeGameWindows.map((win) => {
            const slotMeta = !win.is_mirror && win.slot > 0 ? slotMetaMap.get(win.slot) : undefined;
            const slotKey = slotHotkeys[win.slot] || `F${win.slot}`;
            const winLabel = win.is_mirror
              ? t('btn_mirror_label', 'Miroir')
              : slotMeta
                ? `${slotKey} · ${slotMeta.alias}`
                : slotKey;
            return (
              <div
                key={win.hwnd}
                className="flex items-center gap-1"
              >
                <button
                  type="button"
                  onClick={() => {
                    if (win.is_mirror) {
                      focusMirror(activeMirrorSerial);
                    } else if (win.slot > 0) {
                      focusAccount(
                        slotMeta?.uid ?? (win.slot === 1 ? 0 : win.slot),
                        win.slot,
                        slotMeta?.serial,
                      );
                    }
                  }}
                  title={slotMeta?.classMeta?.name ? `${winLabel} (${slotMeta.classMeta.name})` : winLabel}
                  className={`h-7 px-2.5 rounded-md border text-[11px] font-medium text-[var(--text-primary)] hover:text-[var(--accent)] flex items-center gap-1.5 cursor-pointer max-w-[180px] transition-colors ${
                    win.is_foreground
                      ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
                      : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)]'
                  }`}
                >
                  <span
                    className="w-1.5 h-1.5 rounded-full shrink-0"
                    style={
                      slotMeta?.classMeta
                        ? getClassSwatchStyle(slotMeta.classMeta)
                        : {
                            backgroundColor: win.is_foreground
                              ? 'var(--status-ok)'
                              : 'var(--text-muted)',
                          }
                    }
                  />
                  <span className="truncate">{winLabel}</span>
                </button>
                <button
                  type="button"
                  onClick={() =>
                    togglePip(
                      win.is_mirror
                        ? undefined
                        : (slotMeta?.uid ?? (win.slot === 1 ? 0 : win.slot)),
                      !win.is_pip,
                      win.is_mirror ? activeMirrorSerial : slotMeta?.serial,
                    )
                  }
                  className={`h-7 min-w-[28px] px-2 rounded-md text-[11px] border cursor-pointer transition-colors ${
                    win.is_pip
                      ? 'bg-[var(--accent)] border-[var(--accent)] text-[var(--cta-text)] font-semibold'
                      : 'bg-[var(--bg-inset)] border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                  }`}
                  title={t('btn_pip_toggle_title', 'Épingler en PiP')}
                >
                  PiP
                </button>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
};
