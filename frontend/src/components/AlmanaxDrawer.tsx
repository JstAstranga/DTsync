import React, { useEffect, useMemo, useState } from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync } from '../hooks/useDtsyncIpc';
import { IconCheck, IconX } from './Icons';
import { sanitizeImageUrl } from '../utils/storage';
import { classifyAlmanaxBonus } from '../types/dtsync';
import {
  ALMANAX_FILTER_TAGS,
  computeAlmanaxTeamScale,
  copyAlmanaxShoppingList,
  formatAlmanaxDayLabel,
  matchesAlmanaxFilter,
} from '../utils/almanax';

export const AlmanaxDrawer: React.FC = () => {
  const { lang, t } = useI18n();
  const {
    isAlmanaxDrawerOpen,
    setAlmanaxDrawerOpen,
    almanaxMultiplier,
    setAlmanaxMultiplier,
    almanaxDays,
    loadAlmanaxData,
    openAlmanaxDetailModal,
    activeModal,
    multiDevices,
    accountsDetected,
    teams,
    activeTeamId,
    dailyPlanner,
    checkAlmanaxForTeam,
    showToast,
  } = useDtsync();

  const [almanaxTimedOut, setAlmanaxTimedOut] = useState(false);
  const [retrySeq, setRetrySeq] = useState(0);
  const [horizonDays, setHorizonDays] = useState<7 | 30>(30);
  const [selectedTag, setSelectedTag] = useState<string>('Tous');
  const [searchText, setSearchText] = useState<string>('');
  const activeModalRef = React.useRef(activeModal);
  activeModalRef.current = activeModal;

  const filteredDays = useMemo(
    () =>
      almanaxDays
        .slice(0, horizonDays)
        .filter((day) => matchesAlmanaxFilter(day, selectedTag, searchText)),
    [almanaxDays, horizonDays, selectedTag, searchText],
  );

  useEffect(() => {
    if (!isAlmanaxDrawerOpen) return;
    const prevFocused = document.activeElement as HTMLElement | null;
    const getFocusable = (panel: HTMLElement) =>
      Array.from(
        panel.querySelectorAll<HTMLElement>(
          'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
        ),
      );
    const rafId = window.requestAnimationFrame(() => {
      const panel = document.getElementById('almanax-slide-drawer');
      if (!panel) return;
      const list = getFocusable(panel);
      if (list.length > 0 && !panel.contains(document.activeElement)) {
        list[0].focus();
      }
    });
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== 'Tab' || activeModalRef.current !== null) return;
      const panel = document.getElementById('almanax-slide-drawer');
      if (!panel) return;
      const list = getFocusable(panel);
      if (list.length === 0) return;
      const first = list[0];
      const last = list[list.length - 1];
      const active = document.activeElement as HTMLElement | null;
      if (e.shiftKey) {
        if (!active || active === first || !panel.contains(active)) {
          e.preventDefault();
          last.focus();
        }
      } else if (!active || active === last || !panel.contains(active)) {
        e.preventDefault();
        first.focus();
      }
    };
    window.addEventListener('keydown', onKeyDown, true);
    return () => {
      window.cancelAnimationFrame(rafId);
      window.removeEventListener('keydown', onKeyDown, true);
      if (prevFocused && typeof prevFocused.focus === 'function') {
        prevFocused.focus();
      }
    };
  }, [isAlmanaxDrawerOpen]);

  const todayChecked = Boolean(dailyPlanner.checks['almanax_1']);

  const handleCopyShoppingList = () =>
    copyAlmanaxShoppingList({
      days: filteredDays,
      multiplier: almanaxMultiplier,
      rangeDays: horizonDays,
      lang,
      t,
      showToast,
    });

  useEffect(() => {
    if (!isAlmanaxDrawerOpen || almanaxDays.length > 0) {
      setAlmanaxTimedOut(false);
      return;
    }
    setAlmanaxTimedOut(false);
    const timer = window.setTimeout(() => setAlmanaxTimedOut(true), 6000);
    return () => window.clearTimeout(timer);
  }, [isAlmanaxDrawerOpen, almanaxDays.length, retrySeq]);

  const { teamScale, allTeamChecked } = computeAlmanaxTeamScale(
    multiDevices,
    accountsDetected,
    teams,
    activeTeamId,
    dailyPlanner,
  );

  return (
    <>
      <div
        className={`almanax-drawer-backdrop ${isAlmanaxDrawerOpen ? 'open' : ''}`}
        onClick={() => setAlmanaxDrawerOpen(false)}
      />

      <aside
        id="almanax-slide-drawer"
        role="dialog"
        aria-modal="true"
        className={`almanax-slide-drawer ${isAlmanaxDrawerOpen ? 'open' : ''}`}
        aria-label={t('almanax_drawer_title', 'Almanax & Offrandes')}
        aria-hidden={!isAlmanaxDrawerOpen}
        style={!isAlmanaxDrawerOpen ? { visibility: 'hidden' } : undefined}
      >
        {/* Drawer Header */}
        <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between gap-2 shrink-0">
          <div>
            <h2 className="text-[15px] font-semibold text-[var(--text-primary)]">
              {t('almanax_drawer_title', 'Almanax & Offrandes')}
            </h2>
            <p className="text-[12px] text-[var(--text-secondary)] mt-0.5">
              {t(
                'almanax_drawer_sub',
                'Cliquez sur un jour pour lire le bonus détaillé du Méryde',
              )}
            </p>
          </div>

          <button
            type="button"
            onClick={() => setAlmanaxDrawerOpen(false)}
            className="w-7 h-7 rounded-md bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] flex items-center justify-center cursor-pointer"
            aria-label={t('almanax_close_drawer', 'Fermer le tiroir Almanax')}
          >
            <IconX size={13} />
          </button>
        </div>

        {/* Multiplier Toggle ('1 Perso' vs 'Team x4') + Refresh */}
        <div className="px-4 py-2.5 border-b border-[var(--border-subtle)] bg-[var(--bg-inset)] flex items-center justify-between gap-2 shrink-0">
          <div className="flex items-center bg-[var(--bg-panel)] border border-[var(--border-subtle)] rounded-md p-0.5">
            <button
              type="button"
              onClick={() => setAlmanaxMultiplier(1)}
              className={`px-3 py-1 rounded text-[12px] font-semibold cursor-pointer transition-colors ${
                almanaxMultiplier === 1
                  ? 'bg-[var(--bg-card)] text-[var(--accent)] border border-[var(--border-subtle)]'
                  : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
              }`}
            >
              {t('almanax_1p', '1 Perso')}
            </button>
            <button
              type="button"
              onClick={() => setAlmanaxMultiplier(teamScale === 1 ? 4 : teamScale)}
              className={`px-3 py-1 rounded text-[12px] font-semibold cursor-pointer transition-colors ${
                almanaxMultiplier > 1
                  ? 'bg-[var(--bg-card)] text-[var(--accent)] border border-[var(--border-subtle)]'
                  : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
              }`}
            >
              Team x{teamScale === 1 ? 4 : teamScale}
            </button>
            <button
              id="btn-almanax-sync-team"
              type="button"
              onClick={() => setAlmanaxMultiplier(Math.max(1, teamScale))}
              className="px-2.5 py-1 rounded text-[11px] font-medium text-[var(--accent)] hover:bg-[var(--bg-card)] cursor-pointer transition-colors"
              title={`Synchroniser sur la taille de l'équipe active (${teamScale})`}
            >
              {t('almanax_sync_team', 'Sync Équipe')} (x{teamScale})
            </button>
          </div>

          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => checkAlmanaxForTeam(teamScale)}
              className={`px-2 py-1 rounded-md text-[11px] font-medium border cursor-pointer transition-colors inline-flex items-center gap-1 ${
                allTeamChecked || todayChecked
                  ? 'bg-[var(--status-ok-bg)] border-[var(--status-ok-border)] text-[var(--status-ok)]'
                  : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
              }`}
              title={`Cocher / décocher l'Almanax pour toute l'équipe (${teamScale} persos)`}
            >
              {allTeamChecked || todayChecked ? (
                <>
                  <IconCheck size={11} />
                  <span>{t('almanax_done_btn', 'Fait')}</span>
                </>
              ) : (
                t('almanax_mark_done', 'Fait ?')
              )}
            </button>

            <button
              id="btn-copy-almanax-list"
              type="button"
              onClick={handleCopyShoppingList}
              disabled={filteredDays.length === 0}
              className="px-2 py-1 rounded-md text-[11px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--accent)] cursor-pointer disabled:opacity-45"
              title={t('almanax_copy_list_title', 'Copier la liste des offrandes affichées')}
            >
              {lang === 'en' ? `Copy ${horizonDays}d` : lang === 'es' ? `Copiar ${horizonDays}d` : `Copier ${horizonDays}j`}
            </button>

            <button
              type="button"
              onClick={() => loadAlmanaxData(true)}
              className="px-2.5 py-1 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
            >
              {t('btn_refresh_devices', 'Actualiser')}
            </button>
          </div>
        </div>

        {/* 7j / 30j + Profession/Bonus Filters */}
        <div className="px-4 py-2 border-b border-[var(--border-subtle)] bg-[var(--bg-panel)] flex flex-col gap-2 shrink-0">
          <div className="flex items-center gap-2">
            <div className="flex items-center bg-[var(--bg-inset)] border border-[var(--border-subtle)] rounded-md p-0.5 shrink-0">
              <button
                id="btn-almanax-7d"
                type="button"
                onClick={() => setHorizonDays(7)}
                className={`px-2.5 py-0.5 rounded text-[11px] font-semibold cursor-pointer ${
                  horizonDays === 7
                    ? 'bg-[var(--bg-card)] text-[var(--accent)] border border-[var(--border-subtle)]'
                    : 'text-[var(--text-muted)]'
                }`}
              >
                {t('almanax_range_7d', '7j')}
              </button>
              <button
                id="btn-almanax-30d"
                type="button"
                onClick={() => setHorizonDays(30)}
                className={`px-2.5 py-0.5 rounded text-[11px] font-semibold cursor-pointer ${
                  horizonDays === 30
                    ? 'bg-[var(--bg-card)] text-[var(--accent)] border border-[var(--border-subtle)]'
                    : 'text-[var(--text-muted)]'
                }`}
              >
                {t('almanax_range_30d', '30j')}
              </button>
            </div>
            <input
              id="almanax-drawer-search"
              type="text"
              value={searchText}
              onChange={(e) => setSearchText(e.target.value)}
              placeholder={t('almanax_filter_placeholder', 'Filtrer métier, bonus ou ressource...')}
              className="flex-1 min-w-0 h-7 px-2.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[11.5px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)]"
            />
          </div>

          <div className="flex items-center gap-1 flex-wrap">
            {ALMANAX_FILTER_TAGS.map((tag) => (
              <button
                key={tag}
                type="button"
                onClick={() => setSelectedTag(tag)}
                className={`px-1.5 py-0.5 rounded text-[10.5px] font-medium border cursor-pointer ${
                  selectedTag === tag
                    ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                    : 'bg-[var(--bg-card)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
                }`}
              >
                {tag === 'Tous' ? t('almanax_filter_all', 'Tous') : tag}
              </button>
            ))}
          </div>
        </div>

        {/* 30-Day Cards List */}
        <div className="flex-1 overflow-y-auto p-3.5 flex flex-col gap-2">
          {almanaxDays.length === 0 ? (
            <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-6 text-center flex flex-col items-center gap-3 text-[13px] text-[var(--text-secondary)]">
              <span>
                {almanaxTimedOut
                  ? lang === 'en'
                    ? 'Unable to load Almanax offerings right now (offline or site unreachable).'
                    : lang === 'es'
                      ? 'No se pudieron cargar las ofrendas (sin conexión o sitio inaccesible).'
                      : 'Impossible de charger les offrandes Almanax (hors ligne ou site indisponible).'
                  : lang === 'en'
                    ? 'Loading offerings...'
                    : lang === 'es'
                      ? 'Cargando ofrendas...'
                      : 'Chargement des offrandes...'}
              </span>
              {almanaxTimedOut && (
                <button
                  type="button"
                  onClick={() => {
                    setAlmanaxTimedOut(false);
                    setRetrySeq((n) => n + 1);
                    loadAlmanaxData(true);
                  }}
                  className="px-3 py-1.5 rounded-md text-[12px] font-semibold bg-[var(--cta-bg)] text-[var(--cta-text)] cursor-pointer"
                >
                  {lang === 'en' ? 'Retry' : lang === 'es' ? 'Reintentar' : 'Réessayer'}
                </button>
              )}
            </div>
          ) : filteredDays.length === 0 ? (
            <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-6 text-center flex flex-col items-center gap-3">
              <span className="text-[13px] text-[var(--text-muted)]">
                {t('almanax_empty_filter', 'Aucune offrande ne correspond à ce filtre.')}
              </span>
              <button
                type="button"
                onClick={() => {
                  setSelectedTag('Tous');
                  setSearchText('');
                }}
                className="min-h-[32px] px-3 py-1.5 rounded-md text-[12px] font-medium bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--accent)] cursor-pointer"
              >
                {t('almanax_reset_filters', 'Réinitialiser les filtres')}
              </button>
            </div>
          ) : (
            filteredDays.map((day, idx) => {
              const isToday = day.day_offset === 0 || (idx === 0 && selectedTag === 'Tous' && !searchText);
              const qty = day.item_quantity * almanaxMultiplier;
              const highlight = classifyAlmanaxBonus(day.bonus_title, day.bonus_desc);
              const safeImg = sanitizeImageUrl(day.item_icon_url);

              return (
                <button
                  key={`${day.date}-${idx}`}
                  type="button"
                  onClick={() => openAlmanaxDetailModal(day)}
                  className={`rounded-xl p-3 border text-left flex items-center gap-3 cursor-pointer transition-colors ${
                    isToday
                      ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
                      : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)]'
                  }`}
                >
                  {safeImg ? (
                    <img
                      src={safeImg}
                      alt={day.item_name}
                      onError={(e) => {
                        e.currentTarget.style.display = 'none';
                      }}
                      className="w-11 h-11 rounded-lg bg-[var(--bg-inset)] p-1 object-contain border border-[var(--border-subtle)] shrink-0"
                    />
                  ) : (
                    <span
                      className="w-11 h-11 rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] shrink-0"
                      aria-hidden="true"
                    />
                  )}
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center justify-between gap-2">
                      <span
                        className={`text-[12px] font-medium ${
                          isToday ? 'text-[var(--accent)]' : 'text-[var(--text-muted)]'
                        }`}
                      >
                        {formatAlmanaxDayLabel(day, lang, day.date)}
                      </span>
                      <div className="flex items-center gap-1.5 shrink-0">
                        {highlight && (
                          <span className="px-1.5 py-0.5 rounded text-[11px] font-medium bg-[var(--accent-muted)] border border-[var(--accent-border)] text-[var(--accent)]">
                            {highlight.badge}
                          </span>
                        )}
                        <span className="text-[12px] text-[var(--text-secondary)]">
                          {day.meryde_name}
                        </span>
                      </div>
                    </div>

                    <div className="text-[14px] font-medium text-[var(--text-primary)] truncate mt-0.5">
                      <span className="text-[var(--accent)] tabular-nums">{qty}x</span>{' '}
                      {day.item_name}
                    </div>

                    <div className="text-[12px] text-[var(--text-secondary)] truncate mt-0.5">
                      {day.bonus_title}
                    </div>
                  </div>
                </button>
              );
            })
          )}
        </div>
      </aside>
    </>
  );
};
