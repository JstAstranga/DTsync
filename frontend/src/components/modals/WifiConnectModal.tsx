import React from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsync, useDtsyncWifiDraft, type WifiTabMode } from '../../hooks/useDtsyncIpc';
import { IconQrCode, IconUsb, IconWifi, IconX } from '../Icons';
import { UsbBrandTutorialBlock, UsbDebugTestBanner } from './UsbOAuthShared';
import type { UsbDebugStatus } from '../../types/dtsync';
import { WifiQrTab } from './wifi/WifiQrTab';
import { WifiUsbTab } from './wifi/WifiUsbTab';
import { WifiManualLanTab } from './wifi/WifiManualLanTab';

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
  const {
    wifiPairIp,
    setWifiPairIp,
    wifiPort,
    setWifiPort,
    wifiPairCode,
    setWifiPairCode,
    wifiPairPort,
    setWifiPairPort,
  } = useDtsyncWifiDraft();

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
            <h3
              id="wifi-connect-modal-title"
              className="text-[14.5px] font-semibold text-[var(--text-primary)]"
            >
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
              ] as {
                id: WifiTabMode;
                label: string;
                btnId?: string;
                panelId: string;
                icon: React.ReactNode;
              }[]
            ).map((tab) => (
              <button
                key={tab.id}
                id={tab.btnId}
                type="button"
                role="tab"
                aria-selected={wifiTabMode === tab.id}
                aria-controls={tab.panelId}
                onClick={() => {
                  if (wifiTabMode === 'qr' && tab.id !== 'qr') {
                    sendAction('cancel_qr_pairing');
                  }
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
            <WifiQrTab
              qrData={qrData}
              qrStatus={qrStatus}
              onRegenerateQrCode={regenerateQrCode}
            />
          )}

          {wifiTabMode === 'auto' && (
            <WifiUsbTab
              effectiveUsbStatus={effectiveUsbStatus}
              hasWifiConnected={hasWifiConnected}
              activeWifiSerial={activeWifiSerial}
              isScanningLan={isScanningLan}
              lanScanResults={lanScanResults}
              onSendAction={sendAction}
              onCheckUsbDebugging={checkUsbDebugging}
              onDetectWifiIp={detectWifiIp}
              onStartLanDeviceScan={startLanDeviceScan}
              onPrefillManual={(ip, port, mode) => {
                setWifiPairIp(ip);
                setWifiPort(String(port));
                setWifiTabMode(mode);
              }}
              onConnectWifiDirect={connectWifiDirect}
            />
          )}

          {wifiTabMode === 'manual' && (
            <WifiManualLanTab
              wifiPairIp={wifiPairIp}
              setWifiPairIp={setWifiPairIp}
              wifiPairPort={wifiPairPort}
              setWifiPairPort={setWifiPairPort}
              wifiPairCode={wifiPairCode}
              setWifiPairCode={setWifiPairCode}
              wifiPort={wifiPort}
              setWifiPort={setWifiPort}
              onPairWirelessDebugging={pairWirelessDebugging}
              onConnectWifiDirect={connectWifiDirect}
            />
          )}

          <div
            id="modal-saved-devices-section"
            className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3.5 flex flex-col gap-2"
          >
            <div className="text-[12px] font-medium text-[var(--text-muted)]">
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
                        title={t('wifi_auto_boot_title', 'Reconnexion automatique au démarrage')}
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
                        className="min-h-[24px] px-2 py-1 rounded text-[11px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-[var(--status-err)] cursor-pointer"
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
