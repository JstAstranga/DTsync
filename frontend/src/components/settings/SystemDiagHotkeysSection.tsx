import React from 'react';
import { useI18n } from '../I18nProvider';
import { IconActivity, IconBook, IconDownload, IconRefresh, IconUpload } from '../Icons';
import type { ActiveModalId } from '../../hooks/useDtsyncIpc';

export interface SystemDiagHotkeysSectionProps {
  runHardwareDiagnostic: () => void;
  openModal: (id: ActiveModalId) => void;
  triggerPurgeCache: () => void;
  triggerResetAdb: () => void;
  exportConfig: () => void;
  importConfig: () => void;
  checkForUpdate?: () => void;
  cycleHotkey: string;
  slotHotkeys: Record<number, string>;
  rebindingCycle: boolean;
  rebindingSlot: number | null;
  startRebindCycle: () => void;
  startRebindSlot: (slot: number) => void;
}

export const SystemDiagHotkeysSection: React.FC<SystemDiagHotkeysSectionProps> = ({
  runHardwareDiagnostic,
  openModal,
  triggerPurgeCache,
  triggerResetAdb,
  exportConfig,
  importConfig,
  checkForUpdate,
  cycleHotkey,
  slotHotkeys,
  rebindingCycle,
  rebindingSlot,
  startRebindCycle,
  startRebindSlot,
}) => {
  const { t } = useI18n();

  return (
    <div className="rounded-xl bg-[var(--bg-panel)]/70 border border-[var(--border-subtle)] p-2.5 flex flex-col gap-2">
      <div className="text-[11px] font-semibold text-[var(--text-muted)]">
        {t('diag_backup_hdr', 'Diagnostic & Sauvegarde')}
      </div>

      <div className="grid grid-cols-2 gap-2">
        <button
          type="button"
          onClick={runHardwareDiagnostic}
          className="py-2 px-2.5 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-strong)] text-[var(--accent)] flex items-center justify-center gap-1.5 cursor-pointer"
        >
          <IconActivity size={12} />
          <span>{t('btn_diag_1click', 'Diagnostic 1-clic')}</span>
        </button>

        <button
          type="button"
          onClick={() => openModal('usb-guide')}
          className="py-2 px-2.5 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] flex items-center justify-center gap-1.5 cursor-pointer"
        >
          <IconBook size={12} />
          <span>{t('btn_usb_tuto', 'Tuto Débogage USB')}</span>
        </button>

        <button
          id="btn-purge-cache"
          type="button"
          onClick={triggerPurgeCache}
          className="py-2 px-2.5 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
        >
          {t('label_purge_cache', 'Vider le Cache')}
        </button>

        <button
          id="btn-reset-adb"
          type="button"
          onClick={triggerResetAdb}
          className="py-2 px-2.5 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
        >
          {t('label_reset_adb', 'Redétecter USB')}
        </button>

        <button
          type="button"
          onClick={exportConfig}
          className="py-2 px-2.5 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center justify-center gap-1.5 cursor-pointer"
        >
          <IconDownload size={12} />
          <span>{t('btn_export_cfg', 'Exporter Config')}</span>
        </button>

        <button
          type="button"
          onClick={importConfig}
          className="py-2 px-2.5 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center justify-center gap-1.5 cursor-pointer"
        >
          <IconUpload size={12} />
          <span>{t('btn_import_cfg', 'Importer Config')}</span>
        </button>

        {checkForUpdate && (
          <button
            id="btn-check-update"
            type="button"
            onClick={checkForUpdate}
            className="col-span-2 py-2 px-2.5 rounded-lg text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center justify-center gap-1.5 cursor-pointer"
          >
            <IconRefresh size={12} />
            <span>{t('update_check_btn', 'Vérifier les mises à jour')}</span>
          </button>
        )}
      </div>

      <div
        id="slots-direct-section"
        className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-2.5 flex flex-col gap-2"
      >
        <div className="flex items-center justify-between">
          <span className="text-[11px] font-semibold text-[var(--text-muted)]">
            {t('slots_direct_title', 'Accès Direct Comptes')}
          </span>
          <span className="text-[11px] text-[var(--text-secondary)]">
            {t('slots_direct_hint', 'Cliquer pour changer')}
          </span>
        </div>

        <div className="flex items-center justify-between bg-[var(--bg-inset)] border border-[var(--border-subtle)] rounded px-2.5 py-2">
          <div>
            <div className="text-[12px] font-medium text-[var(--text-primary)]">
              {t('cycle_label', 'Défilement Comptes')}
            </div>
            <div className="text-[11px] text-[var(--text-secondary)]">
              {t('cycle_sub', 'Shift+Touche = inverse')}
            </div>
          </div>
          <button
            id="btn-rebind-cycle"
            type="button"
            onClick={startRebindCycle}
            className="px-2.5 py-1 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[12px] font-mono font-semibold text-[var(--accent)] cursor-pointer"
          >
            <span id="cycle-hotkey-display">
              {rebindingCycle ? t('press_key_prompt', 'Appuyez...') : cycleHotkey}
            </span>
          </button>
        </div>

        <div className="grid grid-cols-4 gap-1.5">
          {[1, 2, 3, 4, 5, 6, 7, 8].map((slot) => (
            <button
              key={slot}
              id={`slot-card-${slot}`}
              type="button"
              onClick={() => startRebindSlot(slot)}
              className="py-1.5 px-1 rounded bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] flex flex-col items-center cursor-pointer"
            >
              <span className="text-[11px] text-[var(--text-muted)]">C{slot}</span>
              <span
                id={`slot-${slot}-key-display`}
                className="text-[12px] font-mono font-semibold text-[var(--text-primary)]"
              >
                {rebindingSlot === slot ? '...' : slotHotkeys[slot] || `F${slot}`}
              </span>
            </button>
          ))}
        </div>
      </div>
    </div>
  );
};
