// 日志 WASM 适配层（beta.8）。
// 直接转调 log-card-renderer.ts 的正式导出；未加载、出错或结果不合法时一律回退本文件里的原 TS 逻辑，
// 结果、顺序与 beta.7 一致。
import {
  filterLogIndicesWithWasm as filterLogIndicesExport,
  formatLogsForExportWithWasm as formatLogsForExportExport,
  summarizeLogTypesWithWasm as summarizeLogTypesExport,
} from '@/components/logs/log-card-renderer'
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
