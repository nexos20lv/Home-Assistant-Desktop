# Appearance and Custom Themes

Version 2.0 has two separate looks: the **app windows** (setup wizard and Preferences) and the **Home Assistant dashboard** displayed inside the app. Each one is customised in the **Appearance** tab of Preferences.

---

## App windows: theme, language and zoom

| Setting | What it does |
|---|---|
| **Theme**: System, Light, Dark | Applies to the app windows only (title bar and the setup and Preferences pages). The Home Assistant dashboard keeps its own Home Assistant theme. |
| **Language** | System default plus 8 languages: English, Français, Español, Deutsch, Italiano, Português, Nederlands and עברית. Used by the setup wizard and Preferences only; Hebrew switches both windows to right-to-left. `System default` follows your operating system language. |
| **Dashboard zoom** | Scales the Home Assistant dashboard from 50 % to 200 % in 5 % steps. 100 % is the default. The same zoom applies to the picture-in-picture window. **Reset to 100%** restores the default. |

Theme, language and zoom are applied when you click **Save changes**. Changing the language updates the Preferences window immediately, before saving.

---

## Dashboard CSS: how it works

The dashboard is Home Assistant's own web interface loaded in a native webview. You can restyle it with CSS:

1. Open **Preferences → Appearance → Dashboard**.
2. Write CSS in the **Custom CSS** box, or load a preset (see below).
3. Click **Save changes**. The CSS is injected into the dashboard straight away.
4. Click **Reload dashboard** to reload Home Assistant with the new CSS. Some rules only appear after the dashboard has reloaded.

The app injects your CSS as a `<style>` element into the dashboard page after it loads. Home Assistant renders many cards inside shadow DOM, so a rule may need `!important` and may not reach every element. If a selector does not work, inspect the Home Assistant frontend and add more specific selectors. **Clear** empties the CSS box; it only takes effect when you save.

The CSS is stored in `settings.json` (`customCss`) and reapplied each time the dashboard loads.

### Example

```css
/* Rounded cards and a soft shadow */
ha-card {
  border-radius: 18px !important;
  box-shadow: 0 6px 24px rgba(0, 0, 0, 0.12) !important;
}

/* Compact header */
app-header, .header {
  --ha-card-box-shadow: none !important;
}
```

### Limitations

- **No template variables.** Placeholders such as `{{output}}`, `{{battery}}` or any other `{{...}}` syntax are not supported and are inserted as-is. The CSS box is plain CSS.
- The CSS runs inside the Home Assistant page: it cannot run JavaScript or change the app windows.
- There is no per-server CSS. One `Custom CSS` applies to the dashboard whatever the active server is.

---

## CSS presets

The **Custom CSS preset** dropdown lists two kinds of presets:

| Group | Contents |
|---|---|
| **Built-in presets** | Five styles shipped inside the app: **Modern Inter Typography**, **OLED Pure Black**, **Kiosk Minimal**, **Frosted Glass**, **Cyberpunk Neon**. |
| **Custom presets** | Every `.css` file found in the `themes` folder of the configuration folder (created when needed). |

What the built-in presets do:

| Preset | Effect |
|---|---|
| Modern Inter Typography | Loads the Inter font and applies it to the dashboard text. |
| OLED Pure Black | Pitch-black backgrounds for OLED screens. |
| Kiosk Minimal | Hides the top header and the sidebar for wall displays. |
| Frosted Glass | Semi-transparent cards with a blurred background. |
| Cyberpunk Neon | Dark theme with cyan and magenta accents. |

Selecting a preset **copies its CSS into the Custom CSS box**. It does not apply anything by itself: review the CSS, click **Save changes**, then **Reload dashboard**. You can edit the copied CSS freely before saving; the presets themselves stay unchanged.

---

## Adding your own presets

1. In **Preferences → Appearance → Dashboard**, click **Open themes folder**. The folder opens in your file manager.
2. Drop any `.css` file into it, for example `my-neon.css`.
3. Close and reopen the Preferences window (or reopen the preset list) to rescan the folder.

Rules for the file:

- The extension must be `.css`; other files are ignored.
- The preset name is read from a leading comment in the first ten lines: `/* Theme: My Neon */`. A multi-line comment works too:

  ```css
  /*
    Theme: My Neon
    Description: what this preset changes
  */
  ha-card { border-color: #00e5ff !important; }
  ```

- Without such a comment, the file name is used and `-` and `_` become spaces (`my-neon.css` → `my neon`).
- Custom presets are sorted alphabetically by name and listed under **Custom presets**.

### Where the themes folder is

| System | Folder |
|---|---|
| Windows | `%APPDATA%\home-assistant-desktop\themes` |
| macOS | `~/Library/Application Support/home-assistant-desktop/themes` |
| Linux | `~/.config/home-assistant-desktop/themes` |

The exact path is also shown in **Preferences → Advanced → About → Themes folder**.

---

## Theme files and the old Electron version

The Electron version used `shellTheme` values such as `oled` and `frosted` for the app shell itself. In version 2.0 the app shell has only **System**, **Light** and **Dark**; when an old `config.json` is imported, `light` becomes Light and `oled` or `frosted` become Dark. The matching looks remain available as dashboard CSS presets above.
