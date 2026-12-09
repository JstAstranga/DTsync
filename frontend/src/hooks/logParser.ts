import type { LogEntry } from '../types/dtsync';

export function parseLogEntry(id: number, raw: string): LogEntry {
  const now = new Date();
  const time = now.toLocaleTimeString('fr-FR', { hour12: false });
  const upper = raw.toUpperCase();

  if (
    upper.includes('[CODEC-AUTO]') ||
    upper.includes('NE SUPPORTE PAS LE CODEC') ||
    upper.includes('BASCULE AUTOMATIQUE VERS H.264')
  ) {
    return {
      id,
      time,
      tag: 'CODEC',
      tagClass: 'bg-[var(--accent-muted)] text-[var(--accent)] border border-[var(--accent-border)]',
      lineClass: 'text-[var(--text-primary)] font-medium',
      text: raw,
      categories: ['all', 'system', 'alert'],
      lastLineColor: 'var(--accent)',
    };
  }
  if (upper.includes('INITIATIVE')) {
    return {
      id,
      time,
      tag: 'INITIATIVE',
      tagClass: 'tag-initiative',
      lineClass: 'text-[var(--status-warn)] font-medium',
      text: raw,
      categories: ['all', 'game'],
      lastLineColor: 'var(--status-warn)',
    };
  }
  if (upper.includes('[CLONAGE]') || upper.includes('[CLONE]') || upper.includes('CLONAGE')) {
    return {
      id,
      time,
      tag: 'CLONE',
      tagClass: 'bg-[var(--status-info-bg)] text-[var(--status-info)] border border-[var(--status-info-border)]',
      lineClass: 'text-[var(--status-info)]',
      text: raw,
      categories: ['all', 'system'],
      lastLineColor: 'var(--status-info)',
    };
  }
  if (upper.includes('ERREUR') || upper.includes('ERROR') || upper.includes('ÉCHEC')) {
    return {
      id,
      time,
      tag: 'ERROR',
      tagClass: 'bg-[var(--status-err-bg)] text-[var(--status-err)] border border-[var(--status-err-border)]',
      lineClass: 'text-[var(--status-err)] font-medium',
      text: raw,
      categories: ['all', 'alert'],
      lastLineColor: 'var(--status-err)',
    };
  }
  if (upper.includes('ALERTE') || upper.includes('WARN') || upper.includes('ATTENTION')) {
    return {
      id,
      time,
      tag: 'WARN',
      tagClass: 'bg-[var(--status-warn-bg)] text-[var(--status-warn)] border border-[var(--status-warn-border)]',
      lineClass: 'text-[var(--status-warn)]',
      text: raw,
      categories: ['all', 'alert'],
      lastLineColor: 'var(--status-warn)',
    };
  }
  if (upper.includes('[SUCCESS]') || upper.includes('SUCCÈS') || upper.includes('PRÊT') || upper.includes('OPÉRATIONNEL')) {
    return {
      id,
      time,
      tag: 'OK',
      tagClass: 'bg-[var(--status-ok-bg)] text-[var(--status-ok)] border border-[var(--status-ok-border)]',
      lineClass: 'text-[var(--status-ok)]',
      text: raw,
      categories: ['all', 'system'],
      lastLineColor: 'var(--status-ok)',
    };
  }
  if (upper.includes('DOFUS') || upper.includes('ALMANAX') || upper.includes('TEAM')) {
    return {
      id,
      time,
      tag: 'GAME',
      tagClass: 'bg-[var(--status-ok-bg)] text-[var(--status-ok)] border border-[var(--status-ok-border)]',
      lineClass: 'text-[var(--text-primary)]',
      text: raw,
      categories: ['all', 'game'],
      lastLineColor: 'var(--text-secondary)',
    };
  }
  return {
    id,
    time,
    tag: 'SYS',
    tagClass: 'bg-[var(--bg-card)] text-[var(--text-muted)] border border-[var(--border-subtle)]',
    lineClass: 'text-[var(--text-secondary)]',
    text: raw,
    categories: ['all', 'system'],
    lastLineColor: 'var(--text-secondary)',
  };
}
