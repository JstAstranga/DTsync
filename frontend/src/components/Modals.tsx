import React, { useEffect, useRef, useState } from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync, useDtsyncLogs, useDtsyncToasts, useDtsyncWifiDraft } from '../hooks/useDtsyncIpc';
import { IconX } from './Icons';
import { UsbAndAccountModals } from './modals/UsbAndAccountModals';
import { WifiConnectModal } from './modals/WifiConnectModal';
import { TeamAndDeviceModals } from './modals/TeamAndDeviceModals';
import { InfoModals } from './modals/InfoModals';
import type { UsbDebugStatus } from '../types/dtsync';
import { buildEffectiveDevices } from '../utils/devices';

export const Modals: React.FC = () => {
  const { t } = useI18n();
  const {
    activeModal,
    closeModal,
    wifiTabMode,
    wifiDetectedIp,
    usbDebugStatus,
    multiDevices,
    deviceInfo,
    accountsDetected,
    accountAliases,
    accountClasses,
    accountOrder,
    setActiveRightTab,
    setAlmanaxDrawerOpen,
  } = useDtsync();
  const { wifiPairIp, setWifiPairIp } = useDtsyncWifiDraft();

  const [showUsbTutoInModal, setShowUsbTutoInModal] = useState(false);
  const usbTutoInitKeyRef = useRef<string>('');
  const prevFocusedRef = useRef<HTMLElement | null>(null);
  const skipNextFocusRestoreRef = useRef(false);

  const effectiveDevices = buildEffectiveDevices(multiDevices, deviceInfo, accountsDetected);

  const effectiveUsbStatus: UsbDebugStatus = usbDebugStatus || {
    state: 'not_detected',
    model: '',
    usb_serial: '',
    wifi_serial: '',
    detail: t('usb_not_detected_detail', 'Débogage USB non activé ou aucun câble data détecté.'),
  };

  const isAnyDialogOpen = Boolean(activeModal);

  useEffect(() => {
    if (!isAnyDialogOpen) return;
    const active = document.activeElement;
    if (active instanceof HTMLElement && !active.closest('.modal-backdrop')) {
      prevFocusedRef.current = active;
    }
    return () => {
      const prev = prevFocusedRef.current;
      prevFocusedRef.current = null;
      if (skipNextFocusRestoreRef.current) {
        skipNextFocusRestoreRef.current = false;
        return;
      }
      if (prev && prev.isConnected && typeof prev.focus === 'function') {
        prev.focus();
      }
    };
  }, [isAnyDialogOpen]);

  useEffect(() => {
    if (!isAnyDialogOpen) return;
    const getTopDialog = () => {
      const all = document.querySelectorAll<HTMLElement>('.modal-backdrop [role="dialog"]');
      return all.length > 0 ? all[all.length - 1] : null;
    };
    const getFocusable = (dialog: HTMLElement) =>
      Array.from(
        dialog.querySelectorAll<HTMLElement>(
          'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
        ),
      ).filter((el) => {
        if (el.hasAttribute('hidden') || el.closest('[hidden]')) return false;
        const style = window.getComputedStyle(el);
        return style.display !== 'none' && style.visibility !== 'hidden';
      });

    const rafId = window.requestAnimationFrame(() => {
      const dialog = getTopDialog();
      if (!dialog) return;
      const list = getFocusable(dialog);
      if (list.length > 0 && !dialog.contains(document.activeElement)) {
        list[0].focus();
      }
    });

    const onKeyTrap = (e: KeyboardEvent) => {
      const dialog = getTopDialog();
      if (!dialog) return;
      if (e.key === 'Tab') {
        const list = getFocusable(dialog);
        if (list.length === 0) return;
        const first = list[0];
        const last = list[list.length - 1];
        const active = document.activeElement as HTMLElement | null;
        if (e.shiftKey) {
          if (!active || active === first || !dialog.contains(active)) {
            e.preventDefault();
            last.focus();
          }
        } else if (!active || active === last || !dialog.contains(active)) {
          e.preventDefault();
          first.focus();
        }
      }
    };

    window.addEventListener('keydown', onKeyTrap, true);
    return () => {
      window.cancelAnimationFrame(rafId);
      window.removeEventListener('keydown', onKeyTrap, true);
    };
  }, [isAnyDialogOpen, activeModal]);

  const handleCustomizeHotkeys = () => {
    skipNextFocusRestoreRef.current = true;
    closeModal();
    setAlmanaxDrawerOpen(false);
    setActiveRightTab('maintenance');
    window.requestAnimationFrame(() => {
      const section = document.getElementById('slots-direct-section');
      if (section && typeof section.scrollIntoView === 'function') {
        section.scrollIntoView({ behavior: 'smooth', block: 'center' });
      }
      const focusTarget =
        document.getElementById('btn-rebind-cycle') ||
        document.getElementById('slot-card-1');
      focusTarget?.focus();
    });
  };

  useEffect(() => {
    const contextKey =
      activeModal === 'usb-guide'
        ? 'usb-guide'
        : activeModal === 'wifi'
          ? `wifi:${wifiTabMode}`
          : '';
    if (!contextKey) {
      usbTutoInitKeyRef.current = '';
      return;
    }
    if (usbTutoInitKeyRef.current === contextKey) {
      return;
    }
    usbTutoInitKeyRef.current = contextKey;
    if (activeModal === 'usb-guide') {
      const shouldExpand =
        effectiveUsbStatus.state !== 'usb_ready' && effectiveUsbStatus.state !== 'wifi_only';
      setShowUsbTutoInModal(shouldExpand);
    } else if (activeModal === 'wifi') {
      setShowUsbTutoInModal(
        wifiTabMode === 'auto' &&
          (effectiveUsbStatus.state === 'not_detected' ||
            effectiveUsbStatus.state === 'unauthorized'),
      );
    }
  }, [activeModal, wifiTabMode, effectiveUsbStatus.state]);

  const wifiPairIpRef = useRef(wifiPairIp);
  wifiPairIpRef.current = wifiPairIp;
  const lastPrefilledWifiIpRef = useRef<string>('');
  useEffect(() => {
    if (wifiDetectedIp && wifiDetectedIp !== lastPrefilledWifiIpRef.current) {
      lastPrefilledWifiIpRef.current = wifiDetectedIp;
      if (!wifiPairIpRef.current) {
        setWifiPairIp(wifiDetectedIp);
      }
    }
  }, [wifiDetectedIp, setWifiPairIp]);

  return (
    <>
      <UsbAndAccountModals
        effectiveUsbStatus={effectiveUsbStatus}
        showUsbTutoInModal={showUsbTutoInModal}
        setShowUsbTutoInModal={setShowUsbTutoInModal}
      />
      <WifiConnectModal
        effectiveUsbStatus={effectiveUsbStatus}
        showUsbTutoInModal={showUsbTutoInModal}
        setShowUsbTutoInModal={setShowUsbTutoInModal}
      />
      <TeamAndDeviceModals />
      <InfoModals
        effectiveDevices={effectiveDevices}
        accountAliases={accountAliases}
        accountClasses={accountClasses}
        accountOrder={accountOrder}
        onCustomizeHotkeys={handleCustomizeHotkeys}
      />
      <ToastOverlay />
    </>
  );
};

const ToastOverlay: React.FC = () => {
  const { t } = useI18n();
  const { toasts, dismissToast } = useDtsyncToasts();
  const { isLogsOpen, logsHeight } = useDtsyncLogs();

  return (
    <div
      id="toast-container"
      aria-live="polite"
      style={{ bottom: isLogsOpen ? `${Math.min(logsHeight + 52, 420)}px` : '44px' }}
      className="fixed right-4 z-[1100] flex flex-col gap-2 pointer-events-none max-w-sm transition-transform duration-150"
    >
      {toasts.map((toast) => (
        <div
          key={toast.id}
          role="status"
          className="pointer-events-auto rounded-lg bg-[var(--bg-panel)] border border-[var(--border-strong)] px-3 py-2 shadow-xl flex items-center gap-2 text-[11.5px] text-[var(--text-primary)]"
        >
          <span
            className={`w-2 h-2 rounded-full shrink-0 ${
              toast.type === 'success'
                ? 'bg-[var(--status-ok)]'
                : toast.type === 'warn'
                  ? 'bg-[var(--status-warn)]'
                  : 'bg-[var(--accent)]'
            }`}
          />
          <span className="flex-1 min-w-0">{toast.message}</span>
          {toast.actions && toast.actions.length > 0 && (
            <div className="flex items-center gap-1 shrink-0">
              {toast.actions.map((act) => (
                <button
                  key={act.label}
                  type="button"
                  onClick={() => {
                    act.onClick();
                    dismissToast(toast.id);
                  }}
                  className="px-2 py-0.5 rounded text-[11px] font-semibold bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer"
                >
                  {act.label}
                </button>
              ))}
            </div>
          )}
          <button
            type="button"
            onClick={() => dismissToast(toast.id)}
            aria-label={t('close_label', 'Fermer')}
            className="w-6 h-6 rounded text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer flex items-center justify-center shrink-0"
          >
            <IconX size={13} />
          </button>
        </div>
      ))}
    </div>
  );
};
