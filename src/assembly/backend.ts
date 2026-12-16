import { displayAllFeatures } from '@/store/settings'
import { activeBackend } from '@/store/setup'
import { computed, ref } from 'vue'
import { daeCapabilities } from './capabilities'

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

const isNonMihomoCore = computed(
  () => core.value === Core.Honk && activeBackend.value?.type === 'clash',
)

const isForkCoreOverride = computed(() => isNonMihomoCore.value && displayAllFeatures.value)

export const showDisplayAllFeatures = computed(() => !!activeBackend.value && isNonMihomoCore.value)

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

const clashCaps = computed<Caps>(() => {
  const mihomo = core.value === Core.Mihomo
  const singbox = core.value === Core.Singbox
  const honk = core.value === Core.Honk
  const mihomoOrForkCore = mihomo || isForkCoreOverride.value

  return {
    coreUpgrade: mihomoOrForkCore,
    coreRestart: mihomoOrForkCore,
    // /upgrade/ui 下载目标（external-ui-url）无法核实：任何内核都不开放面板升级
    dashboardUpgrade: false,
    // 面板自身版本查询（只查自有源，禁查规则另由 UPDATE 控制）沿用原能力范围
    dashboardUpdateCheck: mihomoOrForkCore,
    reloadConfigs: mihomoOrForkCore,
    updateConfigs: mihomoOrForkCore,
    updateGeoDatabase: mihomoOrForkCore,
    syncSettings: mihomoOrForkCore,
    independentLatency: mihomoOrForkCore,
    coreUpdateCheck: mihomo,
    configPatch: mihomo,
    modeSwitch: mihomo || singbox,
    defaultModes: mihomo,

    traceLogLevel: honk || singbox,
    silentLogLevel: mihomo || singbox,

    runtimeStats: honk,
    trafficStream: true,
    connectionStream: true,
    logStream: true,

    latencyTest: true,
    proxyProviderUpdate: mihomo || honk,
    proxyProviderHealthCheck: mihomo || honk,
    ruleProviders: mihomo || honk,
    rulesPage: !singbox || clashRulesAvailable.value === true,
    ruleToggle: mihomo || honk,
    connectionBlock: mihomo || honk,
    flushDNSCache: mihomo || honk,
    flushFakeIP: mihomo || honk,
    dnsQuery: mihomo || honk,
    connectionsClose: true,
    customTestUrl: true,
    nodeLatencyTest: true,
  }
})

const daeCaps = computed<Caps>(() => {
  const resources = daeCapabilities.value?.resources
  const settingFields = resources?.runtime_settings?.fields ?? []

  return {
    rulesPage: true,
    reloadConfigs: resources?.reload?.available === true,
    updateGeoDatabase: resources?.geodata?.can_update === true,

    traceLogLevel: resources?.logs?.levels?.includes('trace') === true,

    runtimeStats: resources?.runtime_outbounds?.available === true,
    trafficStream: true,
    connectionStream: true,
    logStream: true,

    latencyTest: resources?.probes?.available === true,
    proxyProviderUpdate: resources?.providers?.can_refresh === true,
    flushDNSCache: resources?.dns_cache?.flush === true,
    dnsQuery: resources?.dns_query?.available === true,
    connectionsClose: resources?.connections?.can_close === true,
    connectionsFilterClose: resources?.connections?.can_close === true,
    metricsHistory:
      resources?.traffic_history?.available === true ||
      resources?.memory_history?.available === true,
    backendEvents: resources?.events?.available === true,
    flows: resources?.flows?.available === true,
    dnsCache: resources?.dns_cache?.read === true,
    dnsLog: resources?.dns_log?.available === true,
    dnsRules: resources?.dns_rules?.available === true,
    routingTrace: resources?.routing_trace?.available === true,
    datapath: resources?.datapath?.available === true,
    runtimeSettings: resources?.runtime_settings?.available === true,
    geodataSettings:
      resources?.geodata?.configurable_sources === true && settingFields.includes('geodata'),
    configSources: resources?.config?.available === true,
    configEdit: resources?.config?.writable === true,
    configCreate: resources?.config?.writable === true && resources?.config?.create === true,
    entryManage: resources?.nodes?.can_manage === true || resources?.providers?.can_manage === true,
    groupConfigPatch: resources?.groups?.config_patch === true,
    lifecycleControl:
      resources?.suspend?.available === true && resources?.resume?.available === true,
  }
})

const singboxCaps: Caps = {
  latencyTest: true,
  nodeLatencyTest: true,
  trafficStream: true,
  connectionStream: true,
  connectionsClose: true,
  logStream: true,
  traceLogLevel: true,
}

const soft = computed<Caps>(() => {
  switch (activeBackend.value?.type) {
    case 'dae':
      return daeCaps.value
    case 'clash':
      return clashCaps.value
    case 'singbox':
      return singboxCaps
    default:
      return {}
  }
})

export const can = (cap: Cap): boolean => {
  if (!activeBackend.value) return false

  return soft.value[cap] === true
}
