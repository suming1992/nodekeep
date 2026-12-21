import { getSearchTextParts } from '@/helper/search'
import type { Log, LogWithSeq } from '@/types'
import {
  createTextVNode,
  defineComponent,
  h,
  inject,
  provide,
  shallowRef,
  watch,
  type InjectionKey,
  type PropType,
  type VNode,
} from 'vue'
import wasmUrl from './log-card-render.wasm?url&no-inline'

type Exports = {
  memory: WebAssembly.Memory
  prepare_log_card: (words: number) => number
  render_log_card: (seq: number) => void
  release_log_cards: () => void
  filter_log_indices: () => number
  summarize_log_types: () => number
  summarize_log_history: (generation: number, revision: bigint) => number
  format_logs_for_export: () => number
  log_operation_output: () => number
  restore_log_core: (generation: number) => void
  apply_log_core: (kind: number, generation: number, limit: number, hasLimit: number) => number
  fail_log_operation: () => never
}

type LogSummaryPublication = {
  token: symbol
  rows: readonly LogWithSeq[]
  generation: number
  revision: bigint
}

type Renderer = {
  render: (log: LogWithSeq, filter: string) => VNode
  wasm: Exports
  release: () => void
  coreOwner?: symbol
  publication?: LogSummaryPublication
}

type Operation = 'render' | 'filter' | 'summarize' | 'export' | 'core'
const current = shallowRef<Renderer>()
const calls: Record<Operation, number> = { render: 0, filter: 0, summarize: 0, export: 0, core: 0 }
const coreCounts = { batches: 0, admitted: 0 }
const summaryCounts = {
  summarizeDirectHits: 0,
  summarizePackedCalls: 0,
  summarizePackedBytes: 0,
  summarizeMismatches: 0,
}
let instances = 0
let releases = 0
let forcedFailure: Operation | null = null

export const getLogWasmDiagnostics = () => ({
  instances,
  releases,
  calls: { ...calls },
  core: { ...coreCounts },
  ...summaryCounts,
  memoryBytes: current.value?.wasm.memory.buffer.byteLength ?? 0,
})

export const setLogWasmForcedFailure = (operation: Operation | null) => {
  forcedFailure = operation
}

const tags = ['div', 'span', 'mark'] as const
const rendererKey = Symbol() as InjectionKey<(log: LogWithSeq, filter: string) => VNode | undefined>

const readText = (units: Uint16Array) => {
  // Preserve isolated surrogates and BOMs as well as ordinary UTF-16 text.
  let text = ''
  for (let index = 0; index < units.length; index += 8192) {
    text += String.fromCharCode(...units.subarray(index, index + 8192))
  }
  return text
}

const prepareInput = (wasm: Exports, words: number) => {
  // Cap the input before allocation and before Rust's wasm32 length can wrap.
  if (words > 8 * 1024 * 1024) throw new RangeError('Log WASM input exceeds memory limit')
  const ptr = wasm.prepare_log_card(words)
  const input = new Uint16Array(wasm.memory.buffer, ptr, words)
  let offset = 0
  const number = (value: number) => {
    input[offset++] = value & 0xffff
    input[offset++] = value >>> 16
  }
  return {
    number,
    flag(value: boolean) {
      input[offset++] = Number(value)
    },
    text(value: string) {
      number(value.length)
      for (let index = 0; index < value.length; index++) input[offset++] = value.charCodeAt(index)
    },
  }
}

const loadRenderer = async (signal: AbortSignal): Promise<Renderer> => {
  const response = await fetch(wasmUrl, { signal })
  if (!response.ok) throw new Error('Unable to load the log card renderer')
  const bytes = await response.arrayBuffer()
  signal.throwIfAborted()

  const decoder = new TextDecoder()
  type Frame = { tag: (typeof tags)[number]; className: string; width: number; children: VNode[] }
  let frames: Frame[] = []
  let roots: VNode[] = []
  const append = (node: VNode) => (frames.at(-1)?.children ?? roots).push(node)
  const readLiteral = (ptr: number, len: number) =>
    decoder.decode(new Uint8Array(wasm.memory.buffer, ptr, len))

  const { instance } = await WebAssembly.instantiate(bytes, {
    env: {
      open_node(tag: number, ptr: number, len: number, width: number) {
        const name = tags[tag]
        if (!name) throw new Error('Invalid log card node')
        frames.push({ tag: name, className: readLiteral(ptr, len), width, children: [] })
      },
      close_node() {
        const frame = frames.pop()
        if (!frame) throw new Error('Unbalanced log card nodes')
        append(
          h(
            frame.tag,
            {
              class: frame.className,
              style: frame.width ? { minWidth: `${frame.width / 100}em` } : undefined,
            },
            frame.children,
          ),
        )
      },
      literal_text(ptr: number, len: number) {
        append(createTextVNode(readLiteral(ptr, len)))
      },
      log_text(ptr: number, len: number) {
        append(createTextVNode(readText(new Uint16Array(wasm.memory.buffer, ptr, len))))
      },
    },
  })
  const wasm = instance.exports as unknown as Exports
  instances++
  return {
    wasm,
    render(log, filter) {
      const fields = [log.type, log.time, log.payload].map((value) =>
        getSearchTextParts(value, filter),
      )
      // Keep UTF-16 code units so regex ranges and even split surrogate pairs match Vue.
      let words = 2 + log.type.length
      for (const parts of fields) {
        words += 2
        for (const part of parts) words += 3 + part.text.length
      }
      const { number, flag, text } = prepareInput(wasm, words)
      text(log.type)
      for (const parts of fields) {
        number(parts.length)
        for (const part of parts) {
          flag(part.matched)
          text(part.text)
        }
      }

      try {
        calls.render++
        wasm.render_log_card(log.seq)
        const root = roots[0]
        if (!root || roots.length !== 1 || frames.length) throw new Error('Incomplete log card')
        return root
      } finally {
        frames = []
        roots = []
      }
    },
    release() {
      wasm.release_log_cards()
    },
  }
}

const releaseRenderer = (renderer: Renderer | undefined) => {
  if (!renderer) return
  renderer.publication = undefined
  if (current.value === renderer) current.value = undefined
  releases++
  try {
    renderer.release()
  } catch {
    // The instance is discarded even when an export traps.
  }
}

const withRenderer = <T>(operation: Operation, run: (renderer: Renderer) => T): T | null => {
  const renderer = current.value
  if (!renderer) return null
  if (operation === 'core') calls.core++
  try {
    if (forcedFailure === operation && operation !== 'core') renderer.wasm.fail_log_operation()
    const result = run(renderer)
    // For the core, trap after Rust applied the command but before the TS commit.
    if (forcedFailure === operation && operation === 'core') renderer.wasm.fail_log_operation()
    return result
  } catch {
    releaseRenderer(renderer)
    return null
  }
}

const operationOutput = (wasm: Exports, words: number) =>
  new Uint16Array(wasm.memory.buffer, wasm.log_operation_output(), words)

const packLogTypes = (wasm: Exports, logs: readonly LogWithSeq[], selected?: string) => {
  let words = 2
  if (selected !== undefined) words += 2 + selected.length
  for (const log of logs) words += 4 + log.type.length + log.payload.length
  const { number, text } = prepareInput(wasm, words)
  if (selected !== undefined) text(selected)
  number(logs.length)
  for (const log of logs) {
    text(log.type)
    text(log.payload)
  }
  return words * Uint16Array.BYTES_PER_ELEMENT
}

export const filterLogIndicesWithWasm = (
  logs: readonly LogWithSeq[],
  selectedType: string,
): number[] | null =>
  withRenderer('filter', ({ wasm }) => {
    packLogTypes(wasm, logs, selectedType)
    calls.filter++
    const result = operationOutput(wasm, wasm.filter_log_indices())
    const indices: number[] = []
    for (let offset = 0; offset < result.length; offset += 2) {
      indices.push(result[offset]! + result[offset + 1]! * 65536)
    }
    return indices
  })

export const getLogSummarySnapshot = (logs: readonly LogWithSeq[]): symbol | undefined => {
  const publication = current.value?.publication
  return publication?.rows === logs ? publication.token : undefined
}

export const summarizeLogTypesWithWasm = (
  logs: readonly LogWithSeq[],
  token?: symbol,
): { types: string[]; counts: Record<string, number> } | null =>
  withRenderer('summarize', ({ wasm, publication }) => {
    let words = 0
    if (token !== undefined) {
      if (publication?.token === token && publication.rows === logs) {
        calls.summarize++
        words = wasm.summarize_log_history(publication.generation, publication.revision)
      }
      if (words === 0) summaryCounts.summarizeMismatches++
      else summaryCounts.summarizeDirectHits++
    }
    if (words === 0) {
      summaryCounts.summarizePackedBytes += packLogTypes(wasm, logs)
      summaryCounts.summarizePackedCalls++
      calls.summarize++
      words = wasm.summarize_log_types()
    }
    const result = operationOutput(wasm, words)
    let offset = 0
    const number = () => {
      const value = result[offset]! + result[offset + 1]! * 65536
      offset += 2
      return value
    }
    const text = () => {
      const length = number()
      const value = readText(result.subarray(offset, offset + length))
      offset += length
      return value
    }
    const types = Array.from({ length: number() }, text)
    const counts: Record<string, number> = Object.create(null)
    const levels = Array.from({ length: number() }, () => {
      const level = text()
      counts[level] = number()
      return level
    })
    if (Object.keys(counts).every((key, index) => key === levels[index])) return { types, counts }
    // Object enumeration puts numeric keys first. Preserve Rust's ordering for these levels.
    return {
      types,
      counts: new Proxy(counts, {
        ownKeys(target) {
          return [
            ...new Set([
              ...levels.filter((key) => Object.hasOwn(target, key)),
              ...Reflect.ownKeys(target),
            ]),
          ]
        },
      }),
    }
  })

export const formatLogsForExportWithWasm = (logs: readonly LogWithSeq[]): string | null =>
  withRenderer('export', ({ wasm }) => {
    // Reuse bounded buffers across batches. A single long row can occupy a batch.
    const chunks: string[] = []
    let start = 0
    do {
      let end = start
      let words = 3
      const sequences: string[] = []
      while (end < logs.length) {
        const log = logs[end]!
        const seq = log.seq.toString()
        const size = 8 + seq.length + log.time.length + log.type.length + log.payload.length
        if (end > start && words + size > 32 * 1024) break
        sequences.push(seq)
        words += size
        end++
      }
      const { number, flag, text } = prepareInput(wasm, words)
      flag(start > 0)
      number(end - start)
      for (let index = start; index < end; index++) {
        const log = logs[index]!
        text(sequences[index - start]!)
        text(log.time)
        text(log.type)
        text(log.payload)
      }
      calls.export++
      chunks.push(readText(operationOutput(wasm, wasm.format_logs_for_export())))
      start = end
    } while (start < logs.length)
    return chunks.join('')
  })

export const LOG_CORE_REFRESH_MS = 500
const DEFAULT_MAX_ROWS = 1000
const CORE_LEVELS = ['panic', 'fatal', 'error', 'warning', 'info', 'debug', 'trace']

export type LogCoreRecord = Readonly<Log & { time: string; wireLevel?: number }>
export type LogCoreCommand = { generation: number } & (
  | { kind: 'start'; level?: string; paused?: boolean }
  | { kind: 'batch'; rows: readonly LogCoreRecord[]; reset?: boolean }
  | { kind: 'flush'; maxRows?: number }
  | { kind: 'pause'; paused: boolean; maxRows?: number }
  | { kind: 'clear' }
  | { kind: 'stop' }
)

export type LogCoreResult = {
  rows: LogWithSeq[]
  changed: boolean
  schedule: boolean
  cancel: boolean
}

type LogCoreSnapshot = {
  generation: number
  active: boolean
  paused: boolean
  level: string
  maxSeq: number
  // Oldest first for cheap append. Only a publish constructs the newest-first view.
  pending: LogWithSeq[]
  rows: LogWithSeq[]
}

type CoreDelta = {
  dropped: boolean
  schedule: boolean
  cancel: boolean
  retained: number | null
  maxSeq: number
  admitted: LogWithSeq[]
  revision: bigint
}

const coreCommandId = { start: 0, batch: 1, flush: 2, pause: 3, clear: 4, stop: 5 }
const rowWords = ({ type, time, payload }: LogCoreRecord) =>
  6 + type.length + time.length + payload.length

type CoreInput = ReturnType<typeof prepareInput>
const packRow = (input: CoreInput, row: LogCoreRecord) => {
  input.text(row.type)
  input.text(row.time)
  input.text(row.payload)
}

const packSequence = (input: CoreInput, seq: number) => {
  input.number(seq)
  input.number(Math.floor(seq / 2 ** 32))
}

const restoreCore = (wasm: Exports, snapshot: LogCoreSnapshot) => {
  let words = 12 + snapshot.level.length
  for (const rows of [snapshot.pending, snapshot.rows]) {
    for (const row of rows) words += 4 + rowWords(row)
  }
  const input = prepareInput(wasm, words)
  input.flag(snapshot.active)
  input.flag(snapshot.paused)
  input.text(snapshot.level)
  packSequence(input, snapshot.maxSeq)
  for (const rows of [snapshot.pending, snapshot.rows]) {
    input.number(rows.length)
    for (const row of rows) {
      packSequence(input, row.seq)
      packRow(input, row)
    }
  }
  wasm.restore_log_core(snapshot.generation)
}

const toLogRow = ({ type, time, payload }: LogCoreRecord, seq: number): LogWithSeq =>
  Object.freeze({ type, time, payload, seq })

const runCore = (wasm: Exports, command: LogCoreCommand): CoreDelta => {
  switch (command.kind) {
    case 'start': {
      const level = command.level ?? 'info'
      const input = prepareInput(wasm, 3 + level.length)
      input.flag(command.paused ?? false)
      input.text(level)
      break
    }
    case 'batch': {
      let words = 3
      for (const row of command.rows) {
        words += rowWords(row) + (row.wireLevel === undefined ? 1 : 3)
      }
      const input = prepareInput(wasm, words)
      input.flag(command.reset ?? false)
      input.number(command.rows.length)
      for (const row of command.rows) {
        packRow(input, row)
        input.flag(row.wireLevel !== undefined)
        if (row.wireLevel !== undefined) input.number(row.wireLevel)
      }
      break
    }
    case 'pause':
      prepareInput(wasm, 1).flag(command.paused)
      break
    default:
      prepareInput(wasm, 0)
  }
  const limit = 'maxRows' in command ? command.maxRows : undefined
  const words = wasm.apply_log_core(
    coreCommandId[command.kind],
    command.generation,
    limit ?? 0,
    Number(limit !== undefined),
  )
  if (words < 14 || (words - 14) % 6 !== 0) throw new Error('Invalid log core delta')
  const result = operationOutput(wasm, words)
  const number = (offset: number) => result[offset]! + result[offset + 1]! * 65536
  const sequence = (offset: number) => number(offset) + number(offset + 2) * 2 ** 32
  const admitted: LogWithSeq[] = []
  for (let offset = 14; offset < words; offset += 6) {
    const row = command.kind === 'batch' && command.rows[number(offset)]
    if (!row) throw new Error('Invalid log core row index')
    admitted.push(toLogRow(row, sequence(offset + 2)))
  }
  return {
    dropped: result[0] === 1,
    schedule: result[1] === 1,
    cancel: result[2] === 1,
    retained: result[3] === 1 ? number(8) : null,
    maxSeq: sequence(4),
    revision: BigInt(number(10)) | (BigInt(number(12)) << 32n),
    admitted,
  }
}

const runCoreFallback = (snapshot: LogCoreSnapshot, command: LogCoreCommand): CoreDelta => {
  const delta: CoreDelta = {
    dropped: false,
    schedule: false,
    cancel: false,
    retained: null,
    maxSeq: snapshot.maxSeq,
    admitted: [],
    revision: 0n,
  }
  switch (command.kind) {
    case 'start':
    case 'clear':
    case 'stop':
      delta.dropped = delta.cancel = true
      if (command.kind === 'start') delta.maxSeq = 0
      break
    case 'batch': {
      delta.dropped = delta.cancel = delta.schedule = command.reset ?? false
      const level = snapshot.level.toLowerCase()
      if (level === 'silent') break
      const threshold = level === 'warn' ? 3 : CORE_LEVELS.indexOf(level)
      for (const row of command.rows) {
        const rank = CORE_LEVELS.indexOf(row.type)
        const wire = row.wireLevel === undefined ? (rank < 0 ? 4 : rank) : row.wireLevel | 0
        if (wire > (threshold < 0 ? 4 : threshold)) continue
        if (row.wireLevel === undefined && row.type === 'silent') continue
        delta.schedule = true
        delta.maxSeq = Math.min(delta.maxSeq + 1, Number.MAX_SAFE_INTEGER)
        if (!snapshot.paused) delta.admitted.push(toLogRow(row, delta.maxSeq))
      }
      break
    }
    case 'pause':
    case 'flush': {
      if (command.kind === 'pause') {
        if (command.paused || !snapshot.paused) break
        delta.cancel = true
      } else if (snapshot.paused) break
      const total = snapshot.rows.length + snapshot.pending.length
      const limit = Math.trunc(command.maxRows ?? DEFAULT_MAX_ROWS) || 0
      delta.retained = limit < 0 ? Math.max(0, total + limit) : Math.min(total, limit)
      break
    }
  }
  return delta
}

export const createLogCore = (): { dispatch(command: LogCoreCommand): LogCoreResult } => {
  const owner = Symbol()
  const snapshot: LogCoreSnapshot = {
    generation: 0,
    active: false,
    paused: false,
    level: 'info',
    maxSeq: 0,
    pending: [],
    rows: [],
  }
  return {
    dispatch(command) {
      const { generation, kind } = command
      if (
        !Number.isSafeInteger(generation) ||
        (kind === 'start'
          ? generation <= snapshot.generation
          : !snapshot.active || generation !== snapshot.generation)
      ) {
        return { rows: snapshot.rows, changed: false, schedule: false, cancel: false }
      }
      // Only the current synchronous command can be in doubt. The mirror still contains
      // the last good commit while Rust runs, including while its result is decoded.
      const committed = withRenderer('core', (renderer) => {
        if (renderer.coreOwner !== owner) {
          renderer.publication = undefined
          restoreCore(renderer.wasm, snapshot)
          renderer.coreOwner = owner
        }
        const delta = runCore(renderer.wasm, command)
        const publishes = delta.dropped || delta.retained !== null
        if (publishes !== (delta.revision !== 0n)) throw new Error('Invalid log core publication')
        if (publishes) renderer.publication = undefined
        return { renderer, delta }
      })
      const delta = committed?.delta ?? runCoreFallback(snapshot, command)
      if (kind === 'start') {
        snapshot.generation = generation
        snapshot.active = true
        snapshot.level = command.level ?? 'info'
        snapshot.paused = command.paused ?? false
      } else if (kind === 'stop') {
        snapshot.active = false
      } else if (kind === 'pause') {
        snapshot.paused = command.paused
      }
      snapshot.maxSeq = delta.maxSeq
      if (delta.dropped) {
        snapshot.pending = []
        snapshot.rows = []
      }
      for (const row of delta.admitted) snapshot.pending.push(row)
      if (delta.retained !== null) {
        const rows = []
        for (
          let index = snapshot.pending.length - 1;
          index >= 0 && rows.length < delta.retained;
          index--
        ) {
          rows.push(snapshot.pending[index]!)
        }
        for (let index = 0; rows.length < delta.retained; index++) {
          rows.push(snapshot.rows[index]!)
        }
        snapshot.pending = []
        snapshot.rows = rows
      }
      const changed = delta.dropped || delta.retained !== null
      if (changed) {
        // A token attests to the exact contents as well as the identity of this array.
        Object.freeze(snapshot.rows)
        if (committed && snapshot.active) {
          committed.renderer.publication = {
            token: Symbol(),
            rows: snapshot.rows,
            generation,
            revision: delta.revision,
          }
        }
      }
      if (committed && kind === 'batch') {
        coreCounts.batches++
        coreCounts.admitted += delta.admitted.length
      }
      return {
        rows: snapshot.rows,
        changed,
        schedule: delta.schedule,
        cancel: delta.cancel,
      }
    },
  }
}

export const provideLogCardRenderer = (enabled: () => boolean) => {
  watch(
    enabled,
    (active, _, onCleanup) => {
      if (!active) return
      const controller = new AbortController()
      let owned: Renderer | undefined
      onCleanup(() => {
        controller.abort()
        if (owned === current.value) releaseRenderer(owned)
      })
      void loadRenderer(controller.signal)
        .then((renderer) => {
          if (controller.signal.aborted) releaseRenderer(renderer)
          else {
            releaseRenderer(current.value)
            current.value = owned = renderer
          }
        })
        .catch(() => {
          // Vue cards are already rendering.
        })
    },
    { immediate: true },
  )

  provide(
    rendererKey,
    (log, filter) =>
      withRenderer('render', (renderer) => renderer.render(log, filter)) ?? undefined,
  )
}

export const LogCardRenderer = defineComponent({
  props: {
    log: { type: Object as PropType<LogWithSeq>, required: true },
    filter: { type: String, required: true },
  },
  setup(props, { slots }) {
    const render = inject(rendererKey, undefined)
    return () => render?.(props.log, props.filter) ?? slots.default?.()[0]
  },
})
