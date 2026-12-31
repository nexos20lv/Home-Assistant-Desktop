// Browser-only mock of the Rust commands. It is used only when the UI is
// opened outside Tauri (for example to preview the interface in a browser).
// Inside the real app, window.__TAURI__ is always present.

const now = Date.now();

const SAMPLE_THEMES = [
  {
    id: 'modern-inter',
    name: 'Modern Inter Typography',
    custom: false,
    content: "/* Theme: Modern Inter Typography */\nbody, home-assistant, ha-card { font-family: 'Inter', sans-serif !important; }",
  },
  {
    id: 'oled-black',
    name: 'OLED Pure Black',
    custom: false,
    content: '/* Theme: OLED Pure Black */\nbody { background: #000 !important; }',
  },
  {
    id: 'kiosk-minimal',
    name: 'Kiosk Minimal',
    custom: false,
    content: '/* Theme: Kiosk Minimal */\napp-header, ha-sidebar { display: none !important; }',
  },
  {
    id: 'frosted-glass',
    name: 'Frosted Glass',
    custom: false,
    content: '/* Theme: Frosted Glass */\nha-card { backdrop-filter: blur(18px); background: rgba(18, 24, 38, 0.6) !important; }',
  },
  {
    id: 'cyberpunk-neon',
    name: 'Cyberpunk Neon',
    custom: false,
    content: '/* Theme: Cyberpunk Neon */\nha-card { border: 1px solid #00f0ff !important; box-shadow: 0 0 14px rgba(0, 240, 255, 0.3) !important; }',
  },
];

const state = {
  settings: {
    haUrl: 'http://homeassistant.local:8123',
    remoteUrl: 'https://myhome.ui.nabu.casa',
    useRemote: false,
    smartConnectEnabled: true,
    startupPath: '/lovelace/home',
    servers: [
      {
        id: '1',
        name: 'Home',
        localUrl: 'http://homeassistant.local:8123',
        remoteUrl: 'https://myhome.ui.nabu.casa',
        useRemote: false,
        smartConnect: true,
      },
      {
        id: '2',
        name: 'Office',
        localUrl: 'http://192.168.10.4:8123',
        remoteUrl: '',
        useRemote: false,
        smartConnect: true,
      },
    ],
    activeServerId: '1',
    displayScale: 100,
    customCss: '',
    startupScripts: '',
    startupScriptsSafeMode: true,
    reportMedia: true,
    reportDnd: true,
    reportMic: true,
    reportCamera: true,
    reportActiveApp: true,
    sensorIntervalMinutes: 1,
    powerSaverMode: false,
    autoLaunch: false,
    autoUpdate: true,
    desktopNotifications: true,
    notifyPersistent: true,
    notifyEntities: 'binary_sensor.front_door, alarm_control_panel.home',
    gamepadNavigation: true,
    globalShortcut: false,
    mediaPlayerEntity: 'media_player.all',
    theme: 'system',
    language: '',
    window: { width: 1200, height: 800, x: null, y: null, maximized: false },
    installId: 'mock-install',
  },
  token: 'eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.mock',
  net: {
    target: 'local',
    updatedAt: now - 42000,
    authenticated: true,
    activeUrl: 'http://homeassistant.local:8123',
    serverName: 'Home',
  },
  logs: [
    { timestamp: new Date(now - 3000).toISOString().slice(0, 19) + 'Z', level: 'info', message: 'Settings loaded' },
    { timestamp: new Date(now - 1200).toISOString().slice(0, 19) + 'Z', level: 'info', message: 'Home Assistant WebSocket authenticated' },
    { timestamp: new Date(now - 600).toISOString().slice(0, 19) + 'Z', level: 'info', message: 'Smart Connect switched to local', details: 'http://homeassistant.local:8123' },
  ],
  themes: SAMPLE_THEMES,
  update: {
    available: false,
    version: null,
    notes: null,
    currentVersion: '2.0.1',
    lastChecked: null,
    error: null,
  },
  listeners: {},
};

function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

function bootstrap() {
  const token = state.token || '';
  return {
    settings: clone(state.settings),
    tokenSet: token.length > 0,
    tokenHint: token ? '••••' + token.slice(-4) : null,
    net: clone(state.net),
    logs: clone(state.logs),
    themes: clone(state.themes),
    update: clone(state.update),
    queueLen: 0,
    app: {
      version: '2.0.1',
      platform: 'linux',
      arch: 'x86_64',
      configDir: '/home/user/.config/home-assistant-desktop',
      themesDir: '/home/user/.config/home-assistant-desktop/themes',
    },
  };
}

function log(level, message, details) {
  state.logs.unshift({
    timestamp: new Date().toISOString().slice(0, 19) + 'Z',
    level,
    message,
    details: details || undefined,
  });
}

function emit(event, payload) {
  (state.listeners[event] || []).forEach((handler) => handler(payload));
}

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

export async function mockInvoke(cmd, args = {}) {
  switch (cmd) {
    case 'get_bootstrap':
      return bootstrap();
    case 'test_connection': {
      await wait(650);
      const url = String(args.url || '');
      if (!url) return { ok: false, authRequired: false, code: null, error: 'invalidUrl' };
      if (url.includes('fail') || url.includes('unreachable')) {
        return { ok: false, authRequired: false, code: null, error: 'timeout' };
      }
      const hasToken = Boolean(args.token === null || args.token === undefined ? state.token : args.token);
      return { ok: true, authRequired: true, code: hasToken ? 200 : 401, error: null };
    }
    case 'complete_setup': {
      await wait(700);
      state.settings.haUrl = args.localUrl || '';
      state.settings.remoteUrl = args.remoteUrl || '';
      state.settings.servers = [
        {
          id: '1',
          name: 'Home',
          localUrl: state.settings.haUrl,
          remoteUrl: state.settings.remoteUrl,
          useRemote: false,
          smartConnect: true,
        },
      ];
      state.settings.activeServerId = '1';
      state.settings.language = args.language || '';
      if (args.token) state.token = args.token;
      log('info', 'Setup complete', state.settings.haUrl);
      return bootstrap();
    }
    case 'save_settings': {
      await wait(350);
      if (args.tokenAction?.type === 'set') state.token = args.tokenAction.token;
      if (args.tokenAction?.type === 'clear') state.token = '';
      state.settings = clone(args.settings);
      log('info', 'Settings saved');
      state.net = {
        ...state.net,
        target: state.settings.useRemote ? 'remote' : 'local',
        updatedAt: Date.now(),
        serverName:
          state.settings.servers.find((s) => s.id === state.settings.activeServerId)?.name || '',
      };
      return bootstrap();
    }
    case 'check_now': {
      await wait(700);
      state.net = { ...state.net, updatedAt: Date.now() };
      log('info', 'Smart Connect checked');
      emit('status-changed', clone(state.net));
      return clone(state.net);
    }
    case 'get_logs':
      return clone(state.logs);
    case 'clear_logs':
      state.logs = [];
      log('info', 'Log cleared');
      return null;
    case 'export_logs':
      await wait(300);
      return '/home/user/Downloads/ha-desktop-logs.txt';
    case 'get_themes':
      return clone(state.themes);
    case 'open_themes_folder':
      return '/home/user/.config/home-assistant-desktop/themes';
    case 'check_update': {
      await wait(650);
      state.update = { ...state.update, available: false, version: null, notes: null, lastChecked: Date.now(), error: null };
      log('info', 'No update available', 'current version v2.0.0');
      return clone(state.update);
    }
    case 'install_update':
      await wait(400);
      throw new Error('noUpdate');
    default:
      return null;
  }
}

export function mockListen(event, handler) {
  (state.listeners[event] ||= []).push(handler);
  return () => {
    state.listeners[event] = (state.listeners[event] || []).filter((item) => item !== handler);
  };
}
