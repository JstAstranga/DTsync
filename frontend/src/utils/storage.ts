// Resilient WebView2 Storage Layer (disk + memory + Rust AppSettings hydration)

declare global {
  interface Window {
    inMemoryStorage?: Record<string, string>;
    __INITIAL_APP_SETTINGS__?: Record<string, string>;
    chrome?: {
      webview?: {
        postMessage: (message: string | unknown) => void;
      };
    };
    ipc?: {
      postMessage: (message: string) => void;
    };
  }
}

export function postIpcAction(
  action: string,
  payload: Record<string, unknown> = {},
): void {
  const fullPayload = JSON.stringify({ action, ...payload });
  try {
    if (window.ipc && typeof window.ipc.postMessage === 'function') {
      window.ipc.postMessage(fullPayload);
    } else if (
      window.chrome &&
      window.chrome.webview &&
      typeof window.chrome.webview.postMessage === 'function'
    ) {
      window.chrome.webview.postMessage(fullPayload);
    }
  } catch (err) {
    console.warn('IPC dispatch skipped (browser preview mode):', action, err);
  }
}

export function safeGetStorage(key: string): string | null {
  try {
    const initial = window.__INITIAL_APP_SETTINGS__;
    if (
      initial &&
      Object.prototype.hasOwnProperty.call(initial, key) &&
      typeof initial[key] === 'string'
    ) {
      return initial[key];
    }
  } catch {
    // Ignore read failure on unhydrated window object
  }
  try {
    const val = window.localStorage.getItem(key);
    if (val !== null) return val;
  } catch {
    // WebView2 sandbox may block localStorage
  }
  if (!window.inMemoryStorage) {
    window.inMemoryStorage = {};
  }
  return window.inMemoryStorage[key] ?? null;
}

export function sanitizeImageUrl(raw: string | null | undefined): string {
  const trimmed = (raw || '').trim();
  if (!trimmed.startsWith('https://') || /[\s\\@]/.test(trimmed)) {
    return '';
  }
  return trimmed;
}

export function hydrateLocalStorage(key: string, value: string): void {
  if (!window.inMemoryStorage) {
    window.inMemoryStorage = {};
  }
  window.inMemoryStorage[key] = value;

  if (!window.__INITIAL_APP_SETTINGS__) {
    window.__INITIAL_APP_SETTINGS__ = {};
  }
  window.__INITIAL_APP_SETTINGS__[key] = value;

  try {
    window.localStorage.setItem(key, value);
  } catch {
    // Fallback to inMemoryStorage already populated above
  }
}

export function safeSetStorage(key: string, value: string): void {
  hydrateLocalStorage(key, value);
  postIpcAction('save_app_setting', { key, value });
}
