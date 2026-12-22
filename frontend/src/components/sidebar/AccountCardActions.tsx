import React from 'react';
import { useI18n } from '../I18nProvider';
import {
  IconBook,
  IconCamera,
  IconPlay,
  IconRefresh,
  IconStop,
  IconZap,
} from '../Icons';
import type { DetectedAccountStatus } from '../../types/dtsync';
import type { AccountGuideTabId } from '../../hooks/useDtsyncIpc';

export interface AccountCardActionsProps {
  acc: DetectedAccountStatus;
  deviceSerial: string;
  uid: number;
  idSuffix: string;
  aliasName: string;
  globalSlotNum: number;
  isReady: boolean;
  isRunning: boolean;
  isNeedInstall: boolean;
  isProfileMissing: boolean;
  guideTab: AccountGuideTabId;
  isAccountBusy: boolean;
  markBusy: () => void;
  focusAccount: (userId: number, slot: number, serial?: string) => void;
  launchAccount: (userId: number, title: string, slot: number, serial?: string) => void;
  takeScreenshot: (slot?: number, clipboardOnly?: boolean, serial?: string) => void;
  restartAccount: (userId: number, title: string, slot: number, serial?: string) => void;
  stopAccount: (userId: number, serial?: string) => void;
  installDofus: (userId: number, slot: number, serial?: string) => void;
  openAccountGuideModal: (tab?: AccountGuideTabId) => void;
  openPlayStore: () => void;
}

export const AccountCardActions: React.FC<AccountCardActionsProps> = ({
  acc,
  deviceSerial,
  uid,
  idSuffix,
  aliasName,
  globalSlotNum,
  isReady,
  isRunning,
  isNeedInstall,
  isProfileMissing,
  guideTab,
  isAccountBusy,
  markBusy,
  focusAccount,
  launchAccount,
  takeScreenshot,
  restartAccount,
  stopAccount,
  installDofus,
  openAccountGuideModal,
  openPlayStore,
}) => {
  const { t } = useI18n();

  return (
    <div className="flex items-center gap-1.5">
      {isReady ? (
        <>
          <button
            id={`btn-launch-${idSuffix}`}
            type="button"
            data-user-id={uid}
            data-action="launch_account"
            onClick={() =>
              isRunning
                ? focusAccount(uid, globalSlotNum, deviceSerial)
                : launchAccount(uid, aliasName, globalSlotNum, deviceSerial)
            }
            className={`btn-card-launch launch-account flex-1 py-1.5 px-2.5 rounded text-[12px] font-medium border flex items-center justify-center gap-1.5 cursor-pointer transition-colors ${
              isRunning
                ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-primary)]'
            }`}
          >
            {!isRunning && <IconPlay size={11} />}
            <span>{isRunning ? t('acc_show', 'Afficher') : t('acc_launch', 'Lancer')}</span>
          </button>

          {isRunning && (
            <>
              <button
                type="button"
                onClick={() => takeScreenshot(globalSlotNum, false, deviceSerial)}
                className="px-2 py-1.5 rounded text-[11px] bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--accent)] cursor-pointer"
                title={`Capture d'écran de ${aliasName}`}
                aria-label={`Capture d'écran de ${aliasName}`}
              >
                <IconCamera size={12} />
              </button>
              <button
                type="button"
                onClick={() => restartAccount(uid, aliasName, globalSlotNum, deviceSerial)}
                className="btn-restart px-2 py-1.5 text-[11px] font-medium flex items-center gap-1 cursor-pointer"
                title={`Relancer ${aliasName}`}
                aria-label={`Relancer ${aliasName}`}
              >
                <IconRefresh size={12} />
              </button>
              <button
                type="button"
                onClick={() => stopAccount(uid, deviceSerial)}
                className="px-2 py-1.5 rounded text-[11px] font-medium bg-[var(--bg-card)] hover:border-[var(--status-err-border)] border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-[var(--status-err)] cursor-pointer"
                title={`${t('btn_stop_short', 'Arrêter')} ${aliasName}`}
                aria-label={`${t('btn_stop_short', 'Arrêter')} ${aliasName}`}
              >
                <IconStop size={11} />
              </button>
            </>
          )}
        </>
      ) : isNeedInstall ? (
        <button
          type="button"
          disabled={isAccountBusy}
          onClick={() => {
            markBusy();
            installDofus(uid, acc.slot, deviceSerial);
          }}
          className={`auto-install-gold flex-1 py-1.5 px-2 rounded text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--status-warn-border)] text-[var(--status-warn)] flex items-center justify-center gap-1.5 transition-opacity ${
            isAccountBusy ? 'opacity-65 cursor-wait' : 'cursor-pointer'
          }`}
        >
          {isAccountBusy ? (
            <IconRefresh size={12} className="animate-spin" />
          ) : (
            <IconZap size={12} />
          )}
          <span>
            {isAccountBusy
              ? t('acc_installing', 'Installation...')
              : t('btn_activate_official_apk', "Activer l'APK officiel")}
          </span>
        </button>
      ) : isProfileMissing ? (
        <button
          type="button"
          onClick={() => openAccountGuideModal(guideTab)}
          className="flex-1 py-1.5 px-2.5 rounded text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] hover:border-[var(--accent-border)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center justify-center gap-1.5 cursor-pointer transition-colors"
        >
          <IconBook size={12} />
          <span>{t('btn_configure_guide', 'Configurer (Guide)')}</span>
        </button>
      ) : (
        <>
          <button
            type="button"
            onClick={() => openPlayStore()}
            className="flex-1 py-1.5 px-2 rounded text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
          >
            Play Store
          </button>
          <button
            type="button"
            onClick={() => openAccountGuideModal('why')}
            className="py-1.5 px-2 rounded text-[11px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            {t('btn_guide_short', 'Guide')}
          </button>
        </>
      )}
    </div>
  );
};
