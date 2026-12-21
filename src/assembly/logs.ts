import { useStorage } from '@/composables/use-storage'
import { LOG_LEVEL } from '@/constant'
import {
  createLogSession,
  createPreferredLogCore,
  type LogSession,
  type LogSessionDiagnostics,
} from '@/helper/log-wasm-bridge'
import { logRetentionLimit, sourceIPLabelList } from '@/store/settings'
import { activeBackend } from '@/store/setup'
import type { Log, LogWithSeq } from '@/types'
import dayjs from 'dayjs'
import { throttle } from 'lodash'
import { computed, ref, shallowRef, watch } from 'vue'
import { can, core, Core } from './backend'
import { driver } from './driver'

export const logs = shallowRef<LogWithSeq[]>([])
export const isPaused = ref(false)
export const logLevel = useStorage<string>('config/log-level', LOG_LEVEL.Info)

export const supportedLogLevels = computed(() => {
  const levels = [LOG_LEVEL.Debug, LOG_LEVEL.Info, LOG_LEVEL.Warning, LOG_LEVEL.Error]

  if (can('traceLogLevel')) levels.unshift(LOG_LEVEL.Trace)
  if (can('silentLogLevel')) levels.push(LOG_LEVEL.Silent)

  return levels
})

watch(supportedLogLevels, (levels) => {
  if (!activeBackend.value || core.value === Core.Unknown) return
  if (levels.includes(logLevel.value as LOG_LEVEL)) return

  logLevel.value = LOG_LEVEL.Info
  if (cancel) initLogs()
})

const createSourceIPMatchers = () => {
  const matchers: [RegExp, string][] = []

  for (const { key, label, scope } of sourceIPLabelList.value) {
    if (scope && !scope.includes(activeBackend.value?.uuid as string)) continue
    if (key.startsWith('/')) continue

    if (key.includes(':')) {
      matchers.push([new RegExp(`${key}]:`, 'ig'), `${key}] (${label}) :`])
    } else {
      matchers.push([new RegExp(`${key}:`, 'ig'), `${key} (${label}) :`])
    }
  }

  return matchers
}

// 单一订阅源：每个后端会话 / 订阅级别只有一个 LogSession 和一条驱动订阅，由 session.ts 启停，
// 与 LogsPage 的挂载无关（离页继续接收，回到页面直接显示已有历史）。
// 数据处理委托给 LogCore：默认 beta.8 原 TS 逻辑；注册了 Rust 核心时优先用它，故障时无缝降级回 TS，
// 不丢历史、不重号（接口与语义见 src/helper/log-wasm-bridge.ts 末尾）。
let cancel: (() => void) | undefined
let session: LogSession | undefined
let lastDiagnostics: LogSessionDiagnostics | null = null

export const initLogs = () => {
  stopLogs()
  if (!can('logStream')) return

  let active = true
  let matchers = createSourceIPMatchers()

  const current = createLogSession({
    wait: 500,
    throttle,
    isPaused: () => isPaused.value,
    limit: () => logRetentionLimit.value,
    write: (next) => (logs.value = next),
    core: createPreferredLogCore(),
  })
  session = current

  const stopWatch = watch(
    () => [sourceIPLabelList.value, activeBackend.value],
    () => (matchers = createSourceIPMatchers()),
    { deep: true },
  )

  const label = (payload: string) => {
    for (const [regex, text] of matchers) {
      payload = payload.replace(regex, text)
    }
    return payload
  }
  const now = () => dayjs().format('HH:mm:ss')

  const subscription = driver().logs.subscribe(logLevel.value, (batch: Log[], reset) => {
    if (!active) return
    current.receive(batch, reset, label, now)
  })

  cancel = () => {
    active = false
    stopWatch()
    lastDiagnostics = current.diagnostics()
    current.stop()
    if (session === current) session = undefined
    subscription.close()
  }
}

export const stopLogs = () => {
  cancel?.()
  cancel = undefined
  logs.value = []
}

/** 清空：同时作废尚未显示的批次，不重启订阅、不通知内核 */
export const clearLogs = () => {
  session?.clear()
  logs.value = []
}

/** 暂停立即冻结显示；恢复时补显示暂停前已收到的批次一次 */
export const togglePaused = () => {
  isPaused.value = !isPaused.value
  if (!isPaused.value) session?.resume()
}

/** 诊断：当前（或最近一次）会话使用的核心、降级次数、最后故障与下一个序号 */
export const getLogSessionDiagnostics = (): LogSessionDiagnostics | null =>
  session?.diagnostics() ?? lastDiagnostics
