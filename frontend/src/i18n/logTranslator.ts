import type { LangCode } from '../types/dtsync';
import { CAPTURE_AND_PROFILE_RULES } from './logRules/captureAndProfileRules';
import { DEVICE_RULES } from './logRules/deviceRules';
import { LAUNCH_RULES } from './logRules/launchRules';

export type ReplacerFn = (match: RegExpMatchArray, lang: Exclude<LangCode, 'fr'>) => string;

export interface LogRule {
  pattern: RegExp;
  en?: string;
  es?: string;
  format?: ReplacerFn;
}

const LOG_PREFIX_RE =
  /^(?:\[(?:SUCCESS|INFO|WARN|ERROR|ACTION|DISCONNECT|TEAM|SCRCPY|AFFICHAGE|QR-CODE|AUTO-CONNECT|INITIATIVE|CODEC-AUTO|DTSync|mirror-err|scrcpy-err|mirror|scrcpy)\]\s*)+(?:ERROR:\s*)?/i;

export function formatLogForBeginner(text: string): string {
  return text.replace(LOG_PREFIX_RE, '').trim();
}

const TEMPLATE_ARG_RE = /\$(\d+)/g;

const LOG_RULES: readonly LogRule[] = [
  ...LAUNCH_RULES,
  ...DEVICE_RULES,
  ...CAPTURE_AND_PROFILE_RULES,
];

const LOG_TRANSLATION_CACHE = new Map<string, string>();
const LOG_CACHE_LIMIT = 500;
const DISPLAY_EMOJI_PREFIX_RE = /^(?:[\u2600-\u27BF]|[\uD83C-\uDBFF][\uDC00-\uDFFF]|\uFE0F)+\s*/u;

export function translateLogMessage(
  raw: string,
  lang: LangCode,
  technicalMode = false,
): string {
  if (technicalMode) {
    return raw;
  }
  const cacheKey = `${lang}:${raw}`;
  const cached = LOG_TRANSLATION_CACHE.get(cacheKey);
  if (cached !== undefined) {
    return cached;
  }

  const clean = formatLogForBeginner(raw);
  let translated = clean;
  if (lang !== 'fr') {
    const target: 'en' | 'es' = lang === 'es' ? 'es' : 'en';
    for (let i = 0; i < LOG_RULES.length; i += 1) {
      const rule = LOG_RULES[i];
      const match = clean.match(rule.pattern);
      if (!match) continue;
      if (rule.format) {
        translated = rule.format(match, target);
        break;
      }
      const template = target === 'es' ? rule.es : rule.en;
      if (!template) {
        translated = clean;
        break;
      }
      translated = template.replace(TEMPLATE_ARG_RE, (_, idx) => match[Number(idx)] ?? '');
      break;
    }
  }

  const finalDisplay = translated.replace(DISPLAY_EMOJI_PREFIX_RE, '');

  if (LOG_TRANSLATION_CACHE.size >= LOG_CACHE_LIMIT) {
    const oldestKey = LOG_TRANSLATION_CACHE.keys().next().value;
    if (oldestKey !== undefined) {
      LOG_TRANSLATION_CACHE.delete(oldestKey);
    }
  }
  LOG_TRANSLATION_CACHE.set(cacheKey, finalDisplay);
  return finalDisplay;
}
