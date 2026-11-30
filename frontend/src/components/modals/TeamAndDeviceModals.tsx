import React, { useEffect, useRef, useState } from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsync } from '../../hooks/useDtsyncIpc';
import { IconX } from '../Icons';
import { TEAM_ICONS } from './UsbOAuthShared';
import type { TeamMember } from '../../types/dtsync';

export const TeamAndDeviceModals: React.FC = () => {
  const { lang, t } = useI18n();
  const {
    activeModal,
    closeModal,
    editingTeam,
    saveTeam,
    deletingTeam,
    deleteTeam,
    deletingClone,
    confirmDeleteClone,
    removingDevice,
    confirmRemoveDevice,
    multiDevices,
    deviceInfo,
    accountsDetected,
    saveCustomPreset,
    qualityPreset,
    videoCodec,
    displayMode,
  } = useDtsync();

  const [teamName, setTeamName] = useState('');
  const [teamIcon, setTeamIcon] = useState('⚔️');
  const [teamMembers, setTeamMembers] = useState<TeamMember[]>([]);
  const [presetNameInput, setPresetNameInput] = useState('');

  const tRef = useRef(t);
  tRef.current = t;

  useEffect(() => {
    if (activeModal === 'team') {
      if (editingTeam) {
        setTeamName(editingTeam.name);
        setTeamIcon(editingTeam.icon || '⚔️');
        setTeamMembers(editingTeam.members || []);
      } else {
        setTeamName(tRef.current('btn_new_team', 'Nouvelle Team'));
        setTeamIcon('⚔️');
        setTeamMembers([]);
      }
    }
    if (activeModal === 'save-preset') {
      setPresetNameInput('');
    }
  }, [activeModal, editingTeam]);

  const effectiveDevices =
    multiDevices.length > 0
      ? multiDevices
      : deviceInfo.is_connected
        ? [
            {
              serial: deviceInfo.serial || 'primary',
              model: deviceInfo.model || 'Android Device',
              custom_name: '',
              manufacturer: deviceInfo.manufacturer || '',
              form_factor: deviceInfo.form_factor || 'tablet',
              connection_type: deviceInfo.connection_type || 'USB',
              is_connected: true,
              is_mirror_active: false,
              is_paused: false,
              battery_percent: null,
              temperature_c: null,
              latency_ms: null,
              accounts: accountsDetected,
            },
          ]
        : [];

  const handleSaveTeam = (e: React.FormEvent) => {
    e.preventDefault();
    const cleanName = teamName.trim() || 'Ma Team';
    saveTeam({
      id: editingTeam?.id || `team_${Date.now()}`,
      name: cleanName,
      icon: teamIcon || '⚔️',
      members: teamMembers,
    });
  };

  const toggleModalMember = (serial: string, userId: number, slot: number, name: string) => {
    setTeamMembers((prev) => {
      const exists = prev.some((m) => m.device_serial === serial && m.user_id === userId);
      if (exists) {
        return prev.filter((m) => !(m.device_serial === serial && m.user_id === userId));
      }
      return [...prev, { device_serial: serial, user_id: userId, slot, account_name: name }];
    });
  };

  return (
    <>
      {activeModal === 'team' && (
        <div className="modal-backdrop" onClick={closeModal}>
          <form
            id="team-modal"
            role="dialog"
            aria-modal="true"
            onSubmit={handleSaveTeam}
            className="modal-panel max-w-lg"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between">
              <h3 className="text-[14px] font-semibold">
                {editingTeam ? t('btn_edit_team', 'Modifier') : t('btn_new_team', 'Nouvelle Team')}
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
            <div className="modal-body-content p-4 flex flex-col gap-3">
              <div className="grid grid-cols-[1fr_100px] gap-2">
                <div>
                  <label htmlFor="team-input-name" className="block text-[11px] text-[var(--text-muted)] mb-1">
                    {lang === 'en' ? 'Team Name' : lang === 'es' ? 'Nombre del Equipo' : 'Nom de la Team'}
                  </label>
                  <input
                    id="team-input-name"
                    type="text"
                    value={teamName}
                    onChange={(e) => setTeamName(e.target.value)}
                    required
                    className="w-full h-8 px-2.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] text-[12px]"
                  />
                </div>
                <div>
                  <label htmlFor="team-input-icon" className="block text-[11px] text-[var(--text-muted)] mb-1">
                    {lang === 'en' ? 'Icon' : lang === 'es' ? 'Icono' : 'Icône'}
                  </label>
                  <select
                    id="team-input-icon"
                    value={teamIcon}
                    onChange={(e) => setTeamIcon(e.target.value)}
                    className="w-full h-8 px-2 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] text-[13px]"
                  >
                    {TEAM_ICONS.map((ic) => (
                      <option key={ic} value={ic}>
                        {ic}
                      </option>
                    ))}
                  </select>
                </div>
              </div>

              <div
                id="team-modal-devices-list"
                className="flex flex-col gap-2 max-h-60 overflow-y-auto"
              >
                {effectiveDevices.map((dev) => {
                  const readyAccounts = (dev.accounts || []).filter((a) => a.state === 'Ready');
                  const allChecked =
                    readyAccounts.length > 0 &&
                    readyAccounts.every((acc) => {
                      const uid = acc.user_id ?? (acc.slot - 1) * 10;
                      return teamMembers.some(
                        (m) => m.device_serial === dev.serial && m.user_id === uid,
                      );
                    });
                  return (
                    <div
                      key={dev.serial}
                      className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-2.5 flex flex-col gap-1.5"
                    >
                      <div className="flex items-center justify-between gap-2">
                        <div className="text-[11px] font-semibold text-[var(--text-secondary)]">
                          {dev.custom_name || dev.model || dev.serial}
                        </div>
                        {readyAccounts.length > 1 && (
                          <button
                            type="button"
                            onClick={() => {
                              setTeamMembers((prev) => {
                                const others = prev.filter((m) => m.device_serial !== dev.serial);
                                if (allChecked) return others;
                                const added = readyAccounts.map((acc) => ({
                                  device_serial: dev.serial,
                                  user_id: acc.user_id ?? (acc.slot - 1) * 10,
                                  slot: acc.slot,
                                  account_name: acc.display_name,
                                }));
                                return [...others, ...added];
                              });
                            }}
                            className="text-[10.5px] font-medium text-[var(--accent)] hover:underline cursor-pointer"
                          >
                            {allChecked ? 'Tout décocher' : 'Tout cocher'}
                          </button>
                        )}
                      </div>
                      {readyAccounts.map((acc) => {
                        const uid = acc.user_id ?? (acc.slot - 1) * 10;
                        const checked = teamMembers.some(
                          (m) => m.device_serial === dev.serial && m.user_id === uid,
                        );
                        return (
                          <label
                            key={uid}
                            className="flex items-center gap-2 text-[11.5px] text-[var(--text-primary)] cursor-pointer"
                          >
                            <input
                              type="checkbox"
                              checked={checked}
                              onChange={() =>
                                toggleModalMember(dev.serial, uid, acc.slot, acc.display_name)
                              }
                              className="w-3.5 h-3.5 accent-[var(--accent)]"
                            />
                            <span>{acc.display_name}</span>
                          </label>
                        );
                      })}
                    </div>
                  );
                })}
              </div>
            </div>
            <div className="px-4 py-3 border-t border-[var(--border-subtle)] flex items-center justify-end gap-2">
              <button
                type="button"
                onClick={closeModal}
                className="px-3 py-1.5 rounded-md text-[11.5px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
              >
                {lang === 'en' ? 'Cancel' : lang === 'es' ? 'Cancelar' : 'Annuler'}
              </button>
              <button
                type="submit"
                className="px-3.5 py-1.5 rounded-md text-[11.5px] font-semibold bg-[var(--cta-bg)] text-[var(--cta-text)] cursor-pointer"
              >
                {t('btn_save_preset', '💾 Sauver')}
              </button>
            </div>
          </form>
        </div>
      )}

      {activeModal === 'delete-team' && deletingTeam && (
        <div className="modal-backdrop" onClick={closeModal}>
          <div
            id="delete-team-modal"
            role="dialog"
            aria-modal="true"
            className="modal-panel max-w-md"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between">
              <h3 className="text-[14px] font-semibold text-red-400">
                {t('btn_del_team', 'Supprimer')} ?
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
            <div className="modal-body-content p-4 flex flex-col gap-3 text-[12px]">
              <div
                id="delete-team-preview-card"
                className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3 flex items-center justify-between"
              >
                <span
                  id="delete-team-preview-name"
                  className="font-semibold text-[var(--text-primary)]"
                >
                  {deletingTeam.icon} {deletingTeam.name}
                </span>
                <span className="text-[11px] text-[var(--text-muted)]">
                  {deletingTeam.members.length} compte(s)
                </span>
              </div>
              <p className="text-[var(--text-muted)]">
                Cette action supprime uniquement le raccourci de groupe dans DTSync, sans toucher
                aux comptes sur votre appareil Android.
              </p>
            </div>
            <div className="px-4 py-3 border-t border-[var(--border-subtle)] flex items-center justify-end gap-2">
              <button
                type="button"
                onClick={closeModal}
                className="px-3 py-1.5 rounded-md text-[11.5px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
              >
                {lang === 'en' ? 'Cancel' : lang === 'es' ? 'Cancelar' : 'Annuler'}
              </button>
              <button
                type="button"
                onClick={() => deleteTeam(deletingTeam.id)}
                className="px-3.5 py-1.5 rounded-md text-[11.5px] font-semibold bg-red-600 hover:bg-red-500 text-white cursor-pointer"
              >
                {t('btn_del_team', 'Supprimer')}
              </button>
            </div>
          </div>
        </div>
      )}

      {activeModal === 'delete-clone' && deletingClone && (
        <div className="modal-backdrop" onClick={closeModal}>
          <div
            role="dialog"
            aria-modal="true"
            className="modal-panel max-w-md"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between">
              <h3 className="text-[14px] font-semibold text-red-400">
                {t('delete_clone_title', 'Supprimer le profil cloné ?')}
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
            <div className="modal-body-content p-4 text-[12px] text-[var(--text-secondary)] leading-relaxed">
              Voulez-vous désinstaller DOFUS Touch de « {deletingClone.name} » (slot{' '}
              {deletingClone.slot}) sur cet appareil ? Votre Compte 1 principal reste intact et vous pourrez le recréer en 1 clic à tout moment.
            </div>
            <div className="px-4 py-3 border-t border-[var(--border-subtle)] flex items-center justify-end gap-2">
              <button
                type="button"
                onClick={closeModal}
                className="px-3 py-1.5 rounded-md text-[11.5px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
              >
                {t('cancel_label', 'Annuler')}
              </button>
              <button
                type="button"
                onClick={confirmDeleteClone}
                className="px-3.5 py-1.5 rounded-md text-[11.5px] font-semibold bg-red-600 hover:bg-red-500 text-white cursor-pointer"
              >
                {t('btn_del_team', 'Supprimer')}
              </button>
            </div>
          </div>
        </div>
      )}

      {activeModal === 'remove-device' && removingDevice && (
        <div className="modal-backdrop" onClick={closeModal}>
          <div
            id="remove-device-modal"
            role="dialog"
            aria-modal="true"
            aria-labelledby="remove-device-modal-title"
            className="modal-panel max-w-md"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between">
              <h3 id="remove-device-modal-title" className="text-[14px] font-semibold text-red-400">
                {t('remove_device_title', "Supprimer entièrement l'appareil ?")}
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
            <div className="modal-body-content p-4 flex flex-col gap-2 text-[12.5px] text-[var(--text-secondary)] leading-relaxed">
              <p>
                Voulez-vous supprimer <strong className="text-[var(--text-primary)]">{removingDevice.name}</strong> (<span className="selectable-text font-mono">{removingDevice.serial}</span>) de DTSync ?
              </p>
              <p className="text-[11.5px] text-[var(--text-muted)]">
                Cela ferme ses fenêtres ouvertes, coupe sa liaison Wi-Fi si active, efface son entrée mémorisée et retire son nom personnalisé (vos comptes sur la tablette restent intacts).
                {!removingDevice.isWifi && ' S’il est branché en USB, débranchez puis rebranchez le câble pour le détecter à nouveau.'}
              </p>
            </div>
            <div className="px-4 py-3 border-t border-[var(--border-subtle)] flex items-center justify-end gap-2">
              <button
                type="button"
                onClick={closeModal}
                className="px-3 py-1.5 rounded-md text-[12px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
              >
                {t('cancel_label', 'Annuler')}
              </button>
              <button
                id="btn-confirm-remove-device"
                type="button"
                onClick={confirmRemoveDevice}
                className="px-3.5 py-1.5 rounded-md text-[12px] font-semibold bg-red-600 hover:bg-red-500 text-white cursor-pointer"
              >
                {t('remove_device_btn', "Supprimer l'appareil")}
              </button>
            </div>
          </div>
        </div>
      )}

      {activeModal === 'save-preset' && (
        <div className="modal-backdrop" onClick={closeModal}>
          <form
            id="save-preset-modal"
            role="dialog"
            aria-modal="true"
            aria-labelledby="save-preset-modal-title"
            onSubmit={(e) => {
              e.preventDefault();
              saveCustomPreset(presetNameInput);
            }}
            className="modal-panel max-w-sm"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between">
              <h3 id="save-preset-modal-title" className="text-[14px] font-semibold">
                {t('save_preset_title', 'Enregistrer le profil vidéo')}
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
            <div className="modal-body-content p-4 flex flex-col gap-3 text-[12px]">
              <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-2.5 text-[11px] text-[var(--text-muted)]">
                {t('save_preset_current', 'Réglages actuels :')}{' '}
                <strong className="text-[var(--text-primary)]">{qualityPreset}</strong> ·{' '}
                {videoCodec.toUpperCase()} · {displayMode}
              </div>
              <input
                type="text"
                value={presetNameInput}
                onChange={(e) => setPresetNameInput(e.target.value)}
                placeholder="Ex: Donjon 4 Comptes Fluide"
                required
                autoFocus
                className="w-full h-8 px-2.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)]"
              />
            </div>
            <div className="px-4 py-3 border-t border-[var(--border-subtle)] flex items-center justify-end gap-2">
              <button
                type="button"
                onClick={closeModal}
                className="px-3 py-1.5 rounded-md text-[11.5px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
              >
                {t('cancel_label', 'Annuler')}
              </button>
              <button
                type="submit"
                className="px-3.5 py-1.5 rounded-md text-[11.5px] font-semibold bg-[var(--cta-bg)] text-[var(--cta-text)] cursor-pointer"
              >
                {t('btn_save_clean', 'Sauver')}
              </button>
            </div>
          </form>
        </div>
      )}
    </>
  );
};
