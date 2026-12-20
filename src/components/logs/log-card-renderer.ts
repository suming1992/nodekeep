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
}

type Renderer = {
  render: (log: LogWithSeq, filter: string) => VNode
  release: () => void
}

const tags = ['div', 'span', 'mark'] as const
const rendererKey = Symbol() as InjectionKey<(log: LogWithSeq, filter: string) => VNode | undefined>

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
        const units = new Uint16Array(wasm.memory.buffer, ptr, len)
        let text = ''
        for (let index = 0; index < units.length; index += 8192) {
          text += String.fromCharCode(...units.subarray(index, index + 8192))
        }
        append(createTextVNode(text))
      },
    },
  })
  const wasm = instance.exports as unknown as Exports
  return {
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
      const ptr = wasm.prepare_log_card(words)
      const input = new Uint16Array(wasm.memory.buffer, ptr, words)
      let offset = 0
      const number = (value: number) => {
        input[offset++] = value & 0xffff
        input[offset++] = value >>> 16
      }
      const text = (value: string) => {
        number(value.length)
        for (let index = 0; index < value.length; index++) input[offset++] = value.charCodeAt(index)
      }
      text(log.type)
      for (const parts of fields) {
        number(parts.length)
        for (const part of parts) {
          input[offset++] = Number(part.matched)
          text(part.text)
        }
      }

      try {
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
  try {
    renderer?.release()
  } catch {
    // The instance is discarded even when an export traps.
  }
}

export const provideLogCardRenderer = (enabled: () => boolean) => {
  const current = shallowRef<Renderer>()
  watch(
    enabled,
    (active, _, onCleanup) => {
      if (!active) return
      const controller = new AbortController()
      onCleanup(() => {
        controller.abort()
        const renderer = current.value
        current.value = undefined
        releaseRenderer(renderer)
      })
      void loadRenderer(controller.signal)
        .then((renderer) => {
          if (controller.signal.aborted) releaseRenderer(renderer)
          else current.value = renderer
        })
        .catch(() => {
          // Vue cards are already rendering.
        })
    },
    { immediate: true },
  )

  provide(rendererKey, (log, filter) => {
    const renderer = current.value
    if (!renderer) return
    try {
      return renderer.render(log, filter)
    } catch {
      current.value = undefined
      releaseRenderer(renderer)
    }
  })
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
