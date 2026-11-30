import React, { useEffect, useMemo } from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync, useDtsyncTelemetry } from '../hooks/useDtsyncIpc';
import { resolveAccountAlias, resolveAccountClass } from '../types/dtsync';
import { IconCamera, IconMonitor } from './Icons';

const MiniHudTelemetryStrip: React.FC = React.memo(() => {
  const { t } = useI18n();
  const { vitals, liveFps } = useDtsyncTelemetry();
  const { isWifiMode, multiDevices, deviceInfo } = useDtsync();

  const tempVal = vitals.temperature_c;
  const tempTone =
    typeof tempVal === 'number' && tempVal >= 41.5
      ? 'text-amber-300'
      : 'text-[var(--text-primary)]';

  const hasConnectedDev =
    deviceInfo.is_connected || multiDevices.some((d) => d.is_connected && !d.is_paused);
  const hasWifi =
    isWifiMode ||
    multiDevices.some(
      (d) =>
        d.is_connected &&
        !d.is_paused &&
        (d.serial.includes(':') || d.connection_type.toLowerCase().includes('wi-fi')),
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
              isHighLatency ? 'bg-amber-400' : 'bg-emerald-400'
            }`}
          />
        )}
        <span>DTSync HUD</span>
        {hasConnectedDev && (
          <span
            className={`px-1.5 py-0.5 rounded text-[10px] font-semibold border ${
              isHighLatency
                ? 'bg-amber-500/15 border-amber-500/45 text-amber-300'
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
        <strong className={isHighLatency ? 'text-amber-300' : 'text-[var(--text-primary)]'}>
          {latVal !== null ? `${latVal} ms` : '-- ms'}
        </strong>
      </span>
    </div>
  );
});

export const MiniHudBar: React.FC = () => {
  const { t } = useI18n();
  const {
    isMiniHudMode,
    setMiniHudMode,
    isMirrorActive,
    toggleMirror,
    isScreenOff,
    toggleTabletScreen,
    takeScreenshotClipboard,
    togglePip,
    tileWindows,
    activateComfortMode,
    activeGameWindows,
    refreshActiveWindows,
    focusAccount,
    multiDevices,
    deviceInfo,
    accountsDetected,
    accountAliases,
    accountClasses,
    accountOrder,
  } = useDtsync();

  useEffect(() => {
    if (!isMiniHudMode) return;
    refreshActiveWindows();
    const timer = window.setInterval(refreshActiveWindows, 2500);
    return () => window.clearInterval(timer);
  }, [isMiniHudMode, refreshActiveWindows]);

  const slotMetaMap = useMemo(() => {
    const map = new Map<
      number,
      { uid: number; serial: string; alias: string; color?: string; className?: string }
    >();
    const devs =
      multiDevices.length > 0
        ? multiDevices
        : deviceInfo.is_connected
          ? [{ serial: deviceInfo.serial || 'primary', accounts: accountsDetected }]
          : [];
    let globalIdx = 1;
    for (const dev of devs) {
      const ready = [...(dev.accounts || [])].filter(
        (a) => a.state === 'Ready' || a.action_type === 'launch',
      );
      if (accountOrder.length > 0) {
        ready.sort((a, b) => {
          const uidA = a.user_id ?? (a.slot - 1) * 10;
          const uidB = b.user_id ?? (b.slot - 1) * 10;
          const ia = accountOrder.indexOf(uidA);
          const ib = accountOrder.indexOf(uidB);
          if (ia === -1 && ib === -1) return a.slot - b.slot;
          if (ia === -1) return 1;
          if (ib === -1) return -1;
          return ia - ib;
        });
      }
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
          color: classMeta?.color,
          className: classMeta?.name,
        });
        globalIdx += 1;
      }
    }
    return map;
  }, [multiDevices, deviceInfo, accountsDetected, accountAliases, accountClasses, accountOrder, t]);

  if (!isMiniHudMode) return null;

  return (
    <div
      id="mini-hud-bar"
      className="flex-1 min-h-0 bg-[var(--bg-base)] p-3 flex flex-col gap-2.5 overflow-y-auto"
    >
      <div className="rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] px-3 py-2 flex items-center justify-between gap-2 flex-wrap">
        <MiniHudTelemetryStrip />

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
            {isScreenOff
              ? t('screen_on_label', 'Rallumer dalle (Alt+O)')
              : t('screen_off_label', 'Éteindre dalle tablette (Alt+O)')}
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
            const winLabel = win.is_mirror
              ? t('btn_mirror_label', 'Miroir')
              : slotMeta
                ? `F${win.slot} · ${slotMeta.alias}`
                : `F${win.slot}`;
            return (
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
                      focusAccount(
                        slotMeta?.uid ?? (win.slot === 1 ? 0 : win.slot),
                        win.slot,
                        slotMeta?.serial,
                      );
                    }
                  }}
                  title={slotMeta?.className ? `${winLabel} (${slotMeta.className})` : winLabel}
                  className="px-2.5 py-1 text-[11px] font-medium text-[var(--text-primary)] hover:text-[var(--accent)] flex items-center gap-1.5 cursor-pointer bg-transparent border-0 max-w-[180px]"
                >
                  <span
                    className="w-1.5 h-1.5 rounded-full shrink-0"
                    style={{
                      backgroundColor: slotMeta?.color
                        ? slotMeta.color
                        : win.is_foreground
                          ? 'var(--status-ok)'
                          : 'var(--text-muted)',
                    }}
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
                      slotMeta?.serial,
                    )
                  }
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
            );
          })
        )}
      </div>
    </div>
  );
};
