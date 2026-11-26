import React, { useState } from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync } from '../hooks/useDtsyncIpc';
import { resolveAccountClass } from '../types/dtsync';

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
  } = useDtsync();
  const [newTaskTitle, setNewTaskTitle] = useState('');

  const accountColumns = React.useMemo(() => {
    const devs =
      multiDevices.length > 0
        ? multiDevices
        : deviceInfo.is_connected
          ? [{ serial: deviceInfo.serial, accounts: accountsDetected }]
          : [];
    const readyAccounts: Array<{
      slotNum: number;
      label: string;
      classColor?: string;
      className?: string;
    }> = [];
    let counter = 1;
    for (const d of devs) {
      for (const acc of d.accounts || []) {
        if (acc.state === 'Ready') {
          const uid = acc.user_id ?? acc.slot;
          const alias = accountAliases[uid]?.trim();
          const cls = resolveAccountClass(accountClasses, d.serial || '', uid);
          readyAccounts.push({
            slotNum: counter,
            label: alias || acc.display_name || `Compte ${counter}`,
            classColor: cls?.color,
            className: cls?.name,
          });
          counter += 1;
        }
      }
    }
    const total = Math.max(3, Math.min(8, readyAccounts.length));
    return Array.from({ length: total }, (_, idx) => ({
      slotNum: idx + 1,
      label: readyAccounts[idx]?.className
        ? `${readyAccounts[idx].label} (${readyAccounts[idx].className})`
        : readyAccounts[idx]?.label || `Compte ${idx + 1}`,
      classColor: readyAccounts[idx]?.classColor,
    }));
  }, [multiDevices, deviceInfo, accountsDetected, accountAliases, accountClasses]);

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

      <div className="flex items-center justify-end gap-2 text-[11px] font-semibold text-[var(--text-muted)] pr-2">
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
                  className="text-[10px] text-[var(--text-muted)] hover:text-red-400 cursor-pointer"
                  title="Supprimer cette tâche"
                >
                  ✕
                </button>
              )}
            </div>

            <div className="flex items-center gap-2 shrink-0">
              {accountColumns.map((col) => {
                const checked = Boolean(dailyPlanner.checks[`${task.id}_${col.slotNum}`]);
                return (
                  <input
                    key={col.slotNum}
                    type="checkbox"
                    checked={checked}
                    onChange={() => toggleDailyTaskCheck(task.id, col.slotNum)}
                    aria-label={`${task.title} ${col.label}`}
                    title={col.label}
                    className="w-4 h-4 accent-[var(--accent)] cursor-pointer"
                  />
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
    </div>
  );
};
