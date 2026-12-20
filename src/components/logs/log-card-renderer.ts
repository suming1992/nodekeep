import { getSearchTextParts } from '@/helper/search'
import type { LogWithSeq } from '@/types'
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
  format_logs_for_export: () => number
  log_operation_output: () => number
  fail_log_operation: () => never
}

type Renderer = {
  render: (log: LogWithSeq, filter: string) => VNode
  wasm: Exports
  release: () => void
}

type Operation = 'render' | 'filter' | 'summarize' | 'export'
const current = shallowRef<Renderer>()
const calls: Record<Operation, number> = { render: 0, filter: 0, summarize: 0, export: 0 }
let instances = 0
let releases = 0
let forcedFailure: Operation | null = null

export const getLogWasmDiagnostics = () => ({
  instances,
  releases,
  calls: { ...calls },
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
  try {
    if (forcedFailure === operation) renderer.wasm.fail_log_operation()
    return run(renderer)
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

export const summarizeLogTypesWithWasm = (
  logs: readonly LogWithSeq[],
): { types: string[]; counts: Record<string, number> } | null =>
  withRenderer('summarize', ({ wasm }) => {
    packLogTypes(wasm, logs)
    calls.summarize++
    const result = operationOutput(wasm, wasm.summarize_log_types())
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
