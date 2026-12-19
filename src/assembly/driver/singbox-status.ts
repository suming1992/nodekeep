import { isSessionActive, type BackendSession } from '@/api/backend-binding'
import { subscribeServerStream, type StreamHandle } from '@/api/singbox/server-stream'
import { StartedService, type Status } from '@/gen/daemon/started_service_pb'
import { shallowRef } from 'vue'
import { captureSingboxSession, STATUS_INTERVAL, trackResource } from './singbox-session'
import type { MemorySample, Stream, TrafficSample } from './types'

type StatusListener = (status: Status | null) => void

type SharedStatus = {
  session: BackendSession
  handle: StreamHandle
  listeners: Set<StatusListener>
  latest: Status | null
  closed: boolean
  untrack: () => void
}

let shared: SharedStatus | null = null

const closeShared = (state: SharedStatus) => {
  if (state.closed) return

  state.closed = true
  state.untrack()
  state.handle.close()
  state.listeners.clear()
  state.latest = null
  if (shared === state) shared = null
}

export const resetStatusStream = () => {
  if (shared) closeShared(shared)
}

export const statusStreamListenerCount = () => shared?.listeners.size ?? 0

const acquireShared = (): SharedStatus | null => {
  if (shared && !shared.closed && isSessionActive(shared.session)) return shared
  if (shared) closeShared(shared)

  const current = captureSingboxSession()

  if (!current) return null

  const state: SharedStatus = {
    session: current.session,
    handle: { close: () => {} },
    listeners: new Set(),
    latest: null,
    closed: false,
    untrack: () => {},
  }

  state.handle = subscribeServerStream(
    current.backend,
    StartedService.method.subscribeStatus,
    { interval: STATUS_INTERVAL },
    (status) => {
      if (state.closed || !isSessionActive(state.session)) return
      state.latest = status
      state.listeners.forEach((listener) => listener(status))
    },
    undefined,
    () => {
      if (state.closed || !isSessionActive(state.session)) return
      state.latest = null
      state.listeners.forEach((listener) => listener(null))
    },
  )
  state.untrack = trackResource(current.session, () => closeShared(state))
  shared = state

  return state
}

const subscribeStatus = <T>(
  map: (status: Status) => T,
  onDisconnect?: (last: T) => T,
): Stream<T> => {
  const data = shallowRef<T | undefined>()
  const state = acquireShared()

  if (!state) return { data, close: () => {} }

  const listener: StatusListener = (status) => {
    if (status) {
      data.value = map(status)
    } else if (data.value && onDisconnect) {
      data.value = onDisconnect(data.value)
    }
  }

  state.listeners.add(listener)
  if (state.latest) listener(state.latest)

  return {
    data,
    close: () => {
      state.listeners.delete(listener)
      if (state.listeners.size === 0) closeShared(state)
    },
  }
}

export const subscribeSingboxTraffic = () =>
  subscribeStatus<TrafficSample>(
    (status) => ({
      down: Number(status.downlink),
      up: Number(status.uplink),
      downTotal: Number(status.downlinkTotal),
      upTotal: Number(status.uplinkTotal),
      available: status.trafficAvailable,
    }),
    (last) => ({ down: 0, up: 0, available: last.available }),
  )

export const subscribeSingboxMemory = () =>
  subscribeStatus<MemorySample>((status) => ({ inuse: Number(status.memory) }))
