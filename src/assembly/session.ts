import { notifyRequestError } from '@/helper/request-error'
import { activeBackend } from '@/store/setup'
import { watch } from 'vue'
import { can } from './backend'
import { initConnections, stopConnections } from './connections'
import { driver, type Driver, type Subscription } from './driver'
import { initLogs, stopLogs } from './logs'
import { initSatistic, stopSatistic } from './overview'
import { fetchProxies, proxyGroupList, proxyMap, resetLatencyTests } from './proxies'
import { captureSession, invalidateSession } from './session-guard'
import { backendProbe, probeActiveBackend } from './version'

let sessionDriver: Driver | undefined
let proxyChanges: Subscription | undefined

export const startBackendSession = async () => {
  invalidateSession()
  resetLatencyTests()
  const current = captureSession()
  stopConnections()
  stopLogs()
  stopSatistic()
  proxyChanges?.close()
  proxyChanges = undefined
  sessionDriver?.reset?.()
  sessionDriver = activeBackend.value ? driver() : undefined
  proxyGroupList.value = []
  proxyMap.value = {}

  await probeActiveBackend()
  if (!current() || !activeBackend.value || backendProbe.value?.status !== 'connected') return

  const reportFailure = (error: unknown) => {
    if (current()) notifyRequestError(error)
  }
  const refreshProxies = () => {
    if (current()) fetchProxies().catch(reportFailure)
  }
  proxyChanges = sessionDriver?.proxies.onChange?.(refreshProxies)
  refreshProxies()
  if (can('connectionStream')) initConnections()
  if (can('logStream')) initLogs()
  if (can('trafficStream')) initSatistic()
}

// Match the driver's synchronous teardown even when A → B → A happens in one tick.
watch(activeBackend, startBackendSession, { immediate: true, flush: 'sync' })
