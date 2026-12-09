import { afterEach, describe, expect, it } from 'vitest';
import { act, fireEvent, render, screen } from '@testing-library/react';
import App from '../App';
import {
  cleanupDtsyncTestEnvironment,
  getWindowBridge,
  installIpcSpy,
  makeAlmanaxDay,
  makeDevice,
  makeVitals,
} from './testUtils';

afterEach(() => {
  cleanupDtsyncTestEnvironment();
});

describe('Onboarding, Header & Theme Switching', () => {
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

  it('shows 3-step zero-device guide, strips (+1j/+2j/+3j) in Almanax, provides compact tab Copy 7j/30j, and shows Mini-HUD network/latency dot', () => {
    const { container } = render(<App />);

    const guidedSteps = container.querySelector('#zero-device-guided-steps');
    expect(guidedSteps).not.toBeNull();
    expect(guidedSteps?.textContent).toContain('Brancher en USB ou Wi-Fi');
    expect(guidedSteps?.textContent).toContain('Autoriser le débogage RSA');
    expect(guidedSteps?.textContent).toContain('Lancer vos comptes en 1 clic');

    const win = getWindowBridge();
    act(() => {
      win.updateAlmanaxData?.([
        makeAlmanaxDay({
          date: '2026-12-01',
          day_offset: 0,
          day_label: "Aujourd'hui",
          bonus_title: 'Craft',
          bonus_desc: '',
          quest_name: 'Q0',
          item_name: 'Bois 0',
          item_quantity: 2,
          tags: ['Bricoleur'],
        }),
        makeAlmanaxDay({
          date: '2026-12-02',
          day_offset: 1,
          day_label: 'Demain (+1j)',
          bonus_title: 'XP',
          bonus_desc: '',
          quest_name: 'Q1',
          item_name: 'Bois 1',
          item_quantity: 3,
          tags: ['XP'],
        }),
        makeAlmanaxDay({
          date: '2026-12-03',
          day_offset: 2,
          day_label: 'Dans 2 jours (+2j)',
          bonus_title: 'Drop',
          bonus_desc: '',
          quest_name: 'Q2',
          item_name: 'Bois 2',
          item_quantity: 4,
          tags: ['Drop'],
        }),
      ]);
      win.updateMultiDevices?.([
        makeDevice({
          serial: '192.168.1.50:38123',
          connection_type: 'Wi-Fi',
          temperature_c: 34,
          latency_ms: 75,
          accounts: [],
        }),
      ]);
      win.updateVitals?.(
        makeVitals({
          battery_percent: 85,
          temperature_c: 34,
          latency_ms: 75,
          live_bandwidth_mbps: '8.0',
          connection_type: 'Wi-Fi',
        }),
      );
    });

    expect(container.querySelector('#zero-device-guided-steps')).toBeNull();

    fireEvent.click(container.querySelector('#tab-btn-almanax') as HTMLButtonElement);
    expect(container.querySelector('#almanax-today-card')?.textContent).toContain("Aujourd'hui · 1 Déc.");
    const forecastText = container.querySelector('#almanax-forecast-container')?.textContent || '';
    expect(forecastText).toContain('Demain · 2 Déc.');
    expect(forecastText).toContain('3 Déc.');
    expect(forecastText).not.toContain('Dans 2 jours');
    expect(forecastText).not.toContain('+1j');
    expect(forecastText).not.toContain('+2j');
    expect(container.querySelector('#btn-copy-almanax-tab-list')?.textContent).toContain('Copier 30j');

    fireEvent.click(container.querySelector('#btn-toggle-mini-hud') as HTMLButtonElement);
    const netDot = container.querySelector('#mini-hud-net-dot');
    expect(netDot).not.toBeNull();
    expect(netDot?.className).toContain('bg-[var(--status-warn)]');
    expect(container.querySelector('#mini-hud-bar')?.textContent).toContain('Wi-Fi');
  });

  it('switches to ivoire-jour light theme with WCAG AA tokens, data-variant attributes, and IPC persistence', () => {
    const spy = installIpcSpy();
    try {
      const { container } = render(<App />);
      const themeSelect = container.querySelector('#header-theme-select') as HTMLSelectElement;
      expect(themeSelect).not.toBeNull();
      expect(themeSelect.querySelector('option[value="ivoire-jour"]')).not.toBeNull();

      spy.posted.length = 0;
      fireEvent.change(themeSelect, { target: { value: 'ivoire-jour' } });
      expect(document.documentElement.getAttribute('data-theme')).toBe('ivoire-jour');
      expect(document.documentElement.getAttribute('data-variant')).toBe('legacy');
      expect(window.localStorage?.getItem('dtsync_theme')).toBe('ivoire-jour');
      expect(spy.posted).toContainEqual({
        action: 'save_app_setting',
        key: 'dtsync_theme',
        value: 'ivoire-jour',
      });

      fireEvent.change(themeSelect, { target: { value: 'slate' } });
      expect(document.documentElement.getAttribute('data-theme')).toBe('slate');
      expect(document.documentElement.getAttribute('data-variant')).toBe('v2');

      fireEvent.change(themeSelect, { target: { value: 'tactical' } });
      expect(document.documentElement.getAttribute('data-theme')).toBe('tactical');
      expect(document.documentElement.getAttribute('data-variant')).toBe('v3');

      fireEvent.change(themeSelect, { target: { value: 'obsidian' } });
      expect(document.documentElement.getAttribute('data-theme')).toBe('obsidian');
      expect(document.documentElement.getAttribute('data-variant')).toBe('v1');

      // Also verify window.applyTheme / window.setAppTheme bridge helpers update data-theme & data-variant
      const themeWin = window as unknown as {
        applyTheme?: (id: string) => void;
        setAppTheme?: (id: string) => void;
      };
      act(() => {
        themeWin.setAppTheme?.('ivoire-jour');
      });
      expect(document.documentElement.getAttribute('data-theme')).toBe('ivoire-jour');
      expect(document.documentElement.getAttribute('data-variant')).toBe('legacy');

      spy.posted.length = 0;
      act(() => {
        themeWin.applyTheme?.('obsidian');
      });
      expect(document.documentElement.getAttribute('data-theme')).toBe('obsidian');
      expect(document.documentElement.getAttribute('data-variant')).toBe('v1');
      expect(spy.posted).toContainEqual({
        action: 'save_app_setting',
        key: 'dtsync_theme',
        value: 'obsidian',
      });
    } finally {
      spy.restore();
    }
  });

  it('triggers shortcuts modal via ? key, shows thermal comfort pill at >= 41.5 C, and handles header support/guide modals', () => {
    const spy = installIpcSpy();
    try {
      const { container } = render(<App />);

      // Keyboard '?' opens shortcuts modal and Escape closes it
      fireEvent.keyDown(window, { key: '?' });
      expect(container.querySelector('#shortcuts-modal')).not.toBeNull();
      fireEvent.keyDown(window, { key: 'Escape' });
      expect(container.querySelector('#shortcuts-modal')).toBeNull();

      // Thermal comfort button appears only when temperature_c >= 41.5
      expect(container.querySelector('#btn-header-thermal-comfort')).toBeNull();
      const win = getWindowBridge();
      act(() => {
        win.updateVitals?.(makeVitals({ temperature_c: 41.6 }));
      });
      const thermalBtn = container.querySelector('#btn-header-thermal-comfort') as HTMLButtonElement;
      expect(thermalBtn).not.toBeNull();
      spy.posted.length = 0;
      fireEvent.click(thermalBtn);
      expect(spy.posted.some((p) => p.action === 'turn_screen_off')).toBe(true);

      // Fair-Play modal & USB Guide modal open/close cleanly
      fireEvent.click(container.querySelector('#btn-open-fairplay') as HTMLButtonElement);
      expect(container.querySelector('#fairplay-modal')).not.toBeNull();
      fireEvent.keyDown(window, { key: 'Escape' });
      expect(container.querySelector('#fairplay-modal')).toBeNull();

      fireEvent.click(container.querySelector('#btn-open-usb-guide') as HTMLButtonElement);
      expect(container.querySelector('#usb-guide-modal')).not.toBeNull();
      fireEvent.keyDown(window, { key: 'Escape' });
      expect(container.querySelector('#usb-guide-modal')).toBeNull();
    } finally {
      spy.restore();
    }
  });

  it('enforces WCAG 2.1 AA contrast (>= 4.5:1) across all ivoire-jour theme token pairs in tokens.css', () => {
    const proc = (
      globalThis as unknown as {
        process: {
          cwd: () => string;
          getBuiltinModule: (id: string) => Record<string, (...args: string[]) => string>;
        };
      }
    ).process;
    const fs = proc.getBuiltinModule('node:fs');
    const path = proc.getBuiltinModule('node:path');
    const tokensCss = fs.readFileSync(
      path.resolve(proc.cwd(), 'src/styles/tokens.css'),
      'utf-8',
    );
    expect(tokensCss).not.toContain('\u2014');

    const blockMatch = tokensCss.match(/\[data-theme="ivoire-jour"\]\s*\{([\s\S]*?)\}/);
    expect(blockMatch).not.toBeNull();
    const blockBody = blockMatch?.[1] || '';

    const vars: Record<string, string> = {};
    for (const line of blockBody.split(/\r?\n/)) {
      const m = line.match(/^\s*(--[a-z0-9-]+)\s*:\s*([^;]+);/i);
      if (m) {
        vars[m[1]] = m[2].trim();
      }
    }

    type Rgba = [number, number, number, number];
    const parseColor = (raw: string): Rgba => {
      const hex = raw.match(/^#([0-9a-f]{6})$/i);
      if (hex) {
        const val = hex[1];
        return [
          parseInt(val.slice(0, 2), 16),
          parseInt(val.slice(2, 4), 16),
          parseInt(val.slice(4, 6), 16),
          1,
        ];
      }
      const rgba = raw.match(/^rgba?\(\s*([0-9.]+)\s*,\s*([0-9.]+)\s*,\s*([0-9.]+)(?:\s*,\s*([0-9.]+))?\s*\)$/i);
      if (rgba) {
        return [
          Number(rgba[1]),
          Number(rgba[2]),
          Number(rgba[3]),
          rgba[4] !== undefined ? Number(rgba[4]) : 1,
        ];
      }
      throw new Error(`Unsupported color token format: ${raw}`);
    };

    const compositeOver = (fgRaw: string, bgRgb: [number, number, number]): [number, number, number] => {
      const [fr, fg, fb, a] = parseColor(fgRaw);
      const [br, bg, bb] = bgRgb;
      return [
        fr * a + br * (1 - a),
        fg * a + bg * (1 - a),
        fb * a + bb * (1 - a),
      ];
    };

    const relativeLuminance = ([r, g, b]: [number, number, number]): number => {
      const toLinear = (channel: number): number => {
        const s = channel / 255;
        return s <= 0.04045 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
      };
      return 0.2126 * toLinear(r) + 0.7152 * toLinear(g) + 0.0722 * toLinear(b);
    };

    const contrastRatio = (fg: [number, number, number], bg: [number, number, number]): number => {
      const l1 = relativeLuminance(fg);
      const l2 = relativeLuminance(bg);
      return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
    };

    const bgInset = parseColor(vars['--bg-inset']).slice(0, 3) as [number, number, number];
    const ctaText = parseColor(vars['--cta-text']).slice(0, 3) as [number, number, number];
    const ctaBg = parseColor(vars['--cta-bg']).slice(0, 3) as [number, number, number];
    const ctaBgHover = parseColor(vars['--cta-bg-hover']).slice(0, 3) as [number, number, number];

    expect(contrastRatio(ctaText, ctaBg)).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio(ctaText, ctaBgHover)).toBeGreaterThanOrEqual(4.5);

    const insetPairs: Array<{ fgKey: string; overlayBgKey?: string }> = [
      { fgKey: '--accent', overlayBgKey: '--accent-muted' },
      { fgKey: '--status-ok', overlayBgKey: '--status-ok-bg' },
      { fgKey: '--status-warn', overlayBgKey: '--status-warn-bg' },
      { fgKey: '--status-err', overlayBgKey: '--status-err-bg' },
      { fgKey: '--status-info', overlayBgKey: '--status-info-bg' },
      { fgKey: '--text-primary' },
      { fgKey: '--text-secondary' },
      { fgKey: '--text-muted' },
    ];

    for (const { fgKey, overlayBgKey } of insetPairs) {
      const fgRgb = parseColor(vars[fgKey]).slice(0, 3) as [number, number, number];
      expect(contrastRatio(fgRgb, bgInset), `${fgKey} on --bg-inset`).toBeGreaterThanOrEqual(4.5);
      if (overlayBgKey) {
        const compositedBg = compositeOver(vars[overlayBgKey], bgInset);
        expect(
          contrastRatio(fgRgb, compositedBg),
          `${fgKey} on composited ${overlayBgKey} over --bg-inset`,
        ).toBeGreaterThanOrEqual(4.5);
      }
    }
  });
});
