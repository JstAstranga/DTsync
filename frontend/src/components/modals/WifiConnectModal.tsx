import React from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsync, type WifiTabMode } from '../../hooks/useDtsyncIpc';
import { clampPort } from '../../hooks/hotkeyUtils';
import { IconQrCode, IconRefresh, IconSearch, IconUsb, IconWifi, IconX } from '../Icons';
import { UsbBrandTutorialBlock, UsbDebugTestBanner } from './UsbOAuthShared';
import type { UsbDebugStatus } from '../../types/dtsync';

interface WifiConnectModalProps {
  effectiveUsbStatus: UsbDebugStatus;
  showUsbTutoInModal: boolean;
  setShowUsbTutoInModal: React.Dispatch<React.SetStateAction<boolean>>;
}

export const WifiConnectModal: React.FC<WifiConnectModalProps> = ({
  effectiveUsbStatus,
  showUsbTutoInModal,
  setShowUsbTutoInModal,
}) => {
  const { t } = useI18n();
  const {
    activeModal,
    closeModal,
    guideBrand,
    setGuideBrand,
    wifiTabMode,
    setWifiTabMode,
    wifiPairIp,
    setWifiPairIp,
    wifiPort,
    setWifiPort,
    wifiPairCode,
    setWifiPairCode,
    wifiPairPort,
    setWifiPairPort,
    detectWifiIp,
    connectWifiDirect,
    pairWirelessDebugging,
    regenerateQrCode,
    qrData,
    qrStatus,
    savedDevices,
    connectSavedDevice,
    deleteSavedDevice,
    toggleDeviceAutoConnect,
    lanScanResults,
    isScanningLan,
    startLanDeviceScan,
    multiDevices,
    sendAction,
    isTestingUsb,
    checkUsbDebugging,
    isWifiMode,
  } = useDtsync();

  if (activeModal !== 'wifi') return null;

  const activeWifiSerial =
    effectiveUsbStatus.wifi_serial ||
    multiDevices.find((d) => d.is_connected && d.serial.includes(':'))?.serial ||
    '';
  const hasWifiConnected = isWifiMode || Boolean(activeWifiSerial);

  return (
    <div className="modal-backdrop" onClick={closeModal}>
      <div
        id="wifi-connect-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="wifi-connect-modal-title"
        className="modal-panel max-w-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between">
          <div className="flex items-center gap-2">
            <IconWifi size={16} className="text-[var(--accent)]" />
            <h3 id="wifi-connect-modal-title" className="text-[14.5px] font-semibold text-[var(--text-primary)]">
              {t('wifi_modal_title', 'Connexion Wi-Fi sans fil')}
            </h3>
          </div>
          <button
            type="button"
            onClick={closeModal}
            aria-label={t('close_label', 'Fermer')}
            className="w-7 h-7 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] flex items-center justify-center cursor-pointer"
          >
            <IconX size={13} />
          </button>
        </div>

        <div className="modal-body-content p-4 flex flex-col gap-3.5 text-[12px]">
          {(wifiTabMode === 'auto' || effectiveUsbStatus.state !== 'not_detected') && (
            <UsbDebugTestBanner
              status={effectiveUsbStatus}
              isTesting={isTestingUsb}
              onTest={checkUsbDebugging}
              tutorialOpen={showUsbTutoInModal}
              onToggleTutorial={() => setShowUsbTutoInModal((v) => !v)}
              t={t}
            />
          )}

          {showUsbTutoInModal && (
            <div className="rounded-xl bg-[var(--bg-inset)] border border-[var(--border-subtle)] p-3 flex flex-col gap-2">
              <div className="text-[12px] font-semibold text-[var(--text-primary)]">
                Tutoriel : activer le Débogage USB sur votre tablette
              </div>
              <UsbBrandTutorialBlock
                guideBrand={guideBrand}
                setGuideBrand={setGuideBrand}
                t={t}
              />
            </div>
          )}

          <div
            role="tablist"
            aria-label={t('wifi_methods_tablist', 'Méthodes de connexion Wi-Fi')}
            className="grid grid-cols-3 gap-1.5 border-b border-[var(--border-subtle)] pb-2.5"
          >
            {(
              [
                {
                  id: 'qr',
                  label: '1. QR Code (Le plus facile)',
                  btnId: 'btn-wifi-tab-qr',
                  panelId: 'tab-wifi-qr-content',
                  icon: <IconQrCode size={13} />,
                },
                {
                  id: 'auto',
                  label: '2. Câble USB (1 clic)',
                  btnId: 'btn-wifi-tab-usb',
                  panelId: 'tab-wifi-usb-content',
                  icon: <IconUsb size={13} />,
                },
                {
                  id: 'manual',
                  label: '3. Code à 6 chiffres',
                  btnId: 'btn-wifi-tab-manual',
                  panelId: 'tab-wifi-manual-content',
                  icon: <IconWifi size={13} />,
                },
              ] as { id: WifiTabMode; label: string; btnId?: string; panelId: string; icon: React.ReactNode }[]
            ).map((tab) => (
              <button
                key={tab.id}
                id={tab.btnId}
                type="button"
                role="tab"
                aria-selected={wifiTabMode === tab.id}
                aria-controls={tab.panelId}
                onClick={() => {
                  setWifiTabMode(tab.id);
                  if (tab.id === 'qr') regenerateQrCode();
                }}
                className={`px-2.5 py-2 rounded-md text-[11.5px] font-medium border flex items-center justify-center gap-1.5 cursor-pointer transition-colors ${
                  wifiTabMode === tab.id
                    ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)] font-semibold'
                    : 'bg-[var(--bg-card)] border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                }`}
              >
                {tab.icon}
                <span className="truncate">{tab.label}</span>
              </button>
            ))}
          </div>

          {wifiTabMode === 'qr' && (
            <div
              id="tab-wifi-qr-content"
              role="tabpanel"
              aria-labelledby="btn-wifi-tab-qr"
              className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-4 grid grid-cols-1 sm:grid-cols-12 gap-4 items-center"
            >
              <div className="sm:col-span-5 flex flex-col items-center gap-2.5">
                <div
                  id="wifi-qr-svg-container"
                  className="w-40 h-40 rounded-xl bg-white p-2 flex items-center justify-center border border-[var(--border-strong)]"
                >
                  {qrData?.svg ? (
                    <img
                      src={`data:image/svg+xml;utf8,${encodeURIComponent(qrData.svg)}`}
                      alt="QR Code ADB"
                      className="w-full h-full object-contain"
                    />
                  ) : (
                    <span className="text-[11px] text-slate-600">Génération du QR...</span>
                  )}
                </div>

                <div className="flex items-center gap-2 text-[11px]">
                  <span className="px-2 py-0.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--accent)]">
                    {qrStatus === 'waiting'
                      ? 'En attente de scan'
                      : qrStatus === 'pairing'
                        ? 'Appairage...'
                        : qrStatus === 'connecting'
                          ? 'Connexion...'
                          : qrStatus === 'success'
                            ? 'Connecté !'
                            : 'Erreur scan'}
                  </span>
                  <button
                    type="button"
                    onClick={regenerateQrCode}
                    className="px-2.5 py-1 rounded bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] flex items-center gap-1 cursor-pointer"
                  >
                    <IconRefresh size={11} />
                    <span>Régénérer QR</span>
                  </button>
                </div>
              </div>

              <div className="sm:col-span-7 flex flex-col gap-2 text-left">
                <div className="text-[13px] font-semibold text-[var(--text-primary)]">
                  Méthode la plus simple (Android 11+)
                </div>
                <div className="text-[12px] text-[var(--text-secondary)] flex flex-col gap-1.5 leading-relaxed">
                  <div>
                    <strong className="text-[var(--text-primary)]">1.</strong> Sur votre tablette,
                    allez dans{' '}
                    <strong className="text-[var(--text-primary)]">
                      Paramètres &gt; Options pour les développeurs
                    </strong>
                    .
                  </div>
                  <div>
                    <strong className="text-[var(--text-primary)]">2.</strong> Activez{' '}
                    <strong className="text-[var(--text-primary)]">Débogage sans fil</strong>{' '}
                    puis touchez le texte pour entrer dans son menu.
                  </div>
                  <div>
                    <strong className="text-[var(--text-primary)]">3.</strong> Appuyez sur{' '}
                    <strong className="text-[var(--accent)]">
                      « Associer l&apos;appareil avec un code QR »
                    </strong>{' '}
                    et visez ce carré pour appairer automatiquement.
                  </div>
                </div>
                <div className="text-[11px] text-[var(--text-muted)] pt-1">
                  Astuce : le PC et la tablette doivent être sur le même Wi-Fi.
                </div>
              </div>
            </div>
          )}

          {wifiTabMode === 'auto' && (
            <div
              id="tab-wifi-usb-content"
              role="tabpanel"
              aria-labelledby="btn-wifi-tab-usb"
              className="flex flex-col gap-3"
            >
              <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-4 flex flex-col gap-3">
                <div className="text-[13px] font-semibold text-[var(--text-primary)]">
                  Passer en Wi-Fi avec votre câble USB en 3 clics, puis débrancher
                </div>

                <div className="flex flex-col gap-1.5 text-[12px] text-[var(--text-secondary)] leading-relaxed">
                  <div>
                    <strong className="text-[var(--text-primary)]">1.</strong> Branchez le câble
                    USB entre votre PC et votre tablette (le bandeau en haut doit afficher{' '}
                    <strong className="text-emerald-300">Débogage USB activé</strong>).
                  </div>
                  <div>
                    <strong className="text-[var(--text-primary)]">2.</strong> Cliquez sur le
                    bouton{' '}
                    <strong className="text-[var(--accent)]">
                      Activer le Wi-Fi maintenant
                    </strong>{' '}
                    ci-dessous.
                  </div>
                  <div>
                    <strong className="text-[var(--text-primary)]">3.</strong> Dès que la
                    confirmation verte apparaît,{' '}
                    <strong className="text-[var(--text-primary)]">
                      vous pouvez débrancher le câble USB
                    </strong>{' '}
                    et jouer sans fil.
                  </div>
                </div>

                <div className="pt-1 flex items-center gap-2 flex-wrap">
                  {hasWifiConnected && (
                    <div className="w-full rounded-lg bg-emerald-500/12 border border-emerald-500/40 px-3 py-2 flex items-center justify-between gap-2">
                      <span className="text-[12px] font-medium text-emerald-200">
                        Wi-Fi actif ({activeWifiSerial || 'connecté'}) : vous pouvez débrancher le
                        câble USB.
                      </span>
                      <button
                        type="button"
                        onClick={() => sendAction('disconnect_wifi')}
                        className="px-2.5 py-1 rounded text-[11px] font-medium bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer shrink-0"
                      >
                        Couper le Wi-Fi
                      </button>
                    </div>
                  )}

                  <button
                    id="btn-enable-wifi-usb-modal"
                    type="button"
                    onClick={() => sendAction('enable_wifi_mode')}
                    disabled={effectiveUsbStatus.state !== 'usb_ready'}
                    className={`px-3.5 py-2 rounded-lg text-[12px] font-semibold flex items-center gap-1.5 transition-colors ${
                      effectiveUsbStatus.state === 'usb_ready'
                        ? 'bg-[var(--cta-bg)] text-[var(--cta-text)] hover:bg-[var(--cta-bg-hover)] cursor-pointer'
                        : 'bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-muted)] opacity-60 cursor-not-allowed'
                    }`}
                  >
                    <IconWifi size={14} />
                    <span>Activer le Wi-Fi maintenant (puis débrancher)</span>
                  </button>

                  {effectiveUsbStatus.state !== 'usb_ready' && (
                    <button
                      type="button"
                      onClick={checkUsbDebugging}
                      className="px-3 py-2 rounded-lg text-[11.5px] font-medium bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer"
                    >
                      Retester le câble USB
                    </button>
                  )}
                </div>
              </div>

              <div
                id="wifi-scan-section"
                className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3.5 flex flex-col gap-2.5"
              >
                <div className="flex items-center justify-between gap-2">
                  <div>
                    <div className="font-semibold text-[var(--text-primary)]">
                      Rechercher sur le réseau Wi-Fi local (mDNS &amp; Port 5555)
                    </div>
                    <div className="text-[11px] text-[var(--text-muted)]">
                      Retrouve une tablette qui a déjà activé le Wi-Fi sur le même réseau
                    </div>
                  </div>

                  <div className="flex items-center gap-1.5 shrink-0">
                    <button
                      type="button"
                      onClick={detectWifiIp}
                      className="px-2.5 py-1.5 rounded-md text-[11px] bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
                    >
                      IP USB
                    </button>
                    <button
                      id="btn-scan-lan"
                      type="button"
                      onClick={startLanDeviceScan}
                      disabled={isScanningLan}
                      className="px-3 py-1.5 rounded-md text-[11px] font-semibold bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-strong)] text-[var(--text-primary)] flex items-center gap-1.5 cursor-pointer"
                    >
                      <IconSearch size={12} />
                      <span>{isScanningLan ? 'Analyse LAN...' : 'Scanner le réseau'}</span>
                    </button>
                  </div>
                </div>

                <div id="lan-devices-container" className="flex flex-col gap-1.5">
                  {lanScanResults.length === 0 ? (
                    <div className="text-[11px] text-[var(--text-muted)] py-1">
                      Aucun appareil détecté pour le moment. Utilisez « Activer le Wi-Fi
                      maintenant » ci-dessus ou lancez un scan.
                    </div>
                  ) : (
                    lanScanResults.map((item) => (
                      <div
                        key={`${item.ip}:${item.adb_port}`}
                        className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] px-3 py-2 flex items-center justify-between gap-2"
                      >
                        <div className="min-w-0">
                          <div className="font-semibold text-[var(--text-primary)] truncate">
                            {item.mdns_name || item.vendor || item.ip}
                          </div>
                          <div className="text-[10.5px] text-[var(--text-muted)] tabular-nums">
                            {item.ip}:{item.adb_port}{' '}
                            {item.latency_ms ? `• ${item.latency_ms}ms` : ''}
                          </div>
                        </div>
                        <div className="flex items-center gap-1.5">
                          <button
                            type="button"
                            onClick={() => {
                              setWifiPairIp(item.ip);
                              setWifiPort(String(item.adb_port || 5555));
                              setWifiTabMode('manual');
                            }}
                            className="px-2 py-1 rounded text-[10.5px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
                          >
                            Remplir IP
                          </button>
                          <button
                            type="button"
                            onClick={() => connectWifiDirect(item.ip, item.adb_port || 5555)}
                            className="px-2.5 py-1 rounded text-[10.5px] font-semibold bg-[var(--bg-card)] border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer"
                          >
                            {t('btn_connect', 'Connecter')}
                          </button>
                        </div>
                      </div>
                    ))
                  )}
                </div>
              </div>
            </div>
          )}

          {wifiTabMode === 'manual' && (
            <form
              id="tab-wifi-manual-content"
              role="tabpanel"
              aria-labelledby="btn-wifi-tab-manual"
              onSubmit={(e) => {
                e.preventDefault();
                pairWirelessDebugging(
                  wifiPairIp,
                  clampPort(wifiPairPort, 37000),
                  wifiPairCode,
                  clampPort(wifiPort, 5555),
                );
              }}
              className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-4 flex flex-col gap-3"
            >
              <div className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] p-3 flex flex-col gap-1.5 text-[12px] text-[var(--text-secondary)] leading-relaxed">
                <div className="font-semibold text-[var(--text-primary)]">
                  Comment obtenir le code à 6 chiffres sur votre tablette ?
                </div>
                <div>
                  <strong className="text-[var(--text-primary)]">1.</strong> Ouvrez{' '}
                  <strong className="text-[var(--text-primary)]">
                    Paramètres &gt; Options développeur &gt; Débogage sans fil
                  </strong>{' '}
                  (touchez le texte du menu, pas uniquement l&apos;interrupteur).
                </div>
                <div>
                  <strong className="text-[var(--text-primary)]">2.</strong> Touchez{' '}
                  <strong className="text-[var(--accent)]">
                    « Associer l&apos;appareil avec un code d&apos;association »
                  </strong>
                  .
                </div>
                <div>
                  <strong className="text-[var(--text-primary)]">3.</strong> Une fenêtre affiche{' '}
                  <strong className="text-[var(--text-primary)]">IP:Port</strong> (ex.{' '}
                  <code>192.168.1.45:37451</code>) et un{' '}
                  <strong className="text-[var(--text-primary)]">Code à 6 chiffres</strong> :
                  recopiez-les ci-dessous sans fermer la fenêtre Android.
                </div>
              </div>

              <div className="grid grid-cols-3 gap-2">
                <div>
                  <label htmlFor="wifi-pair-ip" className="block text-[11px] text-[var(--text-muted)] mb-1">
                    Adresse IP
                  </label>
                  <input
                    id="wifi-pair-ip"
                    type="text"
                    value={wifiPairIp}
                    onChange={(e) => setWifiPairIp(e.target.value)}
                    placeholder="192.168.1.45"
                    className="w-full h-8 px-2.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] font-mono text-[12px]"
                  />
                </div>
                <div>
                  <label htmlFor="wifi-pair-port" className="block text-[11px] text-[var(--text-muted)] mb-1">
                    Port d&apos;appairage
                  </label>
                  <input
                    id="wifi-pair-port"
                    type="text"
                    value={wifiPairPort}
                    onChange={(e) => setWifiPairPort(e.target.value)}
                    placeholder="37451"
                    className="w-full h-8 px-2.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] font-mono text-[12px]"
                  />
                </div>
                <div>
                  <label htmlFor="wifi-pair-code" className="block text-[11px] text-[var(--text-muted)] mb-1">
                    Code à 6 chiffres
                  </label>
                  <input
                    id="wifi-pair-code"
                    type="text"
                    value={wifiPairCode}
                    onChange={(e) => setWifiPairCode(e.target.value)}
                    placeholder="482910"
                    className="w-full h-8 px-2.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] font-mono text-[12px]"
                  />
                </div>
              </div>

              <div className="flex items-center gap-2 pt-0.5">
                <div className="flex items-center gap-1.5">
                  <label htmlFor="wifi-adb-port" className="text-[11px] text-[var(--text-muted)]">Port ADB :</label>
                  <input
                    id="wifi-adb-port"
                    type="text"
                    value={wifiPort}
                    onChange={(e) => setWifiPort(e.target.value)}
                    className="w-20 h-8 px-2 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] font-mono text-[12px]"
                  />
                </div>

                <button
                  type="submit"
                  className="ml-auto px-3 py-1.5 rounded-md text-[11.5px] font-semibold bg-[var(--cta-bg)] text-[var(--cta-text)] hover:bg-[var(--cta-bg-hover)] cursor-pointer"
                >
                  {t('wifi_pair_connect_btn', 'Appairer & Connecter')}
                </button>

                <button
                  type="button"
                  onClick={() =>
                    connectWifiDirect(wifiPairIp, clampPort(wifiPort, 5555))
                  }
                  className="px-3 py-1.5 rounded-md text-[11.5px] font-medium bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer"
                >
                  {t('wifi_direct_connect_btn', 'Connexion Directe')}
                </button>
              </div>
            </form>
          )}

          <div
            id="modal-saved-devices-section"
            className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3.5 flex flex-col gap-2"
          >
            <div className="text-[10.5px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
              {t('saved_devices_title', 'AUTRES APPAREILS ENREGISTRÉS')} ({savedDevices.length})
            </div>
            {savedDevices.length === 0 ? (
              <div className="text-[11px] text-[var(--text-muted)]">
                Aucun appareil enregistré.
              </div>
            ) : (
              <div className="flex flex-col gap-1.5">
                {savedDevices.map((sd) => (
                  <div
                    key={sd.id}
                    className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] px-3 py-2 flex items-center justify-between gap-2"
                  >
                    <div>
                      <div className="font-semibold text-[var(--text-primary)]">
                        {sd.name || sd.model || sd.ip}
                      </div>
                      <div className="text-[10.5px] text-[var(--text-muted)] tabular-nums">
                        {sd.ip}:{sd.port}
                      </div>
                    </div>
                    <div className="flex items-center gap-1.5">
                      <button
                        id={`btn-modal-auto-connect-${sd.id}`}
                        type="button"
                        aria-pressed={sd.auto_connect}
                        onClick={() => toggleDeviceAutoConnect(sd.id, !sd.auto_connect)}
                        className={`px-2 py-1 rounded text-[11px] font-medium border cursor-pointer transition-colors ${
                          sd.auto_connect
                            ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                            : 'bg-[var(--bg-card)] border-[var(--border-subtle)] text-[var(--text-muted)]'
                        }`}
                        title="Reconnexion automatique au démarrage"
                      >
                        {sd.auto_connect ? 'Auto: ON' : 'Auto: OFF'}
                      </button>
                      <button
                        type="button"
                        onClick={() => connectSavedDevice(sd)}
                        className="px-2.5 py-1 rounded text-[11px] font-medium bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--accent)] cursor-pointer"
                      >
                        {t('btn_connect', 'Connecter')}
                      </button>
                      <button
                        type="button"
                        onClick={() => deleteSavedDevice(sd.id)}
                        className="px-2 py-1 rounded text-[11px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-red-400 cursor-pointer"
                      >
                        {t('btn_forget', 'Oublier')}
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
