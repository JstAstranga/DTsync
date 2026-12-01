import React from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsync } from '../../hooks/useDtsyncIpc';
import { IconCopy, IconDownload, IconX } from '../Icons';
import { formatAlmanaxDayLabel } from '../../utils/almanax';

export const InfoModals: React.FC = () => {
  const { lang, t } = useI18n();
  const {
    activeModal,
    closeModal,
    selectedAlmanaxDay,
    almanaxMultiplier,
    diagnosticReport,
    isRunningDiagnostic,
    runHardwareDiagnostic,
    cycleHotkey,
    slotHotkeys,
    showToast,
  } = useDtsync();

  const formatDiagText = (): string => {
    if (!diagnosticReport) return '';
    const header = `DTSync Diagnostic (${diagnosticReport.level.toUpperCase()}) - ${diagnosticReport.summary}`;
    const lines = diagnosticReport.checks.map(
      (c) => `[${c.status.toUpperCase()}] ${c.label}: ${c.detail}`,
    );
    return [header, ...lines].join('\n');
  };

  const handleCopyDiag = async () => {
    const txt = formatDiagText();
    if (!txt) return;
    try {
      await navigator.clipboard.writeText(txt);
    } catch {
      const ta = document.createElement('textarea');
      ta.value = txt;
      ta.style.position = 'fixed';
      ta.style.opacity = '0';
      document.body.appendChild(ta);
      ta.select();
      document.execCommand('copy');
      document.body.removeChild(ta);
    }
    showToast(
      t('toast_diag_copied', 'Rapport de diagnostic copié dans le presse-papiers'),
      'success',
    );
  };

  const handleExportDiag = () => {
    const txt = formatDiagText();
    if (!txt) return;
    const blob = new Blob([txt], { type: 'text/plain;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `dtsync-diagnostic-${new Date().toISOString().slice(0, 10)}.txt`;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
  };

  return (
    <>
      {activeModal === 'fairplay' && (
        <div className="modal-backdrop" onClick={closeModal}>
          <div
            id="fairplay-modal"
            role="dialog"
            aria-modal="true"
            aria-labelledby="fairplay-modal-title"
            className="modal-panel max-w-lg"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between">
              <div>
                <h3 id="fairplay-modal-title" className="text-[15.5px] font-semibold text-[var(--text-primary)]">
                  {t('fairplay_title', 'Charte Fair-Play & Conformité Ankama')}
                </h3>
                <p className="text-[12.5px] text-[var(--text-secondary)] mt-0.5">{t('fairplay_sub')}</p>
              </div>
              <button
                type="button"
                onClick={closeModal}
                aria-label={t('close_label', 'Fermer')}
                className="w-7 h-7 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] flex items-center justify-center cursor-pointer"
              >
                <IconX size={13} />
              </button>
            </div>
            <div className="modal-body-content p-4 flex flex-col gap-2.5 text-[13px] text-[var(--text-secondary)] leading-relaxed">
              <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--accent-border)] p-3.5">
                <div className="text-[13.5px] font-semibold text-[var(--accent)] mb-1">
                  {t('fairplay_p1_title', '1. Matériel 100% Réel (Zéro Émulation)')}
                </div>
                <p className="text-[var(--text-secondary)]">{t('fairplay_p1_desc')}</p>
              </div>
              <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3.5">
                <div className="text-[13.5px] font-semibold text-[var(--text-primary)] mb-1">
                  {t('fairplay_p2_title', "2. Règle d'Or : 1 Clic = 1 Action Humaine")}
                </div>
                <p className="text-[var(--text-secondary)]">{t('fairplay_p2_desc')}</p>
              </div>
              <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3.5">
                <div className="text-[13.5px] font-semibold text-[var(--text-primary)] mb-1">
                  {t('fairplay_p3_title')}
                </div>
                <p className="text-[var(--text-secondary)]">{t('fairplay_p3_desc')}</p>
              </div>
              <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3.5">
                <div className="text-[13.5px] font-semibold text-[var(--text-primary)] mb-1">
                  {t('fairplay_p4_title')}
                </div>
                <p className="text-[var(--text-secondary)]">{t('fairplay_p4_desc')}</p>
              </div>
            </div>
            <div className="px-4 py-2.5 border-t border-[var(--border-subtle)] flex justify-end">
              <button
                type="button"
                onClick={closeModal}
                className="px-4 py-2 rounded-md text-[12.5px] font-semibold bg-[var(--cta-bg)] text-[var(--cta-text)] cursor-pointer"
              >
                {t('fairplay_close_btn', '✓ Compris & Fermer')}
              </button>
            </div>
          </div>
        </div>
      )}

      {activeModal === 'almanax-detail' && selectedAlmanaxDay && (
        <div className="modal-backdrop" onClick={closeModal}>
          <div
            id="almanax-detail-modal"
            role="dialog"
            aria-modal="true"
            aria-labelledby="almanax-detail-modal-title"
            className="modal-panel max-w-md"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between">
              <h3 id="almanax-detail-modal-title" className="text-[15.5px] font-semibold text-[var(--text-primary)]">
                {formatAlmanaxDayLabel(selectedAlmanaxDay, lang, selectedAlmanaxDay.date)}
              </h3>
              <button
                type="button"
                onClick={closeModal}
                aria-label={t('close_label', 'Fermer')}
                className="w-7 h-7 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] flex items-center justify-center cursor-pointer"
              >
                <IconX size={13} />
              </button>
            </div>
            <div className="modal-body-content p-4 flex flex-col gap-3 text-[13px] leading-relaxed">
              <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3.5 flex items-center gap-3">
                <img
                  src={selectedAlmanaxDay.item_icon_url}
                  alt={selectedAlmanaxDay.item_name}
                  className="w-12 h-12 rounded-lg bg-[var(--bg-inset)] p-1 object-contain border border-[var(--border-subtle)]"
                />
                <div>
                  <div className="text-[14px] font-semibold text-[var(--text-primary)]">
                    <span className="text-[var(--accent)] tabular-nums">
                      {selectedAlmanaxDay.item_quantity * almanaxMultiplier}x
                    </span>{' '}
                    {selectedAlmanaxDay.item_name}
                  </div>
                  <div className="text-[12.5px] text-[var(--text-secondary)]">
                    Quête : {selectedAlmanaxDay.quest_name}
                  </div>
                </div>
              </div>

              <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3.5">
                <div className="text-[12px] font-semibold text-[var(--accent)] uppercase tracking-wide mb-1">
                  Bonus : {selectedAlmanaxDay.bonus_title}
                </div>
                <p className="text-[var(--text-primary)] leading-relaxed">
                  {selectedAlmanaxDay.bonus_desc}
                </p>
              </div>

              <div className="rounded-xl bg-[var(--bg-inset)] border border-[var(--border-subtle)] p-3.5">
                <div className="text-[12px] font-semibold text-[var(--text-primary)] mb-1">
                  Méryde : {selectedAlmanaxDay.meryde_name}
                </div>
                <p className="text-[var(--text-secondary)] leading-relaxed">
                  {selectedAlmanaxDay.meryde_desc}
                </p>
              </div>
            </div>
          </div>
        </div>
      )}

      {activeModal === 'diagnostic' && (
        <div className="modal-backdrop" onClick={closeModal}>
          <div
            id="diagnostic-modal"
            role="dialog"
            aria-modal="true"
            className="modal-panel max-w-lg"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between">
              <h3 className="text-[15px] font-semibold text-[var(--text-primary)]">
                {t('diag_title', 'Diagnostic Santé & Matériel')}
              </h3>
              <button
                type="button"
                onClick={closeModal}
                aria-label={t('close_label', 'Fermer')}
                className="w-7 h-7 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] flex items-center justify-center cursor-pointer"
              >
                <IconX size={13} />
              </button>
            </div>

            <div className="modal-body-content p-4 flex flex-col gap-3 text-[13px]">
              {isRunningDiagnostic && !diagnosticReport ? (
                <div className="py-6 text-center text-[var(--text-secondary)]">
                  {t('diag_loading', 'Analyse USB, température et état système en cours...')}
                </div>
              ) : diagnosticReport ? (
                <>
                  <div
                    className={`rounded-lg border p-3 text-[13px] font-medium ${
                      diagnosticReport.level === 'ok'
                        ? 'bg-emerald-500/10 border-emerald-500/35 text-emerald-300'
                        : diagnosticReport.level === 'warn'
                          ? 'bg-amber-500/10 border-amber-500/35 text-amber-300'
                          : 'bg-red-500/10 border-red-500/35 text-red-300'
                    }`}
                  >
                    {diagnosticReport.summary}
                  </div>

                  <div className="flex flex-col gap-2">
                    {diagnosticReport.checks.map((chk, idx) => (
                      <div
                        key={idx}
                        className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3 flex items-start justify-between gap-3"
                      >
                        <div className="min-w-0">
                          <div className="text-[13px] font-semibold text-[var(--text-primary)]">
                            {chk.label}
                          </div>
                          <div className="selectable-text text-[12px] text-[var(--text-secondary)] mt-0.5 leading-snug">
                            {chk.detail}
                          </div>
                        </div>
                        <span
                          className={`px-2 py-0.5 rounded text-[11px] font-semibold uppercase shrink-0 ${
                            chk.status === 'ok'
                              ? 'bg-emerald-500/15 text-emerald-300'
                              : chk.status === 'warn'
                                ? 'bg-amber-500/15 text-amber-300'
                                : 'bg-red-500/15 text-red-300'
                          }`}
                        >
                          {chk.status === 'ok'
                            ? t('diag_ok', 'OK')
                            : chk.status === 'warn'
                              ? t('diag_warn', 'À voir')
                              : t('diag_err', 'Erreur')}
                        </span>
                      </div>
                    ))}
                  </div>
                </>
              ) : null}
            </div>

            <div className="px-4 py-2.5 border-t border-[var(--border-subtle)] flex items-center justify-between gap-2 flex-wrap">
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={runHardwareDiagnostic}
                  className="px-3 py-1.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer"
                >
                  {t('diag_retest', "Relancer l'analyse")}
                </button>
                {diagnosticReport && (
                  <>
                    <button
                      id="btn-copy-diag-report"
                      type="button"
                      onClick={handleCopyDiag}
                      className="px-2.5 py-1.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center gap-1 cursor-pointer"
                    >
                      <IconCopy size={12} />
                      <span>{t('btn_diag_copy', 'Copier rapport')}</span>
                    </button>
                    <button
                      id="btn-export-diag-report"
                      type="button"
                      onClick={handleExportDiag}
                      className="px-2.5 py-1.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center gap-1 cursor-pointer"
                    >
                      <IconDownload size={12} />
                      <span>{t('btn_diag_export', 'Exporter (.txt)')}</span>
                    </button>
                  </>
                )}
              </div>
              <button
                type="button"
                onClick={closeModal}
                className="px-4 py-1.5 rounded-md text-[12px] font-semibold bg-[var(--cta-bg)] text-[var(--cta-text)] cursor-pointer"
              >
                {t('close_label', 'Fermer')}
              </button>
            </div>
          </div>
        </div>
      )}

      {activeModal === 'shortcuts' && (
        <div className="modal-backdrop" onClick={closeModal}>
          <div
            id="shortcuts-modal"
            role="dialog"
            aria-modal="true"
            aria-labelledby="shortcuts-modal-title"
            className="modal-panel max-w-md"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between">
              <h3 id="shortcuts-modal-title" className="text-[14.5px] font-semibold text-[var(--text-primary)]">
                {t('shortcuts_title', 'Raccourcis Clavier & Souris')}
              </h3>
              <button
                type="button"
                onClick={closeModal}
                aria-label={t('close_label', 'Fermer')}
                className="w-7 h-7 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] flex items-center justify-center cursor-pointer"
              >
                <IconX size={13} />
              </button>
            </div>
            <div className="modal-body-content p-4 flex flex-col gap-2 text-[12px]">
              {[
                { key: cycleHotkey, desc: t('shortcuts_cycle_desc', 'Compte suivant (Shift + touche = précédent)') },
                {
                  key: `${slotHotkeys[1] || 'F1'} .. ${slotHotkeys[8] || 'F8'}`,
                  desc: t('shortcuts_slots_desc', 'Focus direct sur les comptes 1 à 8'),
                },
                {
                  key: t('shortcuts_mouse_key', 'Boutons latéraux souris'),
                  desc: t('shortcuts_mouse_desc', 'Défiler vers compte suivant / précédent'),
                },
                {
                  key: 'Alt + O',
                  desc: t('shortcuts_screen_desc', 'Allumer / Éteindre la dalle physique tablette'),
                },
                {
                  key: 'Ctrl + Shift + P',
                  desc: t('shortcuts_pip_desc', 'Épingler / réduire la fenêtre active en PiP'),
                },
                {
                  key: 'Ctrl + Shift + S',
                  desc: t('shortcuts_clip_png_desc', 'Copier une capture PNG dans le presse-papier'),
                },
                {
                  key: 'Ctrl + Shift + G',
                  desc: t('shortcuts_grid_focus_desc', 'Alterner Grille équilibrée / Focus'),
                },
                {
                  key: 'Ctrl + Shift + M',
                  desc: t('shortcuts_mute_desc', 'Couper / rétablir le son tablette'),
                },
                {
                  key: 'Ctrl + Shift + H',
                  desc: t('shortcuts_hud_desc', 'Basculer le Mini-HUD compact'),
                },
                { key: '?', desc: t('shortcuts_help_desc', 'Ouvrir / fermer cet aide-mémoire') },
                {
                  key: 'Escape',
                  desc: t('shortcuts_esc_desc', 'Fermer la fenêtre ou le tiroir ouvert'),
                },
              ].map((row) => (
                <div
                  key={row.desc}
                  className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] px-3 py-2 flex items-center justify-between gap-3"
                >
                  <span className="text-[var(--text-secondary)]">{row.desc}</span>
                  <kbd className="px-2 py-0.5 rounded bg-[var(--bg-inset)] border border-[var(--border-strong)] font-mono text-[11px] font-semibold text-[var(--accent)] shrink-0">
                    {row.key}
                  </kbd>
                </div>
              ))}
            </div>
          </div>
        </div>
      )}
    </>
  );
};
