import React, { useEffect, useMemo, useState } from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsync } from '../../hooks/useDtsyncIpc';
import { classifyAlmanaxBonus } from '../../types/dtsync';
import {
  ALMANAX_FILTER_TAGS,
  copyAlmanaxShoppingList,
  formatAlmanaxDayLabel,
} from '../../utils/almanax';

export const AlmanaxTab: React.FC = () => {
  const { lang, t } = useI18n();
  const {
    almanaxDays,
    almanaxMultiplier,
    setAlmanaxMultiplier,
    loadAlmanaxData,
    openAlmanaxDetailModal,
    setAlmanaxDrawerOpen,
    multiDevices,
    accountsDetected,
    teams,
    activeTeamId,
    dailyPlanner,
    checkAlmanaxForTeam,
    showToast,
  } = useDtsync();

  const [almanaxTabTimedOut, setAlmanaxTabTimedOut] = useState(false);
  const [almanaxRange, setAlmanaxRange] = useState<7 | 30>(30);
  const [almanaxTagFilter, setAlmanaxTagFilter] = useState<string>('Tous');
  const [almanaxQuery, setAlmanaxQuery] = useState('');

  const todayAlmanax = almanaxDays[0] ?? null;
  const readyFleetCount =
    multiDevices.length > 0
      ? multiDevices
          .flatMap((d) => d.accounts || [])
          .filter((a) => a.state === 'Ready' || a.action_type === 'launch').length
      : accountsDetected.filter((a) => a.state === 'Ready' || a.action_type === 'launch').length;
  const activePresetTeam =
    activeTeamId && activeTeamId !== 'all' ? teams.find((item) => item.id === activeTeamId) : null;
  const almanaxTeamScale = Math.max(
    1,
    (activePresetTeam ? activePresetTeam.members.length : readyFleetCount) || 4,
  );
  const allTeamAlmanaxDone = Array.from({ length: almanaxTeamScale }, (_, idx) =>
    Boolean(dailyPlanner.checks[`almanax_${idx + 1}`]),
  ).every(Boolean);

  const filteredForecastDays = useMemo(() => {
    const q = almanaxQuery.trim().toLowerCase();
    return almanaxDays.slice(1, 1 + almanaxRange).filter((day) => {
      if (almanaxTagFilter !== 'Tous') {
        const hay = `${day.bonus_title} ${day.bonus_desc}`.toLowerCase();
        const hasTag = (day.tags || []).includes(almanaxTagFilter);
        if (!hasTag && !hay.includes(almanaxTagFilter.toLowerCase())) return false;
      }
      if (q) {
        const text = `${day.item_name} ${day.bonus_title} ${day.bonus_desc} ${(day.tags || []).join(' ')}`.toLowerCase();
        if (!text.includes(q)) return false;
      }
      return true;
    });
  }, [almanaxDays, almanaxRange, almanaxTagFilter, almanaxQuery]);

  const copyableDays = useMemo(() => {
    const base = todayAlmanax ? [todayAlmanax, ...filteredForecastDays] : filteredForecastDays;
    return base.slice(0, almanaxRange);
  }, [todayAlmanax, filteredForecastDays, almanaxRange]);

  useEffect(() => {
    if (almanaxDays.length > 0) {
      setAlmanaxTabTimedOut(false);
      return;
    }
    const timer = window.setTimeout(() => setAlmanaxTabTimedOut(true), 6000);
    return () => window.clearTimeout(timer);
  }, [almanaxDays.length]);

  const handleCopyTabList = () =>
    copyAlmanaxShoppingList({
      days: copyableDays,
      multiplier: almanaxMultiplier,
      rangeDays: almanaxRange,
      lang,
      t,
      showToast,
    });

  return (
    <div id="right-tab-almanax" className="flex flex-col gap-2.5">
      <div className="flex items-center justify-between gap-2">
        <span className="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
          {t('almanax_title_hdr', 'Offrandes Almanax')}
        </span>
        <div className="flex items-center gap-1 flex-wrap justify-end">
          <button
            id="btn-copy-almanax-tab-list"
            type="button"
            onClick={handleCopyTabList}
            disabled={copyableDays.length === 0}
            className="px-2 py-1 rounded text-[11px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--accent)] cursor-pointer disabled:opacity-45"
            title={t('almanax_copy_btn_title', 'Copier la liste de courses filtrée')}
          >
            {lang === 'en'
              ? `Copy ${almanaxRange}d`
              : lang === 'es'
                ? `Copiar ${almanaxRange}d`
                : `Copier ${almanaxRange}j`}
          </button>
          <button
            id="btn-refresh-almanax"
            type="button"
            onClick={() => loadAlmanaxData(true)}
            className="px-2 py-1 rounded text-[11px] bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
          >
            {t('btn_refresh_devices', 'Actualiser').replace(/^🔄\s*/, '')}
          </button>
          <button
            type="button"
            onClick={() => setAlmanaxDrawerOpen(true)}
            className="px-2 py-1 rounded text-[11px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer"
          >
            {t('open_drawer_btn', 'Ouvrir volet')}
          </button>
        </div>
      </div>

      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center bg-[var(--bg-inset)] border border-[var(--border-subtle)] rounded-md p-0.5">
          <button
            type="button"
            onClick={() => setAlmanaxMultiplier(1)}
            className={`px-2 py-0.5 rounded text-[11px] font-semibold cursor-pointer ${
              almanaxMultiplier === 1
                ? 'bg-[var(--bg-card)] text-[var(--accent)] border border-[var(--border-subtle)]'
                : 'text-[var(--text-muted)]'
            }`}
          >
            {t('almanax_1p', '1 Perso')}
          </button>
          <button
            type="button"
            onClick={() => setAlmanaxMultiplier(almanaxTeamScale === 1 ? 4 : almanaxTeamScale)}
            className={`px-2 py-0.5 rounded text-[11px] font-semibold cursor-pointer ${
              almanaxMultiplier > 1
                ? 'bg-[var(--bg-card)] text-[var(--accent)] border border-[var(--border-subtle)]'
                : 'text-[var(--text-muted)]'
            }`}
          >
            Team x{almanaxTeamScale === 1 ? 4 : almanaxTeamScale}
          </button>
        </div>
        <button
          type="button"
          onClick={() => checkAlmanaxForTeam(almanaxTeamScale)}
          className={`px-2 py-0.5 rounded text-[11px] font-medium border cursor-pointer ${
            allTeamAlmanaxDone
              ? 'bg-emerald-500/15 border-emerald-500/45 text-emerald-300'
              : 'bg-[var(--bg-card)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
          }`}
        >
          {allTeamAlmanaxDone ? t('almanax_done_btn', '✓ Fait') : t('almanax_mark_done', 'Fait ?')}
        </button>
      </div>

      {todayAlmanax ? (
        <button
          id="almanax-today-card"
          type="button"
          onClick={() => openAlmanaxDetailModal(todayAlmanax)}
          className="rounded-xl bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] p-3 text-left flex items-center gap-3 cursor-pointer"
        >
          <img
            id="almanax-today-img"
            src={todayAlmanax.item_icon_url}
            alt={todayAlmanax.item_name}
            className="w-11 h-11 rounded-lg bg-[var(--bg-inset)] p-1 object-contain border border-[var(--border-subtle)] shrink-0"
          />
          <div className="min-w-0 flex-1">
            <div className="flex items-center justify-between gap-1.5">
              <div className="text-[11px] font-semibold text-[var(--accent)] truncate">
                {formatAlmanaxDayLabel(todayAlmanax, lang, t('today_label', "Aujourd'hui"))} · {todayAlmanax.meryde_name}
              </div>
              {classifyAlmanaxBonus(todayAlmanax.bonus_title, todayAlmanax.bonus_desc) && (
                <span className="px-1.5 rounded text-[10.5px] font-semibold bg-emerald-500/15 border border-emerald-500/35 text-emerald-300 shrink-0">
                  {
                    classifyAlmanaxBonus(todayAlmanax.bonus_title, todayAlmanax.bonus_desc)
                      ?.badge
                  }
                </span>
              )}
            </div>
            <div className="text-[13px] font-semibold text-[var(--text-primary)] truncate">
              <span id="almanax-today-qty" className="tabular-nums">
                {todayAlmanax.item_quantity * almanaxMultiplier}x{' '}
              </span>
              <span id="almanax-today-item">{todayAlmanax.item_name}</span>
            </div>
            <div className="text-[11px] text-[var(--text-muted)] truncate mt-0.5">
              {todayAlmanax.bonus_title}
            </div>
          </div>
        </button>
      ) : (
        <div
          id="almanax-today-card"
          className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-4 text-center flex flex-col items-center gap-2 text-[12px] text-[var(--text-muted)]"
        >
          <img id="almanax-today-img" alt="" className="hidden" />
          <span id="almanax-today-qty" className="hidden" />
          <span id="almanax-today-item">
            {almanaxTabTimedOut
              ? t('almanax_offline_msg', 'Impossible de charger les offrandes Almanax (hors ligne ou site indisponible).')
              : t('almanax_loading_short', "Chargement de l'Almanax...")}
          </span>
          {almanaxTabTimedOut && (
            <button
              type="button"
              onClick={() => {
                setAlmanaxTabTimedOut(false);
                loadAlmanaxData(true);
              }}
              className="px-3 py-1 rounded-md text-[11.5px] font-semibold bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer"
            >
              {t('retry_btn', 'Réessayer')}
            </button>
          )}
        </div>
      )}

      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center bg-[var(--bg-inset)] border border-[var(--border-subtle)] rounded-md p-0.5">
          <button
            type="button"
            onClick={() => setAlmanaxRange(7)}
            className={`px-2 py-0.5 rounded text-[11px] font-semibold cursor-pointer ${
              almanaxRange === 7
                ? 'bg-[var(--bg-card)] text-[var(--accent)] border border-[var(--border-subtle)]'
                : 'text-[var(--text-muted)]'
            }`}
          >
            {t('almanax_range_7d', '7j')}
          </button>
          <button
            type="button"
            onClick={() => setAlmanaxRange(30)}
            className={`px-2 py-0.5 rounded text-[11px] font-semibold cursor-pointer ${
              almanaxRange === 30
                ? 'bg-[var(--bg-card)] text-[var(--accent)] border border-[var(--border-subtle)]'
                : 'text-[var(--text-muted)]'
            }`}
          >
            {t('almanax_range_30d', '30j')}
          </button>
        </div>
        <input
          id="almanax-tab-search"
          type="text"
          value={almanaxQuery}
          onChange={(e) => setAlmanaxQuery(e.target.value)}
          placeholder={t('almanax_filter_placeholder', 'Filtrer métier, bonus...')}
          className="flex-1 min-w-0 h-7 px-2 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[11.5px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)]"
        />
      </div>

      <div className="flex items-center gap-1 flex-wrap">
        {ALMANAX_FILTER_TAGS.map((tag) => (
          <button
            key={tag}
            type="button"
            onClick={() => setAlmanaxTagFilter(tag)}
            className={`px-1.5 py-0.5 rounded text-[10.5px] font-medium border cursor-pointer ${
              almanaxTagFilter === tag
                ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                : 'bg-[var(--bg-card)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
            }`}
          >
            {tag === 'Tous' ? t('almanax_filter_all', 'Tous') : tag}
          </button>
        ))}
      </div>

      <div id="almanax-forecast-container" className="flex flex-col gap-1.5">
        {filteredForecastDays.map((day) => {
          const highlight = classifyAlmanaxBonus(day.bonus_title, day.bonus_desc);
          return (
            <button
              key={day.date}
              type="button"
              onClick={() => openAlmanaxDetailModal(day)}
              className="rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] p-2 flex items-center gap-2.5 text-left cursor-pointer"
            >
              <img
                src={day.item_icon_url}
                alt={day.item_name}
                className="w-8 h-8 rounded bg-[var(--bg-inset)] p-0.5 object-contain shrink-0"
              />
              <div className="min-w-0 flex-1">
                <div className="flex items-center justify-between gap-1">
                  <span className="text-[12px] font-semibold text-[var(--text-primary)] truncate">
                    {day.item_quantity * almanaxMultiplier}x {day.item_name}
                  </span>
                  {highlight && (
                    <span className="px-1 rounded text-[9.5px] font-semibold bg-emerald-500/15 border border-emerald-500/35 text-emerald-300 shrink-0">
                      {highlight.badge}
                    </span>
                  )}
                </div>
                <div className="text-[11px] text-[var(--text-muted)] truncate">
                  {formatAlmanaxDayLabel(day, lang, day.date)} · {day.bonus_title}
                </div>
              </div>
            </button>
          );
        })}
      </div>
    </div>
  );
};
