import type { ThemePreference } from './types';

const STORAGE_KEY = 'seshreel-theme';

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

export function applyTheme(pref: ThemePreference): void {
  try {
    localStorage.setItem(STORAGE_KEY, pref);
  } catch {
    // ignore storage errors
  }
  const prefersDark =
    typeof window !== 'undefined' &&
    window.matchMedia?.('(prefers-color-scheme: dark)').matches;
  const resolved = pref === 'system' ? (prefersDark ? 'dark' : 'light') : pref;
  document.documentElement.setAttribute('data-theme', resolved);
}
