import React, { useEffect, useRef, useState } from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsync, type AccountGuideTabId } from '../../hooks/useDtsyncIpc';
import { IconChevronDown, IconChevronUp, IconPencil } from '../Icons';
import {
  resolveAccountAlias,
  resolveAccountClass,
  type DetectedAccountStatus,
} from '../../types/dtsync';
import { isAccountSlotRunning } from '../../utils/devices';
import { AccountClassPicker } from './AccountClassPicker';
import { AccountCardActions } from './AccountCardActions';

function getProfileClass(acc: DetectedAccountStatus): string {
  const lower = (acc.kind_desc || '').toLowerCase();
  const action = (acc.action_type || '').toLowerCase();

  if (acc.slot === 1 || acc.user_id === 0 || lower.includes('principal') || lower.includes('main')) {
    return 'tile-principal';
  }
  if (
    action === 'guide_secure' ||
    acc.user_id === 150 ||
    lower.includes('sécuris') ||
    lower.includes('securis') ||
    lower.includes('secure') ||
    lower.includes('knox')
  ) {
    return 'tile-secure';
  }
  if (
    action === 'guide_dual' ||
    acc.user_id === 999 ||
    acc.user_id === 128 ||
    acc.user_id === 13 ||
    lower.includes('dual') ||
    lower.includes('clone') ||
    lower.includes('twin') ||
    lower.includes('intégré') ||
    lower.includes('integre')
  ) {
    return 'tile-dual';
  }
  if (
    action === 'guide_island' ||
    lower.includes('island') ||
    lower.includes('pro') ||
    lower.includes('work') ||
    lower.includes('shelter') ||
    lower.includes('secondaire')
  ) {
    return 'tile-island';
  }
  if (acc.slot === 2) return 'tile-island';
  if (acc.slot === 4) return 'tile-secure';
  return 'tile-dual';
}

function resolveGuideTabForAccount(acc: DetectedAccountStatus): AccountGuideTabId {
  const action = (acc.action_type || '').toLowerCase();
  if (action === 'guide_island') return 'island';
  if (action === 'guide_dual') return 'dual';
  if (action === 'guide_secure') return 'secure';
  const cls = getProfileClass(acc);
  if (cls === 'tile-island') return 'island';
  if (cls === 'tile-dual') return 'dual';
  if (cls === 'tile-secure') return 'secure';
  return 'why';
}

export interface AccountCardProps {
  acc: DetectedAccountStatus;
  deviceSerial: string;
  devIdx: number;
  idx: number;
  isSingleDevice: boolean;
  siblingReadyUids: number[];
  globalSlotNum: number;
  draggedDeviceSerial: string | null;
  dragOverKey: string | null;
  onDragStartCard: (uid: number, serial: string) => void;
  onDragEndCard: () => void;
  onDragOverCard: (scopedKey: string) => void;
  onDragLeaveCard: (scopedKey: string) => void;
  onDropCard: (targetUid: number, targetSerial: string, siblingUids: number[]) => void;
  onMoveAccountByStep: (uid: number, delta: -1 | 1, siblingUids: number[]) => void;
}

export const AccountCard: React.FC<AccountCardProps> = ({
  acc,
  deviceSerial,
  devIdx,
  isSingleDevice,
  siblingReadyUids,
  globalSlotNum,
  draggedDeviceSerial,
  dragOverKey,
  onDragStartCard,
  onDragEndCard,
  onDragOverCard,
  onDragLeaveCard,
  onDropCard,
  onMoveAccountByStep,
}) => {
  const { t } = useI18n();
  const {
    runningAccounts,
    accountAliases,
    accountClasses,
    slotHotkeys,
    openAccountGuideModal,
    launchAccount,
    restartAccount,
    stopAccount,
    focusAccount,
    saveAccountAlias,
    setAccountClass,
    installDofus,
    openPlayStore,
    takeScreenshot,
  } = useDtsync();

  const uid = acc.user_id ?? (acc.slot - 1) * 10;
  const scopedKey = `${deviceSerial}:${uid}`;
  const isRunning = isAccountSlotRunning(acc, deviceSerial, runningAccounts, isSingleDevice);
  const cleanDefault = `${t('account_prefix', 'Compte')} ${acc.slot}`;
  const aliasName = resolveAccountAlias(accountAliases, deviceSerial, uid, cleanDefault);
  const classMeta = resolveAccountClass(accountClasses, deviceSerial, uid);
  const readyPos = siblingReadyUids.indexOf(uid);
  const hotkey = slotHotkeys[globalSlotNum] || `F${globalSlotNum}`;

  const isReady = acc.state === 'Ready' || acc.action_type === 'launch';
  const isNeedInstall = acc.state === 'NeedInstall' || acc.action_type === 'install';
  const isProfileMissing =
    acc.state === 'ProfileMissing' || (acc.action_type || '').startsWith('guide_');
  const guideTab = resolveGuideTabForAccount(acc);
  const idSuffix = devIdx === 0 ? `${uid}` : `${uid}-${devIdx}`;

  const [localBusy, setLocalBusy] = useState(false);
  const busyTimerRef = useRef<number | null>(null);
  const [isEditingAlias, setIsEditingAlias] = useState(false);
  const [editingAliasText, setEditingAliasText] = useState('');
  const skipBlurCommitRef = useRef(false);

  useEffect(() => {
    return () => {
      if (busyTimerRef.current !== null) window.clearTimeout(busyTimerRef.current);
    };
  }, []);

  useEffect(() => {
    if (!isNeedInstall) {
      if (busyTimerRef.current !== null) {
        window.clearTimeout(busyTimerRef.current);
        busyTimerRef.current = null;
      }
      setLocalBusy(false);
    }
  }, [isNeedInstall]);

  const markBusy = () => {
    if (busyTimerRef.current !== null) window.clearTimeout(busyTimerRef.current);
    setLocalBusy(true);
    busyTimerRef.current = window.setTimeout(() => {
      busyTimerRef.current = null;
      setLocalBusy(false);
    }, 1800);
  };

  const profileClass = getProfileClass(acc);
  const shortStatus =
    acc.status_badge ||
    (isReady
      ? t('acc_ready', 'Prêt')
      : isNeedInstall
        ? t('acc_need_activate', 'À activer')
        : isProfileMissing
          ? t('acc_profile_missing', 'À créer')
          : t('acc_uninstalled', 'Non installé'));

  const beginAliasEdit = () => {
    skipBlurCommitRef.current = false;
    setIsEditingAlias(true);
    setEditingAliasText(aliasName);
  };

  const commitAliasEdit = () => {
    if (skipBlurCommitRef.current) {
      skipBlurCommitRef.current = false;
      return;
    }
    const next = editingAliasText.trim();
    setIsEditingAlias(false);
    saveAccountAlias(uid, next, deviceSerial);
  };

  const cancelAliasEdit = () => {
    skipBlurCommitRef.current = true;
    setIsEditingAlias(false);
  };

  return (
    <div
      draggable={isReady}
      onDragStart={() => onDragStartCard(uid, deviceSerial)}
      onDragEnd={onDragEndCard}
      onDragOver={(e) => {
        if (draggedDeviceSerial === deviceSerial) {
          e.preventDefault();
          onDragOverCard(scopedKey);
        }
      }}
      onDragLeave={() => onDragLeaveCard(scopedKey)}
      onDrop={() => onDropCard(uid, deviceSerial, siblingReadyUids)}
      className={`account-card ${profileClass} ${
        isRunning ? 'running' : ''
      } rounded-lg bg-[var(--bg-inset)] border ${
        dragOverKey === scopedKey
          ? 'border-[var(--accent)]'
          : 'border-[var(--border-subtle)]'
      } p-2 flex flex-col gap-1.5 transition-colors`}
    >
      <div className="flex items-start justify-between gap-2">
        <div className="flex items-start gap-1.5 min-w-0 flex-1">
          <span
            className="mt-0.5 px-1.5 py-0.5 rounded text-[11px] font-mono font-semibold bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] shrink-0"
            title={`${t('shortcut_badge_title', 'Raccourci')} ${hotkey}`}
          >
            {hotkey}
          </span>

          {isReady && (
            <div className="mt-0.5 shrink-0">
              <AccountClassPicker
                uid={uid}
                deviceSerial={deviceSerial}
                classMeta={classMeta}
                setAccountClass={setAccountClass}
              />
            </div>
          )}

          <div className="min-w-0 flex-1 flex flex-col">
            <div className="acc-title-wrapper min-w-0 flex items-center gap-1">
              {isEditingAlias ? (
                <input
                  id={`acc-title-${idSuffix}`}
                  type="text"
                  value={editingAliasText}
                  autoFocus
                  onChange={(e) => setEditingAliasText(e.target.value)}
                  onBlur={commitAliasEdit}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') {
                      e.preventDefault();
                      commitAliasEdit();
                    } else if (e.key === 'Escape') {
                      e.preventDefault();
                      e.stopPropagation();
                      cancelAliasEdit();
                    }
                  }}
                  className="acc-title w-full bg-[var(--bg-panel)] border border-[var(--accent-border)] rounded px-1.5 py-0.5 text-[12px] font-semibold text-[var(--text-primary)]"
                />
              ) : (
                <button
                  id={`acc-title-${idSuffix}`}
                  type="button"
                  onClick={beginAliasEdit}
                  aria-label={`${t('btn_edit_team', 'Modifier')} ${aliasName}`}
                  className="acc-title flex items-center gap-1 min-w-0 text-left bg-transparent border-0 p-0 cursor-pointer group"
                >
                  <span className="text-[13px] font-semibold text-[var(--text-primary)] truncate">
                    {aliasName}
                  </span>
                  <span className="acc-edit-icon text-[var(--text-muted)] opacity-50 group-hover:opacity-100 shrink-0">
                    <IconPencil size={11} />
                  </span>
                </button>
              )}
            </div>
            {acc.kind_desc && (
              <span
                className="text-[10.5px] text-[var(--text-muted)] leading-tight truncate mt-0.5"
                title={acc.kind_desc}
              >
                {acc.kind_desc}
              </span>
            )}
          </div>
        </div>

        <div className="flex items-center gap-1 shrink-0">
          {isReady && siblingReadyUids.length > 1 && (
            <div className="flex items-center gap-0.5">
              <button
                type="button"
                disabled={readyPos <= 0}
                onClick={() => onMoveAccountByStep(uid, -1, siblingReadyUids)}
                className="w-6 h-6 rounded bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] disabled:opacity-35 cursor-pointer flex items-center justify-center"
                title={t('order_move_up_title', "Monter dans l'initiative")}
                aria-label={t('order_move_up_aria', "Monter {name} dans l'ordre").replace(
                  '{name}',
                  aliasName,
                )}
              >
                <IconChevronUp size={12} />
              </button>
              <button
                type="button"
                disabled={readyPos === -1 || readyPos >= siblingReadyUids.length - 1}
                onClick={() => onMoveAccountByStep(uid, 1, siblingReadyUids)}
                className="w-6 h-6 rounded bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] disabled:opacity-35 cursor-pointer flex items-center justify-center"
                title={t('order_move_down_title', "Descendre dans l'initiative")}
                aria-label={t('order_move_down_aria', "Descendre {name} dans l'ordre").replace(
                  '{name}',
                  aliasName,
                )}
              >
                <IconChevronDown size={12} />
              </button>
            </div>
          )}
          <span
            id={`badge-user-${idSuffix}`}
            className={`${
              isRunning ? 'running' : ''
            } px-2 py-0.5 rounded text-[11px] font-medium shrink-0 whitespace-nowrap ${
              isRunning
                ? 'bg-[var(--accent-muted)] text-[var(--accent)] border border-[var(--accent-border)]'
                : isReady
                  ? 'bg-[var(--bg-card)] text-[var(--status-ok)] border border-[var(--border-subtle)]'
                  : 'bg-[var(--bg-card)] text-[var(--text-secondary)] border border-[var(--border-subtle)]'
            }`}
          >
            {isRunning ? t('acc_running', 'En jeu') : isReady ? t('acc_ready', 'Prêt') : shortStatus}
          </span>
        </div>
      </div>

      <AccountCardActions
        acc={acc}
        deviceSerial={deviceSerial}
        uid={uid}
        idSuffix={idSuffix}
        aliasName={aliasName}
        globalSlotNum={globalSlotNum}
        isReady={isReady}
        isRunning={isRunning}
        isNeedInstall={isNeedInstall}
        isProfileMissing={isProfileMissing}
        guideTab={guideTab}
        isAccountBusy={localBusy}
        markBusy={markBusy}
        focusAccount={focusAccount}
        launchAccount={launchAccount}
        takeScreenshot={takeScreenshot}
        restartAccount={restartAccount}
        stopAccount={stopAccount}
        installDofus={installDofus}
        openAccountGuideModal={openAccountGuideModal}
        openPlayStore={openPlayStore}
      />
    </div>
  );
};
