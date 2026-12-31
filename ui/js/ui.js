// Shared DOM helpers.

import { icon, hydrateIcons } from './icons.js';
import { t } from './i18n.js';

export { icon, hydrateIcons };

export const qs = (selector, root = document) => root.querySelector(selector);
export const qsa = (selector, root = document) => Array.from(root.querySelectorAll(selector));

export function esc(value) {
  return String(value ?? '').replace(/[&<>"']/g, (char) => {
    switch (char) {
      case '&':
        return '&amp;';
      case '<':
        return '&lt;';
      case '>':
        return '&gt;';
      case '"':
        return '&quot;';
      default:
        return '&#39;';
    }
  });
}

export function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

export function applyTheme(preference) {
  let resolved = preference;
  if (resolved !== 'light' && resolved !== 'dark') {
    resolved = window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  }
  document.documentElement.dataset.theme = resolved;
}

export function toast(message, kind = 'success') {
  const root = qs('#toast-root');
  if (!root) return;
  const node = document.createElement('div');
  node.className = `toast ${kind}`;
  node.innerHTML = `${icon(kind === 'error' ? 'alert-circle' : kind === 'info' ? 'info' : 'check-circle')}<span></span>`;
  node.querySelector('span').textContent = message;
  root.appendChild(node);
  setTimeout(() => {
    node.classList.add('leaving');
    setTimeout(() => node.remove(), 220);
  }, 3200);
}

export function timeAgo(ms) {
  if (!ms) return t('time.never');
  const seconds = Math.max(0, Math.round((Date.now() - ms) / 1000));
  if (seconds < 5) return t('time.justNow');
  if (seconds < 60) return t('time.secondsAgo', { count: seconds });
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return t('time.minutesAgo', { count: minutes });
  const hours = Math.floor(minutes / 60);
  return t('time.hoursAgo', { count: hours });
}

export function setPath(object, path, value) {
  const parts = String(path).split('.');
  let target = object;
  for (let i = 0; i < parts.length - 1; i += 1) {
    const key = parts[i];
    target = target[key];
    if (target === undefined || target === null) return;
  }
  target[parts[parts.length - 1]] = value;
}

export function getPath(object, path) {
  const parts = String(path).split('.');
  let target = object;
  for (let i = 0; i < parts.length; i += 1) {
    if (target === undefined || target === null) return undefined;
    target = target[parts[i]];
  }
  return target;
}

/** Inline switch control (input + track). */
export function switchControl({ bind, checked, disabled = false, label = '' }) {
  return `<label class="switch"><input type="checkbox" data-bind="${esc(bind)}" ${checked ? 'checked' : ''} ${
    disabled ? 'disabled' : ''
  } aria-label="${esc(label)}"><span class="track"></span></label>`;
}
