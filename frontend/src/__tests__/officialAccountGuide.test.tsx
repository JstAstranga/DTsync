import { afterEach, describe, expect, it } from 'vitest';
import { act, fireEvent, render } from '@testing-library/react';
import App from '../App';
import {
  cleanupDtsyncTestEnvironment,
  getWindowBridge,
  installIpcSpy,
  makeAccount,
  makeDevice,
} from './testUtils';

afterEach(() => {
  cleanupDtsyncTestEnvironment();
});

describe('Official Multi-Account Guide Modal & Native Profiles Contract', () => {
  it('renders all 5 tabs, supports ArrowLeft/ArrowRight/Home/End keyboard navigation, and opens from ZeroDeviceWizard', () => {
    const spy = installIpcSpy();
    try {
      const { container } = render(<App />);

      // ZeroDeviceWizard exposes the Official Multi-Account Guide button
      const zeroGuideBtn = container.querySelector('#btn-zero-official-guide') as HTMLButtonElement;
      expect(zeroGuideBtn).not.toBeNull();
      fireEvent.click(zeroGuideBtn);

      const modal = container.querySelector('#account-guide-modal') as HTMLElement;
      expect(modal).not.toBeNull();
      expect(modal.getAttribute('role')).toBe('dialog');
      expect(modal.getAttribute('aria-modal')).toBe('true');
      expect(modal.getAttribute('aria-labelledby')).toBe('account-guide-modal-title');
      // At 0 devices, live device context bar is hidden
      expect(modal.querySelector('#account-guide-device-bar')).toBeNull();

      const tablist = modal.querySelector('#account-guide-tabs') as HTMLElement;
      expect(tablist).not.toBeNull();
      expect(tablist.getAttribute('role')).toBe('tablist');

      const tabWhy = modal.querySelector('#guide-tab-why') as HTMLButtonElement;
      const tabIsland = modal.querySelector('#guide-tab-island') as HTMLButtonElement;
      const tabDual = modal.querySelector('#guide-tab-dual') as HTMLButtonElement;
      const tabSecure = modal.querySelector('#guide-tab-secure') as HTMLButtonElement;
      const tabMulti = modal.querySelector('#guide-tab-multi') as HTMLButtonElement;

      expect(tabWhy.getAttribute('aria-selected')).toBe('true');
      expect(modal.querySelector('#guide-panel-why')?.textContent).toContain('com.ankama.dofustouch');
      expect(modal.querySelector('#guide-panel-why')?.textContent).toContain('Second Espace');

      // ArrowRight -> island
      fireEvent.keyDown(tabWhy, { key: 'ArrowRight' });
      expect(tabIsland.getAttribute('aria-selected')).toBe('true');
      expect(modal.querySelector('#guide-panel-island')?.textContent).toContain('Island');

      // ArrowRight -> dual
      fireEvent.keyDown(tabIsland, { key: 'ArrowRight' });
      expect(tabDual.getAttribute('aria-selected')).toBe('true');
      expect(modal.querySelector('#guide-panel-dual')?.textContent).toContain('Xiaomi');
      expect(modal.querySelector('#guide-panel-dual')?.textContent).toContain('Samsung');

      // End -> multi
      fireEvent.keyDown(tabDual, { key: 'End' });
      expect(tabMulti.getAttribute('aria-selected')).toBe('true');
      expect(modal.querySelector('#guide-panel-multi')?.textContent).toContain('4');

      // ArrowLeft -> secure
      fireEvent.keyDown(tabMulti, { key: 'ArrowLeft' });
      expect(tabSecure.getAttribute('aria-selected')).toBe('true');
      expect(modal.querySelector('#guide-panel-secure')?.textContent).toContain('150');

      // Home -> why
      fireEvent.keyDown(tabSecure, { key: 'Home' });
      expect(tabWhy.getAttribute('aria-selected')).toBe('true');

      // Footer refresh dispatches refresh_devices
      spy.posted.length = 0;
      fireEvent.click(modal.querySelector('#btn-guide-refresh-profiles') as HTMLButtonElement);
      expect(spy.posted.some((p) => p.action === 'refresh_devices')).toBe(true);

      // Tab 5 CTA opens Wi-Fi Connect modal on QR tab
      fireEvent.click(tabMulti);
      fireEvent.click(modal.querySelector('#btn-guide-connect-second-wifi') as HTMLButtonElement);
      expect(container.querySelector('#account-guide-modal')).toBeNull();
      expect(container.querySelector('#wifi-connect-modal')).not.toBeNull();
      expect(container.querySelector('#tab-wifi-qr-content')).not.toBeNull();
      fireEvent.keyDown(window, { key: 'Escape' });
    } finally {
      spy.restore();
    }
  });

  it('deep-links ProfileMissing cards directly to island/dual/secure tabs, shows live device bar, and localizes in EN/ES without U+2014', () => {
    const spy = installIpcSpy();
    try {
      const { container } = render(<App />);

      act(() => {
        getWindowBridge().updateMultiDevices?.([
          makeDevice({
            serial: 'SM-X910',
            model: 'Galaxy Tab S9 Ultra',
            custom_name: 'Tab S9 Ultra',
            accounts: [
              makeAccount({
                slot: 1,
                user_id: 0,
                display_name: 'Compte 1',
                kind_desc: 'Profil Principal',
                state: 'Ready',
                action_type: 'launch',
              }),
              makeAccount({
                slot: 2,
                user_id: 10,
                display_name: 'Compte 2',
                kind_desc: 'Island / Profil Pro',
                state: 'ProfileMissing',
                status_badge: 'À créer',
                action_type: 'guide_island',
              }),
              makeAccount({
                slot: 3,
                user_id: 999,
                display_name: 'Compte 3',
                kind_desc: 'Clone intégré / Dual App',
                state: 'ProfileMissing',
                status_badge: 'À créer',
                action_type: 'guide_dual',
              }),
              makeAccount({
                slot: 4,
                user_id: 150,
                display_name: 'Compte 4',
                kind_desc: 'Dossier Sécurisé Samsung',
                state: 'ProfileMissing',
                status_badge: 'À créer',
                action_type: 'guide_secure',
              }),
            ],
          }),
        ]);
      });

      // Quiet ghost button visible when < 3 ready/installed native profiles
      const ghostGuideBtn = Array.from(container.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('+ Guide multi-comptes officiel'),
      );
      expect(ghostGuideBtn).toBeDefined();

      // Deep-link Island
      const islandBtn = Array.from(container.querySelectorAll('.tile-island button')).find((b) =>
        b.textContent?.includes('Configurer (Guide)'),
      ) as HTMLButtonElement;
      expect(islandBtn).toBeDefined();
      fireEvent.click(islandBtn);
      const modal = container.querySelector('#account-guide-modal') as HTMLElement;
      expect(modal).not.toBeNull();
      expect(modal.querySelector('#guide-tab-island')?.getAttribute('aria-selected')).toBe('true');
      // Live device context bar displays model and profile count
      const devBar = modal.querySelector('#account-guide-device-bar');
      expect(devBar).not.toBeNull();
      expect(devBar?.textContent).toContain('Tab S9 Ultra');
      expect(devBar?.textContent).toContain('1/4');
      fireEvent.keyDown(window, { key: 'Escape' });

      // Deep-link Secure Folder
      const secureBtn = Array.from(container.querySelectorAll('.tile-secure button')).find((b) =>
        b.textContent?.includes('Configurer (Guide)'),
      ) as HTMLButtonElement;
      expect(secureBtn).toBeDefined();
      fireEvent.click(secureBtn);
      expect(container.querySelector('#guide-tab-secure')?.getAttribute('aria-selected')).toBe('true');
      fireEvent.keyDown(window, { key: 'Escape' });

      // Switch to EN and verify modal copy & zero U+2014
      fireEvent.click(container.querySelector('#btn-lang-en') as HTMLButtonElement);
      fireEvent.click(container.querySelector('#btn-open-account-guide') as HTMLButtonElement);
      const enText = container.querySelector('#account-guide-modal')?.textContent || '';
      expect(enText).toContain('100% Official Multi-Account Guide');
      expect(enText).toContain('Why 100% official');
      expect(enText).not.toContain('\u2014');
      fireEvent.keyDown(window, { key: 'Escape' });

      // Switch to ES and verify modal copy & zero U+2014
      fireEvent.click(container.querySelector('#btn-lang-es') as HTMLButtonElement);
      fireEvent.click(container.querySelector('#btn-open-account-guide') as HTMLButtonElement);
      const esText = container.querySelector('#account-guide-modal')?.textContent || '';
      expect(esText).toContain('Guía Multicuenta 100 % Oficial');
      expect(esText).toContain('Carpeta Segura');
      expect(esText).not.toContain('\u2014');
      fireEvent.keyDown(window, { key: 'Escape' });
    } finally {
      spy.restore();
    }
  });
});
