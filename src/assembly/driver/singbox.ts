import {
  createSingboxClient,
  normalizeSingboxVersion,
  probeSingboxChannel,
} from '@/api/singbox/client'
import type { Connection as PbConnection } from '@/gen/daemon/started_service_pb'
import type { Config, Connection } from '@/types'
import {
  closeAllSingboxConnections,
  closeSingboxConnection,
  subscribeSingboxConnections,
} from './singbox-connections'
import { subscribeSingboxLogs } from './singbox-logs'
import {
  fetchSingboxProxies,
  onProxiesChange,
  resetProxiesSession,
  selectSingboxOutbound,
  testSingboxGroup,
  testSingboxNode,
} from './singbox-proxies'
import {
  assertSessionLive,
  closeAllSingboxResources,
  requireSingboxSession,
  RPC_TIMEOUT,
  STATUS_INTERVAL,
  unsupported,
} from './singbox-session'
import {
  resetStatusStream,
  subscribeSingboxMemory,
  subscribeSingboxTraffic,
} from './singbox-status'
import type { ConnectionAccessor, Driver } from './types'

export { buildSingboxProxies, SELECT_CONFIRM_TIMEOUT, SNAPSHOT_TIMEOUT } from './singbox-proxies'
export { SingboxUnsupportedError } from './singbox-session'

const resetSingbox = () => {
  resetProxiesSession()
  resetStatusStream()
  closeAllSingboxResources()
}

const fetchVersion = async () => {
  const { session, backend } = requireSingboxSession()
  const client = createSingboxClient(backend)

  if (!client) throw new Error('sing-box backend unavailable')

  const res = await client.getVersion({}, { timeoutMs: RPC_TIMEOUT })

  assertSessionLive(session)

  const version = normalizeSingboxVersion(res.version)

  if (!version) throw new Error('Invalid sing-box API version response')

  return { version, apiVersion: res.apiVersion }
}

const defaultConfig = (): Config => ({
  port: 0,
  'socks-port': 0,
  'redir-port': 0,
  'tproxy-port': 0,
  'mixed-port': 0,
  'allow-lan': false,
  'bind-address': '',
  mode: '',
  'mode-list': [],
  modes: [],
  'log-level': '',
  ipv6: false,
  tun: {
    enable: false,
    stack: '',
  },
})

const splitHostPort = (value: string): [string, string] => {
  if (!value) return ['', '']

  const idx = value.lastIndexOf(':')

  if (idx === -1) return [value, '']

  let host = value.slice(0, idx)

  if (host.startsWith('[') && host.endsWith(']')) host = host.slice(1, -1)

  return [host, value.slice(idx + 1)]
}

const asPb = (connection: Connection) => connection as PbConnection

export const toEpochMillis = (value: bigint | number | undefined) => {
  const n = Number(value ?? 0)

  if (!Number.isFinite(n) || n <= 0) return 0

  return n < 1e12 ? n * 1000 : n
}

const pbNetwork = (c: PbConnection) => {
  const [, port] = splitHostPort(c.destination)

  return (port === '443' || c.domain) && c.network === 'udp' ? 'quic' : c.network
}

const pbHostname = (c: PbConnection) => c.domain || splitHostPort(c.destination)[0]
const sampleSeconds = Number(STATUS_INTERVAL) / 1e9

const accessor: ConnectionAccessor = {
  chains: (connection) => {
    const c = asPb(connection)

    return c.chainList?.length ? c.chainList : [c.outbound].filter(Boolean)
  },
  // NEW/CLOSED events can arrive between traffic ticks. Only this connection's
  // UPDATE replaces its last sample, including the explicit zero when idle.
  sampledSpeed: (connection) => {
    const c = asPb(connection)
    return {
      download: Number(c.downlink) / sampleSeconds,
      upload: Number(c.uplink) / sampleSeconds,
    }
  },
  download: (connection) => Number(asPb(connection).downlinkTotal ?? 0),
  upload: (connection) => Number(asPb(connection).uplinkTotal ?? 0),
  start: (connection) => toEpochMillis(asPb(connection).createdAt),
  rule: (connection) => asPb(connection).rule ?? '',
  rulePayload: () => '',
  sourceIP: (connection) => splitHostPort(asPb(connection).source ?? '')[0],
  sourcePort: (connection) => splitHostPort(asPb(connection).source ?? '')[1],
  network: (connection) => pbNetwork(asPb(connection)),
  networkType: (connection) => {
    const c = asPb(connection)

    return `${c.inboundType} | ${pbNetwork(c)}`
  },
  hostname: (connection) => pbHostname(asPb(connection)),
  host: (connection) => {
    const c = asPb(connection)
    const [, port] = splitHostPort(c.destination)
    const host = pbHostname(c)

    return host.includes(':') ? `[${host}]:${port}` : `${host}:${port}`
  },
  process: (connection) => {
    const info = asPb(connection).processInfo
    const processPath = info?.processPath ?? ''

    return info?.packageNames?.[0] || processPath.replace(/^.*[/\\](.*)$/, '$1') || '-'
  },
  destination: (connection) => {
    const c = asPb(connection)

    return splitHostPort(c.destination)[0] || c.domain
  },
  inboundUser: (connection) => {
    const c = asPb(connection)

    return c.user || c.inbound || '-'
  },
  sniffHost: (connection) => asPb(connection).domain ?? '',
  remoteAddress: (connection) => asPb(connection).destination ?? '',
  isDirect: (connection) => asPb(connection).outboundType === 'direct',
  smartBlock: () => undefined,
}

export const singboxDriver: Driver = {
  type: 'singbox',
  reset: resetSingbox,

  system: {
    probe: (backend, timeout, signal) => probeSingboxChannel(backend, timeout, signal),
    fetchVersion,
    upgradeCore: () => unsupported('core upgrade'),
    restartCore: () => unsupported('core restart'),
    upgradeUI: () => unsupported('dashboard upgrade'),
    getStorage: () => unsupported('settings storage'),
    setStorage: () => unsupported('settings storage'),
    deleteStorage: () => unsupported('settings storage'),
  },

  metrics: {
    traffic: subscribeSingboxTraffic,
    memory: subscribeSingboxMemory,
    fetchRuntimeStats: () => unsupported('runtime stats'),
  },

  proxies: {
    fetch: fetchSingboxProxies,
    select: selectSingboxOutbound,
    onChange: onProxiesChange,
    clearFixed: () => unsupported('fixed selection'),
    testNode: (name, _url, timeout) => testSingboxNode(name, timeout),
    testProviderNode: () => unsupported('provider latency test'),
    testGroup: (group, _url, timeout) => testSingboxGroup(group, timeout),
    updateProvider: () => unsupported('proxy providers'),
    healthCheckProvider: () => unsupported('proxy providers'),
    fetchSmartWeights: () => unsupported('smart weights'),
    flushSmartWeights: () => unsupported('smart weights'),
  },

  rules: {
    fetch: async () => ({ rules: [], providers: [] }),
    updateProvider: () => unsupported('rule providers'),
    toggleDisabled: () => unsupported('rule toggling'),
  },

  config: {
    fetch: async () => defaultConfig(),
    patch: () => unsupported('config patch'),
    reload: () => unsupported('config reload'),
    load: () => unsupported('config load'),
    updateGeoData: () => unsupported('geo data update'),
    flushFakeIP: () => unsupported('fake-ip flush'),
    flushDNSCache: () => unsupported('DNS cache flush'),
    queryDNS: () => unsupported('DNS query'),
  },

  logs: {
    subscribe: subscribeSingboxLogs,
  },

  connections: {
    accessor,
    subscribe: subscribeSingboxConnections,
    disconnect: closeSingboxConnection,
    disconnectAll: (filter) => closeAllSingboxConnections(accessor, filter),
    block: () => unsupported('connection block'),
  },
}
