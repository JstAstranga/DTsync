import { describe, expect, it } from 'vitest';
import { I18N } from '../i18n/translations';
import { formatLogForBeginner, translateLogMessage } from '../i18n/logTranslator';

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

    // Spec 002 Unslop invariants: zero emoji prefixes on UI labels / dropdowns and localized support CTA
    expect(I18N.fr.btn_donate).toBe('Soutenir');
    expect(I18N.en.btn_donate).toBe('Donate');
    expect(I18N.es.btn_donate).toBe('Donar');
    for (const lang of ['fr', 'en', 'es'] as const) {
      for (const key of [
        'preset_ultra',
        'preset_perf',
        'preset_balanced',
        'preset_eco',
        'theme_obsidian',
        'theme_tokyo_night',
        'btn_refresh_devices',
        'btn_disconnect_all',
        'label_log_all',
        'label_log_system',
        'label_log_game',
        'label_log_alert',
      ]) {
        expect(I18N[lang][key]).not.toMatch(/^(⚡|🚀|🔄|🎮|📋|⚠|🌙|❄|☕|🧛|⚔|📱|🎯|⚖|🌱)/u);
      }
    }
  });
});

describe('logTranslator zero-overhead FR/EN/ES translation', () => {
  it('strips beginner tags cleanly in FR without altering message text', () => {
    const raw =
      '[CODEC-AUTO] Cette tablette (SM-T220) ne supporte pas le codec H.265 (HEVC). Bascule automatique vers H.264...';
    expect(formatLogForBeginner(raw)).toBe(
      'Cette tablette (SM-T220) ne supporte pas le codec H.265 (HEVC). Bascule automatique vers H.264...',
    );
    expect(translateLogMessage(raw, 'fr', false)).toBe(
      'Cette tablette (SM-T220) ne supporte pas le codec H.265 (HEVC). Bascule automatique vers H.264...',
    );
  });

  it('translates recurring French runtime logs dynamically to EN and ES', () => {
    const cases = [
      {
        raw: '[CODEC-AUTO] Cette tablette (192.168.1.48:43877) ne supporte pas le codec H.265 (HEVC) : utilisation automatique de H.264.',
        en: 'This tablet (192.168.1.48:43877) does not support H.265 (HEVC) codec: switching automatically to H.264.',
        es: 'Esta tableta (192.168.1.48:43877) no admite el códec H.265 (HEVC): usando H.264 automáticamente.',
      },
      {
        raw: '[SUCCESS] Dofus Touch lancé avec succès pour Compte 1 (com.ankama.dofustouch) sur affichage 113 !',
        en: 'DOFUS Touch launched successfully for Account 1 (com.ankama.dofustouch) on display 113!',
        es: 'DOFUS Touch iniciado con éxito para Cuenta 1 (com.ankama.dofustouch) en pantalla 113.',
      },
      {
        raw: '[SCRCPY] Processus scrcpy démarré (PID: 18392) pour Compte 1 (Compte 1) sur 192.168.1.48:43877. Initialisation du flux...',
        en: 'scrcpy process started (PID: 18392) for Account 1 (Compte 1) on 192.168.1.48:43877. Initializing stream...',
        es: 'Proceso scrcpy iniciado (PID: 18392) para Cuenta 1 (Compte 1) en 192.168.1.48:43877. Inicializando flujo...',
      },
      {
        raw: '[INFO] Éco arrière-plan : Activé.',
        en: 'Background Eco: Enabled.',
        es: 'Eco en segundo plano: Activado.',
      },
      {
        raw: '[CLONAGE] 🔐 Étape 3/4 : Alignement ZipAlign 4K & Signature RSA-2048 (Compte 2)...',
        en: '🔐 Step 3/4: 4K ZipAlign & RSA-2048 signing (Account 2)...',
        es: '🔐 Paso 3/4: Alineación ZipAlign 4K y firma RSA-2048 (Cuenta 2)...',
      },
    ];

    for (const c of cases) {
      expect(translateLogMessage(c.raw, 'en', false)).toBe(c.en);
      expect(translateLogMessage(c.raw, 'es', false)).toBe(c.es);
    }
  });

  it('preserves raw technical stacktraces when technicalMode is enabled', () => {
    const raw = '[scrcpy-0-err] java.lang.IllegalArgumentException: Failed to initialize video/hevc';
    expect(translateLogMessage(raw, 'en', true)).toBe(raw);
    expect(translateLogMessage(raw, 'es', true)).toBe(raw);
  });
});
