// 日志 WASM 适配层（beta.8；beta.12 起兼任统一 Rust 日志核心的接入层，见文件末尾）。
// 直接转调 log-card-renderer.ts 的正式导出；未加载、出错或结果不合法时一律回退本文件里的原 TS 逻辑，
// 结果、顺序与 beta.7 一致。
import {
  createLogCore,
  filterLogIndicesWithWasm as filterLogIndicesExport,
  formatLogsForExportWithWasm as formatLogsForExportExport,
  getLogSummarySnapshot as getLogSummarySnapshotExport,
  getLogWasmDiagnostics,
  LOG_CORE_REFRESH_MS,
  summarizeLogTypesWithWasm as summarizeLogTypesExport,
  type LogCoreCommand,
  type LogCoreRecord,
  type LogCoreResult,
} from '@/components/logs/log-card-renderer'
import { toSearchRegex } from '@/helper/search'
import type { LogWithSeq } from '@/types'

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
// token 可选：缺省或失配（非已发布数组、伪造、陈旧、跨代、跨实例）时渲染器内部走原 type/payload 打包路径，
// 加载未就绪、实例已释放或 trap 时返回 null 由下方 TS 承接
export const summarizeLogTypesWithWasm = guard(summarizeLogTypesExport)
const getLogSummarySnapshot = guard(getLogSummarySnapshotExport)

/**
 * beta.14 直读快照凭证（契约「已发布历史的类型与级别摘要」）：对调用方传入的数组当场取证，
 * 与同一数组引用一起交给 WASM 摘要。只有核心最近一次发布、且被活跃实例绑定的那个冻结数组
 * 才能取到凭证（凭证只随发布签发，pending 与暂停期间占号的行从不在发布数组里）；
 * 筛选结果、拷贝、stop/清空后另建的空数组、离页后新实例尚未发布前取不到凭证，按原样走打包路径。
 * 取证与摘要在同一次同步调用内完成，中间不经过任何核心命令，凭证不会跨发布复用。
 */
const summarizePublishedLogTypes = (logs: readonly LogWithSeq[]) =>
  summarizeLogTypesWithWasm(logs, getLogSummarySnapshot(logs) ?? undefined)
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
  const summary = summarizePublishedLogTypes(logs)
  return isSummary(summary) ? summary : summarizeLogTypesTs(logs, levelOrder)
}

// 下拉框选项：类型字典序、级别按给定顺序（未知级别按首次出现排最后），与 beta.7 一致
export const summarizeLogFilterOptions = (logs: LogWithSeq[], levelOrder: readonly string[]) => {
  const summary = summarizePublishedLogTypes(logs)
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

// ==== beta.12 统一日志核心接入（契约：rust/LOG-CORE-CONTRACT.md）====
//
// 单一订阅源：src/assembly/logs.ts 每次 initLogs 只开一条驱动订阅，并经本控制器 open() 一次。
// 控制器内只有一个 createLogCore() 实例；每次新订阅（含级别切换、切换后端）递增 generation，
// 在注册传输回调之前发送 start。订阅门槛、序号、待刷新队列、保留截取与发布时机都由 Rust 决定；
// 调用方只按 cancel → changed → schedule 的顺序执行结果，并按 LOG_CORE_REFRESH_MS 安排 500ms
// lodash throttle（leading/trailing），节流回调发送 flush 并带上执行时的保留上限。
// WASM 未加载、加载失败或运行中 trap 时，createLogCore 内部从 TS 镜像运行同一条命令，
// 调用方拿到的结果与正常路径相同：不丢历史、不重号、不漏当批。本文件只统计实际走了哪条路径。
export {
  createLogCore,
  LOG_CORE_REFRESH_MS,
  type LogCoreCommand,
  type LogCoreRecord,
  type LogCoreResult,
} from '@/components/logs/log-card-renderer'

export interface Throttled {
  (): void
  cancel(): void
}

export type LogCorePath = 'rust-wasm' | 'ts'

export interface LogCoreDiagnostics {
  /** 最近一次有效命令实际执行的核心：Rust WASM 成功提交为 'rust-wasm'，TS 镜像接管为 'ts' */
  core: LogCorePath | 'idle'
  generation: number
  active: boolean
  /** 有效命令计数：Rust 成功提交 / TS 镜像执行（含未加载与 trap 后重跑） */
  dispatches: { rust: number; ts: number }
  /** 运行中 trap（含增量解码失败）后由 TS 镜像重跑的次数 */
  traps: number
  /** 当前发布数组的行数与最大序号 */
  rows: number
  maxSeq: number
}

export interface LogCoreStreamOptions {
  throttle: (fn: () => void, wait: number) => Throttled
  /** flush / 恢复时的保留上限（logRetentionLimit），每次执行时读取 */
  maxRows: () => number
  write: (rows: LogWithSeq[]) => void
  /** 可注入的核心与 WASM 诊断（测试用）；默认使用 log-card-renderer.ts 的正式导出 */
  core?: { dispatch(command: LogCoreCommand): LogCoreResult }
  wasmDiagnostics?: () => { calls: { core: number }; releases: number }
}

export interface LogCoreSubscription {
  readonly generation: number
  /** 传输回调：rows 按传输原顺序，已映射 type、格式化 time、处理 payload，带 wireLevel */
  push(rows: readonly LogCoreRecord[], reset?: boolean): void
  close(): void
}

export const createLogCoreStream = (options: LogCoreStreamOptions) => {
  const core = options.core ?? createLogCore()
  const wasmDiagnostics = options.wasmDiagnostics ?? getLogWasmDiagnostics
  let generation = 0
  let active = false
  let published: LogWithSeq[] = []
  let current: { generation: number; flush: Throttled } | undefined
  const stats = { core: 'idle' as LogCorePath | 'idle', rust: 0, ts: 0, traps: 0 }

  const dispatch = (command: LogCoreCommand, flush: Throttled) => {
    const valid = command.kind === 'start' || (active && command.generation === generation)
    const before = wasmDiagnostics()
    const result = core.dispatch(command)
    if (valid) {
      const after = wasmDiagnostics()
      const tried = after.calls.core > before.calls.core
      const trapped = tried && after.releases > before.releases
      if (tried && !trapped) {
        stats.rust++
        stats.core = 'rust-wasm'
      } else {
        stats.ts++
        stats.core = 'ts'
        if (trapped) stats.traps++
      }
    }
    // 契约顺序：先取消该订阅的 throttle，再更新 Vue 日志，最后安排刷新
    if (result.cancel) flush.cancel()
    if (result.changed) {
      published = result.rows
      options.write(result.rows)
    }
    if (result.schedule) flush()
    return result
  }

  const withCurrent = (run: (generation: number, flush: Throttled) => void) => {
    if (current && active && current.generation === generation) {
      run(current.generation, current.flush)
    }
  }

  return {
    /** 新订阅：递增代次并发送 start；必须在注册传输回调之前调用 */
    open(level: string, paused: boolean): LogCoreSubscription {
      current?.flush.cancel()
      const gen = ++generation
      const flush: Throttled = options.throttle(() => {
        dispatch({ generation: gen, kind: 'flush', maxRows: options.maxRows() }, flush)
      }, LOG_CORE_REFRESH_MS)
      current = { generation: gen, flush }
      active = true
      dispatch({ generation: gen, kind: 'start', level, paused }, flush)
      return {
        generation: gen,
        push(rows, reset) {
          dispatch({ generation: gen, kind: 'batch', rows, reset }, flush)
        },
        close() {
          flush.cancel()
          if (gen !== generation || !active) return
          dispatch({ generation: gen, kind: 'stop' }, flush)
          active = false
          published = []
        },
      }
    },
    /** 暂停立即冻结；恢复时立即发布暂停前已收到的行一次并取消旧调度 */
    pause(paused: boolean) {
      withCurrent((gen, flush) =>
        dispatch({ generation: gen, kind: 'pause', paused, maxRows: options.maxRows() }, flush),
      )
    },
    /** 清空：丢弃历史与待刷新队列，保留序号与订阅 */
    clear() {
      withCurrent((gen, flush) => dispatch({ generation: gen, kind: 'clear' }, flush))
    },
    diagnostics: (): LogCoreDiagnostics => ({
      core: stats.core,
      generation,
      active,
      dispatches: { rust: stats.rust, ts: stats.ts },
      traps: stats.traps,
      rows: published.length,
      maxSeq: published[0]?.seq ?? 0,
    }),
  }
}

export type LogCoreStream = ReturnType<typeof createLogCoreStream>
