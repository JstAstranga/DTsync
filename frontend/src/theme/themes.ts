import type { ThemeId } from '../types/dtsync';

export const ALL_APP_THEMES: ThemeId[] = [
  'obsidian',
  'slate',
  'tactical',
  'ambre-nuit',
  'amakna',
  'bonta',
  'brakmar',
  'pandala',
  'tokyo-night',
  'nord-frost',
  'catppuccin',
  'dracula',
];

export const THEME_NAMES: Record<ThemeId, string> = {
  obsidian: 'Obsidian Cyan (Défaut)',
  slate: 'Slate Studio',
  tactical: 'Tactical OLED',
  'ambre-nuit': 'Nuit Ambre Doux',
  amakna: 'Amakna (Or)',
  bonta: 'Bonta (Bleu)',
  brakmar: 'Brâkmar (Rouge)',
  pandala: 'Pandala (Émeraude)',
  'tokyo-night': 'Tokyo Night',
  'nord-frost': 'Nord Frost',
  catppuccin: 'Catppuccin',
  dracula: 'Dracula',
};

export interface ThemeMeta {
  id: ThemeId;
  label: string;
  selectLabel: string;
  isUnslopVariant?: boolean;
}

export const LEGACY_THEME_OPTIONS: ThemeMeta[] = [
  { id: 'obsidian', label: 'Obsidian Cyan', selectLabel: 'Obsidian Cyan (Défaut)' },
  { id: 'slate', label: 'Slate Studio', selectLabel: 'Slate Studio' },
  { id: 'tactical', label: 'Tactical OLED', selectLabel: 'Tactical OLED' },
  { id: 'ambre-nuit', label: 'Nuit Ambre Doux', selectLabel: 'Nuit Ambre Doux' },
  { id: 'tokyo-night', label: 'Tokyo Night', selectLabel: 'Tokyo Night' },
  { id: 'nord-frost', label: 'Nord Frost', selectLabel: 'Nord Frost' },
  { id: 'catppuccin', label: 'Catppuccin', selectLabel: 'Catppuccin' },
  { id: 'dracula', label: 'Dracula', selectLabel: 'Dracula' },
  { id: 'amakna', label: 'Amakna', selectLabel: 'Amakna (Or)' },
  { id: 'bonta', label: 'Bonta', selectLabel: 'Bonta (Bleu)' },
  { id: 'brakmar', label: 'Brâkmar', selectLabel: 'Brâkmar (Rouge)' },
  { id: 'pandala', label: 'Pandala', selectLabel: 'Pandala (Émeraude)' },
];
