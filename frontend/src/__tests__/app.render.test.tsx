import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import App from '../App';
import { classifyAlmanaxBonus, resolveAccountAlias, resolveAccountClass } from '../types/dtsync';
import { copyAlmanaxShoppingList } from '../utils/almanax';
import { clampPort, keyEventToVk } from '../hooks/hotkeyUtils';
import { translateLogMessage } from '../i18n/logTranslator';

afterEach(() => {
  cleanup();
  for (const k of [
    'dtsync_lang',
    'dtsync_daily_timers',
    'dtsync_battery_protect',
    'dtsync_battery_unrestricted',
    'dtsync_auto_maximize',
  ]) {
    window.localStorage?.removeItem(k);
    if (window.inMemoryStorage) delete window.inMemoryStorage[k];
    if (window.__INITIAL_APP_SETTINGS__) delete window.__INITIAL_APP_SETTINGS__[k];
  }
});

describe('DTSync App rendered UI & accessibility', () => {
  it('renders onboarding wizard at 0 devices and toggles language EN/ES live', () => {
    const { container } = render(<App />);

    expect(container.querySelector('#panel-devices-count')?.textContent).toBe('0');
    expect(container.querySelector('#btn-header-wifi')).not.toBeNull();
    expect(container.querySelector('#btn-open-usb-guide')).not.toBeNull();
    expect(container.querySelector('#btn-header-shortcuts')).not.toBeNull();

    const enBtn = container.querySelector('#btn-lang-en') as HTMLButtonElement;
    fireEvent.click(enBtn);
    expect(screen.getByText('Quality')).toBeTruthy();
    expect(container.querySelector('#btn-header-wifi')?.textContent).toContain('Connect via Wi-Fi');

    const esBtn = container.querySelector('#btn-lang-es') as HTMLButtonElement;
    fireEvent.click(esBtn);
    expect(screen.getByText('Calidad')).toBeTruthy();
    expect(container.querySelector('#btn-header-wifi')?.textContent).toContain('Conectar vía Wi-Fi');
  });

  it('opens and closes keyboard shortcuts modal via button and Escape', () => {
    const { container } = render(<App />);

    const shortcutBtn = container.querySelector('#btn-header-shortcuts') as HTMLButtonElement;
    fireEvent.click(shortcutBtn);
    const modal = container.querySelector('#shortcuts-modal');
    expect(modal).not.toBeNull();
    expect(modal?.getAttribute('role')).toBe('dialog');
    expect(modal?.getAttribute('aria-modal')).toBe('true');

    fireEvent.keyDown(window, { key: 'Escape' });
    expect(container.querySelector('#shortcuts-modal')).toBeNull();
  });

  it('hides USB missing warning on QR tab and shows it on USB cable tab', () => {
    const { container } = render(<App />);

    const wifiBtn = container.querySelector('#btn-header-wifi') as HTMLButtonElement;
    fireEvent.click(wifiBtn);

    expect(container.querySelector('#wifi-connect-modal')).not.toBeNull();
    expect(container.querySelector('#usb-debug-test-banner')).toBeNull();

    const usbTab = container.querySelector('#btn-wifi-tab-usb') as HTMLButtonElement;
    fireEvent.click(usbTab);
    expect(container.querySelector('#usb-debug-test-banner')).not.toBeNull();
  });

  it('exposes F1-F8 slot cards, auto-tile launch toggle, team memo input and Fair-Play helpers', () => {
    const { container } = render(<App />);

    const memo = container.querySelector('#team-note-input') as HTMLInputElement;
    expect(memo).not.toBeNull();
    fireEvent.change(memo, { target: { value: 'Donjon Bworker Zaap Sufokia' } });
    expect(memo.value).toBe('Donjon Bworker Zaap Sufokia');

    const formatTab = container.querySelector('#tab-btn-screen') as HTMLButtonElement;
    fireEvent.click(formatTab);
    expect(container.querySelector('#btn-toggle-auto-tile-after-launch')).not.toBeNull();

    const sysTab = container.querySelector('#tab-btn-maintenance') as HTMLButtonElement;
    fireEvent.click(sysTab);
    for (let slot = 1; slot <= 8; slot++) {
      expect(container.querySelector(`#slot-card-${slot}`)).not.toBeNull();
    }

    expect(classifyAlmanaxBonus('+50% XP récolte', '')?.badge).toBe('XP+');
    expect(classifyAlmanaxBonus('Économie de 15% sur les ingrédients', '')?.badge).toBe('Éco+');
    expect(classifyAlmanaxBonus('Drop augmenté', '')?.badge).toBe('Drop+');
    expect(resolveAccountClass({ 'SER_A:0': 'iop', 'SER_B:0': 'cra' }, 'SER_A', 0)?.name).toBe('Iop');
    expect(resolveAccountClass({ 'SER_A:0': 'iop', 'SER_B:0': 'cra' }, 'SER_B', 0)?.name).toBe('Crâ');
    expect(resolveAccountAlias({ 'SER_A:0': 'Perso A', '0': 'Legacy' }, 'SER_A', 0, 'Compte 1')).toBe('Perso A');
    expect(resolveAccountAlias({ 'SER_A:0': 'Perso A', '0': 'Legacy' }, 'SER_B', 0, 'Compte 1')).toBe('Legacy');
    expect(resolveAccountAlias({}, 'SER_B', 0, 'Compte 1')).toBe('Compte 1');
  });

  it('keeps target device select at Tous when applyAllDevices is checked, toggles Zen Mirror, and avoids auto-opening Almanax drawer', () => {
    const { container } = render(<App />);

    act(() => {
      const win = window as unknown as { updateMultiDevices?: (list: unknown[]) => void };
      win.updateMultiDevices?.([
        {
          serial: 'TAB_1',
          model: 'Galaxy Tab S9',
          custom_name: '',
          manufacturer: 'Samsung',
          form_factor: 'tablet',
          connection_type: 'USB 3.0',
          is_connected: true,
          is_mirror_active: false,
          is_paused: false,
          battery_percent: 80,
          temperature_c: 34.5,
          latency_ms: 4,
          accounts: [
            {
              slot: 1,
              user_id: 0,
              display_name: 'Compte 1',
              kind_desc: 'Principal',
              color_hex: '#00E5C0',
              state: 'Ready',
              status_badge: 'Prêt',
              can_auto_install: false,
              action_type: 'launch',
            },
          ],
        },
      ]);
    });

    const targetSelect = container.querySelector('#select-target-device') as HTMLSelectElement;
    const applyAllChk = container.querySelector('#chk-apply-all-devices') as HTMLInputElement;
    expect(applyAllChk.checked).toBe(true);
    expect(targetSelect.disabled).toBe(true);
    expect(targetSelect.value).toBe('');

    const almanaxTab = container.querySelector('#tab-btn-almanax') as HTMLButtonElement;
    fireEvent.click(almanaxTab);
    expect(container.querySelector('#right-tab-almanax')).not.toBeNull();
    expect(container.querySelector('#almanax-slide-drawer')?.classList.contains('open')).toBe(false);

    const dailyTab = container.querySelector('#tab-btn-daily') as HTMLButtonElement;
    fireEvent.click(dailyTab);
    expect(container.querySelectorAll('#daily-planner-list > div:first-child input[type="checkbox"]').length).toBe(1);

    const zenBtn = container.querySelector('#btn-toggle-zen-mirror') as HTMLButtonElement;
    fireEvent.click(zenBtn);
    expect(container.querySelector('#zen-mirror-cockpit')).not.toBeNull();

    const exitZenBtn = container.querySelector('#btn-exit-zen-mirror') as HTMLButtonElement;
    fireEvent.click(exitZenBtn);
    expect(container.querySelector('#zen-mirror-cockpit')).toBeNull();
  });

  it('supports AV1 + Audio Focus controls, Mini-HUD toggle, Almanax 30d filter, manual timers, and ambre-nuit theme', () => {
    const { container } = render(<App />);

    // 1. ambre-nuit theme
    const themeSelect = container.querySelector('#header-theme-select') as HTMLSelectElement;
    fireEvent.change(themeSelect, { target: { value: 'ambre-nuit' } });
    expect(document.documentElement.getAttribute('data-theme')).toBe('ambre-nuit');

    // 2. AV1, auto USB/Wi-Fi profile & Comfort stream switches + ? help tips in Quality tab
    expect(container.querySelector('#codec-av1')).not.toBeNull();
    expect(container.querySelector('#btn-toggle-auto-codec')).not.toBeNull();
    expect(container.querySelector('#btn-toggle-low-latency-idr')).not.toBeNull();
    expect(container.querySelector('#btn-toggle-render-d3d11')).not.toBeNull();
    const av1HelpBtn = container.querySelector('#help-tip-codec-av1') as HTMLElement;
    expect(av1HelpBtn).not.toBeNull();
    fireEvent.click(av1HelpBtn);
    expect(container.querySelector('#codec-help-banner')?.textContent).toContain('AV1');

    // 3. System tab: minimize-to-tray, keep-game-on-close, and Audio Focus controls
    fireEvent.click(container.querySelector('#tab-btn-maintenance') as HTMLButtonElement);
    expect(container.querySelector('#btn-toggle-minimize-to-tray')).not.toBeNull();
    expect(container.querySelector('#btn-toggle-keep-game-on-close')).not.toBeNull();
    const audioSelect = container.querySelector('#select-audio-focus-mode') as HTMLSelectElement;
    expect(audioSelect).not.toBeNull();
    fireEvent.change(audioSelect, { target: { value: 'active_only' } });
    expect(container.querySelector('#btn-duck-12')).not.toBeNull();
    expect(container.querySelector('#btn-duck-mute')).not.toBeNull();
    expect(container.querySelector('#btn-toggle-mirror-audio-dup')).not.toBeNull();

    // Format tab: Win11 colored borders + Miroir Pro controls
    fireEvent.click(container.querySelector('#tab-btn-screen') as HTMLButtonElement);
    expect(container.querySelector('#btn-toggle-win11-borders')).not.toBeNull();
    expect(container.querySelector('#select-mirror-orientation')).not.toBeNull();
    expect(container.querySelector('#input-mirror-crop')).not.toBeNull();
    expect(container.querySelector('#btn-toggle-gamepad-uhid')).not.toBeNull();

    // 4. Mini-HUD toggle & window.updateActiveWindows
    act(() => {
      const win = window as unknown as { updateActiveWindows?: (list: unknown[]) => void };
      win.updateActiveWindows?.([
        { hwnd: 101, title: 'DTSync - Compte 1 (F1)', slot: 1, is_mirror: false, pid: 10, is_foreground: true, is_pip: false },
      ]);
    });
    fireEvent.click(container.querySelector('#btn-toggle-mini-hud') as HTMLButtonElement);
    const hud = container.querySelector('#mini-hud-bar');
    expect(hud).not.toBeNull();
    expect(hud?.textContent).toContain('F1');
    fireEvent.click(container.querySelector('#btn-exit-mini-hud') as HTMLButtonElement);
    expect(container.querySelector('#mini-hud-bar')).toBeNull();

    // 5. Almanax 30d + profession tag filter
    act(() => {
      const win = window as unknown as { updateAlmanaxData?: (days: unknown[]) => void };
      win.updateAlmanaxData?.([
        {
          date: '2026-11-27',
          day_offset: 0,
          day_label: "Aujourd'hui",
          meryde_name: 'M1',
          meryde_desc: '',
          bonus_title: 'Récolte Alchimiste',
          bonus_desc: 'Bonus plantes',
          quest_name: 'Q1',
          item_name: 'Trèfle',
          item_quantity: 5,
          item_icon_url: 'https://example.com/1.png',
          tags: ['Alchimiste'],
        },
        {
          date: '2026-11-28',
          day_offset: 1,
          day_label: 'Demain',
          meryde_name: 'M2',
          meryde_desc: '',
          bonus_title: 'XP Combat',
          bonus_desc: 'XP +50%',
          quest_name: 'Q2',
          item_name: 'Laine',
          item_quantity: 2,
          item_icon_url: 'https://example.com/2.png',
          tags: ['XP'],
        },
      ]);
    });
    fireEvent.click(container.querySelector('#tab-btn-almanax') as HTMLButtonElement);
    const searchInput = container.querySelector('#almanax-tab-search') as HTMLInputElement;
    fireEvent.change(searchInput, { target: { value: 'Laine' } });
    expect(container.querySelector('#almanax-forecast-container')?.textContent).toContain('Laine');
    const detailBtn = container.querySelector('#almanax-forecast-container button') as HTMLButtonElement;
    fireEvent.click(detailBtn);
    const detailModal = container.querySelector('#almanax-detail-modal');
    expect(detailModal).not.toBeNull();
    expect(detailModal?.parentElement?.classList.contains('modal-backdrop')).toBe(true);
    fireEvent.keyDown(window, { key: 'Escape' });
    expect(container.querySelector('#almanax-detail-modal')).toBeNull();

    // 6. Manual timers in Daily tab
    fireEvent.click(container.querySelector('#tab-btn-daily') as HTMLButtonElement);
    expect(container.querySelector('#daily-timers-section')).not.toBeNull();
    expect(container.querySelector('#daily-timers-section')?.textContent).toContain('00:00 UTC');

    // 7. Selecting a device tab (S10 ultra) must target that exact device on Mirror toggle
    const win = window as unknown as {
      updateMultiDevices?: (list: unknown[]) => void;
      chrome?: { webview?: { postMessage?: (raw: string) => void } };
    };
    const prevChrome = win.chrome;
    const posted: Array<Record<string, unknown>> = [];
    win.chrome = {
      webview: {
        postMessage: (raw: string) => {
          try {
            posted.push(JSON.parse(raw) as Record<string, unknown>);
          } catch {
            // ignore non-JSON
          }
        },
      },
    };
    try {
      act(() => {
        win.updateMultiDevices?.([
          {
            serial: 'USB_S10',
            model: 'S10 ultra',
            custom_name: '',
            manufacturer: 'samsung',
            form_factor: 'tablet',
            connection_type: 'USB',
            is_connected: true,
            is_mirror_active: false,
            is_paused: false,
            battery_percent: 80,
            temperature_c: 32,
            latency_ms: 3,
            accounts: [],
          },
          {
            serial: '192.0.2.10:5555',
            model: 'SM T220',
            custom_name: '',
            manufacturer: 'samsung',
            form_factor: 'tablet',
            connection_type: 'Wi-Fi',
            is_connected: true,
            is_mirror_active: false,
            is_paused: false,
            battery_percent: 70,
            temperature_c: 33,
            latency_ms: 12,
            accounts: [],
          },
        ]);
      });
      const s10Tab = Array.from(container.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('S10 ultra (USB)'),
      ) as HTMLButtonElement;
      expect(s10Tab).toBeDefined();
      fireEvent.click(s10Tab);
      expect(posted).toContainEqual({
        action: 'set_active_device',
        device_serial: 'USB_S10',
        serial: 'USB_S10',
      });
      posted.length = 0;
      fireEvent.click(container.querySelector('#btn-mirror') as HTMLButtonElement);
      expect(posted).toContainEqual({
        action: 'toggle_mirror',
        device_serial: 'USB_S10',
        serial: 'USB_S10',
      });

      // Highlighted CODEC fallback badge in log drawer + live language switch + persistence
      act(() => {
        const logWin = window as unknown as { appendLog?: (msg: string) => void };
        logWin.appendLog?.(
          '[CODEC-AUTO] Cette tablette (SM-T220) ne supporte pas le codec H.265 (HEVC). Bascule automatique vers H.264...',
        );
      });
      const logDrawer = container.querySelector('#log-drawer');
      expect(logDrawer?.textContent).toContain('CODEC');
      expect(logDrawer?.textContent).toContain('ne supporte pas le codec H.265');

      // Switch to EN: existing log translates immediately AND newly appended logs arrive in EN
      posted.length = 0;
      fireEvent.click(container.querySelector('#btn-lang-en') as HTMLButtonElement);
      expect(posted).toContainEqual({
        action: 'save_app_setting',
        key: 'dtsync_lang',
        value: 'en',
      });
      expect(logDrawer?.textContent).toContain('does not support H.265 (HEVC) codec');

      act(() => {
        const logWin = window as unknown as { appendLog?: (msg: string) => void };
        logWin.appendLog?.(
          '[SUCCESS] Dofus Touch lancé avec succès pour Compte 1 (com.ankama.dofustouch) sur affichage 113 !',
        );
      });
      expect(logDrawer?.textContent).toContain(
        'DOFUS Touch launched successfully for Account 1 (com.ankama.dofustouch) on display 113!',
      );

      // Switch to ES: all logs update live
      fireEvent.click(container.querySelector('#btn-lang-es') as HTMLButtonElement);
      expect(logDrawer?.textContent).toContain('no admite el códec H.265 (HEVC)');
      expect(logDrawer?.textContent).toContain(
        'DOFUS Touch iniciado con éxito para Cuenta 1 (com.ankama.dofustouch) en pantalla 113.',
      );
    } finally {
      win.chrome = prevChrome;
    }
  });

  it('defers saved Wi-Fi auto-connect until first multiDevices snapshot and drains pre-mount queue without toggles', () => {
    const win = window as unknown as {
      __dtsyncQueue?: Array<[string, unknown[]]>;
      chrome?: { webview?: { postMessage?: (raw: string) => void } };
      updateSavedDevices?: (list: unknown[]) => void;
      updateMultiDevices?: (list: unknown[]) => void;
    };
    const prevChrome = win.chrome;
    const posted: Array<Record<string, unknown>> = [];
    win.chrome = {
      webview: {
        postMessage: (raw: string) => {
          try {
            posted.push(JSON.parse(raw) as Record<string, unknown>);
          } catch {
            // ignore
          }
        },
      },
    };
    win.__dtsyncQueue = [
      ['updateBatteryProtectState', [true]],
      ['updateMuteState', [true]],
    ];

    try {
      render(<App />);

      // Pre-mount battery/mute updates must not bounce back as toggle commands
      expect(posted.some((p) => p.action === 'toggle_battery_protect')).toBe(false);
      expect(posted.some((p) => p.action === 'toggle_mute')).toBe(false);
      expect(posted.some((p) => p.action === 'set_app_setting')).toBe(false);

      // Saved auto-connect arriving before multiDevices must NOT connect an already-online tablet
      act(() => {
        win.updateSavedDevices?.([
          {
            id: '192.168.1.99:5555',
            name: 'Tab Online',
            model: 'SM-T220',
            ip: '192.168.1.99',
            port: 5555,
            connection_type: 'Wi-Fi',
            last_seen: 1700000000,
            auto_connect: true,
          },
        ]);
      });
      expect(posted.some((p) => p.action === 'connect_saved_device')).toBe(false);

      act(() => {
        win.updateMultiDevices?.([
          {
            serial: '192.168.1.99:5555',
            model: 'SM-T220',
            manufacturer: 'samsung',
            form_factor: 'tablet',
            connection_type: 'Wi-Fi',
            is_connected: true,
            is_mirror_active: false,
            is_paused: false,
            battery_percent: 80,
            temperature_c: 31,
            latency_ms: 8,
            accounts: [],
          },
        ]);
      });
      expect(posted.some((p) => p.action === 'connect_saved_device')).toBe(false);
    } finally {
      win.chrome = prevChrome;
      delete win.__dtsyncQueue;
    }
  });

  it('renders Dalle OFF header pill, Mini-HUD aliases/class dots & Grille/Focus/Confort actions, Almanax 7j/30j tags, and rejects bare/duplicate hotkeys', () => {
    window.localStorage?.setItem('dtsync_account_classes', JSON.stringify({ 'TAB_A:0': 'iop' }));
    const { container } = render(<App />);
    const win = window as unknown as {
      updateTabletScreenState?: (off: boolean) => void;
      updateAccountAliases?: (aliases: Record<string, string>) => void;
      updateMultiDevices?: (list: unknown[]) => void;
      updateActiveWindows?: (list: unknown[]) => void;
      updateAlmanaxData?: (days: unknown[]) => void;
    };

    try {
      act(() => {
        win.updateTabletScreenState?.(true);
        win.updateAccountAliases?.({ 'TAB_A:0': 'MainIop' });
        win.updateMultiDevices?.([
          {
            serial: 'TAB_A',
            model: 'Galaxy Tab S9',
            custom_name: '',
            manufacturer: 'Samsung',
            form_factor: 'tablet',
            connection_type: 'USB',
            is_connected: true,
            is_mirror_active: false,
            is_paused: false,
            battery_percent: 90,
            temperature_c: 32,
            latency_ms: 4,
            accounts: [
              {
                slot: 1,
                user_id: 0,
                package_name: 'com.ankama.dofustouch',
                display_name: 'Compte 1',
                state: 'Ready',
                action_type: 'launch',
                is_running: true,
              },
            ],
          },
        ]);
        win.updateActiveWindows?.([
          { hwnd: 101, slot: 1, title: 'MainIop', is_foreground: true, is_mirror: false },
        ]);
        win.updateAlmanaxData?.(
          Array.from({ length: 12 }, (_, idx) => ({
            date: `2026-12-${String(idx + 1).padStart(2, '0')}`,
            day_offset: idx,
            day_label: idx === 0 ? "Aujourd'hui" : `J+${idx}`,
            meryde_name: `M${idx}`,
            meryde_desc: '',
            bonus_title: 'Craft Bricoleur',
            bonus_desc: 'Economie 15%',
            quest_name: `Q${idx}`,
            item_name: `Bois ${idx}`,
            item_quantity: 2,
            item_icon_url: `https://example.com/${idx}.png`,
            tags: ['Bricoleur'],
          })),
        );
      });

      expect(container.querySelector('#btn-header-screen-off')?.textContent).toContain('Dalle OFF');

      // Mini-HUD checks: Grille, Focus, Confort + F1 · MainIop + class dot
      fireEvent.click(container.querySelector('#btn-toggle-mini-hud') as HTMLButtonElement);
      const hud = container.querySelector('#mini-hud-bar');
      expect(hud).not.toBeNull();
      expect(hud?.textContent).toContain('Grille');
      expect(hud?.textContent).toContain('Focus');
      expect(hud?.textContent).toContain('Confort');
      expect(hud?.textContent).toContain('F1 · MainIop');
      expect(hud?.querySelector('button[title="F1 · MainIop (Iop)"]')).not.toBeNull();
      fireEvent.click(container.querySelector('#btn-exit-mini-hud') as HTMLButtonElement);

      // Almanax Drawer checks: all 15 filter tags including Bricoleur + 7j / 30j copy toggle
      fireEvent.click(container.querySelector('#tab-btn-almanax') as HTMLButtonElement);
      const openDrawerBtn = Array.from(
        container.querySelector('#right-tab-almanax')?.querySelectorAll('button') || [],
      ).find((b) => b.textContent?.includes('Ouvrir volet')) as HTMLButtonElement;
      expect(openDrawerBtn).toBeDefined();
      fireEvent.click(openDrawerBtn);
      const drawer = container.querySelector('#almanax-slide-drawer');
      expect(drawer).not.toBeNull();
      expect(drawer?.textContent).toContain('Bricoleur');
      const copyBtn = container.querySelector('#btn-copy-almanax-list') as HTMLButtonElement;
      expect(copyBtn?.textContent).toContain('Copier 30j');
      const btn7j = Array.from(drawer?.querySelectorAll('button') || []).find(
        (b) => b.textContent?.trim() === '7j',
      ) as HTMLButtonElement;
      expect(btn7j).toBeDefined();
      fireEvent.click(btn7j);
      expect(copyBtn?.textContent).toContain('Copier 7j');
      fireEvent.keyDown(window, { key: 'Escape' });

      // Hotkey validation: bare Control ignored, duplicate F2 rejected, valid F9 accepted
      fireEvent.click(container.querySelector('#tab-btn-maintenance') as HTMLButtonElement);
      fireEvent.click(container.querySelector('#slot-card-1') as HTMLButtonElement);
      expect(container.querySelector('#slot-1-key-display')?.textContent).toBe('...');

      fireEvent.keyDown(window, { key: 'Control', code: 'ControlLeft' });
      expect(container.querySelector('#slot-1-key-display')?.textContent).toBe('...');

      fireEvent.keyDown(window, { key: 'F2', code: 'F2' });
      expect(container.querySelector('#slot-1-key-display')?.textContent).toBe('...');

      fireEvent.keyDown(window, { key: 'F9', code: 'F9' });
      expect(container.querySelector('#slot-1-key-display')?.textContent).toBe('F9');
    } finally {
      window.localStorage?.removeItem('dtsync_account_aliases');
      window.localStorage?.removeItem('dtsync_account_classes');
    }
  });

  it('shows 3-step zero-device guide, strips (+1j/+2j/+3j) in Almanax, provides compact tab Copy 7j/30j, and shows Mini-HUD network/latency dot', () => {
    const { container } = render(<App />);

    // 1. Zero-device onboarding 3-step strip visible at 0 devices
    const guidedSteps = container.querySelector('#zero-device-guided-steps');
    expect(guidedSteps).not.toBeNull();
    expect(guidedSteps?.textContent).toContain('Brancher en USB ou Wi-Fi');
    expect(guidedSteps?.textContent).toContain('Autoriser le débogage RSA');
    expect(guidedSteps?.textContent).toContain('Lancer vos comptes en 1 clic');

    const win = window as unknown as {
      updateAlmanaxData?: (days: unknown[]) => void;
      updateMultiDevices?: (list: unknown[]) => void;
      updateVitals?: (v: unknown) => void;
    };

    act(() => {
      win.updateAlmanaxData?.([
        {
          date: '2026-12-01',
          day_offset: 0,
          day_label: "Aujourd'hui",
          meryde_name: 'M0',
          meryde_desc: '',
          bonus_title: 'Craft',
          bonus_desc: '',
          quest_name: 'Q0',
          item_name: 'Bois 0',
          item_quantity: 2,
          item_icon_url: 'https://example.com/0.png',
          tags: ['Bricoleur'],
        },
        {
          date: '2026-12-02',
          day_offset: 1,
          day_label: 'Demain (+1j)',
          meryde_name: 'M1',
          meryde_desc: '',
          bonus_title: 'XP',
          bonus_desc: '',
          quest_name: 'Q1',
          item_name: 'Bois 1',
          item_quantity: 3,
          item_icon_url: 'https://example.com/1.png',
          tags: ['XP'],
        },
        {
          date: '2026-12-03',
          day_offset: 2,
          day_label: 'Dans 2 jours (+2j)',
          meryde_name: 'M2',
          meryde_desc: '',
          bonus_title: 'Drop',
          bonus_desc: '',
          quest_name: 'Q2',
          item_name: 'Bois 2',
          item_quantity: 4,
          item_icon_url: 'https://example.com/2.png',
          tags: ['Drop'],
        },
      ]);
      win.updateMultiDevices?.([
        {
          serial: '192.168.1.50:38123',
          model: 'Galaxy Tab S9',
          custom_name: '',
          manufacturer: 'Samsung',
          form_factor: 'tablet',
          connection_type: 'Wi-Fi',
          is_connected: true,
          is_mirror_active: false,
          is_paused: false,
          battery_percent: 85,
          temperature_c: 34,
          latency_ms: 75,
          accounts: [],
        },
      ]);
      win.updateVitals?.({
        battery_percent: 85,
        is_charging: false,
        temperature_c: 34,
        latency_ms: 75,
        free_ram_gb: '4.2',
        cpu_percent: 20,
        gpu_percent: 15,
        fps: 60,
        bandwidth_mbps: '8.0',
        connection_type: 'Wi-Fi',
      });
    });

    // Zero-device strip hides once a tablet is connected
    expect(container.querySelector('#zero-device-guided-steps')).toBeNull();

    // 2. Almanax shows exact dates (Aujourd'hui · 1 Déc., Demain · 2 Déc., 3 Déc.) with no Dans X jours / +Nj
    fireEvent.click(container.querySelector('#tab-btn-almanax') as HTMLButtonElement);
    expect(container.querySelector('#almanax-today-card')?.textContent).toContain("Aujourd'hui · 1 Déc.");
    const forecastText = container.querySelector('#almanax-forecast-container')?.textContent || '';
    expect(forecastText).toContain('Demain · 2 Déc.');
    expect(forecastText).toContain('3 Déc.');
    expect(forecastText).not.toContain('Dans 2 jours');
    expect(forecastText).not.toContain('+1j');
    expect(forecastText).not.toContain('+2j');
    expect(container.querySelector('#btn-copy-almanax-tab-list')?.textContent).toContain('Copier 30j');

    // 3. Mini-HUD shows Wi-Fi pill and amber network dot when latency_ms >= 60
    fireEvent.click(container.querySelector('#btn-toggle-mini-hud') as HTMLButtonElement);
    const netDot = container.querySelector('#mini-hud-net-dot');
    expect(netDot).not.toBeNull();
    expect(netDot?.className).toContain('bg-amber-400');
    expect(container.querySelector('#mini-hud-bar')?.textContent).toContain('Wi-Fi');
  });

  it('maps AZERTY digits, Space, and port clamping cleanly without NaN or wrong VK codes', () => {
    expect(keyEventToVk({ key: '&', code: 'Digit1', keyCode: 49 } as KeyboardEvent)).toEqual({
      vk: 0x31,
      label: '1',
    });
    expect(keyEventToVk({ key: 'é', code: 'Digit2', keyCode: 50 } as KeyboardEvent)).toEqual({
      vk: 0x32,
      label: '2',
    });
    expect(keyEventToVk({ key: 'Spacebar', code: 'Space', keyCode: 32 } as KeyboardEvent)).toEqual({
      vk: 0x20,
      label: 'Space',
    });
    expect(clampPort('', 5555)).toBe(5555);
    expect(clampPort('abc', 37000)).toBe(37000);
    expect(clampPort('99999', 5555)).toBe(5555);
    expect(clampPort('38123', 37000)).toBe(38123);
  });

  it('preserves dtsync_auto_maximize=false, battery protection across disconnected vitals, and filtered Almanax copy', async () => {
    const clipboardWrites: string[] = [];
    Object.defineProperty(navigator, 'clipboard', {
      value: {
        writeText: vi.fn((text: string) => {
          clipboardWrites.push(text);
          return Promise.resolve();
        }),
      },
      configurable: true,
    });

    const { container } = render(<App />);

    act(() => {
      const win = window as unknown as {
        initAppSettings?: (s: Record<string, string>) => void;
        updateVitals?: (v: Record<string, unknown>) => void;
        updateAlmanaxData?: (days: unknown[]) => void;
      };
      win.initAppSettings?.({
        dtsync_auto_maximize: 'false',
        dtsync_battery_protect: 'true',
      });
      // Disconnected vitals tick must NOT reset user's dtsync_battery_protect preference
      win.updateVitals?.({
        battery_percent: null,
        is_charging: false,
        is_battery_protected_80: false,
        thermal_status: 'Normal',
        temperature_c: null,
        free_ram_gb: null,
        cpu_load_percent: null,
        gpu_load_percent: null,
        latency_ms: null,
        live_bandwidth_mbps: null,
      });
      win.updateAlmanaxData?.([
        {
          date: '2026-12-01',
          day_offset: 0,
          day_label: "Aujourd'hui",
          meryde_name: 'M0',
          meryde_desc: '',
          bonus_title: 'Récolte Alchimiste',
          bonus_desc: '',
          quest_name: 'Q0',
          item_name: 'Sauge',
          item_quantity: 5,
          item_icon_url: 'https://example.com/0.png',
          tags: ['Alchimiste'],
        },
        {
          date: '2026-12-02',
          day_offset: 1,
          day_label: 'Demain',
          meryde_name: 'M1',
          meryde_desc: '',
          bonus_title: 'Bonus XP',
          bonus_desc: '',
          quest_name: 'Q1',
          item_name: 'Laine de Bouftou',
          item_quantity: 3,
          item_icon_url: 'https://example.com/1.png',
          tags: ['XP'],
        },
      ]);
    });

    // Check auto-maximize stays OFF when setting is "false"
    fireEvent.click(container.querySelector('#tab-btn-screen') as HTMLButtonElement);
    expect(container.querySelector('#btn-toggle-auto-maximize')?.getAttribute('aria-checked')).toBe(
      'false',
    );

    // Check battery protection preserved when no device connected
    fireEvent.click(container.querySelector('#tab-btn-maintenance') as HTMLButtonElement);
    expect(container.querySelector('#btn-battery-protect')?.getAttribute('aria-checked')).toBe(
      'true',
    );

    // Check Almanax filtered copy excludes today's item if it doesn't match the active filter
    fireEvent.click(container.querySelector('#tab-btn-almanax') as HTMLButtonElement);
    fireEvent.change(container.querySelector('#almanax-tab-search') as HTMLInputElement, {
      target: { value: 'Laine' },
    });
    await act(async () => {
      fireEvent.click(container.querySelector('#btn-copy-almanax-tab-list') as HTMLButtonElement);
    });
    expect(clipboardWrites.length).toBeGreaterThan(0);
    expect(clipboardWrites[clipboardWrites.length - 1]).toContain('Laine de Bouftou');
    expect(clipboardWrites[clipboardWrites.length - 1]).not.toContain('Sauge');
  });

  it('persists manual Daily timers across tab unmounts and resets editing flag on device disconnect', () => {
    const { container } = render(<App />);

    // Start first manual timer, switch away to Quality tab, then return to Daily tab
    fireEvent.click(container.querySelector('#tab-btn-daily') as HTMLButtonElement);
    const startBtn = Array.from(
      container.querySelectorAll('#daily-timers-section button'),
    ).find((b) => b.textContent?.trim() === 'Démarrer') as HTMLButtonElement;
    expect(startBtn).toBeDefined();
    fireEvent.click(startBtn);

    fireEvent.click(container.querySelector('#tab-btn-quality') as HTMLButtonElement);
    expect(container.querySelector('#daily-timers-section')).toBeNull();
    fireEvent.click(container.querySelector('#tab-btn-daily') as HTMLButtonElement);
    const pauseBtn = Array.from(
      container.querySelectorAll('#daily-timers-section button'),
    ).find((b) => b.textContent?.trim() === 'Pause');
    expect(pauseBtn).toBeDefined();

    // Begin renaming a connected device, then disconnect it mid-edit
    act(() => {
      const win = window as unknown as {
        updateMultiDevices?: (list: unknown[]) => void;
      };
      win.updateMultiDevices?.([
        {
          serial: 'TAB-UNPLUG',
          model: 'Galaxy Tab S9',
          custom_name: '',
          manufacturer: 'Samsung',
          form_factor: 'tablet',
          connection_type: 'USB',
          is_connected: true,
          is_mirror_active: false,
          is_paused: false,
          battery_percent: 90,
          temperature_c: 32,
          latency_ms: 4,
          accounts: [],
        },
      ]);
    });
    const renameBtn = container.querySelector('.device-name-title') as HTMLButtonElement;
    expect(renameBtn).not.toBeNull();
    fireEvent.click(renameBtn);
    expect((window as unknown as { _isEditingDeviceName?: boolean })._isEditingDeviceName).toBe(true);

    act(() => {
      // Simulate real disconnect while user was editing device name
      const win = window as unknown as {
        updateMultiDevices?: (list: unknown[]) => void;
      };
      win.updateMultiDevices?.([]);
    });
    expect((window as unknown as { _isEditingDeviceName?: boolean })._isEditingDeviceName).toBe(false);
    expect(translateLogMessage('[INFO] Éco arrière-plan : normal.', 'en')).toBe(
      'Background Eco: Normal.',
    );
  });

  it('toggles optional virtual IME local lock independently and shows update button for outdated clones', () => {
    const { container } = render(<App />);

    // 1. Optional IME policy switch exists under System tab and toggles state
    const sysTab = container.querySelector('#tab-btn-maintenance') as HTMLButtonElement;
    fireEvent.click(sysTab);
    const imeSwitch = container.querySelector('#btn-toggle-ime-policy-local') as HTMLButtonElement;
    expect(imeSwitch).not.toBeNull();
    expect(imeSwitch.getAttribute('aria-checked')).toBe('true');
    fireEvent.click(imeSwitch);
    expect(imeSwitch.getAttribute('aria-checked')).toBe('false');
    expect(container.querySelector('#btn-whitelist-battery')).not.toBeNull();

    // 2. Outdated clone (needs_update: true) shows 1-click update button
    act(() => {
      const win = window as unknown as { updateMultiDevices?: (list: unknown[]) => void };
      win.updateMultiDevices?.([
        {
          serial: 'TAB-UPD',
          model: 'Galaxy Tab S9',
          custom_name: '',
          manufacturer: 'Samsung',
          form_factor: 'tablet',
          connection_type: 'USB',
          is_connected: true,
          is_mirror_active: false,
          is_paused: false,
          battery_percent: 85,
          temperature_c: 31,
          latency_ms: 4,
          accounts: [
            {
              slot: 1,
              user_id: 0,
              display_name: 'Principal',
              kind_desc: 'Principal',
              color_hex: '#06B6D4',
              state: 'Ready',
              status_badge: 'Prêt',
              can_auto_install: false,
              action_type: 'launch',
              needs_update: false,
            },
            {
              slot: 2,
              user_id: 2,
              display_name: 'Clone 1',
              kind_desc: 'Clone APK 1',
              color_hex: '#A855F7',
              state: 'Ready',
              status_badge: 'Prêt',
              can_auto_install: false,
              action_type: 'launch',
              needs_update: true,
            },
          ],
        },
      ]);
    });
    expect(container.querySelector('#btn-update-clone-2')).not.toBeNull();
    expect(container.querySelector('#btn-update-clone-0')).toBeNull();
  });

  it('uses localized Soutenir label and crisp SVG reorder/collapse controls without raw glyphs', () => {
    const { container } = render(<App />);

    expect(container.querySelector('#btn-header-donate')?.textContent?.trim()).toBe('Soutenir');

    act(() => {
      const win = window as unknown as { updateMultiDevices?: (list: unknown[]) => void };
      win.updateMultiDevices?.([
        {
          serial: 'TAB-UNSLOP',
          model: 'Galaxy Tab S9',
          custom_name: '',
          manufacturer: 'Samsung',
          form_factor: 'tablet',
          connection_type: 'USB',
          is_connected: true,
          is_mirror_active: false,
          is_paused: false,
          battery_percent: 90,
          temperature_c: 32,
          latency_ms: 4,
          accounts: [
            {
              slot: 1,
              user_id: 0,
              display_name: 'Compte 1',
              kind_desc: 'Principal',
              color_hex: '#06B6D4',
              state: 'Ready',
              status_badge: 'Prêt',
              can_auto_install: false,
              action_type: 'launch',
            },
            {
              slot: 2,
              user_id: 2,
              display_name: 'Clone 1',
              kind_desc: 'Clone APK 1',
              color_hex: '#A855F7',
              state: 'Ready',
              status_badge: 'Prêt',
              can_auto_install: false,
              action_type: 'launch',
            },
          ],
        },
      ]);
    });

    const moveUp = container.querySelector('button[aria-label*="Monter Compte 1"]');
    expect(moveUp).not.toBeNull();
    expect(moveUp?.querySelector('svg')).not.toBeNull();
    expect(moveUp?.className).toContain('w-6');

    const collapseBtn = container.querySelector('.btn-device-collapse');
    expect(collapseBtn?.querySelector('svg')).not.toBeNull();
  });

  it('supports Spec 003 QoL controls, crash recovery toast, capture toast actions, diag export, and Almanax HDV summary', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', {
      value: { writeText },
      configurable: true,
    });

    const { container } = render(<App />);

    // 1. System tab exposes Hover-Focus & Swap XButtons switches
    fireEvent.click(container.querySelector('#tab-btn-maintenance') as HTMLButtonElement);
    const hoverSwitch = container.querySelector('#btn-toggle-hover-focus') as HTMLButtonElement;
    const swapSwitch = container.querySelector('#btn-toggle-swap-xbuttons') as HTMLButtonElement;
    expect(hoverSwitch).not.toBeNull();
    expect(swapSwitch).not.toBeNull();
    expect(hoverSwitch.getAttribute('aria-checked')).toBe('false');
    fireEvent.click(hoverSwitch);
    expect(hoverSwitch.getAttribute('aria-checked')).toBe('true');

    // 2. Format tab exposes Multi-monitor tiling toggle
    fireEvent.click(container.querySelector('#tab-btn-screen') as HTMLButtonElement);
    const multiMonSwitch = container.querySelector('#btn-toggle-multi-monitor-tiling') as HTMLButtonElement;
    expect(multiMonSwitch).not.toBeNull();
    fireEvent.click(multiMonSwitch);
    expect(multiMonSwitch.getAttribute('aria-checked')).toBe('true');

    // 3. Batch team capture button & Team launch bundle controls exist
    expect(container.querySelector('#btn-capture-team')).not.toBeNull();
    fireEvent.click(container.querySelector('#btn-create-new-team') as HTMLButtonElement);
    expect(container.querySelector('#select-team-layout')).not.toBeNull();
    expect(container.querySelector('#select-team-quality')).not.toBeNull();
    expect(container.querySelector('#select-team-audio')).not.toBeNull();
    expect(container.querySelector('#chk-team-comfort')).not.toBeNull();
    fireEvent.keyDown(window, { key: 'Escape' });

    // 4. Crash watchdog & Capture Saved toasts expose actionable buttons
    act(() => {
      const win = window as unknown as {
        updateInstanceCrashed?: (p: { serial: string; user_id: number; slot: number; name: string }) => void;
        updateCaptureSaved?: (p: { path: string; count: number }) => void;
      };
      win.updateInstanceCrashed?.({ serial: 'TAB-1', user_id: 2, slot: 2, name: 'Iop' });
      win.updateCaptureSaved?.({ path: 'C:\\shot.png', count: 2 });
    });
    const toastText = container.querySelector('#toast-container')?.textContent || '';
    expect(toastText).toContain('Iop');
    expect(toastText).toContain('Relancer');
    expect(toastText).toContain('Dossier');

    // 5. Almanax copyShoppingList includes aggregated HDV resource summary
    await copyAlmanaxShoppingList({
      days: [
        {
          date: '2026-12-01',
          day_offset: 0,
          day_label: 'Auj',
          meryde_name: 'M1',
          meryde_desc: '',
          bonus_title: 'XP',
          bonus_desc: '',
          quest_name: 'Q1',
          item_name: 'Laine de Bouftou',
          item_quantity: 5,
          item_icon_url: '',
        },
        {
          date: '2026-12-02',
          day_offset: 1,
          day_label: 'Demain',
          meryde_name: 'M2',
          meryde_desc: '',
          bonus_title: 'Drop',
          bonus_desc: '',
          quest_name: 'Q2',
          item_name: 'Laine de Bouftou',
          item_quantity: 3,
          item_icon_url: '',
        },
      ],
      multiplier: 4,
      rangeDays: 7,
      lang: 'fr',
      t: (_k, f) => f,
      showToast: vi.fn(),
    });
    const copied = writeText.mock.calls[0]?.[0] as string;
    expect(copied).toContain('Récapitulatif HDV');
    expect(copied).toContain('32x Laine de Bouftou');
  });

  it('hydrates and toggles #btn-whitelist-battery switch with dtsync_battery_unrestricted persistence and IPC payload', () => {
    const win = window as unknown as {
      initAppSettings?: (s: Record<string, string>) => void;
      chrome?: { webview?: { postMessage?: (raw: string) => void } };
    };
    const prevChrome = win.chrome;
    const posted: Array<Record<string, unknown>> = [];
    win.chrome = {
      webview: {
        postMessage: (raw: string) => {
          try {
            posted.push(JSON.parse(raw) as Record<string, unknown>);
          } catch {
            // ignore non-JSON
          }
        },
      },
    };

    try {
      const { container } = render(<App />);

      fireEvent.click(container.querySelector('#tab-btn-maintenance') as HTMLButtonElement);
      const batterySwitch = container.querySelector('#btn-whitelist-battery') as HTMLButtonElement;
      expect(batterySwitch).not.toBeNull();
      expect(batterySwitch.getAttribute('role')).toBe('switch');
      expect(batterySwitch.getAttribute('aria-checked')).toBe('false');

      // Hydrate from backend settings
      act(() => {
        win.initAppSettings?.({ dtsync_battery_unrestricted: 'true' });
      });
      expect(batterySwitch.getAttribute('aria-checked')).toBe('true');

      // Toggle OFF -> posts set_battery_unrestricted { enabled: false, apply_all: true }
      posted.length = 0;
      fireEvent.click(batterySwitch);
      expect(batterySwitch.getAttribute('aria-checked')).toBe('false');
      expect(window.localStorage?.getItem('dtsync_battery_unrestricted')).toBe('false');
      expect(posted).toContainEqual({
        action: 'set_battery_unrestricted',
        enabled: false,
        apply_all: true,
      });

      // Toggle ON -> posts set_battery_unrestricted { enabled: true, apply_all: true }
      posted.length = 0;
      fireEvent.click(batterySwitch);
      expect(batterySwitch.getAttribute('aria-checked')).toBe('true');
      expect(window.localStorage?.getItem('dtsync_battery_unrestricted')).toBe('true');
      expect(posted).toContainEqual({
        action: 'set_battery_unrestricted',
        enabled: true,
        apply_all: true,
      });

      // Help tip expands cleanly
      const helpBtn = container.querySelector('#help-tip-whitelist-battery') as HTMLButtonElement;
      expect(helpBtn).not.toBeNull();
      fireEvent.click(helpBtn);
      expect(container.querySelector('#help-box-whitelist-battery')).not.toBeNull();
    } finally {
      win.chrome = prevChrome;
    }
  });
});
