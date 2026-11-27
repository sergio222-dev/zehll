# Settings

[← Back to the README](../README.md)

Zehll registers the Hyprland global shortcut `zehll:settingsToggle`, which opens a settings window in the middle of the focused monitor; the gear button in the [side panel](side-panel.md) header opens it too:

```
bind = SUPER, COMMA, global, zehll:settingsToggle
```

or, with a Lua config:

```lua
hl.bind("SUPER + COMMA", hl.dsp.global("zehll:settingsToggle"))
```

Escape or a click outside closes it. The surface namespace is `zehll-settings` (its click catcher is `zehll-settings-catcher`), for Hyprland layer rules:

```
layerrule = animation popin, ^zehll-settings$
layerrule = noanim, ^zehll-settings-catcher$
```

The rail on the left lists the pages: **Bar**, **Services**, **Appearance** and **About**. Services › Weather is the first one wired; the others are placeholders for now, and About shows the version. Changes apply at once and are saved.

- **Show weather in bar** shows or hides the weather pill.
- **Weather popover on hover** opens the popover when the pointer is over the pill; off, it opens on click only.
- **City** for the forecast; leave it empty to locate by IP. It is saved on Enter and when the window closes.
- **Units**: metric (°C) or imperial (°F).
- **Refresh every** 5 to 50 minutes, in steps of 5.

The **Config file** button at the bottom of the rail opens the file with `xdg-open`, writing it with the defaults first if it does not exist; its path is shown under it.

## Config file

Settings live in `~/.config/zehll/config.json` (or `$XDG_CONFIG_HOME/zehll/config.json`). A missing file, invalid JSON or a missing or wrongly typed key means the default for that key. Edits by hand are picked up within a second. Zehll writes the file atomically and keeps any keys it does not know.

```json
{
  "weather": {
    "enabled": true,
    "city": "",
    "fahrenheit": false,
    "interval_minutes": 10,
    "hover": false
  }
}
```

| Key | Default | Meaning |
|---|---|---|
| `weather.enabled` | `true` | Show the weather pill in the bar |
| `weather.city` | `""` | City for the forecast; empty locates by IP |
| `weather.fahrenheit` | `false` | Imperial units (°F) instead of metric (°C) |
| `weather.interval_minutes` | `10` | Minutes between refreshes, clamped to 5–50 and rounded to a step of 5 |
| `weather.hover` | `false` | Open the weather popover on hover instead of on click only |

## Requirements

- `xdg-open`, for the Config file button
