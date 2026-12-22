import React from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsync } from '../../hooks/useDtsyncIpc';
import { IconBook, IconWifi, IconX } from '../Icons';
import { UsbBrandTutorialBlock, UsbDebugTestBanner } from './UsbGuideShared';
import { OfficialAccountGuideModal } from './OfficialAccountGuideModal';
import type { UsbDebugStatus } from '../../types/dtsync';

interface UsbAndAccountModalsProps {
  effectiveUsbStatus: UsbDebugStatus;
  showUsbTutoInModal: boolean;
  setShowUsbTutoInModal: React.Dispatch<React.SetStateAction<boolean>>;
}

export const UsbAndAccountModals: React.FC<UsbAndAccountModalsProps> = ({
  effectiveUsbStatus,
  showUsbTutoInModal,
  setShowUsbTutoInModal,
}) => {
  const { t } = useI18n();
  const {
    activeModal,
    accountGuideTab,
    closeModal,
    guideBrand,
    setGuideBrand,
    isTestingUsb,
    checkUsbDebugging,
    openWifiConnectModal,
  } = useDtsync();

  return (
    <>
      {activeModal === 'usb-guide' && (
        <div className="modal-backdrop" onClick={closeModal}>
          <div
            id="usb-guide-modal"
            role="dialog"
            aria-modal="true"
            aria-labelledby="usb-guide-modal-title"
            className="modal-panel max-w-2xl"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between">
              <div className="flex items-center gap-2.5 min-w-0">
                <IconBook size={17} className="text-[var(--accent)]" />
                <div>
                  <h3 id="usb-guide-modal-title" className="text-[15px] font-semibold text-[var(--text-primary)]">
                    {t('usb_guide_title', "Test & Guide d'activation du Débogage USB")}
                  </h3>
                  <p className="text-[12px] text-[var(--text-secondary)] mt-0.5">
                    {t(
                      'usb_guide_subtitle',
                      'Vérifie automatiquement si le débogage USB est prêt ou affiche le tutoriel',
                    )}
                  </p>
                </div>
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

            <div className="modal-body-content p-4 flex flex-col gap-3 text-[13px] text-[var(--text-secondary)] leading-relaxed">
              <UsbDebugTestBanner
                status={effectiveUsbStatus}
                isTesting={isTestingUsb}
                onTest={checkUsbDebugging}
                tutorialOpen={showUsbTutoInModal}
                onToggleTutorial={() => setShowUsbTutoInModal((v) => !v)}
                t={t}
              />

              {showUsbTutoInModal ? (
                <UsbBrandTutorialBlock
                  guideBrand={guideBrand}
                  setGuideBrand={setGuideBrand}
                  t={t}
                />
              ) : effectiveUsbStatus.state === 'usb_ready' ||
                effectiveUsbStatus.state === 'wifi_only' ? (
                <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] px-3.5 py-2.5 flex items-center justify-between gap-3 text-[12px]">
                  <span>
                    {t(
                      'usb_ready_switch_wifi',
                      'Cet appareil est déjà prêt. Vous pouvez lancer le jeu ou passer en Wi-Fi sans fil.',
                    )}
                  </span>
                  <button
                    type="button"
                    onClick={() => openWifiConnectModal('auto')}
                    className="px-3 py-1.5 rounded-md text-[11.5px] font-semibold bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] flex items-center gap-1.5 cursor-pointer shrink-0"
                  >
                    <IconWifi size={13} />
                    <span>{t('usb_switch_wifi_btn', 'Passer en Wi-Fi')}</span>
                  </button>
                </div>
              ) : (
                <div className="rounded-lg bg-[var(--status-warn-bg)] border border-[var(--status-warn)]/30 px-3.5 py-2.5 text-[12px] text-[var(--text-primary)]">
                  {effectiveUsbStatus.detail ||
                    t(
                      'usb_not_detected_title',
                      'Aucun appareil Android détecté en USB. Ouvrez le tutoriel ci-dessous pour activer le débogage USB.',
                    )}
                </div>
              )}
            </div>

            <div className="px-4 py-2.5 border-t border-[var(--border-subtle)] flex items-center justify-between gap-2">
              <button
                type="button"
                onClick={() => setShowUsbTutoInModal((v) => !v)}
                className="px-3 py-1.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
              >
                {showUsbTutoInModal
                  ? t('usb_hide_tuto', 'Masquer le tutoriel')
                  : t('usb_other_tuto_btn', 'Configurer un autre appareil (Tutoriel)')}
              </button>
              <button
                type="button"
                onClick={closeModal}
                className="px-4 py-2 rounded-md text-[12.5px] font-semibold bg-[var(--cta-bg)] text-[var(--cta-text)] cursor-pointer"
              >
                {t('usb_guide_close_btn', "J'ai compris, fermer")}
              </button>
            </div>
          </div>
        </div>
      )}

      {activeModal === 'account-guide' && (
        <OfficialAccountGuideModal initialTab={accountGuideTab} onClose={closeModal} />
      )}
    </>
  );
};
