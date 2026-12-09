import React from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsync } from '../../hooks/useDtsyncIpc';
import { IconBook, IconWifi, IconX } from '../Icons';
import {
  AndroidOAuthChooserPreview,
  UsbBrandTutorialBlock,
  UsbDebugTestBanner,
} from './UsbOAuthShared';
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
  const { lang, t } = useI18n();
  const {
    activeModal,
    closeModal,
    guideBrand,
    setGuideBrand,
    createClone,
    cloneTipSlot,
    dismissCloneTip,
    sendAction,
    showToast,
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
              ) : (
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
        <div className="modal-backdrop" onClick={closeModal}>
          <div
            id="account-guide-modal"
            role="dialog"
            aria-modal="true"
            aria-labelledby="account-guide-modal-title"
            className="modal-panel max-w-4xl"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-4 py-2.5 border-b border-[var(--border-subtle)] flex items-center justify-between">
              <h3 id="account-guide-modal-title" className="text-[15px] font-semibold text-[var(--text-primary)]">
                Architecture Multi-Comptes (Jusqu’à 4 Comptes)
              </h3>
              <button
                type="button"
                onClick={closeModal}
                aria-label={t('close_label', 'Fermer')}
                className="w-7 h-7 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] flex items-center justify-center cursor-pointer"
              >
                <IconX size={13} />
              </button>
            </div>
            <div className="modal-body-content p-3.5 flex flex-col gap-2.5 text-[12.5px]">
              <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3 text-[var(--text-secondary)] space-y-1">
                <div className="text-[13.5px] font-semibold text-[var(--text-primary)]">
                  Profils attachés simultanés vs Second Espace
                </div>
                <p className="text-[12.5px] text-[var(--text-secondary)] leading-[1.5]">
                  Android permet d&apos;ouvrir jusqu&apos;à 4 comptes côte à côte via le profil
                  principal, le profil professionnel natif (Island / Shelter / Dual App) qui garde
                  l&apos;APK Play Store 100 % intact (recommandé pour la conformité CGU), et, en
                  repli, les emplacements isolés générés localement (identifiant/signature locale
                  modifiés). Évitez le Second Espace complet qui masque les autres fenêtres.
                </p>
              </div>

              <div className="grid grid-cols-2 gap-2.5">
                <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3">
                  <div className="text-[13px] font-semibold text-[var(--accent)] mb-1">
                    Compte 1 · Application officielle
                  </div>
                  <p className="text-[12px] text-[var(--text-secondary)] leading-[1.45]">
                    Version officielle Play Store installée sur le profil principal.
                  </p>
                </div>

                {[2, 3, 4].map((slotNum) => (
                  <div
                    key={slotNum}
                    className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3 flex flex-col justify-between gap-2"
                  >
                    <div>
                      <div className="text-[13px] font-semibold text-[var(--text-primary)] mb-1">
                        {slotNum === 2
                          ? 'Compte 2 · Profil secondaire / isolé'
                          : `Compte ${slotNum} · Emplacement isolé`}
                      </div>
                      <p className="text-[12px] text-[var(--text-secondary)] leading-[1.45]">
                        {slotNum === 2
                          ? 'Deuxième emplacement isolé généré ou profil secondaire Android.'
                          : slotNum === 3
                            ? 'Troisième session indépendante préparée automatiquement.'
                            : 'Quatrième session isolée pour une équipe complète de 4 personnages.'}
                      </p>
                    </div>
                    <button
                      type="button"
                      onClick={() => {
                        closeModal();
                        createClone(undefined, slotNum);
                      }}
                      className="px-3 py-1 rounded text-[12px] font-semibold bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer"
                    >
                      Préparer Compte {slotNum}
                    </button>
                  </div>
                ))}
              </div>

              <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--accent-border)] p-3.5 grid grid-cols-1 md:grid-cols-12 gap-3.5 items-center">
                <div className="md:col-span-6 flex flex-col gap-2.5">
                  <div className="flex items-center justify-between gap-2">
                    <div className="text-[13px] font-semibold text-[var(--text-primary)]">
                      1re connexion d&apos;un compte additionnel
                    </div>
                    <button
                      type="button"
                      onClick={() => {
                        sendAction('clear_oauth_defaults');
                        showToast(t('toast_adb_prefs_reset', 'Préférences ADB réinitialisées'), 'success');
                      }}
                      className="px-2.5 py-1 rounded text-[11px] font-medium bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer shrink-0"
                    >
                      {t('btn_reset_adb_prefs', 'Réinitialiser via ADB')}
                    </button>
                  </div>
                  <p className="text-[12px] text-[var(--text-secondary)] leading-[1.55]">
                    1. Ouvrez le jeu sur votre tablette et authentifiez-vous directement dans la page officielle Ankama (DTSync n&apos;a jamais accès à vos identifiants).
                  </p>
                  <p className="text-[12px] text-[var(--text-secondary)] leading-[1.55]">
                    2. Dans la fenêtre Android <strong className="text-[var(--text-primary)]">Ouvrir avec</strong>, sélectionnez d&apos;abord votre application <strong className="text-[var(--text-primary)]">DOFUS Touch #1 / #2 / #3</strong> puis appuyez sur <strong className="text-[var(--status-ok)]">« Une seule fois / Just once »</strong> (jamais « Toujours »).
                  </p>
                  <p className="text-[12px] text-[var(--text-muted)] leading-[1.5]">
                    Déjà cliqué « Toujours » par erreur ? Sur la tablette :{' '}
                    <strong className="text-[var(--text-primary)]">
                      Paramètres &gt; Applications &gt; ⋮ &gt; Réinitialiser les préférences d&apos;applications
                    </strong>{' '}
                    (aucune donnée n&apos;est perdue).
                  </p>
                </div>
                <div className="md:col-span-6">
                  <AndroidOAuthChooserPreview
                    cloneLabel="DOFUS Touch #1"
                    badgeColor="#00B894"
                    lang={lang}
                    compact
                  />
                </div>
              </div>
            </div>
          </div>
        </div>
      )}

      {cloneTipSlot !== null && (() => {
        const cloneNum = Math.max(1, cloneTipSlot - 1);
        const cloneLabel = `DOFUS Touch #${cloneNum}`;
        const badgeColor =
          cloneNum === 1 ? '#00B894' : cloneNum === 2 ? '#2563EB' : cloneNum === 3 ? '#7C3AED' : '#D97706';
        return (
          <div className="modal-backdrop" onClick={dismissCloneTip}>
            <div
              id="clone-ready-modal"
              role="dialog"
              aria-modal="true"
              aria-labelledby="clone-ready-modal-title"
              className="modal-panel max-w-3xl"
              onClick={(e) => e.stopPropagation()}
            >
              <div className="px-5 py-3.5 border-b border-[var(--border-subtle)] flex items-center justify-between gap-3">
                <div className="flex items-center gap-3">
                  <span
                    className="w-3.5 h-3.5 rounded-full shrink-0 border border-white/25"
                    style={{ backgroundColor: badgeColor }}
                  />
                  <div>
                    <h3 id="clone-ready-modal-title" className="text-[15.5px] font-semibold text-[var(--text-primary)] leading-tight">
                      {cloneLabel} est prêt pour le Compte {cloneTipSlot}
                    </h3>
                    <p className="text-[12px] text-[var(--text-muted)] mt-0.5">
                      Guide de première connexion Ankama (30 secondes, une seule fois)
                    </p>
                  </div>
                </div>
                <button
                  type="button"
                  onClick={dismissCloneTip}
                  aria-label={t('close_label', 'Fermer')}
                  className="w-7 h-7 rounded-md bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] flex items-center justify-center cursor-pointer"
                >
                  <IconX size={13} />
                </button>
              </div>

              <div className="modal-body-content p-5 grid grid-cols-1 md:grid-cols-12 gap-5 items-start text-[13px] text-[var(--text-secondary)]">
                <div className="md:col-span-6 flex flex-col gap-3">
                  <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-4 flex flex-col gap-3">
                    <div className="text-[13.5px] font-semibold text-[var(--text-primary)]">
                      Comment connecter ce compte sans erreur
                    </div>

                    <div className="flex items-start gap-2.5">
                      <span className="w-5 h-5 rounded-full bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[11px] font-semibold text-[var(--accent)] flex items-center justify-center shrink-0 mt-0.5 tabular-nums">
                        1
                      </span>
                      <p className="text-[var(--text-primary)] leading-snug">
                        Ouvrez <strong className="whitespace-nowrap" style={{ color: badgeColor }}>{cloneLabel}</strong> : la page de connexion officielle Ankama s&apos;ouvre directement sur votre tablette (DTSync n&apos;a jamais accès à vos identifiants).
                      </p>
                    </div>

                    <div className="flex items-start gap-2.5">
                      <span className="w-5 h-5 rounded-full bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[11px] font-semibold text-[var(--accent)] flex items-center justify-center shrink-0 mt-0.5 tabular-nums">
                        2
                      </span>
                      <p className="text-[var(--text-primary)] leading-snug">
                        Lorsque la fenêtre Android <strong>« Ouvrir avec »</strong> s&apos;affiche, touchez d&apos;abord l&apos;icône{' '}
                        <strong className="whitespace-nowrap">{cloneLabel}</strong>, puis appuyez sur{' '}
                        <strong className="text-[var(--status-ok)] whitespace-nowrap">« Une seule fois / Just once »</strong>.
                      </p>
                    </div>

                    <div className="flex items-start gap-2.5">
                      <span className="w-5 h-5 rounded-full bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[11px] font-semibold text-[var(--accent)] flex items-center justify-center shrink-0 mt-0.5 tabular-nums">
                        3
                      </span>
                      <p className="text-[var(--text-secondary)] leading-snug">
                        Ne choisissez jamais <strong className="text-[var(--text-primary)]">« Toujours / Always »</strong>. Une fois en jeu, votre session reste enregistrée automatiquement.
                      </p>
                    </div>
                  </div>

                  <div className="rounded-xl bg-[var(--bg-inset)] border border-[var(--border-subtle)] p-3.5 text-[12px] text-[var(--text-secondary)] leading-relaxed">
                    <div className="font-semibold text-[var(--text-primary)] mb-1">
                      Vous avez déjà appuyé sur « Toujours » par erreur ?
                    </div>
                    Sur votre tablette :{' '}
                    <strong className="text-[var(--text-primary)]">
                      Paramètres &gt; Applications &gt; ⋮ &gt; Réinitialiser les préférences d&apos;applications
                    </strong>{' '}
                    (vos données de jeu restent intactes) ou cliquez sur <strong className="text-[var(--text-primary)]">Réinitialiser via ADB</strong> ci-dessous.
                  </div>
                </div>

                <div className="md:col-span-6">
                  <AndroidOAuthChooserPreview
                    cloneLabel={cloneLabel}
                    badgeColor={badgeColor}
                    lang={lang}
                  />
                </div>
              </div>

              <div className="px-5 py-3 border-t border-[var(--border-subtle)] flex items-center justify-between gap-2">
                <button
                  type="button"
                  onClick={() => {
                    sendAction('clear_oauth_defaults');
                    showToast(
                      t('toast_android_prefs_reset', 'Préférences Android réinitialisées via ADB'),
                      'success',
                    );
                  }}
                  className="px-3 py-1.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer flex items-center gap-1.5"
                >
                  <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                    <path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" />
                    <path d="M3 3v5h5" />
                  </svg>
                  <span>{t('btn_reset_adb_prefs', 'Réinitialiser via ADB')}</span>
                </button>
                <button
                  type="button"
                  onClick={dismissCloneTip}
                  className="px-5 py-2 rounded-md text-[13px] font-semibold bg-[var(--cta-bg)] text-[var(--cta-text)] cursor-pointer"
                >
                  Compris, c&apos;est parti
                </button>
              </div>
            </div>
          </div>
        );
      })()}
    </>
  );
};
