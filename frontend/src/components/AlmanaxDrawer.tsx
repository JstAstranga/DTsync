import React from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync } from '../hooks/useDtsyncIpc';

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
  } = useDtsync();

  return (
    <>
      <div
        className={`almanax-drawer-backdrop ${isAlmanaxDrawerOpen ? 'open' : ''}`}
        onClick={() => setAlmanaxDrawerOpen(false)}
      />

      <aside
        id="almanax-slide-drawer"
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
              onClick={() => setAlmanaxMultiplier(4)}
              className={`px-3 py-1 rounded text-[12px] font-semibold cursor-pointer transition-colors ${
                almanaxMultiplier === 4
                  ? 'bg-[var(--bg-card)] text-[var(--accent)] border border-[var(--border-subtle)]'
                  : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
              }`}
            >
              Team x4
            </button>
          </div>

          <button
            type="button"
            onClick={() => loadAlmanaxData(true)}
            className="px-2.5 py-1 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            Actualiser
          </button>
        </div>

        {/* 8-Day Cards List */}
        <div className="flex-1 overflow-y-auto p-3.5 flex flex-col gap-2">
          {almanaxDays.length === 0 ? (
            <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-6 text-center text-[13px] text-[var(--text-secondary)]">
              {lang === 'en'
                ? 'Loading weekly offerings...'
                : lang === 'es'
                  ? 'Cargando ofrendas semanales...'
                  : 'Chargement des offrandes de la semaine...'}
            </div>
          ) : (
            almanaxDays.map((day, idx) => {
              const isToday = idx === 0 || day.day_offset === 0;
              const qty = day.item_quantity * almanaxMultiplier;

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
                      <span className="text-[11px] text-[var(--text-secondary)]">{day.meryde_name}</span>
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
