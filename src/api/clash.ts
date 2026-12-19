import type { ProbeResult } from '@/helper/connectivity'
import { rejectDashboardUpgrade } from '@/helper/panel-update'
import { getUrlFromBackend } from '@/helper/utils'
import { activeBackend } from '@/store/setup'
import type {
  Backend,
  Config,
  DNSQuery,
  HonkStats,
  NodeRank,
  Proxy,
  ProxyProvider,
  Rule,
  RuleProvider,
} from '@/types'
import axios, { type AxiosResponse } from 'axios'
import { throttle } from 'lodash'
import { shallowRef } from 'vue'
import { isOptionalEndpointMissing } from './backend-binding'
import './http'

export type ClashVersion = {
  version: string
  meta?: boolean
}

export const parseClashVersion = (data: unknown): ClashVersion | null => {
  if (!data || typeof data !== 'object') return null

  const { version, meta } = data as { version?: unknown; meta?: unknown }

  if (typeof version !== 'string' || !version.trim()) return null

  return typeof meta === 'boolean' ? { version, meta } : { version }
}

export const fetchClashVersion = async (): Promise<ClashVersion> => {
  const { data } = await axios.get<unknown>('/version')
  const parsed = parseClashVersion(data)

  if (!parsed) throw new Error('Invalid Clash API version response')

  return parsed
}

const optionalProviders = async <T>(
  request: Promise<AxiosResponse<{ providers?: Record<string, T> | null }>>,
): Promise<Record<string, T>> => {
  try {
    const { data } = await request

    return data?.providers ?? {}
  } catch (error) {
    if (isOptionalEndpointMissing(error)) return {}
    throw error
  }
}

export const fetchProxiesAPI = () => {
  return axios.get<{ proxies: Record<string, Proxy> }>('/proxies')
}

export const selectProxyAPI = (proxyGroup: string, name: string) => {
  return axios.put(`/proxies/${encodeURIComponent(proxyGroup)}`, { name })
}

export const deleteFixedProxyAPI = (proxyGroup: string) => {
  return axios.delete(`/proxies/${encodeURIComponent(proxyGroup)}`)
}

export const fetchProxyLatencyAPI = (proxyName: string, url: string, timeout: number) => {
  return axios.get<{ delay: number }>(`/proxies/${encodeURIComponent(proxyName)}/delay`, {
    params: {
      url,
      timeout,
    },
  })
}

export const fetchProxyProviderLatencyAPI = (
  providerName: string,
  proxyName: string,
  url: string,
  timeout: number,
) => {
  return axios.get<{ delay: number }>(
    `/providers/proxies/${encodeURIComponent(providerName)}/${encodeURIComponent(proxyName)}/healthcheck`,
    {
      params: {
        url,
        timeout,
      },
    },
  )
}

export const fetchProxyGroupLatencyAPI = (proxyName: string, url: string, timeout: number) => {
  return axios.get<Record<string, number>>(`/group/${encodeURIComponent(proxyName)}/delay`, {
    params: {
      url,
      timeout,
    },
  })
}

export const fetchProxyProviderAPI = () => {
  return axios.get<{ providers: Record<string, ProxyProvider> }>('/providers/proxies')
}

export const fetchOptionalProxyProvidersAPI = () => optionalProviders(fetchProxyProviderAPI())

export const updateProxyProviderAPI = (name: string) => {
  return axios.put(`/providers/proxies/${encodeURIComponent(name)}`)
}

export const proxyProviderHealthCheckAPI = (name: string) => {
  return axios.get<Record<string, number>>(
    `/providers/proxies/${encodeURIComponent(name)}/healthcheck`,
    {
      timeout: 15000,
    },
  )
}

export const fetchRulesAPI = () => {
  return axios.get<{ rules: Rule[] | null }>('/rules')
}

export const fetchRuleProvidersAPI = () => {
  return axios.get<{ providers: Record<string, RuleProvider> }>('/providers/rules')
}

export const fetchOptionalRuleProvidersAPI = () => optionalProviders(fetchRuleProvidersAPI())

export const updateRuleProviderAPI = (name: string) => {
  return axios.put(`/providers/rules/${encodeURIComponent(name)}`)
}

export const disconnectClashByIdAPI = (id: string) => {
  return axios.delete(`/connections/${encodeURIComponent(id)}`)
}

export const disconnectAllClashAPI = () => {
  return axios.delete('/connections')
}

export const getConfigsAPI = () => {
  return axios.get<Config>('/configs')
}

export const patchConfigsAPI = (configs: Record<string, string | boolean | object | number>) => {
  return axios.patch('/configs', configs)
}

export const flushFakeIPAPI = () => {
  return axios.post('/cache/fakeip/flush')
}

export const flushDNSCacheAPI = () => {
  return axios.post('/cache/dns/flush')
}

export const queryDNSAPI = (params: { name: string; type: string }) => {
  return axios.get<DNSQuery>('/dns/query', {
    params,
  })
}

export const createClashWebSocket = <T>(
  url: string,
  searchParams?: Record<string, string>,
  onSnapshot?: (sample: T, first: boolean) => void,
  disconnectedSample?: () => T | undefined,
) => {
  const backend = activeBackend.value!
  const base = getUrlFromBackend(backend).replace(/^http/, 'ws').replace(/\/+$/, '')
  const resurl = new URL(`${base}/${url}`)

  resurl.searchParams.append('token', backend.password || '')

  if (searchParams) {
    Object.entries(searchParams).forEach(([key, value]) => {
      resurl.searchParams.append(key, value)
    })
  }

  const data = shallowRef<T>()
  let socket: WebSocket | undefined
  let retry: ReturnType<typeof setTimeout> | undefined
  let handshake: ReturnType<typeof setTimeout> | undefined
  let stopped = false
  let delay = 1000
  let lastLog: string | undefined
  const publish = (sample: T) => {
    data.value = sample
  }
  const publishSnapshot = throttle(publish, 100)

  // Own the retry timer so a switch during backoff cannot reopen the previous backend.
  const connect = () => {
    if (stopped) return
    const ws = new WebSocket(resurl)
    socket = ws
    let first = true
    handshake = setTimeout(() => ws.close(), 10000)
    ws.onopen = () => clearTimeout(handshake)
    ws.onmessage = ({ data: message }) => {
      if (stopped || socket !== ws || typeof message !== 'string') return
      let sample: T
      try {
        sample = JSON.parse(message)
      } catch {
        return
      }
      delay = 1000
      if (url !== 'logs') {
        onSnapshot?.(sample, first)
        first = false
        publishSnapshot(sample)
        return
      }
      // Clash has no log cursor. Only suppress an exact replay at the reconnect boundary.
      const replay = first && lastLog === message
      first = false
      lastLog = message
      if (!replay) publish(sample)
    }
    ws.onclose = () => {
      clearTimeout(handshake)
      if (stopped || socket !== ws) return
      publishSnapshot.cancel()
      socket = undefined
      if (!first && disconnectedSample) data.value = disconnectedSample()
      retry = setTimeout(connect, delay)
      delay = Math.min(delay * 2, 15000)
    }
  }
  const close = () => {
    stopped = true
    clearTimeout(retry)
    clearTimeout(handshake)
    publishSnapshot.cancel()
    socket?.close()
    socket = undefined
  }
  connect()

  return {
    data,
    close,
  }
}

export const probeClashChannel = async (
  backend: Backend,
  timeout: number,
  signal?: AbortSignal,
): Promise<ProbeResult> => {
  const controller = new AbortController()
  const timeoutId = setTimeout(() => controller.abort(), timeout)
  const onAbort = () => controller.abort()

  signal?.addEventListener('abort', onAbort, { once: true })

  const startAt = Date.now()
  const latency = () => Date.now() - startAt

  try {
    const res = await fetch(`${getUrlFromBackend(backend)}/version`, {
      method: 'GET',
      headers: {
        Authorization: `Bearer ${backend.password}`,
      },
      signal: controller.signal,
    })

    if (res.ok) {
      const data = await res.json().catch((error) => {
        if (controller.signal.aborted) throw error
        return null
      })

      if (parseClashVersion(data)) {
        return { ok: true, latency: latency() }
      }

      return {
        ok: false,
        latency: latency(),
        kind: 'http',
        message: 'Invalid Clash API version response',
      }
    }

    return {
      ok: false,
      latency: latency(),
      kind: res.status === 401 ? 'unauthorized' : 'http',
      message: `HTTP ${res.status}`,
    }
  } catch (e) {
    return {
      ok: false,
      latency: latency(),
      kind: controller.signal.aborted ? 'timeout' : 'network',
      message: e instanceof Error ? e.message : String(e),
    }
  } finally {
    clearTimeout(timeoutId)
    signal?.removeEventListener('abort', onAbort)
  }
}

export const toggleRuleDisabledAPI = (data: Record<number, boolean>) => {
  return axios.patch(`/rules/disable`, data)
}

export const reloadConfigsAPI = () => {
  return axios.put('/configs?reload=true', { path: '', payload: '' })
}

export const updateConfigsAPI = (
  config: { path?: string; payload?: string },
  force: boolean = false,
) => {
  return axios.put(`/configs${force ? '?force=true' : ''}`, {
    path: config.path || '',
    payload: config.payload || '',
  })
}

export const updateGeoDataAPI = () => {
  return axios.post('/configs/geo')
}

export const upgradeCoreAPI = (type: 'release' | 'alpha' | 'auto') => {
  const url = type === 'auto' ? '/upgrade' : `/upgrade?channel=${type}`

  return axios.post(url)
}

export const restartCoreAPI = () => {
  return axios.post('/restart')
}

// 面板升级（/upgrade/ui）已在前端阻断：内核 external-ui-url 无法核实，直接调用也不发请求、立即拒绝
export const upgradeUIAPI = (): Promise<never> => rejectDashboardUpgrade()

export const getStorageAPI = () => {
  return axios.get<Record<string, unknown>>(`/storage/zashboard`)
}

export const setStorageAPI = (value: Record<string, string>) => {
  return axios.put(`/storage/zashboard`, value)
}

export const deleteStorageAPI = () => {
  return axios.delete(`/storage/zashboard`)
}

export const fetchSmartWeightsAPI = () => {
  return axios.get<{
    message: string
    weights: Record<string, NodeRank[]>
  }>(`/group/weights`)
}

export const flushSmartGroupWeightsAPI = () => {
  return axios.post(`/cache/smart/flush`)
}

export const blockConnectionByIdAPI = (id: string) => {
  return axios.delete(`/connections/smart/${encodeURIComponent(id)}`)
}

export const fetchHonkStatsAPI = () => axios.get<HonkStats>('/stats')

export const toggleRuleDisabledRefindAPI = (uuid: string) => {
  return axios.put(`/rules/${encodeURIComponent(uuid)}`)
}
