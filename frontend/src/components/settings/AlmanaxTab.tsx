import React, { useEffect, useMemo, useState } from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsync } from '../../hooks/useDtsyncIpc';
import { classifyAlmanaxBonus } from '../../types/dtsync';
import { IconCheck } from '../Icons';
import { sanitizeImageUrl } from '../../utils/storage';
import {
  ALMANAX_FILTER_TAGS,
  computeAlmanaxTeamScale,
  copyAlmanaxShoppingList,
  formatAlmanaxDayLabel,
  matchesAlmanaxFilter,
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
  const [retrySeq, setRetrySeq] = useState(0);
  const [almanaxRange, setAlmanaxRange] = useState<7 | 30>(30);
  const [almanaxTagFilter, setAlmanaxTagFilter] = useState<string>('Tous');
  const [almanaxQuery, setAlmanaxQuery] = useState('');

  const todayAlmanax = almanaxDays[0] ?? null;
  const todayChecked = Boolean(dailyPlanner.checks['almanax_1']);
  const { teamScale: almanaxTeamScale, allTeamChecked: allTeamAlmanaxDone } =
    computeAlmanaxTeamScale(multiDevices, accountsDetected, teams, activeTeamId, dailyPlanner);
  const isAlmanaxDone = allTeamAlmanaxDone || todayChecked;

  const filteredForecastDays = useMemo(
    () =>
      almanaxDays
        .slice(1, 1 + almanaxRange)
        .filter((day) => matchesAlmanaxFilter(day, almanaxTagFilter, almanaxQuery)),
    [almanaxDays, almanaxRange, almanaxTagFilter, almanaxQuery],
  );

  const copyableDays = useMemo(() => {
    const todayMatches =
      todayAlmanax && matchesAlmanaxFilter(todayAlmanax, almanaxTagFilter, almanaxQuery);
    const hasFilter = almanaxTagFilter !== 'Tous' || almanaxQuery.trim().length > 0;
    const base = todayMatches ? [todayAlmanax, ...filteredForecastDays] : filteredForecastDays;
    return hasFilter ? base : base.slice(0, almanaxRange);
  }, [todayAlmanax, filteredForecastDays, almanaxRange, almanaxTagFilter, almanaxQuery]);

  useEffect(() => {
    if (almanaxDays.length > 0) {
      setAlmanaxTabTimedOut(false);
      return;
    }
    setAlmanaxTabTimedOut(false);
    const timer = window.setTimeout(() => setAlmanaxTabTimedOut(true), 6000);
    return () => window.clearTimeout(timer);
  }, [almanaxDays.length, retrySeq]);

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
    <div
      id="right-tab-almanax"
      role="tabpanel"
      aria-labelledby="tab-btn-almanax"
      className="flex flex-col gap-3"
    >
      <div className="flex items-center justify-between gap-2">
        <span className="text-[12px] font-medium text-[var(--text-muted)]">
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
            {t('btn_refresh_devices', 'Actualiser')}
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
            className={`min-h-[24px] px-2 py-0.5 rounded text-[11px] font-semibold cursor-pointer ${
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
            className={`min-h-[24px] px-2 py-0.5 rounded text-[11px] font-semibold cursor-pointer ${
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
          className={`min-h-[24px] px-2 py-0.5 rounded text-[11px] font-medium border cursor-pointer inline-flex items-center gap-1 ${
            isAlmanaxDone
              ? 'bg-[var(--status-ok-bg)] border-[var(--status-ok-border)] text-[var(--status-ok)]'
              : 'bg-[var(--bg-card)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
          }`}
        >
          {isAlmanaxDone ? (
            <>
              <IconCheck size={11} />
              <span>{t('almanax_done_btn', 'Fait')}</span>
            </>
          ) : (
            t('almanax_mark_done', 'Fait ?')
          )}
        </button>
      </div>

      {todayAlmanax ? (
        <button
          id="almanax-today-card"
          type="button"
          onClick={() => openAlmanaxDetailModal(todayAlmanax)}
          className="rounded-xl bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] p-3 text-left flex items-center gap-3 cursor-pointer"
        >
          {(() => {
            const safeTodayImg = sanitizeImageUrl(todayAlmanax.item_icon_url);
            return safeTodayImg ? (
              <img
                id="almanax-today-img"
                src={safeTodayImg}
                alt={todayAlmanax.item_name}
                onError={(e) => {
                  e.currentTarget.style.display = 'none';
                }}
                className="w-11 h-11 rounded-lg bg-[var(--bg-inset)] p-1 object-contain border border-[var(--border-subtle)] shrink-0"
              />
            ) : (
              <>
                <img id="almanax-today-img" alt="" className="hidden" />
                <span
                  className="w-11 h-11 rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] shrink-0"
                  aria-hidden="true"
                />
              </>
            );
          })()}
          <div className="min-w-0 flex-1">
            <div className="flex items-center justify-between gap-1.5">
              <div className="text-[11px] font-semibold text-[var(--accent)] truncate">
                {formatAlmanaxDayLabel(todayAlmanax, lang, t('today_label', "Aujourd'hui"))} · {todayAlmanax.meryde_name}
              </div>
              {classifyAlmanaxBonus(todayAlmanax.bonus_title, todayAlmanax.bonus_desc) && (
                <span className="px-1.5 rounded text-[10.5px] font-semibold bg-[var(--status-ok-bg)] border border-[var(--status-ok-border)] text-[var(--status-ok)] shrink-0">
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
                setRetrySeq((n) => n + 1);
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
            className={`min-h-[24px] px-2 py-0.5 rounded text-[11px] font-semibold cursor-pointer ${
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
            className={`min-h-[24px] px-2 py-0.5 rounded text-[11px] font-semibold cursor-pointer ${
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

      <div id="almanax-forecast-container" className="flex flex-col gap-2">
        {almanaxDays.length > 0 && filteredForecastDays.length === 0 ? (
          <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-4 flex flex-col items-center gap-2 text-center">
            <span className="text-[12px] text-[var(--text-muted)]">
              {t('almanax_empty_filter', 'Aucune offrande ne correspond à ce filtre.')}
            </span>
            <button
              type="button"
              onClick={() => {
                setAlmanaxTagFilter('Tous');
                setAlmanaxQuery('');
              }}
              className="min-h-[28px] px-3 py-1 rounded text-[12px] font-medium bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--accent)] cursor-pointer"
            >
              {t('almanax_reset_filters', 'Réinitialiser les filtres')}
            </button>
          </div>
        ) : (
          filteredForecastDays.map((day) => {
            const highlight = classifyAlmanaxBonus(day.bonus_title, day.bonus_desc);
            const safeImg = sanitizeImageUrl(day.item_icon_url);
            return (
              <button
                key={day.date}
                type="button"
                onClick={() => openAlmanaxDetailModal(day)}
                className="rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] p-2 flex items-center gap-2.5 text-left cursor-pointer"
              >
                {safeImg ? (
                  <img
                    src={safeImg}
                    alt={day.item_name}
                    onError={(e) => {
                      e.currentTarget.style.display = 'none';
                    }}
                    className="w-8 h-8 rounded bg-[var(--bg-inset)] p-0.5 object-contain shrink-0"
                  />
                ) : (
                  <span className="w-8 h-8 rounded bg-[var(--bg-inset)] shrink-0" aria-hidden="true" />
                )}
                <div className="min-w-0 flex-1">
                  <div className="flex items-center justify-between gap-1">
                    <span className="text-[12px] font-medium text-[var(--text-primary)] truncate tabular-nums">
                      {day.item_quantity * almanaxMultiplier}x {day.item_name}
                    </span>
                    {highlight && (
                      <span className="px-1.5 py-0.5 rounded text-[11px] font-medium bg-[var(--accent-muted)] border border-[var(--accent-border)] text-[var(--accent)] shrink-0">
                        {highlight.badge}
                      </span>
                    )}
                  </div>
                  <div className="text-[12px] text-[var(--text-muted)] truncate">
                    {formatAlmanaxDayLabel(day, lang, day.date)} · {day.bonus_title}
                  </div>
                </div>
              </button>
            );
          })
        )}
      </div>
    </div>
  );
};
