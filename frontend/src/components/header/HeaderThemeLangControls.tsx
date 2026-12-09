import React, { useEffect, useState } from 'react';
import { useTheme } from '../ThemeProvider';
import { useI18n } from '../I18nProvider';
import { ALL_APP_THEMES, THEME_LABEL_KEYS, THEME_NAMES } from '../../theme/themes';
import { IconChevronDown, IconDiscord, IconDownload, IconHeart } from '../Icons';
import { postIpcAction } from '../../utils/storage';
import { copyTextToClipboard } from '../../utils/clipboard';
import type { LangCode, ThemeId, UpdateAvailableInfo } from '../../types/dtsync';

const DISCORD_HANDLE = 'jstastranger';
const PAYPAL_DONATE_URL =
  'https://www.paypal.com/cgi-bin/webscr?cmd=_xclick&business=seinsi%40live.fr&item_name=Support%20DTSync&currency_code=EUR';

export interface HeaderThemeLangControlsProps {
  updateAvailable: UpdateAvailableInfo | null;
  onOpenUpdateModal?: () => void;
  showToast: (message: string, type?: 'info' | 'success' | 'warn' | 'almanax') => void;
}

export const HeaderThemeLangControls: React.FC<HeaderThemeLangControlsProps> = ({
  updateAvailable,
  onOpenUpdateModal,
  showToast,
}) => {
  const { theme, setTheme } = useTheme();
  const { lang, setLang, t } = useI18n();
  const [supportMenuOpen, setSupportMenuOpen] = useState(false);

  useEffect(() => {
    if (!supportMenuOpen) return;
    const onDocClick = (e: MouseEvent) => {
      const target = e.target as HTMLElement | null;
      if (target?.closest('[data-support-menu]')) return;
      setSupportMenuOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setSupportMenuOpen(false);
    };
    document.addEventListener('mousedown', onDocClick);
    window.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('mousedown', onDocClick);
      window.removeEventListener('keydown', onKey);
    };
  }, [supportMenuOpen]);

  const handleOpenDonate = () => {
    if (window.ipc || window.chrome?.webview) {
      postIpcAction('open_external_url', { id: 'paypal_donate' });
    } else {
      window.open(PAYPAL_DONATE_URL, '_blank', 'noopener,noreferrer');
    }
    showToast(
      t('toast_donate_opened', 'Page de don PayPal ouverte (seinsi@live.fr)'),
      'info',
    );
  };

  const handleCopyDiscord = async () => {
    await copyTextToClipboard(DISCORD_HANDLE);
    showToast(
      t('toast_discord_copied', 'Pseudo Discord copié : jstastranger'),
      'success',
    );
  };

  return (
    <>
      <div className="relative shrink-0" data-support-menu>
        <button
          id="btn-header-community"
          type="button"
          onClick={() => setSupportMenuOpen((v) => !v)}
          aria-expanded={supportMenuOpen}
          aria-haspopup="menu"
          title={t('btn_community_title', 'Communauté Discord & soutien PayPal')}
          className="h-8 px-2 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center gap-1 cursor-pointer whitespace-nowrap transition-colors"
        >
          <IconHeart size={13} className="text-[var(--accent)]" />
          <span className="hidden xl:inline">{t('btn_community', 'Soutien')}</span>
          <IconChevronDown size={11} />
        </button>

        <div
          role="menu"
          className={`${
            supportMenuOpen ? 'flex' : 'hidden'
          } absolute right-0 top-9 z-[300] min-w-[200px] rounded-lg bg-[var(--bg-panel)] border border-[var(--border-strong)] shadow-xl p-1.5 flex-col gap-1`}
        >
          <button
            id="btn-header-discord"
            type="button"
            role="menuitem"
            onClick={() => {
              handleCopyDiscord();
              setSupportMenuOpen(false);
            }}
            className="w-full h-8 px-2.5 rounded-md text-[12px] font-medium bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] flex items-center gap-2 cursor-pointer whitespace-nowrap transition-colors"
            title={t('discord_badge_title', 'Discord : jstastranger (cliquer pour copier)')}
          >
            <IconDiscord size={13} className="text-[var(--text-secondary)]" />
            <span>Discord : {DISCORD_HANDLE}</span>
          </button>

          <button
            id="btn-header-donate"
            type="button"
            role="menuitem"
            onClick={() => {
              handleOpenDonate();
              setSupportMenuOpen(false);
            }}
            className="w-full h-8 px-2.5 rounded-md text-[12px] font-semibold bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-primary)] flex items-center gap-2 cursor-pointer whitespace-nowrap transition-colors"
            title={t('btn_donate_title', 'Soutenir via PayPal (seinsi@live.fr)')}
          >
            <IconHeart size={13} className="text-[var(--accent)]" />
            <span>{t('btn_donate', 'Soutenir')}</span>
          </button>
        </div>
      </div>

      {updateAvailable && (
        <button
          id="btn-header-update"
          type="button"
          onClick={() =>
            onOpenUpdateModal
              ? onOpenUpdateModal()
              : postIpcAction('open_external_url', { id: 'github_releases' })
          }
          className="h-8 px-2.5 rounded-md text-[11px] font-semibold bg-[var(--cta-bg)] hover:bg-[var(--cta-bg-hover)] border border-[var(--accent-border)] text-[var(--cta-text)] flex items-center gap-1.5 whitespace-nowrap shrink-0 cursor-pointer transition-colors"
          title={t('update_available_title', 'Nouvelle version v{version} disponible sur GitHub').replace(
            '{version}',
            updateAvailable.version,
          )}
        >
          <IconDownload size={12} />
          <span>
            {t('update_header_btn', 'Mettre à jour')} (v{updateAvailable.version})
          </span>
        </button>
      )}

      <select
        id="header-theme-select"
        value={theme}
        onChange={(e) => setTheme(e.target.value as ThemeId)}
        aria-label={t('theme_aria_label', "Thème de l'interface")}
        className="h-8 px-2 rounded-md text-[12px] bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:border-[var(--border-strong)] cursor-pointer"
      >
        {ALL_APP_THEMES.map((id) => {
          const labelKey = THEME_LABEL_KEYS[id];
          return (
            <option key={id} value={id}>
              {labelKey ? t(labelKey, THEME_NAMES[id]) : THEME_NAMES[id]}
            </option>
          );
        })}
      </select>

      <div className="hidden" aria-hidden="true">
        <button id="theme-btn-obsidian" type="button" onClick={() => setTheme('obsidian')} />
        <button id="theme-btn-amakna" type="button" onClick={() => setTheme('amakna')} />
        <button id="theme-btn-bonta" type="button" onClick={() => setTheme('bonta')} />
        <button id="theme-btn-brakmar" type="button" onClick={() => setTheme('brakmar')} />
        <button id="theme-btn-pandala" type="button" onClick={() => setTheme('pandala')} />
      </div>

      <div
        className="flex items-center bg-[var(--bg-inset)] border border-[var(--border-subtle)] rounded-md p-0.5"
        role="group"
        aria-label={t('lang_aria_label', 'Langue')}
      >
        {(['fr', 'en', 'es'] as LangCode[]).map((code) => {
          const active = lang === code;
          return (
            <button
              key={code}
              id={`btn-lang-${code}`}
              type="button"
              onClick={() => setLang(code)}
              className={`min-h-[24px] px-2 py-0.5 rounded text-[11px] font-semibold uppercase transition-colors cursor-pointer ${
                active
                  ? 'bg-[var(--bg-card)] text-[var(--accent)] border border-[var(--border-subtle)]'
                  : 'text-[var(--text-muted)] hover:text-[var(--text-primary)] border border-transparent'
              }`}
            >
              {code.toUpperCase()}
            </button>
          );
        })}
      </div>
    </>
  );
};
