// Setup wizard: local URL -> remote URL -> access token.

import { call, isTauri } from './api.js';
import { applyI18n, initI18n, LANGUAGES, resolveLanguage, setLanguage, t } from './i18n.js';
import { applyTheme, esc, hydrateIcons, icon, qs, qsa, toast } from './ui.js';

const state = {
  step: 0,
  lang: '',
  finished: false,
  testing: false,
  tokenVisible: false,
};

const els = {
  stepper: qsa('#stepper li'),
  panels: qsa('.step-panel'),
  language: qs('#language-select'),
  local: qs('#local-url'),
  remote: qs('#remote-url'),
  token: qs('#token-input'),
  toggleToken: qs('#toggle-token'),
  back: qs('#back-btn'),
  test: qs('#test-btn'),
  next: qs('#next-btn'),
  finish: qs('#finish-btn'),
  autofix: qs('#autofix-hint'),
  status: qs('#status'),
};

function normalizeUrl(raw) {
  const value = String(raw || '').trim();
  if (!value) return '';
  const withScheme = /^https?:\/\//i.test(value) ? value : `http://${value}`;
  return withScheme.replace(/\/+$/, '');
}

function isValidUrl(value) {
  try {
    const url = new URL(value);
    return (url.protocol === 'http:' || url.protocol === 'https:') && Boolean(url.hostname);
  } catch (_) {
    return false;
  }
}

function errorText(code) {
  const map = {
    timeout: 'errors.timeout',
    tls: 'errors.tls',
    dns: 'errors.dns',
    refused: 'errors.refused',
    invalidUrl: 'errors.invalidUrl',
    network: 'errors.network',
  };
  return t(map[code] || 'errors.network');
}

function setLoading(button, loading, labelKey) {
  button.classList.toggle('loading', loading);
  button.disabled = loading;
  const label = button.querySelector('.btn-label');
  if (label && labelKey) label.textContent = t(labelKey);
}

function showStatus(kind, text) {
  els.status.className = `status ${kind}`;
  els.status.innerHTML = '';
  const iconName = kind === 'success' ? 'check-circle' : kind === 'error' ? 'alert-circle' : 'info';
  els.status.insertAdjacentHTML('afterbegin', icon(iconName));
  const span = document.createElement('span');
  span.textContent = text;
  els.status.appendChild(span);
}

function clearStatus() {
  els.status.className = 'status hidden';
  els.status.innerHTML = '';
}

function hideHint() {
  els.autofix.className = 'hint hidden';
  els.autofix.innerHTML = '';
}

function showHint(text) {
  els.autofix.className = 'hint';
  els.autofix.innerHTML = `${icon('info')}<span></span>`;
  els.autofix.querySelector('span').textContent = text;
}

function maybeFixUrl(input) {
  const raw = input.value.trim();
  if (!raw) {
    hideHint();
    return '';
  }
  const fixed = normalizeUrl(raw);
  if (fixed !== raw) {
    input.value = fixed;
    showHint(t('setup.autoFix', { url: fixed }));
  } else {
    hideHint();
  }
  return fixed;
}

function updateUi() {
  els.panels.forEach((panel, index) => panel.classList.toggle('hidden', index !== state.step));
  els.stepper.forEach((item, index) => {
    item.classList.toggle('active', index === state.step);
    item.classList.toggle('done', index < state.step);
  });
  els.back.disabled = state.step === 0 || state.finished;
  els.next.classList.toggle('hidden', state.step === 2);
  els.finish.classList.toggle('hidden', state.step !== 2);
  els.test.classList.toggle('hidden', state.step === 2);
  els.test.disabled = state.testing || state.finished;
  els.next.disabled = state.finished;
  els.finish.disabled = state.finished;
}

function goToStep(step) {
  state.step = step;
  clearStatus();
  hideHint();
  updateUi();
  const focusTarget = step === 0 ? els.local : step === 1 ? els.remote : els.token;
  setTimeout(() => focusTarget.focus(), 30);
}

async function testConnection() {
  if (state.testing || state.step === 2) return;
  const input = state.step === 0 ? els.local : els.remote;
  const url = maybeFixUrl(input);
  if (!url) {
    showStatus('error', t(state.step === 0 ? 'errors.localRequired' : 'setup.enterUrl'));
    return;
  }
  if (!isValidUrl(url)) {
    showStatus('error', t('errors.invalidUrl'));
    return;
  }
  state.testing = true;
  setLoading(els.test, true, 'setup.testing');
  updateUi();
  showStatus('info', t('setup.testing'));
  try {
    const token = els.token.value.trim();
    const result = await call('test_connection', { url, token: token || null });
    if (result.ok) {
      showStatus(
        'success',
        t('setup.testSuccess', {
          target: t(state.step === 0 ? 'setup.local' : 'setup.remote'),
          auth: result.authRequired ? t('status.authRequired') : t('status.noAuth'),
        })
      );
    } else {
      showStatus('error', errorText(result.error));
    }
  } catch (_) {
    showStatus('error', t('errors.network'));
  } finally {
    state.testing = false;
    setLoading(els.test, false, 'setup.testConnection');
    updateUi();
  }
}

function next() {
  if (state.finished) return;
  if (state.step === 0) {
    const url = maybeFixUrl(els.local);
    if (!url) {
      showStatus('error', t('errors.localRequired'));
      return;
    }
    if (!isValidUrl(url)) {
      showStatus('error', t('errors.invalidUrl'));
      return;
    }
    goToStep(1);
    return;
  }
  if (state.step === 1) {
    const raw = els.remote.value.trim();
    if (raw) {
      const url = maybeFixUrl(els.remote);
      if (!isValidUrl(url)) {
        showStatus('error', t('errors.invalidUrl'));
        return;
      }
    }
    goToStep(2);
  }
}

async function finish() {
  if (state.finished) return;
  const localUrl = normalizeUrl(els.local.value);
  const remoteUrl = normalizeUrl(els.remote.value);
  if (!localUrl && !remoteUrl) {
    showStatus('error', t('errors.localRequired'));
    return;
  }
  if (!isValidUrl(localUrl) || (remoteUrl && !isValidUrl(remoteUrl))) {
    showStatus('error', t('errors.invalidUrl'));
    return;
  }
  state.finished = true;
  clearStatus();
  setLoading(els.finish, true, 'setup.saving');
  setLoading(els.next, false);
  updateUi();
  try {
    await call('complete_setup', {
      localUrl,
      remoteUrl,
      token: els.token.value.trim() || null,
      language: state.lang || null,
    });
    if (!isTauri) {
      showStatus('success', t('setup.done'));
      toast(t('setup.done'), 'success');
      state.finished = false;
      setLoading(els.finish, false, 'setup.finish');
      updateUi();
    }
    // Inside Tauri the Rust side closes this window and opens the dashboard.
  } catch (error) {
    state.finished = false;
    setLoading(els.finish, false, 'setup.finish');
    updateUi();
    const message = String(error?.message || error || '');
    showStatus('error', message.includes('invalidUrl') ? errorText('invalidUrl') : t('setup.saveError'));
  }
}

function updateToggleIcon() {
  els.toggleToken.innerHTML = icon(state.tokenVisible ? 'eye-off' : 'eye');
  els.toggleToken.setAttribute('aria-label', t(state.tokenVisible ? 'setup.hideToken' : 'setup.showToken'));
  els.toggleToken.title = t(state.tokenVisible ? 'setup.hideToken' : 'setup.showToken');
}

function populateLanguages() {
  els.language.innerHTML = LANGUAGES.map(
    (language) => `<option value="${language.code}">${esc(language.label)}</option>`
  ).join('');
}

async function init() {
  hydrateIcons(document);
  populateLanguages();
  let boot;
  try {
    boot = await call('get_bootstrap');
  } catch (_) {
    boot = null;
  }
  const settings = boot?.settings || {};
  state.lang = settings.language || '';
  await initI18n(settings.language);
  applyTheme(settings.theme || 'system');
  els.language.value = resolveLanguage(settings.language);
  els.local.value = settings.haUrl || '';
  els.remote.value = settings.remoteUrl || '';
  updateToggleIcon();
  updateUi();

  els.language.addEventListener('change', () => {
    state.lang = els.language.value;
    setLanguage(state.lang);
    applyI18n(document);
    updateToggleIcon();
    if (!els.autofix.classList.contains('hidden')) {
      const message = els.autofix.querySelector('span')?.textContent;
      if (message) showHint(message);
    }
  });

  els.back.addEventListener('click', () => {
    if (state.step > 0) goToStep(state.step - 1);
  });
  els.next.addEventListener('click', next);
  els.finish.addEventListener('click', finish);
  els.test.addEventListener('click', testConnection);

  els.local.addEventListener('blur', () => {
    if (els.local.value.trim()) maybeFixUrl(els.local);
  });
  els.remote.addEventListener('blur', () => {
    if (els.remote.value.trim()) maybeFixUrl(els.remote);
  });

  [els.local, els.remote, els.token].forEach((input) => {
    input.addEventListener('keydown', (event) => {
      if (event.key !== 'Enter') return;
      event.preventDefault();
      if (state.step === 2) finish();
      else next();
    });
    input.addEventListener('input', clearStatus);
  });

  els.toggleToken.addEventListener('click', () => {
    state.tokenVisible = !state.tokenVisible;
    els.token.type = state.tokenVisible ? 'text' : 'password';
    updateToggleIcon();
  });

  els.local.focus();
}

init();
