export const BETA_SERVICE_WORKER = 'nodekeep-beta-sw.js'

const getBetaRegistration = async () => {
  const scope = new URL('./', window.location.href)
  const script = new URL(BETA_SERVICE_WORKER, scope).href
  const candidate = await navigator.serviceWorker.getRegistration(scope.href)
  const registration = candidate?.scope === scope.href ? candidate : undefined
  const workers = [registration?.active, registration?.waiting, registration?.installing].filter(
    (worker) => worker != null,
  )
  const owned = workers.length > 0 && workers.every((worker) => worker.scriptURL === script)
  return { scope, script, registration, owned }
}

export const registerBetaServiceWorker = async () => {
  if (!navigator.serviceWorker) return
  const { scope, script, registration, owned } = await getBetaRegistration()
  if (!registration || owned) {
    await navigator.serviceWorker.register(script, { scope: scope.href })
  }
}

export const unregisterBetaServiceWorker = async () => {
  if (!navigator.serviceWorker) return
  const { registration, owned } = await getBetaRegistration()
  if (owned) await registration?.unregister()
}
