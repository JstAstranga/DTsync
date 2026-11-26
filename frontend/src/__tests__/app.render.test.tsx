import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import App from '../App';
import { classifyAlmanaxBonus, resolveAccountClass } from '../types/dtsync';

afterEach(() => {
  cleanup();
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
  });
});
