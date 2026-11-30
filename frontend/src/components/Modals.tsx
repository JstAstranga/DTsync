import React, { useEffect, useRef, useState } from 'react';
import { useI18n } from './I18nProvider';
import { useDtsync, useDtsyncLogs, useDtsyncToasts, type GuideBrand, type WifiTabMode } from '../hooks/useDtsyncIpc';
import {
  IconAlertTriangle,
  IconBook,
  IconCheck,
  IconQrCode,
  IconRefresh,
  IconSearch,
  IconUsb,
  IconWifi,
  IconX,
} from './Icons';
import type { TeamMember, UsbDebugStatus } from '../types/dtsync';

const TEAM_ICONS = ['⚔️', '🐉', '🔥', '🛡️', '💎', '🏹', '🌿', '⚡'];

interface AndroidOAuthChooserPreviewProps {
  cloneLabel: string;
  badgeColor: string;
  lang: 'fr' | 'en' | 'es';
  compact?: boolean;
}

const PREVIEW_COPY = {
  fr: {
    screenLabel: 'Aperçu tablette Android',
    browserUrl: 'account.ankama.com · Connexion validée',
    sheetTitle: 'Ouvrir avec',
    sheetSub: 'Open with',
    tapApp: '1 · Toucher',
    justOnce: 'Une seule fois',
    justOnceSub: 'Just once',
    always: 'Toujours',
    alwaysSub: 'Always',
    caption: 'Touchez d’abord votre icône colorée, puis « Une seule fois ».',
  },
  en: {
    screenLabel: 'Android tablet preview',
    browserUrl: 'account.ankama.com · Login verified',
    sheetTitle: 'Open with',
    sheetSub: 'Ouvrir avec',
    tapApp: '1 · Tap here',
    justOnce: 'Just once',
    justOnceSub: 'Une seule fois',
    always: 'Always',
    alwaysSub: 'Toujours',
    caption: 'Tap your colored app icon first, then tap "Just once".',
  },
  es: {
    screenLabel: 'Vista previa Android',
    browserUrl: 'account.ankama.com · Sesión validada',
    sheetTitle: 'Abrir con',
    sheetSub: 'Just once',
    tapApp: '1 · Tocar',
    justOnce: 'Solo una vez',
    justOnceSub: 'Just once',
    always: 'Siempre',
    alwaysSub: 'Always',
    caption: 'Toca primero el icono de color y luego « Solo una vez ».',
  },
} as const;

const AndroidOAuthChooserPreview: React.FC<AndroidOAuthChooserPreviewProps> = ({
  cloneLabel,
  badgeColor,
  lang,
  compact = false,
}) => {
  const c = PREVIEW_COPY[lang] || PREVIEW_COPY.fr;
  return (
    <div className="flex flex-col gap-2">
      <div className="rounded-xl border border-white/15 bg-[#0A0E16] p-2.5 shadow-inner select-none">
        {/* Miniature Android Status Bar */}
        <div className="flex items-center justify-between px-1 pb-2 text-[10px] text-slate-400 tabular-nums">
          <span className="font-medium text-slate-300">20:42</span>
          <span className="text-[10px] text-slate-400">{c.screenLabel}</span>
          <div className="flex items-center gap-1.5 text-slate-300">
            <svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
              <path d="M5 12.55a11 11 0 0 1 14.08 0" />
              <path d="M8.53 16.11a6 6 0 0 1 6.95 0" />
              <line x1="12" y1="20" x2="12.01" y2="20" />
            </svg>
            <svg width="13" height="11" viewBox="0 0 24 14" fill="none" stroke="currentColor" strokeWidth="1.8">
              <rect x="1" y="2" width="18" height="10" rx="2" />
              <rect x="3.5" y="4.5" width="11" height="5" rx="0.8" fill="currentColor" stroke="none" />
              <line x1="21" y1="5" x2="21" y2="9" strokeWidth="2" strokeLinecap="round" />
            </svg>
          </div>
        </div>

        {/* Dimmed Ankama browser bar behind Android sheet */}
        {!compact && (
          <div className="mx-1 mb-2 rounded-md bg-white/[0.04] border border-white/10 px-2.5 py-1.5 flex items-center gap-2 text-[10.5px] text-slate-400">
            <svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="#10B981" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round">
              <rect x="3" y="11" width="18" height="11" rx="2" />
              <path d="M7 11V7a5 5 0 0 1 10 0v4" />
            </svg>
            <span className="truncate">{c.browserUrl}</span>
          </div>
        )}

        {/* Android "Ouvrir avec / Open with" Bottom Sheet */}
        <div className="rounded-xl bg-[#18202E] border border-white/15 p-3 flex flex-col gap-2.5 shadow-lg">
          <div className="flex items-baseline justify-between border-b border-white/10 pb-1.5">
            <span className="text-[12.5px] font-semibold text-white">{c.sheetTitle}</span>
            <span className="text-[10px] text-slate-400">{c.sheetSub}</span>
          </div>

          <div className="flex flex-col gap-1.5">
            {/* Official DOFUS Touch (do not pick) */}
            <div className="flex items-center justify-between gap-2 rounded-lg px-2 py-1.5 bg-white/[0.02] border border-transparent opacity-60">
              <div className="flex items-center gap-2.5 min-w-0">
                <div className="w-7 h-7 rounded-lg bg-[#9A6324] border border-white/15 flex items-center justify-center text-[10px] font-bold text-amber-100 shrink-0">
                  DT
                </div>
                <span className="text-[11.5px] text-slate-300 whitespace-nowrap">DOFUS Touch</span>
              </div>
              <span className="text-[11px] text-slate-300 whitespace-nowrap">Compte 1</span>
            </div>

            {/* Highlighted DTSync Isolated Account */}
            <div
              className="flex items-center justify-between gap-2 rounded-lg px-2 py-1.5 border"
              style={{
                borderColor: badgeColor,
                backgroundColor: `${badgeColor}22`,
              }}
            >
              <div className="flex items-center gap-2.5 min-w-0">
                <div
                  className="w-7 h-7 rounded-lg border border-white/30 flex items-center justify-center shrink-0 shadow-sm"
                  style={{ backgroundColor: badgeColor }}
                >
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round">
                    <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z" />
                  </svg>
                </div>
                <span className="text-[11.5px] font-semibold text-white whitespace-nowrap">{cloneLabel}</span>
              </div>
              <span
                className="px-1.5 py-0.5 rounded text-[10px] font-semibold text-white shrink-0 whitespace-nowrap"
                style={{ backgroundColor: badgeColor }}
              >
                {c.tapApp}
              </span>
            </div>
          </div>

          {/* Android Action Bar: Just once vs Always */}
          <div className="grid grid-cols-2 gap-2 pt-2 border-t border-white/10">
            <div className="relative rounded-lg border border-emerald-400/75 bg-emerald-500/20 px-2 py-2 text-center">
              <div className="flex items-center justify-center gap-1 text-[11px] font-semibold text-emerald-200 whitespace-nowrap">
                <svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
                  <polyline points="20 6 9 17 4 12" />
                </svg>
                <span>{c.justOnce}</span>
              </div>
              <div className="text-[9.5px] text-emerald-300/80 whitespace-nowrap mt-0.5">{c.justOnceSub}</div>
              <span className="absolute -top-2 -right-1 w-4 h-4 rounded-full bg-emerald-500 text-[#052E16] text-[9.5px] font-bold shadow flex items-center justify-center tabular-nums">
                2
              </span>
            </div>

            <div className="rounded-lg border border-rose-500/25 bg-rose-500/[0.06] px-2 py-2 text-center opacity-60">
              <div className="text-[11px] font-medium text-rose-300 line-through whitespace-nowrap">{c.always}</div>
              <div className="text-[9.5px] text-rose-300/70 whitespace-nowrap mt-0.5">{c.alwaysSub}</div>
            </div>
          </div>
        </div>
      </div>
      <p className="text-[11px] text-[var(--text-muted)] text-center leading-snug">{c.caption}</p>
    </div>
  );
};

const BRAND_STEP_KEYS: Record<GuideBrand, string[]> = {
  samsung: ['guide_step_sam_1', 'guide_step_sam_2', 'guide_step_sam_3', 'guide_step_sam_4'],
  xiaomi: ['guide_step_xiao_1', 'guide_step_xiao_2', 'guide_step_xiao_3', 'guide_step_xiao_4'],
  pixel: ['guide_step_pix_1', 'guide_step_pix_2', 'guide_step_pix_3', 'guide_step_pix_4'],
  honor: ['guide_step_hon_1', 'guide_step_hon_2', 'guide_step_hon_3', 'guide_step_hon_4'],
};

const UsbDebugTestBanner: React.FC<{
  status: UsbDebugStatus;
  isTesting: boolean;
  onTest: () => void;
  tutorialOpen: boolean;
  onToggleTutorial: () => void;
  t: (k: string, fallback?: string) => string;
}> = ({ status, isTesting, onTest, tutorialOpen, onToggleTutorial, t }) => {
  const isReady = status.state === 'usb_ready';
  const isWifi = status.state === 'wifi_only';
  const isWarn = status.state === 'unauthorized' || status.state === 'offline';

  const toneClass = isReady
    ? 'bg-emerald-500/12 border-emerald-500/40'
    : isWifi
      ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
      : isWarn
        ? 'bg-amber-500/12 border-amber-500/45'
        : 'bg-rose-500/10 border-rose-500/35';

  const titleText = isReady
    ? t('usb_banner_ready', 'Débogage USB activé et prêt')
    : isWifi
      ? t('usb_banner_wifi', 'Connecté en Wi-Fi (câble USB non branché)')
      : isWarn
        ? t('usb_banner_warn', 'Autorisation USB en attente sur la tablette')
        : t('usb_banner_none', 'Débogage USB non activé (ou câble uniquement charge)');

  return (
    <div
      id="usb-debug-test-banner"
      className={`rounded-xl border px-3.5 py-2.5 flex items-center justify-between gap-3 ${toneClass}`}
    >
      <div className="flex items-start gap-2.5 min-w-0">
        <div className="mt-0.5 shrink-0">
          {isReady ? (
            <IconCheck size={15} className="text-emerald-300" />
          ) : isWifi ? (
            <IconWifi size={15} className="text-[var(--accent)]" />
          ) : (
            <IconAlertTriangle size={15} className={isWarn ? 'text-amber-300' : 'text-rose-300'} />
          )}
        </div>
        <div className="min-w-0">
          <div className="text-[12.5px] font-semibold text-[var(--text-primary)]">{titleText}</div>
          <div className="selectable-text text-[11.5px] text-[var(--text-secondary)] leading-snug mt-0.5">
            {status.detail}
          </div>
        </div>
      </div>

      <div className="flex items-center gap-1.5 shrink-0">
        <button
          type="button"
          onClick={onToggleTutorial}
          className="px-2.5 py-1.5 rounded-md text-[11px] font-medium bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer whitespace-nowrap"
        >
          {tutorialOpen
            ? t('usb_hide_tuto', 'Masquer tuto')
            : t('usb_show_tuto', 'Voir tuto USB')}
        </button>
        <button
          id="btn-test-usb-debug"
          type="button"
          disabled={isTesting}
          onClick={onTest}
          className="px-2.5 py-1.5 rounded-md text-[11px] font-semibold bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-strong)] text-[var(--text-primary)] flex items-center gap-1.5 cursor-pointer whitespace-nowrap"
        >
          <IconRefresh size={12} className={isTesting ? 'animate-spin' : ''} />
          <span>{isTesting ? t('usb_testing', 'Test...') : t('usb_test_btn', 'Tester USB')}</span>
        </button>
      </div>
    </div>
  );
};

const UsbBrandTutorialBlock: React.FC<{
  guideBrand: GuideBrand;
  setGuideBrand: (b: GuideBrand) => void;
  t: (k: string, fallback?: string) => string;
}> = ({ guideBrand, setGuideBrand, t }) => (
  <div className="flex flex-col gap-2.5">
    <div className="flex items-center gap-1.5 flex-wrap">
      {(
        [
          { id: 'samsung', label: 'Samsung' },
          { id: 'xiaomi', label: 'Xiaomi / HyperOS' },
          { id: 'pixel', label: 'Google Pixel / Stock' },
          { id: 'honor', label: 'Honor / Huawei' },
        ] as { id: GuideBrand; label: string }[]
      ).map((b) => (
        <button
          key={b.id}
          id={`btn-guide-${b.id}`}
          type="button"
          onClick={() => setGuideBrand(b.id)}
          className={`px-3 py-1.5 rounded-md text-[12px] font-medium border cursor-pointer ${
            guideBrand === b.id
              ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
              : 'bg-[var(--bg-card)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
          }`}
        >
          {b.label}
        </button>
      ))}
    </div>

    <div className="flex flex-col gap-1.5">
      {BRAND_STEP_KEYS[guideBrand].map((key, idx) => (
        <div
          key={key}
          className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] px-3 py-2 flex items-start gap-2.5"
        >
          <span className="w-5 h-5 rounded-full bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[11px] font-semibold text-[var(--accent)] flex items-center justify-center shrink-0 mt-0.5">
            {idx + 1}
          </span>
          <span
            className="text-[12.5px] leading-relaxed text-[var(--text-primary)]"
            dangerouslySetInnerHTML={{ __html: t(key) }}
          />
        </div>
      ))}
    </div>

    <div className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] px-3 py-2 text-[11.5px] text-[var(--text-secondary)] leading-relaxed">
      {t('usb_guide_hint')}
    </div>
  </div>
);

export const Modals: React.FC = () => {
  const { lang, t } = useI18n();
  const {
    activeModal,
    closeModal,
    guideBrand,
    setGuideBrand,
    createClone,
    selectedAlmanaxDay,
    almanaxMultiplier,
    wifiTabMode,
    setWifiTabMode,
    wifiDetectedIp,
    wifiPairIp,
    setWifiPairIp,
    wifiPort,
    setWifiPort,
    wifiPairCode,
    setWifiPairCode,
    wifiPairPort,
    setWifiPairPort,
    detectWifiIp,
    connectWifiDirect,
    pairWirelessDebugging,
    regenerateQrCode,
    qrData,
    qrStatus,
    savedDevices,
    connectSavedDevice,
    deleteSavedDevice,
    lanScanResults,
    isScanningLan,
    startLanDeviceScan,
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
    cloneTipSlot,
    dismissCloneTip,
    sendAction,
    showToast,
    diagnosticReport,
    isRunningDiagnostic,
    runHardwareDiagnostic,
    usbDebugStatus,
    isTestingUsb,
    checkUsbDebugging,
    isWifiMode,
    openWifiConnectModal,
    cycleHotkey,
    slotHotkeys,
  } = useDtsync();

  const [teamName, setTeamName] = useState('');
  const [teamIcon, setTeamIcon] = useState('⚔️');
  const [teamMembers, setTeamMembers] = useState<TeamMember[]>([]);
  const [presetNameInput, setPresetNameInput] = useState('');
  const [showUsbTutoInModal, setShowUsbTutoInModal] = useState(false);
  const usbTutoInitKeyRef = useRef<string>('');

  const effectiveUsbStatus: UsbDebugStatus = usbDebugStatus || {
    state: 'not_detected',
    model: '',
    usb_serial: '',
    wifi_serial: '',
    detail: 'Débogage USB non activé ou aucun câble data détecté.',
  };

  const tRef = React.useRef(t);
  tRef.current = t;

  useEffect(() => {
    if (!activeModal) return;
    const prevFocused = document.activeElement as HTMLElement | null;
    const getFocusable = (dialog: HTMLElement) =>
      Array.from(
        dialog.querySelectorAll<HTMLElement>(
          'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
        ),
      ).filter((el) => el.offsetParent !== null || dialog.contains(el));

    const rafId = window.requestAnimationFrame(() => {
      const dialog = document.querySelector<HTMLElement>('.modal-backdrop [role="dialog"]');
      if (!dialog) return;
      const list = getFocusable(dialog);
      if (list.length > 0 && !dialog.contains(document.activeElement)) {
        list[0].focus();
      }
    });

    const onKeyTrap = (e: KeyboardEvent) => {
      const dialog = document.querySelector<HTMLElement>('.modal-backdrop [role="dialog"]');
      if (!dialog) return;
      if (e.key === 'Tab') {
        const list = getFocusable(dialog);
        if (list.length === 0) return;
        const first = list[0];
        const last = list[list.length - 1];
        const active = document.activeElement as HTMLElement | null;
        if (e.shiftKey) {
          if (!active || active === first || !dialog.contains(active)) {
            e.preventDefault();
            last.focus();
          }
        } else if (!active || active === last || !dialog.contains(active)) {
          e.preventDefault();
          first.focus();
        }
      }
    };

    window.addEventListener('keydown', onKeyTrap, true);
    return () => {
      window.cancelAnimationFrame(rafId);
      window.removeEventListener('keydown', onKeyTrap, true);
      if (prevFocused && typeof prevFocused.focus === 'function') {
        prevFocused.focus();
      }
    };
  }, [activeModal]);

  useEffect(() => {
    const contextKey =
      activeModal === 'usb-guide'
        ? 'usb-guide'
        : activeModal === 'wifi'
          ? `wifi:${wifiTabMode}`
          : '';
    if (!contextKey) {
      usbTutoInitKeyRef.current = '';
      return;
    }
    if (usbTutoInitKeyRef.current === contextKey) {
      return;
    }
    usbTutoInitKeyRef.current = contextKey;
    if (activeModal === 'usb-guide') {
      const shouldExpand =
        effectiveUsbStatus.state !== 'usb_ready' && effectiveUsbStatus.state !== 'wifi_only';
      setShowUsbTutoInModal(shouldExpand);
    } else if (activeModal === 'wifi') {
      setShowUsbTutoInModal(
        wifiTabMode === 'auto' &&
          (effectiveUsbStatus.state === 'not_detected' ||
            effectiveUsbStatus.state === 'unauthorized'),
      );
    }
  }, [activeModal, wifiTabMode, effectiveUsbStatus.state]);

  useEffect(() => {
    if (wifiDetectedIp && !wifiPairIp) {
      setWifiPairIp(wifiDetectedIp);
    }
  }, [wifiDetectedIp, wifiPairIp, setWifiPairIp]);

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

  const isGuideAccountModal = activeModal === 'account-guide';
  const activeWifiSerial =
    effectiveUsbStatus.wifi_serial ||
    multiDevices.find((d) => d.is_connected && d.serial.includes(':'))?.serial ||
    '';
  const hasWifiConnected = isWifiMode || Boolean(activeWifiSerial);

  return (
    <>
      {/* 1. USB Debugging Guide Modal (Houses live USB test + brand tabs) */}
      {activeModal === 'usb-guide' && (
        <div className="modal-backdrop" onClick={closeModal}>
          <div
            id="usb-guide-modal"
            role="dialog"
            aria-modal="true"
            aria-labelledby="usb-guide-modal-title"
            className="modal-panel max-w-2xl"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between">
              <div className="flex items-center gap-2.5 min-w-0">
                <IconBook size={17} className="text-[var(--accent)]" />
                <div>
                  <h3 id="usb-guide-modal-title" className="text-[15px] font-semibold text-[var(--text-primary)]">
                    {t('usb_guide_title', "Test & Guide d'activation du Débogage USB")}
                  </h3>
                  <p className="text-[12px] text-[var(--text-secondary)] mt-0.5">
                    {t(
                      'usb_guide_subtitle',
                      'Vérifie automatiquement si le débogage USB est prêt ou affiche le tutoriel',
                    )}
                  </p>
                </div>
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

            <div className="modal-body-content p-4 flex flex-col gap-3 text-[13px] text-[var(--text-secondary)] leading-relaxed">
              <UsbDebugTestBanner
                status={effectiveUsbStatus}
                isTesting={isTestingUsb}
                onTest={checkUsbDebugging}
                tutorialOpen={showUsbTutoInModal}
                onToggleTutorial={() => setShowUsbTutoInModal((v) => !v)}
                t={t}
              />

              {showUsbTutoInModal ? (
                <UsbBrandTutorialBlock
                  guideBrand={guideBrand}
                  setGuideBrand={setGuideBrand}
                  t={t}
                />
              ) : (
                <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] px-3.5 py-2.5 flex items-center justify-between gap-3 text-[12px]">
                  <span>
                    {t(
                      'usb_ready_switch_wifi',
                      'Cet appareil est déjà prêt. Vous pouvez lancer le jeu ou passer en Wi-Fi sans fil.',
                    )}
                  </span>
                  <button
                    type="button"
                    onClick={() => openWifiConnectModal('auto')}
                    className="px-3 py-1.5 rounded-md text-[11.5px] font-semibold bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] flex items-center gap-1.5 cursor-pointer shrink-0"
                  >
                    <IconWifi size={13} />
                    <span>{t('usb_switch_wifi_btn', 'Passer en Wi-Fi')}</span>
                  </button>
                </div>
              )}
            </div>

            <div className="px-4 py-2.5 border-t border-[var(--border-subtle)] flex items-center justify-between gap-2">
              <button
                type="button"
                onClick={() => setShowUsbTutoInModal((v) => !v)}
                className="px-3 py-1.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
              >
                {showUsbTutoInModal
                  ? t('usb_hide_tuto', 'Masquer le tutoriel')
                  : t('usb_other_tuto_btn', 'Configurer un autre appareil (Tutoriel)')}
              </button>
              <button
                type="button"
                onClick={closeModal}
                className="px-4 py-2 rounded-md text-[12.5px] font-semibold bg-[var(--cta-bg)] text-[var(--cta-text)] cursor-pointer"
              >
                {t('usb_guide_close_btn', "✓ J'ai compris, fermer")}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* 2. Multi-Account / 4-Account Cloning / Island Guide Modal */}
      {isGuideAccountModal && (
        <div className="modal-backdrop" onClick={closeModal}>
          <div
            id="account-guide-modal"
            role="dialog"
            aria-modal="true"
            className="modal-panel max-w-4xl"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-4 py-2.5 border-b border-[var(--border-subtle)] flex items-center justify-between">
              <h3 className="text-[15px] font-semibold text-[var(--text-primary)]">
                Architecture Multi-Comptes (Jusqu’à 4 Comptes)
              </h3>
              <button
                type="button"
                onClick={closeModal}
                className="w-7 h-7 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
              >
                ✕
              </button>
            </div>
            <div className="modal-body-content p-3.5 flex flex-col gap-2.5 text-[12.5px]">
              <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3 text-[var(--text-secondary)] space-y-1">
                <div className="text-[13.5px] font-semibold text-[var(--text-primary)]">
                  Profils attachés simultanés vs Second Espace
                </div>
                <p className="text-[12.5px] text-[var(--text-secondary)] leading-[1.5]">
                  Android permet d&apos;ouvrir jusqu&apos;à 4 comptes côte à côte via le profil
                  principal, le profil professionnel natif (Island / Shelter / Dual App) qui garde
                  l&apos;APK Play Store 100 % intact (recommandé pour la conformité CGU), et, en
                  repli, les emplacements isolés générés localement (identifiant/signature locale
                  modifiés). Évitez le Second Espace complet qui masque les autres fenêtres.
                </p>
              </div>

              <div className="grid grid-cols-2 gap-2.5">
                <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3">
                  <div className="text-[13px] font-semibold text-[var(--accent)] mb-1">
                    Compte 1 · Application officielle
                  </div>
                  <p className="text-[12px] text-[var(--text-secondary)] leading-[1.45]">
                    Version officielle Play Store installée sur le profil principal.
                  </p>
                </div>

                <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3 flex flex-col justify-between gap-2">
                  <div>
                    <div className="text-[13px] font-semibold text-[var(--text-primary)] mb-1">
                      Compte 2 · Profil secondaire / isolé
                    </div>
                    <p className="text-[12px] text-[var(--text-secondary)] leading-[1.45]">
                      Deuxième emplacement isolé généré ou profil secondaire Android.
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => {
                      closeModal();
                      createClone(undefined, 2);
                    }}
                    className="px-3 py-1 rounded text-[12px] font-semibold bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer"
                  >
                    Préparer Compte 2
                  </button>
                </div>

                <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3 flex flex-col justify-between gap-2">
                  <div>
                    <div className="text-[13px] font-semibold text-[var(--text-primary)] mb-1">
                      Compte 3 · Emplacement isolé
                    </div>
                    <p className="text-[12px] text-[var(--text-secondary)] leading-[1.45]">
                      Troisième session indépendante préparée automatiquement.
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => {
                      closeModal();
                      createClone(undefined, 3);
                    }}
                    className="px-3 py-1 rounded text-[12px] font-semibold bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer"
                  >
                    Préparer Compte 3
                  </button>
                </div>

                <div className="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3 flex flex-col justify-between gap-2">
                  <div>
                    <div className="text-[13px] font-semibold text-[var(--text-primary)] mb-1">
                      Compte 4 · Emplacement isolé
                    </div>
                    <p className="text-[12px] text-[var(--text-secondary)] leading-[1.45]">
                      Quatrième session isolée pour une équipe complète de 4 personnages.
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => {
                      closeModal();
                      createClone(undefined, 4);
                    }}
                    className="px-3 py-1 rounded text-[12px] font-semibold bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer"
                  >
                    Préparer Compte 4
                  </button>
                </div>
              </div>

              <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--accent-border)] p-3.5 grid grid-cols-1 md:grid-cols-12 gap-3.5 items-center">
                <div className="md:col-span-6 flex flex-col gap-2.5">
                  <div className="flex items-center justify-between gap-2">
                    <div className="text-[13px] font-semibold text-[var(--text-primary)]">
                      1re connexion d&apos;un compte additionnel
                    </div>
                    <button
                      type="button"
                      onClick={() => {
                        sendAction('clear_oauth_defaults');
                        showToast(t('toast_adb_prefs_reset', 'Préférences ADB réinitialisées'), 'success');
                      }}
                      className="px-2.5 py-1 rounded text-[11px] font-medium bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer shrink-0"
                    >
                      {t('btn_reset_adb_prefs', 'Réinitialiser via ADB')}
                    </button>
                  </div>
                  <p className="text-[12px] text-[var(--text-secondary)] leading-[1.55]">
                    1. Ouvrez le jeu sur votre tablette et authentifiez-vous directement dans la page officielle Ankama (DTSync n&apos;a jamais accès à vos identifiants).
                  </p>
                  <p className="text-[12px] text-[var(--text-secondary)] leading-[1.55]">
                    2. Dans la fenêtre Android <strong className="text-[var(--text-primary)]">Ouvrir avec</strong>, sélectionnez d&apos;abord votre application <strong className="text-[var(--text-primary)]">DOFUS Touch #1 / #2 / #3</strong> puis appuyez sur <strong className="text-emerald-300">« Une seule fois / Just once »</strong> (jamais « Toujours »).
                  </p>
                  <p className="text-[12px] text-[var(--text-muted)] leading-[1.5]">
                    Déjà cliqué « Toujours » par erreur ? Sur la tablette :{' '}
                    <strong className="text-[var(--text-primary)]">
                      Paramètres &gt; Applications &gt; ⋮ &gt; Réinitialiser les préférences d&apos;applications
                    </strong>{' '}
                    (aucune donnée n&apos;est perdue).
                  </p>
                </div>
                <div className="md:col-span-6">
                  <AndroidOAuthChooserPreview
                    cloneLabel="DOFUS Touch #1"
                    badgeColor="#00B894"
                    lang={lang}
                    compact
                  />
                </div>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* 3. Wi-Fi Connect / QR / USB / 6-digit Modal */}
      {activeModal === 'wifi' && (
        <div className="modal-backdrop" onClick={closeModal}>
          <div
            id="wifi-connect-modal"
            role="dialog"
            aria-modal="true"
            aria-labelledby="wifi-connect-modal-title"
            className="modal-panel max-w-2xl"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex items-center justify-between">
              <div className="flex items-center gap-2">
                <IconWifi size={16} className="text-[var(--accent)]" />
                <h3 id="wifi-connect-modal-title" className="text-[14.5px] font-semibold text-[var(--text-primary)]">
                  {t('wifi_modal_title', 'Connexion Wi-Fi sans fil')}
                </h3>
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

            <div className="modal-body-content p-4 flex flex-col gap-3.5 text-[12px]">
              {/* Top Live USB Debug Test + inline Tutorial when relevant (never frighten QR/6-digit users with missing USB cable warning) */}
              {(wifiTabMode === 'auto' || effectiveUsbStatus.state !== 'not_detected') && (
                <UsbDebugTestBanner
                  status={effectiveUsbStatus}
                  isTesting={isTestingUsb}
                  onTest={checkUsbDebugging}
                  tutorialOpen={showUsbTutoInModal}
                  onToggleTutorial={() => setShowUsbTutoInModal((v) => !v)}
                  t={t}
                />
              )}

              {showUsbTutoInModal && (
                <div className="rounded-xl bg-[var(--bg-inset)] border border-[var(--border-subtle)] p-3 flex flex-col gap-2">
                  <div className="text-[12px] font-semibold text-[var(--text-primary)]">
                    Tutoriel : activer le Débogage USB sur votre tablette
                  </div>
                  <UsbBrandTutorialBlock
                    guideBrand={guideBrand}
                    setGuideBrand={setGuideBrand}
                    t={t}
                  />
                </div>
              )}

              {/* Method Tabs: 1. QR Code (Default & Easiest) -> 2. USB Cable -> 3. 6-digit Code (Last) */}
              <div className="grid grid-cols-3 gap-1.5 border-b border-[var(--border-subtle)] pb-2.5">
                {(
                  [
                    {
                      id: 'qr',
                      label: '1. QR Code (Le plus facile)',
                      btnId: 'btn-wifi-tab-qr',
                      icon: <IconQrCode size={13} />,
                    },
                    {
                      id: 'auto',
                      label: '2. Câble USB (1 clic)',
                      btnId: 'btn-wifi-tab-usb',
                      icon: <IconUsb size={13} />,
                    },
                    {
                      id: 'manual',
                      label: '3. Code à 6 chiffres',
                      btnId: 'btn-wifi-tab-manual',
                      icon: <IconWifi size={13} />,
                    },
                  ] as { id: WifiTabMode; label: string; btnId?: string; icon: React.ReactNode }[]
                ).map((tab) => (
                  <button
                    key={tab.id}
                    id={tab.btnId}
                    type="button"
                    onClick={() => {
                      setWifiTabMode(tab.id);
                      if (tab.id === 'qr') regenerateQrCode();
                    }}
                    className={`px-2.5 py-2 rounded-md text-[11.5px] font-medium border flex items-center justify-center gap-1.5 cursor-pointer transition-colors ${
                      wifiTabMode === tab.id
                        ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)] font-semibold'
                        : 'bg-[var(--bg-card)] border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                    }`}
                  >
                    {tab.icon}
                    <span className="truncate">{tab.label}</span>
                  </button>
                ))}
              </div>

              {/* 1. QR Code Tab (First & Default) */}
              {wifiTabMode === 'qr' && (
                <div
                  id="tab-wifi-qr-content"
                  className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-4 grid grid-cols-1 sm:grid-cols-12 gap-4 items-center"
                >
                  <div className="sm:col-span-5 flex flex-col items-center gap-2.5">
                    <div
                      id="wifi-qr-svg-container"
                      className="w-40 h-40 rounded-xl bg-white p-2 flex items-center justify-center border border-[var(--border-strong)]"
                    >
                      {qrData?.svg ? (
                        <img
                          src={`data:image/svg+xml;utf8,${encodeURIComponent(qrData.svg)}`}
                          alt="QR Code ADB"
                          className="w-full h-full object-contain"
                        />
                      ) : (
                        <span className="text-[11px] text-slate-600">Génération du QR...</span>
                      )}
                    </div>

                    <div className="flex items-center gap-2 text-[11px]">
                      <span className="px-2 py-0.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--accent)]">
                        {qrStatus === 'waiting'
                          ? 'En attente de scan'
                          : qrStatus === 'pairing'
                            ? 'Appairage...'
                            : qrStatus === 'connecting'
                              ? 'Connexion...'
                              : qrStatus === 'success'
                                ? 'Connecté !'
                                : 'Erreur scan'}
                      </span>
                      <button
                        type="button"
                        onClick={regenerateQrCode}
                        className="px-2.5 py-1 rounded bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] flex items-center gap-1 cursor-pointer"
                      >
                        <IconRefresh size={11} />
                        <span>Régénérer QR</span>
                      </button>
                    </div>
                  </div>

                  <div className="sm:col-span-7 flex flex-col gap-2 text-left">
                    <div className="text-[13px] font-semibold text-[var(--text-primary)]">
                      Méthode la plus simple (Android 11+)
                    </div>
                    <div className="text-[12px] text-[var(--text-secondary)] flex flex-col gap-1.5 leading-relaxed">
                      <div>
                        <strong className="text-[var(--text-primary)]">1.</strong> Sur votre tablette,
                        allez dans{' '}
                        <strong className="text-[var(--text-primary)]">
                          Paramètres &gt; Options pour les développeurs
                        </strong>
                        .
                      </div>
                      <div>
                        <strong className="text-[var(--text-primary)]">2.</strong> Activez{' '}
                        <strong className="text-[var(--text-primary)]">Débogage sans fil</strong>{' '}
                        puis touchez le texte pour entrer dans son menu.
                      </div>
                      <div>
                        <strong className="text-[var(--text-primary)]">3.</strong> Appuyez sur{' '}
                        <strong className="text-[var(--accent)]">
                          « Associer l&apos;appareil avec un code QR »
                        </strong>{' '}
                        et visez ce carré pour appairer automatiquement.
                      </div>
                    </div>
                    <div className="text-[11px] text-[var(--text-muted)] pt-1">
                      Astuce : le PC et la tablette doivent être sur le même Wi-Fi.
                    </div>
                  </div>
                </div>
              )}

              {/* 2. USB Cable -> Click -> Unplug Tab */}
              {wifiTabMode === 'auto' && (
                <div className="flex flex-col gap-3">
                  <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-4 flex flex-col gap-3">
                    <div className="text-[13px] font-semibold text-[var(--text-primary)]">
                      Passer en Wi-Fi avec votre câble USB en 3 clics, puis débrancher
                    </div>

                    <div className="flex flex-col gap-1.5 text-[12px] text-[var(--text-secondary)] leading-relaxed">
                      <div>
                        <strong className="text-[var(--text-primary)]">1.</strong> Branchez le câble
                        USB entre votre PC et votre tablette (le bandeau en haut doit afficher{' '}
                        <strong className="text-emerald-300">Débogage USB activé</strong>).
                      </div>
                      <div>
                        <strong className="text-[var(--text-primary)]">2.</strong> Cliquez sur le
                        bouton{' '}
                        <strong className="text-[var(--accent)]">
                          Activer le Wi-Fi maintenant
                        </strong>{' '}
                        ci-dessous.
                      </div>
                      <div>
                        <strong className="text-[var(--text-primary)]">3.</strong> Dès que la
                        confirmation verte apparaît,{' '}
                        <strong className="text-[var(--text-primary)]">
                          vous pouvez débrancher le câble USB
                        </strong>{' '}
                        et jouer sans fil.
                      </div>
                    </div>

                    <div className="pt-1 flex items-center gap-2 flex-wrap">
                      {hasWifiConnected && (
                        <div className="w-full rounded-lg bg-emerald-500/12 border border-emerald-500/40 px-3 py-2 flex items-center justify-between gap-2">
                          <span className="text-[12px] font-medium text-emerald-200">
                            Wi-Fi actif ({activeWifiSerial || 'connecté'}) : vous pouvez débrancher le
                            câble USB.
                          </span>
                          <button
                            type="button"
                            onClick={() => sendAction('disconnect_wifi')}
                            className="px-2.5 py-1 rounded text-[11px] font-medium bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer shrink-0"
                          >
                            Couper le Wi-Fi
                          </button>
                        </div>
                      )}

                      <button
                        id="btn-enable-wifi-usb-modal"
                        type="button"
                        onClick={() => sendAction('enable_wifi_mode')}
                        disabled={effectiveUsbStatus.state !== 'usb_ready'}
                        className={`px-3.5 py-2 rounded-lg text-[12px] font-semibold flex items-center gap-1.5 transition-colors ${
                          effectiveUsbStatus.state === 'usb_ready'
                            ? 'bg-[var(--cta-bg)] text-[var(--cta-text)] hover:bg-[var(--cta-bg-hover)] cursor-pointer'
                            : 'bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-muted)] opacity-60 cursor-not-allowed'
                        }`}
                      >
                        <IconWifi size={14} />
                        <span>Activer le Wi-Fi maintenant (puis débrancher)</span>
                      </button>

                      {effectiveUsbStatus.state !== 'usb_ready' && (
                        <button
                          type="button"
                          onClick={checkUsbDebugging}
                          className="px-3 py-2 rounded-lg text-[11.5px] font-medium bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer"
                        >
                          Retester le câble USB
                        </button>
                      )}
                    </div>
                  </div>

                  {/* LAN Scanner kept neatly right below */}
                  <div
                    id="wifi-scan-section"
                    className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3.5 flex flex-col gap-2.5"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <div>
                        <div className="font-semibold text-[var(--text-primary)]">
                          Rechercher sur le réseau Wi-Fi local (mDNS &amp; Port 5555)
                        </div>
                        <div className="text-[11px] text-[var(--text-muted)]">
                          Retrouve une tablette qui a déjà activé le Wi-Fi sur le même réseau
                        </div>
                      </div>

                      <div className="flex items-center gap-1.5 shrink-0">
                        <button
                          type="button"
                          onClick={detectWifiIp}
                          className="px-2.5 py-1.5 rounded-md text-[11px] bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
                        >
                          IP USB
                        </button>
                        <button
                          id="btn-scan-lan"
                          type="button"
                          onClick={startLanDeviceScan}
                          disabled={isScanningLan}
                          className="px-3 py-1.5 rounded-md text-[11px] font-semibold bg-[var(--bg-inset)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-strong)] text-[var(--text-primary)] flex items-center gap-1.5 cursor-pointer"
                        >
                          <IconSearch size={12} />
                          <span>{isScanningLan ? 'Analyse LAN...' : 'Scanner le réseau'}</span>
                        </button>
                      </div>
                    </div>

                    <div id="lan-devices-container" className="flex flex-col gap-1.5">
                      {lanScanResults.length === 0 ? (
                        <div className="text-[11px] text-[var(--text-muted)] py-1">
                          Aucun appareil détecté pour le moment. Utilisez « Activer le Wi-Fi
                          maintenant » ci-dessus ou lancez un scan.
                        </div>
                      ) : (
                        lanScanResults.map((item) => (
                          <div
                            key={`${item.ip}:${item.adb_port}`}
                            className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] px-3 py-2 flex items-center justify-between gap-2"
                          >
                            <div className="min-w-0">
                              <div className="font-semibold text-[var(--text-primary)] truncate">
                                {item.mdns_name || item.vendor || item.ip}
                              </div>
                              <div className="text-[10.5px] text-[var(--text-muted)] tabular-nums">
                                {item.ip}:{item.adb_port}{' '}
                                {item.latency_ms ? `• ${item.latency_ms}ms` : ''}
                              </div>
                            </div>
                            <div className="flex items-center gap-1.5">
                              <button
                                type="button"
                                onClick={() => {
                                  setWifiPairIp(item.ip);
                                  setWifiPort(String(item.adb_port || 5555));
                                  setWifiTabMode('manual');
                                }}
                                className="px-2 py-1 rounded text-[10.5px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
                              >
                                Remplir IP
                              </button>
                              <button
                                type="button"
                                onClick={() => connectWifiDirect(item.ip, item.adb_port || 5555)}
                                className="px-2.5 py-1 rounded text-[10.5px] font-semibold bg-[var(--bg-card)] border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer"
                              >
                                {t('btn_connect', 'Connecter')}
                              </button>
                            </div>
                          </div>
                        ))
                      )}
                    </div>
                  </div>
                </div>
              )}

              {/* 3. Manual 6-digit Pairing Tab (Last, with step-by-step tutorial) */}
              {wifiTabMode === 'manual' && (
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    pairWirelessDebugging(
                      wifiPairIp,
                      parseInt(wifiPairPort || '37000', 10),
                      wifiPairCode,
                      parseInt(wifiPort || '5555', 10),
                    );
                  }}
                  className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-4 flex flex-col gap-3"
                >
                  <div className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] p-3 flex flex-col gap-1.5 text-[12px] text-[var(--text-secondary)] leading-relaxed">
                    <div className="font-semibold text-[var(--text-primary)]">
                      Comment obtenir le code à 6 chiffres sur votre tablette ?
                    </div>
                    <div>
                      <strong className="text-[var(--text-primary)]">1.</strong> Ouvrez{' '}
                      <strong className="text-[var(--text-primary)]">
                        Paramètres &gt; Options développeur &gt; Débogage sans fil
                      </strong>{' '}
                      (touchez le texte du menu, pas uniquement l&apos;interrupteur).
                    </div>
                    <div>
                      <strong className="text-[var(--text-primary)]">2.</strong> Touchez{' '}
                      <strong className="text-[var(--accent)]">
                        « Associer l&apos;appareil avec un code d&apos;association »
                      </strong>
                      .
                    </div>
                    <div>
                      <strong className="text-[var(--text-primary)]">3.</strong> Une fenêtre affiche{' '}
                      <strong className="text-[var(--text-primary)]">IP:Port</strong> (ex.{' '}
                      <code>192.168.1.45:37451</code>) et un{' '}
                      <strong className="text-[var(--text-primary)]">Code à 6 chiffres</strong> :
                      recopiez-les ci-dessous sans fermer la fenêtre Android.
                    </div>
                  </div>

                  <div className="grid grid-cols-3 gap-2">
                    <div>
                      <label htmlFor="wifi-pair-ip" className="block text-[11px] text-[var(--text-muted)] mb-1">
                        Adresse IP
                      </label>
                      <input
                        id="wifi-pair-ip"
                        type="text"
                        value={wifiPairIp}
                        onChange={(e) => setWifiPairIp(e.target.value)}
                        placeholder="192.168.1.45"
                        className="w-full h-8 px-2.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] font-mono text-[12px]"
                      />
                    </div>
                    <div>
                      <label htmlFor="wifi-pair-port" className="block text-[11px] text-[var(--text-muted)] mb-1">
                        Port d&apos;appairage
                      </label>
                      <input
                        id="wifi-pair-port"
                        type="text"
                        value={wifiPairPort}
                        onChange={(e) => setWifiPairPort(e.target.value)}
                        placeholder="37451"
                        className="w-full h-8 px-2.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] font-mono text-[12px]"
                      />
                    </div>
                    <div>
                      <label htmlFor="wifi-pair-code" className="block text-[11px] text-[var(--text-muted)] mb-1">
                        Code à 6 chiffres
                      </label>
                      <input
                        id="wifi-pair-code"
                        type="text"
                        value={wifiPairCode}
                        onChange={(e) => setWifiPairCode(e.target.value)}
                        placeholder="482910"
                        className="w-full h-8 px-2.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] font-mono text-[12px]"
                      />
                    </div>
                  </div>

                  <div className="flex items-center gap-2 pt-0.5">
                    <div className="flex items-center gap-1.5">
                      <label htmlFor="wifi-adb-port" className="text-[11px] text-[var(--text-muted)]">Port ADB :</label>
                      <input
                        id="wifi-adb-port"
                        type="text"
                        value={wifiPort}
                        onChange={(e) => setWifiPort(e.target.value)}
                        className="w-20 h-8 px-2 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] font-mono text-[12px]"
                      />
                    </div>

                    <button
                      type="submit"
                      className="ml-auto px-3 py-1.5 rounded-md text-[11.5px] font-semibold bg-[var(--cta-bg)] text-[var(--cta-text)] hover:bg-[var(--cta-bg-hover)] cursor-pointer"
                    >
                      {t('wifi_pair_connect_btn', 'Appairer & Connecter')}
                    </button>

                    <button
                      type="button"
                      onClick={() =>
                        connectWifiDirect(wifiPairIp, parseInt(wifiPort || '5555', 10))
                      }
                      className="px-3 py-1.5 rounded-md text-[11.5px] font-medium bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer"
                    >
                      {t('wifi_direct_connect_btn', 'Connexion Directe')}
                    </button>
                  </div>
                </form>
              )}

              {/* Saved Devices inside Modal */}
              <div
                id="modal-saved-devices-section"
                className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-3.5 flex flex-col gap-2"
              >
                <div className="text-[10.5px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                  {t('saved_devices_title', 'AUTRES APPAREILS ENREGISTRÉS')} ({savedDevices.length})
                </div>
                {savedDevices.length === 0 ? (
                  <div className="text-[11px] text-[var(--text-muted)]">
                    Aucun appareil enregistré.
                  </div>
                ) : (
                  <div className="flex flex-col gap-1.5">
                    {savedDevices.map((sd) => (
                      <div
                        key={sd.id}
                        className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] px-3 py-2 flex items-center justify-between gap-2"
                      >
                        <div>
                          <div className="font-semibold text-[var(--text-primary)]">
                            {sd.name || sd.model || sd.ip}
                          </div>
                          <div className="text-[10.5px] text-[var(--text-muted)] tabular-nums">
                            {sd.ip}:{sd.port}
                          </div>
                        </div>
                        <div className="flex items-center gap-1.5">
                          <button
                            type="button"
                            onClick={() => connectSavedDevice(sd)}
                            className="px-2.5 py-1 rounded text-[11px] font-medium bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--accent)] cursor-pointer"
                          >
                            {t('btn_connect', 'Connecter')}
                          </button>
                          <button
                            type="button"
                            onClick={() => deleteSavedDevice(sd.id)}
                            className="px-2 py-1 rounded text-[11px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-red-400 cursor-pointer"
                          >
                            {t('btn_forget', 'Oublier')}
                          </button>
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            </div>
          </div>
        </div>
      )}

      {/* 4. Team Create / Edit Modal */}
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
                aria-label="Fermer"
                className="w-7 h-7 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
              >
                ✕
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

      {/* 5. Delete Team Confirmation Modal */}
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
                aria-label="Fermer"
                className="w-7 h-7 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
              >
                ✕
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

      {/* 6. Delete Clone Confirmation Modal */}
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
                className="w-7 h-7 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
              >
                ✕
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

      {/* 6b. Remove Device Completely Confirmation Modal */}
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
                className="w-7 h-7 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
              >
                ✕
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

      {/* 7. Save Custom Preset Modal */}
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
                className="w-7 h-7 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
              >
                ✕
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

      {/* 8. Fair-Play Ankama CGU Compliance Modal */}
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
                aria-label="Fermer"
                className="w-7 h-7 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
              >
                ✕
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

      {/* 9. Almanax Day Detail Modal */}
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
                {selectedAlmanaxDay.day_label || selectedAlmanaxDay.date}
              </h3>
              <button
                type="button"
                onClick={closeModal}
                aria-label="Fermer"
                className="w-7 h-7 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
              >
                ✕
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

      {/* 10. Centered Post-Setup First Login Tutorial Modal */}
      {cloneTipSlot !== null && (() => {
        const cloneNum = Math.max(1, cloneTipSlot - 1);
        const cloneLabel = `DOFUS Touch #${cloneNum}`;
        const badgeColor =
          cloneNum === 1 ? '#00B894' : cloneNum === 2 ? '#2563EB' : cloneNum === 3 ? '#7C3AED' : '#D97706';
        return (
          <div className="modal-backdrop" onClick={dismissCloneTip}>
            <div
              id="clone-ready-modal"
              role="dialog"
              aria-modal="true"
              className="modal-panel max-w-3xl"
              onClick={(e) => e.stopPropagation()}
            >
              <div className="px-5 py-3.5 border-b border-[var(--border-subtle)] flex items-center justify-between gap-3">
                <div className="flex items-center gap-3">
                  <span
                    className="w-3.5 h-3.5 rounded-full shrink-0 border border-white/25"
                    style={{ backgroundColor: badgeColor }}
                  />
                  <div>
                    <h3 className="text-[15.5px] font-semibold text-[var(--text-primary)] leading-tight">
                      {cloneLabel} est prêt pour le Compte {cloneTipSlot}
                    </h3>
                    <p className="text-[12px] text-[var(--text-muted)] mt-0.5">
                      Guide de première connexion Ankama (30 secondes, une seule fois)
                    </p>
                  </div>
                </div>
                <button
                  type="button"
                  onClick={dismissCloneTip}
                  aria-label="Fermer"
                  className="w-7 h-7 rounded-md bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] flex items-center justify-center cursor-pointer"
                >
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                    <line x1="18" y1="6" x2="6" y2="18" />
                    <line x1="6" y1="6" x2="18" y2="18" />
                  </svg>
                </button>
              </div>

              <div className="modal-body-content p-5 grid grid-cols-1 md:grid-cols-12 gap-5 items-start text-[13px] text-[var(--text-secondary)]">
                {/* Left Column: Clear 3-Step Guide + Recovery */}
                <div className="md:col-span-6 flex flex-col gap-3">
                  <div className="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-4 flex flex-col gap-3">
                    <div className="text-[13.5px] font-semibold text-[var(--text-primary)]">
                      Comment connecter ce compte sans erreur
                    </div>

                    <div className="flex items-start gap-2.5">
                      <span className="w-5 h-5 rounded-full bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[11px] font-semibold text-[var(--accent)] flex items-center justify-center shrink-0 mt-0.5 tabular-nums">
                        1
                      </span>
                      <p className="text-[var(--text-primary)] leading-snug">
                        Ouvrez <strong className="whitespace-nowrap" style={{ color: badgeColor }}>{cloneLabel}</strong> : la page de connexion officielle Ankama s&apos;ouvre directement sur votre tablette (DTSync n&apos;a jamais accès à vos identifiants).
                      </p>
                    </div>

                    <div className="flex items-start gap-2.5">
                      <span className="w-5 h-5 rounded-full bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[11px] font-semibold text-[var(--accent)] flex items-center justify-center shrink-0 mt-0.5 tabular-nums">
                        2
                      </span>
                      <p className="text-[var(--text-primary)] leading-snug">
                        Lorsque la fenêtre Android <strong>« Ouvrir avec »</strong> s&apos;affiche, touchez d&apos;abord l&apos;icône{' '}
                        <strong className="whitespace-nowrap">{cloneLabel}</strong>, puis appuyez sur{' '}
                        <strong className="text-emerald-300 whitespace-nowrap">« Une seule fois / Just once »</strong>.
                      </p>
                    </div>

                    <div className="flex items-start gap-2.5">
                      <span className="w-5 h-5 rounded-full bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[11px] font-semibold text-[var(--accent)] flex items-center justify-center shrink-0 mt-0.5 tabular-nums">
                        3
                      </span>
                      <p className="text-[var(--text-secondary)] leading-snug">
                        Ne choisissez jamais <strong className="text-[var(--text-primary)]">« Toujours / Always »</strong>. Une fois en jeu, votre session reste enregistrée automatiquement.
                      </p>
                    </div>
                  </div>

                  <div className="rounded-xl bg-[var(--bg-inset)] border border-[var(--border-subtle)] p-3.5 text-[12px] text-[var(--text-secondary)] leading-relaxed">
                    <div className="font-semibold text-[var(--text-primary)] mb-1">
                      Vous avez déjà appuyé sur « Toujours » par erreur ?
                    </div>
                    Sur votre tablette :{' '}
                    <strong className="text-[var(--text-primary)]">
                      Paramètres &gt; Applications &gt; ⋮ &gt; Réinitialiser les préférences d&apos;applications
                    </strong>{' '}
                    (vos données de jeu restent intactes) ou cliquez sur <strong className="text-[var(--text-primary)]">Réinitialiser via ADB</strong> ci-dessous.
                  </div>
                </div>

                {/* Right Column: Miniature Photo / Visual of Android "Just Once" Popup */}
                <div className="md:col-span-6">
                  <AndroidOAuthChooserPreview
                    cloneLabel={cloneLabel}
                    badgeColor={badgeColor}
                    lang={lang}
                  />
                </div>
              </div>

              <div className="px-5 py-3 border-t border-[var(--border-subtle)] flex items-center justify-between gap-2">
                <button
                  type="button"
                  onClick={() => {
                    sendAction('clear_oauth_defaults');
                    showToast(
                      t('toast_android_prefs_reset', 'Préférences Android réinitialisées via ADB'),
                      'success',
                    );
                  }}
                  className="px-3 py-1.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer flex items-center gap-1.5"
                >
                  <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                    <path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" />
                    <path d="M3 3v5h5" />
                  </svg>
                  <span>{t('btn_reset_adb_prefs', 'Réinitialiser via ADB')}</span>
                </button>
                <button
                  type="button"
                  onClick={dismissCloneTip}
                  className="px-5 py-2 rounded-md text-[13px] font-semibold bg-[var(--cta-bg)] text-[var(--cta-text)] cursor-pointer"
                >
                  Compris, c&apos;est parti
                </button>
              </div>
            </div>
          </div>
        );
      })()}

      {/* 11. Hardware Health & Diagnostic 1-Click Modal */}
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
                className="w-7 h-7 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
              >
                ✕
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

            <div className="px-4 py-2.5 border-t border-[var(--border-subtle)] flex items-center justify-between">
              <button
                type="button"
                onClick={runHardwareDiagnostic}
                className="px-3 py-1.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] cursor-pointer"
              >
                {t('diag_retest', "Relancer l'analyse")}
              </button>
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

      {/* 12. Keyboard & Mouse Shortcuts Overview Modal ('?') */}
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
                ✕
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

      <ToastOverlay />
    </>
  );
};

const ToastOverlay: React.FC = () => {
  const { t } = useI18n();
  const { toasts, dismissToast } = useDtsyncToasts();
  const { isLogsOpen, logsHeight } = useDtsyncLogs();

  return (
    <div
      id="toast-container"
      aria-live="polite"
      style={{ bottom: isLogsOpen ? `${Math.min(logsHeight + 52, 420)}px` : '44px' }}
      className="fixed right-[18px] z-[1100] flex flex-col gap-2 pointer-events-none max-w-sm transition-[bottom] duration-150"
    >
      {toasts.map((toast) => (
        <div
          key={toast.id}
          role="status"
          className="pointer-events-auto rounded-lg bg-[var(--bg-panel)] border border-[var(--border-strong)] px-3 py-2 shadow-xl flex items-center gap-2 text-[11.5px] text-[var(--text-primary)]"
        >
          <span
            className={`w-2 h-2 rounded-full shrink-0 ${
              toast.type === 'success'
                ? 'bg-[var(--status-ok)]'
                : toast.type === 'warn'
                  ? 'bg-[var(--status-warn)]'
                  : 'bg-[var(--accent)]'
            }`}
          />
          <span className="flex-1 min-w-0">{toast.message}</span>
          {toast.actions && toast.actions.length > 0 && (
            <div className="flex items-center gap-1 shrink-0">
              {toast.actions.map((act) => (
                <button
                  key={act.label}
                  type="button"
                  onClick={() => {
                    act.onClick();
                    dismissToast(toast.id);
                  }}
                  className="px-2 py-0.5 rounded text-[11px] font-semibold bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--accent-border)] text-[var(--accent)] cursor-pointer"
                >
                  {act.label}
                </button>
              ))}
            </div>
          )}
          <button
            type="button"
            onClick={() => dismissToast(toast.id)}
            aria-label={t('close_label', 'Fermer')}
            className="text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer p-0.5 flex items-center justify-center shrink-0"
          >
            <IconX size={12} />
          </button>
        </div>
      ))}
    </div>
  );
};
