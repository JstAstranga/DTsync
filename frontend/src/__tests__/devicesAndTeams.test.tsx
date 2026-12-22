import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render } from '@testing-library/react';
import App from '../App';
import { classifyAlmanaxBonus, resolveAccountAlias, resolveAccountClass } from '../types/dtsync';
import { copyAlmanaxShoppingList } from '../utils/almanax';
import {
  cleanupDtsyncTestEnvironment,
  getWindowBridge,
  installIpcSpy,
  makeAccount,
  makeAlmanaxDay,
  makeDevice,
} from './testUtils';

afterEach(() => {
  cleanupDtsyncTestEnvironment();
});

describe('Devices, Accounts, Mini-HUD & Team Hub', () => {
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
      getWindowBridge().updateMultiDevices?.([
        makeDevice({
          serial: 'TAB_1',
          temperature_c: 34.5,
          battery_percent: 80,
        }),
      ]);
    });

    const targetSelect = container.querySelector('#select-target-device') as HTMLSelectElement;
    const applyAllChk = container.querySelector('#chk-apply-all-devices') as HTMLInputElement;
    expect(applyAllChk.checked).toBe(false);
    expect(targetSelect.disabled).toBe(false);
    fireEvent.click(applyAllChk);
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

  it('renders Dalle OFF header pill, Mini-HUD aliases/class dots & Grille/Focus/Confort actions, Almanax 7j/30j tags, and rejects bare/duplicate hotkeys', () => {
    window.localStorage?.setItem('dtsync_account_classes', JSON.stringify({ 'TAB_A:0': 'iop' }));
    const { container } = render(<App />);
    const win = getWindowBridge();

    try {
      act(() => {
        win.updateTabletScreenState?.(true);
        win.updateAccountAliases?.({ 'TAB_A:0': 'MainIop' });
        win.updateMultiDevices?.([
          makeDevice({
            serial: 'TAB_A',
            connection_type: 'USB',
            battery_percent: 90,
            temperature_c: 32,
            accounts: [
              makeAccount({
                slot: 1,
                user_id: 0,
                display_name: 'Compte 1',
                color_hex: '#06B6D4',
                is_running: true,
              }),
            ],
          }),
        ]);
        win.updateActiveWindows?.([
          { hwnd: 101, slot: 1, title: 'MainIop', is_foreground: true, is_mirror: false },
        ]);
        win.updateAlmanaxData?.(
          Array.from({ length: 12 }, (_, idx) =>
            makeAlmanaxDay({
              date: `2026-12-${String(idx + 1).padStart(2, '0')}`,
              day_offset: idx,
              day_label: idx === 0 ? "Aujourd'hui" : `J+${idx}`,
              meryde_name: `M${idx}`,
              bonus_title: 'Craft Bricoleur',
              bonus_desc: 'Economie 15%',
              quest_name: `Q${idx}`,
              item_name: `Bois ${idx}`,
              item_quantity: 2,
              item_icon_url: `https://example.com/${idx}.png`,
              tags: ['Bricoleur'],
            }),
          ),
        );
      });

      expect(container.querySelector('#btn-header-screen-off')?.textContent).toContain('Dalle OFF');

      fireEvent.click(container.querySelector('#btn-toggle-mini-hud') as HTMLButtonElement);
      const hud = container.querySelector('#mini-hud-bar');
      expect(hud).not.toBeNull();
      expect(hud?.textContent).toContain('Grille');
      expect(hud?.textContent).toContain('Focus');
      expect(hud?.textContent).toContain('Confort');
      expect(hud?.textContent).toContain('F1 · MainIop');
      expect(hud?.querySelector('button[title="F1 · MainIop (Iop)"]')).not.toBeNull();
      fireEvent.click(container.querySelector('#btn-exit-mini-hud') as HTMLButtonElement);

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

  it('persists manual Daily timers across tab unmounts and resets editing flag on device disconnect', () => {
    const { container } = render(<App />);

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

    const win = getWindowBridge();
    act(() => {
      win.updateMultiDevices?.([
        makeDevice({
          serial: 'TAB-UNPLUG',
          connection_type: 'USB',
          battery_percent: 90,
          temperature_c: 32,
          accounts: [],
        }),
      ]);
    });
    const renameBtn = container.querySelector('.device-name-title') as HTMLButtonElement;
    expect(renameBtn).not.toBeNull();
    fireEvent.click(renameBtn);
    expect(win._isEditingDeviceName).toBe(true);

    act(() => {
      win.updateMultiDevices?.([]);
    });
    expect(win._isEditingDeviceName).toBe(false);
  });

  it('toggles optional virtual IME local lock independently and renders native profile tiles without cloner controls', () => {
    const { container } = render(<App />);

    const sysTab = container.querySelector('#tab-btn-maintenance') as HTMLButtonElement;
    fireEvent.click(sysTab);
    const imeSwitch = container.querySelector('#btn-toggle-ime-policy-local') as HTMLButtonElement;
    expect(imeSwitch).not.toBeNull();
    expect(imeSwitch.getAttribute('aria-checked')).toBe('true');
    fireEvent.click(imeSwitch);
    expect(imeSwitch.getAttribute('aria-checked')).toBe('false');
    expect(container.querySelector('#btn-whitelist-battery')).not.toBeNull();

    act(() => {
      getWindowBridge().updateMultiDevices?.([
        makeDevice({
          serial: 'TAB-NATIVE',
          connection_type: 'USB',
          temperature_c: 31,
          accounts: [
            makeAccount({
              slot: 1,
              user_id: 0,
              display_name: 'Principal',
              kind_desc: 'Profil Principal',
              color_hex: '#06B6D4',
            }),
            makeAccount({
              slot: 2,
              user_id: 10,
              display_name: 'Compte 2',
              kind_desc: 'Island / Profil Pro',
              color_hex: '#10B981',
            }),
            makeAccount({
              slot: 3,
              user_id: 999,
              display_name: 'Compte 3',
              kind_desc: 'Dual App',
              color_hex: '#F59E0B',
            }),
            makeAccount({
              slot: 4,
              user_id: 150,
              display_name: 'Compte 4',
              kind_desc: 'Dossier Sécurisé',
              color_hex: '#38BDF8',
            }),
          ],
        }),
      ]);
    });
    expect(container.querySelector('.tile-principal')).not.toBeNull();
    expect(container.querySelector('.tile-island')).not.toBeNull();
    expect(container.querySelector('.tile-dual')).not.toBeNull();
    expect(container.querySelector('.tile-secure')).not.toBeNull();
    expect(container.querySelector('.tile-clone')).toBeNull();
    expect(container.querySelector('.device-oauth-badge')).toBeNull();
    expect(container.querySelector('[id^="btn-update-clone-"]')).toBeNull();
  });

  it('uses localized Soutenir label and crisp SVG reorder/collapse controls without raw glyphs', () => {
    const { container } = render(<App />);

    expect(container.querySelector('#btn-header-donate')?.textContent?.trim()).toBe('Soutenir');

    act(() => {
      getWindowBridge().updateMultiDevices?.([
        makeDevice({
          serial: 'TAB-UNSLOP',
          connection_type: 'USB',
          battery_percent: 90,
          temperature_c: 32,
          accounts: [
            makeAccount({
              slot: 1,
              user_id: 0,
              display_name: 'Compte 1',
              color_hex: '#06B6D4',
            }),
            makeAccount({
              slot: 2,
              user_id: 10,
              display_name: 'Compte 2',
              kind_desc: 'Island / Profil Pro',
              color_hex: '#A855F7',
            }),
          ],
        }),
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

    fireEvent.click(container.querySelector('#tab-btn-maintenance') as HTMLButtonElement);
    const hoverSwitch = container.querySelector('#btn-toggle-hover-focus') as HTMLButtonElement;
    const swapSwitch = container.querySelector('#btn-toggle-swap-xbuttons') as HTMLButtonElement;
    expect(hoverSwitch).not.toBeNull();
    expect(swapSwitch).not.toBeNull();
    expect(hoverSwitch.getAttribute('aria-checked')).toBe('false');
    fireEvent.click(hoverSwitch);
    expect(hoverSwitch.getAttribute('aria-checked')).toBe('true');

    fireEvent.click(container.querySelector('#tab-btn-screen') as HTMLButtonElement);
    const multiMonSwitch = container.querySelector('#btn-toggle-multi-monitor-tiling') as HTMLButtonElement;
    expect(multiMonSwitch).not.toBeNull();
    fireEvent.click(multiMonSwitch);
    expect(multiMonSwitch.getAttribute('aria-checked')).toBe('true');

    expect(container.querySelector('#btn-capture-team')).not.toBeNull();
    fireEvent.click(container.querySelector('#btn-create-new-team') as HTMLButtonElement);
    expect(container.querySelector('#select-team-layout')).not.toBeNull();
    expect(container.querySelector('#select-team-quality')).not.toBeNull();
    expect(container.querySelector('#select-team-audio')).not.toBeNull();
    expect(container.querySelector('#chk-team-comfort')).not.toBeNull();
    fireEvent.keyDown(window, { key: 'Escape' });

    act(() => {
      const win = getWindowBridge();
      win.updateInstanceCrashed?.({ serial: 'TAB-1', user_id: 2, slot: 2, name: 'Iop' });
      win.updateCaptureSaved?.({ path: 'C:\\shot.png', count: 2 });
    });
    const toastText = container.querySelector('#toast-container')?.textContent || '';
    expect(toastText).toContain('Iop');
    expect(toastText).toContain('Relancer');
    expect(toastText).toContain('Dossier');

    await copyAlmanaxShoppingList({
      days: [
        makeAlmanaxDay({
          date: '2026-12-01',
          day_offset: 0,
          day_label: 'Auj',
          meryde_name: 'M1',
          bonus_title: 'XP',
          bonus_desc: '',
          quest_name: 'Q1',
          item_name: 'Laine de Bouftou',
          item_quantity: 5,
          item_icon_url: '',
        }),
        makeAlmanaxDay({
          date: '2026-12-02',
          day_offset: 1,
          day_label: 'Demain',
          meryde_name: 'M2',
          bonus_title: 'Drop',
          bonus_desc: '',
          quest_name: 'Q2',
          item_name: 'Laine de Bouftou',
          item_quantity: 3,
          item_icon_url: '',
        }),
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

  it('localizes remove-device confirmation modal and Wi-Fi USB instructions in EN/ES and dispatches remove_device IPC', () => {
    const spy = installIpcSpy();
    try {
      const { container } = render(<App />);

      act(() => {
        getWindowBridge().updateMultiDevices?.([
          makeDevice({
            serial: 'TAB-DEL-1',
            model: 'Galaxy Tab S9',
            custom_name: 'MaTablette',
          }),
        ]);
      });

      // Switch to EN and verify Wave 4 localized remove-device modal copy
      fireEvent.click(container.querySelector('#btn-lang-en') as HTMLButtonElement);
      fireEvent.click(container.querySelector('.btn-remove-device') as HTMLButtonElement);
      const modal = container.querySelector('#remove-device-modal');
      expect(modal).not.toBeNull();
      expect(modal?.textContent).toContain('MaTablette');
      expect(modal?.textContent).toContain('Do you want to remove');
      expect(modal?.textContent).not.toContain('Voulez-vous supprimer');

      spy.posted.length = 0;
      fireEvent.click(container.querySelector('#btn-confirm-remove-device') as HTMLButtonElement);
      expect(spy.posted).toContainEqual({
        action: 'remove_device',
        serial: 'TAB-DEL-1',
        device_serial: 'TAB-DEL-1',
      });
      expect(container.querySelector('#remove-device-modal')).toBeNull();

      // Switch to ES and verify Wi-Fi USB modal localization
      fireEvent.click(container.querySelector('#btn-lang-es') as HTMLButtonElement);
      fireEvent.click(container.querySelector('#btn-header-wifi') as HTMLButtonElement);
      fireEvent.click(container.querySelector('#btn-wifi-tab-usb') as HTMLButtonElement);
      const wifiModal = container.querySelector('#wifi-connect-modal');
      expect(wifiModal?.textContent).toContain('Pasar a Wi-Fi con su cable USB');
      expect(wifiModal?.textContent).not.toContain('Passer en Wi-Fi avec votre câble USB');
      fireEvent.keyDown(window, { key: 'Escape' });
    } finally {
      spy.restore();
    }
  });
});
