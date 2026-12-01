import React, { useEffect, useMemo, useState } from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync, useDtsyncTelemetry } from '../hooks/useDtsyncIpc';
import {
  IconActivity,
  IconBook,
  IconCamera,
  IconChevronDown,
  IconChevronUp,
  IconGrid,
  IconMonitor,
  IconPencil,
  IconPlay,
  IconRefresh,
  IconSmartphone,
  IconStop,
  IconTrash,
  IconWifi,
  IconZap,
} from './Icons';
import {
  DOFUS_CLASSES,
  resolveAccountAlias,
  resolveAccountClass,
  type DetectedAccountStatus,
  type MultiDeviceItem,
} from '../types/dtsync';

function getProfileClass(slot: number, kindDesc: string): string {
  const lower = kindDesc.toLowerCase();
  if (slot === 1 || lower.includes('principal') || lower.includes('main')) return 'tile-principal';
  if (
    lower.includes('island') ||
    lower.includes('pro') ||
    lower.includes('work') ||
    lower.includes('secondaire')
  ) {
    return 'tile-island';
  }
  return 'tile-clone';
}

export const DevicesSidebar: React.FC = () => {
  const { t } = useI18n();
  const { vitals } = useDtsyncTelemetry();
  const {
    deviceInfo,
    multiDevices,
    accountsDetected,
    runningAccounts,
    accountAliases,
    accountOrder,
    savedDevices,
    collapsedDevices,
    toggleDeviceCollapse,
    deviceMirrorStates,
    slotHotkeys,
    cloneProgress,
    openModal,
    openDeleteCloneModal,
    openRemoveDeviceModal,
    openWifiConnectModal,
    deleteSavedDevice,
    launchAccount,
    restartAccount,
    stopAccount,
    focusAccount,
    saveAccountAlias,
    reorderAccounts,
    accountClasses,
    setAccountClass,
    toggleDeviceMirror,
    disconnectDevice,
    resumeDevice,
    disconnectAllDevices,
    refreshDevicesAndAccounts,
    launchQuickSession,
    launchDeviceAll,
    renameDevice,
    createClone,
    installDofus,
    openPlayStore,
    connectSavedDevice,
    toggleDeviceAutoConnect,
    toggleAutoConnectAll,
    cycleNext,
    cyclePrev,
    takeScreenshot,
  } = useDtsync();

  const autoAllEnabled = useMemo(
    () => savedDevices.length > 0 && savedDevices.every((d) => d.auto_connect),
    [savedDevices],
  );
  const [busyAccountKeys, setBusyAccountKeys] = useState<Record<string, boolean>>({});
  const busyTimersRef = React.useRef<Record<string, number>>({});
  const [editingDeviceSerial, setEditingDeviceSerial] = useState<string | null>(null);
  const [editingDeviceText, setEditingDeviceText] = useState<string>('');
  React.useEffect(() => {
    const timers = busyTimersRef.current;
    return () => {
      Object.values(timers).forEach((tid) => window.clearTimeout(tid));
    };
  }, []);
  React.useEffect(() => {
    const stillBusyAccount = new Set<string>();
    const devs = multiDevices.length > 0 ? multiDevices : deviceInfo.is_connected ? [{ serial: deviceInfo.serial || 'primary', accounts: accountsDetected }] : [];
    for (const d of devs) {
      for (const acc of d.accounts || []) {
        const uid = acc.user_id ?? (acc.slot - 1) * 10;
        if (acc.state === 'MissingClone' || acc.action_type === 'clone' || acc.state === 'NeedInstall' || acc.action_type === 'install') {
          stillBusyAccount.add(`${d.serial}:${uid}`);
        }
      }
    }
    const keysToClear = Object.keys(busyTimersRef.current).filter((k) => !stillBusyAccount.has(k));
    if (keysToClear.length === 0) return;
    keysToClear.forEach((k) => {
      window.clearTimeout(busyTimersRef.current[k]);
      delete busyTimersRef.current[k];
    });
    setBusyAccountKeys((prev) => {
      let changed = false;
      const copy = { ...prev };
      keysToClear.forEach((k) => {
        if (copy[k]) {
          delete copy[k];
          changed = true;
        }
      });
      return changed ? copy : prev;
    });
  }, [multiDevices, deviceInfo.is_connected, deviceInfo.serial, accountsDetected]);

  // Ensure an unplugged device never leaves window._isEditingDeviceName stuck at true
  React.useEffect(() => {
    if (!editingDeviceSerial) return;
    const stillPresent =
      multiDevices.some((d) => d.serial === editingDeviceSerial) ||
      (deviceInfo.is_connected && (deviceInfo.serial || 'primary') === editingDeviceSerial);
    if (!stillPresent) {
      const win = window as unknown as Record<string, unknown>;
      win._isEditingDeviceName = false;
      setEditingDeviceSerial(null);
      if (typeof win.flushPendingMultiDevices === 'function') {
        (win.flushPendingMultiDevices as () => void)();
      }
    }
  }, [editingDeviceSerial, multiDevices, deviceInfo.is_connected, deviceInfo.serial]);
  const markAccountBusy = (key: string) => {
    if (busyTimersRef.current[key]) {
      window.clearTimeout(busyTimersRef.current[key]);
    }
    setBusyAccountKeys((prev) => ({ ...prev, [key]: true }));
    busyTimersRef.current[key] = window.setTimeout(() => {
      delete busyTimersRef.current[key];
      setBusyAccountKeys((prev) => {
        if (!prev[key]) return prev;
        const copy = { ...prev };
        delete copy[key];
        return copy;
      });
    }, 1800);
  };
  const [editingAccountKey, setEditingAccountKey] = useState<string | null>(null);
  const [editingAccountText, setEditingAccountText] = useState<string>('');
  const [draggedUid, setDraggedUid] = useState<number | null>(null);
  const [draggedDeviceSerial, setDraggedDeviceSerial] = useState<string | null>(null);
  const [openClassPickerKey, setOpenClassPickerKey] = useState<string | null>(null);

  useEffect(() => {
    if (!openClassPickerKey) return;
    const onDocClick = (e: MouseEvent) => {
      const target = e.target as HTMLElement | null;
      if (target?.closest('[data-class-picker]')) return;
      setOpenClassPickerKey(null);
    };
    const onDocKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setOpenClassPickerKey(null);
      }
    };
    document.addEventListener('mousedown', onDocClick);
    window.addEventListener('keydown', onDocKey);
    return () => {
      document.removeEventListener('mousedown', onDocClick);
      window.removeEventListener('keydown', onDocKey);
    };
  }, [openClassPickerKey]);

  const effectiveDevices = useMemo<MultiDeviceItem[]>(() => {
    if (multiDevices.length > 0) return multiDevices;
    if (deviceInfo.is_connected) {
      return [
        {
          serial: deviceInfo.serial || 'primary',
          model: deviceInfo.model || 'Android Device',
          custom_name: '',
          manufacturer: deviceInfo.manufacturer || '',
          form_factor: deviceInfo.form_factor || 'tablet',
          connection_type: deviceInfo.connection_type || 'USB',
          is_connected: true,
          is_mirror_active: false,
          is_paused: false,
          battery_percent: vitals.battery_percent,
          temperature_c: vitals.temperature_c,
          latency_ms: vitals.latency_ms,
          usb_speed: vitals.usb_speed ?? null,
          accounts: accountsDetected,
        },
      ];
    }
    return [];
  }, [multiDevices, deviceInfo, vitals, accountsDetected]);

  const connectedDevicesCount = useMemo(() => {
    return effectiveDevices.filter((d) => d.is_connected && !d.is_paused).length;
  }, [effectiveDevices]);

  const disconnectedSavedDevices = useMemo(() => {
    return savedDevices.filter((sd) => {
      const sdIp = (sd.ip || '').trim();
      const sdModel = (sd.model || '').trim().toLowerCase();
      const sdName = (sd.name || '').trim().toLowerCase();
      return !effectiveDevices.some((dev) => {
        if (!dev.is_connected || dev.is_paused) return false;
        if (dev.serial === sd.id) return true;
        if (sdIp && (dev.serial === sdIp || dev.serial.startsWith(`${sdIp}:`))) return true;
        const isDevWifi =
          dev.serial.includes(':') ||
          (dev.connection_type || '').toLowerCase().includes('wi-fi');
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

  const sortAccountsByOrder = (accs: DetectedAccountStatus[]): DetectedAccountStatus[] => {
    if (!accountOrder || accountOrder.length === 0) return accs;
    return [...accs].sort((a, b) => {
      const uidA = a.user_id ?? (a.slot - 1) * 10;
      const uidB = b.user_id ?? (b.slot - 1) * 10;
      const idxA = accountOrder.indexOf(uidA);
      const idxB = accountOrder.indexOf(uidB);
      if (idxA === -1 && idxB === -1) return a.slot - b.slot;
      if (idxA === -1) return 1;
      if (idxB === -1) return -1;
      return idxA - idxB;
    });
  };

  const globalReadySlotMap = useMemo(() => {
    const map = new Map<string, number>();
    let globalIdx = 1;
    for (const dev of effectiveDevices) {
      const ready = sortAccountsByOrder((dev.accounts || []).filter((a) => a.state === 'Ready' || a.action_type === 'launch'));
      for (const acc of ready) {
        const uid = acc.user_id ?? (acc.slot - 1) * 10;
        map.set(`${dev.serial}:${uid}`, globalIdx);
        globalIdx += 1;
      }
    }
    return map;
  }, [effectiveDevices, accountOrder]);

  const handleToggleAutoAll = () => {
    toggleAutoConnectAll(!autoAllEnabled);
  };

  const beginDeviceEdit = (dev: MultiDeviceItem) => {
    const win = window as unknown as Record<string, unknown>;
    win._isEditingDeviceName = true;
    win._editingDeviceSerial = dev.serial;
    setEditingDeviceSerial(dev.serial);
    setEditingDeviceText(dev.custom_name || dev.model || dev.serial);
  };

  const commitDeviceEdit = (dev: MultiDeviceItem) => {
    const win = window as unknown as Record<string, unknown>;
    win._isEditingDeviceName = false;
    win._editingDeviceSerial = null;
    const original = dev.custom_name || dev.model || dev.serial;
    const next = editingDeviceText.trim();
    setEditingDeviceSerial(null);
    if (next && next !== original) {
      renameDevice(dev.serial, next);
    }
    if (typeof win.flushPendingMultiDevices === 'function') {
      (win.flushPendingMultiDevices as () => void)();
    }
  };

  const cancelDeviceEdit = () => {
    const win = window as unknown as Record<string, unknown>;
    win._isEditingDeviceName = false;
    win._editingDeviceSerial = null;
    setEditingDeviceSerial(null);
    if (typeof win.flushPendingMultiDevices === 'function') {
      (win.flushPendingMultiDevices as () => void)();
    }
  };

  const beginAccountEdit = (scopedKey: string, currentTitle: string) => {
    setEditingAccountKey(scopedKey);
    setEditingAccountText(currentTitle);
  };

  const commitAccountEdit = (uid: number, serial: string) => {
    const next = editingAccountText.trim();
    setEditingAccountKey(null);
    if (next) {
      saveAccountAlias(uid, next, serial);
    }
  };

  const handleCardDrop = (targetUid: number, targetSerial: string, siblingUids: number[]) => {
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
    <aside className="w-[276px] xl:w-[348px] shrink-0 bg-[var(--bg-panel)] border-r border-[var(--border-subtle)] flex flex-col min-h-0">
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
            onClick={handleToggleAutoAll}
            className={`btn-toggle-pill ${
              autoAllEnabled ? 'active' : 'inactive'
            } flex-1 py-1.5 px-2 rounded-md text-[11px] font-medium border flex items-center justify-center gap-1 cursor-pointer transition-colors whitespace-nowrap`}
            title="Activer l'auto-connexion sur les appareils enregistrés"
          >
            <IconZap size={12} />
            <span>{autoAllEnabled ? t('auto_on_label', 'Auto : ON') : t('auto_off_label', 'Auto : OFF')}</span>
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
                className="h-full bg-[var(--accent)] transition-[width] duration-300"
                style={{ width: `${cloneProgress.percent}%` }}
              />
            </div>
          </div>
        )}

        {effectiveDevices.length === 0 ? (
          <>
            {deviceInfo.connection_type?.includes('Autorisation') && (
              <div className="rounded-xl bg-amber-500/12 border border-amber-500/45 p-3.5 flex flex-col gap-1.5 text-[12px]">
                <div className="font-semibold text-amber-300">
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
                <li dangerouslySetInnerHTML={{ __html: t('zero_step1') }} />
                <li dangerouslySetInnerHTML={{ __html: t('zero_step2') }} />
                <li dangerouslySetInnerHTML={{ __html: t('zero_step3') }} />
              </ol>

              <div className="flex items-center gap-2 pt-1">
                <button
                  type="button"
                  onClick={openWifiConnectModal}
                  className="flex-1 py-2 px-2.5 rounded-md text-[12px] font-semibold bg-[var(--cta-bg)] text-[var(--cta-text)] hover:bg-[var(--cta-bg-hover)] flex items-center justify-center gap-1.5 cursor-pointer transition-colors"
                >
                  <IconWifi size={13} />
                  <span>{t('wifi_connect_btn', 'Connecter via Wi-Fi')}</span>
                </button>
                <button
                  type="button"
                  onClick={() => openModal('usb-guide')}
                  className="py-2 px-3 rounded-md text-[12px] font-medium bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-strong)] text-[var(--text-primary)] flex items-center gap-1.5 cursor-pointer"
                >
                  <IconBook size={13} />
                  <span>{t('usb_guide', 'Guide USB')}</span>
                </button>
              </div>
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
                        onClick={() => connectSavedDevice(sd)}
                        className="px-2.5 py-1 rounded text-[11px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--accent)] cursor-pointer"
                      >
                        {t('btn_connect', 'Connecter')}
                      </button>
                      <button
                        type="button"
                        onClick={() => deleteSavedDevice(sd.id)}
                        className="p-1.5 rounded bg-[var(--bg-card)] hover:border-red-500/40 border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-red-400 cursor-pointer"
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
        ) : (
          effectiveDevices.map((dev, devIdx) => {
            const displayName = dev.custom_name || dev.model || dev.serial;
            const isWifi =
              (dev.connection_type || '').toLowerCase().includes('wi-fi') ||
              dev.serial.includes(':');
            const isUsb3 =
              !isWifi &&
              ((dev.connection_type || '').includes('3.0') ||
                (dev.usb_speed || '').includes('3.0'));
            const isCollapsed = Boolean(collapsedDevices[dev.serial]);
            const isMirroring = deviceMirrorStates[dev.serial] ?? dev.is_mirror_active;
            const savedMatch = savedDevices.find(
              (sd) => sd.id === dev.serial || sd.ip === dev.serial.split(':')[0],
            );
            const sortedAccounts = sortAccountsByOrder(dev.accounts || []);

            return (
              <section
                key={dev.serial}
                data-original-name={dev.model || dev.serial}
                className="device-group-bento shrink-0 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] overflow-hidden"
              >
                <div className="device-group-top-row px-3 py-2 bg-[var(--bg-inset)] border-b border-[var(--border-subtle)] flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2 min-w-0 flex-1">
                    <span
                      className={`w-2 h-2 rounded-full shrink-0 ${
                        dev.is_paused ? 'bg-amber-400' : 'bg-[var(--status-ok)]'
                      }`}
                    />
                    {editingDeviceSerial === dev.serial ? (
                      <input
                        type="text"
                        value={editingDeviceText}
                        autoFocus
                        onChange={(e) => setEditingDeviceText(e.target.value)}
                        onBlur={() => commitDeviceEdit(dev)}
                        onKeyDown={(e) => {
                          if (e.key === 'Enter') commitDeviceEdit(dev);
                          if (e.key === 'Escape') cancelDeviceEdit();
                        }}
                        className="device-name-title w-full bg-[var(--bg-panel)] border border-[var(--accent-border)] rounded px-1.5 py-0.5 text-[12px] font-semibold text-[var(--text-primary)]"
                      />
                    ) : (
                      <button
                        type="button"
                        onClick={() => beginDeviceEdit(dev)}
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
                      className="btn-remove-device w-6 h-6 rounded text-[11px] bg-[var(--bg-card)] hover:border-red-500/40 border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-red-400 cursor-pointer shrink-0 flex items-center justify-center"
                      title="Supprimer entièrement cet appareil de DTSync"
                      aria-label={`Supprimer ${displayName}`}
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
                        dev.is_paused ? 'text-amber-300' : 'text-[var(--accent)]'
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
                    {dev.oauth_active !== false && !dev.is_paused && (
                      <span
                        className="device-oauth-badge px-1.5 py-0.5 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[10px] font-medium text-[var(--text-muted)] shrink-0"
                        title="Isolation Google/Ankama OAuth active pour les clones"
                      >
                        {t('oauth_auto_badge', 'OAuth Auto')}
                      </span>
                    )}
                  </div>

                  <div className="flex items-center gap-2 text-[var(--text-secondary)] tabular-nums">
                    <span className="device-vital-badge">
                      {typeof dev.battery_percent === 'number' ? `${dev.battery_percent}%` : '--%'}
                    </span>
                    <span className="text-[var(--border-strong)]">·</span>
                    <span
                      className="device-vital-badge font-medium"
                      style={{
                        color:
                          typeof dev.temperature_c === 'number'
                            ? dev.temperature_c >= 40.5
                              ? '#F59E0B'
                              : dev.temperature_c <= 34.0
                                ? '#00F5D4'
                                : '#10B981'
                            : undefined,
                      }}
                    >
                      {typeof dev.temperature_c === 'number'
                        ? `${dev.temperature_c.toFixed(1)}°C`
                        : '--°C'}
                    </span>
                    <span className="text-[var(--border-strong)]">·</span>
                    <span className="device-vital-badge">
                      {typeof dev.latency_ms === 'number' ? `${dev.latency_ms}ms` : '--ms'}
                    </span>
                  </div>
                </div>

                {/* Device Actions */}
                <div className="device-group-actions-row px-3 py-2 border-b border-[var(--border-subtle)] flex flex-col gap-1.5">
                  <div className="grid grid-cols-2 gap-1.5">
                    <button
                      type="button"
                      onClick={() => launchDeviceAll(dev.serial)}
                      className="py-1.5 px-2.5 rounded-md text-[12px] font-semibold bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] flex items-center justify-center gap-1.5 cursor-pointer transition-colors whitespace-nowrap truncate"
                      title="Lancer tous les comptes de cet appareil"
                    >
                      <IconPlay size={12} />
                      <span>{t('btn_launch_all_short', 'Lancer tous')}</span>
                    </button>

                    <button
                      type="button"
                      onClick={() => launchQuickSession(dev.serial)}
                      className="py-1.5 px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center justify-center gap-1.5 cursor-pointer transition-colors whitespace-nowrap truncate"
                    >
                      <IconGrid size={12} />
                      <span>{t('btn_quick_tile', 'Grille')}</span>
                    </button>
                  </div>

                  <div className="grid grid-cols-3 gap-1.5">
                    <button
                      type="button"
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
                        className="btn-device-disconnect py-1 px-2 rounded-md text-[11px] font-medium bg-[var(--bg-inset)] hover:border-red-500/40 border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-red-400 cursor-pointer whitespace-nowrap truncate"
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
                      const isRunning = Boolean(
                        acc.is_running ||
                          runningAccounts[scopedKey] ||
                          (multiDevices.length <= 1 &&
                            runningAccounts[scopedKey] === undefined &&
                            runningAccounts[String(uid)]),
                      );
                      const cleanDefault = `${t('account_prefix', 'Compte')} ${acc.slot}`;
                      const aliasName = resolveAccountAlias(accountAliases, dev.serial, uid, cleanDefault);
                      const classMeta = resolveAccountClass(accountClasses, dev.serial, uid);
                      const siblingReadyUids = sortedAccounts
                        .filter((a) => a.state === 'Ready' || a.action_type === 'launch')
                        .map((a) => a.user_id ?? (a.slot - 1) * 10);
                      const readyPos = siblingReadyUids.indexOf(uid);
                      const globalSlotNum = globalReadySlotMap.get(scopedKey) ?? (idx + 1);
                      const hotkey = slotHotkeys[globalSlotNum] || `F${globalSlotNum}`;
                      const isAccountBusy = Boolean(
                        busyAccountKeys[scopedKey] ||
                          (cloneProgress &&
                            cloneProgress.serial === dev.serial &&
                            cloneProgress.slot === acc.slot &&
                            cloneProgress.percent < 100),
                      );
                      const profileClass = getProfileClass(acc.slot, acc.kind_desc || '');
                      const shortStatus =
                        acc.status_badge ||
                        (acc.state === 'Ready' || acc.action_type === 'launch'
                          ? t('acc_ready', 'Prêt')
                          : acc.state === 'NeedInstall'
                            ? t('acc_need_activate', 'À configurer')
                            : t('acc_uninstalled', 'Non installé'));
                      const isReady = acc.state === 'Ready' || acc.action_type === 'launch';
                      const isCloneMissing =
                        acc.state === 'MissingClone' || acc.action_type === 'clone';
                      const isNeedInstall =
                        acc.state === 'NeedInstall' || acc.action_type === 'install';
                      const isClonedProfile = acc.slot >= 2 && uid !== 0;

                      const idSuffix = devIdx === 0 ? `${uid}` : `${uid}-${devIdx}`;

                      return (
                        <div
                          key={`${dev.serial}-${acc.slot}-${uid}`}
                          draggable={isReady}
                          onDragStart={() => {
                            setDraggedUid(uid);
                            setDraggedDeviceSerial(dev.serial);
                          }}
                          onDragEnd={() => {
                            setDraggedUid(null);
                            setDraggedDeviceSerial(null);
                          }}
                          onDragOver={(e) => {
                            if (draggedDeviceSerial === dev.serial) e.preventDefault();
                          }}
                          onDrop={() => handleCardDrop(uid, dev.serial, siblingReadyUids)}
                          className={`account-card ${profileClass} ${
                            isRunning ? 'running' : ''
                          } rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] p-2 flex flex-col gap-1.5 transition-colors`}
                        >
                          <div className="flex items-center justify-between gap-2">
                            <div className="flex items-center gap-1.5 min-w-0 flex-1">
                              <span
                                className="px-1.5 py-0.5 rounded text-[11px] font-mono font-semibold bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] shrink-0"
                                title={`Raccourci ${hotkey}`}
                              >
                                {hotkey}
                              </span>

                              {isReady && (
                                <div className="relative shrink-0" data-class-picker>
                                  <button
                                    type="button"
                                    onClick={() =>
                                      setOpenClassPickerKey((prev) =>
                                        prev === scopedKey ? null : scopedKey,
                                      )
                                    }
                                    className="px-1.5 h-5 rounded border border-white/15 bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] flex items-center gap-1 cursor-pointer transition-colors"
                                    title={
                                      classMeta
                                        ? `Classe : ${classMeta.name} (cliquer pour choisir)`
                                        : 'Choisir la classe DOFUS Touch'
                                    }
                                    aria-label={
                                      classMeta
                                        ? `Classe ${classMeta.name}, ouvrir le sélecteur`
                                        : 'Choisir une classe'
                                    }
                                    aria-expanded={openClassPickerKey === scopedKey}
                                  >
                                    <span
                                      className="w-2.5 h-2.5 rounded-full shrink-0"
                                      style={{
                                        backgroundColor: classMeta
                                          ? classMeta.color
                                          : 'var(--border-strong)',
                                      }}
                                    />
                                    {classMeta && (
                                      <span className="text-[10px] font-semibold text-[var(--text-secondary)]">
                                        {classMeta.name}
                                      </span>
                                    )}
                                  </button>

                                  {openClassPickerKey === scopedKey && (
                                    <div
                                      role="listbox"
                                      aria-label="Sélectionner une classe"
                                      className="absolute left-0 top-6 z-[200] w-[224px] rounded-lg bg-[var(--bg-panel)] border border-[var(--border-strong)] shadow-xl p-1.5 grid grid-cols-3 gap-1"
                                    >
                                      {DOFUS_CLASSES.map((cls) => {
                                        const selected = classMeta?.id === cls.id;
                                        return (
                                          <button
                                            key={cls.id}
                                            type="button"
                                            role="option"
                                            aria-selected={selected}
                                            onClick={() => {
                                              setAccountClass(uid, cls.id, dev.serial);
                                              setOpenClassPickerKey(null);
                                            }}
                                            className={`px-1.5 py-1 rounded text-[11px] font-medium flex items-center gap-1 truncate cursor-pointer border ${
                                              selected
                                                ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                                                : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-primary)]'
                                            }`}
                                          >
                                            <span
                                              className="w-2 h-2 rounded-full shrink-0"
                                              style={{ backgroundColor: cls.color }}
                                            />
                                            <span className="truncate">{cls.name}</span>
                                          </button>
                                        );
                                      })}
                                      {classMeta && (
                                        <button
                                          type="button"
                                          onClick={() => {
                                            setAccountClass(uid, '', dev.serial);
                                            setOpenClassPickerKey(null);
                                          }}
                                          className="col-span-3 mt-0.5 py-1 rounded text-[11px] font-medium bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-red-300 cursor-pointer"
                                        >
                                          {t('clear_class_btn', 'Effacer la classe')}
                                        </button>
                                      )}
                                    </div>
                                  )}
                                </div>
                              )}

                              <div className="acc-title-wrapper min-w-0 flex items-center gap-1 flex-1">
                                {editingAccountKey === scopedKey ? (
                                  <input
                                    id={`acc-title-${idSuffix}`}
                                    type="text"
                                    value={editingAccountText}
                                    autoFocus
                                    onChange={(e) => setEditingAccountText(e.target.value)}
                                    onBlur={() => commitAccountEdit(uid, dev.serial)}
                                    onKeyDown={(e) => {
                                      if (e.key === 'Enter') commitAccountEdit(uid, dev.serial);
                                      if (e.key === 'Escape') setEditingAccountKey(null);
                                    }}
                                    className="acc-title w-full bg-[var(--bg-panel)] border border-[var(--accent-border)] rounded px-1.5 py-0.5 text-[12px] font-semibold text-[var(--text-primary)]"
                                  />
                                ) : (
                                  <button
                                    id={`acc-title-${idSuffix}`}
                                    type="button"
                                    onClick={() => beginAccountEdit(scopedKey, aliasName)}
                                    aria-label={`${t('btn_edit_team', 'Modifier')} ${aliasName}`}
                                    className="acc-title flex items-center gap-1 min-w-0 text-left bg-transparent border-0 p-0 cursor-pointer group"
                                  >
                                    <span className="text-[13px] font-semibold text-[var(--text-primary)] truncate">
                                      {aliasName}
                                    </span>
                                    <span className="acc-edit-icon text-[var(--text-muted)] opacity-50 group-hover:opacity-100">
                                      <IconPencil size={11} />
                                    </span>
                                  </button>
                                )}
                              </div>
                            </div>

                            <div className="flex items-center gap-1 shrink-0">
                              {isReady && siblingReadyUids.length > 1 && (
                                <div className="flex items-center gap-0.5">
                                  <button
                                    type="button"
                                    disabled={readyPos <= 0}
                                    onClick={() => moveAccountByStep(uid, -1, siblingReadyUids)}
                                    className="w-6 h-6 rounded bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] disabled:opacity-35 cursor-pointer flex items-center justify-center"
                                    title="Monter dans l'initiative"
                                    aria-label={`Monter ${aliasName} dans l'ordre`}
                                  >
                                    <IconChevronUp size={12} />
                                  </button>
                                  <button
                                    type="button"
                                    disabled={readyPos === -1 || readyPos >= siblingReadyUids.length - 1}
                                    onClick={() => moveAccountByStep(uid, 1, siblingReadyUids)}
                                    className="w-6 h-6 rounded bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] disabled:opacity-35 cursor-pointer flex items-center justify-center"
                                    title="Descendre dans l'initiative"
                                    aria-label={`Descendre ${aliasName} dans l'ordre`}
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
                                      ? focusAccount(uid, globalSlotNum, dev.serial)
                                      : launchAccount(uid, aliasName, globalSlotNum, dev.serial)
                                  }
                                  className={`btn-card-launch launch-account flex-1 py-1.5 px-2.5 rounded text-[12px] font-medium border flex items-center justify-center gap-1.5 cursor-pointer transition-colors ${
                                    isRunning
                                      ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                                      : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-primary)]'
                                  }`}
                                >
                                  {!isRunning && <IconPlay size={11} />}
                                  <span>
                                    {isRunning
                                      ? t('acc_show', 'Afficher')
                                      : t('acc_launch', 'Lancer')}
                                  </span>
                                </button>

                                {isRunning && (
                                  <>
                                    <button
                                      type="button"
                                      onClick={() => takeScreenshot(globalSlotNum, false, dev.serial)}
                                      className="px-2 py-1.5 rounded text-[11px] bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--accent)] cursor-pointer"
                                      title={`Capture d'écran de ${aliasName}`}
                                    >
                                      <IconCamera size={12} />
                                    </button>
                                    <button
                                      type="button"
                                      onClick={() =>
                                        restartAccount(uid, aliasName, globalSlotNum, dev.serial)
                                      }
                                      className="btn-restart px-2 py-1.5 text-[11px] font-medium flex items-center gap-1 cursor-pointer"
                                      title="Relancer cette session"
                                    >
                                      <IconRefresh size={12} />
                                    </button>
                                    <button
                                      type="button"
                                      onClick={() => stopAccount(uid, dev.serial)}
                                      className="px-2 py-1.5 rounded text-[11px] font-medium bg-[var(--bg-card)] hover:border-red-500/40 border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-red-400 cursor-pointer"
                                      title="Fermer ce compte"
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
                                      markAccountBusy(scopedKey);
                                      installDofus(uid, acc.slot, dev.serial);
                                    }}
                                    className={`px-2 py-1.5 rounded text-[11px] font-semibold bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-amber-500/45 text-amber-300 flex items-center gap-1 transition-opacity ${
                                      isAccountBusy ? 'opacity-65 cursor-wait' : 'cursor-pointer'
                                    }`}
                                    title="Version plus ancienne que le jeu officiel : mettre à jour ce clone"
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
                                        serial: dev.serial,
                                      })
                                    }
                                    className="px-2 py-1.5 rounded text-[11px] bg-[var(--bg-card)] hover:border-red-500/40 border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-red-400 cursor-pointer"
                                    title="Supprimer cet emplacement"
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
                                    markAccountBusy(scopedKey);
                                    createClone(dev.serial, acc.slot);
                                  }}
                                  className={`flex-1 py-1.5 px-2.5 rounded text-[12px] font-semibold bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] flex items-center justify-center gap-1 transition-opacity ${
                                    isAccountBusy ? 'opacity-65 cursor-wait' : 'cursor-pointer'
                                  }`}
                                >
                                  <IconZap size={12} className={isAccountBusy ? 'animate-spin' : ''} />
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
                                  markAccountBusy(scopedKey);
                                  installDofus(uid, acc.slot, dev.serial);
                                }}
                                className={`auto-install-gold flex-1 py-1.5 px-2 rounded text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-amber-500/40 text-amber-300 transition-opacity ${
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
                                  Guide
                                </button>
                              </>
                            )}
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </section>
            );
          })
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
                    className="p-1 rounded bg-[var(--bg-card)] hover:border-red-500/40 border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-red-400 cursor-pointer"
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
          {t('nav_prev_window', '← Précédente')}
        </button>
        <button
          type="button"
          onClick={cycleNext}
          className="flex-1 py-1.5 px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
          title={t('nav_next_window', 'Fenêtre suivante')}
        >
          {t('nav_next_window', 'Suivante →')}
        </button>
      </div>
    </aside>
  );
};
