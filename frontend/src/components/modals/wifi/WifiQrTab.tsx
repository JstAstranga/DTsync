import React from 'react';
import { useI18n } from '../../I18nProvider';
import { IconRefresh } from '../../Icons';
import type { QrPairingData, QrPairingStatus } from '../../../types/dtsync';

export interface WifiQrTabProps {
  qrData: QrPairingData | null;
  qrStatus: QrPairingStatus;
  onRegenerateQrCode: () => void;
}

const renderToken = (template: string, token: string, replacement: React.ReactNode) =>
  template.split(token).map((part, idx, arr) => (
    <React.Fragment key={idx}>
      {part}
      {idx < arr.length - 1 ? replacement : null}
    </React.Fragment>
  ));

export const WifiQrTab: React.FC<WifiQrTabProps> = ({
  qrData,
  qrStatus,
  onRegenerateQrCode,
}) => {
  const { t } = useI18n();

  const statusLabel =
    qrStatus === 'waiting'
      ? t('wifi_qr_status_waiting', 'En attente de scan')
      : qrStatus === 'pairing'
        ? t('wifi_qr_status_pairing', 'Appairage...')
        : qrStatus === 'connecting'
          ? t('wifi_qr_status_connecting', 'Connexion...')
          : qrStatus === 'success'
            ? t('wifi_qr_status_success', 'Connecté')
            : t('wifi_qr_status_error', 'Erreur scan');

  return (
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
            <span className="text-[11px] text-slate-600">
              {t('wifi_qr_generating', 'Génération du QR...')}
            </span>
          )}
        </div>

        <div className="flex items-center gap-2 text-[11px]">
          <span className="px-2 py-0.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--accent)]">
            {statusLabel}
          </span>
          <button
            type="button"
            onClick={onRegenerateQrCode}
            className="px-2.5 py-1 rounded bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] flex items-center gap-1 cursor-pointer"
          >
            <IconRefresh size={11} />
            <span>{t('wifi_qr_regenerate', 'Régénérer QR')}</span>
          </button>
        </div>
      </div>

      <div className="sm:col-span-7 flex flex-col gap-2 text-left">
        <div className="text-[13px] font-semibold text-[var(--text-primary)]">
          {t('wifi_qr_title', 'Méthode la plus simple (Android 11+)')}
        </div>
        <div className="text-[12px] text-[var(--text-secondary)] flex flex-col gap-1.5 leading-relaxed">
          <div>
            <strong className="text-[var(--text-primary)]">1.</strong>{' '}
            {renderToken(
              t('wifi_qr_step1', 'Sur votre tablette, allez dans {path}.'),
              '{path}',
              <strong className="text-[var(--text-primary)]">
                {t('wifi_qr_step1_path', 'Paramètres > Options pour les développeurs')}
              </strong>,
            )}
          </div>
          <div>
            <strong className="text-[var(--text-primary)]">2.</strong>{' '}
            {renderToken(
              t(
                'wifi_qr_step2',
                'Activez {feature} puis touchez le texte pour entrer dans son menu.',
              ),
              '{feature}',
              <strong className="text-[var(--text-primary)]">
                {t('wifi_qr_step2_feature', 'Débogage sans fil')}
              </strong>,
            )}
          </div>
          <div>
            <strong className="text-[var(--text-primary)]">3.</strong>{' '}
            {renderToken(
              t(
                'wifi_qr_step3',
                'Appuyez sur {action} et visez ce carré pour appairer automatiquement.',
              ),
              '{action}',
              <strong className="text-[var(--accent)]">
                {t('wifi_qr_step3_action', "« Associer l'appareil avec un code QR »")}
              </strong>,
            )}
          </div>
        </div>
        <div className="text-[11px] text-[var(--text-muted)] pt-1">
          {t('wifi_qr_tip', 'Astuce : le PC et la tablette doivent être sur le même Wi-Fi.')}
        </div>
      </div>
    </div>
  );
};
