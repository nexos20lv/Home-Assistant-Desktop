// Small flat-key translation layer. English is the fallback.

export const LANGUAGES = [
  { code: 'en', label: 'English' },
  { code: 'fr', label: 'Français' },
  { code: 'es', label: 'Español' },
  { code: 'de', label: 'Deutsch' },
  { code: 'it', label: 'Italiano' },
  { code: 'pt', label: 'Português' },
  { code: 'nl', label: 'Nederlands' },
  { code: 'he', label: 'עברית' },
];

const RTL = ['he'];
let translations = {};
let current = 'en';

export function resolveLanguage(preference) {
  if (preference) {
    return translations[preference] ? preference : 'en';
  }
  let system = '';
  try {
    system = (navigator.language || 'en').split('-')[0].toLowerCase();
  } catch (_) {
    system = 'en';
  }
  if (system === 'iw' || system === 'heb') system = 'he';
  return translations[system] ? system : 'en';
}

export async function initI18n(preference) {
  if (Object.keys(translations).length === 0) {
    const response = await fetch('locales/translations.json');
    translations = await response.json();
  }
  applyLanguage(resolveLanguage(preference), false);
  return current;
}

export function setLanguage(code) {
  const resolved = translations[code] ? code : 'en';
  if (resolved === current) return;
  applyLanguage(resolved, true);
}

function applyLanguage(code, notify) {
  current = code;
  const root = document.documentElement;
  root.lang = code;
  root.dir = RTL.includes(code) ? 'rtl' : 'ltr';
  applyI18n(document);
  if (notify) {
    window.dispatchEvent(new CustomEvent('language-changed', { detail: { language: code } }));
  }
}

export function currentLanguage() {
  return current;
}

export function t(key, vars) {
  let value = translations[current]?.[key];
  if (value === undefined) value = translations.en?.[key];
  if (value === undefined) return key;
  if (vars) {
    value = value.replace(/\{(\w+)\}/g, (match, name) =>
      vars[name] !== undefined ? String(vars[name]) : match
    );
  }
  return value;
}

export function applyI18n(root = document) {
  root.querySelectorAll('[data-i18n]').forEach((node) => {
    node.textContent = t(node.dataset.i18n);
  });
  root.querySelectorAll('[data-i18n-placeholder]').forEach((node) => {
    node.setAttribute('placeholder', t(node.dataset.i18nPlaceholder));
  });
  root.querySelectorAll('[data-i18n-title]').forEach((node) => {
    node.setAttribute('title', t(node.dataset.i18nTitle));
  });
  root.querySelectorAll('[data-i18n-aria]').forEach((node) => {
    node.setAttribute('aria-label', t(node.dataset.i18nAria));
  });
}

export function languageLabel(code) {
  return LANGUAGES.find((language) => language.code === code)?.label || code;
}
