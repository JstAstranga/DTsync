import type { ThemeId } from '../types/dtsync';

export const ALL_APP_THEMES: ThemeId[] = [
  'obsidian',
  'slate',
  'tactical',
  'ivoire-jour',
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
  obsidian: 'Obsidienne Graphite (Défaut)',
  slate: 'Slate Studio',
  tactical: 'Tactical OLED',
  'ivoire-jour': 'Ivoire Jour (Clair)',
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

export const THEME_LABEL_KEYS: Partial<Record<ThemeId, string>> = {
  obsidian: 'theme_obsidian_label',
  'ivoire-jour': 'theme_ivoire_label',
  'ambre-nuit': 'theme_ambre_label',
  amakna: 'theme_amakna_label',
  bonta: 'theme_bonta_label',
  brakmar: 'theme_brakmar_label',
  pandala: 'theme_pandala_label',
};
