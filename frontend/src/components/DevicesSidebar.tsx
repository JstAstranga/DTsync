import React, { useMemo, useState } from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync } from '../hooks/useDtsyncIpc';
import { IconBook, IconRefresh, IconTrash, IconZap } from './Icons';
import {
  buildEffectiveDevices,
  buildGlobalReadySlotMap,
  isWifiConnection,
} from '../utils/devices';
import { ZeroDeviceWizard } from './sidebar/ZeroDeviceWizard';
import { DeviceCard } from './sidebar/DeviceCard';

export const DevicesSidebar: React.FC<{ hidden?: boolean }> = ({ hidden = false }) => {
  const { t } = useI18n();
  const {
    deviceInfo,
    multiDevices,
    accountsDetected,
    accountOrder,
    savedDevices,
    cloneProgress,
    openModal,
    openWifiConnectModal,
    deleteSavedDevice,
    reorderAccounts,
    disconnectAllDevices,
    refreshDevicesAndAccounts,
    connectSavedDevice,
    toggleAutoConnectAll,
    cycleNext,
    cyclePrev,
  } = useDtsync();

  const autoAllEnabled = useMemo(
    () => savedDevices.length > 0 && savedDevices.every((d) => d.auto_connect),
    [savedDevices],
  );
  const [draggedUid, setDraggedUid] = useState<number | null>(null);
  const [draggedDeviceSerial, setDraggedDeviceSerial] = useState<string | null>(null);
  const [dragOverKey, setDragOverKey] = useState<string | null>(null);

  const effectiveDevices = useMemo(
    () => buildEffectiveDevices(multiDevices, deviceInfo, accountsDetected),
    [multiDevices, deviceInfo, accountsDetected],
  );

  const connectedDevicesCount = useMemo(
    () => effectiveDevices.filter((d) => d.is_connected && !d.is_paused).length,
    [effectiveDevices],
  );

  const disconnectedSavedDevices = useMemo(() => {
    return savedDevices.filter((sd) => {
      const sdIp = (sd.ip || '').trim();
      const sdModel = (sd.model || '').trim().toLowerCase();
      const sdName = (sd.name || '').trim().toLowerCase();
      return !effectiveDevices.some((dev) => {
        if (!dev.is_connected || dev.is_paused) return false;
        if (dev.serial === sd.id) return true;
        if (sdIp && (dev.serial === sdIp || dev.serial.startsWith(`${sdIp}:`))) return true;
        const isDevWifi = isWifiConnection(dev.connection_type, dev.serial);
        if (isDevWifi) {
          const dModel = (dev.model || '').trim().toLowerCase();
          const dCustom = (dev.custom_name || '').trim().toLowerCase();
          if (sdModel && dModel && sdModel === dModel) return true;
          if (sdName && (dCustom === sdName || dModel === sdName)) return true;
        }
        return false;
      });
    });
  }, [savedDevices, effectiveDevices]);

  const readyCount = useMemo(() => {
    const allAccounts = effectiveDevices.flatMap((d) => d.accounts || []);
    return allAccounts.filter((a) => a.state === 'Ready').length;
  }, [effectiveDevices]);

  const totalSlotsCount = useMemo(() => {
    const allAccounts = effectiveDevices.flatMap((d) => d.accounts || []);
    return allAccounts.length || 4;
  }, [effectiveDevices]);

  const globalReadySlotMap = useMemo(
    () => buildGlobalReadySlotMap(effectiveDevices, accountOrder),
    [effectiveDevices, accountOrder],
  );

  const handleCardDrop = (targetUid: number, targetSerial: string, siblingUids: number[]) => {
    setDragOverKey(null);
    if (draggedUid === null || draggedDeviceSerial !== targetSerial || draggedUid === targetUid) {
      setDraggedUid(null);
      setDraggedDeviceSerial(null);
      return;
    }
    const baseOrder = accountOrder.length > 0 ? [...accountOrder] : [...siblingUids];
    for (const sUid of siblingUids) {
      if (!baseOrder.includes(sUid)) baseOrder.push(sUid);
    }
    if (!baseOrder.includes(draggedUid)) baseOrder.push(draggedUid);
    if (!baseOrder.includes(targetUid)) baseOrder.push(targetUid);
    const fromIdx = baseOrder.indexOf(draggedUid);
    const toIdx = baseOrder.indexOf(targetUid);
    if (fromIdx !== -1 && toIdx !== -1) {
      const [moved] = baseOrder.splice(fromIdx, 1);
      baseOrder.splice(toIdx, 0, moved);
      reorderAccounts(baseOrder);
    }
    setDraggedUid(null);
    setDraggedDeviceSerial(null);
  };

  const moveAccountByStep = (uid: number, delta: -1 | 1, siblingUids: number[]) => {
    const current = accountOrder.length > 0 ? [...accountOrder] : [...siblingUids];
    for (const sUid of siblingUids) {
      if (!current.includes(sUid)) current.push(sUid);
    }
    const idx = current.indexOf(uid);
    const nextIdx = idx + delta;
    if (idx === -1 || nextIdx < 0 || nextIdx >= current.length) return;
    const [moved] = current.splice(idx, 1);
    current.splice(nextIdx, 0, moved);
    reorderAccounts(current);
  };

  return (
    <aside
      className={`w-[276px] xl:w-[348px] shrink-0 bg-[var(--bg-panel)] border-r border-[var(--border-subtle)] ${
        hidden ? 'hidden' : 'flex'
      } flex-col min-h-0`}
    >
      <div
        id="multi-device-toolbar"
        className="px-3.5 py-2.5 border-b border-[var(--border-subtle)] flex flex-col gap-2 shrink-0"
      >
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-1.5 min-w-0">
            <h2 className="text-[14px] font-semibold text-[var(--text-primary)] whitespace-nowrap">
              {t('devices_label', 'Appareils')}
            </h2>
            <span
              id="panel-devices-count"
              className="px-1.5 py-0.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[11px] font-semibold text-[var(--text-primary)] tabular-nums shrink-0"
              title={`${connectedDevicesCount} appareil(s) connecté(s)`}
            >
              {connectedDevicesCount}
            </span>
            {effectiveDevices.length > 0 && (
              <span
                id="panel-detected-count"
                className="px-2 py-0.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[11px] font-semibold text-[var(--accent)] tabular-nums shrink-0 whitespace-nowrap"
                title={t('panel_detected_count', 'Comptes Détectés')}
              >
                {readyCount}/{totalSlotsCount} {t('count_accounts_suffix', 'comptes')}
              </span>
            )}
          </div>

          <button
            type="button"
            onClick={() => openModal('account-guide')}
            className="px-2.5 py-1 rounded text-[11px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center gap-1 cursor-pointer shrink-0 whitespace-nowrap"
          >
            <IconBook size={12} />
            <span>{t('btn_guide_short', 'Guide')}</span>
          </button>
        </div>

        <div className="flex items-center gap-1.5">
          <button
            id="btn-auto-all-toggle"
            type="button"
            onClick={() => toggleAutoConnectAll(!autoAllEnabled)}
            className={`btn-toggle-pill ${
              autoAllEnabled ? 'active' : 'inactive'
            } flex-1 py-1.5 px-2 rounded-md text-[11px] font-medium border flex items-center justify-center gap-1 cursor-pointer transition-colors whitespace-nowrap`}
            title={t(
              'auto_connect_saved_title',
              "Activer l'auto-connexion sur les appareils enregistrés",
            )}
          >
            <IconZap size={12} />
            <span>
              {autoAllEnabled ? t('auto_on_label', 'Auto : ON') : t('auto_off_label', 'Auto : OFF')}
            </span>
          </button>

          <button
            id="btn-refresh-devices"
            type="button"
            onClick={refreshDevicesAndAccounts}
            className="py-1.5 px-2.5 rounded-md text-[11px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center gap-1 cursor-pointer transition-colors whitespace-nowrap"
          >
            <IconRefresh size={12} />
            <span>{t('btn_refresh_devices', 'Actualiser')}</span>
          </button>

          <button
            id="btn-disconnect-all"
            type="button"
            onClick={disconnectAllDevices}
            className="btn-disconnect-all py-1.5 px-2 rounded-md text-[11px] font-medium cursor-pointer transition-colors whitespace-nowrap"
          >
            {t('btn_disconnect_all', 'Déco Tout')}
          </button>
        </div>
      </div>

      <div className="flex-1 min-h-0 overflow-y-auto p-3 flex flex-col gap-3">
        {cloneProgress && (
          <div className="shrink-0 rounded-lg bg-[var(--bg-card)] border border-[var(--accent-border)] p-2.5 flex flex-col gap-1.5">
            <div className="flex items-center justify-between text-[12px]">
              <span className="font-semibold text-[var(--accent)]">{cloneProgress.label}</span>
              <span className="tabular-nums text-[var(--text-secondary)]">
                {cloneProgress.percent}%
              </span>
            </div>
            <div className="h-1.5 w-full rounded-full bg-[var(--bg-inset)] overflow-hidden">
              <div
                className="h-full w-full origin-left bg-[var(--accent)] transition-transform duration-300"
                style={{
                  transform: `scaleX(${Math.max(0, Math.min(100, cloneProgress.percent)) / 100})`,
                }}
              />
            </div>
          </div>
        )}

        {effectiveDevices.length === 0 ? (
          <ZeroDeviceWizard
            deviceInfo={deviceInfo}
            disconnectedSavedDevices={disconnectedSavedDevices}
            onOpenWifiConnectModal={openWifiConnectModal}
            onOpenUsbGuide={() => openModal('usb-guide')}
            onConnectSavedDevice={connectSavedDevice}
            onDeleteSavedDevice={deleteSavedDevice}
          />
        ) : (
          effectiveDevices.map((dev, devIdx) => (
            <DeviceCard
              key={dev.serial}
              dev={dev}
              devIdx={devIdx}
              hasMultiDevices={multiDevices.length > 0}
              isSingleDevice={multiDevices.length <= 1}
              globalReadySlotMap={globalReadySlotMap}
              draggedDeviceSerial={draggedDeviceSerial}
              dragOverKey={dragOverKey}
              onDragStartCard={(uid, serial) => {
                setDraggedUid(uid);
                setDraggedDeviceSerial(serial);
              }}
              onDragEndCard={() => {
                setDraggedUid(null);
                setDraggedDeviceSerial(null);
                setDragOverKey(null);
              }}
              onDragOverCard={(scopedKey) => setDragOverKey(scopedKey)}
              onDragLeaveCard={(scopedKey) => {
                if (dragOverKey === scopedKey) setDragOverKey(null);
              }}
              onDropCard={handleCardDrop}
              onMoveAccountByStep={moveAccountByStep}
            />
          ))
        )}

        {effectiveDevices.length > 0 && disconnectedSavedDevices.length > 0 && (
          <div className="saved-devices-secondary-card shrink-0 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-2.5 flex flex-col gap-1.5">
            <div className="flex items-center justify-between text-[11px] font-semibold text-[var(--text-muted)]">
              <span>{t('saved_wifi_devices', 'Appareils Wi-Fi mémorisés')}</span>
              <span>{disconnectedSavedDevices.length}</span>
            </div>
            {disconnectedSavedDevices.map((sd) => (
              <div
                key={sd.id}
                className="flex items-center justify-between gap-2 rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] px-2 py-1.5 text-[12px]"
              >
                <div className="min-w-0 flex-1">
                  <div className="text-[var(--text-primary)] font-medium truncate">
                    {sd.name || sd.model || sd.ip}
                  </div>
                  <div className="selectable-text text-[11px] text-[var(--text-muted)] tabular-nums truncate">
                    {sd.ip}:{sd.port || 5555}
                  </div>
                </div>
                <div className="flex items-center gap-1 shrink-0">
                  <button
                    type="button"
                    onClick={() => connectSavedDevice(sd)}
                    className="px-2 py-1 rounded bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--accent)] text-[11px] font-medium cursor-pointer"
                  >
                    {t('btn_connect', 'Connecter')}
                  </button>
                  <button
                    type="button"
                    onClick={() => deleteSavedDevice(sd.id)}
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
      </div>

      {/* Clean Window Navigation Strip (without duplicating Launch All CTA) */}
      <div className="px-3 py-2 border-t border-[var(--border-subtle)] bg-[var(--bg-panel)] flex items-center justify-between gap-2 shrink-0">
        <button
          type="button"
          onClick={cyclePrev}
          className="flex-1 py-1.5 px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
          title={t('nav_prev_window', 'Fenêtre précédente')}
        >
          {t('nav_prev_window', 'Précédente')}
        </button>
        <button
          type="button"
          onClick={cycleNext}
          className="flex-1 py-1.5 px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
          title={t('nav_next_window', 'Fenêtre suivante')}
        >
          {t('nav_next_window', 'Suivante')}
        </button>
      </div>
    </aside>
  );
};
