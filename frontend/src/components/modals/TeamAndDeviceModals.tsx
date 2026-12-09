import React, { useEffect, useRef, useState } from 'react';
import { useI18n } from '../I18nProvider';
import { useDtsync } from '../../hooks/useDtsyncIpc';
import { IconX, TeamIconGlyph } from '../Icons';
import { TEAM_ICONS, normalizeTeamIconId } from './UsbOAuthShared';
import { buildEffectiveDevices } from '../../utils/devices';
import {
  getClassSwatchStyle,
  resolveAccountAlias,
  resolveAccountClass,
  type AudioFocusMode,
  type QualityPresetId,
  type TeamMember,
} from '../../types/dtsync';

export const TeamAndDeviceModals: React.FC = () => {
  const { t } = useI18n();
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
    accountAliases,
    accountClasses,
    saveCustomPreset,
    qualityPreset,
    videoCodec,
    displayMode,
  } = useDtsync();

  const [teamName, setTeamName] = useState('');
  const [teamIcon, setTeamIcon] = useState('sword');
  const [teamMembers, setTeamMembers] = useState<TeamMember[]>([]);
  const [teamLayoutMode, setTeamLayoutMode] = useState<'grid' | 'focus' | ''>('');
  const [teamQualityPreset, setTeamQualityPreset] = useState<QualityPresetId | ''>('');
  const [teamAudioFocus, setTeamAudioFocus] = useState<AudioFocusMode | ''>('');
  const [teamAutoComfort, setTeamAutoComfort] = useState(false);
  const [presetNameInput, setPresetNameInput] = useState('');

  const tRef = useRef(t);
  tRef.current = t;

  useEffect(() => {
    if (activeModal === 'team') {
      if (editingTeam) {
        setTeamName(editingTeam.name);
        setTeamIcon(normalizeTeamIconId(editingTeam.icon));
        setTeamMembers(editingTeam.members || []);
        setTeamLayoutMode(editingTeam.layout_mode || '');
        setTeamQualityPreset(editingTeam.quality_preset || '');
        setTeamAudioFocus(editingTeam.audio_focus_mode || '');
        setTeamAutoComfort(Boolean(editingTeam.auto_comfort));
      } else {
        setTeamName(tRef.current('btn_new_team', 'Nouvelle Team'));
        setTeamIcon('sword');
        setTeamMembers([]);
        setTeamLayoutMode('');
        setTeamQualityPreset('');
        setTeamAudioFocus('');
        setTeamAutoComfort(false);
      }
    }
    if (activeModal === 'save-preset') {
      setPresetNameInput('');
    }
  }, [activeModal, editingTeam]);

  const effectiveDevices = buildEffectiveDevices(multiDevices, deviceInfo, accountsDetected);

  const handleSaveTeam = (e: React.FormEvent) => {
    e.preventDefault();
    const cleanName = teamName.trim() || t('team_my_team', 'Ma Team');
    saveTeam({
      id: editingTeam?.id || `team_${Date.now()}`,
      name: cleanName,
      icon: teamIcon || 'sword',
      members: teamMembers,
      layout_mode: teamLayoutMode || '',
      quality_preset: teamQualityPreset || '',
      audio_focus_mode: teamAudioFocus || '',
      auto_comfort: teamAutoComfort,
    });
  };

  const renderModal = (opts: {
    id?: string;
    titleId: string;
    title: string;
    danger?: boolean;
    maxWidth?: string;
    confirmId?: string;
    confirmLabel: string;
    onConfirm?: () => void;
    onSubmit?: (e: React.FormEvent) => void;
    body: React.ReactNode;
  }) => {
    const bodyAndFooter = (
      <>
        <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between">
          <h3 id={opts.titleId} className={`text-[14px] font-semibold ${opts.danger ? 'text-[var(--status-err)]' : ''}`}>
            {opts.title}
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
        {opts.body}
        <div className="px-4 py-3 border-t border-[var(--border-subtle)] flex items-center justify-end gap-2">
          <button
            type="button"
            onClick={closeModal}
            className="px-3 py-1.5 rounded-md text-[11.5px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
          >
            {t('cancel_label', 'Annuler')}
          </button>
          <button
            id={opts.confirmId}
            type={opts.onSubmit ? 'submit' : 'button'}
            onClick={opts.onConfirm}
            className={`px-3.5 py-1.5 rounded-md text-[11.5px] font-semibold cursor-pointer ${
              opts.danger
                ? 'bg-[var(--status-err-bg)] hover:opacity-90 border border-[var(--status-err-border)] text-[var(--status-err)]'
                : 'bg-[var(--cta-bg)] text-[var(--cta-text)]'
            }`}
          >
            {opts.confirmLabel}
          </button>
        </div>
      </>
    );
    const panelCls = `modal-panel ${opts.maxWidth ?? 'max-w-md'}`;
    return (
      <div className="modal-backdrop" onClick={closeModal}>
        {opts.onSubmit ? (
          <form id={opts.id} role="dialog" aria-modal="true" aria-labelledby={opts.titleId} onSubmit={opts.onSubmit} className={panelCls} onClick={(e) => e.stopPropagation()}>
            {bodyAndFooter}
          </form>
        ) : (
          <div id={opts.id} role="dialog" aria-modal="true" aria-labelledby={opts.titleId} className={panelCls} onClick={(e) => e.stopPropagation()}>
            {bodyAndFooter}
          </div>
        )}
      </div>
    );
  };

  const renderRemoveDeviceLead = () => {
    if (!removingDevice) return null;
    const template = t('remove_device_confirm_lead', 'Voulez-vous supprimer {name} ({serial}) de DTSync ?');
    return template.split(/(\{name\}|\{serial\})/).map((part, i) => {
      if (part === '{name}') return <strong key={i} className="text-[var(--text-primary)]">{removingDevice.name}</strong>;
      if (part === '{serial}') return <span key={i} className="selectable-text font-mono">{removingDevice.serial}</span>;
      return <React.Fragment key={i}>{part}</React.Fragment>;
    });
  };

  const toggleModalMember = (serial: string, userId: number, slot: number, name: string) => {
    setTeamMembers((prev) => {
      const exists = prev.some((m) => m.device_serial === serial && m.user_id === userId);
      if (exists) return prev.filter((m) => !(m.device_serial === serial && m.user_id === userId));
      return [...prev, { device_serial: serial, user_id: userId, slot, account_name: name }];
    });
  };

  return (
    <>
      {activeModal === 'team' &&
        renderModal({
          id: 'team-modal',
          titleId: 'team-modal-title',
          title: editingTeam ? t('btn_edit_team', 'Modifier') : t('btn_new_team', 'Nouvelle Team'),
          maxWidth: 'max-w-lg',
          confirmLabel: t('btn_save_preset', 'Sauver'),
          onSubmit: handleSaveTeam,
          body: (
            <div className="modal-body-content p-4 flex flex-col gap-3">
              <div className="grid grid-cols-[1fr_100px] gap-2">
                <div>
                  <label htmlFor="team-input-name" className="block text-[11px] text-[var(--text-muted)] mb-1">
                    {t('team_name_label', 'Nom de la Team')}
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
                    {t('team_icon_label', 'Icône')}
                  </label>
                  <select
                    id="team-input-icon"
                    value={teamIcon}
                    onChange={(e) => setTeamIcon(e.target.value)}
                    className="w-full h-8 px-2 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] text-[12px]"
                  >
                    {TEAM_ICONS.map((ic) => (
                      <option key={ic.id} value={ic.id}>{ic.label}</option>
                    ))}
                  </select>
                </div>
              </div>

              <div id="team-modal-devices-list" className="flex flex-col gap-2 max-h-60 overflow-y-auto">
                {effectiveDevices.length === 0 ? (
                  <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3 text-[12px] text-[var(--text-muted)] text-center">
                    {t('team_modal_empty_devices', 'Aucun appareil ni compte prêt détecté pour le moment.')}
                  </div>
                ) : (
                  effectiveDevices.map((dev) => {
                    const readyAccounts = (dev.accounts || []).filter(
                      (a) => a.state === 'Ready' || a.action_type === 'launch',
                    );
                    const allChecked =
                      readyAccounts.length > 0 &&
                      readyAccounts.every((acc) => {
                        const uid = acc.user_id ?? (acc.slot - 1) * 10;
                        return teamMembers.some((m) => m.device_serial === dev.serial && m.user_id === uid);
                      });
                    return (
                      <div key={dev.serial} className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-2.5 flex flex-col gap-1.5">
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
                                  const added = readyAccounts.map((acc) => {
                                    const uid = acc.user_id ?? (acc.slot - 1) * 10;
                                    const alias = resolveAccountAlias(
                                      accountAliases,
                                      dev.serial,
                                      uid,
                                      acc.display_name,
                                    );
                                    return {
                                      device_serial: dev.serial,
                                      user_id: uid,
                                      slot: acc.slot,
                                      account_name: alias,
                                    };
                                  });
                                  return [...others, ...added];
                                });
                              }}
                              className="text-[10.5px] font-medium text-[var(--accent)] hover:underline cursor-pointer"
                            >
                              {allChecked ? t('team_uncheck_all', 'Tout décocher') : t('team_check_all', 'Tout cocher')}
                            </button>
                          )}
                        </div>
                        {readyAccounts.length === 0 ? (
                          <div className="text-[11px] text-[var(--text-muted)]">
                            {t('no_ready_accounts', 'Aucun compte prêt détecté sur cet appareil.')}
                          </div>
                        ) : (
                          readyAccounts.map((acc) => {
                            const uid = acc.user_id ?? (acc.slot - 1) * 10;
                            const checked = teamMembers.some((m) => m.device_serial === dev.serial && m.user_id === uid);
                            const displayAlias = resolveAccountAlias(
                              accountAliases,
                              dev.serial,
                              uid,
                              acc.display_name,
                            );
                            const classMeta = resolveAccountClass(accountClasses, dev.serial, uid);
                            return (
                              <label key={uid} className="flex items-center gap-2 text-[11.5px] text-[var(--text-primary)] cursor-pointer">
                                <input
                                  type="checkbox"
                                  checked={checked}
                                  onChange={() => toggleModalMember(dev.serial, uid, acc.slot, displayAlias)}
                                  className="w-3.5 h-3.5 accent-[var(--accent)]"
                                />
                                {classMeta && (
                                  <span
                                    className="px-1.5 py-0.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[10.5px] font-semibold inline-flex items-center gap-1 shrink-0"
                                    title={classMeta.name}
                                  >
                                    <span
                                      className="w-2 h-2 rounded-full shrink-0"
                                      style={getClassSwatchStyle(classMeta)}
                                    />
                                    <span className="text-[var(--text-secondary)]">{classMeta.name}</span>
                                  </span>
                                )}
                                <span className="truncate">{displayAlias}</span>
                              </label>
                            );
                          })
                        )}
                      </div>
                    );
                  })
                )}
              </div>

              <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-2.5 flex flex-col gap-2">
                <div className="text-[11px] font-semibold text-[var(--text-muted)]">
                  {t('team_bundle_title', 'Profil automatique au lancement')}
                </div>
                <div className="grid grid-cols-3 gap-2">
                  <div>
                    <label htmlFor="select-team-layout" className="block text-[10.5px] text-[var(--text-muted)] mb-1">
                      {t('team_bundle_layout', 'Disposition')}
                    </label>
                    <select
                      id="select-team-layout"
                      value={teamLayoutMode}
                      onChange={(e) => setTeamLayoutMode(e.target.value as 'grid' | 'focus' | '')}
                      className="w-full h-7 px-2 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[11px] text-[var(--text-primary)]"
                    >
                      <option value="">{t('team_bundle_inherit', 'Global par défaut')}</option>
                      <option value="grid">{t('tile_grid_btn', 'Grille')}</option>
                      <option value="focus">{t('tile_focus_btn', 'Focus')}</option>
                    </select>
                  </div>
                  <div>
                    <label htmlFor="select-team-quality" className="block text-[10.5px] text-[var(--text-muted)] mb-1">
                      {t('team_bundle_quality', 'Fluidité')}
                    </label>
                    <select
                      id="select-team-quality"
                      value={teamQualityPreset}
                      onChange={(e) => setTeamQualityPreset(e.target.value as QualityPresetId | '')}
                      className="w-full h-7 px-2 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[11px] text-[var(--text-primary)]"
                    >
                      <option value="">{t('team_bundle_inherit', 'Global par défaut')}</option>
                      <option value="ultra">120 FPS</option>
                      <option value="perf">60 FPS</option>
                      <option value="balanced">45 FPS</option>
                      <option value="eco">30 FPS</option>
                    </select>
                  </div>
                  <div>
                    <label htmlFor="select-team-audio" className="block text-[10.5px] text-[var(--text-muted)] mb-1">
                      {t('team_bundle_audio', 'Audio')}
                    </label>
                    <select
                      id="select-team-audio"
                      value={teamAudioFocus}
                      onChange={(e) => setTeamAudioFocus(e.target.value as AudioFocusMode | '')}
                      className="w-full h-7 px-2 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[11px] text-[var(--text-primary)]"
                    >
                      <option value="">{t('team_bundle_inherit', 'Global par défaut')}</option>
                      <option value="off">{t('team_audio_off', 'Désactivé')}</option>
                      <option value="active_only">{t('team_audio_focus', 'Focus')}</option>
                      <option value="mirror_pc">{t('team_audio_mirror', 'Miroir PC')}</option>
                    </select>
                  </div>
                </div>
                <label className="flex items-center gap-2 text-[11.5px] text-[var(--text-secondary)] cursor-pointer pt-0.5">
                  <input
                    id="chk-team-comfort"
                    type="checkbox"
                    checked={teamAutoComfort}
                    onChange={(e) => setTeamAutoComfort(e.target.checked)}
                    className="w-3.5 h-3.5 accent-[var(--accent)]"
                  />
                  <span>{t('team_bundle_comfort', 'Mode Confort (Dalle OFF + Éco FPS)')}</span>
                </label>
              </div>
            </div>
          ),
        })}

      {activeModal === 'delete-team' &&
        deletingTeam &&
        renderModal({
          id: 'delete-team-modal',
          titleId: 'delete-team-modal-title',
          title: `${t('btn_del_team', 'Supprimer')} ?`,
          danger: true,
          confirmLabel: t('btn_del_team', 'Supprimer'),
          onConfirm: () => deleteTeam(deletingTeam.id),
          body: (
            <div className="modal-body-content p-4 flex flex-col gap-3 text-[12px]">
              <div id="delete-team-preview-card" className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3 flex items-center justify-between">
                <span id="delete-team-preview-name" className="font-semibold text-[var(--text-primary)] inline-flex items-center gap-1.5">
                  <TeamIconGlyph icon={deletingTeam.icon} size={13} className="text-[var(--accent)]" />
                  <span>{deletingTeam.name}</span>
                </span>
                <span className="text-[11px] text-[var(--text-muted)]">
                  {t('team_members_count', '{count} compte(s)').replace('{count}', String(deletingTeam.members.length))}
                </span>
              </div>
              <p className="text-[var(--text-muted)]">
                {t('delete_team_desc', 'Cette action supprime uniquement le raccourci de groupe dans DTSync, sans toucher aux comptes sur votre appareil Android.')}
              </p>
            </div>
          ),
        })}

      {activeModal === 'delete-clone' &&
        deletingClone &&
        renderModal({
          titleId: 'delete-clone-modal-title',
          title: t('delete_clone_title', 'Supprimer le profil cloné ?'),
          danger: true,
          confirmLabel: t('btn_del_team', 'Supprimer'),
          onConfirm: confirmDeleteClone,
          body: (
            <div className="modal-body-content p-4 text-[12px] text-[var(--text-secondary)] leading-relaxed">
              {t('delete_clone_confirm_msg', 'Voulez-vous désinstaller DOFUS Touch de « {name} » (emplacement {slot}) sur cet appareil ? Votre Compte 1 principal reste intact et vous pourrez le recréer en 1 clic à tout moment.')
                .replace('{name}', deletingClone.name)
                .replace('{slot}', String(deletingClone.slot))}
            </div>
          ),
        })}

      {activeModal === 'remove-device' &&
        removingDevice &&
        renderModal({
          id: 'remove-device-modal',
          titleId: 'remove-device-modal-title',
          title: t('remove_device_title', "Supprimer entièrement l'appareil ?"),
          danger: true,
          confirmId: 'btn-confirm-remove-device',
          confirmLabel: t('remove_device_btn', "Supprimer l'appareil"),
          onConfirm: confirmRemoveDevice,
          body: (
            <div className="modal-body-content p-4 flex flex-col gap-2 text-[12.5px] text-[var(--text-secondary)] leading-relaxed">
              <p>{renderRemoveDeviceLead()}</p>
              <p className="text-[11.5px] text-[var(--text-muted)]">
                {t('remove_device_confirm_detail', 'Cela ferme ses fenêtres ouvertes, coupe sa liaison Wi-Fi si active, efface son entrée mémorisée et retire son nom personnalisé (vos comptes sur la tablette restent intacts).')}
                {!removingDevice.isWifi && ` ${t('remove_device_confirm_usb_hint', 'S’il est branché en USB, débranchez puis rebranchez le câble pour le détecter à nouveau.')}`}
              </p>
            </div>
          ),
        })}

      {activeModal === 'save-preset' &&
        renderModal({
          id: 'save-preset-modal',
          titleId: 'save-preset-modal-title',
          title: t('save_preset_title', 'Enregistrer le profil vidéo'),
          maxWidth: 'max-w-sm',
          confirmLabel: t('btn_save_clean', 'Sauver'),
          onSubmit: (e) => {
            e.preventDefault();
            saveCustomPreset(presetNameInput);
          },
          body: (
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
                placeholder={t('save_preset_placeholder', 'Ex: Donjon 4 Comptes Fluide')}
                required
                autoFocus
                className="w-full h-8 px-2.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)]"
              />
            </div>
          ),
        })}
    </>
  );
};
