const { UNKNOWN_VALUE } = require('../../shared/consts')
const retry = require('async-retry')

const EDSM_BASE_URL = 'https://www.edsm.net/'
const EDDATA_API_BASE_URL = (process.env.EDDATA_API_BASE_URL || 'https://api.eddata.app').replace(/\/+$/, '')
const REQUEST_TIMEOUT_MS = 10000

async function fetchJson (url) {
  const res = await fetch(url, {
    headers: { Accept: 'application/json', 'User-Agent': 'EDData-Cockpit/1.1.0' },
    signal: AbortSignal.timeout(REQUEST_TIMEOUT_MS)
  })
  if (res.status === 404) return null
  if (!res.ok) throw new Error(`HTTP ${res.status} for ${url}`)
  return res.json()
}

async function fetchEddataSystem (systemName) {
  try {
    const encoded = encodeURIComponent(systemName)
    const [sys, stations] = await Promise.all([
      fetchJson(`${EDDATA_API_BASE_URL}/v2/system/name/${encoded}`),
      fetchJson(`${EDDATA_API_BASE_URL}/v2/system/name/${encoded}/stations`).catch(() => [])
    ])
    if (!sys || !sys.systemName) return null
    return { sys, stations: Array.isArray(stations) ? stations : [] }
  } catch {
    return null
  }
}

class EDSM {
  static async bodies (systemName) {
    return await retry(async () => {
      const data = await fetchJson(`${EDSM_BASE_URL}api-system-v1/bodies?systemName=${encodeURIComponent(systemName)}`)
      return data?.bodies ?? []
    }, { retries: 3, minTimeout: 500 })
  }

  static async stations (systemName) {
    return await retry(async () => {
      const data = await fetchJson(`${EDSM_BASE_URL}api-system-v1/stations?systemName=${encodeURIComponent(systemName)}`)
      return data?.stations ?? []
    }, { retries: 3, minTimeout: 500 })
  }

  static async system (systemName) {
    const [eddataResult, edsmResult] = await Promise.all([
      fetchEddataSystem(systemName),
      retry(async () => {
        const encoded = encodeURIComponent(systemName)
        const [sys, bodies, stations] = await Promise.all([
          fetchJson(`${EDSM_BASE_URL}api-v1/system?systemName=${encoded}&showInformation=1&showCoordinates=1`),
          fetchJson(`${EDSM_BASE_URL}api-system-v1/bodies?systemName=${encoded}`),
          fetchJson(`${EDSM_BASE_URL}api-system-v1/stations?systemName=${encoded}`)
        ])
        return { sys, bodies, stations }
      }, { retries: 3, minTimeout: 500 }).catch(() => ({ sys: null, bodies: null, stations: null }))
    ])

    const edsmSys = edsmResult?.sys
    const eddataSys = eddataResult?.sys

    const position = eddataSys && eddataSys.systemX !== undefined && eddataSys.systemX !== null
      ? [Number(eddataSys.systemX), Number(eddataSys.systemY), Number(eddataSys.systemZ)]
      : (edsmSys?.coords ? [edsmSys.coords.x, edsmSys.coords.y, edsmSys.coords.z] : null)

    const edsmStations = edsmResult?.stations?.stations ?? []
    const eddataStations = (eddataResult?.stations || []).map(s => ({
      name: s.stationName,
      type: s.stationType,
      distanceToArrival: s.distanceToArrival,
      economy: s.primaryEconomy,
      secondEconomy: s.secondaryEconomy,
      marketId: s.marketId,
      maxLandingPadSize: s.maxLandingPadSize,
      carrierDockingAccess: s.carrierDockingAccess
    }))

    return {
      name: eddataSys?.systemName ?? edsmSys?.name ?? UNKNOWN_VALUE,
      address: eddataSys?.systemAddress ?? edsmSys?.address ?? UNKNOWN_VALUE,
      position,
      allegiance: edsmSys?.information?.allegiance ?? UNKNOWN_VALUE,
      government: edsmSys?.information?.government ?? UNKNOWN_VALUE,
      security: edsmSys?.information?.security ? `${edsmSys.information.security} Security` : UNKNOWN_VALUE,
      state: edsmSys?.information?.factionState ?? UNKNOWN_VALUE,
      powerplayState: eddataSys?.powerplayState ?? null,
      controllingPower: eddataSys?.controllingPower ?? null,
      economy: {
        primary: edsmSys?.information?.economy ?? UNKNOWN_VALUE,
        secondary: edsmSys?.information?.secondEconomy ?? UNKNOWN_VALUE
      },
      population: edsmSys?.information?.population ?? UNKNOWN_VALUE,
      faction: edsmSys?.information?.faction ?? UNKNOWN_VALUE,
      bodies: edsmResult?.bodies?.bodies ?? [],
      stations: edsmStations.length > 0 ? edsmStations : eddataStations
    }
  }
}

module.exports = EDSM
