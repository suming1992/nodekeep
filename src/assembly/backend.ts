import { activeBackend } from '@/store/setup'
import { ref } from 'vue'

export enum Core {
  Mihomo = 'mihomo',
  Singbox = 'singbox',
  Honk = 'honk',
  Dae = 'dae',
  Unknown = 'unknown',
}

export const core = ref<Core>(Core.Unknown)
export const clashRulesAvailable = ref<boolean>()

export const resetCore = () => {
  clashRulesAvailable.value = undefined
  core.value = Core.Unknown
}

export const showDisplayAllFeatures = ref(false)

export type Cap =
  | 'coreUpgrade'
  | 'coreRestart'
  | 'dashboardUpgrade'
  | 'dashboardUpdateCheck'
  | 'reloadConfigs'
  | 'updateConfigs'
  | 'updateGeoDatabase'
  | 'syncSettings'
  | 'independentLatency'
  | 'coreUpdateCheck'
  | 'configPatch'
  | 'modeSwitch'
  | 'defaultModes'
  | 'traceLogLevel'
  | 'silentLogLevel'
  | 'runtimeStats'
  | 'trafficStream'
  | 'connectionStream'
  | 'logStream'
  | 'latencyTest'
  | 'proxyProviderUpdate'
  | 'proxyProviderHealthCheck'
  | 'ruleProviders'
  | 'rulesPage'
  | 'ruleToggle'
  | 'connectionBlock'
  | 'flushDNSCache'
  | 'flushFakeIP'
  | 'dnsQuery'
  | 'connectionsClose'
  | 'connectionsFilterClose'
  | 'customTestUrl'
  | 'nodeLatencyTest'
  | 'metricsHistory'
  | 'backendEvents'
  | 'flows'
  | 'dnsCache'
  | 'dnsLog'
  | 'dnsRules'
  | 'routingTrace'
  | 'datapath'
  | 'runtimeSettings'
  | 'geodataSettings'
  | 'configSources'
  | 'configCreate'
  | 'configEdit'
  | 'entryManage'
  | 'groupConfigPatch'
  | 'lifecycleControl'

type Caps = Partial<Record<Cap, boolean>>

const singboxCaps: Caps = {
  latencyTest: true,
  nodeLatencyTest: true,
  trafficStream: true,
  connectionStream: true,
  connectionsClose: true,
  logStream: true,
  traceLogLevel: true,
}

export const can = (cap: Cap): boolean => {
  if (!activeBackend.value) return false

  return singboxCaps[cap] === true
}
