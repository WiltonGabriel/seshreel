import type { ThemePreference } from './types';

const STORAGE_KEY = 'seshreel-theme';
let mediaUnsub: (() => void) | null = null;

export function loadInitialTheme(): ThemePreference {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved === 'light' || saved === 'dark' || saved === 'system') {
      return saved;
    }
  } catch {
    // ignore storage errors
  }
  return 'dark';
}

function applyResolved(pref: ThemePreference): void {
  const prefersDark =
    typeof window !== 'undefined' &&
    window.matchMedia?.('(prefers-color-scheme: dark)').matches;
  const resolved = pref === 'system' ? (prefersDark ? 'dark' : 'light') : pref;
  document.documentElement.setAttribute('data-theme', resolved);
}

export function applyTheme(pref: ThemePreference): void {
  try {
    localStorage.setItem(STORAGE_KEY, pref);
  } catch {
    // ignore storage errors
  }
  mediaUnsub?.();
  mediaUnsub = null;

  applyResolved(pref);

  if (pref === 'system' && typeof window !== 'undefined' && window.matchMedia) {
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const handler = () => applyResolved('system');
    mq.addEventListener?.('change', handler);
    mediaUnsub = () => mq.removeEventListener?.('change', handler);
  }
}
