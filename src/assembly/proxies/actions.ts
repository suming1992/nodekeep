import { captureBackendSession, isSessionActive, isStaleBackendError } from '@/api/backend-binding'
import { activeConnections, connectionAccessor, disconnectById } from '@/assembly/connections'
import { driver, type ProxiesPayload } from '@/assembly/driver'
import { captureSession } from '@/assembly/session-guard'
import { GLOBAL, IPV6_TEST_URL, NOT_CONNECTED, PROXY_TYPE } from '@/constant'
import { notifyRequestError } from '@/helper/request-error'
import { automaticDisconnection, iconReflectList, IPv6test } from '@/store/settings'

import type { Proxy } from '@/types'
import { last } from 'lodash'
import { initSmartWeights } from './smart'
import { IPv6Map, proxyGroupList, proxyMap, proxyProviederList } from './state'

const getIPv6FromExtra = (proxy: Proxy) => {
  const ipv6History = proxy.extra?.[IPV6_TEST_URL]?.history

  return (last(ipv6History)?.delay ?? NOT_CONNECTED) > NOT_CONNECTED
}

let fetchSeq = 0

export const fetchProxies = async () => {
  const seq = ++fetchSeq
  const binding = captureBackendSession()
  const isSessionCurrent = captureSession()
  const alive = () => isSessionActive(binding) && isSessionCurrent()

  let payload: ProxiesPayload

  try {
    payload = await driver().proxies.fetch()
  } catch (e) {
    if (isStaleBackendError(e) || !alive()) return
    throw e
  }

  if (fetchSeq !== seq || !alive()) {
    return
  }

  applyProxiesPayload(payload)
}

const applyProxiesPayload = ({ proxies, providers }: ProxiesPayload) => {
  const sortIndex = proxies[GLOBAL]?.all ?? []
  const allProviderProxies: Record<string, Proxy> = {}

  for (const provider of providers) {
    for (const proxy of provider.proxies ?? []) {
      proxy['provider-name'] ||= provider.name
      allProviderProxies[proxy.name] = proxy
    }
  }

  proxyMap.value = {
    ...allProviderProxies,
    ...proxies,
  }
  proxyGroupList.value = Object.values(proxies)
    .filter((proxy) => proxy.all?.length && proxy.name !== GLOBAL)
    .sort((prev, next) => {
      const prevIndex = sortIndex.indexOf(prev.name)
      const nextIndex = sortIndex.indexOf(next.name)

      if (prevIndex === -1 && nextIndex === -1) {
        return 0
      }
      if (prevIndex === -1) {
        return 1
      }
      if (nextIndex === -1) {
        return -1
      }
      return prevIndex - nextIndex
    })
    .map((proxy) => proxy.name)

  proxyProviederList.value = providers

  let includesSmartGroup = false

  Object.entries(proxyMap.value).forEach(([name, proxy]) => {
    const iconReflect = iconReflectList.value.find((icon) => icon.name === name)

    if (iconReflect) {
      proxyMap.value[name].icon = iconReflect.icon
    }
    if (IPv6test.value && getIPv6FromExtra(proxy)) {
      IPv6Map.value[name] = true
    }

    if (proxy.type.toLowerCase() === PROXY_TYPE.Smart) {
      includesSmartGroup = true
    }
  })

  if (includesSmartGroup) {
    initSmartWeights()
  }
}

const isAlreadySelected = (proxyGroup: Proxy | undefined, proxyName: string) =>
  !!proxyGroup &&
  proxyGroup.now === proxyName &&
  (proxyGroup.fixed === undefined || proxyGroup.fixed === proxyName)

const isSelectionConfirmed = (proxyGroup: Proxy | undefined, proxyName: string) =>
  !!proxyGroup &&
  proxyGroup.now === proxyName &&
  (typeof proxyGroup.fixed !== 'string' || !proxyGroup.fixed || proxyGroup.fixed === proxyName)

export const SELECT_READBACK_ATTEMPTS = 3
export const SELECT_READBACK_DELAY = 300

export class ProxySelectNotConfirmedError extends Error {
  constructor(group: string, name: string) {
    super(`Proxy selection not confirmed by backend: ${group} → ${name}`)
    this.name = 'ProxySelectNotConfirmedError'
  }
}

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms))

const selectSeq = new Map<string, number>()

export const handlerProxySelect = async (proxyGroupName: string, proxyName: string) => {
  const binding = captureBackendSession()

  if (!binding) return

  const isSessionCurrent = captureSession()
  const ticket = (selectSeq.get(proxyGroupName) ?? 0) + 1

  selectSeq.set(proxyGroupName, ticket)

  const alive = () =>
    isSessionActive(binding) && isSessionCurrent() && selectSeq.get(proxyGroupName) === ticket

  try {
    const proxyGroup = proxyMap.value[proxyGroupName]

    if (!proxyGroup || proxyGroup.selectable === false) return
    if (proxyGroup.type.toLowerCase() === PROXY_TYPE.LoadBalance) return
    if (isAlreadySelected(proxyGroup, proxyName)) {
      await fetchProxies()
      if (!alive()) return

      const refreshed = proxyMap.value[proxyGroupName]

      if (!refreshed || refreshed.selectable === false) return
      if (isAlreadySelected(refreshed, proxyName)) return
    }

    const proxies = driver().proxies

    await proxies.select(proxyGroupName, proxyName)

    if (!alive()) return

    let confirmed: ProxiesPayload | undefined
    let latest: ProxiesPayload | undefined

    for (let attempt = 0; attempt < SELECT_READBACK_ATTEMPTS; attempt++) {
      if (attempt) {
        await sleep(SELECT_READBACK_DELAY)
        if (!alive()) return
      }

      latest = await proxies.fetch()

      if (!alive()) return

      if (isSelectionConfirmed(latest.proxies[proxyGroupName], proxyName)) {
        confirmed = latest
        break
      }
    }

    if (latest) {
      fetchSeq++
      applyProxiesPayload(latest)
    }

    if (!confirmed) throw new ProxySelectNotConfirmedError(proxyGroupName, proxyName)

    if (automaticDisconnection.value) {
      activeConnections.value
        .filter((c) => connectionAccessor().chains(c).includes(proxyGroupName))
        .forEach((c) => disconnectById(c.id).catch(() => {}))
    }
  } catch (e) {
    if (isStaleBackendError(e) || !alive()) return
    notifyRequestError(e)
    if (!(e instanceof ProxySelectNotConfirmedError) && alive()) fetchProxies().catch(() => {})
  }
}

export const updateProxyProvider = (name: string) => driver().proxies.updateProvider(name)

export const proxyProviderHealthCheck = (name: string) => driver().proxies.healthCheckProvider(name)

export const fetchSmartWeights = () => driver().proxies.fetchSmartWeights()

export const flushSmartGroupWeights = () => driver().proxies.flushSmartWeights()
