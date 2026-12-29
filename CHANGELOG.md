# Changelog

All notable changes to EDData Cockpit will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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
