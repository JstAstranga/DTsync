import React, { useCallback } from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync, useDtsyncTelemetry } from '../hooks/useDtsyncIpc';
import { IconActivity, IconBook, IconShieldCheck, IconWifi } from './Icons';
import { RecordingPill } from './RecordingPill';
import { isWifiConnection } from '../utils/devices';
import { HeaderVitalsStrip } from './header/HeaderVitalsStrip';
import { HeaderThemeLangControls } from './header/HeaderThemeLangControls';

const BrandEmblem: React.FC = () => (
  <svg
    width="30"
    height="30"
    viewBox="0 0 30 30"
    fill="none"
    aria-hidden="true"
    className="shrink-0"
  >
    <rect
      x="1"
      y="1"
      width="28"
      height="28"
      rx="7"
      fill="var(--bg-inset)"
      stroke="var(--border-strong)"
      strokeWidth="1.25"
    />
    <rect x="6" y="6" width="8" height="8" rx="2" fill="var(--accent)" />
    <rect x="16" y="6" width="8" height="8" rx="2" fill="var(--text-secondary)" fillOpacity="0.45" />
    <rect x="6" y="16" width="8" height="8" rx="2" fill="var(--text-secondary)" fillOpacity="0.45" />
    <rect x="16" y="16" width="8" height="8" rx="2" fill="var(--accent)" fillOpacity="0.55" />
  </svg>
);

const HeaderThermalComfortBtn: React.FC<{ onActivate: () => void }> = React.memo(
  ({ onActivate }) => {
    const { t } = useI18n();
    const { vitals } = useDtsyncTelemetry();
    const tempVal = vitals.temperature_c;
    if (typeof tempVal !== 'number' || tempVal < 41.5) return null;
    return (
      <button
        id="btn-header-thermal-comfort"
        type="button"
        onClick={onActivate}
        className="h-8 px-2.5 rounded-md text-[11px] font-semibold bg-[var(--status-warn-bg)] hover:opacity-90 border border-[var(--status-warn-border)] text-[var(--status-warn)] flex items-center gap-1.5 cursor-pointer whitespace-nowrap shrink-0 transition-opacity"
        title={t(
          'thermal_warn_title',
          'Température élevée détectée : activer le mode Confort Session',
        )}
      >
        <span>{t('thermal_warn_pill', 'Chauffe : Confort')}</span>
      </button>
    );
  },
);

export const HeaderTelemetry: React.FC = () => {
  const { t } = useI18n();
  const {
    deviceInfo,
    multiDevices,
    isWifiMode,
    isScreenOff,
    toggleTabletScreen,
    captureStatus,
    pcRecAudio,
    usbDebugStatus,
    openModal,
    openWifiConnectModal,
    runHardwareDiagnostic,
    toggleRecording,
    activateComfortMode,
    flushTabletRam,
    isMiniHudMode,
    setMiniHudMode,
    showToast,
    updateAvailable,
  } = useDtsync();

  const handleFlushRamHeader = useCallback(() => {
    flushTabletRam();
  }, [flushTabletRam]);

  const connectedCount = multiDevices.filter((d) => d.is_connected && !d.is_paused).length;
  const primaryTitle =
    multiDevices.length > 0
      ? multiDevices[0].custom_name || multiDevices[0].model || multiDevices[0].serial
      : deviceInfo.is_connected
        ? deviceInfo.model || deviceInfo.serial
        : t('no_device_short', 'Aucun appareil');

  const hasWifiConnected =
    isWifiMode ||
    multiDevices.some(
      (d) =>
        d.is_connected &&
        !d.is_paused &&
        isWifiConnection(d.connection_type, d.serial),
    );

  const pcAudioEnabled = Boolean(captureStatus.pc_rec_audio_enabled ?? pcRecAudio);
  const usbReadyHeader = usbDebugStatus?.state === 'usb_ready';
  const usbUnauthHeader = usbDebugStatus?.state === 'unauthorized';

  return (
    <header className="shrink-0 bg-[var(--bg-panel)] border-b border-[var(--border-subtle)] px-3 xl:px-4 py-2 flex flex-col gap-1.5">
      <div className="flex flex-wrap items-center justify-between gap-x-2 gap-y-1.5 xl:gap-3 min-w-0">
        <div className="flex flex-wrap items-center gap-1.5 xl:gap-2 min-w-0">
          <div className="flex items-center gap-2 shrink-0 pr-0.5 xl:pr-1">
            <BrandEmblem />
            <div className="leading-tight">
              <div className="text-[14px] font-semibold text-[var(--text-primary)]">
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
            <span>{t('btn_cgu_short', 'CGU Ankama')}</span>
          </button>

          <button
            id="btn-open-usb-guide"
            type="button"
            onClick={() => openModal('usb-guide')}
            className="h-8 px-2 xl:px-3 rounded-md text-[12px] font-semibold bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-strong)] text-[var(--text-primary)] flex items-center gap-1.5 whitespace-nowrap shrink-0 cursor-pointer transition-colors"
            title={
              usbDebugStatus?.detail ||
              t('usb_guide', 'Tester le Débogage USB ou ouvrir le tutoriel')
            }
          >
            <IconBook size={14} className="text-[var(--accent)]" />
            <span>{t('usb_guide', 'Guide USB')}</span>
            {usbReadyHeader && (
              <span className="px-1.5 py-0.5 rounded bg-[var(--accent-muted)] border border-[var(--accent-border)] text-[var(--status-ok)] text-[11px] font-semibold">
                {t('usb_ok_badge', 'USB OK')}
              </span>
            )}
            {usbUnauthHeader && (
              <span className="px-1.5 py-0.5 rounded bg-[var(--status-warn-bg)] border border-[var(--status-warn-border)] text-[var(--status-warn)] text-[11px] font-semibold">
                {t('usb_auth_btn', 'Autoriser')}
              </span>
            )}
          </button>

          <button
            id="btn-header-wifi"
            type="button"
            onClick={openWifiConnectModal}
            className={`h-8 px-2 xl:px-3 rounded-md text-[12px] font-semibold flex items-center gap-1.5 cursor-pointer whitespace-nowrap shrink-0 transition-colors border ${
              hasWifiConnected
                ? 'bg-[var(--accent-muted)] hover:opacity-90 border-[var(--accent-border)] text-[var(--status-ok)]'
                : 'bg-[var(--accent-muted)]/70 hover:bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--text-primary)]'
            }`}
            title={t(
              'wifi_connect_title',
              'Connecter votre tablette ou téléphone en Wi-Fi (QR Code, Câble USB ou Code 6 chiffres)',
            )}
          >
            {hasWifiConnected && <span className="w-1.5 h-1.5 rounded-full bg-[var(--status-ok)]" />}
            <IconWifi
              size={14}
              className={hasWifiConnected ? 'text-[var(--status-ok)]' : 'text-[var(--accent)]'}
            />
            <span>
              {hasWifiConnected
                ? t('wifi_connected_btn', 'Wi-Fi connecté')
                : t('wifi_connect_btn', 'Connecter via Wi-Fi')}
            </span>
          </button>
        </div>

        <div className="flex flex-wrap items-center gap-1.5 shrink-0">
          <RecordingPill
            id="btn-header-rec-stop"
            active={!isMiniHudMode}
            isRecording={captureStatus.is_recording}
            startedEpochMs={captureStatus.recording_started_epoch_ms}
            audioEnabled={pcAudioEnabled}
            onStop={() => toggleRecording(false)}
            title={
              pcAudioEnabled
                ? t('pc_rec_audio_pill_hint', 'Enregistrement actif avec audio du jeu AAC (cliquer pour arrêter)')
                : t('rec_stop_title', "Arrêter l'enregistrement vidéo")
            }
          />

          {isScreenOff && (
            <button
              id="btn-header-screen-off"
              type="button"
              onClick={toggleTabletScreen}
              className="h-8 px-2.5 rounded-md text-[11px] font-semibold bg-[var(--accent-muted)] hover:opacity-90 border border-[var(--accent-border)] text-[var(--accent)] flex items-center gap-1 cursor-pointer whitespace-nowrap shrink-0 transition-opacity"
              title={t('screen_off_pill_title', "La dalle physique de l'appareil est éteinte (cliquer pour rallumer)")}
            >
              <span className="w-1.5 h-1.5 rounded-full bg-[var(--accent)]" />
              <span>{t('screen_off_pill', 'Dalle OFF')}</span>
            </button>
          )}

          <HeaderThermalComfortBtn onActivate={activateComfortMode} />

          <button
            id="btn-health-diagnostic"
            type="button"
            onClick={runHardwareDiagnostic}
            className="h-8 px-2 xl:px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center gap-1.5 cursor-pointer whitespace-nowrap transition-colors"
            title={t('health_diag_title', 'Vérifier câble USB, température et état du matériel')}
          >
            <IconActivity size={13} className="text-[var(--accent)]" />
            <span>{t('btn_diag_health', 'Santé')}</span>
          </button>

          <button
            id="btn-toggle-mini-hud"
            type="button"
            onClick={() => setMiniHudMode(true)}
            className="h-8 px-2 xl:px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--accent)] flex items-center gap-1 cursor-pointer whitespace-nowrap transition-colors"
            title={t('btn_mini_hud_title', 'Réduire en barre compacte HUD pour jouer')}
          >
            <span>{t('btn_mini_hud', 'Mini-HUD')}</span>
          </button>

          <button
            id="btn-header-shortcuts"
            type="button"
            onClick={() => openModal('shortcuts')}
            className="h-8 w-8 rounded-md text-[12px] font-semibold bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--accent)] flex items-center justify-center shrink-0 cursor-pointer transition-colors"
            title={t('shortcuts_btn_title', 'Raccourcis clavier & souris (?)')}
            aria-label={t('shortcuts_btn_title', 'Raccourcis clavier & souris')}
          >
            ?
          </button>

          <HeaderThemeLangControls
            updateAvailable={updateAvailable}
            onOpenUpdateModal={() => openModal('update')}
            showToast={showToast}
          />
        </div>
      </div>

      <HeaderVitalsStrip
        primaryTitle={primaryTitle}
        isAnyConnected={deviceInfo.is_connected || connectedCount > 0}
        connectedCount={connectedCount}
        onFlushRam={handleFlushRamHeader}
      />
    </header>
  );
};
