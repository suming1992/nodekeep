import { getConnectionGeoIPInfoSync } from '@/api/connection-geoip'
import { CONNECTIONS_TABLE_ACCESSOR_KEY, PROXY_CHAIN_DIRECTION } from '@/constant'
import { getIPLabelFromMap } from '@/helper/source-ip'
import { fromNow, prettyBytesHelper } from '@/helper/utils'
import { autoDisconnectIdleUDP, autoDisconnectIdleUDPTime } from '@/store/settings'
import type { Connection } from '@/types'
import { watchOnce } from '@vueuse/core'
import dayjs from 'dayjs'
import * as ipaddr from 'ipaddr.js'
import { ref, shallowRef, watch } from 'vue'
import { can } from './backend'
import { driver, type ConnectionAccessor, type ConnectionsFilter } from './driver'
import { captureSession } from './session-guard'

export type ConnectionDisplayOptions = {
  mode: 'card' | 'table'
  proxyChainDirection: PROXY_CHAIN_DIRECTION | string
  showFullProxyChain: boolean
}

export const activeConnections = shallowRef<Connection[]>([])
export const closedConnections = shallowRef<Connection[]>([])
export const closedBatch = shallowRef<Connection[]>([])
export const downloadTotal = ref(0)
export const uploadTotal = ref(0)
export const isPaused = ref(false)

export const connectionAccessor = (): ConnectionAccessor => driver().connections.accessor

export const disconnectById = (id: string) =>
  can('connectionsClose') && id
    ? driver().connections.disconnect(id)
    : Promise.reject(new Error('Connection close unavailable'))

export const disconnectAll = (filter?: ConnectionsFilter) =>
  can('connectionsClose') && (!filter || can('connectionsFilterClose'))
    ? driver().connections.disconnectAll(filter)
    : Promise.reject(new Error('Connection close unavailable'))

export const blockConnectionById = (id: string) =>
  can('connectionBlock') && id
    ? driver().connections.block(id)
    : Promise.reject(new Error('Connection blocking unavailable'))

let cancel: (() => void) | undefined

export const initConnections = () => {
  stopConnections()

  const accessor = connectionAccessor()
  const source = driver().connections.subscribe()
  const isCurrent = captureSession()
  let previousMap = new Map<string, Connection>()
  let latestActive: Connection[] = []
  let latestClosed: Connection[] = []

  const publish = () => {
    activeConnections.value = latestActive
    closedConnections.value = latestClosed
  }

  const unwatchPause = watch(
    isPaused,
    (paused) => {
      if (!paused && isCurrent()) publish()
    },
    { flush: 'sync' },
  )

  const unwatch = watch(source.data, (payload) => {
    if (!payload || !isCurrent()) return

    if (payload.downloadTotal != null && payload.uploadTotal != null) {
      downloadTotal.value = payload.downloadTotal
      uploadTotal.value = payload.uploadTotal
    }

    if (payload.reset) previousMap.clear()
    const currentMap = new Map<string, Connection>()
    for (const raw of payload.connections) {
      const connection: Connection = { ...raw, downloadSpeed: 0, uploadSpeed: 0 }
      const previous = previousMap.get(connection.id)

      const sample = accessor.sampledSpeed?.(connection)
      if (sample) {
        connection.downloadSpeed = Math.max(0, sample.download)
        connection.uploadSpeed = Math.max(0, sample.upload)
      } else if (previous) {
        connection.downloadSpeed = Math.max(
          0,
          accessor.download(connection) - accessor.download(previous),
        )
        connection.uploadSpeed = Math.max(
          0,
          accessor.upload(connection) - accessor.upload(previous),
        )
      }

      currentMap.set(connection.id, connection)
    }

    const closed = previousMap
    previousMap = currentMap
    latestActive = Array.from(currentMap.values())
    const retained = latestClosed.filter((connection) => !currentMap.has(connection.id))
    const known = new Set(retained.map((connection) => connection.id))
    if (payload.closed?.length) {
      const reportedIds = new Set<string>()
      for (const raw of payload.closed) {
        // Replace snapshot order with the position of the first explicit closure.
        if (!reportedIds.has(raw.id)) closed.delete(raw.id)
        reportedIds.add(raw.id)
        closed.set(raw.id, { ...raw, downloadSpeed: 0, uploadSpeed: 0 })
      }
    }
    const batch = Array.from(closed.values()).filter(
      (connection) => !known.has(connection.id) && !currentMap.has(connection.id),
    )

    if (batch.length > 0 || retained.length !== latestClosed.length) {
      latestClosed = retained.concat(batch).slice(-500)
    }
    if (!isPaused.value) publish()
    // Persist each closure even when the connection views are frozen.
    if (batch.length > 0) closedBatch.value = batch
  })

  let stopIdleWatcher: (() => void) | undefined
  if (autoDisconnectIdleUDP.value && can('connectionsClose')) {
    stopIdleWatcher = watchOnce(activeConnections, () => {
      activeConnections.value
        .filter((conn) => accessor.network(conn) !== 'tcp')
        .forEach((conn) => {
          const now = dayjs()
          const start = dayjs(accessor.start(conn))

          if (now.diff(start, 'minute') > autoDisconnectIdleUDPTime.value) {
            disconnectById(conn.id).catch(() => {})
          }
        })
    })
  }

  cancel = () => {
    stopIdleWatcher?.()
    unwatchPause()
    unwatch()
    source.close()
  }
}

export const stopConnections = () => {
  cancel?.()
  cancel = undefined
  activeConnections.value = []
  closedConnections.value = []
  closedBatch.value = []
  downloadTotal.value = 0
  uploadTotal.value = 0
}

const getDestinationType = (destination: string) => {
  if (ipaddr.IPv4.isIPv4(destination)) {
    return 'IPv4'
  } else if (ipaddr.IPv6.isIPv6(destination)) {
    return 'IPv6'
  } else {
    return 'FQDN'
  }
}

const getVisibleChains = (connection: Connection, options: ConnectionDisplayOptions) => {
  let chains = connectionAccessor().chains(connection)

  if ((options.mode === 'card' || !options.showFullProxyChain) && chains.length > 2) {
    chains = [chains[0], chains[chains.length - 1]]
  }

  return options.proxyChainDirection === PROXY_CHAIN_DIRECTION.REVERSE
    ? chains
    : [...chains].reverse()
}

export const getConnectionDisplayValue = (
  connection: Connection,
  key: CONNECTIONS_TABLE_ACCESSOR_KEY,
  options: ConnectionDisplayOptions,
) => {
  const accessor = connectionAccessor()

  switch (key) {
    case CONNECTIONS_TABLE_ACCESSOR_KEY.Type:
      return accessor.networkType(connection)
    case CONNECTIONS_TABLE_ACCESSOR_KEY.Process:
      return accessor.process(connection)
    case CONNECTIONS_TABLE_ACCESSOR_KEY.Host:
      return accessor.host(connection)
    case CONNECTIONS_TABLE_ACCESSOR_KEY.Rule:
      return accessor.rule(connection)
    case CONNECTIONS_TABLE_ACCESSOR_KEY.Chains:
      return getVisibleChains(connection, options).join(' → ')
    case CONNECTIONS_TABLE_ACCESSOR_KEY.Outbound:
      return accessor.chains(connection)[0] || ''
    case CONNECTIONS_TABLE_ACCESSOR_KEY.DlSpeed:
      return `${prettyBytesHelper(connection.downloadSpeed)}/s`
    case CONNECTIONS_TABLE_ACCESSOR_KEY.UlSpeed:
      return `${prettyBytesHelper(connection.uploadSpeed)}/s`
    case CONNECTIONS_TABLE_ACCESSOR_KEY.Download:
      return prettyBytesHelper(accessor.download(connection))
    case CONNECTIONS_TABLE_ACCESSOR_KEY.Upload:
      return prettyBytesHelper(accessor.upload(connection))
    case CONNECTIONS_TABLE_ACCESSOR_KEY.ConnectTime:
      return fromNow(accessor.start(connection))
    case CONNECTIONS_TABLE_ACCESSOR_KEY.SourceIP:
      return getIPLabelFromMap(accessor.sourceIP(connection))
    case CONNECTIONS_TABLE_ACCESSOR_KEY.SourcePort:
      return accessor.sourcePort(connection)
    case CONNECTIONS_TABLE_ACCESSOR_KEY.SniffHost:
      return accessor.sniffHost(connection) || '-'
    case CONNECTIONS_TABLE_ACCESSOR_KEY.Destination:
      return accessor.destination(connection)
    case CONNECTIONS_TABLE_ACCESSOR_KEY.DestinationType:
      return getDestinationType(accessor.destination(connection))
    case CONNECTIONS_TABLE_ACCESSOR_KEY.GeoIP: {
      const { country, organization } = getConnectionGeoIPInfoSync(accessor.destination(connection))

      return [country, organization].filter(Boolean).join(' / ')
    }
    case CONNECTIONS_TABLE_ACCESSOR_KEY.RemoteAddress:
      return accessor.remoteAddress(connection) || '-'
    case CONNECTIONS_TABLE_ACCESSOR_KEY.InboundUser:
      return accessor.inboundUser(connection)
    case CONNECTIONS_TABLE_ACCESSOR_KEY.Close:
      return ''
  }
}

const searchableKeysCache = new WeakMap<
  CONNECTIONS_TABLE_ACCESSOR_KEY[],
  CONNECTIONS_TABLE_ACCESSOR_KEY[]
>()

export const getConnectionVisibleSearchValues = (
  connection: Connection,
  keys: CONNECTIONS_TABLE_ACCESSOR_KEY[],
  options: ConnectionDisplayOptions,
) => {
  let visibleKeys = searchableKeysCache.get(keys)

  if (!visibleKeys) {
    visibleKeys = keys.filter((key) => key !== CONNECTIONS_TABLE_ACCESSOR_KEY.Close)
    searchableKeysCache.set(keys, visibleKeys)
  }

  return visibleKeys.map((key) => getConnectionDisplayValue(connection, key, options))
}
