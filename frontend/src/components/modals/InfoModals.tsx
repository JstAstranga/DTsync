import React, { useEffect, useState } from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsync } from '../../hooks/useDtsyncIpc';
import { IconAlertTriangle, IconCheck, IconCopy, IconDownload, IconRefresh, IconX } from '../Icons';
import { copyTextToClipboard } from '../../utils/clipboard';
import { formatAlmanaxDayLabel } from '../../utils/almanax';
import { buildEffectiveDevices, downloadTextFile, sortAccountsByOrder } from '../../utils/devices';
import { postIpcAction, sanitizeImageUrl } from '../../utils/storage';
import {
  getClassSwatchStyle,
  resolveAccountAlias,
  resolveAccountClass,
  type MultiDeviceItem,
} from '../../types/dtsync';

export interface InfoModalsProps {
  effectiveDevices?: MultiDeviceItem[];
  accountAliases?: Record<string, string>;
  accountClasses?: Record<string, string>;
  accountOrder?: number[];
  onCustomizeHotkeys?: () => void;
}

export const InfoModals: React.FC<InfoModalsProps> = ({
  effectiveDevices: propDevices,
  accountAliases: propAliases,
  accountClasses: propClasses,
  accountOrder: propOrder,
  onCustomizeHotkeys,
}) => {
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
    multiDevices,
    deviceInfo,
    accountsDetected,
    accountAliases: ctxAliases,
    accountClasses: ctxClasses,
    accountOrder: ctxOrder,
    setActiveRightTab,
    setAlmanaxDrawerOpen,
    updateAvailable,
    updateCheckResult,
    updateProgress,
    isCheckingUpdate,
    checkForUpdate,
    downloadAppUpdate,
    installAppUpdate,
    runningAccounts,
    isMirrorActive,
    deviceMirrorStates,
    showToast,
  } = useDtsync();

  const [confirmCloseUpdateSessions, setConfirmCloseUpdateSessions] = useState(false);

  useEffect(() => {
    if (activeModal === 'update') {
      setConfirmCloseUpdateSessions(false);
    }
  }, [activeModal, updateProgress?.state]);

  const effectiveDevices =
    propDevices ?? buildEffectiveDevices(multiDevices, deviceInfo, accountsDetected);
  const accountAliases = propAliases ?? ctxAliases;
  const accountClasses = propClasses ?? ctxClasses;
  const accountOrder = propOrder ?? ctxOrder;

  const accountSlotRows = (() => {
    const rows: Array<{
      serial: string;
      uid: number;
      slotNum: number;
      keyLabel: string;
      alias: string;
      classMeta: ReturnType<typeof resolveAccountClass>;
      summary: string;
    }> = [];
    for (const dev of effectiveDevices) {
      if (dev.is_paused) continue;
      const ready = sortAccountsByOrder(
        (dev.accounts || []).filter((a) => a.state === 'Ready' || a.action_type === 'launch'),
        accountOrder,
      );
      for (const acc of ready) {
        if (rows.length >= 8) break;
        const slotNum = rows.length + 1;
        const keyLabel = slotHotkeys[slotNum] || `F${slotNum}`;
        const uid = acc.user_id ?? (acc.slot - 1) * 10;
        const cleanDefault = `${t('account_prefix', 'Compte')} ${acc.slot}`;
        const alias = resolveAccountAlias(
          accountAliases,
          dev.serial,
          uid,
          acc.display_name || cleanDefault,
        );
        const classMeta = resolveAccountClass(accountClasses, dev.serial, uid);
        const summary = classMeta
          ? `${keyLabel} · ${classMeta.name} · ${alias}`
          : `${keyLabel} · ${alias}`;
        rows.push({ serial: dev.serial, uid, slotNum, keyLabel, alias, classMeta, summary });
      }
      if (rows.length >= 8) break;
    }
    return rows;
  })();

  const hasActiveSession =
    Object.values(runningAccounts).some(Boolean) ||
    isMirrorActive ||
    Object.values(deviceMirrorStates).some(Boolean);
  const hasVerifiedUpdateAssets = Boolean(
    updateAvailable?.download_url && updateAvailable?.sha256_url,
  );

  const handleDefaultCustomizeHotkeys = () => {
    if (onCustomizeHotkeys) {
      onCustomizeHotkeys();
      return;
    }
    closeModal();
    setAlmanaxDrawerOpen(false);
    setActiveRightTab('maintenance');
    window.requestAnimationFrame(() => {
      const section = document.getElementById('slots-direct-section');
      if (section && typeof section.scrollIntoView === 'function') {
        section.scrollIntoView({ behavior: 'smooth', block: 'center' });
      }
      (document.getElementById('btn-rebind-cycle') || document.getElementById('slot-card-1'))?.focus();
    });
  };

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
    await copyTextToClipboard(txt);
    showToast(
      t('toast_diag_copied', 'Rapport de diagnostic copié dans le presse-papiers'),
      'success',
    );
  };

  const handleExportDiag = () => {
    const txt = formatDiagText();
    if (!txt) return;
    downloadTextFile(`dtsync-diagnostic-${new Date().toISOString().slice(0, 10)}.txt`, txt);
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
                {t('fairplay_close_btn', 'Compris et fermer')}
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
                {(() => {
                  const safeIcon = sanitizeImageUrl(selectedAlmanaxDay.item_icon_url);
                  return safeIcon ? (
                    <img
                      src={safeIcon}
                      alt={selectedAlmanaxDay.item_name}
                      onError={(e) => {
                        e.currentTarget.style.display = 'none';
                      }}
                      className="w-12 h-12 rounded-lg bg-[var(--bg-inset)] p-1 object-contain border border-[var(--border-subtle)]"
                    />
                  ) : (
                    <span
                      className="w-12 h-12 rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] shrink-0"
                      aria-hidden="true"
                    />
                  );
                })()}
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
                <div className="text-[12px] font-semibold text-[var(--accent)] mb-1">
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
            aria-labelledby="diagnostic-modal-title"
            className="modal-panel max-w-lg"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between">
              <h3 id="diagnostic-modal-title" className="text-[15px] font-semibold text-[var(--text-primary)]">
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
                        ? 'bg-[var(--status-ok-bg)] border-[var(--status-ok-border)] text-[var(--status-ok)]'
                        : diagnosticReport.level === 'warn'
                          ? 'bg-[var(--status-warn-bg)] border-[var(--status-warn-border)] text-[var(--status-warn)]'
                          : 'bg-[var(--status-err-bg)] border-[var(--status-err-border)] text-[var(--status-err)]'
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
                              ? 'bg-[var(--status-ok-bg)] text-[var(--status-ok)]'
                              : chk.status === 'warn'
                                ? 'bg-[var(--status-warn-bg)] text-[var(--status-warn)]'
                                : 'bg-[var(--status-err-bg)] text-[var(--status-err)]'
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
                  disabled={isRunningDiagnostic}
                  onClick={runHardwareDiagnostic}
                  className="px-3 py-1.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] disabled:opacity-55 disabled:cursor-wait cursor-pointer"
                >
                  {isRunningDiagnostic
                    ? t('usb_testing', 'Test...')
                    : t('diag_retest', "Relancer l'analyse")}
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
              <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] px-3 py-2 flex items-center justify-between gap-3">
                <span className="text-[var(--text-secondary)]">
                  {t('shortcuts_cycle_desc', 'Compte suivant (Shift + touche = précédent)')}
                </span>
                <kbd className="px-2 py-0.5 rounded bg-[var(--bg-inset)] border border-[var(--border-strong)] font-mono text-[11px] font-semibold text-[var(--accent)] shrink-0">
                  {cycleHotkey}
                </kbd>
              </div>

              {accountSlotRows.length > 0 ? (
                accountSlotRows.map((item) => (
                  <div
                    key={`${item.serial}-${item.uid}-${item.slotNum}`}
                    className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] px-3 py-2 flex items-center justify-between gap-3"
                  >
                    <div className="flex items-center gap-2 min-w-0">
                      {item.classMeta && (
                        <span
                          className="w-2.5 h-2.5 rounded-full shrink-0"
                          style={getClassSwatchStyle(item.classMeta)}
                        />
                      )}
                      <span className="text-[var(--text-primary)] font-medium truncate">
                        {item.summary}
                      </span>
                    </div>
                    <kbd className="px-2 py-0.5 rounded bg-[var(--bg-inset)] border border-[var(--border-strong)] font-mono text-[11px] font-semibold text-[var(--accent)] shrink-0">
                      {item.keyLabel}
                    </kbd>
                  </div>
                ))
              ) : (
                <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] px-3 py-2 flex items-center justify-between gap-3">
                  <div className="flex flex-col min-w-0">
                    <span className="text-[var(--text-secondary)]">
                      {t('shortcuts_slots_desc', 'Focus direct sur les comptes 1 à 8')}
                    </span>
                    <span className="text-[11px] text-[var(--text-muted)]">
                      {t('shortcuts_no_accounts_hint', 'Connectez un appareil pour voir vos noms de personnages ici.')}
                    </span>
                  </div>
                  <kbd className="px-2 py-0.5 rounded bg-[var(--bg-inset)] border border-[var(--border-strong)] font-mono text-[11px] font-semibold text-[var(--accent)] shrink-0">
                    {`${slotHotkeys[1] || 'F1'} .. ${slotHotkeys[8] || 'F8'}`}
                  </kbd>
                </div>
              )}

              {[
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
            <div className="px-4 py-2.5 border-t border-[var(--border-subtle)] flex items-center justify-between gap-2">
              <button
                id="btn-customize-hotkeys"
                type="button"
                onClick={handleDefaultCustomizeHotkeys}
                className="px-3 py-1.5 rounded-md text-[12px] font-semibold bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer"
              >
                {t('shortcuts_customize_btn', 'Personnaliser les touches')}
              </button>
              <button
                type="button"
                onClick={closeModal}
                className="px-3.5 py-1.5 rounded-md text-[12px] font-semibold bg-[var(--cta-bg)] text-[var(--cta-text)] cursor-pointer"
              >
                {t('close_label', 'Fermer')}
              </button>
            </div>
          </div>
        </div>
      )}

      {activeModal === 'update' && (
        <div className="modal-backdrop" onClick={closeModal}>
          <div
            id="update-modal"
            role="dialog"
            aria-modal="true"
            aria-labelledby="update-modal-title"
            className="modal-panel max-w-md"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between">
              <h3 id="update-modal-title" className="text-[15px] font-semibold text-[var(--text-primary)]">
                {t('update_modal_title', 'Mise à jour DTSync')}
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

            <div className="modal-body-content p-4 flex flex-col gap-3 text-[12.5px]">
              {isCheckingUpdate && (
                <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3 flex items-center gap-2 text-[var(--text-secondary)]">
                  <IconRefresh size={14} className="animate-spin text-[var(--accent)]" />
                  <span>{t('update_checking', 'Vérification des mises à jour...')}</span>
                </div>
              )}

              {!isCheckingUpdate && updateCheckResult?.error && (
                <div className="rounded-lg bg-[var(--status-err-bg)] border border-[var(--status-err-border)] p-3 text-[var(--status-err)]">
                  <div className="font-semibold">{t('update_error_msg', 'Erreur lors de la mise à jour')}</div>
                  <div className="text-[11.5px] mt-0.5">{updateCheckResult.error}</div>
                </div>
              )}

              {!isCheckingUpdate && updateCheckResult?.up_to_date && !updateAvailable && !updateCheckResult.error && (
                <div className="rounded-lg bg-[var(--status-ok-bg)] border border-[var(--status-ok-border)] p-3 flex items-center gap-2 text-[var(--status-ok)] font-medium">
                  <IconCheck size={14} />
                  <span>{t('update_up_to_date', 'DTSync est à jour.')}</span>
                </div>
              )}

              {updateAvailable && (
                <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3 flex flex-col gap-2">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[13.5px] font-semibold text-[var(--text-primary)]">
                      DTSync v{updateAvailable.version}
                    </span>
                    {updateAvailable.published_at && (
                      <span className="text-[11px] text-[var(--text-muted)]">
                        {updateAvailable.published_at.slice(0, 10)}
                      </span>
                    )}
                  </div>
                  <div className="flex items-center gap-2 flex-wrap">
                    <button
                      type="button"
                      onClick={() => postIpcAction('open_external_url', { id: 'github_releases' })}
                      className="text-[11.5px] font-medium text-[var(--accent)] hover:underline cursor-pointer bg-transparent border-0 p-0"
                    >
                      {t('update_notes_btn', 'Notes de version (GitHub)')}
                    </button>
                  </div>
                </div>
              )}

              {updateProgress && (
                <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3 flex flex-col gap-2">
                  {(updateProgress.state === 'downloading' ||
                    updateProgress.state === 'verifying' ||
                    updateProgress.state === 'installing') && (
                    <>
                      <div className="flex items-center justify-between text-[12px]">
                        <span className="text-[var(--text-primary)] font-medium">
                          {updateProgress.state === 'installing'
                            ? t('update_installing', 'Installation en cours...')
                            : updateProgress.state === 'verifying'
                              ? t('update_verifying', 'Vérification SHA-256...')
                              : t('update_downloading', 'Téléchargement...')}
                        </span>
                        <span className="font-mono text-[var(--accent)] tabular-nums">
                          {Math.max(0, Math.min(100, Math.round(updateProgress.percent)))}%
                        </span>
                      </div>
                      <div
                        role="progressbar"
                        aria-valuenow={Math.max(0, Math.min(100, Math.round(updateProgress.percent)))}
                        aria-valuemin={0}
                        aria-valuemax={100}
                        className="w-full h-2 rounded-full bg-[var(--bg-inset)] border border-[var(--border-subtle)] overflow-hidden"
                      >
                        <div
                          className="h-full bg-[var(--accent)] transition-all duration-150"
                          style={{ width: `${Math.max(0, Math.min(100, updateProgress.percent))}%` }}
                        />
                      </div>
                    </>
                  )}

                  {updateProgress.state === 'ready' && (
                    <div className="rounded-md bg-[var(--status-ok-bg)] border border-[var(--status-ok-border)] p-2.5 flex items-center gap-2 text-[var(--status-ok)] font-medium text-[12px]">
                      <IconCheck size={14} />
                      <span>{t('update_ready_restart', 'Archive vérifiée (SHA-256 OK) et prête à installer.')}</span>
                    </div>
                  )}

                  {updateProgress.state === 'error' && (
                    <div className="rounded-md bg-[var(--status-err-bg)] border border-[var(--status-err-border)] p-2.5 text-[var(--status-err)] text-[12px]">
                      <div className="font-semibold">{t('update_error_msg', 'Erreur lors de la mise à jour')}</div>
                      {updateProgress.error && (
                        <div className="text-[11.5px] mt-0.5">{updateProgress.error}</div>
                      )}
                    </div>
                  )}
                </div>
              )}

              {updateProgress?.state === 'ready' && hasActiveSession && (
                <div className="rounded-lg bg-[var(--status-warn-bg)] border border-[var(--status-warn-border)] p-3 flex flex-col gap-2 text-[var(--status-warn)]">
                  <div className="flex items-start gap-2 text-[12px] font-medium">
                    <IconAlertTriangle size={14} className="mt-0.5 shrink-0" />
                    <span>
                      {t(
                        'update_active_sessions_warn',
                        'Des fenêtres de jeu ou miroir sont actives : elles seront fermées avant la mise à jour.',
                      )}
                    </span>
                  </div>
                  <label className="flex items-center gap-2 text-[11.5px] text-[var(--text-primary)] cursor-pointer">
                    <input
                      id="chk-confirm-close-update"
                      type="checkbox"
                      checked={confirmCloseUpdateSessions}
                      onChange={(e) => setConfirmCloseUpdateSessions(e.target.checked)}
                      className="w-3.5 h-3.5 accent-[var(--accent)]"
                    />
                    <span>
                      {t(
                        'update_confirm_close_sessions',
                        'Fermer les sessions actives et installer maintenant',
                      )}
                    </span>
                  </label>
                </div>
              )}
            </div>

            <div className="px-4 py-2.5 border-t border-[var(--border-subtle)] flex items-center justify-between gap-2 flex-wrap">
              <button
                id="btn-recheck-update"
                type="button"
                disabled={isCheckingUpdate}
                onClick={checkForUpdate}
                className="px-2.5 py-1.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer disabled:opacity-55"
              >
                {t('update_check_btn', 'Vérifier les mises à jour')}
              </button>

              <div className="flex items-center gap-2">
                {updateAvailable &&
                  hasVerifiedUpdateAssets &&
                  (!updateProgress || updateProgress.state === 'error') && (
                    <button
                      id="btn-download-update"
                      type="button"
                      onClick={downloadAppUpdate}
                      className="px-3 py-1.5 rounded-md text-[12px] font-semibold bg-[var(--cta-bg)] hover:bg-[var(--cta-bg-hover)] text-[var(--cta-text)] flex items-center gap-1.5 cursor-pointer"
                    >
                      <IconDownload size={12} />
                      <span>{t('update_download_btn', 'Télécharger & vérifier')}</span>
                    </button>
                  )}

                {updateAvailable &&
                  !hasVerifiedUpdateAssets &&
                  (!updateProgress || updateProgress.state === 'error') && (
                    <button
                      id="btn-update-github"
                      type="button"
                      onClick={() => postIpcAction('open_external_url', { id: 'github_releases' })}
                      className="px-3 py-1.5 rounded-md text-[12px] font-semibold bg-[var(--cta-bg)] hover:bg-[var(--cta-bg-hover)] text-[var(--cta-text)] cursor-pointer"
                    >
                      {t('update_github_btn', 'Ouvrir sur GitHub')}
                    </button>
                  )}

                {updateProgress?.state === 'ready' && (
                  <button
                    id="btn-install-update"
                    type="button"
                    disabled={hasActiveSession && !confirmCloseUpdateSessions}
                    onClick={() => installAppUpdate(hasActiveSession ? confirmCloseUpdateSessions : false)}
                    className="px-3 py-1.5 rounded-md text-[12px] font-semibold bg-[var(--cta-bg)] hover:bg-[var(--cta-bg-hover)] text-[var(--cta-text)] cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed"
                  >
                    {t('update_install_btn', 'Installer & redémarrer')}
                  </button>
                )}

                <button
                  type="button"
                  onClick={closeModal}
                  className="px-3 py-1.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
                >
                  {t('close_label', 'Fermer')}
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
    </>
  );
};
