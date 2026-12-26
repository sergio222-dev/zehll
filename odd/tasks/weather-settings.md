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

- T1 S1–S4 weather service, pill, popover, docs — delegated (parallel unit A, worktree `zehll-worktrees/weather`) — pending
- T2 S5–S6 config module and settings window, docs — delegated (parallel unit B, worktree `zehll-worktrees/settings`) — pending
- T3 S7 seam: rebase settings onto weather, wire config → weather, full suite — inline — pending

## Log

- L1 (2026-11-27) "se quiere agregar un weather indicator en la barra, la idea es saber como lo hace qs -c ii, tambien tal vez empezar una pantalla de configuracion como lo hace tambien qs -c ii, habria que actualizar el artifact"
- L2 (2026-11-27) Artboards Weather.dc.html and Settings.dc.html added to the Zehll Bar Design artifact. User: "se ve bien el diseño, puedes trabajar en paralelo con git worktree? la idea es que apunten al mismo target directory asi no se sobresatura mi cpu, coordinar los tiempos de espera para que cada agente espera y test"
- L3 Route: T1 and T2 are independent units with disjoint new modules (several files each), launched together in separate worktrees (Writer trigger a). Both edit `src/main.rs`; the parent resolves that at T3.
