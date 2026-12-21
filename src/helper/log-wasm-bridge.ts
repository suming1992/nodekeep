// 日志 WASM 适配层（beta.8，beta.12 起兼任日志会话核心接入层，见文件末尾接口说明）。
// 直接转调 log-card-renderer.ts 的正式导出；未加载、出错或结果不合法时一律回退本文件里的原 TS 逻辑，
// 结果、顺序与 beta.7 一致。
import {
  filterLogIndicesWithWasm as filterLogIndicesExport,
  formatLogsForExportWithWasm as formatLogsForExportExport,
  summarizeLogTypesWithWasm as summarizeLogTypesExport,
} from '@/components/logs/log-card-renderer'
import { toSearchRegex } from '@/helper/search'
import type { Log, LogWithSeq } from '@/types'

// types：首空格前的分类，去重后字典序；counts：级别计数，按级别顺序迭代（未知级别按首次出现排最后）
export type LogTypeSummary = { types: string[]; counts: Record<string, number> }

const guard =
  <A extends unknown[], R>(fn: (...args: A) => R | null | undefined) =>
  (...args: A): R | null => {
    try {
      return fn(...args) ?? null
    } catch {
      return null
    }
  }

export const filterLogIndicesWithWasm = guard(filterLogIndicesExport)
export const summarizeLogTypesWithWasm = guard(summarizeLogTypesExport)
export const formatLogsForExportWithWasm = guard(formatLogsForExportExport)

// ---- 原 TS 逻辑（回退路径，语义与 beta.7 相同）----

const matchesType = (log: LogWithSeq, selectedType: string) =>
  log.payload.includes(selectedType) || log.type === selectedType

export const firstPayloadWord = (payload: string) => {
  const index = payload.indexOf(' ')
  return index === -1 ? payload : payload.slice(0, index)
}

const sortLevels = (levels: Iterable<string>, levelOrder: readonly string[]) => {
  const rank = (level: string) => {
    const index = levelOrder.indexOf(level)
    return index === -1 ? 99 : index
  }
  return [...levels].sort((a, b) => rank(a) - rank(b))
}

// 返回级别数组以保留顺序：普通对象会把 "12" 这类数字键提前枚举
const summarizeTs = (logs: readonly LogWithSeq[], levelOrder: readonly string[]) => {
  const types = new Set<string>()
  const levelCounts = new Map<string, number>()
  for (const log of logs) {
    const type = firstPayloadWord(log.payload)
    if (type) types.add(type)
    if (log.type) levelCounts.set(log.type, (levelCounts.get(log.type) ?? 0) + 1)
  }
  const levels = sortLevels(levelCounts.keys(), levelOrder)
  const counts: Record<string, number> = Object.create(null)
  for (const level of levels) counts[level] = levelCounts.get(level)!
  return { types: [...types].sort(), levels, counts }
}

export const summarizeLogTypesTs = (
  logs: readonly LogWithSeq[],
  levelOrder: readonly string[],
): LogTypeSummary => {
  const { types, counts } = summarizeTs(logs, levelOrder)
  return { types, counts }
}

export const formatLogsForExportTs = (logs: readonly LogWithSeq[]) =>
  logs
    .map((log) =>
      [log.seq.toString().padEnd(5, ' '), log.time, log.type.padEnd(7, ' '), log.payload].join(
        '\t',
      ),
    )
    .join('\n')

// ---- 调用方入口：先 WASM，结果不可用时回退 TS ----

const toLogsByIndices = (logs: LogWithSeq[], indices: readonly number[] | null) => {
  if (!Array.isArray(indices)) return null
  const result: LogWithSeq[] = new Array(indices.length)
  let previous = -1
  for (let i = 0; i < indices.length; i++) {
    const index = indices[i]
    // 必须是升序且不越界的整数，保证原顺序、不重不漏
    if (!Number.isInteger(index) || index <= previous || index >= logs.length) return null
    result[i] = logs[index]!
    previous = index
  }
  return result
}

export const filterLogsByType = (logs: LogWithSeq[], selectedType: string): LogWithSeq[] => {
  if (!selectedType) return logs
  return (
    toLogsByIndices(logs, filterLogIndicesWithWasm(logs, selectedType)) ??
    logs.filter((log) => matchesType(log, selectedType))
  )
}

const isPlainObject = (value: unknown): value is Record<string, unknown> => {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return false
  const proto = Object.getPrototypeOf(value)
  return proto === null || proto === Object.prototype
}

const isSummary = (value: unknown): value is LogTypeSummary => {
  if (!value || typeof value !== 'object') return false
  const { types, counts } = value as Partial<LogTypeSummary>
  return (
    Array.isArray(types) &&
    types.every((type) => typeof type === 'string' && type !== '') &&
    isPlainObject(counts) &&
    Object.keys(counts).every((level) => {
      const count = counts[level]
      return level !== '' && typeof count === 'number' && Number.isFinite(count) && count >= 0
    })
  )
}

export const summarizeLogTypes = (
  logs: readonly LogWithSeq[],
  levelOrder: readonly string[],
): LogTypeSummary => {
  const summary = summarizeLogTypesWithWasm(logs)
  return isSummary(summary) ? summary : summarizeLogTypesTs(logs, levelOrder)
}

// 下拉框选项：类型字典序、级别按给定顺序（未知级别按首次出现排最后），与 beta.7 一致
export const summarizeLogFilterOptions = (logs: LogWithSeq[], levelOrder: readonly string[]) => {
  const summary = summarizeLogTypesWithWasm(logs)
  if (!isSummary(summary)) {
    const { types, levels } = summarizeTs(logs, levelOrder)
    return { levels, types }
  }
  return {
    // WASM 的 counts 已按级别顺序迭代；稳定排序只为与给定级别顺序对齐，不改变未知级别的先后
    levels: sortLevels(Object.keys(summary.counts), levelOrder),
    types: [...summary.types].sort(),
  }
}

export const formatLogsForExport = (logs: LogWithSeq[]) => {
  const text = formatLogsForExportWithWasm(logs)
  return typeof text === 'string' ? text : formatLogsForExportTs(logs)
}

// ---- 页面可见集（只影响显示，不影响缓冲与导出）----

/**
 * 页面可见日志：类型/级别筛选（WASM 索引，不可用回退 TS）→ 正则搜索 → 正则隐藏，一次遍历。
 * hideFilter 传空串表示未启用隐藏。无任何筛选时原样返回 logs，不拷贝。
 * 注意：这里是「页面搜索隐藏」，与订阅阈值（驱动层，先过滤再编号）、全量导出（已接纳缓冲）互不影响。
 */
export const selectVisibleLogs = (
  logs: LogWithSeq[],
  typeFilter: string,
  searchFilter: string,
  hideFilter: string,
): LogWithSeq[] => {
  const typed = filterLogsByType(logs, typeFilter)
  const searchRegex = searchFilter ? toSearchRegex(searchFilter) : null
  const hideRegex = hideFilter ? toSearchRegex(hideFilter) : null

  if (!searchRegex && !hideRegex) return typed

  return typed.filter((log) => {
    const fields = [log.payload, log.time, log.type]
    if (searchRegex && !searchRegex.testAny(fields)) return false
    return !hideRegex?.testAny(fields)
  })
}

// ==== beta.12 日志会话核心接口（单一订阅源 + 可插拔核心 + TS 故障降级）====
//
// 数据流（每个后端会话只有一条订阅，见 src/assembly/logs.ts）：
//   驱动层按订阅阈值过滤（singbox-logs.ts，silent 不收）→ 会话：暂停中只占号；否则打 IP 标签、盖 HH:mm:ss
//   → LogCore 编号入 pending → 500ms 节流 flush：pending（最新在前）+ rows，按保留上限截断 → logs.value
// 编号语义：每次 initLogs（新会话/切换订阅级别/切换后端）从 1 开始；重连首包 reset 与「清空」只清数据，
//   序号继续递增；暂停期间收到的日志占用序号但不入库；被上限淘汰的序号不复用。
// 淘汰语义：flush 时 pending.concat(rows).slice(0, end)，end 由会话按 Array.prototype.slice 规则
//   归一化为 [0, total] 的整数后传入（上限调小时，已显示的行到下一次 flush 才截断，与 beta.8 一致）。
// 降级语义：Rust 核心任一调用抛错（含 WebAssembly.RuntimeError trap）或返回值不合法时，会话用
//   「上次成功 flush 的 rows + 当时的 nextSeq」作为基线新建 TS 核心，重放基线之后的操作日志，
//   再继续当前操作；不丢已接收历史、不重号，本页面生命周期内不再使用该提供者。

/** 已通过订阅阈值、已打 IP 标签、已盖时间的日志，尚未编号 */
export type AdmittedLog = Log & { time: string }

/** 核心状态导出/导入格式（rows、pending 均为最新在前） */
export interface LogCoreSnapshot {
  readonly version: 1
  readonly nextSeq: number
  readonly rows: readonly LogWithSeq[]
  readonly pending: readonly LogWithSeq[]
}

/**
 * 日志核心契约。TS 实现见 createTsLogCore（beta.8 原逻辑）；架构师的 Rust 核心实现同一契约后
 * 通过 setLogCoreProvider 注册。所有方法同步；抛错即视为故障。
 */
export interface LogCore {
  readonly kind: string
  /** 依次编号放入 pending（最新在前），返回编号后的 nextSeq（= 调用前 nextSeq + batch.length） */
  ingest(batch: readonly AdmittedLog[]): number
  /** 暂停期间：只消耗 count 个序号，不入库；返回新的 nextSeq */
  skip(count: number): number
  /** 合并 pending 到 rows 前端并截断为前 end 条（end 已归一化），清空 pending，返回 rows（最新在前） */
  flush(end: number): readonly LogWithSeq[]
  /** 清空 rows 与 pending（清空按钮、重连 reset）；序号不回退 */
  clear(): void
  /** 只作废 pending（节流内未显示的批次） */
  dropPending(): void
  exportState(): LogCoreSnapshot
  dispose(): void
}

export type LogCoreProvider = (snapshot?: LogCoreSnapshot) => LogCore | null

/** beta.8 原逻辑的 TS 核心；也是故障降级目标 */
export const createTsLogCore = (snapshot?: LogCoreSnapshot): LogCore => {
  let nextSeq = snapshot?.nextSeq ?? 1
  let rows: LogWithSeq[] = snapshot ? [...snapshot.rows] : []
  let pending: LogWithSeq[] = snapshot ? [...snapshot.pending] : []
  return {
    kind: 'ts',
    ingest(batch) {
      for (const log of batch) pending.unshift({ ...log, seq: nextSeq++ })
      return nextSeq
    },
    skip(count) {
      nextSeq += count
      return nextSeq
    },
    flush(end) {
      rows = pending.concat(rows).slice(0, end)
      pending = []
      return rows
    },
    clear() {
      rows = []
      pending = []
    },
    dropPending() {
      pending = []
    },
    exportState: () => ({ version: 1, nextSeq, rows: [...rows], pending: [...pending] }),
    dispose() {
      rows = []
      pending = []
    },
  }
}

let logCoreProvider: LogCoreProvider | null = null
let logCoreProviderFailed = false

/** 注册首选核心（Rust）；传 null 恢复为纯 TS。重新注册会清除之前的故障标记 */
export const setLogCoreProvider = (provider: LogCoreProvider | null) => {
  logCoreProvider = provider
  logCoreProviderFailed = false
}

const markProviderFailed = () => {
  logCoreProviderFailed = true
}

/** 取首选核心；未注册、已故障、创建抛错或返回空时回退 TS 核心 */
export const createPreferredLogCore = (): LogCore => {
  if (logCoreProvider && !logCoreProviderFailed) {
    try {
      const core = logCoreProvider()
      if (core) return core
    } catch {
      markProviderFailed()
    }
  }
  return createTsLogCore()
}

/** Array.prototype.slice(0, limit) 的 end 归一化：返回 [0, total] 内的整数 */
export const resolveSliceEnd = (total: number, limit: unknown) => {
  const n = Number(limit)
  const int = Number.isNaN(n) ? 0 : Math.trunc(n)
  if (int < 0) return Math.max(total + int, 0)
  return Math.min(int, total)
}

export interface Throttled {
  (): void
  cancel(): void
}

export interface LogSessionOptions {
  wait: number
  throttle: (fn: () => void, wait: number) => Throttled
  isPaused: () => boolean
  limit: () => number
  write: (rows: LogWithSeq[]) => void
  core?: LogCore
}

export interface LogSessionDiagnostics {
  core: string
  fallbacks: number
  lastFault: string | null
  nextSeq: number
}

type JournalOp = { kind: 'ingest'; batch: AdmittedLog[] } | { kind: 'skip'; count: number }

/**
 * 单一订阅源的日志会话：订阅回调只调用 receive；页面卸载不影响会话。
 * 节流、暂停、清空、恢复补一次的时序与 beta.8 src/assembly/log-buffer.ts 相同。
 */
export const createLogSession = (options: LogSessionOptions) => {
  let core = options.core ?? createTsLogCore()
  let fallbacks = 0
  let lastFault: string | null = null
  // 降级基线：上次成功 flush（或清空）后的 rows 与 nextSeq，以及其后的操作日志
  let baseRows: LogWithSeq[] = []
  let baseSeq = 1
  let journal: JournalOp[] = []
  let pendingCount = 0
  let nextSeq = baseSeq
  let stopped = false

  const fallback = (error: unknown) => {
    lastFault = error instanceof Error ? `${error.name}: ${error.message}` : String(error)
    fallbacks++
    if (core.kind !== 'ts') markProviderFailed()
    try {
      core.dispose()
    } catch {
      // 已 trap 的实例可能连 dispose 也失败，忽略
    }
    const ts = createTsLogCore({ version: 1, nextSeq: baseSeq, rows: baseRows, pending: [] })
    for (const op of journal) {
      if (op.kind === 'ingest') ts.ingest(op.batch)
      else ts.skip(op.count)
    }
    core = ts
  }

  // 调用核心；故障（抛错或结果不合法）时降级到 TS 核心并在其上重做（TS 核心不再降级）
  const guarded = <R>(fn: (c: LogCore) => R, valid: (r: R) => boolean): R => {
    if (core.kind !== 'ts') {
      try {
        const result = fn(core)
        if (valid(result)) return result
        throw new Error(`invalid ${core.kind} core result`)
      } catch (error) {
        fallback(error)
      }
    }
    return fn(core)
  }

  // 编号操作：先记入操作日志再调用核心；故障时 fallback 已按日志重放了本操作，无需重做
  const record = (op: JournalOp, invoke: (c: LogCore) => number) => {
    journal.push(op)
    nextSeq += op.kind === 'ingest' ? op.batch.length : op.count
    if (op.kind === 'ingest') pendingCount += op.batch.length
    if (core.kind === 'ts') {
      invoke(core)
      return
    }
    try {
      const result = invoke(core)
      if (result !== nextSeq) throw new Error(`invalid ${core.kind} core seq ${result}`)
    } catch (error) {
      fallback(error)
    }
  }

  const resetBase = () => {
    baseRows = []
    baseSeq = nextSeq
    journal = []
    pendingCount = 0
  }

  const apply = () => {
    if (stopped || options.isPaused()) return
    const end = resolveSliceEnd(pendingCount + baseRows.length, options.limit())
    const rows = guarded(
      (c) => c.flush(end),
      (r) =>
        Array.isArray(r) && r.length === end && (r.length < 2 || r[0]!.seq > r[r.length - 1]!.seq),
    ) as LogWithSeq[]
    resetBase()
    baseRows = rows
    options.write(rows)
  }
  const flush = options.throttle(apply, options.wait)

  const drop = () => {
    flush.cancel()
    guarded(
      (c) => c.clear(),
      () => true,
    )
    resetBase()
  }

  return {
    /** 订阅回调：batch 已由驱动按订阅阈值过滤 */
    receive(
      batch: readonly Log[],
      reset: boolean | undefined,
      label: (payload: string) => string,
      now: () => string,
    ) {
      if (stopped) return
      if (reset) {
        drop()
        options.write([])
      }
      if (batch.length) {
        if (options.isPaused()) {
          const count = batch.length
          record({ kind: 'skip', count }, (c) => c.skip(count))
        } else {
          const admitted: AdmittedLog[] = batch.map((data) => ({
            ...data,
            payload: label(data.payload),
            time: now(),
          }))
          record({ kind: 'ingest', batch: admitted }, (c) => c.ingest(admitted))
        }
      }
      flush()
    },
    /** 清空：作废未显示批次，不重启订阅、不通知内核 */
    clear() {
      drop()
      options.write([])
    },
    /** 恢复：立即补显示暂停前已收到的批次，只补一次 */
    resume() {
      flush.cancel()
      apply()
    },
    stop() {
      if (stopped) return
      flush.cancel()
      stopped = true
      try {
        core.dispose()
      } catch {
        // ignore
      }
    },
    /** 诊断/迁移：导出当前核心状态 */
    exportState: (): LogCoreSnapshot => core.exportState(),
    diagnostics: (): LogSessionDiagnostics => ({
      core: core.kind,
      fallbacks,
      lastFault,
      nextSeq,
    }),
  }
}

export type LogSession = ReturnType<typeof createLogSession>
