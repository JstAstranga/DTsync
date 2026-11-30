import React, { useEffect, useMemo, useRef, useState } from 'react';
import { useI18n } from './I18nProvider';
import { translateLogMessage } from '../i18n/logTranslator';
import { useDtsyncLogs } from '../hooks/useDtsyncIpc';
import { IconCopy, IconDownload, IconSearch, IconTrash } from './Icons';
import type { LogCategory } from '../types/dtsync';

export const FooterJournal: React.FC = () => {
  const { lang, t } = useI18n();
  const {
    logs,
    isLogsOpen,
    setIsLogsOpen,
    logsHeight,
    setLogsHeight,
    clearLogs,
    showToast,
  } = useDtsyncLogs();

  const [filter, setFilter] = useState<LogCategory>('all');
  const [searchQuery, setSearchQuery] = useState('');
  const [technicalMode, setTechnicalMode] = useState(false);

  const draggingRef = useRef(false);
  const startYRef = useRef(0);
  const startHeightRef = useRef(logsHeight);

  const visibleLogs = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return logs.filter((entry) => {
      if (filter !== 'all' && !entry.categories.includes(filter)) return false;
      if (!technicalMode && entry.text.startsWith('[OAUTH]')) return false;
      if (q) {
        const translated = translateLogMessage(entry.text, lang, technicalMode).toLowerCase();
        if (
          !entry.text.toLowerCase().includes(q) &&
          !translated.includes(q) &&
          !entry.tag.toLowerCase().includes(q)
        ) {
          return false;
        }
      }
      return true;
    });
  }, [logs, filter, searchQuery, technicalMode, lang]);

  const lastLog = logs[logs.length - 1] ?? null;

  useEffect(() => {
    const onMouseMove = (e: MouseEvent) => {
      if (!draggingRef.current) return;
      const delta = startYRef.current - e.clientY;
      setLogsHeight(startHeightRef.current + delta);
    };
    const onMouseUp = () => {
      draggingRef.current = false;
    };
    window.addEventListener('mousemove', onMouseMove);
    window.addEventListener('mouseup', onMouseUp);
    return () => {
      window.removeEventListener('mousemove', onMouseMove);
      window.removeEventListener('mouseup', onMouseUp);
    };
  }, [setLogsHeight]);

  const handleCopyLogs = async () => {
    const text = visibleLogs
      .map((l) => `[${l.time}] [${l.tag}] ${translateLogMessage(l.text, lang, technicalMode)}`)
      .join('\n');
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(text);
        showToast(t('toast_log_copied', 'Journal copié dans le presse-papiers'), 'success');
        return;
      }
    } catch {
      // Fallback to hidden textarea selection for WebView2 environments without clipboard API focus
    }
    try {
      const ta = document.createElement('textarea');
      ta.value = text;
      ta.style.position = 'fixed';
      ta.style.opacity = '0';
      document.body.appendChild(ta);
      ta.select();
      const copied = document.execCommand('copy');
      document.body.removeChild(ta);
      if (copied) {
        showToast(t('toast_log_copied', 'Journal copié dans le presse-papiers'), 'success');
        return;
      }
    } catch {
      // Ignore fallback failure and surface toast warning
    }
    showToast(t('toast_log_copy_fail', 'Impossible de copier les logs'), 'warn');
  };

  const handleExportLogs = () => {
    const text = visibleLogs
      .map((l) => `[${l.time}] [${l.tag}] ${translateLogMessage(l.text, lang, technicalMode)}`)
      .join('\n');
    const blob = new Blob([text || t('log_no_events', 'Aucun événement')], {
      type: 'text/plain;charset=utf-8',
    });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `dtsync-journal-${new Date().toISOString().slice(0, 10)}.log`;
    a.click();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
    showToast(t('toast_log_exported', 'Fichier journal téléchargé.'), 'success');
  };

  return (
    <footer className="shrink-0 bg-[var(--bg-panel)] border-t border-[var(--border-subtle)] flex flex-col">
      {isLogsOpen && (
        <div
          id="footer-resizer"
          role="separator"
          aria-orientation="horizontal"
          aria-label="Redimensionner le journal"
          aria-valuenow={logsHeight}
          aria-valuemin={120}
          aria-valuemax={520}
          tabIndex={0}
          className="footer-resizer"
          onMouseDown={(e) => {
            draggingRef.current = true;
            startYRef.current = e.clientY;
            startHeightRef.current = logsHeight;
          }}
          onKeyDown={(e) => {
            if (e.key === 'ArrowUp') {
              e.preventDefault();
              setLogsHeight(Math.min(520, logsHeight + 24));
            } else if (e.key === 'ArrowDown') {
              e.preventDefault();
              setLogsHeight(Math.max(120, logsHeight - 24));
            }
          }}
        >
          <span className="footer-resizer-handle" />
        </div>
      )}

      <div
        id="log-drawer"
        className={`${
          isLogsOpen ? 'open flex' : 'hidden'
        } flex-col border-b border-[var(--border-subtle)] bg-[var(--bg-inset)]`}
        style={isLogsOpen ? { height: `${logsHeight}px` } : undefined}
      >
        <div className="px-3.5 py-1.5 border-b border-[var(--border-subtle)] flex items-center justify-between gap-2 shrink-0 flex-wrap">
          <div className="flex items-center gap-1">
            {(
              [
                { id: 'all', label: t('label_log_all', 'Tous').replace(/^📋\s*/, '') },
                { id: 'system', label: t('label_log_system', 'Système').replace(/^📱\s*/, '') },
                { id: 'game', label: t('label_log_game', 'Jeu').replace(/^⚔️\s*/, '') },
                { id: 'alert', label: t('label_log_alert', 'Alertes').replace(/^⚠️\s*/, '') },
              ] as const
            ).map((tab) => (
              <button
                key={tab.id}
                type="button"
                onClick={() => setFilter(tab.id)}
                className={`px-2 py-0.5 rounded text-[11px] font-medium cursor-pointer transition-colors ${
                  filter === tab.id
                    ? 'bg-[var(--bg-card)] text-[var(--accent)] border border-[var(--border-subtle)]'
                    : 'text-[var(--text-muted)] hover:text-[var(--text-primary)] border border-transparent'
                }`}
              >
                {tab.label}
              </button>
            ))}
          </div>

          <div className="flex items-center gap-1.5">
            <div className="relative flex items-center">
              <IconSearch size={12} className="absolute left-2 text-[var(--text-muted)] pointer-events-none" />
              <input
                type="text"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder={t('log_search_placeholder', 'Filtrer...')}
                aria-label={t('log_search_placeholder', 'Filtrer le journal')}
                className="h-6 pl-6 pr-2 w-36 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[11px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)]"
              />
            </div>

            <button
              type="button"
              onClick={() => setTechnicalMode((v) => !v)}
              className={`h-6 px-2 rounded text-[11px] border cursor-pointer ${
                technicalMode
                  ? 'bg-[var(--accent-muted)] border-[var(--accent-border)] text-[var(--accent)]'
                  : 'bg-[var(--bg-card)] border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-[var(--text-primary)]'
              }`}
              title={t('log_tech_title', 'Afficher les détails techniques ADB / scrcpy')}
            >
              {t('log_tech_btn', 'Technique')}
            </button>

            <button
              id="btn-copy-logs"
              type="button"
              onClick={handleCopyLogs}
              className="h-6 px-2 rounded text-[11px] bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] flex items-center gap-1 cursor-pointer"
            >
              <IconCopy size={11} />
              <span>{t('log_copy_btn', 'Copier')}</span>
            </button>

            <button
              type="button"
              onClick={handleExportLogs}
              className="h-6 px-2 rounded text-[11px] bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] flex items-center gap-1 cursor-pointer"
              title={t('log_export_title', 'Exporter le journal au format .log')}
            >
              <IconDownload size={11} />
              <span>.log</span>
            </button>

            <button
              type="button"
              onClick={clearLogs}
              className="h-6 px-2 rounded text-[11px] bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-red-300 flex items-center gap-1 cursor-pointer"
            >
              <IconTrash size={11} />
              <span>{t('log_clear_btn', 'Vider')}</span>
            </button>
          </div>
        </div>

        <div className="flex-1 overflow-y-auto px-3.5 py-2 font-mono text-[12px] flex flex-col gap-1">
          {visibleLogs.length === 0 ? (
            <div className="text-[var(--text-muted)] py-4 text-center font-sans">
              {t('log_empty_msg', 'Aucun événement enregistré.')}
            </div>
          ) : (
            visibleLogs.map((entry) => (
              <div key={entry.id} className="flex items-start gap-2 leading-snug">
                <span className="text-[var(--text-muted)] shrink-0 tabular-nums">{entry.time}</span>
                <span
                  className={`${entry.tagClass} px-1.5 py-0 rounded text-[11px] font-semibold shrink-0`}
                >
                  {entry.tag}
                </span>
                <span className={`${entry.lineClass} break-words min-w-0`}>
                  {translateLogMessage(entry.text, lang, technicalMode)}
                </span>
              </div>
            ))
          )}
        </div>
      </div>

      {/* Collapsed 1-Line Status Strip */}
      <div className="h-[36px] px-3.5 flex items-center justify-between gap-3 text-[12px]">
        <button
          type="button"
          onClick={() => setIsLogsOpen(!isLogsOpen)}
          aria-expanded={isLogsOpen}
          className="flex items-center gap-2 min-w-0 flex-1 text-left bg-transparent border-0 p-0 cursor-pointer"
        >
          <span
            className="w-1.5 h-1.5 rounded-full shrink-0"
            style={{ backgroundColor: lastLog ? lastLog.lastLineColor : 'var(--accent)' }}
          />
          <span className="text-[var(--text-muted)] font-semibold shrink-0">
            {t('log_title', 'Journal :')}
          </span>
          <span className="selectable-text text-[var(--text-secondary)] truncate font-mono text-[11px]">
            {lastLog
              ? `[${lastLog.time}] ${translateLogMessage(lastLog.text, lang, technicalMode)}`
              : t('log_ready_msg', 'Prêt : en attente d’événements')}
          </span>
        </button>

        <div className="flex items-center gap-2 shrink-0">
          <span className="text-[11px] px-1.5 py-0.5 rounded bg-[var(--bg-inset)] border border-[var(--border-subtle)] text-[var(--text-secondary)] tabular-nums">
            {logs.length}
          </span>
          <span aria-hidden="true" className="text-[11px] text-[var(--text-muted)] px-1">
            {isLogsOpen ? '▾' : '▴'}
          </span>
        </div>
      </div>
    </footer>
  );
};
