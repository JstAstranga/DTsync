import React from 'react';
import { useI18n } from '../I18nProvider';
import { IconBook, IconMonitor, IconSmartphone, IconWifi } from '../Icons';
import {
  getClassSwatchStyle,
  resolveAccountAlias,
  resolveAccountClass,
  type MultiDeviceItem,
  type SavedDevice,
} from '../../types/dtsync';
import type { ActiveModalId } from '../../hooks/useDtsyncIpc';
import { isAccountSlotRunning, sortAccountsByOrder } from '../../utils/devices';

export interface TeamMembersGridProps {
  filteredDevices: MultiDeviceItem[];
  savedDevices: SavedDevice[];
  deviceMirrorStates: Record<string, boolean>;
  runningAccounts: Record<string, boolean>;
  isSingleDevice: boolean;
  accountOrder: number[];
  accountAliases: Record<string, string>;
  accountClasses: Record<string, string>;
  globalReadySlotMap: Map<string, number>;
  slotHotkeys: Record<number, string>;
  isMemberChecked: (serial: string, userId: number) => boolean;
  toggleMemberInActiveTeam: (
    serial: string,
    userId: number,
    slot: number,
    accountName: string,
  ) => void;
  toggleDeviceMirror: (serial: string) => void;
  focusAccount: (userId: number, slot: number, serial?: string) => void;
  launchAccount: (userId: number, title: string, slot: number, serial?: string) => void;
  openWifiConnectModal: () => void;
  openModal: (id: ActiveModalId) => void;
  connectSavedDevice: (sd: SavedDevice) => void;
}

export const TeamMembersGrid: React.FC<TeamMembersGridProps> = ({
  filteredDevices,
  savedDevices,
  deviceMirrorStates,
  runningAccounts,
  isSingleDevice,
  accountOrder,
  accountAliases,
  accountClasses,
  globalReadySlotMap,
  slotHotkeys,
  isMemberChecked,
  toggleMemberInActiveTeam,
  toggleDeviceMirror,
  focusAccount,
  launchAccount,
  openWifiConnectModal,
  openModal,
  connectSavedDevice,
}) => {
  const { t } = useI18n();

  return (
    <div
      id="team-members-container"
      className="team-device-sections-container flex-1 min-h-0 overflow-y-auto pr-1"
    >
      {filteredDevices.length === 0 ? (
        <div className="rounded-xl bg-[var(--bg-panel)] border border-[var(--border-subtle)] p-5 flex flex-col items-center text-center gap-3.5">
          <div className="w-10 h-10 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] flex items-center justify-center text-[var(--accent)]">
            <IconSmartphone size={20} />
          </div>
          <div className="flex flex-col gap-1">
            <div className="text-[15px] font-semibold text-[var(--text-primary)]">
              {t('no_device_short', 'Aucun appareil connecté')}
            </div>
            <p className="text-[12px] text-[var(--text-secondary)] max-w-md leading-relaxed">
              {t(
                'zero_center_desc',
                'Branchez votre appareil Android en USB (avec Débogage USB activé) ou connectez-le sans fil en 10 secondes via QR Code.',
              )}
            </p>
          </div>
          <div
            id="zero-device-guided-steps"
            className="w-full max-w-lg grid grid-cols-3 gap-2 text-left"
          >
            {[
              { num: '1', text: t('zero_step_1', 'Brancher en USB ou Wi-Fi') },
              { num: '2', text: t('zero_step_2', 'Autoriser le débogage RSA') },
              { num: '3', text: t('zero_step_3', 'Lancer vos comptes en 1 clic') },
            ].map((step) => (
              <div
                key={step.num}
                className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] px-2.5 py-2 flex items-center gap-2"
              >
                <span className="w-5 h-5 rounded-full bg-[var(--bg-card)] border border-[var(--accent-border)] text-[11px] font-semibold text-[var(--accent)] flex items-center justify-center shrink-0">
                  {step.num}
                </span>
                <span className="text-[11px] font-medium text-[var(--text-secondary)] leading-tight">
                  {step.text}
                </span>
              </div>
            ))}
          </div>
          <div className="flex flex-wrap items-center justify-center gap-2">
            <button
              type="button"
              onClick={openWifiConnectModal}
              className="px-3.5 py-2 rounded-lg text-[12.5px] font-semibold bg-[var(--cta-bg)] hover:bg-[var(--cta-bg-hover)] text-[var(--cta-text)] flex items-center gap-1.5 cursor-pointer transition-colors"
            >
              <IconWifi size={14} />
              <span>{t('btn_wifi_qr', 'Connecter via Wi-Fi / QR')}</span>
            </button>
            <button
              type="button"
              onClick={() => openModal('usb-guide')}
              className="px-3.5 py-2 rounded-lg text-[12.5px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-strong)] text-[var(--text-primary)] flex items-center gap-1.5 cursor-pointer"
            >
              <IconBook size={14} className="text-[var(--accent)]" />
              <span>{t('btn_usb_guide_steps', 'Guide USB étape par étape')}</span>
            </button>
          </div>
          {savedDevices.length > 0 && (
            <div className="w-full max-w-md pt-2 border-t border-[var(--border-subtle)] flex flex-col gap-1.5 text-left">
              <div className="text-[11px] font-semibold text-[var(--text-muted)]">
                {t('saved_wifi_devices', 'Appareils Wi-Fi mémorisés')}
              </div>
              <div className="flex flex-wrap gap-1.5">
                {savedDevices.slice(0, 4).map((sd) => (
                  <button
                    key={sd.id}
                    type="button"
                    onClick={() => connectSavedDevice(sd)}
                    className="px-2.5 py-1 rounded-md text-[11.5px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--accent)] flex items-center gap-1.5 cursor-pointer"
                  >
                    <IconWifi size={12} />
                    <span>{sd.name || sd.model || sd.ip}</span>
                  </button>
                ))}
              </div>
            </div>
          )}
        </div>
      ) : (
        filteredDevices.map((dev) => {
          const readyAccounts = (dev.accounts || []).filter(
            (a) => a.state === 'Ready' || a.action_type === 'launch',
          );
          const deviceTitle = dev.custom_name || dev.model || dev.serial;
          const isMirroring = deviceMirrorStates[dev.serial] ?? dev.is_mirror_active;

          return (
            <div key={dev.serial} className="team-device-section">
              <div className="team-device-section-header">
                <div className="flex items-center gap-2">
                  <span className="w-2 h-2 rounded-full bg-[var(--status-ok)]" />
                  <span className="text-[13px] font-semibold text-[var(--text-primary)]">
                    {deviceTitle}
                  </span>
                  <span className="text-[11px] text-[var(--text-muted)] tabular-nums">
                    ({readyAccounts.length} {t('ready_plural', 'prêts')})
                  </span>
                </div>

                <button
                  type="button"
                  onClick={() => toggleDeviceMirror(dev.serial)}
                  className={`btn-device-mirror-action btn-mirror ${
                    isMirroring ? 'active' : ''
                  } px-2.5 py-0.5 rounded text-[11px] font-medium flex items-center gap-1 cursor-pointer`}
                >
                  <IconMonitor size={12} />
                  <span>
                    {isMirroring
                      ? t('zen_mirror_status_on', 'Miroir actif')
                      : t('btn_mirror_label', 'Miroir')}
                  </span>
                </button>
              </div>

              <div className="team-device-accounts-grid">
                {(dev.accounts || []).length === 0 ? (
                  <div className="text-[12px] text-[var(--text-muted)] py-2">
                    {t('no_ready_accounts', 'Aucun compte prêt détecté sur cet appareil.')}
                  </div>
                ) : (
                  sortAccountsByOrder(dev.accounts || [], accountOrder).map((acc, idx) => {
                    const uid = acc.user_id ?? (acc.slot - 1) * 10;
                    const cleanDefault = `${t('account_prefix', 'Compte')} ${acc.slot}`;
                    const cleanName = resolveAccountAlias(
                      accountAliases,
                      dev.serial,
                      uid,
                      cleanDefault,
                    );
                    const checked = isMemberChecked(dev.serial, uid);
                    const scopedKey = `${dev.serial}:${uid}`;
                    const isRunning = isAccountSlotRunning(
                      acc,
                      dev.serial,
                      runningAccounts,
                      isSingleDevice,
                    );
                    const globalSlotNum = globalReadySlotMap.get(scopedKey) ?? idx + 1;
                    const hotkey = slotHotkeys[globalSlotNum] || `F${globalSlotNum}`;
                    const isReady = acc.state === 'Ready' || acc.action_type === 'launch';
                    const classMeta = resolveAccountClass(accountClasses, dev.serial, uid);

                    return (
                      <div
                        key={`${dev.serial}-${acc.slot}-${uid}`}
                        className={`rounded-lg px-2.5 py-2 border flex items-center justify-between gap-2 transition-colors ${
                          isRunning
                            ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
                            : checked
                              ? 'bg-[var(--bg-inset)] border-[var(--border-strong)]'
                              : 'bg-[var(--bg-inset)] border-[var(--border-subtle)] opacity-80'
                        }`}
                      >
                        <div className="flex items-center gap-2 min-w-0 flex-1">
                          <input
                            id={`team-chk-${dev.serial}-${uid}`}
                            type="checkbox"
                            checked={checked && isReady}
                            disabled={!isReady}
                            aria-label={cleanName}
                            onChange={() =>
                              toggleMemberInActiveTeam(dev.serial, uid, acc.slot, cleanName)
                            }
                            className="w-3.5 h-3.5 accent-[var(--accent)] cursor-pointer shrink-0"
                          />

                          <button
                            type="button"
                            disabled={!isReady}
                            onClick={() =>
                              isRunning
                                ? focusAccount(uid, globalSlotNum, dev.serial)
                                : launchAccount(uid, cleanName, globalSlotNum, dev.serial)
                            }
                            className="px-1.5 py-0.5 rounded bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] font-mono text-[11px] font-semibold text-[var(--text-secondary)] hover:text-[var(--accent)] cursor-pointer shrink-0 disabled:opacity-50"
                            title={
                              isRunning
                                ? `${t('acc_show', 'Afficher')} (${hotkey})`
                                : `${t('acc_launch', 'Lancer')} (${hotkey})`
                            }
                          >
                            {hotkey}
                          </button>

                          {classMeta && (
                            <span
                              className="px-1.5 py-0.5 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[11px] font-semibold flex items-center gap-1 shrink-0"
                              title={classMeta.name}
                            >
                              <span
                                className="w-2 h-2 rounded-full shrink-0"
                                style={getClassSwatchStyle(classMeta)}
                              />
                              <span className="text-[var(--text-secondary)]">{classMeta.name}</span>
                            </span>
                          )}

                          <label
                            htmlFor={`team-chk-${dev.serial}-${uid}`}
                            className="flex items-center gap-2 min-w-0 flex-1 cursor-pointer"
                          >
                            <span className="text-[13px] font-medium text-[var(--text-primary)] truncate">
                              {cleanName}
                            </span>

                            <span className="text-[11px] text-[var(--text-muted)] truncate">
                              {acc.kind_desc || `Slot ${acc.slot}`}
                            </span>
                          </label>
                        </div>

                        <div className="flex items-center gap-1.5 shrink-0">
                          <span
                            className={`text-[11px] font-medium px-1.5 py-0.5 rounded ${
                              isRunning
                                ? 'bg-[var(--bg-panel)] text-[var(--accent)]'
                                : isReady
                                  ? 'text-[var(--status-ok)]'
                                  : 'text-[var(--text-secondary)]'
                            }`}
                          >
                            {isRunning
                              ? t('acc_running', 'En jeu')
                              : isReady
                                ? t('acc_ready', 'Prêt')
                                : acc.status_badge || t('acc_need_activate', 'À configurer')}
                          </span>

                          {isReady && (
                            <button
                              type="button"
                              onClick={() =>
                                isRunning
                                  ? focusAccount(uid, globalSlotNum, dev.serial)
                                  : launchAccount(uid, cleanName, globalSlotNum, dev.serial)
                              }
                              className="px-2.5 py-0.5 rounded text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer"
                            >
                              {isRunning
                                ? t('acc_show', 'Afficher')
                                : t('acc_launch', 'Lancer')}
                            </button>
                          )}
                        </div>
                      </div>
                    );
                  })
                )}
              </div>
            </div>
          );
        })
      )}
    </div>
  );
};
