import { useStorage } from '@/composables/use-storage'
import { LOG_LEVEL } from '@/constant'
import { logRetentionLimit, sourceIPLabelList } from '@/store/settings'
import { activeBackend } from '@/store/setup'
import type { Log, LogWithSeq } from '@/types'
import dayjs from 'dayjs'
import { throttle } from 'lodash'
import { computed, ref, shallowRef, watch } from 'vue'
import { can, core, Core } from './backend'
import { driver } from './driver'
import { createLogBuffer } from './log-buffer'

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

let cancel: (() => void) | undefined
let buffer: ReturnType<typeof createLogBuffer<LogWithSeq>> | undefined

export const initLogs = () => {
  stopLogs()
  if (!can('logStream')) return

  let active = true
  let seq = 1
  let matchers = createSourceIPMatchers()

  const current = createLogBuffer<LogWithSeq>({
    wait: 500,
    throttle,
    isPaused: () => isPaused.value,
    read: () => logs.value,
    write: (next) => (logs.value = next),
    limit: () => logRetentionLimit.value,
  })
  buffer = current

  const stopWatch = watch(
    () => [sourceIPLabelList.value, activeBackend.value],
    () => (matchers = createSourceIPMatchers()),
    { deep: true },
  )

  const subscription = driver().logs.subscribe(logLevel.value, (batch: Log[], reset) => {
    if (!active) return
    if (reset) {
      current.drop()
      logs.value = []
    }
    for (const data of batch) {
      if (isPaused.value) {
        seq++
        continue
      }

      let payload = data.payload
      for (const [regex, label] of matchers) {
        payload = payload.replace(regex, label)
      }

      current.add({
        ...data,
        payload,
        time: dayjs().format('HH:mm:ss'),
        seq: seq++,
      })
    }

    current.schedule()
  })

  cancel = () => {
    active = false
    stopWatch()
    current.drop()
    if (buffer === current) buffer = undefined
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
  buffer?.drop()
  logs.value = []
}

/** 暂停立即冻结显示；恢复时补显示暂停前已收到的批次一次 */
export const togglePaused = () => {
  isPaused.value = !isPaused.value
  if (!isPaused.value) buffer?.resume()
}
