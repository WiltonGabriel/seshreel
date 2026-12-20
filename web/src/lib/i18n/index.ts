import { EN } from './en';
import { PT_BR } from './pt-BR';
import type { LanguagePreference, ResolvedLang, TranslationDict } from './types';

export type { LanguagePreference, ResolvedLang, TranslationDict } from './types';

const STORAGE_KEY = 'seshreel-lang';

export function resolveLanguage(pref: LanguagePreference): ResolvedLang {
  if (pref === 'pt-BR' || pref === 'en') {
    return pref;
  }
  if (typeof navigator !== 'undefined') {
    const sys = (navigator.language || '').toLowerCase();
    if (sys.startsWith('pt')) {
      return 'pt-BR';
    }
  }
  return 'en';
}

export function loadInitialLanguage(): LanguagePreference {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved === 'auto' || saved === 'pt-BR' || saved === 'en') {
      return saved;
    }
  } catch {
    // ignore storage errors
  }
  return 'auto';
}

export function saveLanguagePreference(pref: LanguagePreference): void {
  try {
    localStorage.setItem(STORAGE_KEY, pref);
  } catch {
    // ignore storage errors
  }
}

export const DICT: Record<ResolvedLang, TranslationDict> = {
  'pt-BR': PT_BR,
  en: EN
};
