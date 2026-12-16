import { isSessionActive, type BackendSession } from '@/api/backend-binding'
import { createSingboxClient } from '@/api/singbox/client'
import { subscribeServerStream } from '@/api/singbox/server-stream'
import {
  ConnectionEventType,
  StartedService,
  type ConnectionEvents,
  type Connection as PbConnection,
} from '@/gen/daemon/started_service_pb'
import type { Connection, ConnectionRawMessage } from '@/types'
import { shallowRef } from 'vue'
import {
  assertSessionLive,
  captureSingboxSession,
  requireSingboxSession,
  RPC_TIMEOUT,
  STATUS_INTERVAL,
  trackResource,
} from './singbox-session'
import type { ConnectionAccessor, ConnectionsFilter, ConnectionsPayload, Stream } from './types'

export const CONNECTIONS_EMIT_DELAY = 100
const CLOSED_MEMORY = 2000

type ActiveTable = {
  session: BackendSession
  conns: Map<string, PbConnection>
}

let latestTable: ActiveTable | null = null

const toRaw = (connection: PbConnection): ConnectionRawMessage => ({ ...connection })

export type ConnectionsReducerState = {
  conns: Map<string, PbConnection>
  closed: PbConnection[]
  closedIds: Set<string>
  reset: boolean
}

export const createConnectionsState = (): ConnectionsReducerState => ({
  conns: new Map(),
  closed: [],
  closedIds: new Set(),
  reset: false,
})

const rememberClosed = (state: ConnectionsReducerState, id: string) => {
  state.closedIds.add(id)
  if (state.closedIds.size > CLOSED_MEMORY) {
    const oldest = state.closedIds.values().next().value

    if (oldest !== undefined) state.closedIds.delete(oldest)
  }
}

const markClosed = (state: ConnectionsReducerState, id: string, final?: PbConnection) => {
  const base = final ?? state.conns.get(id)

  state.conns.delete(id)
  if (!base || state.closedIds.has(id)) return
  rememberClosed(state, id)
  state.closed.push(base)
}

export const applyConnectionEvents = (
  state: ConnectionsReducerState,
  msg: ConnectionEvents,
  forceReset = false,
) => {
  if (msg.reset || forceReset) {
    state.conns = new Map()
    state.reset = true
  }

  for (const event of msg.events) {
    const id = event.id || event.connection?.id || ''

    if (!id) continue

    const connection =
      event.connection && event.connection.id !== id
        ? { ...event.connection, id }
        : event.connection

    switch (event.type) {
      case ConnectionEventType.CONNECTION_EVENT_NEW:
      case ConnectionEventType.CONNECTION_EVENT_UPDATE: {
        if (connection) {
          if (connection.closedAt > 0n) {
            markClosed(state, id, { ...connection })
          } else {
            state.closedIds.delete(id)
            state.conns.set(id, { ...connection })
          }
          break
        }

        const prev = state.conns.get(id)

        if (!prev) break
        if (event.closedAt > 0n) {
          markClosed(state, id, { ...prev, closedAt: event.closedAt })
          break
        }
        state.conns.set(id, {
          ...prev,
          uplink: event.uplinkDelta,
          downlink: event.downlinkDelta,
          uplinkTotal: prev.uplinkTotal + event.uplinkDelta,
          downlinkTotal: prev.downlinkTotal + event.downlinkDelta,
        })
        break
      }
      case ConnectionEventType.CONNECTION_EVENT_CLOSED: {
        const prev = state.conns.get(id)
        const final = connection
          ? { ...connection }
          : prev
            ? {
                ...prev,
                closedAt: event.closedAt || prev.closedAt,
                uplinkTotal: prev.uplinkTotal + event.uplinkDelta,
                downlinkTotal: prev.downlinkTotal + event.downlinkDelta,
              }
            : undefined

        markClosed(state, id, final)
        break
      }
    }
  }
}

export const takeConnectionsPayload = (state: ConnectionsReducerState): ConnectionsPayload => {
  const payload: ConnectionsPayload = {
    connections: Array.from(state.conns.values(), toRaw),
    closed: state.closed.map(toRaw),
  }

  if (state.reset) payload.reset = true
  state.closed = []
  state.reset = false

  return payload
}

export const subscribeSingboxConnections = (): Stream<ConnectionsPayload> => {
  const data = shallowRef<ConnectionsPayload | undefined>()
  const current = captureSingboxSession()

  if (!current) return { data, close: () => {} }

  const state = createConnectionsState()
  const table: ActiveTable = { session: current.session, conns: state.conns }
  let timer: ReturnType<typeof setTimeout> | undefined
  let closed = false

  latestTable = table

  const emit = () => {
    timer = undefined
    if (closed) return
    table.conns = state.conns
    data.value = takeConnectionsPayload(state)
  }

  const handle = subscribeServerStream(
    current.backend,
    StartedService.method.subscribeConnections,
    { interval: STATUS_INTERVAL },
    (msg, info) => {
      if (closed || !isSessionActive(current.session)) return
      applyConnectionEvents(state, msg, info.first)
      table.conns = state.conns
      timer ??= setTimeout(emit, CONNECTIONS_EMIT_DELAY)
    },
  )

  const close = () => {
    if (closed) return
    closed = true
    clearTimeout(timer)
    untrack()
    handle.close()
    if (latestTable === table) latestTable = null
  }
  const untrack = trackResource(current.session, close)

  return { data, close }
}

export const closeSingboxConnection = async (id: string) => {
  const { session, backend } = requireSingboxSession()
  const client = createSingboxClient(backend)

  if (!client) throw new Error('Invalid sing-box API address')
  await client.closeConnection({ id }, { timeoutMs: RPC_TIMEOUT })
  assertSessionLive(session)
}

const matchesFilter = (
  connection: PbConnection,
  filter: ConnectionsFilter,
  accessor: ConnectionAccessor,
) => {
  const asConnection: Connection = { ...connection, downloadSpeed: 0, uploadSpeed: 0 }

  if (filter.type && connection.network !== filter.type) return false
  if (filter.src && accessor.sourceIP(asConnection) !== filter.src) return false
  return true
}

export const closeAllSingboxConnections = async (
  accessor: ConnectionAccessor,
  filter?: ConnectionsFilter,
) => {
  const { session, backend } = requireSingboxSession()
  const client = createSingboxClient(backend)

  if (!client) throw new Error('Invalid sing-box API address')

  if (!filter || (!filter.type && !filter.src)) {
    await client.closeAllConnections({}, { timeoutMs: RPC_TIMEOUT })
    assertSessionLive(session)
    return
  }

  const table = latestTable && isSessionActive(latestTable.session) ? latestTable : null
  const ids = table
    ? [...table.conns.values()]
        .filter((connection) => matchesFilter(connection, filter, accessor))
        .map((connection) => connection.id)
    : []

  await Promise.all(ids.map((id) => client.closeConnection({ id }, { timeoutMs: RPC_TIMEOUT })))
  assertSessionLive(session)
}
