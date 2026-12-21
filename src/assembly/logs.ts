import { useStorage } from '@/composables/use-storage'
import { LOG_LEVEL } from '@/constant'
import {
  createLogCoreStream,
  type LogCoreDiagnostics,
  type LogCoreRecord,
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

// 单一订阅源：每个后端会话 / 订阅级别只有一条驱动订阅，由 session.ts 启停，与 LogsPage 的挂载无关
// （离页继续接收，回到页面直接显示已有历史）。接纳、编号、待刷新、保留截取与发布时机全部交给
// 统一 Rust 日志核心（createLogCore().dispatch，见 rust/LOG-CORE-CONTRACT.md）；WASM 未就绪或 trap 时
// 核心内部由 TS 镜像无缝接管。页面搜索、隐藏、级别/类型筛选只作用于视图，不进核心。
const stream = createLogCoreStream({
  throttle,
  maxRows: () => logRetentionLimit.value,
  write: (next) => (logs.value = next),
})

let cancel: (() => void) | undefined

export const initLogs = () => {
  stopLogs()
  if (!can('logStream')) return

  let active = true
  let matchers = createSourceIPMatchers()

  // 契约：新订阅先递增代次并发送 start，再注册传输回调
  const session = stream.open(logLevel.value, isPaused.value)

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

  const subscription = driver().logs.subscribe(logLevel.value, (batch: Log[], reset) => {
    if (!active) return
    // 暂停期间的行只占号不入库，与 beta.8 一样不必打 IP 标签
    const paused = isPaused.value
    const time = dayjs().format('HH:mm:ss')
    const rows: LogCoreRecord[] = batch.map((data) => ({
      type: data.type,
      payload: paused ? data.payload : label(data.payload),
      time,
      wireLevel: (data as Log & { wireLevel?: number }).wireLevel,
    }))
    session.push(rows, reset)
  })

  cancel = () => {
    active = false
    stopWatch()
    session.close()
    subscription.close()
  }
}

export const stopLogs = () => {
  cancel?.()
  cancel = undefined
  logs.value = []
}

/** 清空：同时作废尚未显示的批次，不重启订阅、不通知内核；序号延续 */
export const clearLogs = () => {
  stream.clear()
  // 活动订阅时核心已发布清空后的冻结空数组（带摘要凭证），保留它以便摘要继续直读；
  // 无活动订阅等未发布的情形仍置空，结果与 beta.8 相同
  if (logs.value.length) logs.value = []
}

/** 暂停立即冻结显示；恢复时补显示暂停前已收到的批次一次 */
export const togglePaused = () => {
  isPaused.value = !isPaused.value
  stream.pause(isPaused.value)
}

/** 诊断：日志核心实际执行路径（'rust-wasm' / 'ts'）、代次、命令计数、trap 次数、当前行数与最大序号 */
export const getLogSessionDiagnostics = (): LogCoreDiagnostics => stream.diagnostics()
