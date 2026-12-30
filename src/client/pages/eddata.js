import { useState, useEffect, useCallback } from 'react'
import Layout from 'components/layout'
import Panel from 'components/panel'
import { useSocket, sendEvent } from 'lib/socket'
import notification from 'lib/notification'

const MINING_MINERALS = [
  'platinum', 'monazite', 'tritium', 'musgravite', 'alexandrite',
  'painite', 'benitoite', 'rhodplumsite', 'serendibite', 'lowtemperaturediamond'
]

const NEAREST_SERVICES = [
  { id: 'material-trader', label: 'Material Trader' },
  { id: 'technology-broker', label: 'Tech Broker' },
  { id: 'interstellar-factors', label: 'Interstellar Factors' },
  { id: 'black-market', label: 'Black Market' },
  { id: 'universal-cartographics', label: 'Cartographics' },
  { id: 'vista-genomics', label: 'Vista Genomics' },
  { id: 'pioneer-supplies', label: 'Pioneer Supplies' },
  { id: 'bartender', label: 'Bartender' },
  { id: 'shipyard', label: 'Shipyard' },
  { id: 'outfitting', label: 'Outfitting' },
  { id: 'engineer', label: 'Engineer' },
  { id: 'search-and-rescue', label: 'Search & Rescue' },
  { id: 'apex-interstellar', label: 'Apex' },
  { id: 'frontline-solutions', label: 'Frontline' },
  { id: 'contacts', label: 'Contacts' },
  { id: 'refuel', label: 'Refuel' },
  { id: 'repair', label: 'Repair' }
]

const COLONISATION_COMMODITIES = [
  { slug: 'steel', label: 'Steel' },
  { slug: 'titanium', label: 'Titanium' },
  { slug: 'aluminium', label: 'Aluminium' },
  { slug: 'cmmcomposite', label: 'CMM Composite' },
  { slug: 'liquidoxygen', label: 'Liquid Oxygen' },
  { slug: 'insulatingmembrane', label: 'Insulating Membrane' },
  { slug: 'ceramiccomposites', label: 'Ceramic Composites' },
  { slug: 'polymers', label: 'Polymers' }
]

const PAD_LABELS = { 1: 'S', 2: 'M', 3: 'L' }

function copySystem (name) {
  if (!name) return
  if (typeof navigator !== 'undefined' && navigator.clipboard) {
    navigator.clipboard.writeText(name).then(() => {
      notification(`Copied system: ${name}`)
    }).catch(() => {})
  }
}

function fmtNum (val) {
  const n = Number(val)
  return Number.isFinite(n) ? n.toLocaleString('en-US') : '—'
}

export default function EdDataLivePage () {
  const { connected, active, ready } = useSocket()
  const [tab, setTab] = useState('trade')
  const [currentSystem, setCurrentSystem] = useState('')
  const [currentRegion, setCurrentRegion] = useState('')
  const [cargoItems, setCargoItems] = useState([])
  const [loading, setLoading] = useState(false)

  // Trade state
  const [sellCommodity, setSellCommodity] = useState('platinum')
  const [sellMaxDist, setSellMaxDist] = useState(100)
  const [minPad, setMinPad] = useState(2)
  const [includeCarriers, setIncludeCarriers] = useState(false)
  const [sellResults, setSellResults] = useState([])
  const [loopResults, setLoopResults] = useState([])

  // Mining state
  const [mineral, setMineral] = useState('platinum')
  const [miningMaxDist, setMiningMaxDist] = useState(100)
  const [miningSellDist, setMiningSellDist] = useState(150)
  const [miningData, setMiningData] = useState(null)

  // Nearest state
  const [service, setService] = useState('material-trader')
  const [nearestResults, setNearestResults] = useState([])

  // Colonisation state
  const [colonisation, setColonisation] = useState(null)
  const [colCommodity, setColCommodity] = useState('steel')
  const [colSupplyResults, setColSupplyResults] = useState([])

  // Session state
  const [sessionStats, setSessionStats] = useState(null)

  useEffect(() => {
    if (!connected) return
    sendEvent('getSystem', {}).then(sys => {
      if (sys?.name && sys.name !== 'Unknown') setCurrentSystem(sys.name)
      if (sys?.region) setCurrentRegion(sys.region)
    }).catch(() => {})

    sendEvent('getShipStatus', {}).then(ship => {
      const inv = ship?.cargo?.inventory
      if (Array.isArray(inv)) {
        const items = inv.filter(i => i?.count > 0)
        setCargoItems(items)
        if (items.length > 0 && items[0].name) {
          setSellCommodity(items[0].name.toLowerCase().replace(/\s+/g, ''))
        }
      }
    }).catch(() => {})

    sendEvent('getColonisation', {}).then(setColonisation).catch(() => {})
    sendEvent('getSessionStats', {}).then(setSessionStats).catch(() => {})
  }, [connected])

  const searchSell = useCallback(async (overrideCommodity) => {
    const target = (overrideCommodity || sellCommodity || 'platinum').trim().toLowerCase()
    setLoading(true)
    try {
      const res = await sendEvent('eddataTradeSell', {
        system: currentSystem || undefined,
        commodity: target,
        maxDistance: Number(sellMaxDist) || 100,
        minLandingPadSize: Number(minPad) || 1,
        fleetCarriers: includeCarriers
      })
      setSellResults(Array.isArray(res?.results) ? res.results.slice(0, 15) : [])
    } finally {
      setLoading(false)
    }
  }, [currentSystem, sellCommodity, sellMaxDist, minPad, includeCarriers])

  const searchLoops = useCallback(async () => {
    setLoading(true)
    try {
      const res = await sendEvent('eddataTradeLoops', {
        system: currentSystem || undefined,
        maxDistance: Number(sellMaxDist) || 150,
        minLandingPadSize: Number(minPad) || 3,
        fleetCarriers: includeCarriers
      })
      setLoopResults(Array.isArray(res?.results?.loops) ? res.results.loops : (Array.isArray(res?.results) ? res.results : []))
    } finally {
      setLoading(false)
    }
  }, [currentSystem, sellMaxDist, minPad, includeCarriers])

  const searchMining = useCallback(async () => {
    setLoading(true)
    try {
      const res = await sendEvent('eddataMiningHotspots', {
        system: currentSystem || undefined,
        commodity: mineral,
        maxDistance: Number(miningMaxDist) || 100,
        maxSellDistance: Number(miningSellDist) || 150
      })
      setMiningData(res?.results || null)
    } finally {
      setLoading(false)
    }
  }, [currentSystem, mineral, miningMaxDist, miningSellDist])

  const searchNearest = useCallback(async (overrideService) => {
    const svc = overrideService || service
    setService(svc)
    setLoading(true)
    try {
      const res = await sendEvent('eddataNearestService', {
        system: currentSystem || undefined,
        service: svc,
        minLandingPadSize: Number(minPad) || 1
      })
      setNearestResults(Array.isArray(res?.results) ? res.results.slice(0, 15) : [])
    } finally {
      setLoading(false)
    }
  }, [currentSystem, service, minPad])

  const searchColonisationSupply = useCallback(async (overrideSlug) => {
    const slug = (overrideSlug || colCommodity || 'steel').trim().toLowerCase()
    setColCommodity(slug)
    setLoading(true)
    try {
      const res = await sendEvent('eddataTradeBuy', {
        system: currentSystem || undefined,
        commodity: slug,
        maxDistance: 150,
        minLandingPadSize: Number(minPad) || 3,
        fleetCarriers: includeCarriers
      })
      setColSupplyResults(Array.isArray(res?.results) ? res.results.slice(0, 15) : [])
    } finally {
      setLoading(false)
    }
  }, [currentSystem, colCommodity, minPad, includeCarriers])

  const refreshSession = useCallback(async () => {
    const stats = await sendEvent('getSessionStats', {})
    setSessionStats(stats)
  }, [])

  const subNav = [
    { name: 'Trade & Cargo', icon: 'cargo', active: tab === 'trade', onClick: () => setTab('trade') },
    { name: 'Mining', icon: 'planet-ringed', active: tab === 'mining', onClick: () => setTab('mining') },
    { name: 'Nearest', icon: 'route', active: tab === 'nearest', onClick: () => setTab('nearest') },
    { name: 'Colonisation', icon: 'station', active: tab === 'colonisation', onClick: () => setTab('colonisation') },
    { name: 'Session', icon: 'log', active: tab === 'session', onClick: () => { setTab('session'); refreshSession() } }
  ]

  const miningHotspots = Array.isArray(miningData?.results)
    ? miningData.results
    : (Array.isArray(miningData?.hotspots) ? miningData.hotspots : [])

  return (
    <Layout connected={connected} active={active} ready={ready}>
      <Panel layout='full-width' scrollable>
        <div style={{ padding: '0.5rem 1rem' }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: '0.75rem', marginBottom: '0.75rem' }}>
            <div>
              <h2 className='text-primary' style={{ margin: 0 }}>EDDATA LIVE TELEMETRY</h2>
              <p className='text-muted' style={{ margin: '0.2rem 0 0 0', fontSize: '0.95rem' }}>
                Origin: <strong className='text-info'>{currentSystem || 'Sol'}</strong>
                {currentRegion ? ` • ${currentRegion}` : ''}
                {' • '}Source: <code>api.eddata.app</code>
              </p>
            </div>
            <div className='button-group'>
              {subNav.map(item => (
                <button
                  key={item.name}
                  className={item.active ? 'button--active' : ''}
                  onClick={item.onClick}
                  style={{ fontSize: '1.1rem', padding: '0.4rem 1rem' }}
                >
                  {item.name}
                </button>
              ))}
            </div>
          </div>

          <hr />

          {tab === 'trade' && (
            <div>
              {cargoItems.length > 0 && (
                <div style={{ marginBottom: '1rem', padding: '0.6rem 0.8rem', border: '1px solid var(--color-primary-dark)' }}>
                  <div className='text-primary' style={{ marginBottom: '0.4rem', fontWeight: 'bold' }}>
                    CARGO AUTO-SELL (1-CLICK FROM SHIP HOLD)
                  </div>
                  <div style={{ display: 'flex', flexWrap: 'wrap', gap: '0.5rem' }}>
                    {cargoItems.map(item => {
                      const slug = (item.name || '').toLowerCase().replace(/\s+/g, '')
                      return (
                        <button
                          key={item.name}
                          onClick={() => { setSellCommodity(slug); searchSell(slug) }}
                        >
                          Sell {item.count}t {item.name}
                        </button>
                      )
                    })}
                  </div>
                </div>
              )}

              <div style={{ display: 'flex', gap: '0.75rem', flexWrap: 'wrap', alignItems: 'center', marginBottom: '1rem' }}>
                <label>
                  Commodity:{' '}
                  <input
                    type='text'
                    value={sellCommodity}
                    onChange={e => setSellCommodity(e.target.value)}
                    style={{ width: '11rem' }}
                  />
                </label>
                <label>
                  Max Ly:{' '}
                  <input
                    type='number'
                    value={sellMaxDist}
                    min={10}
                    max={500}
                    onChange={e => setSellMaxDist(e.target.value)}
                    style={{ width: '5rem' }}
                  />
                </label>
                <label>
                  Pad:{' '}
                  <select value={minPad} onChange={e => setMinPad(Number(e.target.value))}>
                    <option value={1}>S+</option>
                    <option value={2}>M+</option>
                    <option value={3}>L only</option>
                  </select>
                </label>
                <label>
                  <input
                    type='checkbox'
                    checked={includeCarriers}
                    onChange={e => setIncludeCarriers(e.target.checked)}
                  />{' '}
                  Carriers
                </label>
                <button onClick={() => searchSell()} disabled={loading}>
                  {loading ? 'Searching…' : 'Find Best Sell'}
                </button>
                <button onClick={searchLoops} disabled={loading}>
                  {loading ? 'Searching…' : 'Find A↔B Loops'}
                </button>
              </div>

              {sellResults.length > 0 && (
                <div style={{ marginBottom: '1.25rem' }}>
                  <h3 className='text-primary'>BEST SELL STATIONS ({sellCommodity.toUpperCase()})</h3>
                  <table className='table--animated' style={{ width: '100%' }}>
                    <thead>
                      <tr>
                        <th className='text-left'>Station</th>
                        <th className='text-left'>System</th>
                        <th className='text-right'>Dist</th>
                        <th className='text-center'>Pad</th>
                        <th className='text-right'>Sell Price</th>
                        <th className='text-right'>Demand</th>
                        <th className='text-left'>Powerplay</th>
                        <th className='text-right'>Copy</th>
                      </tr>
                    </thead>
                    <tbody>
                      {sellResults.map((row, idx) => (
                        <tr key={`${row.marketId}-${idx}`}>
                          <td>{row.stationName}</td>
                          <td className='text-info'>{row.systemName}</td>
                          <td className='text-right'>{row.distance ?? '—'} Ly</td>
                          <td className='text-center'>{PAD_LABELS[row.maxLandingPadSize] || '—'}</td>
                          <td className='text-right text-secondary'>{fmtNum(row.sellPrice)} CR</td>
                          <td className='text-right'>{fmtNum(row.demand)}</td>
                          <td className='text-muted'>{row.controllingPower ? `${row.controllingPower}${row.powerplayState ? ` (${row.powerplayState})` : ''}` : '—'}</td>
                          <td className='text-right'>
                            <button onClick={() => copySystem(row.systemName)}>Copy</button>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}

              {loopResults.length > 0 && (
                <div>
                  <h3 className='text-primary'>TOP A↔B TRADE LOOPS</h3>
                  <table className='table--animated' style={{ width: '100%' }}>
                    <thead>
                      <tr>
                        <th className='text-left'>Leg A → B</th>
                        <th className='text-left'>Leg B → A</th>
                        <th className='text-right'>Hop</th>
                        <th className='text-right'>Profit / T</th>
                        <th className='text-right'>Copy A</th>
                      </tr>
                    </thead>
                    <tbody>
                      {loopResults.map((loop, idx) => (
                        <tr key={idx}>
                          <td>
                            <strong className='text-info'>{loop.stationA?.systemName}</strong> ({loop.stationA?.stationName}) → <em>{loop.legAB?.commodityName}</em>
                          </td>
                          <td>
                            <strong className='text-info'>{loop.stationB?.systemName}</strong> ({loop.stationB?.stationName}) → <em>{loop.legBA?.commodityName}</em>
                          </td>
                          <td className='text-right'>{loop.hopDistance ?? '—'} Ly</td>
                          <td className='text-right text-secondary'>+{fmtNum(loop.totalProfitPerTon)} CR</td>
                          <td className='text-right'>
                            <button onClick={() => copySystem(loop.stationA?.systemName)}>Copy</button>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
          )}

          {tab === 'mining' && (
            <div>
              <div style={{ display: 'flex', gap: '0.75rem', flexWrap: 'wrap', alignItems: 'center', marginBottom: '1rem' }}>
                <label>
                  Mineral:{' '}
                  <select value={mineral} onChange={e => setMineral(e.target.value)}>
                    {MINING_MINERALS.map(m => (
                      <option key={m} value={m}>{m}</option>
                    ))}
                  </select>
                </label>
                <label>
                  Ring Max Ly:{' '}
                  <input type='number' value={miningMaxDist} min={10} max={500} onChange={e => setMiningMaxDist(e.target.value)} style={{ width: '5rem' }} />
                </label>
                <label>
                  Sell Max Ly:{' '}
                  <input type='number' value={miningSellDist} min={10} max={500} onChange={e => setMiningSellDist(e.target.value)} style={{ width: '5rem' }} />
                </label>
                <button onClick={searchMining} disabled={loading}>
                  {loading ? 'Searching…' : 'Search Hotspots'}
                </button>
              </div>

              {miningHotspots.length > 0 && (
                <div style={{ marginBottom: '1.25rem' }}>
                  <h3 className='text-primary'>NEAREST {mineral.toUpperCase()} HOTSPOTS</h3>
                  <table className='table--animated' style={{ width: '100%' }}>
                    <thead>
                      <tr>
                        <th className='text-left'>Ring / Body</th>
                        <th className='text-left'>System</th>
                        <th className='text-left'>Class / Reserve</th>
                        <th className='text-center'>Hotspots</th>
                        <th className='text-right'>Dist</th>
                        <th className='text-right'>Copy</th>
                      </tr>
                    </thead>
                    <tbody>
                      {miningHotspots.map((h, idx) => (
                        <tr key={`${h.ringName || h.bodyName}-${idx}`}>
                          <td>{h.ringName || h.bodyName}</td>
                          <td className='text-info'>{h.systemName}</td>
                          <td>{h.ringClass} • {h.reserveLevel || '—'}</td>
                          <td className='text-center text-secondary'>{h.hotspotCount ?? h.count ?? 1}×</td>
                          <td className='text-right'>{h.distance ?? '—'} Ly</td>
                          <td className='text-right'>
                            <button onClick={() => copySystem(h.systemName)}>Copy</button>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}

              {Array.isArray(miningData?.bestSell) && miningData.bestSell.length > 0 && (
                <div>
                  <h3 className='text-primary'>BEST SELL MARKETS</h3>
                  <table className='table--animated' style={{ width: '100%' }}>
                    <thead>
                      <tr>
                        <th className='text-left'>Station</th>
                        <th className='text-left'>System</th>
                        <th className='text-right'>Dist</th>
                        <th className='text-right'>Sell Price</th>
                        <th className='text-right'>Demand</th>
                        <th className='text-right'>Copy</th>
                      </tr>
                    </thead>
                    <tbody>
                      {miningData.bestSell.slice(0, 8).map((s, idx) => (
                        <tr key={`${s.marketId}-${idx}`}>
                          <td>{s.stationName}</td>
                          <td className='text-info'>{s.systemName}</td>
                          <td className='text-right'>{s.distance ?? '—'} Ly</td>
                          <td className='text-right text-secondary'>{fmtNum(s.sellPrice)} CR</td>
                          <td className='text-right'>{fmtNum(s.demand)}</td>
                          <td className='text-right'>
                            <button onClick={() => copySystem(s.systemName)}>Copy</button>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
          )}

          {tab === 'nearest' && (
            <div>
              <div style={{ display: 'flex', gap: '0.5rem', flexWrap: 'wrap', alignItems: 'center', marginBottom: '1rem' }}>
                <label style={{ marginRight: '0.5rem' }}>
                  Pad:{' '}
                  <select value={minPad} onChange={e => setMinPad(Number(e.target.value))}>
                    <option value={1}>S+</option>
                    <option value={2}>M+</option>
                    <option value={3}>L only</option>
                  </select>
                </label>
                {NEAREST_SERVICES.map(s => (
                  <button
                    key={s.id}
                    className={service === s.id ? 'button--active' : ''}
                    onClick={() => searchNearest(s.id)}
                    disabled={loading}
                  >
                    {s.label}
                  </button>
                ))}
              </div>

              {nearestResults.length > 0 && (
                <table className='table--animated' style={{ width: '100%' }}>
                  <thead>
                    <tr>
                      <th className='text-left'>Station</th>
                      <th className='text-left'>System</th>
                      <th className='text-left'>Type</th>
                      <th className='text-center'>Pad</th>
                      <th className='text-right'>Dist</th>
                      <th className='text-right'>Arrival</th>
                      <th className='text-right'>Copy</th>
                    </tr>
                  </thead>
                  <tbody>
                    {nearestResults.map((row, idx) => (
                      <tr key={`${row.marketId}-${idx}`}>
                        <td>{row.stationName}</td>
                        <td className='text-info'>{row.systemName}</td>
                        <td>{row.stationType || 'Station'}</td>
                        <td className='text-center'>{PAD_LABELS[row.maxLandingPadSize] || '—'}</td>
                        <td className='text-right text-secondary'>{row.distance ?? '—'} Ly</td>
                        <td className='text-right'>{row.distanceToArrival ? `${fmtNum(Math.round(row.distanceToArrival))} Ls` : '—'}</td>
                        <td className='text-right'>
                          <button onClick={() => copySystem(row.systemName)}>Copy</button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </div>
          )}

          {tab === 'colonisation' && (
            <div>
              {colonisation?.active && Array.isArray(colonisation.resources) && colonisation.resources.length > 0 && (
                <div style={{ marginBottom: '1rem', padding: '0.6rem 0.8rem', border: '1px solid var(--color-primary-dark)' }}>
                  <div className='text-primary' style={{ marginBottom: '0.4rem', fontWeight: 'bold' }}>
                    ACTIVE CONSTRUCTION DEPOT ({colonisation.progress != null ? `${Math.round(colonisation.progress * 100)}%` : 'In Progress'})
                  </div>
                  <div style={{ display: 'flex', flexWrap: 'wrap', gap: '0.5rem' }}>
                    {colonisation.resources.slice(0, 12).map(r => (
                      <button key={r.slug} onClick={() => searchColonisationSupply(r.slug)}>
                        {r.name}: {fmtNum(r.remaining)}t left
                      </button>
                    ))}
                  </div>
                </div>
              )}

              <div style={{ display: 'flex', gap: '0.5rem', flexWrap: 'wrap', alignItems: 'center', marginBottom: '1rem' }}>
                <span className='text-muted'>Quick Trailblazers Supply:</span>
                {COLONISATION_COMMODITIES.map(c => (
                  <button
                    key={c.slug}
                    className={colCommodity === c.slug ? 'button--active' : ''}
                    onClick={() => searchColonisationSupply(c.slug)}
                    disabled={loading}
                  >
                    {c.label}
                  </button>
                ))}
              </div>

              {colSupplyResults.length > 0 && (
                <div>
                  <h3 className='text-primary'>NEAREST SUPPLY — {colCommodity.toUpperCase()}</h3>
                  <table className='table--animated' style={{ width: '100%' }}>
                    <thead>
                      <tr>
                        <th className='text-left'>Station</th>
                        <th className='text-left'>System</th>
                        <th className='text-center'>Pad</th>
                        <th className='text-right'>Dist</th>
                        <th className='text-right'>Buy Price</th>
                        <th className='text-right'>Stock</th>
                        <th className='text-right'>Copy</th>
                      </tr>
                    </thead>
                    <tbody>
                      {colSupplyResults.map((row, idx) => (
                        <tr key={`${row.marketId}-${idx}`}>
                          <td>{row.stationName}</td>
                          <td className='text-info'>{row.systemName}</td>
                          <td className='text-center'>{PAD_LABELS[row.maxLandingPadSize] || '—'}</td>
                          <td className='text-right'>{row.distance ?? '—'} Ly</td>
                          <td className='text-right text-secondary'>{fmtNum(row.buyPrice)} CR</td>
                          <td className='text-right'>{fmtNum(row.stock)}</td>
                          <td className='text-right'>
                            <button onClick={() => copySystem(row.systemName)}>Copy</button>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
          )}

          {tab === 'session' && (
            <div>
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '0.75rem' }}>
                <h3 className='text-primary' style={{ margin: 0 }}>CURRENT FLIGHT SESSION TELEMETRY</h3>
                <button onClick={refreshSession}>Refresh</button>
              </div>
              {sessionStats && (
                <>
                  <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(170px, 1fr))', gap: '0.75rem', marginBottom: '1rem' }}>
                    <div style={{ padding: '0.75rem', border: '1px solid var(--color-primary-dark)' }}>
                      <div className='text-muted'>JUMPS</div>
                      <div className='text-info' style={{ fontSize: '1.8rem' }}>{fmtNum(sessionStats.jumps)}</div>
                    </div>
                    <div style={{ padding: '0.75rem', border: '1px solid var(--color-primary-dark)' }}>
                      <div className='text-muted'>DISTANCE TRAVELLED</div>
                      <div className='text-info' style={{ fontSize: '1.8rem' }}>{fmtNum(sessionStats.distanceLy)} Ly</div>
                    </div>
                    <div style={{ padding: '0.75rem', border: '1px solid var(--color-primary-dark)' }}>
                      <div className='text-muted'>BODIES SCANNED</div>
                      <div className='text-info' style={{ fontSize: '1.8rem' }}>{fmtNum(sessionStats.bodiesScanned)}</div>
                    </div>
                    <div style={{ padding: '0.75rem', border: '1px solid var(--color-primary-dark)' }}>
                      <div className='text-muted'>EXOBIOLOGY SCANS</div>
                      <div className='text-info' style={{ fontSize: '1.8rem' }}>{fmtNum(sessionStats.exobiologyScans)}</div>
                    </div>
                    <div style={{ padding: '0.75rem', border: '1px solid var(--color-primary-dark)' }}>
                      <div className='text-muted'>TRADE PROFIT</div>
                      <div className='text-secondary' style={{ fontSize: '1.5rem' }}>{fmtNum(sessionStats.tradeProfit)} CR</div>
                    </div>
                    <div style={{ padding: '0.75rem', border: '1px solid var(--color-primary-dark)' }}>
                      <div className='text-muted'>BOUNTIES CLAIMED</div>
                      <div className='text-secondary' style={{ fontSize: '1.5rem' }}>{fmtNum(sessionStats.bountiesClaimed)} CR</div>
                    </div>
                  </div>
                  {Array.isArray(sessionStats.highValueBodies) && sessionStats.highValueBodies.length > 0 && (
                    <div>
                      <h4 className='text-primary'>HIGH-VALUE BODIES DISCOVERED</h4>
                      <ul>
                        {sessionStats.highValueBodies.map((b, i) => (
                          <li key={i}>
                            <strong className='text-info'>{b.bodyName}</strong> — {b.planetClass}{b.terraformable ? ' (Terraformable)' : ''}
                          </li>
                        ))}
                      </ul>
                    </div>
                  )}
                </>
              )}
            </div>
          )}
        </div>
      </Panel>
    </Layout>
  )
}
