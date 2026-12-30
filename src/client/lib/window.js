function isTauriApp () {
  return typeof window !== 'undefined' && Boolean(window.__TAURI_INTERNALS__)
}

async function tauriInvoke (cmd, args = {}) {
  if (!isTauriApp()) return null
  try {
    return await window.__TAURI_INTERNALS__.invoke(cmd, args)
  } catch {
    return null
  }
}

function isWindowsApp () {
  return isTauriApp()
}

async function isWindowFullScreen () {
  if (typeof document === 'undefined') return false
  return Boolean(
    document.fullscreenElement ||
    document.mozFullScreenElement ||
    document.webkitFullscreenElement ||
    document.webkitCurrentFullScreenElement
  )
}

async function isWindowPinned () {
  return false
}

function openReleaseNotes () {
  const url = 'https://github.com/EDDataAPI/eddata-cockpit/releases'
  if (isTauriApp()) {
    tauriInvoke('open_external', { url })
    return
  }
  if (typeof window !== 'undefined') window.open(url, '_blank', 'noopener')
}

async function openTerminalInBrowser () {
  if (isTauriApp()) {
    const url = await tauriInvoke('get_service_url')
    if (url) {
      await tauriInvoke('open_external', { url })
    }
    return
  }
  if (typeof window !== 'undefined') window.open(`//${window.location.host}`, '_blank', 'noopener')
}

function appVersion () {
  return '2.0.1'
}

function newWindow () {
  if (typeof window !== 'undefined') {
    window.open(`//${window.location.host}`, '_blank', 'noopener')
  }
}

function closeWindow () {
  if (typeof window !== 'undefined') {
    window.close()
  }
}

async function checkForUpdate () {
  return null
}

function installUpdate () {
  openReleaseNotes()
}

async function toggleFullScreen () {
  if (isTauriApp()) {
    const result = await tauriInvoke('toggle_fullscreen')
    if (typeof result === 'boolean') return result
  }

  if (!document.fullscreenElement && !document.mozFullScreenElement && !document.webkitFullscreenElement && !document.webkitCurrentFullScreenElement) {
    if (document.documentElement.requestFullscreen) {
      document.documentElement.requestFullscreen()
    } else if (document.documentElement.mozRequestFullScreen) {
      document.documentElement.mozRequestFullScreen()
    } else if (document.documentElement.webkitRequestFullscreen) {
      document.documentElement.webkitRequestFullscreen()
    }
    return true
  } else {
    if (document.cancelFullScreen) {
      document.cancelFullScreen()
    } else if (document.mozCancelFullScreen) {
      document.mozCancelFullScreen()
    } else if (document.webkitCancelFullScreen) {
      document.webkitCancelFullScreen()
    } else if (document.webkitExitFullscreen) {
      document.webkitExitFullscreen()
    }
    return false
  }
}

async function togglePinWindow () {
  if (isTauriApp()) {
    const result = await tauriInvoke('toggle_always_on_top')
    if (typeof result === 'boolean') return result
  }
  return false
}

export {
  isWindowsApp,
  isWindowFullScreen,
  isWindowPinned,
  openReleaseNotes,
  openTerminalInBrowser,
  appVersion,
  newWindow,
  closeWindow,
  toggleFullScreen,
  togglePinWindow,
  checkForUpdate,
  installUpdate
}
