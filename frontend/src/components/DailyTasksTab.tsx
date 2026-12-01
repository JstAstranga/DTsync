import React, { useEffect, useRef, useState } from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync } from '../hooks/useDtsyncIpc';
import { resolveAccountAlias, resolveAccountClass } from '../types/dtsync';
import { buildEffectiveDevices, sortAccountsByOrder } from '../utils/devices';
import { IconX } from './Icons';
import { safeGetStorage, safeSetStorage } from '../utils/storage';

interface ManualTimer {
  id: string;
  label: string;
  durationSec: number;
  remainingSec: number;
  running: boolean;
  endEpochMs?: number | null;
}

const DAILY_TIMERS_STORAGE_KEY = 'dtsync_daily_timers';
const DEFAULT_TIMERS: ManualTimer[] = [
  { id: 'boss_10', label: 'Boss / Archimonstre', durationSec: 600, remainingSec: 600, running: false, endEpochMs: null },
  { id: 'popo_30', label: 'Bonbon / Popo', durationSec: 1800, remainingSec: 1800, running: false, endEpochMs: null },
];

function computeRemainingFromEpoch(endEpochMs: number, nowMs = Date.now()): number {
  return Math.max(0, Math.ceil((endEpochMs - nowMs) / 1000));
}

function loadInitialTimers(): ManualTimer[] {
  try {
    const raw = safeGetStorage(DAILY_TIMERS_STORAGE_KEY);
    if (!raw) return DEFAULT_TIMERS;
    const parsed = JSON.parse(raw) as ManualTimer[];
    if (!Array.isArray(parsed) || parsed.length === 0) return DEFAULT_TIMERS;
    const nowMs = Date.now();
    return parsed
      .filter((tm) => tm && typeof tm.id === 'string' && typeof tm.label === 'string' && typeof tm.durationSec === 'number')
      .map((tm) => {
        if (tm.running && typeof tm.endEpochMs === 'number') {
          const left = computeRemainingFromEpoch(tm.endEpochMs, nowMs);
          return {
            ...tm,
            remainingSec: left,
            running: left > 0,
            endEpochMs: left > 0 ? tm.endEpochMs : null,
          };
        }
        return {
          ...tm,
          running: false,
          endEpochMs: null,
          remainingSec: Math.max(0, Math.min(tm.durationSec, Math.floor(tm.remainingSec || 0))),
        };
      });
  } catch {
    return DEFAULT_TIMERS;
  }
}

function formatUtcMidnightCountdown(): string {
  const now = new Date();
  const nextMidnight = Date.UTC(
    now.getUTCFullYear(),
    now.getUTCMonth(),
    now.getUTCDate() + 1,
    0,
    0,
    0,
  );
  const secs = Math.max(0, Math.floor((nextMidnight - now.getTime()) / 1000));
  const hh = String(Math.floor(secs / 3600)).padStart(2, '0');
  const mm = String(Math.floor((secs % 3600) / 60)).padStart(2, '0');
  const ss = String(secs % 60).padStart(2, '0');
  return `${hh}:${mm}:${ss}`;
}

function formatTimerClock(secs: number): string {
  const safe = Math.max(0, Math.floor(secs));
  const mm = String(Math.floor(safe / 60)).padStart(2, '0');
  const ss = String(safe % 60).padStart(2, '0');
  return `${mm}:${ss}`;
}

const UtcMidnightClock: React.FC<{ label: string }> = React.memo(({ label }) => {
  const [utcCountdown, setUtcCountdown] = useState<string>(() => formatUtcMidnightCountdown());
  useEffect(() => {
    const id = window.setInterval(() => {
      setUtcCountdown(formatUtcMidnightCountdown());
    }, 1000);
    return () => window.clearInterval(id);
  }, []);
  return (
    <span className="text-[11px] font-mono text-[var(--accent)] tabular-nums">
      {label}: {utcCountdown}
    </span>
  );
});

export const DailyTasksTab: React.FC = () => {
  const { t } = useI18n();
  const {
    dailyPlanner,
    toggleDailyTaskCheck,
    addDailyTask,
    removeDailyTask,
    resetDailyPlanner,
    multiDevices,
    deviceInfo,
    accountsDetected,
    accountAliases,
    accountClasses,
    accountOrder,
    showToast,
  } = useDtsync();
  const [newTaskTitle, setNewTaskTitle] = useState('');
  const [timers, setTimers] = useState<ManualTimer[]>(() => loadInitialTimers());
  const [customTimerLabel, setCustomTimerLabel] = useState('');
  const [customTimerMinutes, setCustomTimerMinutes] = useState('15');
  const prevTimersRef = useRef<ManualTimer[]>(timers);
  const hasRunningTimers = timers.some((tm) => tm.running);

  useEffect(() => {
    if (!hasRunningTimers) return;
    const id = window.setInterval(() => {
      const nowMs = Date.now();
      setTimers((prev) => {
        if (!prev.some((tm) => tm.running)) return prev;
        return prev.map((tm) => {
          if (!tm.running) return tm;
          const nextRem =
            typeof tm.endEpochMs === 'number'
              ? computeRemainingFromEpoch(tm.endEpochMs, nowMs)
              : Math.max(0, tm.remainingSec - 1);
          if (nextRem <= 0) {
            return { ...tm, remainingSec: 0, running: false, endEpochMs: null };
          }
          return { ...tm, remainingSec: nextRem };
        });
      });
    }, 1000);
    return () => window.clearInterval(id);
  }, [hasRunningTimers]);

  useEffect(() => {
    const prevList = prevTimersRef.current;
    const prevMap = new Map(prevList.map((tm) => [tm.id, tm]));
    let structuralChange = prevList.length !== timers.length;
    for (const tm of timers) {
      const prev = prevMap.get(tm.id);
      if (!prev) {
        structuralChange = true;
      } else {
        if (prev.running && prev.remainingSec > 0 && !tm.running && tm.remainingSec === 0) {
          showToast(`Minuteur terminé : ${tm.label}`, 'info', 5000);
        }
        if (
          prev.running !== tm.running ||
          prev.endEpochMs !== tm.endEpochMs ||
          (!tm.running && prev.remainingSec !== tm.remainingSec)
        ) {
          structuralChange = true;
        }
      }
    }
    prevTimersRef.current = timers;
    if (structuralChange) {
      safeSetStorage(DAILY_TIMERS_STORAGE_KEY, JSON.stringify(timers));
    }
  }, [timers, showToast]);

  const accountColumns = React.useMemo(() => {
    const devs = buildEffectiveDevices(multiDevices, deviceInfo, accountsDetected);
    const readyAccounts: Array<{
      slotNum: number;
      label: string;
      classColor?: string;
      className?: string;
    }> = [];
    let counter = 1;
    for (const d of devs) {
      const ready = sortAccountsByOrder(
        (d.accounts || []).filter((acc) => acc.state === 'Ready' || acc.action_type === 'launch'),
        accountOrder,
      );
      for (const acc of ready) {
        const uid = acc.user_id ?? (acc.slot - 1) * 10;
        const fallbackLabel = acc.display_name || `${t('account_prefix', 'Compte')} ${counter}`;
        const label = resolveAccountAlias(accountAliases, d.serial || '', uid, fallbackLabel);
        const cls = resolveAccountClass(accountClasses, d.serial || '', uid);
        readyAccounts.push({
          slotNum: counter,
          label,
          classColor: cls?.color,
          className: cls?.name,
        });
        counter += 1;
      }
    }
    const total = Math.max(1, Math.min(8, readyAccounts.length));
    return Array.from({ length: total }, (_, idx) => ({
      slotNum: idx + 1,
      label: readyAccounts[idx]?.className
        ? `${readyAccounts[idx].label} (${readyAccounts[idx].className})`
        : readyAccounts[idx]?.label || `${t('account_prefix', 'Compte')} ${idx + 1}`,
      classColor: readyAccounts[idx]?.classColor,
    }));
  }, [multiDevices, deviceInfo, accountsDetected, accountAliases, accountClasses, accountOrder, t]);

  const handleAdd = (e: React.FormEvent) => {
    e.preventDefault();
    if (!newTaskTitle.trim()) return;
    addDailyTask(newTaskTitle);
    setNewTaskTitle('');
  };

  return (
    <div id="right-tab-daily" className="flex flex-col gap-3">
      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0 flex-1">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
            {t('daily_hdr', 'Tâches Quotidiennes (Équipe)')}
          </div>
          <div className="text-[11px] text-[var(--text-secondary)] mt-0.5 leading-snug">
            {t('daily_sub')} ({dailyPlanner.date})
          </div>
        </div>
        <button
          type="button"
          onClick={resetDailyPlanner}
          className="px-2.5 py-1 rounded text-[11px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer shrink-0"
        >
          {t('daily_reset_btn', 'Réinitialiser')}
        </button>
      </div>

      <div className="flex items-center justify-end gap-2 text-[11px] font-semibold text-[var(--text-muted)] pr-3">
        {accountColumns.map((col) => (
          <span
            key={col.slotNum}
            title={col.label}
            className="w-5 inline-flex flex-col items-center tabular-nums leading-none gap-0.5"
          >
            <span>C{col.slotNum}</span>
            {col.classColor && (
              <span
                className="w-1.5 h-1.5 rounded-full"
                style={{ backgroundColor: col.classColor }}
              />
            )}
          </span>
        ))}
      </div>

      <div id="daily-planner-list" className="flex flex-col gap-1.5">
        {dailyPlanner.tasks.map((task) => (
          <div
            key={task.id}
            className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] px-3 py-2 flex items-center justify-between gap-2"
          >
            <div className="min-w-0 flex-1 flex items-center gap-1.5">
              <span className="text-[13px] font-medium text-[var(--text-primary)] truncate">
                {task.title}
              </span>
              {!task.default && (
                <button
                  type="button"
                  onClick={() => removeDailyTask(task.id)}
                  className="w-5 h-5 rounded inline-flex items-center justify-center text-[var(--text-muted)] hover:text-red-400 cursor-pointer shrink-0"
                  title={t('daily_delete_task_title', 'Supprimer cette tâche')}
                  aria-label={`${t('daily_delete_task_title', 'Supprimer cette tâche')} : ${task.title}`}
                >
                  <IconX size={11} />
                </button>
              )}
            </div>

            <div className="flex items-center gap-2 shrink-0">
              {accountColumns.map((col) => {
                const checked = Boolean(dailyPlanner.checks[`${task.id}_${col.slotNum}`]);
                return (
                  <span key={col.slotNum} className="w-5 inline-flex items-center justify-center">
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() => toggleDailyTaskCheck(task.id, col.slotNum)}
                      aria-label={`${task.title} ${col.label}`}
                      title={col.label}
                      className="w-4 h-4 accent-[var(--accent)] cursor-pointer"
                    />
                  </span>
                );
              })}
            </div>
          </div>
        ))}
      </div>

      <form onSubmit={handleAdd} className="flex items-center gap-1.5">
        <input
          type="text"
          value={newTaskTitle}
          onChange={(e) => setNewTaskTitle(e.target.value)}
          placeholder={t('daily_add_placeholder', 'Nouvelle tâche personnalisée...')}
          className="flex-1 h-8 px-2.5 rounded-md text-[11.5px] bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--accent-border)]"
        />
        <button
          type="submit"
          className="h-8 px-3 rounded-md text-[11px] font-semibold bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--accent)] cursor-pointer"
        >
          {t('daily_add_btn', '+ Ajouter')}
        </button>
      </form>

      {/* Manual Game Timers (100% Client-Side, Zero Game Memory/Pixel Reading) */}
      <div id="daily-timers-section" className="pt-2 border-t border-[var(--border-subtle)] flex flex-col gap-2">
        <div className="flex items-center justify-between gap-2">
          <span className="text-[11px] font-semibold text-[var(--text-muted)]">
            {t('timers_hdr', 'Minuteurs Jeu (Manuels)')}
          </span>
          <UtcMidnightClock label={t('timers_almanax_reset', 'Reset Almanax (00:00 UTC)')} />
        </div>

        <div className="flex flex-col gap-1.5">
          {timers.map((tm) => (
            <div
              key={tm.id}
              className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] px-2.5 py-1.5 flex items-center justify-between gap-2"
            >
              <span className="text-[12px] font-medium text-[var(--text-primary)] truncate min-w-0 flex-1">
                {tm.label}
              </span>
              <span className="font-mono text-[12px] font-semibold text-[var(--accent)] tabular-nums shrink-0">
                {formatTimerClock(tm.remainingSec)}
              </span>
              <div className="flex items-center gap-1 shrink-0">
                <button
                  type="button"
                  onClick={() =>
                    setTimers((prev) =>
                      prev.map((item) => {
                        if (item.id !== tm.id) return item;
                        if (item.running) {
                          return { ...item, running: false, endEpochMs: null };
                        }
                        const startSec =
                          item.remainingSec === 0 ? item.durationSec : item.remainingSec;
                        return {
                          ...item,
                          running: true,
                          remainingSec: startSec,
                          endEpochMs: Date.now() + startSec * 1000,
                        };
                      }),
                    )
                  }
                  className="px-2 py-0.5 rounded text-[11px] bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer"
                >
                  {tm.running ? t('timers_pause', 'Pause') : t('timers_start', 'Démarrer')}
                </button>
                <button
                  type="button"
                  onClick={() =>
                    setTimers((prev) =>
                      prev.map((item) =>
                        item.id === tm.id
                          ? { ...item, running: false, remainingSec: item.durationSec, endEpochMs: null }
                          : item,
                      ),
                    )
                  }
                  className="px-2 py-0.5 rounded text-[11px] bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
                >
                  {t('timers_reset', 'Réinit.')}
                </button>
                <button
                  type="button"
                  onClick={() => setTimers((prev) => prev.filter((item) => item.id !== tm.id))}
                  aria-label={`${t('btn_del_team', 'Supprimer')} ${tm.label}`}
                  className="w-6 h-6 rounded bg-[var(--bg-inset)] hover:border-red-500/40 border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-red-400 cursor-pointer flex items-center justify-center"
                >
                  <IconX size={12} />
                </button>
              </div>
            </div>
          ))}
        </div>

        <form
          onSubmit={(e) => {
            e.preventDefault();
            const mins = Math.max(1, Math.min(180, parseInt(customTimerMinutes || '10', 10) || 10));
            const label = customTimerLabel.trim() || `Minuteur ${mins}m`;
            setTimers((prev) => [
              ...prev,
              {
                id: `custom_${Date.now()}`,
                label,
                durationSec: mins * 60,
                remainingSec: mins * 60,
                running: true,
                endEpochMs: Date.now() + mins * 60 * 1000,
              },
            ]);
            setCustomTimerLabel('');
          }}
          className="flex items-center gap-1.5"
        >
          <input
            type="text"
            value={customTimerLabel}
            onChange={(e) => setCustomTimerLabel(e.target.value)}
            placeholder={t('timers_custom_placeholder', 'Nom (ex. Boss / Popo)')}
            className="flex-1 min-w-0 h-7 px-2 rounded text-[11.5px] bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] placeholder:text-[var(--text-muted)]"
          />
          <input
            type="number"
            min={1}
            max={180}
            value={customTimerMinutes}
            onChange={(e) => setCustomTimerMinutes(e.target.value)}
            aria-label={t('timers_minutes_placeholder', 'Minutes')}
            className="w-14 h-7 px-1.5 rounded text-[11.5px] bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] font-mono text-center"
          />
          <button
            type="submit"
            className="h-7 px-2.5 rounded text-[11px] font-semibold bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--accent)] cursor-pointer shrink-0"
          >
            {t('timers_add', '+ Minuteur')}
          </button>
        </form>
      </div>
    </div>
  );
};
