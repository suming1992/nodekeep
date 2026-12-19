import { isOptionalEndpointMissing } from '@/api/backend-binding'
import {
  blockConnectionByIdAPI,
  createClashWebSocket,
  deleteFixedProxyAPI,
  deleteStorageAPI,
  disconnectAllClashAPI,
  disconnectClashByIdAPI,
  fetchClashVersion,
  fetchHonkStatsAPI,
  fetchOptionalProxyProvidersAPI,
  fetchOptionalRuleProvidersAPI,
  fetchProxiesAPI,
  fetchProxyGroupLatencyAPI,
  fetchProxyLatencyAPI,
  fetchProxyProviderLatencyAPI,
  fetchRulesAPI,
  fetchSmartWeightsAPI,
  flushDNSCacheAPI,
  flushFakeIPAPI,
  flushSmartGroupWeightsAPI,
  getConfigsAPI,
  getStorageAPI,
  patchConfigsAPI,
  probeClashChannel,
  proxyProviderHealthCheckAPI,
  queryDNSAPI,
  reloadConfigsAPI,
  restartCoreAPI,
  selectProxyAPI,
  setStorageAPI,
  toggleRuleDisabledAPI,
  toggleRuleDisabledRefindAPI,
  updateConfigsAPI,
  updateGeoDataAPI,
  updateProxyProviderAPI,
  updateRuleProviderAPI,
  upgradeCoreAPI,
  upgradeUIAPI,
} from '@/api/clash'
import { proxyMap } from '@/assembly/proxies/state'
import { PROXY_TYPE } from '@/constant'
import type { ClashConnectionRawMessage, Connection, Log } from '@/types'
import { head } from 'lodash'
import { shallowRef, watch } from 'vue'
import type {
  ConnectionAccessor,
  ConnectionsPayload,
  Driver,
  MemorySample,
  Stream,
  TrafficSample,
} from './types'
import type { UdpIdleTracker } from './udp-idle'

const done = (request: Promise<unknown>): Promise<void> => request.then(() => undefined)

const asClash = (connection: Connection) => connection as ClashConnectionRawMessage

const getNetwork = (c: ClashConnectionRawMessage) => {
  const { destinationPort, sniffHost, network } = c.metadata

  if ((destinationPort === '443' || sniffHost) && network === 'udp') {
    return 'quic'
  }

  return network
}

const getHostname = (c: ClashConnectionRawMessage) =>
  c.metadata.host || c.metadata.sniffHost || c.metadata.destinationIP

const getFinalProxyType = (c: ClashConnectionRawMessage) =>
  proxyMap.value[head(c.chains) || '']?.type.toLowerCase()

const accessor: ConnectionAccessor = {
  chains: (connection) => asClash(connection).chains,
  download: (connection) => asClash(connection).download,
  upload: (connection) => asClash(connection).upload,
  start: (connection) => asClash(connection).start,
  rule: (connection) => {
    const clash = asClash(connection)

    return clash.rulePayload ? `${clash.rule}: ${clash.rulePayload}` : clash.rule
  },
  rulePayload: (connection) => asClash(connection).rulePayload,
  sourceIP: (connection) => asClash(connection).metadata.sourceIP,
  sourcePort: (connection) => asClash(connection).metadata.sourcePort,
  network: (connection) => getNetwork(asClash(connection)),
  networkType: (connection) => {
    const clash = asClash(connection)

    return `${clash.metadata.type} | ${getNetwork(clash)}`
  },
  hostname: (connection) => getHostname(asClash(connection)),
  host: (connection) => {
    const clash = asClash(connection)
    const host = getHostname(clash)

    if (host.includes(':')) {
      return `[${host}]:${clash.metadata.destinationPort}`
    }
    return `${host}:${clash.metadata.destinationPort}`
  },
  process: (connection) => {
    const { metadata } = asClash(connection)

    return metadata.process || metadata.processPath?.replace(/^.*[/\\](.*)$/, '$1') || '-'
  },
  destination: (connection) => {
    const clash = asClash(connection)

    if (getFinalProxyType(clash) === PROXY_TYPE.Direct && clash.metadata.remoteDestination) {
      return clash.metadata.remoteDestination
    }

    return clash.metadata.destinationIP || clash.metadata.host
  },
  inboundUser: (connection) => {
    const { metadata } = asClash(connection)

    return metadata.inboundUser || metadata.inboundName || metadata.inboundPort || '-'
  },
  sniffHost: (connection) => asClash(connection).metadata.sniffHost,
  remoteAddress: (connection) => asClash(connection).metadata.remoteDestination,
  isDirect: (connection) => getFinalProxyType(asClash(connection)) === PROXY_TYPE.Direct,
  smartBlock: (connection) => asClash(connection).metadata.smartBlock,
}

const subscribeConnections = (idle?: UdpIdleTracker): Stream<ConnectionsPayload> => {
  type Snapshot = {
    connections: ClashConnectionRawMessage[]
    downloadTotal: number
    uploadTotal: number
  }
  const observeIdle = (raw: Snapshot, first: boolean) => {
    if (!idle?.enabled()) return
    if (first || !Array.isArray(raw?.connections)) idle.reset()
    if (!Array.isArray(raw?.connections)) return

    const ids = new Set<string>()
    for (const connection of raw.connections) {
      const { id, metadata, start, upload, download } = connection
      if (metadata?.network !== 'udp' || ids.has(id)) {
        idle.forget(id)
      } else {
        idle.observe(id, start, upload, download)
      }
      ids.add(id)
    }
    idle.retain(ids)
    idle.check()
  }
  const ws = createClashWebSocket<Snapshot>('connections', undefined, observeIdle, () => undefined)
  const data = shallowRef<ConnectionsPayload>()
  let resetSpeed = false

  const unwatch = watch(ws.data, (raw) => {
    if (raw === undefined) {
      resetSpeed = true
      if (data.value) data.value = { connections: data.value.connections, resetSpeed }
      return
    }
    if (!raw) return

    data.value = {
      connections: raw.connections ?? [],
      downloadTotal: raw.downloadTotal,
      uploadTotal: raw.uploadTotal,
      resetSpeed,
    }
    resetSpeed = false
  })

  return {
    data,
    close: () => {
      unwatch()
      ws.close()
    },
  }
}

export const clashDriver: Driver = {
  type: 'clash',

  system: {
    probe: (backend, timeout, signal) => probeClashChannel(backend, timeout, signal),
    fetchVersion: () => fetchClashVersion(),
    upgradeCore: (channel) => done(upgradeCoreAPI(channel)),
    restartCore: () => done(restartCoreAPI()),
    upgradeUI: () => upgradeUIAPI(), // 恒拒绝，不发 /upgrade/ui
    getStorage: async () => (await getStorageAPI()).data,
    setStorage: (value) => done(setStorageAPI(value)),
    deleteStorage: () => done(deleteStorageAPI()),
  },

  metrics: {
    traffic: () =>
      createClashWebSocket<TrafficSample>('traffic', undefined, undefined, () => ({ down: 0, up: 0 })),
    memory: () => createClashWebSocket<MemorySample>('memory'),
    fetchRuntimeStats: async () => (await fetchHonkStatsAPI()).data,
  },

  proxies: {
    fetch: async () => {
      const [proxyRes, providers] = await Promise.all([
        fetchProxiesAPI(),
        fetchOptionalProxyProvidersAPI(),
      ])

      if (!proxyRes.data?.proxies || typeof proxyRes.data.proxies !== 'object') {
        throw new Error('Invalid Clash API proxies response')
      }

      return {
        proxies: proxyRes.data.proxies,
        providers: Object.values(providers).filter(
          (provider) => provider.name !== 'default' && provider.vehicleType !== 'Compatible',
        ),
      }
    },
    select: (group, name) => done(selectProxyAPI(group, name)),
    clearFixed: (group) => done(deleteFixedProxyAPI(group)),
    testNode: async (name, url, timeout) =>
      (await fetchProxyLatencyAPI(name, url, timeout)).data.delay,
    testProviderNode: async (provider, name, url, timeout) =>
      (await fetchProxyProviderLatencyAPI(provider, name, url, timeout)).data.delay,
    testGroup: async (group, url, timeout) =>
      (await fetchProxyGroupLatencyAPI(group, url, timeout)).data,
    updateProvider: (name) => done(updateProxyProviderAPI(name)),
    healthCheckProvider: (name) => done(proxyProviderHealthCheckAPI(name)),
    fetchSmartWeights: async () => (await fetchSmartWeightsAPI()).data.weights,
    flushSmartWeights: () => done(flushSmartGroupWeightsAPI()),
  },

  rules: {
    fetch: async (optional) => {
      const [ruleRes, providers] = await Promise.all([
        fetchRulesAPI().catch((error) => {
          if (optional && isOptionalEndpointMissing(error)) return undefined
          throw error
        }),
        fetchOptionalRuleProvidersAPI(),
      ])

      if (!ruleRes) return { available: false, rules: [], providers: [] }
      // sing-box Clash API can serialize an empty rule list as null.
      const rawRules = ruleRes.data?.rules
      const rules = optional && rawRules === null ? [] : rawRules
      if (!Array.isArray(rules)) {
        throw new Error('Invalid Clash API rules response')
      }

      return {
        rules: rules.map((rule) => {
          const proxy = typeof rule.proxy === 'string' ? rule.proxy : ''

          return {
            ...rule,
            proxy: proxy.startsWith('route(') && proxy.endsWith(')') ? proxy.slice(6, -1) : proxy,
          }
        }),
        providers: Object.values(providers),
      }
    },
    updateProvider: (name) => done(updateRuleProviderAPI(name)),
    toggleDisabled: async (rule, disabled) => {
      if (rule.uuid) {
        await toggleRuleDisabledRefindAPI(rule.uuid)
        return
      }

      await toggleRuleDisabledAPI({ [rule.index]: disabled })
    },
  },

  config: {
    fetch: async () => (await getConfigsAPI()).data,
    patch: (config) => done(patchConfigsAPI(config)),
    reload: () => done(reloadConfigsAPI()),
    load: (config, force) => done(updateConfigsAPI(config, force)),
    updateGeoData: () => done(updateGeoDataAPI()),
    flushFakeIP: () => done(flushFakeIPAPI()),
    flushDNSCache: () => done(flushDNSCacheAPI()),
    queryDNS: async (params) => (await queryDNSAPI(params)).data,
  },

  logs: {
    subscribe: (level, onBatch) => {
      const ws = createClashWebSocket<Log>('logs', { level })
      const unwatch = watch(
        ws.data,
        (data) => {
          if (data && typeof data.payload === 'string') onBatch([data])
        },
        { flush: 'sync' },
      )

      return {
        close: () => {
          unwatch()
          ws.close()
        },
      }
    },
  },

  connections: {
    accessor,
    subscribe: subscribeConnections,
    disconnect: (id) => done(disconnectClashByIdAPI(id)),
    disconnectAll: () => done(disconnectAllClashAPI()),
    block: (id) => done(blockConnectionByIdAPI(id)),
  },
}
