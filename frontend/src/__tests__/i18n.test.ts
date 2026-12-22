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

  it('contains zero em dashes (U+2014) across all FR, EN and ES strings', () => {
    for (const lang of ['fr', 'en', 'es'] as const) {
      for (const [key, value] of Object.entries(I18N[lang])) {
        expect(value, `Unexpected U+2014 in ${lang}.${key}`).not.toContain('\u2014');
      }
    }
  });

  it('provides Wave 4 Next Launch and localized modal keys across FR, EN and ES', () => {
    expect(I18N.fr.next_launch_badge).toBe('Au prochain lancement');
    expect(I18N.en.next_launch_badge).toBe('Next launch');
    expect(I18N.es.next_launch_badge).toBe('Próximo inicio');

    for (const key of [
      'next_launch_badge_tip',
      'next_launch_banner_msg',
      'next_launch_banner_dismiss',
      'next_launch_apply_relaunch',
      'shortcuts_customize_btn',
      'shortcuts_no_accounts_hint',
      'pc_rec_audio_label',
      'pc_rec_audio_sub',
      'pc_rec_audio_active_notice',
      'pc_rec_audio_pill_hint',
      'screen_on_btn',
      'screen_off_btn',
      'team_modal_empty_devices',
      'update_check_btn',
      'update_checking',
      'update_up_to_date',
      'update_download_btn',
      'update_downloading',
      'update_verifying',
      'update_install_btn',
      'update_ready_restart',
      'update_error_msg',
      'update_active_sessions_warn',
      'update_modal_title',
      'remove_device_confirm_lead',
      'remove_device_confirm_detail',
      'wifi_usb_title',
      'wifi_usb_enable_btn',
      'wifi_lan_scan_btn',
      'guide_modal_title',
      'guide_tab_why',
      'guide_tab_island',
      'guide_tab_dual',
      'guide_tab_secure',
      'guide_tab_multi',
      'btn_activate_official_apk',
      'btn_configure_guide',
    ]) {
      expect(I18N.fr[key]?.trim().length).toBeGreaterThan(0);
      expect(I18N.en[key]?.trim().length).toBeGreaterThan(0);
      expect(I18N.es[key]?.trim().length).toBeGreaterThan(0);
    }

    // Ensure removed cloner/OAuth keys stay purged across all locales
    for (const removedKey of [
      'btn_act_clone1_1click',
      'acc_preparing',
      'delete_clone_title',
      'delete_clone_confirm_msg',
      'btn_update_clone',
      'btn_update_clone_title',
      'oauth_auto_badge',
      'oauth_auto_title',
      'btn_reset_adb_prefs',
      'toast_adb_prefs_reset',
      'toast_android_prefs_reset',
    ]) {
      expect(I18N.fr[removedKey]).toBeUndefined();
      expect(I18N.en[removedKey]).toBeUndefined();
      expect(I18N.es[removedKey]).toBeUndefined();
    }

    expect(I18N.en.next_launch_banner_msg).not.toBe(I18N.fr.next_launch_banner_msg);
    expect(I18N.es.next_launch_banner_msg).not.toBe(I18N.fr.next_launch_banner_msg);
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
        raw: "[INFO] Activation de l'APK officiel sur le profil 10...",
        en: 'Activating official APK on profile 10...',
        es: 'Activando el APK oficial en el perfil 10...',
      },
    ];

    for (const c of cases) {
      expect(translateLogMessage(c.raw, 'en', false)).toBe(c.en);
      expect(translateLogMessage(c.raw, 'es', false)).toBe(c.es);
    }
  });

  it('translates device, capture/profile and launch rules across EN/ES and leaves unmatched text readable without U+2014', () => {
    const extraCases = [
      {
        raw: '[DISCONNECT] Tous les appareils ont été déconnectés.',
        en: 'All devices have been disconnected.',
        es: 'Todos los dispositivos se han desconectado.',
      },
      {
        raw: '[INFO] Appareils et comptes synchronisés.',
        en: 'Devices and accounts synchronized.',
        es: 'Dispositivos y cuentas sincronizados.',
      },
      {
        raw: "[SUCCESS] Capture d'écran enregistrée : C:\\Captures\\shot.png",
        en: 'Screenshot saved: C:\\Captures\\shot.png',
        es: 'Captura de pantalla guardada: C:\\Captures\\shot.png',
      },
      {
        raw: '[SUCCESS] DOFUS Touch officiel activé sur le profil 10.',
        en: 'Official DOFUS Touch enabled on profile 10.',
        es: 'DOFUS Touch oficial activado en el perfil 10.',
      },
      {
        raw: '[ACTION] Relance de Compte 1...',
        en: 'Relaunching Compte 1...',
        es: 'Relanzando Compte 1...',
      },
    ];

    for (const c of extraCases) {
      const enOut = translateLogMessage(c.raw, 'en', false);
      const esOut = translateLogMessage(c.raw, 'es', false);
      expect(enOut).toBe(c.en);
      expect(esOut).toBe(c.es);
      expect(enOut).not.toContain('\u2014');
      expect(esOut).not.toContain('\u2014');
    }

    const unmatched = '[INFO] Custom diagnostic detail 42';
    expect(translateLogMessage(unmatched, 'en', false)).toBe('Custom diagnostic detail 42');
  });

  it('preserves raw technical stacktraces when technicalMode is enabled', () => {
    const raw = '[scrcpy-0-err] java.lang.IllegalArgumentException: Failed to initialize video/hevc';
    expect(translateLogMessage(raw, 'en', true)).toBe(raw);
    expect(translateLogMessage(raw, 'es', true)).toBe(raw);
  });
});
