import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { Dispatch, MutableRefObject, SetStateAction } from 'react';
import type { LogEntry, ToastAction, ToastMessage } from '../types/dtsync';
import { safeGetStorage, safeSetStorage } from '../utils/storage';
import type { ActiveModalId } from './dtsyncTypes';
import { parseLogEntry } from './logParser';

export interface AppendLogHandlers {
  setDeviceMirrorStates: Dispatch<SetStateAction<Record<string, boolean>>>;
  setIsMirrorActive: Dispatch<SetStateAction<boolean>>;
  setIsFlushingRam: Dispatch<SetStateAction<boolean>>;
  setLastRamFlushSummary: Dispatch<SetStateAction<string | null>>;
  ramFlushTimerRef: MutableRefObject<number | null>;
  setActiveModal: Dispatch<SetStateAction<ActiveModalId>>;
  setWifiDetectedIp: Dispatch<SetStateAction<string>>;
  setWifiPairIp: Dispatch<SetStateAction<string>>;
}

interface UseToastAndLogsParams {
  tRef: MutableRefObject<(key: string, fallback?: string) => string>;
  logHandlersRef: MutableRefObject<AppendLogHandlers | null>;
}

export function useToastAndLogs({ tRef, logHandlersRef }: UseToastAndLogsParams) {
  // Always start collapsed (1-line 32px footer strip) matching prototype UX
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [isLogsOpen, setIsLogsOpenState] = useState<boolean>(false);
  const [logsHeight, setLogsHeightState] = useState<number>(() => {
    const raw = safeGetStorage('dtsync_journal_height') || safeGetStorage('dtsync_logs_height');
    const parsed = raw ? parseInt(raw, 10) : 210;
    return Number.isFinite(parsed) && parsed >= 120 && parsed <= 520 ? parsed : 210;
  });
  const [toasts, setToasts] = useState<ToastMessage[]>([]);

  const logIdRef = useRef(0);
  const toastIdRef = useRef(0);
  const toastTimersRef = useRef<Record<number, number>>({});
  const logsHeightDebounceRef = useRef<number | null>(null);

  useEffect(() => {
    const timers = toastTimersRef.current;
    return () => {
      Object.values(timers).forEach((tid) => window.clearTimeout(tid));
      if (logsHeightDebounceRef.current !== null) {
        window.clearTimeout(logsHeightDebounceRef.current);
        logsHeightDebounceRef.current = null;
      }
    };
  }, []);

  const dismissToast = useCallback((id: number) => {
    const tid = toastTimersRef.current[id];
    if (tid) {
      window.clearTimeout(tid);
      delete toastTimersRef.current[id];
    }
    setToasts((prev) => prev.filter((item) => item.id !== id));
  }, []);

  const showToast = useCallback(
    (
      message: string,
      type: ToastMessage['type'] = 'info',
      durationMs = 3600,
      actions?: ToastAction[],
    ) => {
      toastIdRef.current += 1;
      const id = toastIdRef.current;
      setToasts((prev) => [...prev.slice(-3), { id, message, type, actions }]);
      toastTimersRef.current[id] = window.setTimeout(() => {
        delete toastTimersRef.current[id];
        setToasts((prev) => prev.filter((item) => item.id !== id));
      }, durationMs);
    },
    [],
  );

  const setIsLogsOpen = useCallback((open: boolean) => {
    setIsLogsOpenState(open);
  }, []);

  const setLogsHeight = useCallback((h: number) => {
    const clamped = Math.max(120, Math.min(520, Math.round(h)));
    setLogsHeightState(clamped);
    if (logsHeightDebounceRef.current !== null) {
      window.clearTimeout(logsHeightDebounceRef.current);
    }
    logsHeightDebounceRef.current = window.setTimeout(() => {
      logsHeightDebounceRef.current = null;
      safeSetStorage('dtsync_journal_height', String(clamped));
    }, 250);
  }, []);

  const clearLogs = useCallback(() => {
    setLogs([]);
  }, []);

  const appendLog = useCallback(
    (msg: string) => {
      const text = String(msg ?? '');
      const handlers = logHandlersRef.current;

      if (text.startsWith('[DEVICE_MIRROR_STATE] ')) {
        const rest = text.slice('[DEVICE_MIRROR_STATE] '.length).trim();
        const lastColon = rest.lastIndexOf(':');
        if (lastColon > 0 && handlers) {
          const serial = rest.slice(0, lastColon);
          const active = rest.slice(lastColon + 1) === 'true';
          handlers.setDeviceMirrorStates((prev) => ({ ...prev, [serial]: active }));
        }
        return;
      }

      if (text.startsWith('[MIRROR_STATE] ')) {
        const active = text.slice('[MIRROR_STATE] '.length).trim() === 'true';
        handlers?.setIsMirrorActive(active);
        return;
      }

      if (text.startsWith('[RAM_FLUSH_DONE] ')) {
        if (handlers) {
          if (handlers.ramFlushTimerRef.current !== null) {
            window.clearTimeout(handlers.ramFlushTimerRef.current);
            handlers.ramFlushTimerRef.current = null;
          }
          handlers.setIsFlushingRam(false);
        }
        const parts = text.slice('[RAM_FLUSH_DONE] '.length).trim().split('|');
        const freedMb = Number.parseInt(parts[0] || '-1', 10);
        const ghosts = Number.parseInt(parts[1] || '0', 10);
        if (Number.isFinite(freedMb) && freedMb >= 0) {
          const summary =
            ghosts > 0
              ? `+${freedMb} Mo (${ghosts} fantôme${ghosts > 1 ? 's' : ''})`
              : `+${freedMb} Mo`;
          handlers?.setLastRamFlushSummary(summary);
          showToast(
            tRef
              .current('toast_ram_flush_done', 'RAM nettoyée : {summary} libérés')
              .replace('{summary}', summary),
            'success',
          );
        }
        return;
      }

      if (text === '[WIFI_MODAL_OPEN]') {
        handlers?.setActiveModal('wifi');
        return;
      }

      if (text.startsWith('[WIFI_IP:') && text.endsWith(']')) {
        const detectedIp = text.slice('[WIFI_IP:'.length, -1).trim();
        handlers?.setWifiDetectedIp(detectedIp);
        handlers?.setWifiPairIp(detectedIp);
        return;
      }

      if (text === '[WIFI_MODAL_CLOSE]') {
        handlers?.setActiveModal((prev) => (prev === 'wifi' ? null : prev));
        return;
      }

      if (text.startsWith('[SUCCESS] Capture') && text.includes('presse-papier')) {
        showToast(
          tRef.current('toast_png_copied', 'Capture PNG copiée dans le presse-papier'),
          'success',
        );
      } else if (text.startsWith('[ERROR] Capture presse-papier')) {
        showToast(text.replace('[ERROR] ', ''), 'warn', 5000);
      }

      logIdRef.current += 1;
      const entry = parseLogEntry(logIdRef.current, text);
      setLogs((prev) => [...prev.slice(-249), entry]);
    },
    [logHandlersRef, showToast, tRef],
  );

  const publicApi = useMemo(
    () => ({ showToast, dismissToast }),
    [showToast, dismissToast],
  );

  return {
    logs,
    isLogsOpen,
    setIsLogsOpen,
    setIsLogsOpenState,
    logsHeight,
    setLogsHeight,
    appendLog,
    clearLogs,
    toasts,
    showToast,
    dismissToast,
    publicApi,
  };
}
