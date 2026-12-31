/* Controller (gamepad) navigation for the Home Assistant dashboard.
 *
 * Injected into the dashboard webview by src-tauri/src/windows.rs (init script).
 * Toggle at runtime with:
 *   window.dispatchEvent(new CustomEvent('had-gamepad', { detail: { enabled: true|false } }))
 *
 * Button map (W3C standard gamepad):
 *   D-pad / left stick   move the highlight
 *   A                    select (tap); hold A = more-info for the entity under the highlight
 *   X                    more-info
 *   B                    close the open dialog, otherwise history back
 *   Y                    open Assist (when the dashboard exposes it)
 *   LB / RB              previous / next view tab
 *   LT / RT              page up / page down
 *   Right stick          scroll
 *   Menu                 toggle the sidebar
 *   View                 toggle full screen
 *
 * The script never throws into the page: every entry point is guarded.
 */
(function () {
  'use strict';
  if (window.top !== window || window.__hadGamepadLoaded) return;
  window.__hadGamepadLoaded = true;

  var STYLE_ID = 'had-gamepad-style';
  var CLICKABLE = [
    'a[href]',
    'button',
    '[role="button"]',
    '[role="link"]',
    '[role="tab"]',
    '[role="menuitem"]',
    '[role="switch"]',
    '[role="checkbox"]',
    '[role="option"]',
    '[tabindex]:not([tabindex="-1"])',
    'input:not([type="hidden"])',
    'select',
    'textarea',
    'ha-card',
    'ha-tile',
    'ha-button',
    'ha-icon-button',
    'ha-control-button',
    'ha-control-slider',
    'ha-switch',
    'ha-checkbox',
    'ha-entity-toggle',
    'paper-tab',
    'ha-tab',
    'mwc-list-item',
    'ha-list-item',
  ].join(',');

  var ENTITY = /^[a-z_]+\.[a-z0-9_]+$/;
  var TIMER_ACTIVE_MS = 16;
  var TIMER_IDLE_MS = 350;
  var STICK_MOVE_DEADZONE = 0.55;
  var STICK_SCROLL_DEADZONE = 0.3;
  var MOVE_COOLDOWN_MS = 150;
  var HOLD_MS = 550;

  var state = {
    enabled: !!(window.__HAD_GAMEPAD__ && window.__HAD_GAMEPAD__.enabled),
    timer: null,
    current: null,
    prev: {},
    lastMove: 0,
    aDown: false,
    aAt: 0,
    aHandled: false,
  };

  function ensureStyle() {
    if (document.getElementById(STYLE_ID)) return;
    var style = document.createElement('style');
    style.id = STYLE_ID;
    style.textContent =
      '.had-pad-focus{outline:2px solid #1d4ed8 !important;outline-offset:2px !important;' +
      'box-shadow:0 0 0 4px rgba(29,78,216,.20) !important;border-radius:6px;}' +
      '@media (prefers-color-scheme: dark){.had-pad-focus{outline-color:#6d9bff !important;' +
      'box-shadow:0 0 0 4px rgba(109,155,255,.25) !important;}}';
    (document.head || document.documentElement).appendChild(style);
  }

  function isVisible(el) {
    var r = el.getBoundingClientRect();
    if (r.width < 4 || r.height < 4) return false;
    var cs = window.getComputedStyle(el);
    if (cs.visibility === 'hidden' || cs.display === 'none' || cs.pointerEvents === 'none') return false;
    if (parseFloat(cs.opacity) < 0.05) return false;
    if (r.bottom < 0 || r.top > window.innerHeight || r.right < 0 || r.left > window.innerWidth) return false;
    return true;
  }

  function isEnabled(el) {
    if (el.disabled || el.getAttribute('aria-disabled') === 'true') return false;
    if (el.closest('[inert]')) return false;
    return true;
  }

  /* Visible, enabled candidates inside the viewport. When a container and one of
     its descendants both match, only the innermost element is kept. */
  function candidates() {
    var nodes = document.querySelectorAll(CLICKABLE);
    var list = [];
    var i;
    for (i = 0; i < nodes.length; i++) {
      var el = nodes[i];
      if (isVisible(el) && isEnabled(el)) list.push(el);
    }
    if (list.length < 2) return list;
    var set = new Set(list);
    var out = [];
    for (i = 0; i < list.length; i++) {
      var inner = true;
      for (var p = list[i].parentElement; p; p = p.parentElement) {
        if (set.has(p)) {
          inner = false;
          break;
        }
      }
      if (inner) out.push(list[i]);
    }
    return out;
  }

  function centerOf(el) {
    var r = el.getBoundingClientRect();
    return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
  }

  function highlight(el) {
    if (state.current && state.current !== el) state.current.classList.remove('had-pad-focus');
    state.current = el || null;
    if (!el) return;
    el.classList.add('had-pad-focus');
    try {
      el.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    } catch (_e) {
      try {
        el.scrollIntoView(false);
      } catch (_e2) {}
    }
  }

  function clearHighlight() {
    if (state.current) state.current.classList.remove('had-pad-focus');
    state.current = null;
  }

  function move(dir) {
    var list = candidates();
    if (!list.length) return;
    if (!state.current || !document.contains(state.current)) {
      var best = list[0];
      var bestD = Infinity;
      var cx = window.innerWidth / 2;
      var cy = window.innerHeight / 2;
      for (var i = 0; i < list.length; i++) {
        var c = centerOf(list[i]);
        var d = Math.abs(c.x - cx) + Math.abs(c.y - cy);
        if (d < bestD) {
          bestD = d;
          best = list[i];
        }
      }
      highlight(best);
      return;
    }
    var from = centerOf(state.current);
    var target = null;
    var score = Infinity;
    for (var j = 0; j < list.length; j++) {
      var el = list[j];
      if (el === state.current) continue;
      var p = centerOf(el);
      var dx = p.x - from.x;
      var dy = p.y - from.y;
      var primary;
      var perp;
      if (dir === 'left') {
        if (dx > -8) continue;
        primary = -dx;
        perp = Math.abs(dy);
      } else if (dir === 'right') {
        if (dx < 8) continue;
        primary = dx;
        perp = Math.abs(dy);
      } else if (dir === 'up') {
        if (dy > -8) continue;
        primary = -dy;
        perp = Math.abs(dx);
      } else {
        if (dy < 8) continue;
        primary = dy;
        perp = Math.abs(dx);
      }
      if (perp > 280) continue;
      var s = primary + perp * 2.2;
      if (s < score) {
        score = s;
        target = el;
      }
    }
    if (target) highlight(target);
  }

  function entityOf(el) {
    var node = el;
    for (var depth = 0; node && depth < 6; depth++, node = node.parentElement) {
      var found = null;
      if (node.getAttribute) {
        found = node.getAttribute('data-entity') || node.getAttribute('entity');
      }
      if (!found && node.dataset) found = node.dataset.entity;
      if (!found && typeof node.entity === 'string') found = node.entity;
      if (!found && node.config && typeof node.config.entity === 'string') found = node.config.entity;
      if (found && ENTITY.test(found)) return found;
    }
    return null;
  }

  function moreInfo() {
    if (!state.current) return;
    var id = entityOf(state.current);
    if (!id) return;
    try {
      state.current.dispatchEvent(
        new CustomEvent('hass-more-info', { detail: { entityId: id }, bubbles: true, composed: true })
      );
    } catch (_e) {}
  }

  function activate() {
    var el = state.current;
    if (!el || !document.contains(el)) return;
    var tag = el.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || el.isContentEditable) {
      try {
        el.focus();
      } catch (_e) {}
      return;
    }
    try {
      el.click();
    } catch (_e) {}
  }

  function openDialog() {
    var list = document.querySelectorAll(
      'ha-dialog[open], ha-adaptive-dialog[open], mwc-dialog[open], dialog[open], .mdc-dialog--open'
    );
    for (var i = list.length - 1; i >= 0; i--) {
      if (isVisible(list[i])) return list[i];
    }
    return null;
  }

  function pressEscape(target) {
    var init = { key: 'Escape', code: 'Escape', keyCode: 27, which: 27, bubbles: true, cancelable: true, composed: true };
    try {
      target.dispatchEvent(new KeyboardEvent('keydown', init));
      target.dispatchEvent(new KeyboardEvent('keyup', init));
    } catch (_e) {}
  }

  function back() {
    var dlg = openDialog();
    if (dlg) {
      pressEscape(dlg);
      // Material and HA dialogs expose a close() method; some only react to it.
      if (document.contains(dlg) && openDialog() === dlg && typeof dlg.close === 'function') {
        try {
          dlg.close();
        } catch (_e) {}
      }
      return;
    }
    if (window.history.length > 1) window.history.back();
  }

  function clickFirst(selectors) {
    for (var i = 0; i < selectors.length; i++) {
      var el = document.querySelector(selectors[i]);
      if (el && isVisible(el)) {
        try {
          el.click();
        } catch (_e) {}
        return true;
      }
    }
    return false;
  }

  function switchView(step) {
    var raw = document.querySelectorAll('[role="tab"], ha-tab, paper-tab, [role="menuitem"][aria-current]');
    var tabs = [];
    for (var i = 0; i < raw.length; i++) {
      if (isVisible(raw[i]) && isEnabled(raw[i])) tabs.push(raw[i]);
    }
    if (tabs.length < 2) return;
    tabs.sort(function (a, b) {
      return a.getBoundingClientRect().left - b.getBoundingClientRect().left;
    });
    var index = -1;
    for (var j = 0; j < tabs.length; j++) {
      var t = tabs[j];
      if (t.getAttribute('aria-selected') === 'true' || t.selected === true || t.getAttribute('aria-current')) {
        index = j;
      }
    }
    if (index < 0) index = 0;
    var next = (index + step + tabs.length) % tabs.length;
    try {
      tabs[next].click();
    } catch (_e) {}
  }

  function scrollPage(px) {
    var root = document.scrollingElement || document.documentElement;
    if (root.scrollHeight > root.clientHeight + 8) {
      root.scrollTop += px;
      return;
    }
    // Home Assistant draws the dashboard inside nested scroll containers.
    var stack = document.elementsFromPoint(window.innerWidth / 2, window.innerHeight / 2) || [];
    for (var i = 0; i < stack.length; i++) {
      var el = stack[i];
      var cs = window.getComputedStyle(el);
      if (/(auto|scroll)/.test(cs.overflowY) && el.scrollHeight > el.clientHeight + 8) {
        el.scrollTop += px;
        return;
      }
    }
  }

  function toggleFullscreen() {
    try {
      if (document.fullscreenElement) {
        document.exitFullscreen();
      } else if (document.documentElement.requestFullscreen) {
        document.documentElement.requestFullscreen();
      }
    } catch (_e) {}
  }

  function schedule(ms) {
    if (state.timer) clearTimeout(state.timer);
    state.timer = setTimeout(poll, ms);
  }

  function setEnabled(on) {
    state.enabled = !!on;
    state.prev = {};
    state.aDown = false;
    state.aHandled = false;
    if (!state.enabled) {
      if (state.timer) clearTimeout(state.timer);
      state.timer = null;
      clearHighlight();
      return;
    }
    ensureStyle();
    schedule(0);
  }

  function padActive() {
    return document.hasFocus() && document.visibilityState === 'visible';
  }

  function firstPad() {
    if (!navigator.getGamepads) return null;
    var pads;
    try {
      pads = navigator.getGamepads();
    } catch (_e) {
      return null;
    }
    for (var i = 0; i < pads.length; i++) {
      if (pads[i] && pads[i].connected) return pads[i];
    }
    return null;
  }

  function axis(pad, index) {
    var value = pad.axes && pad.axes[index];
    return typeof value === 'number' && isFinite(value) ? value : 0;
  }

  function poll() {
    state.timer = null;
    if (!state.enabled) return;
    if (!padActive()) {
      schedule(TIMER_IDLE_MS);
      return;
    }
    var pad = firstPad();
    if (!pad) {
      schedule(TIMER_IDLE_MS);
      return;
    }
    schedule(TIMER_ACTIVE_MS);
    try {
      step(pad);
    } catch (_e) {}
  }

  function step(pad) {
    var b = pad.buttons || [];
    var now = Date.now();
    function down(n) {
      return !!(b[n] && (b[n].pressed || b[n].value > 0.6));
    }
    function edge(n) {
      var isDown = down(n);
      var was = !!state.prev[n];
      state.prev[n] = isDown;
      return isDown && !was;
    }

    // D-pad
    var dirs = [
      ['up', 12],
      ['down', 13],
      ['left', 14],
      ['right', 15],
    ];
    for (var d = 0; d < dirs.length; d++) {
      if (edge(dirs[d][1]) && now - state.lastMove > MOVE_COOLDOWN_MS) {
        move(dirs[d][0]);
        state.lastMove = now;
      }
    }
    // Left stick
    var lx = axis(pad, 0);
    var ly = axis(pad, 1);
    if (
      now - state.lastMove > MOVE_COOLDOWN_MS &&
      (Math.abs(lx) > STICK_MOVE_DEADZONE || Math.abs(ly) > STICK_MOVE_DEADZONE)
    ) {
      if (Math.abs(lx) > Math.abs(ly)) move(lx > 0 ? 'right' : 'left');
      else move(ly > 0 ? 'down' : 'up');
      state.lastMove = now;
    }

    // A: tap selects, hold opens more-info
    var aNow = down(0);
    if (aNow && !state.aDown) {
      state.aAt = now;
      state.aHandled = false;
    }
    if (aNow && !state.aHandled && now - state.aAt >= HOLD_MS) {
      state.aHandled = true;
      moreInfo();
    }
    if (!aNow && state.aDown && !state.aHandled && now - state.aAt < HOLD_MS) {
      activate();
    }
    state.aDown = aNow;

    if (edge(2)) moreInfo(); // X
    if (edge(1)) back(); // B
    if (edge(3)) clickFirst(['[data-panel="assist"]', 'a[href="/assist"]']); // Y
    if (edge(4)) switchView(-1); // LB
    if (edge(5)) switchView(1); // RB
    if (down(6)) scrollPage(-window.innerHeight * 0.06); // LT
    if (down(7)) scrollPage(window.innerHeight * 0.06); // RT
    if (edge(9)) clickFirst(['[data-panel="sidebar"]', 'ha-menu-button']); // Menu
    if (edge(8)) toggleFullscreen(); // View

    // Right stick scroll, proportional to deflection
    var ry = axis(pad, 3);
    if (Math.abs(ry) > STICK_SCROLL_DEADZONE) scrollPage(ry * 16);
  }

  window.addEventListener('had-gamepad', function (event) {
    var detail = event && event.detail;
    setEnabled(!!(detail && detail.enabled));
  });

  if (state.enabled) {
    ensureStyle();
    schedule(0);
  }
})();
