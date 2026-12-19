type SpeedSample = { downloadSpeed: number }
type ChainReader<T> = (connection: T) => readonly string[]

export type Aggregate = <T extends SpeedSample>(
  connections: readonly T[],
  chainsOf: ChainReader<T>,
) => Map<string, number>

export const aggregateInTypeScript: Aggregate = (connections, chainsOf) => {
  const speeds = new Map<string, number>()

  for (const connection of connections) {
    const speed = connection.downloadSpeed
    if (!speed) continue

    const chains = chainsOf(connection)
    for (let i = 0; i < chains.length; i++) {
      const name = chains[i]
      if (chains.indexOf(name) !== i) continue
      speeds.set(name, (speeds.get(name) ?? 0) + speed)
    }
  }

  return speeds
}

type WasmExports = {
  memory: WebAssembly.Memory
  prepare_inputs: (samples: number, words: number) => number
  speed_pointer: () => number
  aggregate: (groups: number) => number
}

export const wasmLimits = {
  rows: 32_768,
  chain: 64,
  words: 262_144,
  memory: 16 * 1024 * 1024,
} as const

export const createWasmAggregator = (instance: WebAssembly.Instance): Aggregate => {
  const wasm = instance.exports as WasmExports
  if (
    !(wasm.memory instanceof WebAssembly.Memory) ||
    typeof wasm.prepare_inputs !== 'function' ||
    typeof wasm.speed_pointer !== 'function' ||
    typeof wasm.aggregate !== 'function'
  ) {
    throw new Error('Invalid proxy group aggregation module')
  }

  return (connections, chainsOf) => {
    const fallback = () => aggregateInTypeScript(connections, chainsOf)
    if (connections.length > wasmLimits.rows || wasm.memory.buffer.byteLength > wasmLimits.memory)
      return fallback()

    const chains: (readonly string[])[] = []
    const speeds: number[] = []
    let words = 0
    for (const connection of connections) {
      const speed = connection.downloadSpeed
      if (!Number.isFinite(speed) || speed < 0) return fallback()
      if (!speed) continue
      const chain = chainsOf(connection)
      if (!chain.length) continue
      const nextWords = words + chain.length + 1
      if (chain.length > wasmLimits.chain || nextWords > wasmLimits.words || !Array.isArray(chain))
        return fallback()
      for (const name of chain) {
        if (typeof name !== 'string') return fallback()
      }
      chains.push(chain)
      speeds.push(speed)
      words = nextWords
    }
    if (!words) return new Map()

    const pointer = wasm.prepare_inputs(chains.length, words)
    const speedPointer = wasm.speed_pointer()
    if (!pointer || !speedPointer || wasm.memory.buffer.byteLength > wasmLimits.memory)
      return fallback()
    const ids = new Uint32Array(wasm.memory.buffer, pointer, words)
    new Float64Array(wasm.memory.buffer, speedPointer, speeds.length).set(speeds)
    const groupIds = new Map<string, number>()
    let cursor = 0
    for (const chain of chains) {
      ids[cursor++] = chain.length
      for (const name of chain) {
        let id = groupIds.get(name)
        if (id === undefined) {
          id = groupIds.size
          groupIds.set(name, id)
        }
        ids[cursor++] = id
      }
    }

    const output = wasm.aggregate(groupIds.size)
    if (!output || wasm.memory.buffer.byteLength > wasmLimits.memory) return fallback()
    const totals = new Float64Array(wasm.memory.buffer, output, groupIds.size)
    const result = new Map<string, number>()
    for (const [name, id] of groupIds) result.set(name, totals[id])
    return result
  }
}

export const withTypeScriptFallback = (load: () => Promise<Aggregate>) => {
  let wasm: Aggregate | undefined
  const ready = Promise.resolve()
    .then(load)
    .then((aggregate) => {
      wasm = aggregate
    })
    .catch(() => {})
  const aggregate: Aggregate = (connections, chainsOf) => {
    if (wasm) {
      try {
        return wasm(connections, chainsOf)
      } catch {
        wasm = undefined
      }
    }
    return aggregateInTypeScript(connections, chainsOf)
  }

  return { ready, aggregate }
}
