import type { LangCode } from '../types/dtsync';
import { en } from './locales/en';
import { es } from './locales/es';
import { fr } from './locales/fr';

export type { LangCode };
export { fr, en, es };

export const I18N: Record<LangCode, Record<string, string>> = {
  fr,
  en,
  es,
};
