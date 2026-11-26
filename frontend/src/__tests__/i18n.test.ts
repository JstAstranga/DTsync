import { describe, expect, it } from 'vitest';
import { I18N } from '../i18n/translations';

describe('I18N FR/EN/ES completeness and parity', () => {
  it('defines identical non-empty keys across fr, en and es', () => {
    const frKeys = Object.keys(I18N.fr).sort();
    const enKeys = Object.keys(I18N.en).sort();
    const esKeys = Object.keys(I18N.es).sort();

    expect(enKeys).toEqual(frKeys);
    expect(esKeys).toEqual(frKeys);

    for (const lang of ['fr', 'en', 'es'] as const) {
      for (const key of frKeys) {
        expect(I18N[lang][key]?.trim().length).toBeGreaterThan(0);
      }
    }
  });
});
