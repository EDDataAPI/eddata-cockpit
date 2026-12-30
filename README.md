<div align="center">
  <img src=".github/assets/social-banner.png" alt="EDData Cockpit Banner" width="100%" />

  # EDData Cockpit

  **Pure-Rust Elite Dangerous Companion App & Second-Screen HUD powered by [EDData.app](https://eddata.app)**

  [![CI/CD](https://github.com/EDDataAPI/eddata-cockpit/actions/workflows/ci.yml/badge.svg)](https://github.com/EDDataAPI/eddata-cockpit/actions/workflows/ci.yml)
  [![Release](https://github.com/EDDataAPI/eddata-cockpit/actions/workflows/release.yml/badge.svg)](https://github.com/EDDataAPI/eddata-cockpit/actions/workflows/release.yml)
  [![GitHub Release](https://img.shields.io/github/v/release/EDDataAPI/eddata-cockpit?include_prereleases&label=Version&color=ff7100&logo=github)](https://github.com/EDDataAPI/eddata-cockpit/releases/latest)
  [![License](https://img.shields.io/badge/License-ISC-blue.svg)](LICENSE.md)
  [![Support](https://img.shields.io/badge/Support-donate.goover.dev-ff69b4?logo=ko-fi&logoColor=white)](https://donate.goover.dev)
</div>

## Overview

**EDData Cockpit** is a free, open-source, **Pure-Rust (Tauri v2)** companion app and second-screen HUD for **Elite Dangerous**. I maintain it as part of the [EDData Ecosystem](https://eddata.app) alongside:
- **[eddata-api](https://github.com/EDDataAPI/eddata-api)** — Open REST API v2 & OpenAPI 3.1 (`https://api.eddata.app`)
- **[eddata-www](https://github.com/EDDataAPI/eddata-www)** — Live Web Interface (`https://eddata.app`)
- **[eddata-discord](https://github.com/EDDataAPI/eddata-discord)** — Official Discord Bot with Frontier CAPI, Mining & HUD Charts
- **[eddata-collector](https://github.com/EDDataAPI/eddata-collector)** — Real-time EDDN Ingestion Engine

## Features
- **100 % Pure-Rust Native Backend (`src-tauri/`)** — zero Node.js runtime or packaged `Service.exe`; instant startup (< 0.3s) and tiny memory footprint
- **Embedded HTTP + WebSocket Server (`axum` + `tower-http`)** with strict localhost Origin validation (CSWSH protection) and LAN second-screen / tablet support (`local-ip-address`)
- **Real-Time Journal & Game State Watcher (`notify`)** — streams `Journal.*.log`, `Status.json`, `Cargo.json`, `NavRoute.json`, and `ShipLocker.json` live
- **Integrated [`api.eddata.app/v2`](https://api.eddata.app) + EDSM Lookup (`reqwest` + `moka` bounded LRU cache)**
- **Native Windows SAPI Text-to-Speech (`tts`)** for jump, docking, cargo, and ship state alerts
- **System Tray Controls** (*Show*, *Toggle Always on Top*, *Open in Web Browser*, *Quit*) and external link routing to the Windows default browser

## Developer Quickstart

Requires **Node.js 26+** (for building the static Next.js HUD frontend) and **Rust (stable)**.

```bash
git clone https://github.com/EDDataAPI/eddata-cockpit.git
cd eddata-cockpit
npm install
npm run build
```

See [CHANGELOG.md](CHANGELOG.md) for release history and [CONTRIBUTORS.md](CONTRIBUTORS.md) for credits.

## License

Released under the [ISC License](LICENSE.md). Elite Dangerous is copyright Frontier Developments plc. This project is not affiliated with or endorsed by Frontier Developments.
