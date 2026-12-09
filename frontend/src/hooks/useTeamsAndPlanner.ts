import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { Dispatch, MutableRefObject, SetStateAction } from 'react';
import type {
  AlmanaxDay,
  DailyPlannerState,
  RightTabId,
  TeamPreset,
  ToastMessage,
} from '../types/dtsync';
import { postIpcAction, safeGetStorage, safeSetStorage } from '../utils/storage';
import {
  DEFAULT_DAILY_TASKS,
  getTodayIsoDate,
  loadInitialPlanner,
  readInitialJsonRecord,
} from './dtsyncDefaults';
import type { ActiveModalId } from './dtsyncTypes';

interface UseTeamsAndPlannerParams {
  showToast: (msg: string, type?: ToastMessage['type'], durationMs?: number) => void;
  tRef: MutableRefObject<(key: string, fallback?: string) => string>;
  setActiveModal: Dispatch<SetStateAction<ActiveModalId>>;
  setEditingTeam: Dispatch<SetStateAction<TeamPreset | null>>;
  setDeletingTeam: Dispatch<SetStateAction<TeamPreset | null>>;
}

export function useTeamsAndPlanner({
  showToast,
  tRef,
  setActiveModal,
  setEditingTeam,
  setDeletingTeam,
}: UseTeamsAndPlannerParams) {
  const [activeRightTab, setActiveRightTabState] = useState<RightTabId>('quality');
  const [isAlmanaxDrawerOpen, setAlmanaxDrawerOpen] = useState(false);
  const [almanaxMultiplier, setAlmanaxMultiplier] = useState<number>(1);
  const [almanaxDays, setAlmanaxDays] = useState<AlmanaxDay[]>([]);
  const [teams, setTeams] = useState<TeamPreset[]>([]);
  const [activeTeamId, setActiveTeamIdState] = useState<string>('all');
  const [accountClasses, setAccountClasses] = useState<Record<string, string>>(() =>
    readInitialJsonRecord('dtsync_account_classes'),
  );
  const [teamNotes, setTeamNotes] = useState<Record<string, string>>(() =>
    readInitialJsonRecord('dtsync_team_notes'),
  );
  const [dailyPlanner, setDailyPlanner] = useState<DailyPlannerState>(() => loadInitialPlanner());

  const teamNoteDebounceRef = useRef<number | null>(null);
  const isAlmanaxDrawerOpenRef = useRef(isAlmanaxDrawerOpen);
  isAlmanaxDrawerOpenRef.current = isAlmanaxDrawerOpen;

  useEffect(() => {
    return () => {
      if (teamNoteDebounceRef.current !== null) {
        window.clearTimeout(teamNoteDebounceRef.current);
        teamNoteDebounceRef.current = null;
      }
    };
  }, []);

  // Automatic midnight rollover during long multi-hour sessions
  useEffect(() => {
    const id = window.setInterval(() => {
      const today = getTodayIsoDate();
      setDailyPlanner((prev) => {
        if (prev.date === today) return prev;
        const rolled: DailyPlannerState = { date: today, tasks: prev.tasks, checks: {} };
        safeSetStorage('dtsync_daily_planner', JSON.stringify(rolled));
        return rolled;
      });
    }, 60_000);
    return () => window.clearInterval(id);
  }, []);

  // Keep running DailyTasksTab timers firing notifications even when another right tab is active
  useEffect(() => {
    if (activeRightTab === 'daily') return;
    const id = window.setInterval(() => {
      const raw = safeGetStorage('dtsync_daily_timers');
      if (!raw || !raw.includes('"running":true')) return;
      try {
        const parsed = JSON.parse(raw) as Array<{
          id: string;
          label: string;
          durationSec: number;
          remainingSec: number;
          running: boolean;
          endEpochMs?: number | null;
        }>;
        if (!Array.isArray(parsed)) return;
        const nowMs = Date.now();
        let changed = false;
        const next = parsed.map((tm) => {
          if (tm?.running && typeof tm.endEpochMs === 'number' && tm.endEpochMs <= nowMs) {
            changed = true;
            showToast(
              `${tRef.current('toast_timer_done', 'Minuteur terminé')} : ${tm.label}`,
              'info',
              5000,
            );
            return { ...tm, remainingSec: 0, running: false, endEpochMs: null };
          }
          return tm;
        });
        if (changed) {
          safeSetStorage('dtsync_daily_timers', JSON.stringify(next));
        }
      } catch {
        // ignore invalid timer JSON
      }
    }, 2000);
    return () => window.clearInterval(id);
  }, [activeRightTab, showToast, tRef]);

  const setActiveRightTab = useCallback((tab: RightTabId) => {
    setActiveRightTabState(tab);
  }, []);

  const loadAlmanaxData = useCallback((forceRefresh = false) => {
    postIpcAction('fetch_almanax', { force: forceRefresh });
  }, []);

  const setAccountClass = useCallback(
    (uid: number, classId: string, serial?: string) => {
      const next = { ...accountClasses };
      const scopedKey = serial ? `${serial}:${uid}` : String(uid);
      if (!classId) {
        delete next[scopedKey];
        delete next[String(uid)];
      } else {
        next[scopedKey] = classId;
      }
      setAccountClasses(next);
      safeSetStorage('dtsync_account_classes', JSON.stringify(next));
      postIpcAction('set_account_class', {
        user_id: uid,
        name: classId,
        class_id: classId,
        ...(serial ? { device_serial: serial, serial } : {}),
      });
    },
    [accountClasses],
  );

  const setTeamNote = useCallback(
    (teamId: string, note: string) => {
      const cleanId = teamId || 'all';
      const next = { ...teamNotes };
      if (!note.trim()) delete next[cleanId];
      else next[cleanId] = note;
      setTeamNotes(next);
      if (teamNoteDebounceRef.current !== null) {
        window.clearTimeout(teamNoteDebounceRef.current);
      }
      const serialized = JSON.stringify(next);
      teamNoteDebounceRef.current = window.setTimeout(() => {
        teamNoteDebounceRef.current = null;
        safeSetStorage('dtsync_team_notes', serialized);
      }, 350);
    },
    [teamNotes],
  );

  const setActiveTeam = useCallback((teamId: string) => {
    setActiveTeamIdState(teamId || 'all');
    postIpcAction('set_active_team', { id: teamId || 'all', team_id: teamId || 'all' });
  }, []);

  const saveTeam = useCallback(
    (team: TeamPreset) => {
      setTeams((prev) => {
        const idx = prev.findIndex((t) => t.id === team.id);
        if (idx >= 0) {
          const next = [...prev];
          next[idx] = team;
          return next;
        }
        return [...prev, team];
      });
      postIpcAction('save_team', { team });
      setActiveModal(null);
      setEditingTeam(null);
    },
    [setActiveModal, setEditingTeam],
  );

  const deleteTeam = useCallback(
    (teamId: string) => {
      setTeams((prev) => prev.filter((t) => t.id !== teamId));
      setActiveTeamIdState((prev) => (prev === teamId ? 'all' : prev));
      postIpcAction('delete_team', { id: teamId, team_id: teamId });
      setDeletingTeam(null);
      setActiveModal(null);
    },
    [setActiveModal, setDeletingTeam],
  );

  const launchActiveTeam = useCallback(() => {
    if (activeTeamId === 'all' || !activeTeamId) {
      postIpcAction('launch_all');
      return;
    }
    postIpcAction('launch_team', { id: activeTeamId, team_id: activeTeamId });
  }, [activeTeamId]);

  const stopActiveTeam = useCallback(() => {
    if (activeTeamId === 'all' || !activeTeamId) {
      postIpcAction('stop_all');
      return;
    }
    postIpcAction('stop_team', { id: activeTeamId, team_id: activeTeamId });
  }, [activeTeamId]);

  const restartActiveTeam = useCallback(() => {
    if (activeTeamId === 'all' || !activeTeamId) {
      postIpcAction('restart_all');
      return;
    }
    postIpcAction('restart_team', { id: activeTeamId, team_id: activeTeamId });
  }, [activeTeamId]);

  const toggleDailyTaskCheck = useCallback(
    (taskId: string, slot: number) => {
      const checkKey = `${taskId}_${slot}`;
      const next: DailyPlannerState = {
        ...dailyPlanner,
        checks: { ...dailyPlanner.checks, [checkKey]: !dailyPlanner.checks[checkKey] },
      };
      setDailyPlanner(next);
      safeSetStorage('dtsync_daily_planner', JSON.stringify(next));
    },
    [dailyPlanner],
  );

  const checkAlmanaxForTeam = useCallback(
    (slotCount: number) => {
      const total = Math.max(1, Math.min(12, Math.trunc(slotCount)));
      const allDone = Array.from({ length: total }, (_, idx) =>
        Boolean(dailyPlanner.checks[`almanax_${idx + 1}`]),
      ).every(Boolean);
      const nextChecks = { ...dailyPlanner.checks };
      for (let i = 1; i <= total; i++) {
        nextChecks[`almanax_${i}`] = !allDone;
      }
      const next: DailyPlannerState = { ...dailyPlanner, checks: nextChecks };
      setDailyPlanner(next);
      safeSetStorage('dtsync_daily_planner', JSON.stringify(next));
    },
    [dailyPlanner],
  );

  const addDailyTask = useCallback(
    (title: string) => {
      const clean = title.trim();
      if (!clean) return;
      const next: DailyPlannerState = {
        ...dailyPlanner,
        tasks: [...dailyPlanner.tasks, { id: `task_${Date.now()}`, title: clean, default: false }],
      };
      setDailyPlanner(next);
      safeSetStorage('dtsync_daily_planner', JSON.stringify(next));
    },
    [dailyPlanner],
  );

  const removeDailyTask = useCallback(
    (taskId: string) => {
      const nextChecks: Record<string, boolean> = {};
      for (const [k, v] of Object.entries(dailyPlanner.checks)) {
        if (!k.startsWith(`${taskId}_`)) nextChecks[k] = v;
      }
      const next: DailyPlannerState = {
        ...dailyPlanner,
        tasks: dailyPlanner.tasks.filter((t) => t.id !== taskId),
        checks: nextChecks,
      };
      setDailyPlanner(next);
      safeSetStorage('dtsync_daily_planner', JSON.stringify(next));
    },
    [dailyPlanner],
  );

  const resetDailyPlanner = useCallback(() => {
    const next: DailyPlannerState = {
      date: getTodayIsoDate(),
      tasks: DEFAULT_DAILY_TASKS,
      checks: {},
    };
    setDailyPlanner(next);
    safeSetStorage('dtsync_daily_planner', JSON.stringify(next));
    showToast(tRef.current('toast_planner_reset', 'Planificateur journalier réinitialisé'), 'info');
  }, [showToast, tRef]);

  const publicApi = useMemo(
    () => ({
      activeRightTab,
      setActiveRightTab,
      isAlmanaxDrawerOpen,
      setAlmanaxDrawerOpen,
      almanaxMultiplier,
      setAlmanaxMultiplier,
      almanaxDays,
      loadAlmanaxData,
      teams,
      activeTeamId,
      setActiveTeam,
      saveTeam,
      deleteTeam,
      launchActiveTeam,
      stopActiveTeam,
      restartActiveTeam,
      accountClasses,
      setAccountClass,
      teamNotes,
      setTeamNote,
      dailyPlanner,
      toggleDailyTaskCheck,
      checkAlmanaxForTeam,
      addDailyTask,
      removeDailyTask,
      resetDailyPlanner,
    }),
    [
      activeRightTab, setActiveRightTab, isAlmanaxDrawerOpen, almanaxMultiplier,
      almanaxDays, loadAlmanaxData, teams, activeTeamId, setActiveTeam, saveTeam,
      deleteTeam, launchActiveTeam, stopActiveTeam, restartActiveTeam, accountClasses,
      setAccountClass, teamNotes, setTeamNote, dailyPlanner, toggleDailyTaskCheck,
      checkAlmanaxForTeam, addDailyTask, removeDailyTask, resetDailyPlanner,
    ],
  );

  return {
    setActiveRightTabState,
    setAlmanaxDrawerOpen,
    isAlmanaxDrawerOpenRef,
    setAlmanaxDays,
    loadAlmanaxData,
    setTeams,
    setActiveTeamIdState,
    setAccountClasses,
    setTeamNotes,
    publicApi,
  };
}
