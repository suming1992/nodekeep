let globeReady

window.nodekeepLoadGlobe = () => {
  globeReady ??= import('./globe/globe.js')
    .then(async (globe) => {
      await globe.default()
      return globe
    })
    .catch((error) => {
      globeReady = undefined
      throw error
    })
  return globeReady
}

try {
  const { default: init } = await import('./pkg/samples.js')
  await init()
} catch (error) {
  document.getElementById('app').textContent = 'Rust prototypes could not start. Reload to retry.'
  console.error(error)
}
