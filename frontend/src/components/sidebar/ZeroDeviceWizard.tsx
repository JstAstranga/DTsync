import React from 'react';
import { useI18n } from '../I18nProvider';
import { IconBook, IconSmartphone, IconTrash, IconWifi } from '../Icons';
import type { DeviceInfo, SavedDevice } from '../../types/dtsync';

function renderFormattedStep(raw: string): React.ReactNode {
  const parts = raw.split(/(<b>.*?<\/b>|<strong>.*?<\/strong>|<i>.*?<\/i>)/gi);
  return parts.map((part, idx) => {
    const lower = part.toLowerCase();
    if (lower.startsWith('<b>') && lower.endsWith('</b>')) {
      return (
        <strong key={idx} className="text-[var(--text-primary)] font-semibold">
          {part.slice(3, -4)}
        </strong>
      );
    }
    if (lower.startsWith('<strong>') && lower.endsWith('</strong>')) {
      return (
        <strong key={idx} className="text-[var(--text-primary)] font-semibold">
          {part.slice(8, -9)}
        </strong>
      );
    }
    if (lower.startsWith('<i>') && lower.endsWith('</i>')) {
      return <em key={idx}>{part.slice(3, -4)}</em>;
    }
    return <React.Fragment key={idx}>{part.replace(/<[^>]+>/g, '')}</React.Fragment>;
  });
}

interface ZeroDeviceWizardProps {
  deviceInfo: DeviceInfo;
  disconnectedSavedDevices: SavedDevice[];
  onOpenWifiConnectModal: () => void;
  onOpenUsbGuide: () => void;
  onOpenAccountGuide: () => void;
  onConnectSavedDevice: (sd: SavedDevice) => void;
  onDeleteSavedDevice: (id: string) => void;
}

export const ZeroDeviceWizard: React.FC<ZeroDeviceWizardProps> = ({
  deviceInfo,
  disconnectedSavedDevices,
  onOpenWifiConnectModal,
  onOpenUsbGuide,
  onOpenAccountGuide,
  onConnectSavedDevice,
  onDeleteSavedDevice,
}) => {
  const { t } = useI18n();

  return (
    <>
      {deviceInfo.connection_type?.includes('Autorisation') && (
        <div className="rounded-xl bg-[var(--status-warn-bg)] border border-[var(--status-warn-border)] p-3.5 flex flex-col gap-1.5 text-[12px]">
          <div className="font-semibold text-[var(--status-warn)]">
            {t('usb_auth_title', 'Autorisation USB requise sur votre appareil')}
          </div>
          <p className="text-[var(--text-secondary)] leading-snug">
            {t(
              'usb_auth_desc',
              'Déverrouillez votre tablette ou téléphone et appuyez sur « Toujours autoriser depuis cet ordinateur ».',
            )}
          </p>
        </div>
      )}

      <div className="zero-device-wizard shrink-0 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-4 flex flex-col gap-3">
        <div className="flex items-start gap-2.5">
          <div className="w-8 h-8 rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] flex items-center justify-center text-[var(--accent)] shrink-0">
            <IconSmartphone size={16} />
          </div>
          <div>
            <div className="text-[14px] font-semibold text-[var(--text-primary)]">
              {t('welcome_dtsync', 'Bienvenue sur DTSync')}
            </div>
            <p className="text-[12px] text-[var(--text-secondary)] mt-1 leading-relaxed">
              {t('zero_no_dev_short', 'Aucun appareil Android détecté pour le moment.')}
            </p>
          </div>
        </div>

        <ol className="text-[12px] text-[var(--text-secondary)] space-y-2 pl-4 list-decimal leading-relaxed">
          <li>{renderFormattedStep(t('zero_step1'))}</li>
          <li>{renderFormattedStep(t('zero_step2'))}</li>
          <li>{renderFormattedStep(t('zero_step3'))}</li>
        </ol>

        <div className="flex items-center gap-2 pt-1">
          <button
            type="button"
            onClick={onOpenWifiConnectModal}
            className="flex-1 py-2 px-2.5 rounded-md text-[12px] font-semibold bg-[var(--cta-bg)] text-[var(--cta-text)] hover:bg-[var(--cta-bg-hover)] flex items-center justify-center gap-1.5 cursor-pointer transition-colors"
          >
            <IconWifi size={13} />
            <span>{t('wifi_connect_btn', 'Connecter via Wi-Fi')}</span>
          </button>
          <button
            type="button"
            onClick={onOpenUsbGuide}
            className="py-2 px-3 rounded-md text-[12px] font-medium bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-strong)] text-[var(--text-primary)] flex items-center gap-1.5 cursor-pointer"
          >
            <IconBook size={13} />
            <span>{t('usb_guide', 'Guide USB')}</span>
          </button>
        </div>

        <button
          id="btn-zero-official-guide"
          type="button"
          onClick={onOpenAccountGuide}
          className="w-full py-1.5 px-2.5 rounded-md text-[11.5px] font-medium bg-transparent hover:bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center justify-center gap-1.5 cursor-pointer transition-colors"
        >
          <IconBook size={12} />
          <span>{t('zero_open_account_guide', 'Lire le guide multi-comptes officiel')}</span>
        </button>
      </div>

      {disconnectedSavedDevices.length > 0 && (
        <div className="shrink-0 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3 flex flex-col gap-2">
          <div className="text-[11px] font-semibold text-[var(--text-muted)]">
            {t('saved_wifi_devices', 'Appareils Wi-Fi mémorisés')}
          </div>
          {disconnectedSavedDevices.map((sd) => (
            <div
              key={sd.id}
              className="flex items-center justify-between gap-2 rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] px-2.5 py-1.5"
            >
              <div className="min-w-0 flex-1">
                <div className="text-[12px] font-medium text-[var(--text-primary)] truncate">
                  {sd.name || sd.model || sd.ip}
                </div>
                <div className="selectable-text text-[11px] text-[var(--text-muted)] tabular-nums truncate">
                  {sd.ip}:{sd.port || 5555}
                </div>
              </div>
              <div className="flex items-center gap-1 shrink-0">
                <button
                  type="button"
                  onClick={() => onConnectSavedDevice(sd)}
                  className="px-2.5 py-1 rounded text-[11px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--accent)] cursor-pointer"
                >
                  {t('btn_connect', 'Connecter')}
                </button>
                <button
                  type="button"
                  onClick={() => onDeleteSavedDevice(sd.id)}
                  className="p-1.5 min-w-[26px] min-h-[26px] inline-flex items-center justify-center rounded bg-[var(--bg-card)] hover:border-[var(--status-err-border)] border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-[var(--status-err)] cursor-pointer"
                  title={t('delete_saved_title', 'Supprimer cet appareil mémorisé')}
                  aria-label={`${t('btn_del_team', 'Supprimer')} ${sd.name || sd.ip}`}
                >
                  <IconTrash size={12} />
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
    </>
  );
};
