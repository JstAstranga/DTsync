import React, { createContext, useCallback, useContext, useEffect, useMemo, useState } from 'react';
import type { LangCode } from '../types/dtsync';
import { I18N } from '../i18n/translations';
import { safeGetStorage, safeSetStorage } from '../utils/storage';

interface I18nContextValue {
  lang: LangCode;
  setLang: (next: LangCode) => void;
  hydrateLang: (next: LangCode) => void;
  t: (key: string, fallback?: string) => string;
}

const I18nContext = createContext<I18nContextValue>({
  lang: 'fr',
  setLang: () => undefined,
  hydrateLang: () => undefined,
  t: (key, fallback) => fallback ?? key,
});

function normalizeLang(raw: string | null | undefined): LangCode {
  if (raw === 'en' || raw === 'es' || raw === 'fr') return raw;
  return 'fr';
}

export const I18nProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [lang, setLangState] = useState<LangCode>(() =>
    normalizeLang(safeGetStorage('dtsync_lang') || safeGetStorage('krosmosync_lang')),
  );

  const hydrateLang = useCallback((next: LangCode) => {
    const clean = normalizeLang(next);
    setLangState(clean);
    document.documentElement.setAttribute('lang', clean);
  }, []);

  const setLang = useCallback((next: LangCode) => {
    const clean = normalizeLang(next);
    setLangState(clean);
    safeSetStorage('dtsync_lang', clean);
    document.documentElement.setAttribute('lang', clean);
  }, []);

  useEffect(() => {
    document.documentElement.setAttribute('lang', lang);
  }, [lang]);

  useEffect(() => {
    const win = window as unknown as Record<string, unknown>;
    win.setLanguage = (code: string) => hydrateLang(normalizeLang(code));
  }, [hydrateLang]);

  const t = useCallback(
    (key: string, fallback?: string) => {
      const dict = I18N[lang] ?? I18N.fr;
      return dict[key] ?? I18N.fr[key] ?? fallback ?? key;
    },
    [lang],
  );

  const value = useMemo<I18nContextValue>(
    () => ({ lang, setLang, hydrateLang, t }),
    [lang, setLang, hydrateLang, t],
  );

  return (
    <I18nContext.Provider value={value}>
      {children}
    </I18nContext.Provider>
  );
};

export function useI18n(): I18nContextValue {
  return useContext(I18nContext);
}
