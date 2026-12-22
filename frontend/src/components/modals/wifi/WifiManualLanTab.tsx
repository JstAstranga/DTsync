import React from 'react';
import { useI18n } from '../../I18nProvider';

export interface WifiManualLanTabProps {
  wifiPairIp: string;
  setWifiPairIp: (ip: string) => void;
  wifiPairPort: string;
  setWifiPairPort: (port: string) => void;
  wifiPairCode: string;
  setWifiPairCode: (code: string) => void;
  wifiPort: string;
  setWifiPort: (port: string) => void;
  onPairWirelessDebugging: (
    ip: string,
    pairPort: number,
    code: string,
    connectPort: number,
  ) => void;
  onConnectWifiDirect: (ip: string, port: number) => void;
}

const renderTokens = (
  template: string,
  replacements: Record<string, React.ReactNode>,
): React.ReactNode[] => {
  const tokens = Object.keys(replacements);
  const pattern = new RegExp(`(${tokens.map((k) => k.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')})`, 'g');
  return template.split(pattern).map((part, idx) =>
    Object.prototype.hasOwnProperty.call(replacements, part) ? (
      <React.Fragment key={idx}>{replacements[part]}</React.Fragment>
    ) : (
      <React.Fragment key={idx}>{part}</React.Fragment>
    ),
  );
};

export const WifiManualLanTab: React.FC<WifiManualLanTabProps> = ({
  wifiPairIp,
  setWifiPairIp,
  wifiPairPort,
  setWifiPairPort,
  wifiPairCode,
  setWifiPairCode,
  wifiPort,
  setWifiPort,
  onPairWirelessDebugging,
  onConnectWifiDirect,
}) => {
  const { t } = useI18n();

  return (
    <form
      id="tab-wifi-manual-content"
      role="tabpanel"
      aria-labelledby="btn-wifi-tab-manual"
      onSubmit={(e) => {
        e.preventDefault();
        const parsedPairPort = Number(wifiPairPort.trim());
        const parsedConnectPort = wifiPort.trim() ? Number(wifiPort.trim()) : 5555;
        onPairWirelessDebugging(
          wifiPairIp,
          parsedPairPort,
          wifiPairCode,
          parsedConnectPort,
        );
      }}
      className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-4 flex flex-col gap-3"
    >
      <div className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] p-3 flex flex-col gap-1.5 text-[12px] text-[var(--text-secondary)] leading-relaxed">
        <div className="font-semibold text-[var(--text-primary)]">
          {t(
            'wifi_manual_guide_title',
            'Comment obtenir le code à 6 chiffres sur votre tablette ?',
          )}
        </div>
        <div>
          <strong className="text-[var(--text-primary)]">1.</strong>{' '}
          {renderTokens(
            t(
              'wifi_manual_step1',
              "Ouvrez {path} (touchez le texte du menu, pas uniquement l'interrupteur).",
            ),
            {
              '{path}': (
                <strong className="text-[var(--text-primary)]">
                  {t(
                    'wifi_manual_step1_path',
                    'Paramètres > Options développeur > Débogage sans fil',
                  )}
                </strong>
              ),
            },
          )}
        </div>
        <div>
          <strong className="text-[var(--text-primary)]">2.</strong>{' '}
          {renderTokens(t('wifi_manual_step2', 'Touchez {action}.'), {
            '{action}': (
              <strong className="text-[var(--accent)]">
                {t(
                  'wifi_manual_step2_action',
                  "« Associer l'appareil avec un code d'association »",
                )}
              </strong>
            ),
          })}
        </div>
        <div>
          <strong className="text-[var(--text-primary)]">3.</strong>{' '}
          {renderTokens(
            t(
              'wifi_manual_step3',
              'Une fenêtre affiche {ipport} (ex. {example}) et un {code} : recopiez-les ci-dessous sans fermer la fenêtre Android.',
            ),
            {
              '{ipport}': (
                <strong className="text-[var(--text-primary)]">
                  {t('wifi_manual_step3_ipport', 'IP:Port')}
                </strong>
              ),
              '{example}': <code>192.168.1.45:37451</code>,
              '{code}': (
                <strong className="text-[var(--text-primary)]">
                  {t('wifi_manual_step3_code', 'Code à 6 chiffres')}
                </strong>
              ),
            },
          )}
        </div>
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
        <div>
          <label htmlFor="wifi-pair-ip" className="block text-[11px] text-[var(--text-muted)] mb-1">
            {t('wifi_manual_ip_label', 'Adresse IP')}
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
            {t('wifi_manual_pair_port_label', "Port d'appairage")}
          </label>
          <input
            id="wifi-pair-port"
            type="text"
            inputMode="numeric"
            value={wifiPairPort}
            onChange={(e) => setWifiPairPort(e.target.value)}
            placeholder="37451"
            className="w-full h-8 px-2.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] font-mono text-[12px]"
          />
        </div>
        <div>
          <label htmlFor="wifi-pair-code" className="block text-[11px] text-[var(--text-muted)] mb-1">
            {t('wifi_manual_code_label', 'Code à 6 chiffres')}
          </label>
          <input
            id="wifi-pair-code"
            type="text"
            inputMode="numeric"
            maxLength={6}
            autoComplete="one-time-code"
            value={wifiPairCode}
            onChange={(e) => setWifiPairCode(e.target.value)}
            placeholder="482910"
            className="w-full h-8 px-2.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] font-mono text-[12px]"
          />
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-2 pt-0.5">
        <div className="flex items-center gap-1.5">
          <label htmlFor="wifi-adb-port" className="text-[11px] text-[var(--text-muted)]">
            {t('wifi_manual_adb_port_label', 'Port ADB :')}
          </label>
          <input
            id="wifi-adb-port"
            type="text"
            inputMode="numeric"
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
            onConnectWifiDirect(
              wifiPairIp,
              wifiPort.trim() ? Number(wifiPort.trim()) : 5555,
            )
          }
          className="px-3 py-1.5 rounded-md text-[11.5px] font-medium bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer"
        >
          {t('wifi_direct_connect_btn', 'Connexion Directe')}
        </button>
      </div>
    </form>
  );
};
