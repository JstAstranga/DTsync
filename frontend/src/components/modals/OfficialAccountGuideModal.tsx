import React, { useEffect, useMemo, useRef, useState } from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsync, type AccountGuideTabId } from '../../hooks/useDtsyncIpc';
import {
  IconAlertTriangle,
  IconBook,
  IconCheck,
  IconLayers,
  IconLock,
  IconRefresh,
  IconShieldCheck,
  IconSmartphone,
  IconWifi,
  IconX,
} from '../Icons';
import { buildEffectiveDevices } from '../../utils/devices';

export interface OfficialAccountGuideModalProps {
  initialTab?: AccountGuideTabId;
  onClose?: () => void;
}

const TAB_ORDER: readonly AccountGuideTabId[] = ['why', 'island', 'dual', 'secure', 'multi'];

interface StepItemProps {
  index: number;
  title: string;
  body: string;
}

const GuideStepCard: React.FC<StepItemProps> = ({ index, title, body }) => (
  <li className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] px-3.5 py-2.5 flex items-start gap-3">
    <span className="w-6 h-6 rounded-full bg-[var(--bg-inset)] border border-[var(--accent-border)] text-[11.5px] font-semibold text-[var(--accent)] flex items-center justify-center shrink-0 mt-0.5 tabular-nums">
      {index}
    </span>
    <div className="min-w-0 flex-1">
      <div className="text-[13px] font-semibold text-[var(--text-primary)] leading-snug">
        {title}
      </div>
      <p className="text-[12.5px] text-[var(--text-secondary)] leading-relaxed mt-0.5 break-words">
        {body}
      </p>
    </div>
  </li>
);

export const OfficialAccountGuideModal: React.FC<OfficialAccountGuideModalProps> = ({
  initialTab = 'why',
  onClose,
}) => {
  const { t } = useI18n();
  const {
    closeModal,
    multiDevices,
    deviceInfo,
    accountsDetected,
    refreshDevicesAndAccounts,
    openWifiConnectModal,
  } = useDtsync();

  const [activeTab, setActiveTab] = useState<AccountGuideTabId>(initialTab);
  const tabRefs = useRef<Partial<Record<AccountGuideTabId, HTMLButtonElement | null>>>({});

  useEffect(() => {
    setActiveTab(initialTab);
  }, [initialTab]);

  const handleClose = onClose ?? closeModal;

  const effectiveDevices = useMemo(
    () => buildEffectiveDevices(multiDevices, deviceInfo, accountsDetected),
    [multiDevices, deviceInfo, accountsDetected],
  );

  const connectedDevices = useMemo(
    () => effectiveDevices.filter((d) => d.is_connected && !d.is_paused),
    [effectiveDevices],
  );

  const liveStats = useMemo(() => {
    const allAccounts = connectedDevices.flatMap((d) => d.accounts || []);
    const readyCount = allAccounts.filter((a) => a.state === 'Ready').length;
    const totalCount = allAccounts.length;
    const primaryModel =
      connectedDevices[0]?.custom_name ||
      connectedDevices[0]?.model ||
      connectedDevices[0]?.serial ||
      '';
    return {
      deviceCount: connectedDevices.length,
      primaryModel,
      readyCount,
      totalCount,
    };
  }, [connectedDevices]);

  const tabs: Array<{
    id: AccountGuideTabId;
    label: string;
    icon: React.ReactNode;
  }> = [
    {
      id: 'why',
      label: t('guide_tab_why', 'Pourquoi 100 % officiel'),
      icon: <IconShieldCheck size={13} />,
    },
    {
      id: 'island',
      label: t('guide_tab_island', 'Island / Profil Pro'),
      icon: <IconLayers size={13} />,
    },
    {
      id: 'dual',
      label: t('guide_tab_dual', 'Clone intégré / Dual App'),
      icon: <IconSmartphone size={13} />,
    },
    {
      id: 'secure',
      label: t('guide_tab_secure', 'Dossier Sécurisé'),
      icon: <IconLock size={13} />,
    },
    {
      id: 'multi',
      label: t('guide_tab_multi', '4+ comptes · 2e appareil'),
      icon: <IconWifi size={13} />,
    },
  ];

  const handleTabKeyDown = (e: React.KeyboardEvent<HTMLButtonElement>, current: AccountGuideTabId) => {
    const idx = TAB_ORDER.indexOf(current);
    let nextTab: AccountGuideTabId | null = null;
    if (e.key === 'ArrowRight') {
      nextTab = TAB_ORDER[(idx + 1) % TAB_ORDER.length];
    } else if (e.key === 'ArrowLeft') {
      nextTab = TAB_ORDER[(idx - 1 + TAB_ORDER.length) % TAB_ORDER.length];
    } else if (e.key === 'Home') {
      nextTab = TAB_ORDER[0];
    } else if (e.key === 'End') {
      nextTab = TAB_ORDER[TAB_ORDER.length - 1];
    }
    if (!nextTab) return;
    e.preventDefault();
    setActiveTab(nextTab);
    tabRefs.current[nextTab]?.focus();
  };

  return (
    <div className="modal-backdrop" onClick={handleClose}>
      <div
        id="account-guide-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="account-guide-modal-title"
        className="modal-panel max-w-3xl"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between gap-3 shrink-0">
          <div className="flex items-center gap-2.5 min-w-0">
            <div className="w-8 h-8 rounded-lg bg-[var(--accent-muted)] border border-[var(--accent-border)] text-[var(--accent)] flex items-center justify-center shrink-0">
              <IconBook size={16} />
            </div>
            <div className="min-w-0">
              <h3
                id="account-guide-modal-title"
                className="text-[15px] font-semibold text-[var(--text-primary)] leading-tight truncate"
              >
                {t('guide_modal_title', 'Guide Multi-Comptes 100 % Officiel')}
              </h3>
              <p className="text-[12px] text-[var(--text-secondary)] mt-0.5 truncate">
                {t(
                  'guide_modal_subtitle',
                  'Profils Android natifs avec l’application Play Store intacte (zéro APK modifié)',
                )}
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={handleClose}
            aria-label={t('close_label', 'Fermer')}
            className="w-8 h-8 rounded-md bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center justify-center cursor-pointer shrink-0"
          >
            <IconX size={14} />
          </button>
        </div>

        {/* Live Device Context Bar (when >= 1 connected device) */}
        {liveStats.deviceCount > 0 && (
          <div
            id="account-guide-device-bar"
            className="px-4 py-2 bg-[var(--bg-inset)] border-b border-[var(--border-subtle)] flex items-center justify-between gap-2 flex-wrap shrink-0"
          >
            <div className="flex items-center gap-2 min-w-0 text-[12px]">
              <span className="w-2 h-2 rounded-full bg-[var(--status-ok)] shrink-0" />
              <span className="font-semibold text-[var(--text-primary)] truncate">
                {liveStats.deviceCount > 1
                  ? t('guide_live_multi_devices', '{model} +{extra} autre(s)')
                      .replace('{model}', liveStats.primaryModel)
                      .replace('{extra}', String(liveStats.deviceCount - 1))
                  : liveStats.primaryModel}
              </span>
              <span className="px-2 py-0.5 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[11px] font-medium text-[var(--accent)] tabular-nums shrink-0">
                {t('guide_live_profiles_badge', '{ready}/{total} profils prêts')
                  .replace('{ready}', String(liveStats.readyCount))
                  .replace('{total}', String(liveStats.totalCount))}
              </span>
            </div>
            <button
              type="button"
              onClick={refreshDevicesAndAccounts}
              className="px-2.5 py-1 rounded-md text-[11.5px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] inline-flex items-center gap-1.5 cursor-pointer shrink-0"
            >
              <IconRefresh size={12} />
              <span>{t('btn_refresh_devices', 'Actualiser')}</span>
            </button>
          </div>
        )}

        {/* Accessible Tablist */}
        <div
          id="account-guide-tabs"
          role="tablist"
          aria-label={t('guide_tabs_aria', 'Sections du guide multi-comptes')}
          className="px-4 pt-3 pb-2 border-b border-[var(--border-subtle)] flex items-center gap-1.5 flex-wrap shrink-0"
        >
          {tabs.map((tab) => {
            const isSelected = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                ref={(el) => {
                  tabRefs.current[tab.id] = el;
                }}
                id={`guide-tab-${tab.id}`}
                type="button"
                role="tab"
                aria-selected={isSelected}
                aria-controls={`guide-panel-${tab.id}`}
                tabIndex={isSelected ? 0 : -1}
                onClick={() => setActiveTab(tab.id)}
                onKeyDown={(e) => handleTabKeyDown(e, tab.id)}
                className={`min-h-[32px] px-2.5 py-1.5 rounded-md text-[12px] font-medium border inline-flex items-center gap-1.5 cursor-pointer transition-colors ${
                  isSelected
                    ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)] font-semibold'
                    : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                }`}
              >
                {tab.icon}
                <span>{tab.label}</span>
              </button>
            );
          })}
        </div>

        {/* Tab Panels */}
        <div className="modal-body-content p-4 flex flex-col gap-3 text-[13px] text-[var(--text-secondary)]">
          {activeTab === 'why' && (
            <div
              id="guide-panel-why"
              role="tabpanel"
              aria-labelledby="guide-tab-why"
              className="flex flex-col gap-3"
            >
              <div className="rounded-xl bg-[var(--status-ok-bg)] border border-[var(--status-ok-border)] p-3.5 flex items-start gap-3">
                <IconShieldCheck size={18} className="text-[var(--status-ok)] shrink-0 mt-0.5" />
                <div className="min-w-0 flex-1">
                  <div className="text-[13.5px] font-semibold text-[var(--text-primary)]">
                    {t('guide_why_hero_title', 'Application Play Store 100 % intacte sur chaque compte')}
                  </div>
                  <p className="text-[12.5px] text-[var(--text-secondary)] leading-relaxed mt-1">
                    {t(
                      'guide_why_hero_desc',
                      'Chaque fenêtre lance directement le vrai package officiel com.ankama.dofustouch installé depuis Google Play. Zéro APK modifié, zéro resignature, zéro cloneur tiers et mises à jour automatiques par le Play Store.',
                    )}
                  </p>
                </div>
              </div>

              <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3.5 flex flex-col gap-2.5">
                <div className="text-[13px] font-semibold text-[var(--text-primary)]">
                  {t('guide_why_rule_title', 'La règle Android des 3 profils natifs par appareil')}
                </div>
                <p className="text-[12.5px] text-[var(--text-secondary)] leading-relaxed">
                  {t(
                    'guide_why_rule_desc',
                    'Android autorise jusqu’à trois profils attachés actifs en même temps sur un seul appareil, chacun ouvrant sa propre fenêtre indépendante côte à côte :',
                  )}
                </p>
                <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
                  <div className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] p-2.5">
                    <div className="text-[12px] font-semibold text-[var(--accent)]">
                      {t('guide_why_slot1_title', '1. Profil Principal')}
                    </div>
                    <p className="text-[11.5px] text-[var(--text-secondary)] mt-0.5 leading-snug">
                      {t('guide_why_slot1_desc', 'Votre installation Google Play habituelle (User 0).')}
                    </p>
                  </div>
                  <div className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] p-2.5">
                    <div className="text-[12px] font-semibold text-[var(--text-primary)]">
                      {t('guide_why_slot2_title', '2. Island / Profil Pro')}
                    </div>
                    <p className="text-[11.5px] text-[var(--text-secondary)] mt-0.5 leading-snug">
                      {t(
                        'guide_why_slot2_desc',
                        'Profil professionnel Android standard (User 10), compatible tous constructeurs.',
                      )}
                    </p>
                  </div>
                  <div className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] p-2.5">
                    <div className="text-[12px] font-semibold text-[var(--text-primary)]">
                      {t('guide_why_slot3_title', '3. Dual App / Dossier Sécurisé')}
                    </div>
                    <p className="text-[11.5px] text-[var(--text-secondary)] mt-0.5 leading-snug">
                      {t(
                        'guide_why_slot3_desc',
                        'Clone système intégré (Xiaomi, OnePlus, Honor) ou Dossier Sécurisé Samsung (User 150).',
                      )}
                    </p>
                  </div>
                </div>
              </div>

              <div className="rounded-xl bg-[var(--status-warn-bg)] border border-[var(--status-warn-border)] p-3.5 flex items-start gap-2.5">
                <IconAlertTriangle size={16} className="text-[var(--status-warn)] shrink-0 mt-0.5" />
                <div className="min-w-0 flex-1">
                  <div className="text-[12.5px] font-semibold text-[var(--text-primary)]">
                    {t(
                      'guide_why_warn_title',
                      'À éviter : Second Espace Xiaomi et Utilisateurs complets Android',
                    )}
                  </div>
                  <p className="text-[12px] text-[var(--text-secondary)] leading-relaxed mt-0.5">
                    {t(
                      'guide_why_warn_desc',
                      'Contrairement aux profils attachés (Profil Pro, Dual App, Dossier Sécurisé), un utilisateur Android complet ou le Second Espace bascule tout l’écran au lieu de s’ouvrir côte à côte. Utilisez uniquement les méthodes des onglets suivants.',
                    )}
                  </p>
                </div>
              </div>
            </div>
          )}

          {activeTab === 'island' && (
            <div
              id="guide-panel-island"
              role="tabpanel"
              aria-labelledby="guide-tab-island"
              className="flex flex-col gap-3"
            >
              <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3 flex items-center justify-between gap-2 flex-wrap">
                <div className="min-w-0">
                  <div className="text-[13.5px] font-semibold text-[var(--text-primary)]">
                    {t('guide_island_header', 'Island ou Shelter : Profil Professionnel Android (tous appareils)')}
                  </div>
                  <p className="text-[12px] text-[var(--text-secondary)] mt-0.5">
                    {t(
                      'guide_island_sub',
                      'Méthode universelle gratuite qui crée un espace Android natif isolé en 2 minutes.',
                    )}
                  </p>
                </div>
              </div>

              <ol className="flex flex-col gap-2 list-none p-0 m-0">
                <GuideStepCard
                  index={1}
                  title={t('guide_island_s1_title', 'Installer Island (Play Store) ou Shelter (F-Droid)')}
                  body={t(
                    'guide_island_s1_desc',
                    'Sur votre tablette ou téléphone, téléchargez gratuitement Island (Oasis Feng) depuis Google Play Store, ou son alternative open-source Shelter depuis F-Droid.',
                  )}
                />
                <GuideStepCard
                  index={2}
                  title={t('guide_island_s2_title', 'Créer le Profil Professionnel Android')}
                  body={t(
                    'guide_island_s2_desc',
                    'Ouvrez Island et acceptez la création du profil professionnel (Work Profile). Android crée un espace système natif attaché (User 10 ou similaire) sans toucher à vos données personnelles.',
                  )}
                />
                <GuideStepCard
                  index={3}
                  title={t('guide_island_s3_title', 'Activer DOFUS Touch officiel dans ce profil')}
                  body={t(
                    'guide_island_s3_desc',
                    'Dans Island (onglet Mainland), sélectionnez DOFUS Touch puis appuyez sur « + » pour le lier dans le profil pro. Ou plus simple : cliquez sur « Actualiser les profils » en bas de cette fenêtre, puis cliquez sur « Activer l’APK officiel » (1 clic dans DTSync).',
                  )}
                />
                <GuideStepCard
                  index={4}
                  title={t('guide_island_s4_title', 'Prêt à jouer avec session Ankama indépendante')}
                  body={t(
                    'guide_island_s4_desc',
                    'Le Compte 2 passe en statut Prêt. Connectez votre deuxième compte Ankama normalement : les mises à jour Play Store s’appliquent automatiquement sur les deux profils.',
                  )}
                />
              </ol>
            </div>
          )}

          {activeTab === 'dual' && (
            <div
              id="guide-panel-dual"
              role="tabpanel"
              aria-labelledby="guide-tab-dual"
              className="flex flex-col gap-3"
            >
              <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3">
                <div className="text-[13.5px] font-semibold text-[var(--text-primary)]">
                  {t('guide_dual_header', 'Clone système intégré (Dual App / App Twin)')}
                </div>
                <p className="text-[12px] text-[var(--text-secondary)] mt-0.5 leading-relaxed">
                  {t(
                    'guide_dual_sub',
                    'Plusieurs constructeurs intègrent un clone natif au niveau du système Android (souvent User 999 ou 128) qui réutilise l’APK Play Store officiel sans le modifier.',
                  )}
                </p>
              </div>

              <div className="grid grid-cols-1 md:grid-cols-3 gap-2.5">
                <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3 flex flex-col gap-1.5">
                  <div className="text-[12.5px] font-semibold text-[var(--accent)]">
                    Xiaomi / Redmi / POCO
                  </div>
                  <div className="text-[11px] font-medium text-[var(--text-muted)]">
                    HyperOS / MIUI
                  </div>
                  <p className="text-[12px] text-[var(--text-secondary)] leading-relaxed">
                    {t(
                      'guide_dual_xiaomi_desc',
                      'Ouvrez Paramètres > Applications > Applications clonées, puis activez l’interrupteur en face de DOFUS Touch (profil User 999).',
                    )}
                  </p>
                </div>

                <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3 flex flex-col gap-1.5">
                  <div className="text-[12.5px] font-semibold text-[var(--accent)]">
                    OnePlus / OPPO / Realme
                  </div>
                  <div className="text-[11px] font-medium text-[var(--text-muted)]">
                    OxygenOS / ColorOS
                  </div>
                  <p className="text-[12px] text-[var(--text-secondary)] leading-relaxed">
                    {t(
                      'guide_dual_oneplus_desc',
                      'Ouvrez Paramètres > Applications > Cloneur d’applications, sélectionnez DOFUS Touch et activez Créer un clone (User 999).',
                    )}
                  </p>
                </div>

                <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3 flex flex-col gap-1.5">
                  <div className="text-[12.5px] font-semibold text-[var(--accent)]">
                    Honor / Huawei
                  </div>
                  <div className="text-[11px] font-medium text-[var(--text-muted)]">
                    MagicOS / EMUI
                  </div>
                  <p className="text-[12px] text-[var(--text-secondary)] leading-relaxed">
                    {t(
                      'guide_dual_honor_desc',
                      'Ouvrez Paramètres > Applications > App Twin (Application jumelle) et activez DOFUS Touch.',
                    )}
                  </p>
                </div>
              </div>

              <div className="rounded-xl bg-[var(--status-info-bg)] border border-[var(--status-info-border)] p-3.5 flex items-start gap-2.5">
                <IconAlertTriangle size={15} className="text-[var(--status-info)] shrink-0 mt-0.5" />
                <div className="min-w-0 flex-1">
                  <div className="text-[12.5px] font-semibold text-[var(--text-primary)]">
                    {t('guide_dual_samsung_title', 'Note pour tablettes et smartphones Samsung')}
                  </div>
                  <p className="text-[12px] text-[var(--text-secondary)] leading-relaxed mt-0.5">
                    {t(
                      'guide_dual_samsung_desc',
                      'La fonction « Messagerie double » de Samsung est limitée aux applications de chat (WhatsApp, Messenger). Sur Samsung, utilisez plutôt Island / Profil Pro (Compte 2) + Dossier Sécurisé (Compte 3, onglet suivant), ou le profil Clone Android natif (User 13) s’il est proposé sur votre firmware.',
                    )}
                  </p>
                </div>
              </div>
            </div>
          )}

          {activeTab === 'secure' && (
            <div
              id="guide-panel-secure"
              role="tabpanel"
              aria-labelledby="guide-tab-secure"
              className="flex flex-col gap-3"
            >
              <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3">
                <div className="text-[13.5px] font-semibold text-[var(--text-primary)]">
                  {t('guide_secure_header', 'Dossier Sécurisé Samsung (Compte 3 natif, User 150)')}
                </div>
                <p className="text-[12px] text-[var(--text-secondary)] mt-0.5 leading-relaxed">
                  {t(
                    'guide_secure_sub',
                    'Idéal sur Galaxy Tab et Galaxy S pour obtenir un troisième compte officiel en plus du Profil Principal et d’Island.',
                  )}
                </p>
              </div>

              <ol className="flex flex-col gap-2 list-none p-0 m-0">
                <GuideStepCard
                  index={1}
                  title={t('guide_secure_s1_title', 'Activer le Dossier Sécurisé dans les Paramètres Samsung')}
                  body={t(
                    'guide_secure_s1_desc',
                    'Ouvrez Paramètres > Sécurité et confidentialité > Autres paramètres de sécurité > Dossier sécurisé, puis connectez-vous avec votre compte Samsung et choisissez un code PIN.',
                  )}
                />
                <GuideStepCard
                  index={2}
                  title={t('guide_secure_s2_title', 'Ajouter l’application officielle DOFUS Touch')}
                  body={t(
                    'guide_secure_s2_desc',
                    'Ouvrez le Dossier sécurisé sur votre tablette, appuyez sur le bouton « + » (Ajouter des applications), sélectionnez DOFUS Touch puis validez avec Ajouter.',
                  )}
                />
                <GuideStepCard
                  index={3}
                  title={t('guide_secure_s3_title', 'Synchroniser dans DTSync')}
                  body={t(
                    'guide_secure_s3_desc',
                    'Cliquez sur « Actualiser les profils » en bas de cette fenêtre : DTSync détecte automatiquement le profil Dossier Sécurisé (User 150) prêt à être lancé.',
                  )}
                />
                <GuideStepCard
                  index={4}
                  title={t('guide_secure_s4_title', 'Astuce essentielle après chaque redémarrage')}
                  body={t(
                    'guide_secure_s4_desc',
                    'Après un redémarrage complet de la tablette, déverrouillez le Dossier sécurisé une fois sur l’écran de la tablette pour qu’Android monte le profil User 150. Si Samsung Knox masque l’écran de saisie du code PIN (FLAG_SECURE), saisissez le PIN directement sur la tablette avant de lancer la fenêtre PC.',
                  )}
                />
              </ol>
            </div>
          )}

          {activeTab === 'multi' && (
            <div
              id="guide-panel-multi"
              role="tabpanel"
              aria-labelledby="guide-tab-multi"
              className="flex flex-col gap-3"
            >
              <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-4 flex flex-col gap-3">
                <div className="text-[13.5px] font-semibold text-[var(--text-primary)]">
                  {t('guide_multi_header', 'Jouer de 4 à 8 comptes officiels en simultané')}
                </div>
                <p className="text-[12.5px] text-[var(--text-secondary)] leading-relaxed">
                  {t(
                    'guide_multi_desc',
                    'Chaque appareil Android peut porter jusqu’à 3 profils natifs simultanés. En ajoutant simplement un deuxième téléphone ou une deuxième tablette (en câble USB ou sans fil par QR Code Wi-Fi), DTSync fusionne tous vos appareils en une seule équipe fluide de 4 à 8 comptes.',
                  )}
                </p>

                <ul className="grid grid-cols-1 sm:grid-cols-2 gap-2 list-none p-0 m-0 text-[12px]">
                  <li className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] px-3 py-2 flex items-start gap-2">
                    <IconCheck size={14} className="text-[var(--status-ok)] shrink-0 mt-0.5" />
                    <span className="text-[var(--text-primary)]">
                      {t('guide_multi_b1', 'Raccourcis unifiés F1 à F8 et boutons latéraux souris sur toute la flotte')}
                    </span>
                  </li>
                  <li className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] px-3 py-2 flex items-start gap-2">
                    <IconCheck size={14} className="text-[var(--status-ok)] shrink-0 mt-0.5" />
                    <span className="text-[var(--text-primary)]">
                      {t('guide_multi_b2', 'Teams multi-appareils, lancement groupé et mosaïque Grille / Focus')}
                    </span>
                  </li>
                  <li className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] px-3 py-2 flex items-start gap-2">
                    <IconCheck size={14} className="text-[var(--status-ok)] shrink-0 mt-0.5" />
                    <span className="text-[var(--text-primary)]">
                      {t('guide_multi_b3', 'Moins de chauffe et plus de RAM libre sur chaque appareil')}
                    </span>
                  </li>
                  <li className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] px-3 py-2 flex items-start gap-2">
                    <IconCheck size={14} className="text-[var(--status-ok)] shrink-0 mt-0.5" />
                    <span className="text-[var(--text-primary)]">
                      {t('guide_multi_b4', '100 % APK officiel Play Store sur tous les comptes, zéro bricolage')}
                    </span>
                  </li>
                </ul>

                <div className="pt-1">
                  <button
                    id="btn-guide-connect-second-wifi"
                    type="button"
                    onClick={() => openWifiConnectModal('qr')}
                    className="px-4 py-2 rounded-md text-[12.5px] font-semibold bg-[var(--cta-bg)] hover:bg-[var(--cta-bg-hover)] text-[var(--cta-text)] inline-flex items-center gap-2 cursor-pointer transition-colors"
                  >
                    <IconWifi size={14} />
                    <span>{t('guide_multi_cta_wifi', 'Connecter un 2e appareil en Wi-Fi')}</span>
                  </button>
                </div>
              </div>
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="px-4 py-3 border-t border-[var(--border-subtle)] flex items-center justify-between gap-2 flex-wrap shrink-0">
          <button
            id="btn-guide-refresh-profiles"
            type="button"
            onClick={refreshDevicesAndAccounts}
            className="px-3 py-1.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] inline-flex items-center gap-1.5 cursor-pointer"
          >
            <IconRefresh size={13} />
            <span>{t('guide_refresh_profiles_btn', 'Actualiser les profils')}</span>
          </button>
          <button
            id="btn-guide-close"
            type="button"
            onClick={handleClose}
            className="px-4 py-1.5 rounded-md text-[12.5px] font-semibold bg-[var(--cta-bg)] hover:bg-[var(--cta-bg-hover)] text-[var(--cta-text)] cursor-pointer"
          >
            {t('guide_close_btn', 'Compris, fermer')}
          </button>
        </div>
      </div>
    </div>
  );
};
