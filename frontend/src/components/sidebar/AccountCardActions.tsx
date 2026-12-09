import React from 'react';
import { useI18n } from '../I18nProvider';
import {
  IconCamera,
  IconPlay,
  IconRefresh,
  IconStop,
  IconTrash,
  IconZap,
} from '../Icons';
import type { DetectedAccountStatus } from '../../types/dtsync';
import type { ActiveModalId, DeleteCloneTarget } from '../../hooks/useDtsyncIpc';

export interface AccountCardActionsProps {
  acc: DetectedAccountStatus;
  deviceSerial: string;
  uid: number;
  idSuffix: string;
  aliasName: string;
  globalSlotNum: number;
  isReady: boolean;
  isRunning: boolean;
  isCloneMissing: boolean;
  isNeedInstall: boolean;
  isClonedProfile: boolean;
  isAccountBusy: boolean;
  markBusy: () => void;
  focusAccount: (userId: number, slot: number, serial?: string) => void;
  launchAccount: (userId: number, title: string, slot: number, serial?: string) => void;
  takeScreenshot: (slot?: number, clipboardOnly?: boolean, serial?: string) => void;
  restartAccount: (userId: number, title: string, slot: number, serial?: string) => void;
  stopAccount: (userId: number, serial?: string) => void;
  installDofus: (userId: number, slot: number, serial?: string) => void;
  openDeleteCloneModal: (target: DeleteCloneTarget) => void;
  createClone: (serial: string, slot: number) => void;
  openModal: (id: ActiveModalId) => void;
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
  isCloneMissing,
  isNeedInstall,
  isClonedProfile,
  isAccountBusy,
  markBusy,
  focusAccount,
  launchAccount,
  takeScreenshot,
  restartAccount,
  stopAccount,
  installDofus,
  openDeleteCloneModal,
  createClone,
  openModal,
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

          {isClonedProfile && acc.needs_update && (
            <button
              id={`btn-update-clone-${idSuffix}`}
              type="button"
              disabled={isAccountBusy}
              onClick={() => {
                markBusy();
                installDofus(uid, acc.slot, deviceSerial);
              }}
              className={`px-2 py-1.5 rounded text-[11px] font-semibold bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--status-warn-border)] text-[var(--status-warn)] flex items-center gap-1 transition-opacity ${
                isAccountBusy ? 'opacity-65 cursor-wait' : 'cursor-pointer'
              }`}
              title={t(
                'btn_update_clone_title',
                'Version plus ancienne que le jeu officiel : mettre à jour ce clone',
              )}
            >
              <IconRefresh size={11} className={isAccountBusy ? 'animate-spin' : ''} />
              <span>{t('btn_update_clone', 'Mettre à jour')}</span>
            </button>
          )}

          {isClonedProfile && !isRunning && (
            <button
              type="button"
              onClick={() =>
                openDeleteCloneModal({
                  userId: uid,
                  slot: acc.slot,
                  name: aliasName,
                  serial: deviceSerial,
                })
              }
              className="px-2 py-1.5 rounded text-[11px] bg-[var(--bg-card)] hover:border-[var(--status-err-border)] border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-[var(--status-err)] cursor-pointer"
              title={`${t('btn_del_team', 'Supprimer')} ${aliasName}`}
              aria-label={`${t('btn_del_team', 'Supprimer')} ${aliasName}`}
            >
              <IconTrash size={12} />
            </button>
          )}
        </>
      ) : isCloneMissing ? (
        <>
          <button
            type="button"
            disabled={isAccountBusy}
            onClick={() => {
              markBusy();
              createClone(deviceSerial, acc.slot);
            }}
            className={`flex-1 py-1.5 px-2.5 rounded text-[12px] font-semibold bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] flex items-center justify-center gap-1 transition-opacity ${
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
                ? t('acc_preparing', 'Préparation...')
                : t('btn_act_clone1_1click', 'Préparer (1 clic)')}
            </span>
          </button>
          <button
            type="button"
            onClick={() => openModal('account-guide')}
            className="py-1.5 px-2 rounded text-[11px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            {t('btn_guide_short', 'Guide')}
          </button>
        </>
      ) : isNeedInstall ? (
        <button
          type="button"
          disabled={isAccountBusy}
          onClick={() => {
            markBusy();
            installDofus(uid, acc.slot, deviceSerial);
          }}
          className={`auto-install-gold flex-1 py-1.5 px-2 rounded text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--status-warn-border)] text-[var(--status-warn)] transition-opacity ${
            isAccountBusy ? 'opacity-65 cursor-wait' : 'cursor-pointer'
          }`}
        >
          {isAccountBusy
            ? t('acc_installing', 'Installation...')
            : t('btn_install_dofus', 'Installer DOFUS Touch')}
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
            onClick={() => openModal('account-guide')}
            className="py-1.5 px-2 rounded text-[11px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
          >
            {t('btn_guide_short', 'Guide')}
          </button>
        </>
      )}
    </div>
  );
};
