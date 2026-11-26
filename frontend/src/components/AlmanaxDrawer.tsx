import React, { useEffect, useState } from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync } from '../hooks/useDtsyncIpc';
import { classifyAlmanaxBonus } from '../types/dtsync';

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
    multiDevices,
    accountsDetected,
    teams,
    activeTeamId,
    dailyPlanner,
    checkAlmanaxForTeam,
    showToast,
  } = useDtsync();

  const [almanaxTimedOut, setAlmanaxTimedOut] = useState(false);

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
      if (e.key !== 'Tab') return;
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

  const handleCopyShoppingList = async () => {
    if (almanaxDays.length === 0) return;
    const header =
      lang === 'en'
        ? `Almanax Shopping List (x${almanaxMultiplier}):`
        : lang === 'es'
          ? `Lista de compras Almanax (x${almanaxMultiplier}):`
          : `Liste de courses Almanax (x${almanaxMultiplier}) :`;
    const lines = almanaxDays.slice(0, 7).map((d) => {
      const total = d.item_quantity * almanaxMultiplier;
      return `- ${d.day_label || d.date} : ${total}x ${d.item_name}`;
    });
    const text = [header, ...lines].join('\n');
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      const ta = document.createElement('textarea');
      ta.value = text;
      ta.style.position = 'fixed';
      ta.style.opacity = '0';
      document.body.appendChild(ta);
      ta.select();
      document.execCommand('copy');
      document.body.removeChild(ta);
    }
    showToast(
      lang === 'en'
        ? '7-day shopping list copied!'
        : lang === 'es'
          ? '¡Lista de 7 días copiada!'
          : 'Liste de courses 7 jours copiée !',
      'success',
    );
  };

  useEffect(() => {
    if (!isAlmanaxDrawerOpen || almanaxDays.length > 0) {
      setAlmanaxTimedOut(false);
      return;
    }
    const timer = window.setTimeout(() => setAlmanaxTimedOut(true), 6000);
    return () => window.clearTimeout(timer);
  }, [isAlmanaxDrawerOpen, almanaxDays.length]);

  const readyFleetCount =
    multiDevices.length > 0
      ? multiDevices
          .flatMap((d) => d.accounts || [])
          .filter((a) => a.state === 'Ready' || a.action_type === 'launch').length
      : accountsDetected.filter((a) => a.state === 'Ready' || a.action_type === 'launch').length;
  const activePresetTeam =
    activeTeamId && activeTeamId !== 'all' ? teams.find((item) => item.id === activeTeamId) : null;
  const teamScale = Math.max(
    1,
    (activePresetTeam ? activePresetTeam.members.length : readyFleetCount) || 4,
  );
  const allTeamChecked = Array.from({ length: teamScale }, (_, idx) =>
    Boolean(dailyPlanner.checks[`almanax_${idx + 1}`]),
  ).every(Boolean);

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
        aria-label={t('tab_almanax', '📜 Almanax')}
        aria-hidden={!isAlmanaxDrawerOpen}
        style={!isAlmanaxDrawerOpen ? { visibility: 'hidden' } : undefined}
      >
        {/* Drawer Header */}
        <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between gap-2 shrink-0">
          <div>
            <h2 className="text-[15px] font-semibold text-[var(--text-primary)]">
              Almanax &{' '}
              {lang === 'en' ? 'Offerings' : lang === 'es' ? 'Ofrendas' : 'Offrandes'}
            </h2>
            <p className="text-[12px] text-[var(--text-secondary)] mt-0.5">
              {lang === 'en'
                ? 'Click any day to read the full Meryde bonus'
                : lang === 'es'
                  ? 'Haga clic en un día para ver el bonus completo'
                  : 'Cliquez sur un jour pour lire le bonus détaillé du Méryde'}
            </p>
          </div>

          <button
            type="button"
            onClick={() => setAlmanaxDrawerOpen(false)}
            className="w-7 h-7 rounded-md bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
            aria-label="Fermer le tiroir Almanax"
          >
            ✕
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
          </div>

          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => checkAlmanaxForTeam(teamScale)}
              className={`px-2 py-1 rounded-md text-[11px] font-medium border cursor-pointer transition-colors ${
                allTeamChecked || todayChecked
                  ? 'bg-emerald-500/15 border-emerald-500/45 text-emerald-300'
                  : 'bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
              }`}
              title={`Cocher / décocher l'Almanax pour toute l'équipe (${teamScale} persos)`}
            >
              {allTeamChecked
                ? t('almanax_done_btn', '✓ Fait')
                : t('almanax_mark_done', 'Fait ?')}
            </button>

            <button
              id="btn-copy-almanax-list"
              type="button"
              onClick={handleCopyShoppingList}
              disabled={almanaxDays.length === 0}
              className="px-2 py-1 rounded-md text-[11px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--accent)] cursor-pointer disabled:opacity-45"
              title="Copier la liste des offrandes sur 7 jours"
            >
              {lang === 'en' ? 'Copy 7d' : lang === 'es' ? 'Copiar 7d' : 'Copier 7j'}
            </button>

            <button
              type="button"
              onClick={() => loadAlmanaxData(true)}
              className="px-2.5 py-1 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
            >
              Actualiser
            </button>
          </div>
        </div>

        {/* 8-Day Cards List */}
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
                    ? 'Loading weekly offerings...'
                    : lang === 'es'
                      ? 'Cargando ofrendas semanales...'
                      : 'Chargement des offrandes de la semaine...'}
              </span>
              {almanaxTimedOut && (
                <button
                  type="button"
                  onClick={() => {
                    setAlmanaxTimedOut(false);
                    loadAlmanaxData(true);
                  }}
                  className="px-3 py-1.5 rounded-md text-[12px] font-semibold bg-[var(--cta-bg)] text-[var(--cta-text)] cursor-pointer"
                >
                  {lang === 'en' ? 'Retry' : lang === 'es' ? 'Reintentar' : 'Réessayer'}
                </button>
              )}
            </div>
          ) : (
            almanaxDays.map((day, idx) => {
              const isToday = idx === 0 || day.day_offset === 0;
              const qty = day.item_quantity * almanaxMultiplier;
              const highlight = classifyAlmanaxBonus(day.bonus_title, day.bonus_desc);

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
                  <img
                    src={day.item_icon_url}
                    alt={day.item_name}
                    className="w-11 h-11 rounded-lg bg-[var(--bg-inset)] p-1 object-contain border border-[var(--border-subtle)] shrink-0"
                  />
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center justify-between gap-2">
                      <span
                        className={`text-[11.5px] font-semibold uppercase tracking-wide ${
                          isToday ? 'text-[var(--accent)]' : 'text-[var(--text-muted)]'
                        }`}
                      >
                        {day.day_label || day.date}
                      </span>
                      <div className="flex items-center gap-1.5 shrink-0">
                        {highlight && (
                          <span className="px-1.5 py-0.2 rounded text-[10px] font-semibold bg-emerald-500/15 border border-emerald-500/35 text-emerald-300">
                            {highlight.badge}
                          </span>
                        )}
                        <span className="text-[11px] text-[var(--text-secondary)]">
                          {day.meryde_name}
                        </span>
                      </div>
                    </div>

                    <div className="text-[13.5px] font-semibold text-[var(--text-primary)] truncate mt-0.5">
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
