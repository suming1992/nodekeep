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

/** 传输层日志行：beta.8 映射后的 type，附 sing-box protobuf 原始 int32 级别 */
export type SingboxLogRow = Log & { wireLevel: number }

// beta.12：订阅门槛统一由 Rust 日志核心判定（rust/LOG-CORE-CONTRACT.md，wireLevel 保留 beta.8
// 对未知枚举的行为），驱动只按传输原顺序转交全部行，不再自行过滤，避免两处各算一遍门槛。
// level 参数保留以兼容 LogsDriver 接口；门槛由 logs.ts 在 start 命令中传给核心。
export const subscribeSingboxLogs = (
  _level: string,
  onBatch: (logs: SingboxLogRow[], reset?: boolean) => void,
): Subscription => {
  const current = captureSingboxSession()

  if (!current) return { close: () => {} }

  let closed = false

  const handle = subscribeServerStream(
    current.backend,
    StartedService.method.subscribeLog,
    {},
    (msg, info) => {
      if (closed || !isSessionActive(current.session)) return

      const reset = msg.reset || (info.first && info.reconnected)
      const batch: SingboxLogRow[] = []

      for (const message of msg.messages) {
        batch.push({
          type: toLogType(message.level),
          payload: message.message,
          wireLevel: message.level,
        })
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
