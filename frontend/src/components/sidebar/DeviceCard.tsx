import React, { useEffect, useRef, useState } from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsync, useDtsyncTelemetry } from '../../hooks/useDtsyncIpc';
import {
  IconActivity,
  IconBook,
  IconChevronDown,
  IconGrid,
  IconMonitor,
  IconPencil,
  IconPlay,
  IconTrash,
} from '../Icons';
import type { MultiDeviceItem, SavedDevice } from '../../types/dtsync';
import { isWifiConnection, sortAccountsByOrder } from '../../utils/devices';
import { AccountCard } from './AccountCard';

const DeviceVitalsRow: React.FC<{
  batteryPercent: number | null;
  temperatureC: number | null;
  latencyMs: number | null;
}> = React.memo(({ batteryPercent, temperatureC, latencyMs }) => (
  <div className="flex items-center gap-2 text-[var(--text-secondary)] tabular-nums">
    <span className="device-vital-badge">
      {typeof batteryPercent === 'number' ? `${batteryPercent}%` : '--%'}
    </span>
    <span className="text-[var(--border-strong)]">·</span>
    <span
      className="device-vital-badge font-medium"
      style={{
        color:
          typeof temperatureC === 'number'
            ? temperatureC >= 40.5
              ? 'var(--status-warn)'
              : temperatureC <= 34.0
                ? 'var(--accent)'
                : 'var(--status-ok)'
            : undefined,
      }}
    >
      {typeof temperatureC === 'number' ? `${temperatureC.toFixed(1)}°C` : '--°C'}
    </span>
    <span className="text-[var(--border-strong)]">·</span>
    <span className="device-vital-badge">
      {typeof latencyMs === 'number' ? `${latencyMs}ms` : '--ms'}
    </span>
  </div>
));

const DeviceCardHeader: React.FC<{
  dev: MultiDeviceItem;
  displayName: string;
  isWifi: boolean;
  isUsb3: boolean;
  isCollapsed: boolean;
  hasMultiDevices: boolean;
  savedMatch: SavedDevice | undefined;
}> = ({ dev, displayName, isWifi, isUsb3, isCollapsed, hasMultiDevices, savedMatch }) => {
  const { t } = useI18n();
  const { vitals } = useDtsyncTelemetry();
  const { openRemoveDeviceModal, toggleDeviceCollapse, renameDevice } = useDtsync();

  const [isEditingName, setIsEditingName] = useState(false);
  const [editingText, setEditingText] = useState('');
  const isEditingRef = useRef(false);
  const skipBlurCommitRef = useRef(false);

  useEffect(() => {
    return () => {
      if (isEditingRef.current) {
        isEditingRef.current = false;
        const win = window as unknown as Record<string, unknown>;
        win._isEditingDeviceName = false;
        win._editingDeviceSerial = null;
        if (typeof win.flushPendingMultiDevices === 'function') {
          (win.flushPendingMultiDevices as () => void)();
        }
      }
    };
  }, []);

  const beginDeviceEdit = () => {
    skipBlurCommitRef.current = false;
    isEditingRef.current = true;
    const win = window as unknown as Record<string, unknown>;
    win._isEditingDeviceName = true;
    win._editingDeviceSerial = dev.serial;
    setIsEditingName(true);
    setEditingText(dev.custom_name || dev.model || dev.serial);
  };

  const commitDeviceEdit = () => {
    if (skipBlurCommitRef.current) {
      skipBlurCommitRef.current = false;
      return;
    }
    isEditingRef.current = false;
    const win = window as unknown as Record<string, unknown>;
    win._isEditingDeviceName = false;
    win._editingDeviceSerial = null;
    const original = dev.custom_name || dev.model || dev.serial;
    const next = editingText.trim();
    setIsEditingName(false);
    if (next && next !== original) {
      renameDevice(dev.serial, next);
    }
    if (typeof win.flushPendingMultiDevices === 'function') {
      (win.flushPendingMultiDevices as () => void)();
    }
  };

  const cancelDeviceEdit = () => {
    skipBlurCommitRef.current = true;
    isEditingRef.current = false;
    const win = window as unknown as Record<string, unknown>;
    win._isEditingDeviceName = false;
    win._editingDeviceSerial = null;
    setIsEditingName(false);
    if (typeof win.flushPendingMultiDevices === 'function') {
      (win.flushPendingMultiDevices as () => void)();
    }
  };

  const batteryPercent = hasMultiDevices ? dev.battery_percent : vitals.battery_percent;
  const temperatureC = hasMultiDevices ? dev.temperature_c : vitals.temperature_c;
  const latencyMs = hasMultiDevices ? dev.latency_ms : vitals.latency_ms;

  return (
    <>
      <div className="device-group-top-row rounded-t-xl px-3 py-2 bg-[var(--bg-inset)] border-b border-[var(--border-subtle)] flex items-center justify-between gap-2">
        <div className="flex items-center gap-2 min-w-0 flex-1">
          <span
            className={`w-2 h-2 rounded-full shrink-0 ${
              dev.is_paused ? 'bg-[var(--status-warn)]' : 'bg-[var(--status-ok)]'
            }`}
          />
          {isEditingName ? (
            <input
              type="text"
              value={editingText}
              autoFocus
              onChange={(e) => setEditingText(e.target.value)}
              onBlur={commitDeviceEdit}
              onKeyDown={(e) => {
                if (e.key === 'Enter') {
                  e.preventDefault();
                  commitDeviceEdit();
                } else if (e.key === 'Escape') {
                  e.preventDefault();
                  e.stopPropagation();
                  cancelDeviceEdit();
                }
              }}
              className="device-name-title w-full bg-[var(--bg-panel)] border border-[var(--accent-border)] rounded px-1.5 py-0.5 text-[12px] font-semibold text-[var(--text-primary)]"
            />
          ) : (
            <button
              type="button"
              onClick={beginDeviceEdit}
              className="device-name-title flex items-center gap-1 min-w-0 text-left bg-transparent border-0 p-0 cursor-pointer group"
              aria-label={`${t('btn_edit_team', 'Modifier')} ${displayName}`}
              title={displayName}
            >
              <span className="text-[13px] font-semibold text-[var(--text-primary)] truncate">
                {displayName}
              </span>
              <span className="device-edit-pencil text-[var(--text-muted)] opacity-60 group-hover:opacity-100">
                <IconPencil size={11} />
              </span>
            </button>
          )}
        </div>

        <div className="flex items-center gap-1 shrink-0">
          <button
            type="button"
            onClick={() =>
              openRemoveDeviceModal({
                serial: dev.serial,
                name: displayName,
                isWifi,
                savedId: savedMatch?.id,
              })
            }
            className="btn-remove-device w-6 h-6 rounded text-[11px] bg-[var(--bg-card)] hover:border-[var(--status-err-border)] border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-[var(--status-err)] cursor-pointer shrink-0 flex items-center justify-center"
            title={t('remove_device_forever_title', 'Supprimer entièrement cet appareil de DTSync')}
            aria-label={`${t('btn_del_team', 'Supprimer')} ${displayName}`}
          >
            <IconTrash size={12} />
          </button>
          <button
            type="button"
            onClick={() => toggleDeviceCollapse(dev.serial)}
            className="btn-device-collapse w-6 h-6 rounded text-[11px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer shrink-0 flex items-center justify-center"
            aria-expanded={!isCollapsed}
            aria-label={isCollapsed ? t('btn_expand', 'Déplier') : t('btn_collapse', 'Réduire')}
            title={isCollapsed ? t('btn_expand', 'Déplier') : t('btn_collapse', 'Réduire')}
          >
            <IconChevronDown
              size={12}
              className={`transition-transform ${isCollapsed ? '-rotate-90' : ''}`}
            />
          </button>
        </div>
      </div>

      {/* Device Connection & Compact Health Line */}
      <div className="px-3 py-1.5 border-b border-[var(--border-subtle)] flex items-center justify-between gap-2 text-[11px]">
        <div className="flex items-center gap-1.5 min-w-0">
          <span
            className={`device-status-badge device-status-connected inline-flex items-center gap-1 font-medium ${
              dev.is_paused ? 'text-[var(--status-warn)]' : 'text-[var(--accent)]'
            }`}
          >
            {dev.is_paused
              ? t('paused_short', 'En pause')
              : isWifi
                ? 'Wi-Fi ADB'
                : isUsb3
                  ? 'USB 3.0'
                  : 'USB 2.0'}
          </span>
        </div>

        <DeviceVitalsRow
          batteryPercent={batteryPercent}
          temperatureC={temperatureC}
          latencyMs={latencyMs}
        />
      </div>
    </>
  );
};

export interface DeviceCardProps {
  dev: MultiDeviceItem;
  devIdx: number;
  hasMultiDevices: boolean;
  isSingleDevice: boolean;
  globalReadySlotMap: Map<string, number>;
  draggedDeviceSerial: string | null;
  dragOverKey: string | null;
  onDragStartCard: (uid: number, serial: string) => void;
  onDragEndCard: () => void;
  onDragOverCard: (scopedKey: string) => void;
  onDragLeaveCard: (scopedKey: string) => void;
  onDropCard: (targetUid: number, targetSerial: string, siblingUids: number[]) => void;
  onMoveAccountByStep: (uid: number, delta: -1 | 1, siblingUids: number[]) => void;
}

export const DeviceCard: React.FC<DeviceCardProps> = ({
  dev,
  devIdx,
  hasMultiDevices,
  isSingleDevice,
  globalReadySlotMap,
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
    savedDevices,
    collapsedDevices,
    deviceMirrorStates,
    accountOrder,
    launchDeviceAll,
    launchQuickSession,
    toggleDeviceMirror,
    toggleDeviceAutoConnect,
    resumeDevice,
    disconnectDevice,
    openAccountGuideModal,
  } = useDtsync();

  const displayName = dev.custom_name || dev.model || dev.serial;
  const isWifi = isWifiConnection(dev.connection_type, dev.serial);
  const isUsb3 =
    !isWifi &&
    ((dev.connection_type || '').includes('3.0') || (dev.usb_speed || '').includes('3.0'));
  const isCollapsed = Boolean(collapsedDevices[dev.serial]);
  const isMirroring = deviceMirrorStates[dev.serial] ?? dev.is_mirror_active;
  const savedMatch = savedDevices.find(
    (sd) => sd.id === dev.serial || sd.ip === dev.serial.split(':')[0],
  );
  const sortedAccounts = sortAccountsByOrder(dev.accounts || [], accountOrder);
  const siblingReadyUids = sortedAccounts
    .filter((a) => a.state === 'Ready' || a.action_type === 'launch')
    .map((a) => a.user_id ?? (a.slot - 1) * 10);
  const detectedNativeProfilesCount = sortedAccounts.filter(
    (a) => a.state === 'Ready' || a.state === 'NeedInstall',
  ).length;

  return (
    <section
      data-original-name={dev.model || dev.serial}
      className="device-group-bento shrink-0 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] overflow-visible"
    >
      <DeviceCardHeader
        dev={dev}
        displayName={displayName}
        isWifi={isWifi}
        isUsb3={isUsb3}
        isCollapsed={isCollapsed}
        hasMultiDevices={hasMultiDevices}
        savedMatch={savedMatch}
      />

      {/* Device Actions */}
      <div className="device-group-actions-row px-3 py-2 border-b border-[var(--border-subtle)] flex flex-col gap-1.5">
        <div className="grid grid-cols-2 gap-1.5">
          <button
            type="button"
            onClick={() => launchDeviceAll(dev.serial)}
            className="py-1.5 px-2.5 rounded-md text-[12px] font-semibold bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] flex items-center justify-center gap-1.5 cursor-pointer transition-colors whitespace-nowrap truncate"
            title={t('launch_device_accounts_title', 'Lancer tous les comptes de cet appareil')}
          >
            <IconPlay size={12} />
            <span>{t('btn_launch_all_short', 'Lancer tous')}</span>
          </button>

          <button
            type="button"
            onClick={() => launchQuickSession(dev.serial)}
            className="py-1.5 px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center justify-center gap-1.5 cursor-pointer transition-colors whitespace-nowrap truncate"
            title={t(
              'btn_quick_tile_title',
              'Ouvrir tous les comptes de cet appareil et les disposer en grille',
            )}
          >
            <IconGrid size={12} />
            <span>{t('btn_quick_tile', 'Lancer + Grille')}</span>
          </button>
        </div>

        <div className="grid grid-cols-3 gap-1.5">
          <button
            type="button"
            aria-pressed={isMirroring}
            onClick={() => toggleDeviceMirror(dev.serial)}
            className={`btn-device-mirror-action btn-device-mirror-quick btn-mirror ${
              isMirroring ? 'active' : ''
            } py-1 px-2 rounded-md text-[11px] font-medium flex items-center justify-center gap-1 cursor-pointer transition-colors whitespace-nowrap truncate`}
          >
            <IconMonitor size={12} />
            <span>{t('btn_mirror_label', 'Miroir')}</span>
          </button>

          <button
            type="button"
            onClick={() =>
              toggleDeviceAutoConnect(
                savedMatch?.id || dev.serial,
                !(savedMatch?.auto_connect),
              )
            }
            className={`btn-auto-device-pill py-1 px-2 rounded-md text-[11px] font-medium border flex items-center justify-center gap-1 cursor-pointer whitespace-nowrap truncate ${
              savedMatch?.auto_connect
                ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                : 'bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-[var(--text-primary)]'
            }`}
          >
            <IconActivity size={11} />
            <span>Auto</span>
          </button>

          {dev.is_paused ? (
            <button
              type="button"
              onClick={() => resumeDevice(dev.serial)}
              className="py-1 px-2 rounded-md text-[11px] font-medium bg-[var(--accent-muted)] border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer whitespace-nowrap truncate"
            >
              {t('btn_reactivate', 'Réactiver')}
            </button>
          ) : (
            <button
              type="button"
              onClick={() => disconnectDevice(dev.serial)}
              className="btn-device-disconnect py-1 px-2 rounded-md text-[11px] font-medium bg-[var(--bg-inset)] hover:border-[var(--status-err-border)] border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-[var(--status-err)] cursor-pointer whitespace-nowrap truncate"
            >
              {t('btn_deco_short', 'Déco')}
            </button>
          )}
        </div>
      </div>

      {/* Accounts List */}
      {!isCollapsed && (
        <div className="p-2 flex flex-col gap-1.5">
          {sortedAccounts.map((acc, idx) => {
            const uid = acc.user_id ?? (acc.slot - 1) * 10;
            const scopedKey = `${dev.serial}:${uid}`;
            const globalSlotNum = globalReadySlotMap.get(scopedKey) ?? idx + 1;

            return (
              <AccountCard
                key={`${dev.serial}-${acc.slot}-${uid}`}
                acc={acc}
                deviceSerial={dev.serial}
                devIdx={devIdx}
                idx={idx}
                isSingleDevice={isSingleDevice}
                siblingReadyUids={siblingReadyUids}
                globalSlotNum={globalSlotNum}
                draggedDeviceSerial={draggedDeviceSerial}
                dragOverKey={dragOverKey}
                onDragStartCard={onDragStartCard}
                onDragEndCard={onDragEndCard}
                onDragOverCard={onDragOverCard}
                onDragLeaveCard={onDragLeaveCard}
                onDropCard={onDropCard}
                onMoveAccountByStep={onMoveAccountByStep}
              />
            );
          })}
          {detectedNativeProfilesCount < 3 && (
            <button
              type="button"
              onClick={() => openAccountGuideModal('why')}
              className="mt-0.5 py-1.5 px-2.5 rounded-lg text-[11.5px] font-medium bg-transparent hover:bg-[var(--bg-inset)] border border-dashed border-[var(--border-subtle)] hover:border-[var(--border-strong)] text-[var(--text-muted)] hover:text-[var(--text-primary)] flex items-center justify-center gap-1.5 cursor-pointer transition-colors"
            >
              <IconBook size={12} />
              <span>{t('btn_device_guide_official', '+ Guide multi-comptes officiel')}</span>
            </button>
          )}
        </div>
      )}
    </section>
  );
};
