# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

English | [中文](CHANGELOG.zh-CN.md)

## [Unreleased]

### Fixed

- **MLight "Error" keeps blinking for the whole duration.** The firmware's `_BLINK` is a finite animation with an unpredictable length (roughly 2-10 s), so a 30 s manual override of `alert` went dark early — and re-sending `RED_BLINK` left a 2-3 s dark gap between bursts. The device actor now drives the blink itself: it starts with `RED_ON` and alternates `RED_OFF` / `RED_ON` every 500 ms for as long as the effect lasts.
- **MLight "Attention" is solid orange again.** The console describes `attention` as solid orange, but MLight mapped it to `YELLOW_BLINK`. On the 1005 firmware `_BLINK` is a finite animation (roughly ten seconds), so a manual override looked like it ended long before its 30 s (or whatever) duration. MLight now sends `YELLOW_ON` for `attention`; `alert` blinks on the host (see above).
- **The Bluetooth MLight models are named as such in the console.** Devices on a `ble:` link now show `MLight 1005 Bluetooth (3 LEDs)` / `MLight 1007 Bluetooth (single LED)` instead of the generic `MLight 3 LEDs` profile name, so it is obvious which product is connected.

### Added

- **MLight Bluetooth lights.** The new `MLight-1005-*` and `MLight-1007-*` lamps are discovered over BLE, driven with the same text-line commands as the USB models, and shown in the console like any other light. They use a private GATT service (`8f2d1007-…`, RX `8f2d2007-…`, TX `8f2d3007-…`) and require a one-time ownership check: after connecting, the service reads the lamp identity with `STATUS`, then claims it with `BLE_CLAIM_<token>` (falling back to `BLE_AUTH_<token>` when the lamp already belongs to this computer). The 32-hex token is generated once and stored in `mlight.bluetooth_token`; a lamp claimed by another computer must be reset by holding its Bluetooth key for 3 s before it can be claimed here. `MLight-1005-*` maps to `mlight-3led`, `MLight-1007-*` to `mlight-single`, and `ble:<address>` bindings are honoured in `devices`. Details: [`docs/MLight-ble-protocol.md`](docs/MLight-ble-protocol.md).

## [0.3.3] - 2026-12-08

Rolls up everything meant for `0.3.2` (that tag never produced a release — the macOS arm64 runner could not be acquired, so the publish job was skipped) plus one more fix in the console's polling loop.

### Fixed

- **A frozen window recovers when you reopen it.** On Linux the console's web view (WebKitGTK) can wedge while the service and the tray keep working — the tray still starts/stops the service and a browser on `127.0.0.1:6980` still shows live data — but the window stops updating. Closing the window only hid it, and *Open console* brought back that same dead frame. Reopening now destroys and recreates the window, so the page loads in a fresh web process and you always get a working view back.
- **Reload console.** A new tray item (`重新加载控制台`) recreates the console window on demand, without quitting the app.
- **No stale console after stopping the service.** The window is destroyed instead of being hidden with its stale page kept in memory, so the next start always opens a freshly loaded console.
- **Tray start/stop no longer freezes the window.** Stopping the service can wait up to 3 s for a graceful exit; that wait no longer happens on the UI thread.
- **The console can no longer hang on a stuck request.** `/api/v1/state` polling now aborts a request after 5 s, and it keeps a **single** request in flight: previously every hide/show of the window could start another parallel request, which doubled the store writes (and full-page re-renders) and — while a request was stuck — left one more never-settling fetch in WebKit's network process each time. The page recovers on its own once the service is back.
- **Fewer pointless re-renders.** An unchanged `304` response no longer notifies the whole UI every second, and the Lights page only runs its countdown timer while a manual override is actually active.
- Dialog overlays no longer use a full-screen `backdrop-filter`, which forced WebKit to repaint the whole page every frame under software rasterization.

If a window still freezes, the renderer is at fault: try `WEBKIT_DISABLE_DMABUF_RENDERER=1 AgentBeaconApp`, and `WEBKIT_DISABLE_COMPOSITING_MODE=1` if needed (see the development docs).

## [0.3.2] - 2026-12-08

Unpublished: the macOS arm64 runner could not be acquired, so no release was produced. Use `0.3.3`.

### Fixed

- **A frozen window recovers when you reopen it.** On Linux the console's web view (WebKitGTK) can wedge while the service and the tray keep working — the tray still starts/stops the service and a browser on `127.0.0.1:6980` still shows live data — but the window stops updating. Closing the window only hid it, and *Open console* brought back that same dead frame. Reopening now destroys and recreates the window, so the page loads in a fresh web process and you always get a working view back.
- **Reload console.** A new tray item (`重新加载控制台`) recreates the console window on demand, without quitting the app.
- **No stale console after stopping the service.** The window is destroyed instead of being hidden with its stale page kept in memory, so the next start always opens a freshly loaded console.
- **Tray start/stop no longer freezes the window.** Stopping the service can wait up to 3 s for a graceful exit; that wait no longer happens on the UI thread.
- **The console can no longer hang on one stuck request.** `GET /api/v1/state` polling now aborts a request after 5 s and retries with backoff instead of waiting forever on a request that never settles, so the page recovers by itself once the service is back.
- Dialog overlays no longer use a full-screen `backdrop-filter`, which forced WebKit to repaint the whole page every frame under software rasterization.

If a window still freezes, the renderer is at fault: try `WEBKIT_DISABLE_DMABUF_RENDERER=1 AgentBeaconApp`, and `WEBKIT_DISABLE_COMPOSITING_MODE=1` if needed (see the development docs).

## [0.3.1] - 2026-12-03

### Changed

- **Tighter console layout.** Card padding 20 → 12px, page rhythm 24 → 10px, list rows 8 → 6px, the sticky header 40 → 36px, and buttons / inputs / selects 36 → 28px. Font sizes are unchanged from `0.3.0`. Page heights at the new default window: dashboard 1082 → 976px, settings 1056 → 936px, lights 866 → 800px.
- **Smaller default console window.** It now opens at 1024×700 (was 1200×800) with an 840×560 minimum, because the content (`max-w-6xl`) never filled the old width.

### Fixed

- **Console scrolling no longer stutters under WebKit.** Three per-frame repaints are gone: the brand mark is a 96px bitmap instead of a 376 KB SVG with ~21k curve segments that WebKit re-rasterized on every header repaint (the favicon no longer pulls in that SVG either); the two background glows use precomputed `rgb()` colours instead of `oklch(… / α)`, which forced a per-pixel colour-space conversion in the software rasterizer; and the sticky header is a single 36px row, since its repaint cost grows linearly with the band height. Measured on WebKitGTK with software rasterization (1200×800 @2x): dashboard scrolling 47.2 → 59.0 fps, a 500-row session dialog 34.9 → 58.2 fps, and the most visible pointer-hover stalls dropped from 127 to 94ms. `Layout.jsx` records these numbers and the reason a "fixed header + independently scrolling content area" is not used here: without hardware compositing that layout scrolls at 11 fps.

## [0.3.0] - 2026-11-21

### Fixed

- Linux `.deb` packages now carry Debian-style versions for pre-releases (`0.3.0~rc.1` instead of `0.3.0-rc.1`). Debian treats the part after the hyphen as the package *revision*, so the old form sorted *after* the final release and `apt` would never upgrade a pre-release install to the stable one. Tauri's bundler writes the semver verbatim, so `scripts/package-linux-app.sh` re-tags the package after building (`dpkg-deb -R` / edit `control` / `dpkg-deb -b`) and names the artifact accordingly; AppImages keep the plain semver.
- Upgrading from `0.3.0-rc.1` now works with a plain `apt install ./AgentBeacon_0.3.0_linux.deb`: `0.3.0~rc.1 < 0.3.0`. Machines that still have a `0.2.0-rc.*` package need a one-off manual downgrade, because those were built with the old scheme: `sudo apt install --allow-downgrades ./AgentBeacon_0.2.0_linux.deb`.

## [0.3.0-rc.1] - 2026-11-21

### Fixed

- Linux `.deb` packages for pre-releases now carry a tilde in their version (`0.3.0~rc.1`) instead of `0.3.0-rc.1`. Debian parses the part after the hyphen as the package *revision*, which sorts after the final `0.3.0` — with `0.3.0-rc.1`, `apt` would consider the pre-release newer and never upgrade to the stable release. Tauri's bundler writes the semver verbatim, so `scripts/package-linux-app.sh` now re-tags the package after building (`dpkg-deb -R` / edit `control` / `dpkg-deb -b`) and names the artifact accordingly. AppImages keep the plain semver.
- Installations of `0.2.0-rc.*` were made with the old scheme and still sort above `0.2.0`; upgrading them needs a one-off manual downgrade: `sudo apt install --allow-downgrades ./AgentBeacon_0.2.0_linux.deb`.

## [0.2.0] - 2026-11-21

First stable release. It rolls up everything from `0.1.0-rc.1` and the `0.2.0-rc.*` previews; the
release-candidate entries below are kept for history.

### Added

- **Multiple lights.** Four global strategies (`routing.strategy`): `unified` (every light mirrors the global state), `auto_agent` (one light per agent), `manual_agent` (assign agents to lights by hand), and `auto_session` (spread the sessions of one agent across lights). Lights join and leave at runtime; assignments are sticky and are only rebalanced when a light comes online.
- **Priority-aware distribution.** A light's load is the vector `(errors, waiting, active, total)`, compared field by field, so a light that already shows an `error` stops taking new work. Lights coming online first spread sessions of the same class (`error` → `waiting` → `working`), then even out the count. Moving a session never changes a light's aggregate, so nothing flickers.
- **Desktop app.** Tauri shell with a tray menu (open console, start/stop service, lights off, autostart, quit), a splash window while the service starts, single-instance handling, and service supervision with restart and signal cleanup.
- **Agent integrations.** A console page listing every detected agent with one-click install/upgrade/uninstall, a first-launch prompt, and installers for Pi, OpenCode, DeepSeek Harness, Claude Code, Codex CLI, Qoder CLI, the Gemini CLI family (Gemini / Qwen Code / iFlow), Google Antigravity, Grok Build, CodeBuddy, WorkBuddy, GitHub Copilot, ZCode, and Hermes Agent. Installers merge into existing configuration, tag their entries, and remove only those on uninstall.
- **Device support.** AgentCore-Light (USB CDC, root-free Bluetooth SPP, BLE NUS), AgentCore-Halo (with a custom light table so `BUSY` is orange breathing), MLight (single / 3-LED), PromLight (BLE HID), and YH50 RGY. Bluetooth discovery reads the devices BlueZ already knows before falling back to advertising scans.
- **Battery model.** Voltage-evidence charging detection with a resting baseline, median-filtered voltage, and the vendor app's capacity rules; `≈` marks model-driven percentages and 100% needs a measured voltage.
- **Console.** Active sessions with in-memory history and a detail dialog, a hook-log dialog filterable by agent and keyword, manual light control with per-device or global scope, device renders (with a *show device images* switch), a hardware purchase page, and a "how it works" diagram.
- **Diagnostics and API.** `agent-beacon hook` (derives the state from agent hook payloads, always exits 0), the hook journal (`GET/DELETE /api/v1/hooks`), `Snapshot.revision` with ETag support on `GET /api/v1/state`, and `/api/v1/stream` for scripts.

### Changed

- Automatically installing integrations for newly detected agents is **on by default** (`integrations.auto_install`), and the first-launch prompt follows that value. Already-installed integrations are upgraded with the binary either way.
- The default session TTL is one hour instead of 15 minutes, so long builds, test suites, and installs no longer make the light go out mid-task.
- The console polls `/api/v1/state` (1 s, 5 s when hidden, `304` when unchanged) instead of holding an SSE connection.
- Each device actor runs on its own OS thread with a current-thread runtime, so blocking serial/BLE work cannot slow down the API, and SPP sends have a timeout.
- Device discovery runs in a dedicated scan worker; offline devices are dropped after a grace period, and automatic routing stops handing new sessions to a disconnected light.
- App data lives under the shared application data root (`net.quadhub.agent-beacon`), so the CLI, the service, and the desktop app share one config file.
- Charging state is derived from the voltage instead of the `CHG` pin, which is sticky on some firmware and stuck on others; `CHG` stays a diagnostic only.
- Manual override duration is remembered by the console locally.

### Fixed

- The desktop window really comes to the front and takes focus on Linux when *open console* is used from the tray (window requests are asynchronous there, so focus has to be requested one main-loop turn later).
- AgentCore lights are declared offline when they stop reporting: 20 s without a `STATUS:`/`CHG:` heartbeat, or a reader EOF, now marks the link dead instead of leaving the console on "connected".
- Lights that come online get the sessions that piled up on the single light that was connected spread across them.
- Session ids and report order from the Pi extension, so an active run no longer reports `idle` when extensions reload.

### Removed

- The mock device profile and `mock.enabled`, the `manual_override_default_secs` config field, and the hand-rolled charging heuristics.

## [0.2.0-rc.9] - 2026-11-21

### Fixed

- The desktop app now really raises its window and takes focus on Linux. `show`/`unminimize`/`set_focus` are asynchronous requests to the GTK main loop, and tao only sends the focus request when the window is already visible and not marked minimized — calling the three in one callback made `set_focus` see the old (hidden) state and drop the request. The window was mapped but never activated, so clicking “打开控制台” in the tray menu brought it back without focus (and sometimes behind other windows). Window presentation is now deferred by one main-loop turn, with one delayed retry on Linux because the WM reports the deiconified state asynchronously.
- The splash window is re-presented when it already exists, instead of silently returning: with the service stopped, “打开控制台” now brings the splash to the front.
- macOS and Windows are unaffected — their `show`/`set_focus` are synchronous native calls.

## [0.2.0-rc.8] - 2026-11-21

### Changed

- Auto routing (by Agent and by session) now spreads by importance, not just by count. A light's load is the vector `(errors, waiting, active units, total units)`, compared field by field, so a light that has already reported an `error` stops taking new work even if it is otherwise empty. A new session or agent therefore lands on the light that shows the least important thing, instead of hiding a `waiting` behind an `error` that is already on screen.
- When lights come online, routing first spreads units of the same class (`error` → `waiting` → `working`): while two connected lights differ by two or more units of that class, the least recently updated one moves from the busier light to the emptier one, then it stops. Two `error` sessions now get a light each instead of sharing one while the other lights only show `working`. Both strategies share this logic; `idle` units only take part in the later count balancing.

### Fixed

- Moving a unit never changes a light's aggregate state: the light a session leaves always keeps at least one unit of the same class, so no light drops or flickers while assignments are rebalanced.

## [0.2.0-rc.7] - 2026-11-21

### Fixed

- Auto routing rebalances when lights come online again: sessions that piled up on the single light that was connected are spread across the lights as soon as the others reconnect, instead of one light staying full while the others sit empty.
- By-session routing now spreads *running* sessions across lights first and only then evens out the count. Balancing by count alone kept moving `idle` sessions away, so two `working` sessions stayed on the same light while the other lights showed idle — it looked as if they were not being used. A light with two or more active sessions hands its least important one (lowest rank, least recently updated) to a light that has no active sessions at all; nothing moves while the difference is under two, so lights do not bounce.
- AgentCore lights are declared offline when they stop reporting: `20` s without a `STATUS:`/`CHG:` heartbeat marks the link dead, and a reader EOF/read error now flips `is_connected()` instead of leaving the console showing "connected" for a light that is already gone. MLight/YH50 keep using write failures and serial enumeration.

## [0.2.0-rc.6] - 2026-11-19

### Changed

- The default session TTL is now one hour instead of 15 minutes: agents running long bash steps (builds, test suites, installs) often report nothing for ten or more minutes, and the light used to go out mid-task. Events can still override it with `ttl_secs` (30–86400), and `stop`/`idle` reports end a session immediately.

## [0.2.0-rc.5] - 2026-11-19

### Changed

- Auto routing (by Agent / by session) no longer hands new sessions to a light that is currently disconnected; the 15-second grace window only keeps assignments that already exist, so a flapping light stops taking work and its sessions move to lights that are online.
- The console polls `/api/v1/state` instead of holding an SSE connection: one request per second (five when the tab is hidden), `If-None-Match`/`304` when nothing changed, exponential backoff on failure. This frees the browser's per-origin connection slots, so several tabs/windows no longer block other requests.

### Added

- `Snapshot.revision` and ETag support on `GET /api/v1/state` (`304 Not Modified` when unchanged).
- `/api/v1/stream` stays available for scripts and debugging, but the console no longer uses it.

## [0.2.0-rc.4] - 2026-11-19

### Added

- Hardware purchase page (`docs/hardware-purchase.md`) with the models the maintainers bought and tested, plus device renders in the README device tables and the console.
- "How it works" SVG diagram in both READMEs (SMIL animation, regenerated by `scripts/how-it-works-svg.py`).
- AgentCore-Halo custom light table: six `LC:` lines are sent on connect so `BUSY` shows orange breathing (`#FF6A00`) and `WAIT_CONFIRM` orange solid, instead of the firmware's yellowish `#FFD400`; `AGENT_BEACON_HALO_LC` overrides the table for on-device experiments.
- New `battery::BatteryModel` (crates/agent-beacon-lights): voltage-evidence charging detection with a resting baseline, median-filtered voltage, and a capacity/current charge model capped at 99%.

### Changed

- Charging state no longer trusts `CHG`: it is sticky-1 on some AgentCore-Light firmware and stuck-0 on some Halo firmware, so it is only shown as a diagnostic in the tooltip. Charging is derived from the voltage being pulled down or rising slightly for 20 s, and cleared 30 s after the reading returns to rest.
- Battery percentage uses the gauge/voltage rules from the vendor app: median of the last five voltage samples, hold the previous value while the window is unstable, `≈` for model-driven values, and 100% only from a measured voltage.
- The active effect uses an orange tone in the console; effect descriptions are orange breathing / solid orange.

### Removed

- The hand-rolled `ChargeTracker` / `PercentModel` charging heuristics.
- `docs/hardware-checklist.md` and its references (protocol docs keep the empirically verified behaviour).

### Fixed

- The dashboard no longer shows a non-ticking countdown on the manual-effect badge; the remaining time stays on the manual control page.
- The top navigation bar is opaque again, so page content no longer shows through when scrolling.

## [0.2.0-rc.3] - 2026-11-18

### Fixed

- Each device actor now runs on its own OS thread with a current-thread runtime, so blocking serial/BLE work (open, write timeouts, disconnect cleanup) no longer occupies the main Tokio runtime; one flaky device can no longer slow down API/SSE responses.
- Actor shutdown is cooperative: `abort` no longer blocks on driver I/O, and a panicking thread is still marked as finished.
- Direct SPP (RFCOMM) now has a 1-second send timeout so a peer that stops reading cannot wedge the device thread forever.

## [0.2.0-rc.2] - 2026-11-18

### Added

- AgentCore-Halo profile (`agentcore-halo`) sharing the AgentCore-Light text protocol and distinguished by product name; the console shows the device-reported name, firmware, and battery.
- Device renders on the dashboard cards, device list, and *supported models* dialog; non-square assets keep their aspect ratio and unknown profiles fall back to a generic icon.
- A *show device images* switch in Settings (on by default); turning it off uses the generic icon on cards, lists, and the supported models dialog.
- The active-sessions card now shows the latest 7 rows and adds an in-memory session history with a detail dialog.
- A hook-log dialog on the Settings service card, filterable by agent and keyword; entries show the agent event name and raw payload.
- Google Antigravity and Grok Build integrations. Antigravity gets a managed `agent-beacon` block in `~/.gemini/config/hooks.json` (tool events use matcher groups, other events use direct handlers); Grok Build gets a dedicated `~/.grok/hooks/agent-beacon.json` with Claude-style events.
- Brand logos for CodeBuddy, WorkBuddy, GitHub Copilot, Hermes, ZCode, and the other integrations.

### Changed

- Device discovery now runs in a dedicated scan worker; offline devices are removed after a 3-minute grace period, and Bluetooth devices appear only after connecting.
- Battery and charging changes are broadcast to the console immediately instead of waiting for the next poll.
- App data moved under the shared application data root; the bundle ID is now `net.quadhub.agent-beacon`.
- Manual override duration is remembered locally by the console instead of coming from global config (see *Removed*).

### Fixed

- Charging is derived from a sustained voltage rise instead of the `CHG` pin; battery percentage is computed from voltage, and `CHG` is only shown as a charging-input flag, never as "USB connected" or "charging".
- Event-log and recent-session dialogs keep a minimum height when content is short.
- *Manual light control* is a single card now: the success banner and standalone *restore* button are gone. The status area is a panel tinted with the override effect: it reads *no manual control* plus an automatic hint when idle, or the effect, countdown, and an *end manual control* button when one is active.
- The dashboard override notice now says *all/some devices manually controlled* depending on scope, and its colour follows the overridden effect.

### Removed

- The `manual_override_default_secs` config field: the console now remembers the last used duration locally, and the backend uses a fixed 60-second default when `duration_secs` is omitted; stale fields in old configs are ignored.
- The mock device concept: the `mock` profile, `mock.enabled` config, mock command log, dashboard/settings references, and hardware-free mock actor are gone. Devices now come only from real discovery.

## [0.2.0-rc.1] - 2026-11-10

### Added

- Integrations page in the web console: every detected agent with its install state, one-click install/upgrade/uninstall, and an *install automatically* switch.
- First-launch prompt that offers to connect detected-but-unconnected agents; dismissing or connecting records `integrations.onboarded` so it never shows twice.
- `GET /api/v1/integrations`, `POST /api/v1/integrations/settings`, `POST /api/v1/integrations/install-all`, and `POST /api/v1/integrations/{target}/{install|upgrade|uninstall}`.
- New config field `integrations.auto_install` to install detected agents automatically at startup.
- Claude Code, Codex CLI, Qoder CLI, and Gemini CLI family (Gemini / Qwen Code / iFlow) integrations, installable with `agent-beacon integrate install <target>`.
- CodeBuddy, WorkBuddy, GitHub Copilot, ZCode, and Hermes Agent integrations. CodeBuddy/WorkBuddy/GitHub Copilot write Claude-style `settings.json` hooks (GitHub Copilot uses camelCase event names), ZCode writes `{ "type": "process" }` entries into `~/.zcode/cli/config.json`, and Hermes Agent gets a managed plugin directory (`plugin.yaml` + python module) under `~/.hermes/plugins/agent-beacon/`.
- `agent-beacon hook` command that reads agent hook payloads from stdin or an argument, derives the state from the event name, and reports it. It always exits 0 so a stopped service never blocks the agent.
- Integration installers now merge into existing configuration: `settings.json` hooks and `config.toml` `notify` are tagged, preserved on upgrade, and removed on uninstall without touching user-defined entries.
- Hook diagnostics journal with `agent-beacon hooks`, `GET/DELETE /api/v1/hooks`, and `hook journal` service log entries.
- Device protocol reference for AgentCore-Light (USB CDC / Bluetooth SPP / BLE NUS), plus a standalone probe script `scripts/agentcore_probe.py` for exercising it without the service.
- Hardware control protocol reference for PromLight (BLE HID: `5E 5E` binary frames, READ/WRITE/LED commands, ACK and error codes, persistent parameters, battery via BLE Battery Service).

### Fixed

- AgentCore-Light device support (`agentcore-light` profile): text-line protocol with `HELLO` handshake, `IDLE`/`BUSY`/`SUCCESS`/`ERROR`/`WAIT_CONFIRM` states, `BRIGHTNESS_LEVEL` (percent ×3) and buzzer mapping, plus a background reader that drains the device's `STATUS`/`CHG` reports.
- AgentCore-Light discovery now reads the devices **BlueZ already knows** before falling back to advertising scans (every 10 s, no BLE discovery triggered): a light that is already connected stops advertising, so scanning alone can never find it — and skipping discovery also avoids tearing down existing LE links.
- New **root-free SPP (RFCOMM) transport** for AgentCore-Light: `spp:AA:BB:CC:DD:EE:FF[:channel]` opens an `AF_BLUETOOTH/BTPROTO_RFCOMM` socket directly, with no `/dev/rfcomm*` node and no root, as the fallback when BLE is unavailable.
- `devices[{ port: "ble:…" / "spp:…" }]` is now honoured as a link binding; these ports are never enumerated by the system, so such bindings were previously ignored. BLE is preferred over SPP.
- New diagnostics: `--example bt_links` (known devices, no scan) and `--example spp_probe` (SPP handshake).
- AgentCore-Light BLE (Nordic UART Service) transport: discovered by advertisement name, driven with the same text protocol, MTU-chunked writes with a write-with-response fallback, duplicate-notification filtering, and a background notification reader.
- `ble_scan` / `ble_status` diagnostics under `crates/agent-beacon-lights/examples`.
- Automatic AgentCore-Light detection over USB CDC (`4C4A:4155`; Espressif `303A` also needs a product-name keyword) and Bluetooth SPP (bluetooth serial ports are verified with a one-off `HELLO` handshake before an actor is attached).
- Pi integration no longer reports `idle` during an active run when extensions reload, and reports now carry the Pi session id and are sent in order (latest state wins).

## [0.1.0-rc.1] - 2026-11-04

### Added

- `agent-beacon` service with session registry, state aggregation, semantic light effects, HTTP API and SSE streaming.
- MLight single/3-LED and YH50-RGY-J USB status light support, including serial/libusb transports, device discovery and per-device actors.
- Mock device for hardware-free end-to-end validation, plus integration tests.
- Pi, OpenCode and DeepSeek Harness integrations with managed installation, migration and automatic upgrades.
- React web console for status, manual light control and service configuration.
- Tauri desktop app with splash screen, tray menu, launch-at-login and service supervision.
- Device capability metadata (brightness and buzzer) and feature badges in the UI.
- Chinese/English UI with system-language initialization and navbar language switching.
- Light/dark themes with system-following mode, persisted preferences and theme-aware status colors.
- Linux (deb/AppImage), macOS (arm64/x86_64 dmg) and Windows (NSIS, en-US/zh-CN MSI, portable zip) release packaging.
- GitHub Actions CI and tag-driven Release workflow with generated GitHub Release notes.
- Signed and notarized macOS release artifacts when signing secrets are configured.

### Changed

- MLight brightness changes now apply immediately and replay the current light state without an `OFF` flash.
- MLight default brightness is now 50%.
- Settings are auto-saved with a 500 ms debounce; explicit save/reload buttons were removed.
- The mock device switch was removed from Settings; mock remains available through `mock.enabled`.
- Dashboard aggregate state now uses a state-colored hero card with an icon and subtle tinted surface.
- Session status colors follow the configured effect mapping; runtime display uses humanized seconds/minutes/hours/days.
- Service information moved to Settings; PID and navbar version display were removed.
- Navigation label changed to “状态” / “Status” and the tagline to “Agent 状态灯” / “Agent status light”.
- Service and CLI logs, CLI help and command output are now English.
- The project license changed from MIT to Apache-2.0.
- Documentation was split into a product-focused README and a development guide, with English and Chinese versions.

### Fixed

- SSE long-lived connections no longer block Ctrl+C or graceful service shutdown.
- Windows CI checkout, MSYS path handling and desktop executable check order.
- Windows packaging now produces both `en-US` and `zh-CN` MSIs.
- Buzzer enablement now requires a warning confirmation dialog about loud sound and discomfort.
- Aggregate/session state color consistency and live service uptime rendering.

[0.2.0-rc.3]: https://github.com/zeaphoo/AgentBeacon/releases/tag/v0.2.0-rc.3
[0.2.0-rc.2]: https://github.com/zeaphoo/AgentBeacon/releases/tag/v0.2.0-rc.2
[0.2.0-rc.1]: https://github.com/zeaphoo/AgentBeacon/releases/tag/v0.2.0-rc.1
[0.1.0-rc.1]: https://github.com/zeaphoo/AgentBeacon/releases/tag/v0.1.0-rc.1
