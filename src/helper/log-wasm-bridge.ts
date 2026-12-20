// 日志 WASM 适配层（beta.8 并行期）。
// 契约函数与 log-card-renderer.ts 的正式导出同名同签名：存在则转调，否则或出错一律返回 null。
// 调用方拿到 null 时走本文件里的原 TS 逻辑，结果、顺序与 beta.7 一致。
// 整合阶段只需把下面的 source 换成对正式导出的直接引用。
import * as logCardRenderer from '@/components/logs/log-card-renderer'
import type { LogWithSeq } from '@/types'

export type LogTypeSummary = { types: string[]; counts: number[] }

type LogWasmExports = {
  filterLogIndicesWithWasm: (logs: LogWithSeq[], selectedType: string) => ArrayLike<number> | null
  summarizeLogTypesWithWasm: (logs: LogWithSeq[]) => LogTypeSummary | null
  formatLogsForExportWithWasm: (logs: LogWithSeq[]) => string | null
}

const source = logCardRenderer as unknown as Partial<LogWasmExports>

const call = <K extends keyof LogWasmExports>(
  name: K,
  ...args: Parameters<LogWasmExports[K]>
): ReturnType<LogWasmExports[K]> | null => {
  try {
    const fn = source[name] as
      ((...input: typeof args) => ReturnType<LogWasmExports[K]>) | undefined
    return typeof fn === 'function' ? (fn(...args) ?? null) : null
  } catch {
    return null
  }
}

export const filterLogIndicesWithWasm = (logs: LogWithSeq[], selectedType: string) =>
  call('filterLogIndicesWithWasm', logs, selectedType)

export const summarizeLogTypesWithWasm = (logs: LogWithSeq[]) =>
  call('summarizeLogTypesWithWasm', logs)

export const formatLogsForExportWithWasm = (logs: LogWithSeq[]) =>
  call('formatLogsForExportWithWasm', logs)

// ---- 原 TS 逻辑（回退路径，语义与 beta.7 相同）----

const matchesType = (log: LogWithSeq, selectedType: string) =>
  log.payload.includes(selectedType) || log.type === selectedType

export const firstPayloadWord = (payload: string) => {
  const index = payload.indexOf(' ')
  return index === -1 ? payload : payload.slice(0, index)
}

export const summarizeLogTypesTs = (logs: LogWithSeq[]): LogTypeSummary => {
  const counts = new Map<string, number>()
  for (const log of logs) {
    const type = firstPayloadWord(log.payload)
    if (type) counts.set(type, (counts.get(type) ?? 0) + 1)
  }
  return { types: [...counts.keys()], counts: [...counts.values()] }
}

export const formatLogsForExportTs = (logs: LogWithSeq[]) =>
  logs
    .map((log) =>
      [log.seq.toString().padEnd(5, ' '), log.time, log.type.padEnd(7, ' '), log.payload].join(
        '\t',
      ),
    )
    .join('\n')

// ---- 调用方入口：先 WASM，结果不可用时回退 TS ----

const toLogsByIndices = (logs: LogWithSeq[], indices: ArrayLike<number> | null) => {
  if (!indices || typeof indices.length !== 'number') return null
  const result: LogWithSeq[] = new Array(indices.length)
  let previous = -1
  for (let i = 0; i < indices.length; i++) {
    const index = indices[i]
    // 必须是升序且不越界的整数，保证原顺序、不重不漏
    if (!Number.isInteger(index) || index <= previous || index >= logs.length) return null
    result[i] = logs[index]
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

const isSummary = (value: LogTypeSummary | null): value is LogTypeSummary =>
  !!value &&
  Array.isArray(value.types) &&
  Array.isArray(value.counts) &&
  value.types.length === value.counts.length &&
  value.types.every((type) => typeof type === 'string' && type !== '')

export const summarizeLogTypes = (logs: LogWithSeq[]): LogTypeSummary => {
  const summary = summarizeLogTypesWithWasm(logs)
  return isSummary(summary) ? summary : summarizeLogTypesTs(logs)
}

// 下拉框选项：类型字典序、级别按给定顺序（未知级别排最后），与 beta.7 一致
export const summarizeLogFilterOptions = (logs: LogWithSeq[], levelOrder: readonly string[]) => {
  const levels = new Set<string>()
  for (const log of logs) if (log.type) levels.add(log.type)
  const rank = (level: string) => {
    const index = levelOrder.indexOf(level)
    return index === -1 ? 99 : index
  }
  return {
    levels: [...levels].sort((a, b) => rank(a) - rank(b)),
    types: [...summarizeLogTypes(logs).types].sort(),
  }
}

export const formatLogsForExport = (logs: LogWithSeq[]) => {
  const text = formatLogsForExportWithWasm(logs)
  return typeof text === 'string' ? text : formatLogsForExportTs(logs)
}
