import { isSessionActive } from '@/api/backend-binding'
import { subscribeServerStream } from '@/api/singbox/server-stream'
import { LOG_LEVEL } from '@/constant'
import { LogLevel, StartedService } from '@/gen/daemon/started_service_pb'
import type { Log } from '@/types'
import { captureSingboxSession, trackResource } from './singbox-session'
import type { Subscription } from './types'

const toLogType = (level: LogLevel): Log['type'] => {
  switch (level) {
    case LogLevel.PANIC:
      return LOG_LEVEL.Panic
    case LogLevel.FATAL:
      return LOG_LEVEL.Fatal
    case LogLevel.ERROR:
      return LOG_LEVEL.Error
    case LogLevel.WARN:
      return LOG_LEVEL.Warning
    case LogLevel.DEBUG:
      return LOG_LEVEL.Debug
    case LogLevel.TRACE:
      return LOG_LEVEL.Trace
    default:
      return LOG_LEVEL.Info
  }
}

export const singboxLogLevelFilter = (level?: string): LogLevel | null => {
  switch (level?.toLowerCase()) {
    case 'panic':
      return LogLevel.PANIC
    case 'fatal':
      return LogLevel.FATAL
    case 'error':
      return LogLevel.ERROR
    case 'warning':
    case 'warn':
      return LogLevel.WARN
    case 'debug':
      return LogLevel.DEBUG
    case 'trace':
      return LogLevel.TRACE
    case 'silent':
      return null
    default:
      return LogLevel.INFO
  }
}

export const subscribeSingboxLogs = (
  level: string,
  onBatch: (logs: Log[], reset?: boolean) => void,
): Subscription => {
  const current = captureSingboxSession()

  if (!current) return { close: () => {} }

  const threshold = singboxLogLevelFilter(level)
  let closed = false

  const handle = subscribeServerStream(
    current.backend,
    StartedService.method.subscribeLog,
    {},
    (msg, info) => {
      if (closed || !isSessionActive(current.session)) return

      const reset = msg.reset || (info.first && info.reconnected)
      const batch: Log[] = []

      if (threshold !== null) {
        for (const message of msg.messages) {
          if (message.level > threshold) continue
          batch.push({ type: toLogType(message.level), payload: message.message })
        }
      }

      if (batch.length || reset) onBatch(batch, reset)
    },
  )

  const close = () => {
    if (closed) return
    closed = true
    untrack()
    handle.close()
  }
  const untrack = trackResource(current.session, close)

  return { close }
}
