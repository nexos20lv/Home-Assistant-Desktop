// Preferences window.

import { call, listen, modKey } from './api.js';
import { applyI18n, initI18n, LANGUAGES, resolveLanguage, setLanguage, t } from './i18n.js';
import { applyTheme, clone, esc, hydrateIcons, icon, qs, qsa, setPath, switchControl, timeAgo, toast } from './ui.js';

const NAV = [
  { id: 'connection', icon: 'link' },
  { id: 'sensors', icon: 'activity' },
  { id: 'appearance', icon: 'palette' },
  { id: 'servers', icon: 'server' },
  { id: 'system', icon: 'sliders' },
  { id: 'advanced', icon: 'wrench' },
];

const state = {
  boot: null,
  form: null,
  original: null,
  tab: 'connection',
  tokenAction: { type: 'keep' },
  tokenDraft: '',
  tokenVisible: false,
  saving: false,
  checking: false,
  logs: [],
  themes: [],
  update: null,
  updateChecking: false,
  updateInstalling: false,
  lang: 'en',
};

const view = qs('#view');
const scroller = qs('#scroll');

/* ---------- helpers ---------- */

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

function isDirty() {
  return (
    JSON.stringify(state.form) !== JSON.stringify(state.original) ||
    state.tokenAction.type !== 'keep' ||
    state.tokenDraft.trim().length > 0
  );
}

function activeServer() {
  return (
    state.form.servers.find((server) => server.id === state.form.activeServerId) ||
    state.form.servers[0] ||
    null
  );
}

function syncTopLevelFromActive() {
  const server = activeServer();
  if (!server) return;
  state.form.haUrl = server.localUrl;
  state.form.remoteUrl = server.remoteUrl;
  state.form.useRemote = server.useRemote;
  state.form.smartConnectEnabled = server.smartConnect;
}

function scaleFill(value) {
  return `${(((value - 50) / 150) * 100).toFixed(1)}%`;
}

function tokenIsSet() {
  return Boolean(state.boot.tokenSet) && state.tokenAction.type !== 'clear';
}

function row({ title, help = '', control = '', stack = false, indent = false, disabled = false, extra = '' }) {
  return `<div class="row ${stack ? 'stack' : ''} ${indent ? 'indent' : ''} ${disabled ? 'is-disabled' : ''} ${extra}">
    <div class="row-main">
      <div class="row-title">${title}</div>
      ${help ? `<div class="row-help">${help}</div>` : ''}
    </div>
    ${control ? `<div class="row-control">${control}</div>` : ''}
  </div>`;
}

function toggleRow({ title, help, bind, checked, disabled = false, plainTitle = '' }) {
  return row({
    title,
    help,
    disabled,
    control: switchControl({ bind, checked, disabled, label: plainTitle }),
  });
}

function sectionTitle(text) {
  return `<div class="section-title">${esc(text)}</div>`;
}

/* ---------- tabs ---------- */

function statusCard() {
  const net = state.boot.net || { target: 'offline', updatedAt: 0, authenticated: false, activeUrl: '' };
  const target = ['local', 'remote', 'offline'].includes(net.target) ? net.target : 'offline';
  const server = activeServer();
  const serverName = server?.name || net.serverName || '';
  const badgeClass = target === 'local' ? 'badge-success' : target === 'remote' ? 'badge-warn' : 'badge-danger';
  let authBadge;
  if (!tokenIsSet()) {
    authBadge = `<span class="badge badge-neutral">${esc(t('status.noToken'))}</span>`;
  } else if (net.authenticated) {
    authBadge = `<span class="badge badge-success">${icon('shield')}${esc(t('status.apiAuth'))}</span>`;
  } else {
    authBadge = `<span class="badge badge-warn">${icon('shield')}${esc(t('status.apiNotAuth'))}</span>`;
  }
  return `<div class="status-card is-${target}" id="status-card">
    <div class="status-orb">${icon(target === 'offline' ? 'wifi-off' : 'wifi')}</div>
    <div class="status-info">
      <div class="status-line">
        <span class="status-title">${esc(serverName || t('app.name'))}</span>
        <span class="badge ${badgeClass}">${esc(t(`status.${target}`))}</span>
        ${authBadge}
      </div>
      <div class="status-url" title="${esc(net.activeUrl || '')}">${esc(net.activeUrl || '—')}</div>
      <div class="status-meta">
        <span class="item">${icon('clock')}${esc(t('status.lastChecked', { time: timeAgo(net.updatedAt) }))}</span>
        ${state.boot.queueLen > 0 ? `<span class="item">${icon('upload')}${esc(t('status.queued', { count: state.boot.queueLen }))}</span>` : ''}
      </div>
    </div>
    <button class="btn btn-secondary btn-sm" type="button" data-action="check-now" ${state.checking ? 'disabled' : ''}>
      ${state.checking ? '<span class="spinner"></span>' : icon('refresh')}
      <span>${esc(state.checking ? t('status.checking') : t('status.checkNow'))}</span>
    </button>
  </div>`;
}

function templateConnection() {
  const s = state.form;
  return `
    ${statusCard()}
    <div class="section">
      ${sectionTitle(t('prefs.connection.sectionConnection'))}
      <div class="card">
        ${row({
          stack: true,
          title: esc(t('prefs.connection.localUrl')),
          help: esc(t('prefs.connection.localUrlHelp')),
          control: `<input class="input mono" type="text" spellcheck="false" autocomplete="off" data-bind="haUrl" value="${esc(s.haUrl)}" placeholder="http://homeassistant.local:8123">`,
        })}
        ${row({
          stack: true,
          title: esc(t('prefs.connection.remoteUrl')),
          help: esc(t('prefs.connection.remoteUrlHelp')),
          control: `<input class="input mono" type="text" spellcheck="false" autocomplete="off" data-bind="remoteUrl" value="${esc(s.remoteUrl)}" placeholder="https://xyz.ui.nabu.casa">`,
        })}
        ${toggleRow({
          title: esc(t('prefs.connection.smartConnect')),
          help: esc(t('prefs.connection.smartConnectHelp')),
          bind: 'smartConnectEnabled',
          checked: s.smartConnectEnabled,
          plainTitle: t('prefs.connection.smartConnect'),
        })}
        ${toggleRow({
          title: esc(t('prefs.connection.useRemote')),
          help: esc(t('prefs.connection.useRemoteHelp')),
          bind: 'useRemote',
          checked: s.useRemote,
          plainTitle: t('prefs.connection.useRemote'),
        })}
        ${row({
          stack: true,
          title: esc(t('prefs.connection.startupPath')),
          help: esc(t('prefs.connection.startupPathHelp')),
          control: `<input class="input mono" type="text" spellcheck="false" autocomplete="off" data-bind="startupPath" value="${esc(s.startupPath)}" placeholder="/lovelace/home">`,
        })}
      </div>
    </div>
    <div class="section">
      ${sectionTitle(t('prefs.connection.sectionServers'))}
      <div class="card">
        ${row({
          title: esc(t('prefs.connection.manageServers')),
          help: esc(t('prefs.connection.manageServersHelp', { count: s.servers.length })),
          control: `<button class="btn btn-secondary btn-sm" type="button" data-action="goto" data-tab="servers">${icon('server')}<span>${esc(t('prefs.connection.openServers'))}</span></button>`,
        })}
      </div>
    </div>`;
}

function templateSensors() {
  const s = state.form;
  const saved = tokenIsSet();
  const tokenBox = saved
    ? `<div class="token-box">
        ${icon('shield')}
        <div class="token-text"><strong>${esc(t('prefs.sensors.tokenSaved'))}</strong><span class="mono">${esc(state.boot.tokenHint || '••••••••')}</span></div>
        <button class="btn btn-ghost btn-sm" type="button" data-action="remove-token">${icon('trash')}<span>${esc(t('common.remove'))}</span></button>
      </div>`
    : '';
  const interval = Number(s.sensorIntervalMinutes) || 1;
  const seg = [1, 5, 15]
    .map(
      (value) =>
        `<button type="button" data-action="set-interval" data-value="${value}" aria-pressed="${interval === value}">${esc(t(`prefs.sensors.interval${value}`))}</button>`
    )
    .join('');

  return `
    <div class="section">
      ${sectionTitle(t('prefs.sensors.sectionAuth'))}
      <div class="card">
        ${row({
          stack: true,
          title: esc(t('prefs.sensors.token')),
          help: esc(t('prefs.sensors.tokenHelp')),
          control: `${tokenBox}
            <label class="field-label" for="token-input">${esc(saved ? t('prefs.sensors.tokenReplace') : t('prefs.sensors.tokenAdd'))}</label>
            <div class="input-with-btn">
              <input id="token-input" class="input mono" type="${state.tokenVisible ? 'text' : 'password'}" spellcheck="false" autocomplete="off" placeholder="eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9…" value="${esc(state.tokenDraft)}">
              <button class="btn btn-ghost btn-icon" type="button" data-action="toggle-token" aria-label="${esc(t('setup.showToken'))}">${icon(state.tokenVisible ? 'eye-off' : 'eye')}</button>
            </div>`,
        })}
        ${row({
          stack: true,
          title: esc(t('prefs.sensors.mediaPlayer')),
          help: esc(t('prefs.sensors.mediaPlayerHelp')),
          control: `<input class="input mono" type="text" spellcheck="false" autocomplete="off" data-bind="mediaPlayerEntity" value="${esc(s.mediaPlayerEntity)}" placeholder="media_player.living_room">`,
        })}
      </div>
    </div>
    <div class="section">
      ${sectionTitle(t('prefs.sensors.sectionActivity'))}
      <div class="card">
        ${toggleRow({
          title: esc(t('prefs.sensors.mediaActivity')),
          help: esc(t('prefs.sensors.mediaActivityHelp')),
          bind: 'reportMedia',
          checked: s.reportMedia,
          plainTitle: t('prefs.sensors.mediaActivity'),
        })}
        ${toggleRow({
          indent: true,
          title: esc(t('prefs.sensors.micSensor')),
          help: esc(t('prefs.sensors.micSensorHelp')),
          bind: 'reportMic',
          checked: s.reportMic,
          disabled: !s.reportMedia,
          plainTitle: t('prefs.sensors.micSensor'),
        })}
        ${toggleRow({
          indent: true,
          title: esc(t('prefs.sensors.cameraSensor')),
          help: esc(t('prefs.sensors.cameraSensorHelp')),
          bind: 'reportCamera',
          checked: s.reportCamera,
          disabled: !s.reportMedia,
          plainTitle: t('prefs.sensors.cameraSensor'),
        })}
        ${toggleRow({
          title: esc(t('prefs.sensors.activeApp')),
          help: esc(t('prefs.sensors.activeAppHelp')),
          bind: 'reportActiveApp',
          checked: s.reportActiveApp,
          plainTitle: t('prefs.sensors.activeApp'),
        })}
        ${toggleRow({
          title: esc(t('prefs.sensors.dnd')),
          help: esc(t('prefs.sensors.dndHelp')),
          bind: 'reportDnd',
          checked: s.reportDnd,
          plainTitle: t('prefs.sensors.dnd'),
        })}
      </div>
    </div>
    <div class="section">
      ${sectionTitle(t('prefs.sensors.sectionNotifications'))}
      <div class="card">
        ${toggleRow({
          title: esc(t('prefs.sensors.notifications')),
          help: esc(t('prefs.sensors.notificationsHelp')),
          bind: 'desktopNotifications',
          checked: s.desktopNotifications,
          plainTitle: t('prefs.sensors.notifications'),
        })}
        ${toggleRow({
          indent: true,
          title: esc(t('prefs.sensors.notificationsPersistent')),
          help: esc(t('prefs.sensors.notificationsPersistentHelp')),
          bind: 'notifyPersistent',
          checked: s.notifyPersistent,
          disabled: !s.desktopNotifications,
          plainTitle: t('prefs.sensors.notificationsPersistent'),
        })}
        ${row({
          stack: true,
          indent: true,
          disabled: !s.desktopNotifications,
          title: esc(t('prefs.sensors.notificationsEntities')),
          help: esc(t('prefs.sensors.notificationsEntitiesHelp')),
          control: `<textarea class="textarea mono" rows="3" spellcheck="false" data-bind="notifyEntities" placeholder="binary_sensor.front_door, alarm_control_panel.home" aria-label="${esc(t('prefs.sensors.notificationsEntities'))}" ${s.desktopNotifications ? '' : 'disabled'}>${esc(s.notifyEntities)}</textarea>`,
        })}
      </div>
    </div>
    <div class="section">
      ${sectionTitle(t('prefs.sensors.sectionSchedule'))}
      <div class="card">
        ${row({
          title: esc(t('prefs.sensors.interval')),
          help: esc(t('prefs.sensors.intervalHelp')),
          control: `<div class="segmented" role="group" aria-label="${esc(t('prefs.sensors.interval'))}">${seg}</div>`,
        })}
        ${toggleRow({
          title: esc(t('prefs.sensors.powerSaver')),
          help: esc(t('prefs.sensors.powerSaverHelp')),
          bind: 'powerSaverMode',
          checked: s.powerSaverMode,
          plainTitle: t('prefs.sensors.powerSaver'),
        })}
      </div>
      <div class="card-foot"><span>${esc(t('prefs.sensors.footNote'))}</span></div>
    </div>`;
}

function presetOptions() {
  const builtin = state.themes.filter((theme) => !theme.custom);
  const custom = state.themes.filter((theme) => theme.custom);
  const options = (list) =>
    list
      .map((theme) => {
        const index = state.themes.indexOf(theme);
        return `<option value="${index}">${esc(theme.name)}</option>`;
      })
      .join('');
  return `<option value="">${esc(t('prefs.appearance.presetNone'))}</option>
    <optgroup label="${esc(t('prefs.appearance.presetBuiltin'))}">${options(builtin)}</optgroup>
    ${custom.length ? `<optgroup label="${esc(t('prefs.appearance.presetCustom'))}">${options(custom)}</optgroup>` : ''}`;
}

function templateAppearance() {
  const s = state.form;
  const themeOptions = [
    { id: 'system', icon: 'monitor' },
    { id: 'light', icon: 'sun' },
    { id: 'dark', icon: 'moon' },
  ]
    .map(
      (option) =>
        `<button type="button" data-action="set-theme" data-value="${option.id}" aria-pressed="${s.theme === option.id}">${icon(option.icon)}${esc(t(`prefs.appearance.theme_${option.id}`))}</button>`
    )
    .join('');
  const languageOptions = [
    `<option value="">${esc(t('prefs.appearance.languageSystem'))}</option>`,
    ...LANGUAGES.map(
      (language) =>
        `<option value="${language.code}" ${s.language === language.code ? 'selected' : ''}>${esc(language.label)}</option>`
    ),
  ].join('');
  const scale = Number(s.displayScale) || 100;

  return `
    <div class="section">
      ${sectionTitle(t('prefs.appearance.sectionInterface'))}
      <div class="card">
        ${row({
          title: esc(t('prefs.appearance.theme')),
          help: esc(t('prefs.appearance.themeHelp')),
          control: `<div class="segmented" role="group" aria-label="${esc(t('prefs.appearance.theme'))}">${themeOptions}</div>`,
        })}
        ${row({
          title: esc(t('prefs.appearance.language')),
          help: esc(t('prefs.appearance.languageHelp')),
          control: `<select class="select control-narrow" data-bind="language" aria-label="${esc(t('prefs.appearance.language'))}">${languageOptions}</select>`,
        })}
        ${row({
          stack: true,
          title: esc(t('prefs.appearance.scale')),
          help: esc(t('prefs.appearance.scaleHelp')),
          control: `<div class="slider-wrap">
            <input id="scale-range" class="slider" type="range" min="50" max="200" step="5" value="${scale}" data-bind="displayScale" data-number="1" style="--fill:${scaleFill(scale)}" aria-label="${esc(t('prefs.appearance.scale'))}">
            <span class="slider-value" id="scale-value">${scale}%</span>
            <button class="btn btn-ghost btn-sm" type="button" data-action="scale-reset" ${scale === 100 ? 'disabled' : ''}>${esc(t('prefs.appearance.scaleReset'))}</button>
          </div>`,
        })}
      </div>
    </div>
    <div class="section">
      ${sectionTitle(t('prefs.appearance.sectionDashboard'))}
      <div class="card">
        ${row({
          stack: true,
          title: esc(t('prefs.appearance.preset')),
          help: esc(t('prefs.appearance.presetHelp')),
          control: `<div class="preset-row">
            <select id="theme-preset" class="select">${presetOptions()}</select>
            <button class="btn btn-secondary btn-sm" type="button" data-action="open-themes-folder">${icon('folder-open')}<span>${esc(t('prefs.appearance.openThemesFolder'))}</span></button>
          </div>`,
        })}
        ${row({
          stack: true,
          title: `${esc(t('prefs.appearance.customCss'))} <button class="btn btn-ghost btn-sm" type="button" data-action="clear-css" style="margin-inline-start:auto">${esc(t('prefs.appearance.cssClear'))}</button>`,
          control: `<textarea id="custom-css" class="textarea mono" rows="7" spellcheck="false" data-bind="customCss" placeholder="${esc(t('prefs.appearance.cssPlaceholder'))}">${esc(s.customCss)}</textarea>`,
        })}
      </div>
      <div class="card-foot">
        <span>${esc(t('prefs.appearance.cssFoot'))}</span>
        <button class="btn btn-secondary btn-sm" type="button" data-action="reload-main">${icon('refresh')}<span>${esc(t('prefs.appearance.reloadDashboard'))}</span></button>
      </div>
    </div>`;
}

function templateServers() {
  const servers = state.form.servers;
  const cards = servers
    .map((server, index) => {
      const active = server.id === state.form.activeServerId;
      return `<div class="server-card ${active ? 'active' : ''}">
        <div class="server-head">
          <button class="server-radio" type="button" data-action="activate-server" data-id="${esc(server.id)}" aria-pressed="${active}" title="${esc(t('prefs.servers.setActive'))}" aria-label="${esc(t('prefs.servers.setActive'))}">${active ? icon('check') : ''}</button>
          <input class="input name-input" type="text" spellcheck="false" autocomplete="off" data-bind="servers.${index}.name" value="${esc(server.name)}" placeholder="${esc(t('prefs.servers.namePlaceholder'))}" aria-label="${esc(t('prefs.servers.name'))}">
          ${active ? `<span class="badge badge-accent">${esc(t('prefs.servers.active'))}</span>` : `<button class="btn btn-ghost btn-sm" type="button" data-action="activate-server" data-id="${esc(server.id)}">${esc(t('prefs.servers.setActive'))}</button>`}
          <button class="btn btn-ghost btn-icon btn-sm" type="button" data-action="remove-server" data-index="${index}" ${servers.length <= 1 ? 'disabled' : ''} title="${esc(t('prefs.servers.remove'))}" aria-label="${esc(t('prefs.servers.remove'))}">${icon('trash')}</button>
        </div>
        <div class="server-grid">
          <div class="server-field">
            <label>${esc(t('prefs.servers.localUrl'))}</label>
            <input class="input mono" type="text" spellcheck="false" autocomplete="off" data-bind="servers.${index}.localUrl" value="${esc(server.localUrl)}" placeholder="http://192.168.1.20:8123">
          </div>
          <div class="server-field">
            <label>${esc(t('prefs.servers.remoteUrl'))}</label>
            <input class="input mono" type="text" spellcheck="false" autocomplete="off" data-bind="servers.${index}.remoteUrl" value="${esc(server.remoteUrl)}" placeholder="https://example.ui.nabu.casa">
          </div>
        </div>
        <div class="server-opts">
          <label class="inline-toggle">${switchControl({ bind: `servers.${index}.useRemote`, checked: server.useRemote, label: t('prefs.servers.useRemote') })}<span>${esc(t('prefs.servers.useRemote'))}</span></label>
          <label class="inline-toggle">${switchControl({ bind: `servers.${index}.smartConnect`, checked: server.smartConnect, label: t('prefs.servers.smartConnect') })}<span>${esc(t('prefs.servers.smartConnect'))}</span></label>
        </div>
      </div>`;
    })
    .join('');

  return `
    <div class="server-list">${cards}</div>
    <button class="add-server" type="button" data-action="add-server">${icon('plus')}<span>${esc(t('prefs.servers.add'))}</span></button>
    <div class="section" style="margin-top:18px">
      <div class="card-foot" style="border:1px solid var(--border);border-radius:var(--radius-lg)">
        <span>${esc(t('prefs.servers.footNote'))}</span>
      </div>
    </div>`;
}

function templateSystem() {
  const s = state.form;
  return `
    <div class="section">
      ${sectionTitle(t('prefs.system.sectionGeneral'))}
      <div class="card">
        ${toggleRow({
          title: esc(t('prefs.system.autoLaunch')),
          help: esc(t('prefs.system.autoLaunchHelp')),
          bind: 'autoLaunch',
          checked: s.autoLaunch,
          plainTitle: t('prefs.system.autoLaunch'),
        })}
        ${toggleRow({
          title: `${esc(t('prefs.system.globalShortcut'))} <kbd>${modKey} + Alt + H</kbd>`,
          help: esc(t('prefs.system.globalShortcutHelp')),
          bind: 'globalShortcut',
          checked: s.globalShortcut,
          plainTitle: t('prefs.system.globalShortcut'),
        })}
        ${row({
          title: esc(t('prefs.system.mediaKeys')),
          help: esc(t('prefs.system.mediaKeysHelp')),
          control: `<span class="badge badge-neutral">${esc(t('prefs.system.alwaysOn'))}</span>`,
        })}
        ${toggleRow({
          title: esc(t('prefs.system.controller')),
          help: esc(t('prefs.system.controllerHelp')),
          bind: 'gamepadNavigation',
          checked: s.gamepadNavigation,
          plainTitle: t('prefs.system.controller'),
        })}
      </div>
    </div>
    <div class="section">
      ${sectionTitle(t('prefs.system.sectionScripts'))}
      <div class="card">
        ${row({
          stack: true,
          title: esc(t('prefs.system.startupScripts')),
          help: esc(t('prefs.system.startupScriptsHelp')),
          control: `<textarea class="textarea mono" rows="4" spellcheck="false" data-bind="startupScripts" placeholder="${esc(t('prefs.system.scriptsPlaceholder'))}">${esc(s.startupScripts)}</textarea>`,
        })}
        ${toggleRow({
          title: esc(t('prefs.system.safeMode')),
          help: esc(t('prefs.system.safeModeHelp')),
          bind: 'startupScriptsSafeMode',
          checked: s.startupScriptsSafeMode,
          plainTitle: t('prefs.system.safeMode'),
        })}
      </div>
      <div class="card-foot"><span>${esc(t('prefs.system.scriptsFoot'))}</span></div>
    </div>`;
}

function renderLogs() {
  if (!state.logs.length) {
    return `<div class="log-empty">${esc(t('prefs.advanced.logsEmpty'))}</div>`;
  }
  const lines = state.logs
    .map((entry) => {
      const level = ['info', 'warn', 'error'].includes(entry.level) ? entry.level : 'info';
      const timestamp = String(entry.timestamp || '').replace('T', ' ').replace(/\.\d+/, '').slice(0, 19);
      const details = entry.details ? ` — ${esc(entry.details)}` : '';
      return `<span class="log-line ${level}"><span class="ts">${esc(timestamp)}</span><span class="lvl">${esc(level.toUpperCase())}</span>${esc(entry.message)}${details}</span>`;
    })
    .join('');
  return `<div class="log-view" id="log-view" tabindex="0">${lines}</div>`;
}

function updateSection() {
  const current = state.boot.app.version;
  const u = state.update || {};
  const vars = { version: current };
  let statusKey = 'prefs.advanced.neverChecked';
  let tone = 'muted';
  if (state.updateInstalling) {
    statusKey = 'prefs.advanced.installingUpdate';
    tone = 'info';
  } else if (state.updateChecking) {
    statusKey = 'prefs.advanced.checkingUpdates';
    tone = 'info';
  } else if (u.available) {
    statusKey = 'prefs.advanced.updateAvailable';
    vars.version = u.version || '';
    tone = 'available';
  } else if (u.error) {
    statusKey = u.error === 'install' ? 'prefs.advanced.updateInstallError' : 'prefs.advanced.updateError';
    tone = 'error';
  } else if (u.lastChecked) {
    statusKey = 'prefs.advanced.upToDate';
    tone = 'ok';
  }
  const badge =
    tone === 'available' ? 'badge-accent' : tone === 'ok' ? 'badge-success' : tone === 'error' ? 'badge-danger' : 'badge-neutral';
  const busy = state.updateChecking || state.updateInstalling;
  const control =
    u.available && !state.updateChecking
      ? `<button class="btn btn-primary btn-sm" type="button" data-action="install-update" ${busy ? 'disabled' : ''}>${
          state.updateInstalling ? '<span class="spinner"></span>' : icon('download')
        }<span>${esc(state.updateInstalling ? t('prefs.advanced.installingUpdate') : t('prefs.advanced.installUpdate'))}</span></button>`
      : `<button class="btn btn-secondary btn-sm" type="button" data-action="check-update" ${busy ? 'disabled' : ''}>${
          state.updateChecking ? '<span class="spinner"></span>' : icon('refresh')
        }<span>${esc(state.updateChecking ? t('prefs.advanced.checkingUpdates') : t('prefs.advanced.checkUpdates'))}</span></button>`;

  return `<div class="section">
    ${sectionTitle(t('prefs.advanced.sectionUpdates'))}
    <div class="card">
      ${toggleRow({
        title: esc(t('prefs.advanced.autoUpdate')),
        help: esc(t('prefs.advanced.autoUpdateHelp')),
        bind: 'autoUpdate',
        checked: state.form.autoUpdate,
        plainTitle: t('prefs.advanced.autoUpdate'),
      })}
      ${row({
        title: `${esc(t('prefs.advanced.updatesTitle'))} <span class="badge badge-neutral">v${esc(current)}</span>`,
        help: `<span class="badge ${badge}">${esc(t(statusKey, vars))}</span>`,
        control,
      })}
    </div>
    <div class="card-foot"><span>${esc(t('prefs.advanced.updatesFoot'))}</span></div>
  </div>`;
}

function templateAdvanced() {
  const app = state.boot.app;
  const links = [
    { url: 'https://github.com/nexos20lv/Home-Assistant-Desktop', icon: 'book', key: 'linksGithub' },
    { url: 'https://github.com/nexos20lv/Home-Assistant-Desktop/tree/main/docs', icon: 'terminal', key: 'linksDocs' },
    { url: 'https://buymeacoffee.com/nexos20', icon: 'heart', key: 'linksSupport' },
  ]
    .map(
      (link) =>
        `<button class="btn btn-secondary btn-sm" type="button" data-action="open-external" data-url="${esc(link.url)}">${icon(link.icon)}<span>${esc(t(`prefs.advanced.${link.key}`))}</span></button>`
    )
    .join('');

  return `
    <div class="section">
      ${sectionTitle(t('prefs.advanced.sectionLogs'))}
      <div class="card">
        ${row({
          title: `${esc(t('prefs.advanced.logsTitle'))} <span class="badge badge-neutral">${state.logs.length}</span>`,
          help: esc(t('prefs.advanced.logsHelp')),
          control: `<div class="row-control">
            <button class="btn btn-ghost btn-icon btn-sm" type="button" data-action="refresh-logs" title="${esc(t('common.refresh'))}" aria-label="${esc(t('common.refresh'))}">${icon('refresh')}</button>
            <button class="btn btn-secondary btn-sm" type="button" data-action="export-logs">${icon('download')}<span>${esc(t('prefs.advanced.exportLogs'))}</span></button>
            <button class="btn btn-ghost btn-icon btn-sm" type="button" data-action="clear-logs" title="${esc(t('prefs.advanced.clearLogs'))}" aria-label="${esc(t('prefs.advanced.clearLogs'))}">${icon('trash')}</button>
          </div>`,
        })}
        ${renderLogs()}
      </div>
    </div>
    ${updateSection()}
    <div class="section">
      ${sectionTitle(t('prefs.advanced.sectionAbout'))}
      <div class="card">
        <dl class="kv">
          <dt>${esc(t('prefs.advanced.version'))}</dt><dd>${esc(app.version)}</dd>
          <dt>${esc(t('prefs.advanced.platform'))}</dt><dd>${esc(app.platform)} · ${esc(app.arch)}</dd>
          <dt>${esc(t('prefs.advanced.configFolder'))}</dt><dd class="mono">${esc(app.configDir)}</dd>
          <dt>${esc(t('prefs.advanced.themesFolder'))}</dt><dd class="mono">${esc(app.themesDir)}</dd>
        </dl>
        <div class="link-row">${links}</div>
        <div class="card-foot"><span>${esc(t('prefs.advanced.aboutFoot'))}</span></div>
      </div>
    </div>
    <div class="section">
      ${sectionTitle(t('prefs.advanced.sectionDanger'))}
      <div class="card">
        ${row({
          title: `<span class="danger-title">${esc(t('prefs.advanced.resetTitle'))}</span>`,
          help: esc(t('prefs.advanced.resetHelp')),
          control: `<button class="btn btn-danger btn-sm" type="button" data-action="reset-app">${icon('rotate-ccw')}<span>${esc(t('prefs.advanced.resetButton'))}</span></button>`,
        })}
      </div>
    </div>`;
}

function templateFor(tab) {
  switch (tab) {
    case 'sensors':
      return templateSensors();
    case 'appearance':
      return templateAppearance();
    case 'servers':
      return templateServers();
    case 'system':
      return templateSystem();
    case 'advanced':
      return templateAdvanced();
    default:
      return templateConnection();
  }
}

/* ---------- rendering ---------- */

function renderNav() {
  const nav = qs('#nav');
  nav.innerHTML = NAV.map((item) => {
    const current = item.id === state.tab;
    const badge =
      item.id === 'servers' && state.form.servers.length > 1
        ? `<span class="badge badge-neutral">${state.form.servers.length}</span>`
        : '';
    return `<button class="nav-item" type="button" data-tab="${item.id}" ${current ? 'aria-current="page"' : ''}>${icon(item.icon)}<span>${esc(t(`prefs.nav.${item.id}`))}</span>${badge}</button>`;
  }).join('');
}

function renderHead() {
  qs('#page-title').textContent = t(`prefs.${state.tab}.title`);
  qs('#page-desc').textContent = t(`prefs.${state.tab}.desc`);
  qs('#brand-sub').textContent = t('prefs.brandSub');
}

function updateSide() {
  const net = state.boot.net || { target: 'offline', serverName: '' };
  const target = ['local', 'remote', 'offline'].includes(net.target) ? net.target : 'offline';
  const dot = qs('#side-dot');
  dot.style.background =
    target === 'local' ? 'var(--success)' : target === 'remote' ? 'var(--warn)' : 'var(--danger)';
  const name = activeServer()?.name || net.serverName || t('app.name');
  qs('#side-status-label').textContent = `${name} · ${t(`status.${target}`)}`;
  qs('#side-version').textContent = `v${state.boot.app.version} · Rust + Tauri`;
}

function updateDirty() {
  const dirty = isDirty();
  const saveBtn = qs('#save-btn');
  const discardBtn = qs('#discard-btn');
  saveBtn.disabled = state.saving || !dirty;
  discardBtn.disabled = state.saving || !dirty;
  const stateEl = qs('#save-state');
  stateEl.classList.toggle('is-dirty', dirty);
  qs('#save-state-text').textContent = dirty ? t('common.unsaved') : t('common.noChanges');
}

function setSavingUi(saving) {
  qs('#save-btn').classList.toggle('loading', saving);
  qs('#save-btn-label').textContent = saving ? t('common.saving') : t('common.save');
  updateDirty();
}

function renderView() {
  view.innerHTML = templateFor(state.tab);
  updateDirty();
}

function renderAll() {
  applyI18n(document);
  renderNav();
  renderHead();
  renderView();
  updateSide();
  setSavingUi(state.saving);
}

function switchTab(tab) {
  if (!NAV.some((item) => item.id === tab)) return;
  state.tab = tab;
  renderNav();
  renderHead();
  renderView();
  scroller.scrollTop = 0;
}

function rerenderPreservingScroll() {
  const top = scroller.scrollTop;
  renderView();
  scroller.scrollTop = top;
}

/* ---------- state changes ---------- */

function applyBootstrap(boot) {
  state.boot = boot;
  state.form = clone(boot.settings);
  state.original = clone(boot.settings);
  state.logs = boot.logs || [];
  state.themes = boot.themes || [];
  state.tokenAction = { type: 'keep' };
  state.tokenDraft = '';
  state.tokenVisible = false;
  state.update = boot.update || null;
  state.updateChecking = false;
  state.updateInstalling = false;
  state.lang = resolveLanguage(boot.settings.language);
  applyTheme(boot.settings.theme);
  setLanguage(state.lang);
  renderAll();
}

function onBind(el) {
  if (el.id === 'token-input') {
    state.tokenDraft = el.value;
    updateDirty();
    return;
  }
  if (el.id === 'theme-preset') {
    if (el.value !== '') {
      const theme = state.themes[Number(el.value)];
      if (theme) {
        state.form.customCss = theme.content;
        const textarea = qs('#custom-css');
        if (textarea) textarea.value = theme.content;
      }
    }
    updateDirty();
    return;
  }
  const path = el.dataset.bind;
  if (!path) return;

  let value = el.type === 'checkbox' ? el.checked : el.value;
  if (el.type === 'range' || el.dataset.number !== undefined) value = Number(value);
  setPath(state.form, path, value);

  if (path.startsWith('servers.')) {
    const [, index, field] = path.split('.');
    const server = state.form.servers[Number(index)];
    if (server && server.id === state.form.activeServerId && ['localUrl', 'remoteUrl', 'useRemote', 'smartConnect'].includes(field)) {
      syncTopLevelFromActive();
    }
    updateDirty();
    return;
  }

  if (path === 'reportMedia') {
    rerenderPreservingScroll();
    return;
  }

  if (path === 'desktopNotifications' || path === 'notifyPersistent') {
    rerenderPreservingScroll();
    return;
  }

  if (path === 'displayScale') {
    const valueEl = qs('#scale-value');
    if (valueEl) valueEl.textContent = `${state.form.displayScale}%`;
    const range = qs('#scale-range');
    if (range) range.style.setProperty('--fill', scaleFill(state.form.displayScale));
    updateDirty();
    return;
  }

  if (path === 'language') {
    const resolved = value ? value : resolveLanguage('');
    state.lang = resolved;
    setLanguage(resolved);
    renderAll();
    updateDirty();
    return;
  }

  updateDirty();
}

function addServer() {
  const id = `s${Date.now().toString(36)}`;
  state.form.servers.push({
    id,
    name: t('prefs.servers.newServer'),
    localUrl: '',
    remoteUrl: '',
    useRemote: false,
    smartConnect: true,
  });
  if (!state.form.activeServerId) {
    state.form.activeServerId = id;
    syncTopLevelFromActive();
  }
  rerenderPreservingScroll();
  updateSide();
  const inputs = qsa('.server-card .name-input');
  const last = inputs[inputs.length - 1];
  if (last) {
    last.focus();
    last.select();
  }
}

function removeServer(index) {
  if (state.form.servers.length <= 1) return;
  const [removed] = state.form.servers.splice(index, 1);
  if (removed && removed.id === state.form.activeServerId) {
    state.form.activeServerId = state.form.servers[0].id;
    syncTopLevelFromActive();
  }
  rerenderPreservingScroll();
  renderNav();
  updateSide();
}

function activateServer(id) {
  if (!state.form.servers.some((server) => server.id === id)) return;
  state.form.activeServerId = id;
  syncTopLevelFromActive();
  rerenderPreservingScroll();
  updateSide();
}

async function checkNow(button) {
  if (state.checking) return;
  state.checking = true;
  if (button) {
    button.disabled = true;
    button.innerHTML = `<span class="spinner"></span><span>${esc(t('status.checking'))}</span>`;
  }
  try {
    const net = await call('check_now');
    state.boot.net = net;
    updateSide();
  } catch (_) {
    toast(t('errors.network'), 'error');
  } finally {
    state.checking = false;
    if (state.tab === 'connection') rerenderPreservingScroll();
  }
}

async function refreshLogs() {
  try {
    state.logs = await call('get_logs');
  } catch (_) {
    state.logs = [];
  }
  if (state.tab === 'advanced') rerenderPreservingScroll();
}

async function checkUpdate() {
  if (state.updateChecking || state.updateInstalling) return;
  state.updateChecking = true;
  rerenderPreservingScroll();
  try {
    state.update = await call('check_update');
  } catch (_) {
    state.update = {
      available: false,
      version: null,
      notes: null,
      currentVersion: state.boot.app.version,
      lastChecked: Date.now(),
      error: 'network',
    };
  }
  state.updateChecking = false;
  if (state.tab === 'advanced') rerenderPreservingScroll();
}

async function installUpdate() {
  if (state.updateInstalling) return;
  state.updateInstalling = true;
  rerenderPreservingScroll();
  try {
    await call('install_update');
    // The backend restarts the app right after installing. Reaching this point
    // means no restart happened (browser preview or an unsupported system).
    state.updateInstalling = false;
    state.update = { ...(state.update || {}), available: false, error: null, lastChecked: Date.now() };
    if (state.tab === 'advanced') rerenderPreservingScroll();
    toast(t('toast.updateInstalled'), 'success');
  } catch (_) {
    state.updateInstalling = false;
    state.update = { ...(state.update || {}), error: 'install' };
    if (state.tab === 'advanced') rerenderPreservingScroll();
  }
}

async function exportLogs() {
  try {
    const path = await call('export_logs');
    if (path) toast(t('toast.exported', { path }), 'success');
  } catch (error) {
    toast(String(error?.message || error || t('toast.exportFailed')), 'error');
  }
}

function saveError(error) {
  const message = String(error?.message || error || '');
  if (message.includes('missingUrl')) return t('errors.missingUrl');
  if (message.includes('invalidUrl')) return t('errors.invalidUrl');
  return t('toast.saveFailed');
}

async function handleAction(action, data, button) {
  switch (action) {
    case 'goto':
      switchTab(data.tab);
      break;
    case 'set-theme':
      state.form.theme = data.value;
      applyTheme(data.value);
      qsa('[data-action="set-theme"]', view).forEach((node) =>
        node.setAttribute('aria-pressed', String(node.dataset.value === data.value))
      );
      updateDirty();
      break;
    case 'set-interval':
      state.form.sensorIntervalMinutes = Number(data.value);
      qsa('[data-action="set-interval"]', view).forEach((node) =>
        node.setAttribute('aria-pressed', String(node.dataset.value === data.value))
      );
      updateDirty();
      break;
    case 'scale-reset':
      state.form.displayScale = 100;
      rerenderPreservingScroll();
      break;
    case 'clear-css': {
      state.form.customCss = '';
      const textarea = qs('#custom-css');
      if (textarea) textarea.value = '';
      const preset = qs('#theme-preset');
      if (preset) preset.value = '';
      updateDirty();
      break;
    }
    case 'open-themes-folder': {
      try {
        const dir = await call('open_themes_folder');
        if (dir) toast(t('toast.themesFolder', { path: dir }), 'info');
      } catch (_) {
        toast(t('errors.network'), 'error');
      }
      break;
    }
    case 'reload-main': {
      await call('reload_main');
      toast(t('toast.reloaded'), 'info');
      break;
    }
    case 'add-server':
      addServer();
      break;
    case 'remove-server':
      removeServer(Number(data.index));
      break;
    case 'activate-server':
      activateServer(data.id);
      break;
    case 'check-now':
      await checkNow(button);
      break;
    case 'refresh-logs':
      await refreshLogs();
      break;
    case 'clear-logs':
      await call('clear_logs');
      await refreshLogs();
      toast(t('toast.logsCleared'), 'info');
      break;
    case 'export-logs':
      await exportLogs();
      break;
    case 'check-update':
      await checkUpdate();
      break;
    case 'install-update':
      await installUpdate();
      break;
    case 'reset-app':
      if (window.confirm(t('prefs.advanced.resetConfirm'))) {
        await call('disconnect');
      }
      break;
    case 'toggle-token': {
      state.tokenVisible = !state.tokenVisible;
      const input = qs('#token-input');
      if (input) input.type = state.tokenVisible ? 'text' : 'password';
      button.innerHTML = icon(state.tokenVisible ? 'eye-off' : 'eye');
      break;
    }
    case 'remove-token':
      state.tokenAction = { type: 'clear' };
      state.tokenDraft = '';
      state.tokenVisible = false;
      rerenderPreservingScroll();
      break;
    case 'open-external':
      await call('open_external', { url: data.url });
      break;
    default:
      break;
  }
}

/* ---------- save / discard ---------- */

async function save() {
  if (state.saving || !isDirty()) return;
  const localUrl = normalizeUrl(state.form.haUrl);
  const remoteUrl = normalizeUrl(state.form.remoteUrl);
  state.form.haUrl = localUrl;
  state.form.remoteUrl = remoteUrl;
  if (!localUrl && !remoteUrl) {
    toast(t('errors.missingUrl'), 'error');
    return;
  }
  if ((localUrl && !isValidUrl(localUrl)) || (remoteUrl && !isValidUrl(remoteUrl))) {
    toast(t('errors.invalidUrl'), 'error');
    return;
  }
  for (const server of state.form.servers) {
    server.localUrl = normalizeUrl(server.localUrl);
    server.remoteUrl = normalizeUrl(server.remoteUrl);
    if (server.localUrl && !isValidUrl(server.localUrl)) {
      toast(t('errors.invalidUrl'), 'error');
      return;
    }
    if (server.remoteUrl && !isValidUrl(server.remoteUrl)) {
      toast(t('errors.invalidUrl'), 'error');
      return;
    }
  }
  const active = activeServer();
  if (active) {
    active.localUrl = localUrl;
    active.remoteUrl = remoteUrl;
    active.useRemote = state.form.useRemote;
    active.smartConnect = state.form.smartConnectEnabled;
  }

  let action = state.tokenAction;
  if (action.type === 'keep' && state.tokenDraft.trim()) {
    action = { type: 'set', token: state.tokenDraft.trim() };
  }

  state.saving = true;
  setSavingUi(true);
  try {
    const boot = await call('save_settings', { settings: state.form, tokenAction: action });
    applyBootstrap(boot);
    toast(t('toast.saved'), 'success');
  } catch (error) {
    toast(saveError(error), 'error');
  } finally {
    state.saving = false;
    setSavingUi(false);
  }
}

function discard() {
  if (state.saving || !isDirty()) return;
  state.form = clone(state.original);
  state.tokenAction = { type: 'keep' };
  state.tokenDraft = '';
  state.tokenVisible = false;
  applyTheme(state.original.theme);
  state.lang = resolveLanguage(state.original.language);
  setLanguage(state.lang);
  renderAll();
  toast(t('toast.discarded'), 'info');
}

/* ---------- init ---------- */

async function init() {
  let boot;
  try {
    boot = await call('get_bootstrap');
  } catch (_) {
    boot = null;
  }
  if (!boot) return;
  state.lang = resolveLanguage(boot.settings.language);
  await initI18n(boot.settings.language);
  applyTheme(boot.settings.theme);

  qs('#nav').addEventListener('click', (event) => {
    const button = event.target.closest('[data-tab]');
    if (button) switchTab(button.dataset.tab);
  });

  view.addEventListener('click', (event) => {
    const button = event.target.closest('[data-action]');
    if (!button || button.disabled) return;
    handleAction(button.dataset.action, button.dataset, button);
  });

  view.addEventListener('input', (event) => {
    const el = event.target.closest('[data-bind], #token-input');
    if (el) onBind(el);
  });

  view.addEventListener('change', (event) => {
    const el = event.target.closest('[data-bind], #theme-preset');
    if (el) onBind(el);
  });

  qs('#save-btn').addEventListener('click', save);
  qs('#discard-btn').addEventListener('click', discard);

  window.addEventListener('keydown', (event) => {
    const mod = event.ctrlKey || event.metaKey;
    if (mod && event.key.toLowerCase() === 's') {
      event.preventDefault();
      save();
      return;
    }
    if (mod && /^[1-6]$/.test(event.key) && !event.shiftKey) {
      const item = NAV[Number(event.key) - 1];
      if (item) {
        event.preventDefault();
        switchTab(item.id);
      }
    }
  });

  listen('status-changed', (net) => {
    if (!state.boot) return;
    state.boot.net = net;
    updateSide();
    if (state.tab === 'connection') rerenderPreservingScroll();
  });

  try {
    window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => {
      if (state.form && state.form.theme === 'system') applyTheme('system');
    });
  } catch (_) {
    /* older webviews */
  }

  hydrateIcons(document);
  applyBootstrap(boot);
}

init();
