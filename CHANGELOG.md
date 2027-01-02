# Changelog

All notable changes to EDData Cockpit will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Security
- Updated devDependencies (`fs-extra`, `png-to-ico`, `eslint-plugin-promise`, `eslint-plugin-n`), refreshed transitive npm dependencies in `package-lock.json` (`npm audit` = 0 vulnerabilities), and updated Rust crates in `src-tauri/Cargo.lock`.
- Added `SECURITY.md` and updated `.github/dependabot.yml` to track `npm`, `cargo` (`/src-tauri`), and `github-actions` (replacing legacy `gomod`).
- Added npm `overrides` for `brace-expansion`, `css-what`, `domutils`, `glob`, `minimatch`, `parse5`, and `tar` to resolve all 39 Dependabot lockfile alerts (`npm audit` = 0 vulnerabilities).

### Fixed
- Fixed `checkUpdate` in `src-tauri/src/api.rs` to compare semantic versions (`latest > current`) instead of `tag != current`, preventing older GitHub releases from being shown as updates when running a newer local build.

### Fixed (2.2.1) — Hierarchical System Map Orbits & Official Header Logo
- Upgraded `build_system_map()` in `src-tauri/src/api.rs` to lay out moons and orbital stations **vertically underneath their parent planets** (using EDSM `parents` & `body.id`) and attach surface bases (`_planetaryBases`), fixing the flat single-row system map and making planets/labels crisp and readable.
- Replaced the legacy header wing glyph in `src/client/components/header.js` with the official **EDData Cockpit** logo (`/logo.png`).

### Added (2.2.0) — Opt-in EDDN Uploader, Colonisation Tracker & Flight Session Telemetry
- Added opt-in **EDDN Telemetry Uploader** (`src-tauri/src/eddn.rs`) with automatic private-field sanitization and Settings toggle (`getEddnStatus` / `setEddnEnabled`) with live sent/error counters.
- Added **Trailblazers Colonisation Shopping Tracker** (`getColonisation` / `eddataTradeBuy`) in the `EDData` tab: reads active `ColonisationConstructionDepot` journal requirements and provides 1-click supply searches for key construction materials (`Steel`, `Titanium`, `Aluminium`, `CMM Composite`, `Liquid Oxygen`, etc.).
- Added **Flight Session & Exploration Tracker** (`getSessionStats`) in the `EDData` tab tracking jumps, light-years travelled, bodies scanned, high-value discoveries (ELW/WW/AW/Terraformable), exobiology scans, trade profit, and bounties claimed.
- Fixed Mining Hotspots table field mapping (`results` / `hotspots` + `hotspotCount`) on `/eddata`.

### Added (2.1.0) — Live EDData HUD Tab, Second-Screen QR, Window State & Codex Regions
- Added **`EDData`** main HUD tab (`src/client/pages/eddata.js`) powered by cached Pure-Rust API proxy handlers (`eddataTradeSell`, `eddataTradeLoops`, `eddataMiningHotspots`, `eddataNearestService`):
  - **Trade & Cargo Auto-Sell:** 1-click best-sell buttons directly from your ship's live `Cargo.json` + A↔B Trade Loop Finder + 1-click Copy System.
  - **Mining Hotspots:** Live mineral hotspot search + best sell markets + Copy System.
  - **Nearest Services:** All 17 station services with pad filter + Copy System.
- Added **`Second Screen`** settings tab with live LAN URL, scannable QR code (`qrcode`), and GitHub Releases **Check for Updates** (`checkUpdate` handler).
- Added **`tauri-plugin-window-state`** to persist desktop window position and size across restarts.
- Added offline Galactic Codex Region lookup (`src-tauri/src/regions.rs`) exposed on `getSystem` (`region`).
- Cleaned up remaining legacy branding strings in `settings.js`.

### Fixed (2.0.1)
- Fixed clean-URL `.html` static file resolution in `src-tauri/src/server.rs` (mapping `/nav/map` → `client/nav/map.html`, `/ship/status` → `client/ship/status.html`, etc.) to prevent Next.js client-side hydration exceptions on route redirect.
- Fixed `TypeError: Cannot read properties of undefined (reading 'then')` in `src/client/lib/window.js` and `src/client/components/header.js` by making `isWindowFullScreen()` and `isWindowPinned()` async Promises and bridging native fullscreen/pin/browser actions to Tauri v2 (`window.__TAURI_INTERNALS__`).
- Fixed missing `label` field on stars/planets in `src-tauri/src/api.rs` (`build_system_map`) that caused a client-side exception when rendering `/nav/map`.
- Updated HUD header title to **EDDATA Cockpit** and removed unused `tower-http` dependency from `src-tauri/Cargo.toml`.

### Changed (2.0.0) — Pure-Rust Rewrite & Full Cleanup
- Rewrote the entire companion backend in **100 % Pure Rust** inside `src-tauri/` using proven crates only (`tauri`, `tokio`, `axum`, `tower-http`, `notify`, `reqwest`, `moka`, `tts`, `local-ip-address`, `chrono`, `dirs`, `regex`, `urlencoding`) — completely eliminating the legacy Node.js `EDData-Cockpit Service.exe` (`@yao-pkg/pkg`) and legacy Go WebView2 launcher (`src/app/`).
- Ported all 16 WebSocket handlers (`getCmdr`, `getCmdrStatus`, `getShipStatus`, `getSystem`, `getNavRoute`, `getMaterials`, `getInventory`, `getEngineers`, `getBlueprints`, `getLogEntries`, `getPreferences`, `setPreferences`, `getVoices`, `testVoice`, `hostInfo`, `getLoadingStatus`, `syncMessage`) plus live OS journal watching and native Windows SAPI TTS.
- Removed `src/app/`, `src/service/`, legacy `pkg`/`Go`/`NSIS` build scripts, and 16 obsolete npm dependencies from `package.json`.
- Created custom **EDData Cockpit** branding assets (`.github/assets/logo.png`, `.github/assets/social-banner.png`, and multi-size `src-tauri/icons/*`).

### Fixed (1.2.1)
- Replaced ESM-only `yargs/yargs` in `src/service/main.js` with Node.js built-in `node:util` `parseArgs`, fixing an immediate `@yao-pkg/pkg` startup crash (`MODULE_NOT_FOUND`) that caused Tauri to wait 12s and open a blank window.
- Prevented `EDData-Cockpit Service.exe` from exiting when no local Elite Dangerous journal directory exists yet.

### Added (1.2.0)
- Replaced the legacy Go launcher with a native **Tauri v2 (Rust)** Windows desktop shell (`src-tauri/`):
  - Native Windows WebView2 window (`1280×860`, resizable, dark theme) with **System Tray** icon and quick menu (*Show / Hide Cockpit*, *Open in Browser*, *Quit*).
  - Automatic free local port selection (starting at `3300`) and background launch of `EDData-Cockpit Service.exe` with `CREATE_NO_WINDOW`.
  - Wired `on_navigation` and `on_new_window` so external `http(s)://` links open cleanly in the Windows default browser (`rundll32 url.dll,FileProtocolHandler`).
  - Clean process-tree shutdown on `RunEvent::Exit` via `taskkill /PID <pid> /T /F` (`CREATE_NO_WINDOW`) so no orphaned service processes remain.
  - Native Windows NSIS installer target (`npm run build` / `npm run build:tauri`).

### Security (1.1.0)
- Hardened WebSocket `verifyClient` origin validation in `src/service/main.js` using strict `URL.hostname` checks (`localhost` / `127.0.0.1` / `[::1]`) to prevent Cross-Site WebSocket Hijacking (CSWSH).
- Wrapped WebSocket `JSON.parse` in `try/catch` to prevent malformed frames from crashing the local service.
- Hardened Go auto-updater (`src/app/updater.go`) with strict HTTPS GitHub domain validation, HTTP status & error checks before `runElevated`, and request timeouts.
- Sanitized export filename arguments and switched `taskkill` to `execFile` in `src/service/lib/say/platform/win32.js`.
- Upgraded `next` (`16.5.3`), `react` (`19.3.1`), `ws` (`8.18.3`), removed vulnerable/unused `axios`, `puppeteer`, and duplicate `say` package.

### Added (1.1.0)
- Integrated live [`api.eddata.app/v2`](https://api.eddata.app) system, station, and Powerplay telemetry in `src/service/lib/edsm.js` using native Node.js 26 `fetch` with EDSM fallback and `AbortSignal.timeout(10000)`.
- Replaced unbounded `global.CACHE.SYSTEMS` object with `lru-cache` (`max: 500`, `30 min` TTL).
- Added `CHANGELOG.md` and `CONTRIBUTORS.md`.

### Fixed (1.1.0)
- Fixed copy-paste bug in `src/service/lib/event-handlers/system.js` where `SystemSecurity` overwrote `currentLocation.government` instead of setting `currentLocation.security`.
- Fixed `TextToSpeech.getVoice()` in `src/service/lib/event-handlers/text-to-speech.js` (`(await this.getVoices())[0]`).
- Updated `.nvmrc` to Node.js `26` and upgraded GitHub Actions workflows to latest action major versions.

### Changed (1.1.0)
- Rebranded application, updater URLs (`EDDataAPI/eddata-cockpit`), `package.json`, `go.mod`, and `README.md` to **EDData Cockpit**.
- Removed stale/duplicate files (`service-test.log`, `.env-example`, `.eslintrc`, `.standardrc`, `src/client/pages/test/`).
