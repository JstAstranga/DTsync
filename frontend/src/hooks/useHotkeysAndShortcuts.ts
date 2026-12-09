import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { Dispatch, MutableRefObject, SetStateAction } from 'react';
import type {
  DetectedAccountStatus,
  DeviceInfo,
  MultiDeviceItem,
  ToastMessage,
} from '../types/dtsync';
import { buildEffectiveDevices, sortAccountsByOrder } from '../utils/devices';
import { postIpcAction, safeGetStorage, safeSetStorage } from '../utils/storage';
import { SLOT_HOTKEY_DEFAULTS } from './dtsyncDefaults';
import type { ActiveModalId } from './dtsyncTypes';
import { keyEventToVk, parseSavedHotkey } from './hotkeyUtils';

interface UseHotkeysAndShortcutsParams {
  showToast: (msg: string, type?: ToastMessage['type'], durationMs?: number) => void;
  tRef: MutableRefObject<(key: string, fallback?: string) => string>;
  multiDevicesRef: MutableRefObject<MultiDeviceItem[]>;
  deviceInfoRef: MutableRefObject<DeviceInfo>;
  accountsDetectedRef: MutableRefObject<DetectedAccountStatus[]>;
  accountOrderRef: MutableRefObject<number[]>;
  toggleTabletScreen: () => void;
  focusAccount: (userId: number, slot?: number, deviceSerial?: string) => void;
  activeModalRef: MutableRefObject<ActiveModalId>;
  setActiveModal: Dispatch<SetStateAction<ActiveModalId>>;
  closeModal: () => void;
  cloneTipSlotRef: MutableRefObject<number | null>;
  setCloneTipSlot: Dispatch<SetStateAction<number | null>>;
  isAlmanaxDrawerOpenRef: MutableRefObject<boolean>;
  setAlmanaxDrawerOpen: Dispatch<SetStateAction<boolean>>;
}

export function useHotkeysAndShortcuts({
  showToast,
  tRef,
  multiDevicesRef,
  deviceInfoRef,
  accountsDetectedRef,
  accountOrderRef,
  toggleTabletScreen,
  focusAccount,
  activeModalRef,
  setActiveModal,
  closeModal,
  cloneTipSlotRef,
  setCloneTipSlot,
  isAlmanaxDrawerOpenRef,
  setAlmanaxDrawerOpen,
}: UseHotkeysAndShortcutsParams) {
  const [cycleHotkey, setCycleHotkey] = useState<string>(() => {
    const parsed = parseSavedHotkey(
      safeGetStorage('dtsync_cycle_hotkey') || safeGetStorage('krosmosync_cycle_hotkey'),
      '²',
      0xde,
    );
    return parsed.name;
  });

  const [slotHotkeys, setSlotHotkeys] = useState<Record<number, string>>(() => {
    const init: Record<number, string> = {};
    for (const [slot, defName, defVk] of SLOT_HOTKEY_DEFAULTS) {
      init[slot] = parseSavedHotkey(
        safeGetStorage(`dtsync_slot_hotkey_${slot}`) ||
          safeGetStorage(`krosmosync_slot_${slot}_hotkey`),
        defName,
        defVk,
      ).name;
    }
    return init;
  });

  const [rebindingCycle, setRebindingCycle] = useState(false);
  const [rebindingSlot, setRebindingSlot] = useState<number | null>(null);

  const cycleHotkeyRef = useRef(cycleHotkey);
  cycleHotkeyRef.current = cycleHotkey;
  const slotHotkeysRef = useRef(slotHotkeys);
  slotHotkeysRef.current = slotHotkeys;
  const rebindingCycleRef = useRef(rebindingCycle);
  rebindingCycleRef.current = rebindingCycle;
  const rebindingSlotRef = useRef(rebindingSlot);
  rebindingSlotRef.current = rebindingSlot;

  useEffect(() => {
    if (!rebindingCycle && rebindingSlot === null) return;

    const handleKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === 'Escape') {
        setRebindingCycle(false);
        setRebindingSlot(null);
        return;
      }
      if (
        e.key === 'Shift' ||
        e.key === 'Control' ||
        e.key === 'Alt' ||
        e.key === 'Meta' ||
        e.key === 'AltGraph'
      ) {
        showToast(
          tRef.current(
            'toast_hotkey_invalid_mod',
            'Choisissez une touche principale (pas Ctrl/Alt/Shift seul).',
          ),
          'warn',
        );
        return;
      }
      const { vk, label } = keyEventToVk(e);
      if (vk === 0) return;
      const upperLabel = label.toUpperCase();
      if (rebindingCycle) {
        const dupSlot = Object.entries(slotHotkeysRef.current).find(
          ([, v]) => String(v).toUpperCase() === upperLabel,
        );
        if (dupSlot) {
          showToast(
            tRef.current('toast_hotkey_dup', 'Cette touche est déjà utilisée par un autre raccourci.'),
            'warn',
          );
          return;
        }
        setCycleHotkey(label);
        safeSetStorage('dtsync_cycle_hotkey', JSON.stringify({ vk, name: label }));
        postIpcAction('set_cycle_hotkey', { vk, key_name: label });
        setRebindingCycle(false);
        showToast(`Raccourci cycle: ${label}`, 'success');
      } else if (rebindingSlot !== null) {
        const slot = rebindingSlot;
        const dupCycle = cycleHotkeyRef.current.toUpperCase() === upperLabel;
        const dupOtherSlot = Object.entries(slotHotkeysRef.current).find(
          ([s, v]) => Number(s) !== slot && String(v).toUpperCase() === upperLabel,
        );
        if (dupCycle || dupOtherSlot) {
          showToast(
            tRef.current('toast_hotkey_dup', 'Cette touche est déjà utilisée par un autre raccourci.'),
            'warn',
          );
          return;
        }
        setSlotHotkeys((prev) => ({ ...prev, [slot]: label }));
        safeSetStorage(`dtsync_slot_hotkey_${slot}`, JSON.stringify({ vk, name: label }));
        postIpcAction('set_slot_hotkey', { slot, vk, key_name: label });
        setRebindingSlot(null);
        showToast(`Raccourci C${slot}: ${label}`, 'success');
      }
    };

    window.addEventListener('keydown', handleKeyDown, true);
    return () => window.removeEventListener('keydown', handleKeyDown, true);
  }, [rebindingCycle, rebindingSlot, showToast, tRef]);

  // Global dashboard keyboard shortcuts (dynamic slotHotkeys + F1-F8 focus, Alt+O screen off, Escape)
  useEffect(() => {
    const onGlobalKey = (e: KeyboardEvent) => {
      if (rebindingCycleRef.current || rebindingSlotRef.current !== null) return;
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') {
        if (e.key === 'Escape') {
          (e.target as HTMLElement).blur();
        }
        return;
      }
      if (e.key === 'Escape') {
        if (cloneTipSlotRef.current !== null) {
          setCloneTipSlot(null);
        } else if (activeModalRef.current) {
          closeModal();
        } else if (isAlmanaxDrawerOpenRef.current) {
          setAlmanaxDrawerOpen(false);
        }
        return;
      }
      if (e.key === '?') {
        e.preventDefault();
        setActiveModal((prev) => (prev === 'shortcuts' ? null : 'shortcuts'));
        return;
      }
      if (e.altKey && e.key.toLowerCase() === 'o') {
        e.preventDefault();
        toggleTabletScreen();
        return;
      }

      if (
        e.ctrlKey ||
        e.altKey ||
        e.metaKey ||
        activeModalRef.current !== null ||
        cloneTipSlotRef.current !== null ||
        isAlmanaxDrawerOpenRef.current
      ) {
        return;
      }

      const orderedAccounts: Array<{ userId: number; slot: number; serial: string }> = [];
      const devs = buildEffectiveDevices(
        multiDevicesRef.current,
        deviceInfoRef.current,
        accountsDetectedRef.current,
      );
      for (const dev of devs) {
        if (dev.is_paused) continue;
        const sorted = sortAccountsByOrder(
          (dev.accounts || []).filter((a) => a.state === 'Ready' || a.action_type === 'launch'),
          accountOrderRef.current,
        );
        for (const acc of sorted) {
          orderedAccounts.push({
            userId: acc.user_id ?? (acc.slot - 1) * 10,
            slot: acc.slot,
            serial: dev.serial,
          });
        }
      }

      const rawKey = e.key === ' ' ? 'SPACE' : e.key.toUpperCase();
      const codeKey = e.code.startsWith('Digit')
        ? e.code.slice(5)
        : e.code.startsWith('Numpad')
          ? `NUM${e.code.slice(6).toUpperCase()}`
          : '';
      const hotkeys = slotHotkeysRef.current;
      for (let slotNum = 1; slotNum <= 8; slotNum++) {
        const configuredName = (hotkeys[slotNum] || `F${slotNum}`).toUpperCase();
        if (rawKey === configuredName || (codeKey && codeKey === configuredName)) {
          const target = orderedAccounts[slotNum - 1];
          if (target) {
            e.preventDefault();
            focusAccount(target.userId, target.slot, target.serial);
          }
          return;
        }
      }
    };
    window.addEventListener('keydown', onGlobalKey);
    return () => window.removeEventListener('keydown', onGlobalKey);
  }, [
    accountOrderRef,
    accountsDetectedRef,
    activeModalRef,
    cloneTipSlotRef,
    closeModal,
    deviceInfoRef,
    focusAccount,
    isAlmanaxDrawerOpenRef,
    multiDevicesRef,
    setActiveModal,
    setAlmanaxDrawerOpen,
    setCloneTipSlot,
    toggleTabletScreen,
  ]);

  const startRebindCycle = useCallback(() => {
    setRebindingSlot(null);
    setRebindingCycle(true);
  }, []);

  const startRebindSlot = useCallback((slot: number) => {
    setRebindingCycle(false);
    setRebindingSlot(slot);
  }, []);

  const cycleNext = useCallback(() => postIpcAction('cycle_next'), []);
  const cyclePrev = useCallback(() => postIpcAction('cycle_prev'), []);

  const publicApi = useMemo(
    () => ({
      cycleHotkey,
      slotHotkeys,
      rebindingCycle,
      rebindingSlot,
      startRebindCycle,
      startRebindSlot,
      cycleNext,
      cyclePrev,
    }),
    [
      cycleHotkey,
      slotHotkeys,
      rebindingCycle,
      rebindingSlot,
      startRebindCycle,
      startRebindSlot,
      cycleNext,
      cyclePrev,
    ],
  );

  return {
    setCycleHotkey,
    setSlotHotkeys,
    publicApi,
  };
}
