// 待显示日志缓冲：新日志先进入 pending，按节流间隔一次性刷到可见列表。
// 规则：清空/重置立即丢弃 pending 并取消已安排的刷新；暂停时不刷出；
// 恢复时把暂停前已收到的 pending 立即补显示一次。暂停期间是否收录由调用方决定。
export interface Throttled {
  (): void
  cancel(): void
}

export interface LogBufferOptions<T> {
  wait: number
  throttle: (fn: () => void, wait: number) => Throttled
  isPaused: () => boolean
  read: () => T[]
  write: (logs: T[]) => void
  limit: () => number
}

export const createLogBuffer = <T>(options: LogBufferOptions<T>) => {
  let pending: T[] = []

  const apply = () => {
    if (options.isPaused()) return
    options.write(pending.concat(options.read()).slice(0, options.limit()))
    pending = []
  }
  const flush = options.throttle(apply, options.wait)

  return {
    /** 最新的在前 */
    add: (item: T) => {
      pending.unshift(item)
    },
    schedule: () => flush(),
    /** 作废尚未显示的批次（清空、重置、停止时调用） */
    drop: () => {
      flush.cancel()
      pending = []
    },
    /** 恢复：立即补显示暂停前已收到的批次，只补一次 */
    resume: () => {
      flush.cancel()
      apply()
    },
  }
}
