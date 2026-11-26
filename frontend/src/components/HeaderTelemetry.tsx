import React, { useEffect, useState } from 'react';
import { useTheme } from './ThemeProvider';
import { useI18n } from './I18nProvider';
import { useDtsync, useDtsyncTelemetry } from '../hooks/useDtsyncIpc';
import { LEGACY_THEME_OPTIONS } from '../theme/themes';
import { IconActivity, IconBook, IconDiscord, IconHeart, IconShieldCheck, IconStop, IconWifi } from './Icons';
import { postIpcAction } from '../utils/storage';
import brandIconUrl from '../assets/brand_icon.png';
import type { LangCode, ThemeId } from '../types/dtsync';

const DISCORD_HANDLE = 'jstastranger';
const PAYPAL_DONATE_URL =
  'https://www.paypal.com/cgi-bin/webscr?cmd=_xclick&business=seinsi%40live.fr&item_name=Support%20DTSync&currency_code=EUR';

function formatElapsed(startMs: number | null): string {
  if (!startMs) return '00:00';
  const secs = Math.max(0, Math.floor((Date.now() - startMs) / 1000));
  const mm = String(Math.floor(secs / 60)).padStart(2, '0');
  const ss = String(secs % 60).padStart(2, '0');
  return `${mm}:${ss}`;
}

export const HeaderTelemetry: React.FC = () => {
  const { theme, setTheme } = useTheme();
  const { lang, setLang, t } = useI18n();
  const { vitals, liveFps } = useDtsyncTelemetry();
  const {
    deviceInfo,
    multiDevices,
    isWifiMode,
    captureStatus,
    usbDebugStatus,
    openModal,
    openWifiConnectModal,
    runHardwareDiagnostic,
    toggleRecording,
    showToast,
    updateAvailable,
  } = useDtsync();

  const handleOpenDonate = () => {
    if (window.ipc || window.chrome?.webview) {
      postIpcAction('open_external_url', { id: 'paypal_donate' });
    } else {
      window.open(PAYPAL_DONATE_URL, '_blank', 'noopener,noreferrer');
    }
    showToast(
      t('toast_donate_opened', 'Page de don PayPal ouverte (seinsi@live.fr)'),
      'info',
    );
  };

  const handleCopyDiscord = async () => {
    try {
      await navigator.clipboard.writeText(DISCORD_HANDLE);
    } catch {
      const ta = document.createElement('textarea');
      ta.value = DISCORD_HANDLE;
      ta.style.position = 'fixed';
      ta.style.opacity = '0';
      document.body.appendChild(ta);
      ta.select();
      document.execCommand('copy');
      document.body.removeChild(ta);
    }
    showToast(
      t('toast_discord_copied', 'Pseudo Discord copié : jstastranger'),
      'success',
    );
  };

  const [, setTick] = useState(0);
  useEffect(() => {
    if (!captureStatus.is_recording) return;
    const id = window.setInterval(() => setTick((n) => n + 1), 1000);
    return () => window.clearInterval(id);
  }, [captureStatus.is_recording]);

  const tempVal = vitals.temperature_c;
  const tempColor =
    typeof tempVal === 'number'
      ? tempVal >= 40.5
        ? '#F59E0B'
        : tempVal <= 34.0
          ? '#00F5D4'
          : '#10B981'
      : 'var(--text-secondary)';

  const connectedCount = multiDevices.filter((d) => d.is_connected && !d.is_paused).length;
  const primaryTitle =
    multiDevices.length > 0
      ? multiDevices[0].custom_name || multiDevices[0].model || multiDevices[0].serial
      : deviceInfo.is_connected
        ? deviceInfo.model || deviceInfo.serial
        : t('no_device_short', 'Aucun appareil');

  const ramText = vitals.free_ram_gb
    ? /go|gb/i.test(String(vitals.free_ram_gb))
      ? vitals.free_ram_gb
      : `${vitals.free_ram_gb} Go`
    : '-- Go';

  const hasWifiConnected =
    isWifiMode ||
    multiDevices.some(
      (d) =>
        d.is_connected &&
        !d.is_paused &&
        (d.serial.includes(':') || d.connection_type.toLowerCase().includes('wi-fi')),
    );

  const usbReadyHeader = usbDebugStatus?.state === 'usb_ready';
  const usbUnauthHeader = usbDebugStatus?.state === 'unauthorized';

  return (
    <header className="shrink-0 bg-[var(--bg-panel)] border-b border-[var(--border-subtle)] px-3 xl:px-4 py-2 flex flex-col gap-1.5">
      <div className="flex items-center justify-between gap-2 xl:gap-3 min-w-0">
        <div className="flex items-center gap-1.5 xl:gap-2 min-w-0">
          <div className="flex items-center gap-2 shrink-0 pr-0.5 xl:pr-1">
            <img
              src={brandIconUrl}
              alt="DTSync"
              className="w-8 h-8 rounded-lg object-contain shrink-0"
            />
            <div className="leading-tight">
              <div className="text-[14px] font-semibold tracking-tight text-[var(--text-primary)]">
                DTSync
              </div>
              <div className="text-[11px] text-[var(--text-muted)]">
                {t('subtitle_multi', 'Multi-Comptes')}
              </div>
            </div>
          </div>

          <button
            id="btn-open-fairplay"
            type="button"
            onClick={() => openModal('fairplay')}
            className="h-8 px-2 xl:px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center gap-1.5 whitespace-nowrap shrink-0 cursor-pointer transition-colors"
            title={t('fairplay_badge', '100% Conforme CGU Ankama')}
          >
            <IconShieldCheck size={13} className="text-[var(--status-ok)]" />
            <span>100% CGU</span>
          </button>

          <button
            id="btn-open-usb-guide"
            type="button"
            onClick={() => openModal('usb-guide')}
            className="h-8 px-2 xl:px-3 rounded-md text-[12px] xl:text-[12.5px] font-semibold bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-strong)] text-[var(--text-primary)] flex items-center gap-1.5 whitespace-nowrap shrink-0 cursor-pointer transition-colors"
            title={
              usbDebugStatus?.detail ||
              t('usb_guide', 'Tester le Débogage USB ou ouvrir le tutoriel')
            }
          >
            <IconBook size={14} className="text-[var(--accent)]" />
            <span>{t('usb_guide', 'Guide USB')}</span>
            {usbReadyHeader && (
              <span className="px-1.5 py-0.5 rounded bg-emerald-500/15 border border-emerald-500/35 text-emerald-300 text-[10.5px] font-semibold">
                USB OK
              </span>
            )}
            {usbUnauthHeader && (
              <span className="px-1.5 py-0.5 rounded bg-amber-500/15 border border-amber-500/35 text-amber-300 text-[10.5px] font-semibold">
                {t('usb_auth_btn', 'Autoriser')}
              </span>
            )}
          </button>

          <button
            id="btn-header-wifi"
            type="button"
            onClick={openWifiConnectModal}
            className={`h-8 px-2 xl:px-3 rounded-md text-[12px] xl:text-[12.5px] font-semibold flex items-center gap-1.5 cursor-pointer whitespace-nowrap shrink-0 transition-colors border ${
              hasWifiConnected
                ? 'bg-emerald-500/12 hover:bg-emerald-500/18 border-emerald-500/45 text-emerald-300'
                : 'bg-[var(--accent-muted)]/70 hover:bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--text-primary)]'
            }`}
            title="Connecter votre tablette ou téléphone en Wi-Fi (QR Code, Câble USB ou Code 6 chiffres)"
          >
            {hasWifiConnected && <span className="w-1.5 h-1.5 rounded-full bg-emerald-400" />}
            <IconWifi
              size={14}
              className={hasWifiConnected ? 'text-emerald-300' : 'text-[var(--accent)]'}
            />
            <span>
              {hasWifiConnected
                ? t('wifi_connected_btn', 'Wi-Fi connecté')
                : t('wifi_connect_btn', 'Connecter via Wi-Fi')}
            </span>
          </button>
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          {captureStatus.is_recording && (
            <button
              type="button"
              onClick={() => toggleRecording(false)}
              className="h-8 px-2.5 rounded-md text-[12px] font-semibold bg-red-500/15 border border-red-500/50 text-red-300 flex items-center gap-1.5 cursor-pointer tabular-nums"
              title="Arrêter l'enregistrement vidéo"
            >
              <span className="w-2 h-2 rounded-full bg-red-400 animate-pulse" />
              <span>REC {formatElapsed(captureStatus.recording_started_epoch_ms)}</span>
              <IconStop size={11} />
            </button>
          )}

          <div className="flex items-center gap-1 xl:gap-1.5 mr-1 xl:mr-3">
            <button
              id="btn-header-discord"
              type="button"
              onClick={handleCopyDiscord}
              className="h-8 px-2 xl:px-2.5 rounded-md text-[11.5px] xl:text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] hover:border-[#7984F5]/45 text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center gap-1.5 cursor-pointer whitespace-nowrap shrink-0 transition-colors"
              title={t('discord_badge_title', 'Discord : jstastranger (cliquer pour copier)')}
            >
              <IconDiscord size={13} className="text-[#7984F5]" />
              <span>{DISCORD_HANDLE}</span>
            </button>

            <button
              id="btn-header-donate"
              type="button"
              onClick={handleOpenDonate}
              className="h-8 px-2 xl:px-2.5 rounded-md text-[11.5px] xl:text-[12px] font-semibold bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] hover:border-rose-400/45 text-[var(--text-primary)] flex items-center gap-1.5 cursor-pointer whitespace-nowrap shrink-0 transition-colors"
              title={t('btn_donate_title', 'Soutenir via PayPal (seinsi@live.fr)')}
            >
              <IconHeart size={13} className="text-rose-400" />
              <span>{t('btn_donate', 'Donate')}</span>
            </button>
          </div>

          <button
            id="btn-health-diagnostic"
            type="button"
            onClick={runHardwareDiagnostic}
            className="h-8 px-2 xl:px-2.5 rounded-md text-[11.5px] xl:text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center gap-1.5 cursor-pointer whitespace-nowrap transition-colors"
            title="Vérifier câble USB, température et état du matériel"
          >
            <IconActivity size={13} className="text-[var(--accent)]" />
            <span>{t('btn_diag_health', 'Santé')}</span>
          </button>

          <button
            id="btn-header-shortcuts"
            type="button"
            onClick={() => openModal('shortcuts')}
            className="h-8 w-8 rounded-md text-[12.5px] font-bold bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--accent)] flex items-center justify-center shrink-0 cursor-pointer transition-colors"
            title="Raccourcis clavier & souris (?)"
            aria-label="Raccourcis clavier"
          >
            ?
          </button>

          {updateAvailable && (
            <button
              id="btn-header-update"
              type="button"
              onClick={() => postIpcAction('open_external_url', { id: 'github_releases' })}
              className="h-8 px-2 rounded-md text-[11px] font-semibold bg-emerald-500/15 hover:bg-emerald-500/22 border border-emerald-500/45 text-emerald-300 flex items-center gap-1 whitespace-nowrap shrink-0 cursor-pointer transition-colors"
              title={`Nouvelle version v${updateAvailable.version} disponible sur GitHub`}
            >
              <span>↑ v{updateAvailable.version}</span>
            </button>
          )}

          <select
            id="header-theme-select"
            value={theme}
            onChange={(e) => setTheme(e.target.value as ThemeId)}
            aria-label="Thème de l'interface"
            className="h-8 px-2 rounded-md text-[11.5px] xl:text-[12px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:border-[var(--border-strong)] cursor-pointer"
          >
            {LEGACY_THEME_OPTIONS.map((opt) => (
              <option key={opt.id} value={opt.id}>
                {opt.id === 'obsidian' ? t('themes_default_opt', opt.selectLabel) : opt.selectLabel}
              </option>
            ))}
          </select>

          <div className="hidden" aria-hidden="true">
            <button id="theme-btn-obsidian" type="button" onClick={() => setTheme('obsidian')} />
            <button id="theme-btn-amakna" type="button" onClick={() => setTheme('amakna')} />
            <button id="theme-btn-bonta" type="button" onClick={() => setTheme('bonta')} />
            <button id="theme-btn-brakmar" type="button" onClick={() => setTheme('brakmar')} />
            <button id="theme-btn-pandala" type="button" onClick={() => setTheme('pandala')} />
          </div>

          <div
            className="flex items-center bg-[var(--bg-inset)] border border-[var(--border-subtle)] rounded-md p-0.5"
            role="group"
            aria-label="Langue"
          >
            {(['fr', 'en', 'es'] as LangCode[]).map((code) => {
              const active = lang === code;
              return (
                <button
                  key={code}
                  id={`btn-lang-${code}`}
                  type="button"
                  onClick={() => setLang(code)}
                  className={`px-2 py-0.5 rounded text-[11px] font-semibold uppercase transition-colors cursor-pointer ${
                    active
                      ? 'bg-[var(--bg-card)] text-[var(--accent)] border border-[var(--border-subtle)]'
                      : 'text-[var(--text-muted)] hover:text-[var(--text-primary)] border border-transparent'
                  }`}
                >
                  {code.toUpperCase()}
                </button>
              );
            })}
          </div>
        </div>
      </div>

      {/* Live Hardware Telemetry Strip */}
      <div className="flex flex-wrap xl:flex-nowrap items-center justify-between gap-x-2.5 gap-y-1 px-2.5 xl:px-3 py-1.5 rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)]">
        <div className="flex items-center gap-2 min-w-0">
          <span
            className={`w-2 h-2 rounded-full shrink-0 ${
              deviceInfo.is_connected || connectedCount > 0
                ? 'bg-[var(--status-ok)]'
                : 'bg-[var(--text-muted)]'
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

        <div className="flex items-center gap-2 text-[12px] tabular-nums shrink-0">
          <div
            className="vital-item flex items-center gap-1 whitespace-nowrap shrink-0 text-[var(--text-secondary)]"
            title={t('vital_battery_title', 'Niveau de batterie')}
          >
            <span className="text-[var(--text-muted)]">BAT</span>
            <span id="vital-battery" className="font-semibold text-[var(--text-primary)]">
              {typeof vitals.battery_percent === 'number' ? `${vitals.battery_percent}%` : '--%'}
            </span>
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
            className="vital-item flex items-center gap-1 whitespace-nowrap shrink-0 text-[var(--text-secondary)]"
            title={t('vital_ram_title', 'Mémoire RAM disponible')}
          >
            <span className="text-[var(--text-muted)]">RAM</span>
            <span id="vital-ram" className="font-semibold text-[var(--text-primary)]">
              {ramText}
            </span>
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
    </header>
  );
};
