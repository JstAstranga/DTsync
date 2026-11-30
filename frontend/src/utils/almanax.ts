import type { AlmanaxDay, LangCode } from '../types/dtsync';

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

export function formatAlmanaxDayLabel(
  day: Pick<AlmanaxDay, 'day_label' | 'date'>,
  fallback = '',
): string {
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
    return `- ${formatAlmanaxDayLabel(d, d.date)} : ${total}x ${d.item_name}`;
  });
  const text = [header, ...lines].join('\n');

  try {
    await navigator.clipboard.writeText(text);
  } catch {
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.style.position = 'fixed';
    ta.style.opacity = '0';
    document.body.appendChild(ta);
    ta.select();
    document.execCommand('copy');
    document.body.removeChild(ta);
  }

  showToast(
    t('toast_almanax_copied', 'Liste de courses {days}j copiée ({count} lignes) !')
      .replace('{days}', String(rangeDays))
      .replace('{count}', String(lines.length)),
    'success',
  );
}
