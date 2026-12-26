# Weather

[← Back to the README](../README.md)

The pill right of the meetings pill and the agent indicator shows the current condition's icon and temperature, from [wttr.in](https://wttr.in) like ii. It needs no API key: Zehll runs `curl -s https://wttr.in/<city>?format=j1` and reads the reply itself. With no city set, wttr.in finds your location from your IP address.

- It shows `--°` until the first reply arrives.
- It refreshes every 10 minutes by default. Right-click it to refresh now.
- When a refresh fails, the last reading stays, dimmed, until a refresh works again.
- At night, the clear and partly cloudy icons switch to their night versions, using the day's sunrise and sunset.

Click the pill to open the weather popover under it, and click outside it or press Escape to close it. While it is open, the pill glows. The popover shows:

- the location wttr.in reports, the temperature, the condition and the "Feels like" temperature
- the UV index, the wind speed and direction, the precipitation, the humidity, the visibility, the pressure, and the sunrise and sunset in 24-hour time
- `UPDATED hh:mm · WTTR.IN` with the time of the last successful refresh (`STALE` is added when the last refresh failed), and a REFRESH button

Units are metric (°C, km/h, mm, km, hPa) by default, or imperial (°F, mph, in, mi, inHg) when Fahrenheit is chosen.

The defaults are: shown in the bar, no city (IP location), metric units, refresh every 10 minutes, open on click. Change them under Services › Weather in the [settings window](settings.md), or in the `weather` section of `config.json`; changes apply at once. A new city clears the reading and fetches again; with "popover on hover" on, hovering the pill opens the popover too.

The popover uses the layer namespaces `zehll-weather` and `zehll-weather-catcher` for layer rules.

## Requirements

- `curl`, to fetch the weather from wttr.in
