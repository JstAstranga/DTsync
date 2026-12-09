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

export const AndroidOAuthChooserPreview: React.FC<AndroidOAuthChooserPreviewProps> = ({
  cloneLabel,
  badgeColor,
  lang,
  compact = false,
}) => {
  const c = PREVIEW_COPY[lang] || PREVIEW_COPY.fr;
  return (
    <div className="flex flex-col gap-2">
      <div className="rounded-xl border border-[var(--border-subtle)] bg-[#0A0E16] p-2.5 shadow-inner select-none">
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

        {!compact && (
          <div className="mx-1 mb-2 rounded-md bg-white/[0.04] border border-white/10 px-2.5 py-1.5 flex items-center gap-2 text-[10.5px] text-slate-400">
            <svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="#10B981" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round">
              <rect x="3" y="11" width="18" height="11" rx="2" />
              <path d="M7 11V7a5 5 0 0 1 10 0v4" />
            </svg>
            <span className="truncate">{c.browserUrl}</span>
          </div>
        )}

        <div className="rounded-lg bg-[#141926] border border-white/10 p-3 flex flex-col gap-2 shadow-lg">
          <div className="flex items-baseline justify-between border-b border-white/10 pb-1.5">
            <span className="text-[12.5px] font-semibold text-white">{c.sheetTitle}</span>
            <span className="text-[10px] text-slate-400">{c.sheetSub}</span>
          </div>

          <div className="flex flex-col gap-1.5">
            <div className="flex items-center justify-between gap-2 rounded-lg px-2 py-1.5 bg-white/[0.02] border border-transparent opacity-60">
              <div className="flex items-center gap-2.5 min-w-0">
                <div className="w-7 h-7 rounded-lg bg-[#9A6324] border border-white/15 flex items-center justify-center text-[10px] font-bold text-amber-100 shrink-0">
                  DT
                </div>
                <span className="text-[11.5px] text-slate-300 whitespace-nowrap">DOFUS Touch</span>
              </div>
              <span className="text-[11px] text-slate-300 whitespace-nowrap">Compte 1</span>
            </div>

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
