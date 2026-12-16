import { isOptionalEndpointMissing } from '@/api/backend-binding'
import { can, Core, core } from '@/assembly/backend'
import { driver } from '@/assembly/driver'
import { captureSession } from '@/assembly/session-guard'
import { IPV6_TEST_URL, NOT_CONNECTED, PROXY_TYPE, SPEEDTEST_MODE } from '@/constant'
import { isProxyGroup } from '@/helper'
import { dismissNotification, showNotification } from '@/helper/notification'
import { notifyRequestError } from '@/helper/request-error'
import { i18n } from '@/i18n'
import { independentLatencyTest, IPv6test, speedtestMode, speedtestTimeout } from '@/store/settings'
import pLimit from 'p-limit'
import { fetchProxies } from './actions'
import {
  getHistoryByName,
  getLatencyByName,
  getNowProxyNodeName,
  getProviderNameByProxy,
  getTestUrl,
  IPv6Map,
  isLatencyTestable,
  proxyGroupList,
  proxyMap,
  speedtestUrlWithDefault,
} from './state'

const testNodeLatency = (proxyName: string, url: string, timeout: number) => {
  const providerName = getProviderNameByProxy(proxyName)

  if (providerName) {
    return driver().proxies.testProviderNode(providerName, proxyName, url, timeout)
  }

  return driver().proxies.testNode(proxyName, url, timeout)
}

const latencyTestForSingle = async (proxyName: string, url: string, timeout: number) => {
  const now = getNowProxyNodeName(proxyName)

  if (IPv6test.value && can('customTestUrl')) {
    const current = captureSession()
    let reachable = false
    try {
      reachable = (await testNodeLatency(now, IPV6_TEST_URL, 2000)) > NOT_CONNECTED
    } catch {}
    if (!current()) throw new Error('Latency test session ended')
    IPv6Map.value[now] = reachable
  }

  return testNodeLatency(
    independentLatencyTest.value && can('independentLatency') ? proxyName : now,
    url,
    timeout,
  )
}

const getNameForNotification = (name: string, url: string) => {
  if (independentLatencyTest.value && can('independentLatency')) {
    return `${name}\n@${url}`
  }

  return name
}

export const proxyLatencyTest = async (
  proxyName: string,
  url = speedtestUrlWithDefault.value,
  timeout = speedtestTimeout.value,
) => {
  if (!can('latencyTest')) return
  const current = captureSession()

  try {
    const delay = await latencyTestForSingle(proxyName, url, timeout)
    if (delay <= NOT_CONNECTED) throw new Error('Latency test failed')
  } catch {
    if (!current()) return
    showNotification({
      content: 'testFailedTip',
      params: {
        name: getNameForNotification(proxyName, url),
      },
      type: 'alert-error',
    })
  } finally {
    if (current()) await fetchProxies().catch(notifyRequestError)
  }
}

const setHistory = (proxyName: string, delay: number, groupName?: string) => {
  const history = getHistoryByName(proxyName, groupName)

  history?.push({
    time: new Date().toISOString(),
    delay,
  })
}

const TIP_KEY = 'testLatencyOneByOneWithTip'
let limiter = pLimit(5)
const progress = new Set<string>()
export const resetLatencyTests = () => {
  limiter = pLimit(5)
  progress.forEach((key) => dismissNotification(key))
  progress.clear()
}

const testLatencyOneByOneWithTip = async (
  tipName: string,
  nodes: string[],
  url = speedtestUrlWithDefault.value,
  groupName?: string,
) => {
  const total = nodes.length
  const current = captureSession()
  const key = TIP_KEY + tipName
  progress.add(key)
  let testDone = 0
  let testFailed = 0

  await Promise.allSettled(
    nodes.map((name) =>
      limiter(async () => {
        if (!current()) return
        try {
          const delay = await latencyTestForSingle(
            name,
            url,
            driver().type === 'singbox'
              ? speedtestTimeout.value
              : Math.min(2000, speedtestTimeout.value),
          )

          if (!(delay > NOT_CONNECTED)) testFailed++
          if (current()) setHistory(name, delay, groupName)
        } catch {
          testFailed++
          if (current()) setHistory(name, NOT_CONNECTED, groupName)
        } finally {
          testDone++
          if (current())
            showNotification({
              content: 'testFinishedTip',
              key,
              params: {
                name: getNameForNotification(tipName, url),
                total: total.toString(),
                number: testDone.toString(),
              },
              type: 'alert-info',
              timeout: 0,
            })
        }
      }),
    ),
  )

  if (!current()) return
  await fetchProxies().catch(() => {})
  if (!current()) return
  progress.delete(key)

  showNotification({
    content: 'testFinishedResultTip',
    key,
    params: {
      name: getNameForNotification(tipName, url),
      total: total.toString(),
      success: `${total - testFailed}`,
      failed: `${testFailed}`,
    },
    type: testFailed ? 'alert-warning' : 'alert-success',
    timeout: 3000,
  })
}

export const proxyGroupLatencyTest = async (proxyGroupName: string) => {
  if (!can('latencyTest')) return

  const proxyNode = proxyMap.value[proxyGroupName]
  if (!proxyNode) return
  const current = captureSession()
  const all = (proxyNode.all ?? []).filter(isLatencyTestable)
  const url = getTestUrl(proxyGroupName)

  if (
    speedtestMode.value === SPEEDTEST_MODE.DASHBOARD &&
    can('nodeLatencyTest') &&
    [PROXY_TYPE.Selector, PROXY_TYPE.LoadBalance, PROXY_TYPE.Smart].includes(
      proxyNode.type.toLowerCase() as PROXY_TYPE,
    )
  ) {
    if (proxyNode.fixed && can('independentLatency')) {
      driver()
        .proxies.clearFixed(proxyGroupName)
        .catch(() => {})
    }
    return testLatencyOneByOneWithTip(proxyGroupName, all, url, proxyGroupName)
  }

  const timeout = Math.max(5000, speedtestTimeout.value)

  if (IPv6test.value && can('customTestUrl')) {
    try {
      const ipv6LatencyResult = await driver().proxies.testGroup(
        proxyGroupName,
        IPV6_TEST_URL,
        timeout,
      )

      if (!current()) return
      all.forEach((name) => {
        IPv6Map.value[getNowProxyNodeName(name)] = ipv6LatencyResult[name] > NOT_CONNECTED
      })
    } catch {
      if (!current()) return
      all.forEach((name) => {
        IPv6Map.value[getNowProxyNodeName(name)] = false
      })
    }
  }
  const native = driver().type === 'singbox'
  let results: Record<string, number>
  try {
    results = await driver().proxies.testGroup(proxyGroupName, url, timeout)
  } catch (e) {
    if (!current()) return
    if (!native && core.value === Core.Singbox && isOptionalEndpointMissing(e)) {
      return testLatencyOneByOneWithTip(proxyGroupName, all, url, proxyGroupName)
    }
    notifyRequestError(e)
    await fetchProxies().catch(notifyRequestError)
    return
  }

  if (!current()) return
  await fetchProxies().catch(notifyRequestError)
  if (!current()) return
  const total = all.length
  // The native stream can confirm only a subset. Old history is not evidence of a new result.
  const testFailed = all.filter((name) =>
    native
      ? !(results[name] > NOT_CONNECTED)
      : getLatencyByName(name, proxyGroupName) === NOT_CONNECTED,
  ).length

  showNotification({
    content: 'testFinishedResultTip',
    key: TIP_KEY + proxyGroupName,
    params: {
      name: getNameForNotification(proxyGroupName, url),
      total: total.toString(),
      success: `${total - testFailed}`,
      failed: `${testFailed}`,
    },
    type: testFailed ? 'alert-warning' : 'alert-success',
    timeout: 3000,
  })
}

export const allProxiesLatencyTest = async () => {
  if (!can('latencyTest')) return

  if ((independentLatencyTest.value && can('independentLatency')) || !can('nodeLatencyTest')) {
    const limit = pLimit(3)
    const current = captureSession()

    return await Promise.all(
      proxyGroupList.value.map((proxyGroupName) =>
        limit(async () => {
          if (current()) await proxyGroupLatencyTest(proxyGroupName)
        }),
      ),
    )
  }

  const proxyNode = Object.keys(proxyMap.value).filter(
    (proxy) => !isProxyGroup(proxy) && isLatencyTestable(proxy),
  )

  return testLatencyOneByOneWithTip(i18n.global.t('all'), proxyNode)
}
