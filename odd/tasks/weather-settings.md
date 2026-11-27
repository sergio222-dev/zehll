# Weather indicator and settings window

Objective: add a weather pill + popover to the bar (as ii does with wttr.in) and a first settings window backed by `~/.config/zehll/config.json`, following the Zehll Bar Design artboards "Weather indicator" and "Settings window". Branches: `feat/weather` (from `main`) and `feat/settings` (from `feat/weather`'s first commit, rebased onto `feat/weather` for the seam). Delivery: stacked PRs, settings → weather → main.
Test runner: `cargo test` (shared `CARGO_TARGET_DIR=/home/sergio/code/zehll/target`; cargo's build-directory lock serializes the parallel builds).

## Specs

- S1 "se quiere agregar un weather indicator en la barra, la idea es saber como lo hace qs -c ii": weather pill in the bar, data from `wttr.in/<city>?format=j1` like ii (current condition, nearest area, astronomy), no API key; an empty city lets wttr.in locate by IP.
- S2 Pill per the "Weather indicator" artboard: condition icon from wttr.in `weatherCode` + temperature, on the right of the bar after the meetings pill; states normal, open (glow), loading `--°`, stale (last fetch failed, old value dimmed).
- S3 Refresh every N minutes (default 10), and on right-click of the pill.
- S4 Popover on click (closes on outside click / Escape): city, big temperature, condition, "Feels like", 8 metrics (UV index, wind with direction, precipitation, humidity, visibility, pressure, sunrise, sunset), "UPDATED hh:mm · WTTR.IN" and a REFRESH button. Metric units by default; imperial when configured.
- S5 "tal vez empezar una pantalla de configuracion como lo hace tambien qs -c ii": settings window per the "Settings window" artboard: nav rail BAR / SERVICES / APPEARANCE / ABOUT, Services › Weather page wired first (show weather in bar, popover on hover, city, units °C/°F, refresh every 5–50 min in steps of 5), CONFIG FILE button; Esc closes.
- S6 Settings persist in `$XDG_CONFIG_HOME/zehll/config.json` (default `~/.config/zehll/config.json`): missing file or keys mean defaults, changes apply at once and are saved, hand edits are picked up live.
- S7 (seam) The weather pill and service obey the `weather` section of the config: hidden when disabled, city, units, interval, hover.
- S8 "puedes trabajar en paralelo con git worktree? la idea es que apunten al mismo target directory asi no se sobresatura mi cpu, coordinar los tiempos de espera para que cada agente espera y test": two worktrees under `zehll-worktrees/`, one shared target directory.

## Tasks

- T1 S1–S4 weather service, pill, popover, docs — delegated (parallel unit A, worktree `zehll-worktrees/weather`) — done, 2adbd7e
- T2 S5–S6 config module and settings window, docs — delegated (parallel unit B, worktree `zehll-worktrees/settings`) — done, rebased onto feat/weather
- T3 S7 seam: rebase settings onto weather, wire config → weather, full suite — inline — done, 517c894

## Log

- L1 (2026-11-27) "se quiere agregar un weather indicator en la barra, la idea es saber como lo hace qs -c ii, tambien tal vez empezar una pantalla de configuracion como lo hace tambien qs -c ii, habria que actualizar el artifact"
- L2 (2026-11-27) Artboards Weather.dc.html and Settings.dc.html added to the Zehll Bar Design artifact. User: "se ve bien el diseño, puedes trabajar en paralelo con git worktree? la idea es que apunten al mismo target directory asi no se sobresatura mi cpu, coordinar los tiempos de espera para que cada agente espera y test"
- L3 Route: T1 and T2 are independent units with disjoint new modules (several files each), launched together in separate worktrees (Writer trigger a). Both edit `src/main.rs`; the parent resolves that at T3.
- L4 T1 (writer A): weather.rs, pill after the agent indicator, popover like the media one, docs/weather.md. RED 7/9 failing on stubs, GREEN 9/9; `cargo test` 246/246. Hover left for T3.
- L5 T2 (writer B): config.rs (serde_json Value, atomic save, unknown keys kept, mtime reload on the 1 s Tick), settings.rs window toggled by `zehll:settingsToggle` and the side panel gear, docs/settings.md. RED 6/8 failing on stubs, GREEN; `cargo test` 246/246. Both builds shared `CARGO_TARGET_DIR=/home/sergio/code/zehll/target`; cargo's build-directory lock serialized them.
- L6 T3: rebased feat/settings onto feat/weather (conflicts only in close batches of main.rs, both sides kept). weather::Settings removed in favor of config::WeatherConfig (+ `interval()`); `needs_refetch` decides refetch on city change or enable; `Message::Weather` carries its city so late replies for an old city are dropped; hover opens via `HoverWeather` with a 400 ms reopen guard; settings window closes the weather popover. RED (compile) then GREEN `cargo test` 256/256; clippy only the 2 old warnings (notifications.rs:65, tray.rs:168). NOT tested live: no surface was launched.
- L7 (2026-12-26) Rebased both branches onto main after #62 and #63 (conflicts: the bar's center group, kept #62's layout plus the weather pill; the README feature list, kept both lines). `cargo test`: feat/weather 247/247, feat/settings 257/257; clippy only the 2 old warnings. Live: the pill shows icon and temperature on the bar. NOT tested live: weather popover, settings window.
