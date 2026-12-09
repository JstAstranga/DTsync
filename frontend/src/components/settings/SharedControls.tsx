import React from 'react';
import { useI18n } from '../I18nProvider';

export const NextLaunchBadge: React.FC<{ className?: string }> = ({ className = '' }) => {
  const { t } = useI18n();
  return (
    <span
      data-next-launch-badge="true"
      title={t(
        'next_launch_badge_tip',
        'Ce réglage s’applique lors de la prochaine ouverture de fenêtre.',
      )}
      className={`next-launch-badge inline-flex items-center px-1.5 py-0.5 rounded text-[10px] font-medium bg-[var(--bg-inset)] text-[var(--text-muted)] border border-[var(--border-subtle)] shrink-0 whitespace-nowrap ${className}`}
    >
      {t('next_launch_badge', 'Au prochain lancement')}
    </span>
  );
};

interface HelpTipProps {
  id: string;
  text: string;
  openId: string | null;
  onToggle: (id: string) => void;
}

export const HelpTip: React.FC<HelpTipProps> = ({ id, text, openId, onToggle }) => {
  const isOpen = openId === id;
  return (
    <button
      id={`help-tip-${id}`}
      type="button"
      title={text}
      aria-label={text}
      aria-expanded={isOpen}
      onClick={(e) => {
        e.stopPropagation();
        onToggle(id);
      }}
      className={`inline-flex items-center justify-center w-6 h-6 rounded-full text-[11px] font-semibold border shrink-0 cursor-pointer transition-colors ${
        isOpen
          ? 'bg-[var(--accent)] text-[var(--cta-text)] border-[var(--accent)]'
          : 'bg-[var(--bg-inset)] text-[var(--text-muted)] hover:text-[var(--text-primary)] border-[var(--border-subtle)]'
      }`}
    >
      ?
    </button>
  );
};

interface PillSwitchRowProps {
  id: string;
  label: string;
  sublabel?: string;
  checked: boolean;
  onToggle: () => void;
  badgeId?: string;
  badgeText?: string;
  helpId?: string;
  helpText?: string;
  openHelpId?: string | null;
  onToggleHelp?: (id: string) => void;
  nextLaunch?: boolean;
}

export const PillSwitchRow: React.FC<PillSwitchRowProps> = ({
  id,
  label,
  sublabel,
  checked,
  onToggle,
  badgeId,
  badgeText,
  helpId,
  helpText,
  openHelpId,
  onToggleHelp,
  nextLaunch = false,
}) => (
  <div className="flex flex-col gap-1">
    <div className="switch-row w-full">
      <button
        id={id}
        type="button"
        role="switch"
        aria-checked={checked}
        onClick={onToggle}
        className="min-w-0 flex-1 flex items-center justify-between gap-3 text-left bg-transparent border-0 p-0 cursor-pointer"
      >
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-1.5 flex-wrap">
            <span className="text-[13px] font-medium text-[var(--text-primary)] leading-snug">
              {label}
            </span>
            {badgeId && (
              <span
                id={badgeId}
                className={`px-1.5 py-0.5 rounded text-[11px] font-semibold ${
                  checked
                    ? 'bg-[var(--accent-muted)] text-[var(--accent)] border border-[var(--accent-border)]'
                    : 'bg-[var(--bg-inset)] text-[var(--text-muted)] border border-[var(--border-subtle)]'
                }`}
              >
                {badgeText ?? (checked ? 'ON' : 'OFF')}
              </span>
            )}
            {nextLaunch && <NextLaunchBadge />}
          </div>
          {sublabel && (
            <div className="text-[11px] text-[var(--text-secondary)] mt-0.5">{sublabel}</div>
          )}
        </div>
        <span className={`switch-track ${checked ? 'on' : ''}`}>
          <span className="switch-thumb" />
        </span>
      </button>
      {helpId && helpText && onToggleHelp && (
        <HelpTip id={helpId} text={helpText} openId={openHelpId ?? null} onToggle={onToggleHelp} />
      )}
    </div>
    {helpId && helpText && openHelpId === helpId && (
      <div
        id={`help-box-${helpId}`}
        className="px-2.5 py-1.5 rounded-md bg-[var(--bg-inset)] border border-[var(--accent-border)] text-[11px] text-[var(--text-secondary)] leading-snug"
      >
        {helpText}
      </div>
    )}
  </div>
);
