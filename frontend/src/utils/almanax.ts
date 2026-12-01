import type {
  AlmanaxDay,
  DailyPlannerState,
  DetectedAccountStatus,
  LangCode,
  MultiDeviceItem,
  TeamPreset,
} from '../types/dtsync';
import { copyTextToClipboard } from './clipboard';

export function computeAlmanaxTeamScale(
  multiDevices: MultiDeviceItem[],
  accountsDetected: DetectedAccountStatus[],
  teams: TeamPreset[],
  activeTeamId: string,
  dailyPlanner: DailyPlannerState,
): { teamScale: number; allTeamChecked: boolean } {
  const readyFleetCount =
    multiDevices.length > 0
      ? multiDevices
          .flatMap((d) => d.accounts || [])
          .filter((a) => a.state === 'Ready' || a.action_type === 'launch').length
      : accountsDetected.filter((a) => a.state === 'Ready' || a.action_type === 'launch').length;
  const activePresetTeam =
    activeTeamId && activeTeamId !== 'all' ? teams.find((item) => item.id === activeTeamId) : null;
  const teamScale = Math.max(
    1,
    (activePresetTeam ? activePresetTeam.members.length : readyFleetCount) || 4,
  );
  const allTeamChecked = Array.from({ length: teamScale }, (_, idx) =>
    Boolean(dailyPlanner.checks[`almanax_${idx + 1}`]),
  ).every(Boolean);
  return { teamScale, allTeamChecked };
}

export const ALMANAX_FILTER_TAGS = [
  'Tous',
  'XP',
  'Drop',
  'Économie',
  'Alchimiste',
  'Paysan',
  'Chasseur',
  'Mineur',
  'Bûcheron',
  'Pêcheur',
  'Forgeron',
  'Tailleur',
  'Cordonnier',
  'Bijoutier',
  'Bricoleur',
] as const;

const MONTHS_BY_LANG: Record<LangCode, readonly string[]> = {
  fr: ['Janv.', 'Févr.', 'Mars', 'Avr.', 'Mai', 'Juin', 'Juil.', 'Août', 'Sept.', 'Oct.', 'Nov.', 'Déc.'],
  en: ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'],
  es: ['Ene', 'Feb', 'Mar', 'Abr', 'May', 'Jun', 'Jul', 'Ago', 'Sep', 'Oct', 'Nov', 'Dic'],
};

function formatShortCalendarDate(dateStr: string | undefined, lang: LangCode): string | null {
  if (!dateStr || !/^\d{4}-\d{2}-\d{2}$/.test(dateStr)) return null;
  const monthIdx = Number(dateStr.slice(5, 7)) - 1;
  const dayNum = Number(dateStr.slice(8, 10));
  const monthLabel = MONTHS_BY_LANG[lang]?.[monthIdx];
  if (!monthLabel || !Number.isFinite(dayNum) || dayNum <= 0) return null;
  return lang === 'en' ? `${monthLabel} ${dayNum}` : `${dayNum} ${monthLabel}`;
}

export function matchesAlmanaxFilter(
  day: AlmanaxDay,
  tagFilter: string,
  query: string,
): boolean {
  if (tagFilter !== 'Tous') {
    const hay = `${day.bonus_title} ${day.bonus_desc}`.toLowerCase();
    const hasTag = (day.tags || []).includes(tagFilter);
    if (!hasTag && !hay.includes(tagFilter.toLowerCase())) return false;
  }
  const q = query.trim().toLowerCase();
  if (q) {
    const hay = `${day.item_name} ${day.bonus_title} ${day.bonus_desc} ${(day.tags || []).join(' ')}`.toLowerCase();
    if (!hay.includes(q)) return false;
  }
  return true;
}

export function formatAlmanaxDayLabel(
  day: Pick<AlmanaxDay, 'day_label' | 'date' | 'day_offset'>,
  lang: LangCode = 'fr',
  fallback = '',
): string {
  const shortDate = formatShortCalendarDate(day.date, lang);
  if (shortDate) {
    if (day.day_offset === 0) {
      const todayWord = lang === 'en' ? 'Today' : lang === 'es' ? 'Hoy' : "Aujourd'hui";
      return `${todayWord} · ${shortDate}`;
    }
    if (day.day_offset === 1) {
      const tomorrowWord = lang === 'en' ? 'Tomorrow' : lang === 'es' ? 'Mañana' : 'Demain';
      return `${tomorrowWord} · ${shortDate}`;
    }
    return shortDate;
  }
  const raw = (day.day_label || fallback || day.date || '').trim();
  return raw.replace(/\s*\(\+\d+j?\)/gi, '').trim();
}

export async function copyAlmanaxShoppingList(opts: {
  days: AlmanaxDay[];
  multiplier: number;
  rangeDays: number;
  lang: LangCode;
  t: (key: string, fallback: string) => string;
  showToast: (message: string, type?: 'almanax' | 'info' | 'success' | 'warn') => void;
}): Promise<void> {
  const { days, multiplier, rangeDays, lang, t, showToast } = opts;
  if (days.length === 0) return;

  const header =
    lang === 'en'
      ? `Almanax Shopping List (${days.length}d, x${multiplier}):`
      : lang === 'es'
        ? `Lista de compras Almanax (${days.length}d, x${multiplier}):`
        : `Liste de courses Almanax (${days.length}j, x${multiplier}) :`;

  const lines = days.map((d) => {
    const total = d.item_quantity * multiplier;
    return `- ${formatAlmanaxDayLabel(d, lang, d.date)} : ${total}x ${d.item_name}`;
  });
  const totalsByItem = new Map<string, number>();
  for (const d of days) {
    const qty = d.item_quantity * multiplier;
    totalsByItem.set(d.item_name, (totalsByItem.get(d.item_name) || 0) + qty);
  }
  const hdvSection: string[] = [];
  if (days.length > 1 && totalsByItem.size > 0) {
    const hdvHdr =
      lang === 'en'
        ? '\n--- Market Totals (Aggregated) ---'
        : lang === 'es'
          ? '\n--- Totales Mercadillo (Acumulado) ---'
          : '\n--- Récapitulatif HDV (Total cumulé) ---';
    hdvSection.push(hdvHdr);
    for (const [item, total] of Array.from(totalsByItem.entries()).sort((a, b) =>
      a[0].localeCompare(b[0]),
    )) {
      hdvSection.push(`- ${total}x ${item}`);
    }
  }
  const text = [header, ...lines, ...hdvSection].join('\n');

  await copyTextToClipboard(text);

  showToast(
    t('toast_almanax_copied', 'Liste de courses {days}j copiée ({count} lignes) !')
      .replace('{days}', String(rangeDays))
      .replace('{count}', String(lines.length)),
    'success',
  );
}
