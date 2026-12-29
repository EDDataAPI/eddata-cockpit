<div align="center">
  # EDData Cockpit

  **Immersive Elite Dangerous Companion App & Second-Screen HUD powered by [EDData.app](https://eddata.app)**

  [![CI/CD](https://github.com/EDDataAPI/eddata-cockpit/actions/workflows/ci.yml/badge.svg)](https://github.com/EDDataAPI/eddata-cockpit/actions/workflows/ci.yml)
  [![GitHub Release](https://img.shields.io/github/v/release/EDDataAPI/eddata-cockpit?include_prereleases&label=Version&color=ff7100&logo=github)](https://github.com/EDDataAPI/eddata-cockpit/releases/latest)
  [![License](https://img.shields.io/badge/License-ISC-blue.svg)](LICENSE.md)
  [![Support](https://img.shields.io/badge/Support-donate.goover.dev-ff69b4?logo=ko-fi&logoColor=white)](https://donate.goover.dev)
</div>

## Overview

**EDData Cockpit** is a free, open-source companion app and second-screen interface for **Elite Dangerous**. I maintain it as part of the [EDData Ecosystem](https://eddata.app) alongside:
- **[eddata-api](https://github.com/EDDataAPI/eddata-api)** — Open REST API v2 & OpenAPI 3.1 (`https://api.eddata.app`)
- **[eddata-www](https://github.com/EDDataAPI/eddata-www)** — Live Web Interface (`https://eddata.app`)
- **[eddata-discord](https://github.com/EDDataAPI/eddata-discord)** — Official Discord Bot with Frontier CAPI & HUD Charts
- **[eddata-collector](https://github.com/EDDataAPI/eddata-collector)** — Real-time EDDN Ingestion Engine

You can run EDData Cockpit in a native Windows WebView2 window, on a second monitor, as a VR overlay, or remotely in a browser on a tablet or phone.

## Features
- **Native Windows Desktop App (Tauri v2 / Rust)** with WebView2 HUD, System Tray controls, external link routing, and clean process-tree shutdown
- Live Elite Dangerous Journal & `Status.json` streaming over local WebSocket (`127.0.0.1:3300`)
- Integrated [`api.eddata.app/v2`](https://api.eddata.app) star system, station, and Powerplay lookups with EDSM exploration fallback
- Interactive System Map, Navigation Route, Ship Status, Engineering Blueprints, Materials, and Text-to-Speech alerts
- Bounded `lru-cache` memory management and hardened localhost-only WebSocket security

## Developer Quickstart

Requires **Node.js 26+** and **Rust (stable)** (for building the native Tauri v2 Windows app & NSIS installer).

```bash
git clone https://github.com/EDDataAPI/eddata-cockpit.git
cd eddata-cockpit
npm install
cp .env.example .env
npm start
```

To build the native Tauri v2 Windows desktop app and NSIS installer:

```bash
npm run build
```

See [BUILD.md](BUILD.md) for Windows installer packaging instructions, [CHANGELOG.md](CHANGELOG.md) for release history, and [CONTRIBUTORS.md](CONTRIBUTORS.md) for credits.

## License

Released under the [ISC License](LICENSE.md). Elite Dangerous is copyright Frontier Developments plc. This project is not affiliated with or endorsed by Frontier Developments.
