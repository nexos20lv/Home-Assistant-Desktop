// Bridge to the Rust backend. Falls back to an in-memory mock when the page
// is opened outside Tauri (preview in a normal browser).

import { mockInvoke, mockListen } from './mock.js';

const tauri = typeof window !== 'undefined' ? window.__TAURI__ : undefined;
const invoke = tauri?.core?.invoke;

export const isTauri = typeof invoke === 'function';

export async function call(command, args = {}) {
  if (isTauri) return invoke(command, args);
  return mockInvoke(command, args);
}

export function listen(event, handler) {
  if (isTauri && tauri?.event?.listen) {
    return tauri.event.listen(event, (payloadEvent) => handler(payloadEvent.payload));
  }
  return Promise.resolve(mockListen(event, handler));
}

export function closeWindow() {
  if (isTauri && tauri?.window?.getCurrentWindow) {
    tauri.window.getCurrentWindow().close();
  } else {
    window.close();
  }
}

export const isMac =
  typeof navigator !== 'undefined' &&
  /mac/i.test(navigator.platform || navigator.userAgent || '');

export const modKey = isMac ? '⌘' : 'Ctrl';
