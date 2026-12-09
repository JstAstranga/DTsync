import React, { createContext, useCallback, useContext, useEffect, useMemo, useState } from 'react';
import type { ThemeId } from '../types/dtsync';
import { ALL_APP_THEMES, THEME_NAMES } from '../theme/themes';
import { safeGetStorage, safeSetStorage } from '../utils/storage';

interface ThemeContextValue {
  theme: ThemeId;
  setTheme: (next: ThemeId) => void;
  hydrateTheme: (next: ThemeId) => void;
  themeLabel: string;
}

const ThemeContext = createContext<ThemeContextValue>({
  theme: 'obsidian',
  setTheme: () => undefined,
  hydrateTheme: () => undefined,
  themeLabel: 'Obsidienne Graphite (Défaut)',
});

function normalizeTheme(raw: string | null | undefined): ThemeId {
  if (!raw) return 'obsidian';
  if ((ALL_APP_THEMES as readonly string[]).includes(raw)) {
    return raw as ThemeId;
  }
  if (raw === 'v1') return 'obsidian';
  if (raw === 'v2') return 'slate';
  if (raw === 'v3') return 'tactical';
  return 'obsidian';
}

export const ThemeProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [theme, setThemeState] = useState<ThemeId>(() =>
    normalizeTheme(safeGetStorage('dtsync_theme') || safeGetStorage('krosmosync_theme')),
  );

  const applyDomTheme = useCallback((next: ThemeId) => {
    document.documentElement.setAttribute('data-theme', next);
    if (next === 'obsidian') {
      document.documentElement.setAttribute('data-variant', 'v1');
    } else if (next === 'slate') {
      document.documentElement.setAttribute('data-variant', 'v2');
    } else if (next === 'tactical') {
      document.documentElement.setAttribute('data-variant', 'v3');
    } else {
      document.documentElement.setAttribute('data-variant', 'legacy');
    }
  }, []);

  useEffect(() => {
    applyDomTheme(theme);
  }, [theme, applyDomTheme]);

  const hydrateTheme = useCallback(
    (next: ThemeId) => {
      const clean = normalizeTheme(next);
      setThemeState(clean);
      applyDomTheme(clean);
    },
    [applyDomTheme],
  );

  const setTheme = useCallback(
    (next: ThemeId) => {
      const clean = normalizeTheme(next);
      setThemeState(clean);
      applyDomTheme(clean);
      safeSetStorage('dtsync_theme', clean);
    },
    [applyDomTheme],
  );

  useEffect(() => {
    const win = window as unknown as Record<string, unknown>;
    win.setAppTheme = (id: string) => hydrateTheme(normalizeTheme(id));
    win.applyTheme = (id: string) => setTheme(normalizeTheme(id));
  }, [setTheme, hydrateTheme]);

  const value = useMemo<ThemeContextValue>(
    () => ({
      theme,
      setTheme,
      hydrateTheme,
      themeLabel: THEME_NAMES[theme] ?? theme,
    }),
    [theme, setTheme, hydrateTheme],
  );

  return (
    <ThemeContext.Provider value={value}>
      {children}
    </ThemeContext.Provider>
  );
};

export function useTheme(): ThemeContextValue {
  return useContext(ThemeContext);
}
