import React from 'react';
import { IconAlertTriangle, IconCheck, IconRefresh, IconWifi } from '../Icons';
import type { GuideBrand } from '../../hooks/useDtsyncIpc';
import type { UsbDebugStatus } from '../../types/dtsync';

export const TEAM_ICONS = [
  { id: 'sword', label: 'Combat' },
  { id: 'star', label: 'Principal' },
  { id: 'shield', label: 'Défense' },
  { id: 'zap', label: 'Rapide' },
  { id: 'flame', label: 'Donjon' },
  { id: 'leaf', label: 'Drop' },
] as const;

export function normalizeTeamIconId(icon?: string): string {
  const raw = (icon || '').trim();
  if (raw === '⭐' || raw === 'star') return 'star';
  if (raw === '🛡️' || raw === 'shield') return 'shield';
  if (raw === '⚡' || raw === 'zap') return 'zap';
  if (raw === '🔥' || raw === '🐉' || raw === 'flame') return 'flame';
  if (raw === '🌿' || raw === '🌾' || raw === 'leaf') return 'leaf';
  return 'sword';
}

const BRAND_STEP_KEYS: Record<GuideBrand, string[]> = {
  samsung: ['guide_step_sam_1', 'guide_step_sam_2', 'guide_step_sam_3', 'guide_step_sam_4'],
  xiaomi: ['guide_step_xiao_1', 'guide_step_xiao_2', 'guide_step_xiao_3', 'guide_step_xiao_4'],
  pixel: ['guide_step_pix_1', 'guide_step_pix_2', 'guide_step_pix_3', 'guide_step_pix_4'],
  honor: ['guide_step_hon_1', 'guide_step_hon_2', 'guide_step_hon_3', 'guide_step_hon_4'],
};

export const UsbDebugTestBanner: React.FC<{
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
    ? 'bg-[var(--status-ok-bg)] border-[var(--status-ok-border)]'
    : isWifi
      ? 'bg-[var(--accent-muted)] border-[var(--accent-border)]'
      : isWarn
        ? 'bg-[var(--status-warn-bg)] border-[var(--status-warn-border)]'
        : 'bg-[var(--status-err-bg)] border-[var(--status-err-border)]';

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
            <IconCheck size={15} className="text-[var(--status-ok)]" />
          ) : isWifi ? (
            <IconWifi size={15} className="text-[var(--accent)]" />
          ) : (
            <IconAlertTriangle
              size={15}
              className={isWarn ? 'text-[var(--status-warn)]' : 'text-[var(--status-err)]'}
            />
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

export const UsbBrandTutorialBlock: React.FC<{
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
          <span className="text-[13px] leading-relaxed text-[var(--text-primary)]">
            {t(key)
              .split(/(<b>.*?<\/b>|<strong>.*?<\/strong>|<i>.*?<\/i>)/gi)
              .map((seg, i) => {
                const l = seg.toLowerCase();
                if (l.startsWith('<b>') && l.endsWith('</b>')) {
                  return <strong key={i} className="font-semibold">{seg.slice(3, -4)}</strong>;
                }
                if (l.startsWith('<strong>') && l.endsWith('</strong>')) {
                  return <strong key={i} className="font-semibold">{seg.slice(8, -9)}</strong>;
                }
                if (l.startsWith('<i>') && l.endsWith('</i>')) {
                  return <em key={i}>{seg.slice(3, -4)}</em>;
                }
                return <React.Fragment key={i}>{seg.replace(/<[^>]+>/g, '')}</React.Fragment>;
              })}
          </span>
        </div>
      ))}
    </div>

    <div className="rounded-lg bg-[var(--bg-inset)] border border-[var(--border-subtle)] px-3 py-2 text-[11.5px] text-[var(--text-secondary)] leading-relaxed">
      {t('usb_guide_hint')}
    </div>
  </div>
);
