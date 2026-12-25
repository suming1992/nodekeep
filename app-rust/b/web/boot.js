const app = document.getElementById('app')
const recovery = document.getElementById('recovery')
const reload = document.getElementById('reload')
reload.href = location.href
reload.addEventListener('click', (event) => {
  event.preventDefault()
  location.reload()
})

function fail(phase) {
  app.hidden = true
  recovery.hidden = false
  recovery.dataset.failure = phase
  const chinese = document.documentElement.lang.startsWith('zh')
  document.getElementById('recovery-message').textContent =
    phase === 'load'
      ? chinese
        ? 'NodeKeep 加载失败。请重新加载或返回 Vue 版。'
        : 'NodeKeep could not load. Reload or return to the Vue version.'
      : chinese
        ? 'NodeKeep 运行异常。内存中的日志不保证恢复。请重新加载或返回 Vue 版。'
        : 'NodeKeep stopped working. In-memory logs may be lost. Reload or return to the Vue version.'
}

window.addEventListener('error', () => fail(app.hasAttribute('data-running') ? 'runtime' : 'load'))
window.addEventListener('unhandledrejection', () =>
  fail(app.hasAttribute('data-running') ? 'runtime' : 'load'),
)

try {
  const { default: init } = await import('./dashboard.js')
  await init()
  app.hidden = false
  recovery.hidden = true
  const root = document.documentElement
  if (window.isSecureContext && 'serviceWorker' in navigator) {
    try {
      const registration = await navigator.serviceWorker.register('./sw.js', {
        scope: './',
        updateViaCache: 'none',
      })
      if (registration.active) void registration.update().catch(() => {})
      root.dataset.offline = 'registered'
    } catch {
      root.dataset.offline = 'registration-failed'
    }
  } else {
    root.dataset.offline = 'unavailable'
  }
} catch {
  fail('load')
}
