import {
  createStaleBackendError,
  isSessionActive,
  type BackendSession,
} from '@/api/backend-binding'
import { createSingboxClient, type SingboxClient } from '@/api/singbox/client'
import { subscribeServerStream, type StreamHandle } from '@/api/singbox/server-stream'
import { StartedService, type Group, type GroupItem } from '@/gen/daemon/started_service_pb'
import type { Backend, Proxy } from '@/types'
import { requireSingboxSession, RPC_TIMEOUT, trackResource } from './singbox-session'
import type { ProxiesPayload, Subscription } from './types'

export const SNAPSHOT_TIMEOUT = 8000
export const SELECT_CONFIRM_TIMEOUT = 5000
export const URLTEST_NODE_MARGIN = 3000
export const URLTEST_GROUP_MARGIN = 10000
export const URLTEST_GROUP_SETTLE = 1500
const MIN_URLTEST_TIMEOUT = 5000
const CHANGE_DEBOUNCE = 50

type Waiter = {
  resolve: () => void
  reject: (error: unknown) => void
  timer: ReturnType<typeof setTimeout>
}

type SelectWaiter = Waiter & {
  group: string
  outbound: string
}

type SnapshotWaiter = {
  check: () => void
  reject: (error: unknown) => void
}

type ProxySession = {
  session: BackendSession
  backend: Backend
  client: SingboxClient
  groups: Group[] | null
  outbounds: GroupItem[] | null
  handles: StreamHandle[]
  readyWaiters: Set<Waiter>
  selectWaiters: Set<SelectWaiter>
  testWaiters: Set<SnapshotWaiter>
  lastError: unknown
  closed: boolean
  untrack: () => void
}

let current: ProxySession | null = null

const changeListeners = new Set<() => void>()
let changeTimer: ReturnType<typeof setTimeout> | undefined

const notifyChange = () => {
  clearTimeout(changeTimer)
  changeTimer = setTimeout(() => {
    changeTimer = undefined
    changeListeners.forEach((listener) => listener())
  }, CHANGE_DEBOUNCE)
}

export const onProxiesChange = (refresh: () => void): Subscription => {
  changeListeners.add(refresh)

  return {
    close: () => {
      changeListeners.delete(refresh)
    },
  }
}

const closeSession = (state: ProxySession | null) => {
  if (!state || state.closed) return

  state.closed = true
  state.untrack()
  state.handles.forEach((handle) => handle.close())
  state.handles = []

  const stale = createStaleBackendError()

  for (const waiter of [...state.readyWaiters, ...state.selectWaiters]) {
    clearTimeout(waiter.timer)
    waiter.reject(stale)
  }
  for (const waiter of [...state.testWaiters]) waiter.reject(stale)
  state.readyWaiters.clear()
  state.selectWaiters.clear()
  state.testWaiters.clear()
  state.groups = null
  state.outbounds = null

  if (current === state) {
    current = null
    clearTimeout(changeTimer)
    changeTimer = undefined
  }
}

export const resetProxiesSession = () => closeSession(current)

const isLive = (state: ProxySession) =>
  !state.closed && current === state && isSessionActive(state.session)

const assertLive = (state: ProxySession) => {
  if (!isLive(state)) throw createStaleBackendError()
}

const resolveConfirmedSelections = (state: ProxySession) => {
  if (!state.groups) return

  for (const waiter of state.selectWaiters) {
    const group = state.groups.find((g) => g.tag === waiter.group)

    if (group?.selected === waiter.outbound) {
      clearTimeout(waiter.timer)
      state.selectWaiters.delete(waiter)
      waiter.resolve()
    }
  }
}

const checkTestWaiters = (state: ProxySession) => {
  for (const waiter of [...state.testWaiters]) waiter.check()
}

const openSession = (): ProxySession => {
  const { session, backend } = requireSingboxSession()
  const client = createSingboxClient(backend)

  if (!client) throw new Error('Invalid sing-box API address')

  const state: ProxySession = {
    session,
    backend,
    client,
    groups: null,
    outbounds: null,
    handles: [],
    readyWaiters: new Set(),
    selectWaiters: new Set(),
    testWaiters: new Set(),
    lastError: null,
    closed: false,
    untrack: () => {},
  }

  const onError = (error: unknown) => {
    if (isLive(state)) state.lastError = error
  }

  state.handles = [
    subscribeServerStream(
      backend,
      StartedService.method.subscribeGroups,
      {},
      (msg) => {
        if (!isLive(state)) return
        state.groups = msg.group
        state.lastError = null
        for (const waiter of state.readyWaiters) {
          clearTimeout(waiter.timer)
          waiter.resolve()
        }
        state.readyWaiters.clear()
        resolveConfirmedSelections(state)
        checkTestWaiters(state)
        notifyChange()
      },
      onError,
    ),
    subscribeServerStream(
      backend,
      StartedService.method.subscribeOutbounds,
      {},
      (msg) => {
        if (!isLive(state)) return
        state.outbounds = msg.outbounds
        checkTestWaiters(state)
        notifyChange()
      },
      onError,
    ),
  ]
  state.untrack = trackResource(session, () => closeSession(state))

  return state
}

const ensureSession = () => {
  if (current && isLive(current)) return current

  closeSession(current)
  current = openSession()
  return current
}

const describeLastError = (state: ProxySession) =>
  state.lastError instanceof Error ? `: ${state.lastError.message}` : ''

const waitForSnapshot = async (state: ProxySession, timeout = SNAPSHOT_TIMEOUT) => {
  if (state.groups) return

  await new Promise<void>((resolve, reject) => {
    const waiter: Waiter = {
      resolve,
      reject,
      timer: setTimeout(() => {
        state.readyWaiters.delete(waiter)
        reject(new Error(`sing-box groups snapshot timeout${describeLastError(state)}`))
      }, timeout),
    }

    state.readyWaiters.add(waiter)
  })

  assertLive(state)
}

const readySession = async () => {
  const state = ensureSession()

  await waitForSnapshot(state)
  assertLive(state)

  return state
}

const getHistory = (item: GroupItem): Proxy['history'] =>
  item.urlTestTime > 0n
    ? [
        {
          time: new Date(Number(item.urlTestTime) * 1000).toISOString(),
          delay: Math.max(item.urlTestDelay, 0),
        },
      ]
    : []

const itemToProxy = (item: GroupItem): Proxy => ({
  name: item.tag,
  type: item.type,
  now: '',
  history: getHistory(item),
  extra: {},
  icon: '',
})

const latestItems = (groups: Group[], outbounds: GroupItem[] | null) => {
  const latest = new Map<string, GroupItem>()
  const add = (item: GroupItem) => {
    const prev = latest.get(item.tag)

    if (!prev || item.urlTestTime > prev.urlTestTime) latest.set(item.tag, item)
  }

  outbounds?.forEach(add)
  groups.forEach((group) => group.items.forEach(add))

  return latest
}

export const buildSingboxProxies = (
  groups: Group[],
  outbounds: GroupItem[] | null,
): Record<string, Proxy> => {
  const proxies: Record<string, Proxy> = {}

  for (const group of groups) {
    proxies[group.tag] = {
      name: group.tag,
      type: group.type,
      now: group.selected,
      all: group.items.map((item) => item.tag),
      selectable: group.selectable,
      history: [],
      extra: {},
      icon: '',
    }
  }

  const latest = latestItems(groups, outbounds)
  const typeOf = new Map<string, string>()

  outbounds?.forEach((item) => typeOf.set(item.tag, item.type))
  groups.forEach((group) =>
    group.items.forEach((item) => {
      if (!typeOf.has(item.tag)) typeOf.set(item.tag, item.type)
    }),
  )

  for (const [tag, item] of latest) {
    if (proxies[tag]) continue
    proxies[tag] = itemToProxy({ ...item, type: typeOf.get(tag) ?? item.type })
  }

  return proxies
}

export const fetchSingboxProxies = async (): Promise<ProxiesPayload> => {
  const state = await readySession()

  return {
    proxies: buildSingboxProxies(state.groups ?? [], state.outbounds),
    providers: [],
  }
}

export const selectSingboxOutbound = async (groupTag: string, outboundTag: string) => {
  const state = await readySession()
  const group = state.groups?.find((g) => g.tag === groupTag)

  if (!group) throw new Error(`sing-box group not found: ${groupTag}`)
  if (!group.selectable) throw new Error(`sing-box group is not selectable: ${groupTag}`)
  if (!group.items.some((item) => item.tag === outboundTag)) {
    throw new Error(`sing-box outbound not in group ${groupTag}: ${outboundTag}`)
  }
  if (group.selected === outboundTag) return

  let waiter!: SelectWaiter

  const confirmed = new Promise<void>((resolve, reject) => {
    waiter = {
      group: groupTag,
      outbound: outboundTag,
      resolve,
      reject,
      timer: setTimeout(() => {
        state.selectWaiters.delete(waiter)
        reject(new Error(`sing-box did not confirm selection ${groupTag} → ${outboundTag}`))
      }, SELECT_CONFIRM_TIMEOUT),
    }
    state.selectWaiters.add(waiter)
  })

  confirmed.catch(() => {})

  try {
    await state.client.selectOutbound({ groupTag, outboundTag }, { timeoutMs: RPC_TIMEOUT })
  } catch (error) {
    clearTimeout(waiter.timer)
    state.selectWaiters.delete(waiter)
    assertLive(state)
    throw error
  }

  assertLive(state)
  resolveConfirmedSelections(state)
  await confirmed
  assertLive(state)
}

type TestResult = {
  time: bigint
  delay: number
}

const latestResults = (state: ProxySession) => {
  const results = new Map<string, TestResult>()
  const add = (item: GroupItem) => {
    const prev = results.get(item.tag)

    if (!prev || item.urlTestTime > prev.time) {
      results.set(item.tag, { time: item.urlTestTime, delay: item.urlTestDelay })
    }
  }

  state.outbounds?.forEach(add)
  state.groups?.forEach((group) => group.items.forEach(add))

  return results
}

const knownTags = (state: ProxySession) => {
  const tags = new Set<string>()

  state.outbounds?.forEach((item) => tags.add(item.tag))
  state.groups?.forEach((group) => {
    tags.add(group.tag)
    group.items.forEach((item) => tags.add(item.tag))
  })

  return tags
}

const runURLTest = async <T>(
  state: ProxySession,
  outboundTag: string,
  timeout: number,
  setup: (
    settle: (value: T) => void,
    fail: (error: unknown) => void,
  ) => { check: () => void; onTimeout: () => T | null; dispose?: () => void },
): Promise<T> => {
  let waiter!: SnapshotWaiter
  let timer: ReturnType<typeof setTimeout> | undefined
  let dispose: (() => void) | undefined

  const result = new Promise<T>((resolve, reject) => {
    let done = false
    const finish = (fn: () => void) => {
      if (done) return
      done = true
      clearTimeout(timer)
      dispose?.()
      state.testWaiters.delete(waiter)
      fn()
    }
    const handlers = setup(
      (value) => finish(() => resolve(value)),
      (error) => finish(() => reject(error)),
    )

    dispose = handlers.dispose
    waiter = {
      check: handlers.check,
      reject: (error) => finish(() => reject(error)),
    }
    timer = setTimeout(() => {
      const partial = handlers.onTimeout()

      finish(() =>
        partial !== null
          ? resolve(partial)
          : reject(new Error(`sing-box URL test timeout: ${outboundTag}`)),
      )
    }, timeout)
    state.testWaiters.add(waiter)
  })

  result.catch(() => {})

  try {
    await state.client.uRLTest({ outboundTag }, { timeoutMs: RPC_TIMEOUT })
  } catch (error) {
    waiter.reject(error)
    assertLive(state)
    throw error
  }

  assertLive(state)
  waiter.check()

  const value = await result

  assertLive(state)
  return value
}

export const testSingboxNode = async (name: string, timeout: number) => {
  const state = await readySession()

  if (!knownTags(state).has(name)) throw new Error(`sing-box outbound not found: ${name}`)

  const baseline = latestResults(state).get(name)?.time ?? -1n

  return runURLTest<number>(
    state,
    name,
    Math.max(timeout, MIN_URLTEST_TIMEOUT) + URLTEST_NODE_MARGIN,
    (settle) => ({
      check: () => {
        const latest = latestResults(state).get(name)

        if (latest && latest.time > baseline) settle(latest.delay)
      },
      onTimeout: () => null,
    }),
  )
}

export const testSingboxGroup = async (groupTag: string, timeout: number) => {
  const state = await readySession()
  const group = state.groups?.find((g) => g.tag === groupTag)

  if (!group) throw new Error(`sing-box group not found: ${groupTag}`)

  const members = [...new Set(group.items.map((item) => item.tag))]
  const before = latestResults(state)
  const baseline = new Map(members.map((tag) => [tag, before.get(tag)?.time ?? -1n]))
  let settleTimer: ReturnType<typeof setTimeout> | undefined

  const collect = () => {
    const latest = latestResults(state)
    const advanced: Record<string, number> = {}

    for (const tag of members) {
      const result = latest.get(tag)

      if (result && result.time > (baseline.get(tag) ?? -1n)) advanced[tag] = result.delay
    }

    return advanced
  }

  return runURLTest<Record<string, number>>(
    state,
    groupTag,
    Math.max(timeout, MIN_URLTEST_TIMEOUT) + URLTEST_GROUP_MARGIN,
    (settle) => ({
      check: () => {
        const advanced = collect()
        const count = Object.keys(advanced).length

        if (count === members.length) {
          settle(advanced)
          return
        }
        if (count > 0) {
          clearTimeout(settleTimer)
          settleTimer = setTimeout(() => settle(collect()), URLTEST_GROUP_SETTLE)
        }
      },
      onTimeout: () => {
        const advanced = collect()

        return Object.keys(advanced).length ? advanced : null
      },
      dispose: () => clearTimeout(settleTimer),
    }),
  )
}
