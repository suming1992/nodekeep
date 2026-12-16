import { notifyRequestError } from '@/helper/request-error'
import { activeBackend } from '@/store/setup'
import { watch } from 'vue'
import { can } from './backend'
import { configs, defaultConfig, fetchConfigs } from './config'
import { initConnections, stopConnections } from './connections'
import { fetchDaeRuntime } from './dae'
import { driver, type Driver, type Subscription } from './driver'
import { initLogs, stopLogs } from './logs'
import { initSatistic, stopSatistic } from './overview'
import {
  fetchProxies,
  proxyGroupList,
  proxyMap,
  proxyProviederList,
  resetLatencyTests,
  smartOrderMap,
  smartWeightsMap,
} from './proxies'
import { fetchRules, ruleProviderList, rules } from './rules'
import { captureSession, invalidateSession } from './session-guard'
import { backendProbe, probeActiveBackend } from './version'

const EVENT_DEBOUNCE = 400

let events: { close: () => void } | undefined
let refreshTimer: ReturnType<typeof setTimeout> | undefined
let sessionDriver: Driver | undefined
let proxyChanges: Subscription | undefined

const scheduleRefresh = () => {
  clearTimeout(refreshTimer)
  refreshTimer = setTimeout(() => {
    fetchProxies().catch(() => {})
    fetchRules().catch(() => {})
    fetchConfigs().catch(() => {})
  }, EVENT_DEBOUNCE)
}

const stopEvents = () => {
  clearTimeout(refreshTimer)
  refreshTimer = undefined
  events?.close()
  events = undefined
}

const initEvents = () => {
  stopEvents()

  const subscribe = driver().events?.subscribe

  if (!subscribe || !can('backendEvents')) return

  events = subscribe((kind) => {
    if (kind === 'generation.changed') scheduleRefresh()
  })
}

export const startBackendSession = async () => {
  invalidateSession()
  resetLatencyTests()
  const current = captureSession()
  stopConnections()
  stopLogs()
  stopSatistic()
  stopEvents()
  proxyChanges?.close()
  proxyChanges = undefined
  sessionDriver?.reset?.()
  sessionDriver = activeBackend.value ? driver() : undefined
  proxyGroupList.value = []
  proxyMap.value = {}
  proxyProviederList.value = []
  smartWeightsMap.value = {}
  smartOrderMap.value = {}
  configs.value = structuredClone(defaultConfig)
  rules.value = []
  ruleProviderList.value = []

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
  if (activeBackend.value.type !== 'singbox' || can('modeSwitch'))
    fetchConfigs().catch(reportFailure)
  fetchRules().catch(reportFailure)
  if (can('connectionStream')) initConnections()
  if (can('logStream')) initLogs()
  if (can('trafficStream')) initSatistic()
  initEvents()

  if (activeBackend.value.type === 'dae') {
    fetchDaeRuntime().catch(() => {})
  }
}

// Match the driver's synchronous teardown even when A → B → A happens in one tick.
watch(activeBackend, startBackendSession, { immediate: true, flush: 'sync' })
