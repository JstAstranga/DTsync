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
      tagClass: 'bg-violet-500/20 text-violet-300 border border-violet-500/40',
      lineClass: 'text-violet-200 font-medium',
      text: raw,
      categories: ['all', 'system', 'alert'],
      lastLineColor: '#A78BFA',
    };
  }
  if (upper.includes('INITIATIVE')) {
    return {
      id,
      time,
      tag: 'INITIATIVE',
      tagClass: 'tag-initiative',
      lineClass: 'text-amber-300',
      text: raw,
      categories: ['all', 'game'],
      lastLineColor: '#F59E0B',
    };
  }
  if (upper.includes('[CLONAGE]') || upper.includes('[CLONE]') || upper.includes('CLONAGE')) {
    return {
      id,
      time,
      tag: 'CLONE',
      tagClass: 'bg-sky-500/15 text-sky-300 border border-sky-500/30',
      lineClass: 'text-sky-200',
      text: raw,
      categories: ['all', 'system'],
      lastLineColor: '#38BDF8',
    };
  }
  if (upper.includes('ERREUR') || upper.includes('ERROR') || upper.includes('ÉCHEC')) {
    return {
      id,
      time,
      tag: 'ERROR',
      tagClass: 'bg-red-500/15 text-red-400 border border-red-500/30',
      lineClass: 'text-red-300',
      text: raw,
      categories: ['all', 'alert'],
      lastLineColor: '#EF4444',
    };
  }
  if (upper.includes('ALERTE') || upper.includes('WARN') || upper.includes('ATTENTION')) {
    return {
      id,
      time,
      tag: 'WARN',
      tagClass: 'bg-amber-500/15 text-amber-400 border border-amber-500/30',
      lineClass: 'text-amber-200',
      text: raw,
      categories: ['all', 'alert'],
      lastLineColor: '#F59E0B',
    };
  }
  if (upper.includes('SUCCÈS') || upper.includes('PRÊT') || upper.includes('OPÉRATIONNEL')) {
    return {
      id,
      time,
      tag: 'OK',
      tagClass: 'bg-emerald-500/15 text-emerald-300 border border-emerald-500/30',
      lineClass: 'text-emerald-200',
      text: raw,
      categories: ['all', 'system'],
      lastLineColor: '#00E5C0',
    };
  }
  if (upper.includes('DOFUS') || upper.includes('ALMANAX') || upper.includes('TEAM')) {
    return {
      id,
      time,
      tag: 'GAME',
      tagClass: 'bg-emerald-500/10 text-emerald-300 border border-emerald-500/25',
      lineClass: 'text-slate-200',
      text: raw,
      categories: ['all', 'game'],
      lastLineColor: '#9BA8BA',
    };
  }
  return {
    id,
    time,
    tag: 'SYS',
    tagClass: 'bg-slate-800 text-slate-400 border border-slate-700',
    lineClass: 'text-slate-300',
    text: raw,
    categories: ['all', 'system'],
    lastLineColor: '#9BA8BA',
  };
}
