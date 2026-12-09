import React from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsyncTelemetry } from '../../hooks/useDtsyncIpc';

export interface HeaderVitalsStripProps {
  primaryTitle: string;
  isAnyConnected: boolean;
  connectedCount: number;
  onFlushRam: () => void;
}

export const HeaderVitalsStrip: React.FC<HeaderVitalsStripProps> = React.memo(
  ({ primaryTitle, isAnyConnected, connectedCount, onFlushRam }) => {
    const { t } = useI18n();
    const { vitals, liveFps } = useDtsyncTelemetry();
    const tempVal = vitals.temperature_c;
    const tempColor =
      typeof tempVal === 'number'
        ? tempVal >= 40.5
          ? 'var(--status-warn)'
          : tempVal <= 34.0
            ? 'var(--accent)'
            : 'var(--status-ok)'
        : 'var(--text-secondary)';
    const freeRamClean = vitals.free_ram_gb
      ? String(vitals.free_ram_gb).replace(/\s*(go|gb)$/i, '').trim()
      : '';
    const totalRamClean = vitals.ram_total_gb
      ? String(vitals.ram_total_gb).replace(/\s*(go|gb)$/i, '').trim()
      : '';
    const ramText = freeRamClean
      ? totalRamClean
        ? `${freeRamClean} / ${totalRamClean} Go`
        : `${freeRamClean} Go`
      : '-- Go';
    const ramLow = typeof vitals.ram_free_mb === 'number' && vitals.ram_free_mb < 1800;
    const ramCritical = typeof vitals.ram_free_mb === 'number' && vitals.ram_free_mb < 1100;
    const batCurrentMa = vitals.battery_current_ma;
    const batTitle =
      typeof batCurrentMa === 'number'
        ? `${t('vital_battery_title', 'Niveau de batterie')} (${batCurrentMa} mA)`
        : t('vital_battery_title', 'Niveau de batterie');

    return (
      <div className="flex flex-wrap xl:flex-nowrap items-center justify-between gap-x-2.5 gap-y-1 px-2.5 xl:px-3 py-1.5 rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)]">
        <div className="flex items-center gap-2 min-w-0">
          <span
            className={`w-2 h-2 rounded-full shrink-0 ${
              isAnyConnected ? 'bg-[var(--status-ok)]' : 'bg-[var(--text-muted)]'
            }`}
          />
          <span className="header-device-title text-[12px] font-medium text-[var(--text-primary)] truncate">
            {primaryTitle}
          </span>
          {connectedCount > 1 && (
            <span className="text-[11px] px-1.5 py-0.5 rounded bg-[var(--bg-card)] text-[var(--text-secondary)] tabular-nums shrink-0">
              +{connectedCount - 1}
            </span>
          )}
        </div>

        <div className="flex items-center gap-2 text-[12px] tabular-nums shrink-0 flex-wrap">
          <div
            className="vital-item flex items-center gap-1 whitespace-nowrap shrink-0 text-[var(--text-secondary)]"
            title={batTitle}
          >
            <span className="text-[var(--text-muted)]">BAT</span>
            <span id="vital-battery" className="font-semibold text-[var(--text-primary)]">
              {typeof vitals.battery_percent === 'number' ? `${vitals.battery_percent}%` : '--%'}
            </span>
            {vitals.bypass_charging_active ? (
              <span className="px-1.5 py-0.5 rounded bg-[var(--accent-muted)] text-[var(--accent)] text-[11px] font-semibold">
                {t('bat_bypass_0ma_badge', 'Bypass 0 mA')}
              </span>
            ) : vitals.is_battery_protected_80 ? (
              <span className="px-1.5 py-0.5 rounded bg-[var(--accent-muted)] text-[var(--accent)] text-[11px] font-semibold">
                {t('bat_limit80_badge', '80% Max')}
              </span>
            ) : vitals.is_charging ? (
              <span className="px-1.5 py-0.5 rounded bg-[var(--bg-card)] text-[var(--status-ok)] text-[11px] font-medium">
                {t('bat_charging_badge', 'Charge')}
              </span>
            ) : null}
          </div>

          <span className="text-[var(--border-strong)]">|</span>

          <div
            id="vital-temp-badge"
            className="vital-item flex items-center gap-1 whitespace-nowrap shrink-0"
            title={t('vital_temp_title', 'Température du matériel')}
          >
            <span className="text-[var(--text-muted)]">TMP</span>
            <span id="vital-temp" className="font-semibold" style={{ color: tempColor }}>
              {typeof tempVal === 'number' ? `${tempVal.toFixed(1)} °C` : '-- °C'}
            </span>
          </div>

          <span className="text-[var(--border-strong)]">|</span>

          <div
            className="vital-item flex items-center gap-1 whitespace-nowrap shrink-0 text-[var(--text-secondary)]"
            title={t('vital_cpu_title', 'Utilisation Processeur Tablette (CPU)')}
          >
            <span className="text-[var(--text-muted)]">CPU</span>
            <span id="vital-cpu" className="font-semibold text-[var(--text-primary)]">
              {typeof vitals.cpu_load_percent === 'number'
                ? `${Math.round(vitals.cpu_load_percent)}%`
                : '--'}
            </span>
          </div>

          <span className="text-[var(--border-strong)]">|</span>

          <div
            className="vital-item flex items-center gap-1 whitespace-nowrap shrink-0 text-[var(--text-secondary)]"
            title={t('vital_gpu_title', 'Utilisation Puce Graphique Tablette (GPU)')}
          >
            <span className="text-[var(--text-muted)]">GPU</span>
            <span id="vital-gpu" className="font-semibold text-[var(--text-primary)]">
              {typeof vitals.gpu_load_percent === 'number'
                ? `${Math.round(vitals.gpu_load_percent)}%`
                : '--'}
            </span>
          </div>

          <span className="text-[var(--border-strong)]">|</span>

          <div
            className="vital-item flex items-center gap-1.5 whitespace-nowrap shrink-0 text-[var(--text-secondary)]"
            title={t('vital_ram_title', 'Mémoire RAM disponible')}
          >
            <span className="text-[var(--text-muted)]">RAM</span>
            <span
              id="vital-ram"
              className="font-semibold"
              style={{
                color: ramCritical
                  ? 'var(--status-err)'
                  : ramLow
                    ? 'var(--status-warn)'
                    : 'var(--text-primary)',
              }}
            >
              {ramText}
            </span>
            {isAnyConnected && (
              <button
                id="btn-header-flush-ram"
                type="button"
                onClick={onFlushRam}
                className="px-1.5 py-0.5 min-h-[24px] rounded text-[11px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--accent)] cursor-pointer transition-colors"
                title={t(
                  'ram_flush_sub',
                  'Ferme les jeux fantômes et apps inactives sur la tablette sans toucher vos fenêtres ouvertes',
                )}
              >
                {t('ram_flush_short', 'Purger RAM')}
              </button>
            )}
          </div>

          <span className="text-[var(--border-strong)]">|</span>

          <div
            className="vital-item flex items-center gap-1 whitespace-nowrap shrink-0"
            title={t('vital_fps_title', 'Images par seconde (FPS)')}
          >
            <span className="text-[var(--text-muted)]">FPS</span>
            <span id="vital-fps" className="font-semibold text-[var(--accent)]">
              {liveFps && liveFps !== '--' ? liveFps.replace(/\s*FPS$/i, '') : '--'}
            </span>
          </div>

          <span className="text-[var(--border-strong)]">|</span>

          <div
            className="vital-item flex items-center gap-1 whitespace-nowrap shrink-0 text-[var(--text-secondary)]"
            title={t('vital_bandwidth_title', 'Débit vidéo & réseau en direct')}
          >
            <span className="text-[var(--text-muted)]">NET</span>
            <span id="vital-bandwidth" className="font-semibold text-[var(--text-primary)]">
              {vitals.live_bandwidth_mbps || '-- Mbps'}
            </span>
          </div>

          <span className="text-[var(--border-strong)]">|</span>

          <div
            className="vital-item flex items-center gap-1 whitespace-nowrap shrink-0 text-[var(--text-secondary)]"
            title={t('vital_latency_title', 'Latence & qualité réseau (Wi-Fi / USB)')}
          >
            <span className="text-[var(--text-muted)]">LAT</span>
            <span id="vital-latency" className="font-semibold text-[var(--text-primary)]">
              {typeof vitals.latency_ms === 'number' ? `${vitals.latency_ms} ms` : '-- ms'}
            </span>
          </div>
        </div>
      </div>
    );
  },
);
