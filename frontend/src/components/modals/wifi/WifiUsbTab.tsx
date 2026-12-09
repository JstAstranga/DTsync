import React from 'react';
import { useI18n } from '../../I18nProvider';
import { IconSearch, IconWifi } from '../../Icons';
import type { WifiTabMode } from '../../../hooks/useDtsyncIpc';
import type { DiscoveredLanDevice, UsbDebugStatus } from '../../../types/dtsync';

export interface WifiUsbTabProps {
  effectiveUsbStatus: UsbDebugStatus;
  hasWifiConnected: boolean;
  activeWifiSerial: string;
  isScanningLan: boolean;
  lanScanResults: DiscoveredLanDevice[];
  onSendAction: (action: string, payload?: Record<string, unknown>) => void;
  onCheckUsbDebugging: () => void;
  onDetectWifiIp: () => void;
  onStartLanDeviceScan: () => void;
  onPrefillManual: (ip: string, port: number, mode: WifiTabMode) => void;
  onConnectWifiDirect: (ip: string, port: number) => void;
}

export const WifiUsbTab: React.FC<WifiUsbTabProps> = ({
  effectiveUsbStatus,
  hasWifiConnected,
  activeWifiSerial,
  isScanningLan,
  lanScanResults,
  onSendAction,
  onCheckUsbDebugging,
  onDetectWifiIp,
  onStartLanDeviceScan,
  onPrefillManual,
  onConnectWifiDirect,
}) => {
  const { t } = useI18n();

  const renderToken = (template: string, token: string, replacement: React.ReactNode) =>
    template.split(token).map((part, idx, arr) => (
      <React.Fragment key={idx}>
        {part}
        {idx < arr.length - 1 ? replacement : null}
      </React.Fragment>
    ));

  return (
    <div
      id="tab-wifi-usb-content"
      role="tabpanel"
      aria-labelledby="btn-wifi-tab-usb"
      className="flex flex-col gap-3"
    >
      <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-4 flex flex-col gap-3">
        <div className="text-[13px] font-semibold text-[var(--text-primary)]">
          {t('wifi_usb_title', 'Passer en Wi-Fi avec votre câble USB en 3 clics, puis débrancher')}
        </div>

        <div className="flex flex-col gap-1.5 text-[12px] text-[var(--text-secondary)] leading-relaxed">
          <div>
            <strong className="text-[var(--text-primary)]">1.</strong>{' '}
            {renderToken(
              t(
                'wifi_usb_step1',
                'Branchez le câble USB entre votre PC et votre tablette (le bandeau en haut doit afficher {status}).',
              ),
              '{status}',
              <strong className="text-[var(--status-ok)]">
                {t('usb_debug_enabled_short', 'Débogage USB activé')}
              </strong>,
            )}
          </div>
          <div>
            <strong className="text-[var(--text-primary)]">2.</strong>{' '}
            {renderToken(
              t('wifi_usb_step2', 'Cliquez sur le bouton {btn} ci-dessous.'),
              '{btn}',
              <strong className="text-[var(--accent)]">
                {t('wifi_usb_enable_short', 'Activer le Wi-Fi maintenant')}
              </strong>,
            )}
          </div>
          <div>
            <strong className="text-[var(--text-primary)]">3.</strong>{' '}
            {renderToken(
              t(
                'wifi_usb_step3',
                'Dès que la confirmation verte apparaît, {unplug} et jouer sans fil.',
              ),
              '{unplug}',
              <strong className="text-[var(--text-primary)]">
                {t('wifi_usb_unplug_bold', 'vous pouvez débrancher le câble USB')}
              </strong>,
            )}
          </div>
        </div>

        <div className="pt-1 flex items-center gap-2 flex-wrap">
          {hasWifiConnected && (
            <div className="w-full rounded-lg bg-[var(--status-ok-bg)] border border-[var(--status-ok-border)] px-3 py-2 flex items-center justify-between gap-2">
              <span className="text-[12px] font-medium text-[var(--status-ok)]">
                {t(
                  'wifi_usb_active_banner',
                  'Wi-Fi actif ({serial}) : vous pouvez débrancher le câble USB.',
                ).replace(
                  '{serial}',
                  activeWifiSerial || t('wifi_usb_connected_fallback', 'connecté'),
                )}
              </span>
              <button
                type="button"
                onClick={() => onSendAction('disconnect_wifi')}
                className="px-2.5 py-1 rounded text-[11px] font-medium bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer shrink-0"
              >
                {t('wifi_usb_disconnect_btn', 'Couper le Wi-Fi')}
              </button>
            </div>
          )}

          <button
            id="btn-enable-wifi-usb-modal"
            type="button"
            onClick={() => onSendAction('enable_wifi_mode')}
            disabled={effectiveUsbStatus.state !== 'usb_ready'}
            className={`px-3.5 py-2 rounded-lg text-[12px] font-semibold flex items-center gap-1.5 transition-colors ${
              effectiveUsbStatus.state === 'usb_ready'
                ? 'bg-[var(--cta-bg)] text-[var(--cta-text)] hover:bg-[var(--cta-bg-hover)] cursor-pointer'
                : 'bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-muted)] opacity-60 cursor-not-allowed'
            }`}
          >
            <IconWifi size={14} />
            <span>
              {t('wifi_usb_enable_btn', 'Activer le Wi-Fi maintenant (puis débrancher)')}
            </span>
          </button>

          {effectiveUsbStatus.state !== 'usb_ready' && (
            <button
              type="button"
              onClick={onCheckUsbDebugging}
              className="px-3 py-2 rounded-lg text-[11.5px] font-medium bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer"
            >
              {t('wifi_usb_retest_btn', 'Retester le câble USB')}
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
              {t('wifi_lan_scan_title', 'Rechercher sur le réseau Wi-Fi local (mDNS & Port 5555)')}
            </div>
            <div className="text-[11px] text-[var(--text-muted)]">
              {t(
                'wifi_lan_scan_sub',
                'Retrouve une tablette qui a déjà activé le Wi-Fi sur le même réseau',
              )}
            </div>
          </div>

          <div className="flex items-center gap-1.5 shrink-0">
            <button
              type="button"
              onClick={onDetectWifiIp}
              className="px-2.5 py-1.5 rounded-md text-[11px] bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
            >
              {t('wifi_ip_usb_btn', 'IP USB')}
            </button>
            <button
              id="btn-scan-lan"
              type="button"
              onClick={onStartLanDeviceScan}
              disabled={isScanningLan}
              className="px-3 py-1.5 rounded-md text-[11px] font-semibold bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-strong)] text-[var(--text-primary)] flex items-center gap-1.5 cursor-pointer"
            >
              <IconSearch size={12} />
              <span>
                {isScanningLan
                  ? t('wifi_lan_scanning', 'Analyse LAN...')
                  : t('wifi_lan_scan_btn', 'Scanner le réseau')}
              </span>
            </button>
          </div>
        </div>

        <div id="lan-devices-container" className="flex flex-col gap-1.5">
          {lanScanResults.length === 0 ? (
            <div className="text-[11px] text-[var(--text-muted)] py-1">
              {t(
                'wifi_lan_empty',
                'Aucun appareil détecté pour le moment. Utilisez « Activer le Wi-Fi maintenant » ci-dessus ou lancez un scan.',
              )}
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
                    onClick={() => onPrefillManual(item.ip, item.adb_port || 5555, 'manual')}
                    className="px-2 py-1 rounded text-[10.5px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
                  >
                    {t('wifi_lan_prefill_btn', 'Remplir IP')}
                  </button>
                  <button
                    type="button"
                    onClick={() => onConnectWifiDirect(item.ip, item.adb_port || 5555)}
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
  );
};
