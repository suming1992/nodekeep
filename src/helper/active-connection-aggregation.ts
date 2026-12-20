import { getConnectionDownload, getConnectionUpload } from '@/helper'
import type { ConnectionHistoryData } from '@/helper/indexeddb'
import type { Connection } from '@/types'

type WasmExports = WebAssembly.Exports & {
  memory: WebAssembly.Memory
  prepare_history_inputs: (rows: number) => number
  history_byte_pairs: () => number
  aggregate_history: (groups: number) => number
}

// Bound buffer allocations, including capacity retained across snapshots.
const MAX_ROWS = 100_000

export const createActiveConnectionAggregator = (instance: WebAssembly.Instance) => {
  const wasm = instance.exports as WasmExports
  if (
    !(wasm.memory instanceof WebAssembly.Memory) ||
    typeof wasm.prepare_history_inputs !== 'function' ||
    typeof wasm.history_byte_pairs !== 'function' ||
    typeof wasm.aggregate_history !== 'function'
  ) {
    throw new Error('Invalid active connection aggregation exports')
  }

  return (connections: Connection[], getKey: (connection: Connection) => string) => {
    if (!connections.length) return []
    if (connections.length > MAX_ROWS) return undefined

    const groupPointer = wasm.prepare_history_inputs(connections.length)
    const bytesPointer = wasm.history_byte_pairs()
    if (!groupPointer || !bytesPointer)
      throw new Error('Missing active connection aggregation input')

    const buffer = wasm.memory.buffer
    const groups = new Uint32Array(buffer, groupPointer, connections.length)
    const bytes = new Float64Array(buffer, bytesPointer, connections.length * 2)
    const groupIds = new Map<string, number>()
    for (let index = 0; index < connections.length; index++) {
      const connection = connections[index]
      const key = getKey(connection)
      let group = groupIds.get(key)
      if (group === undefined) {
        group = groupIds.size
        groupIds.set(key, group)
      }

      const download = getConnectionDownload(connection)
      const upload = getConnectionUpload(connection)
      if (!Number.isFinite(download) || !Number.isFinite(upload)) return undefined
      groups[index] = group
      bytes[index * 2] = download
      bytes[index * 2 + 1] = upload
    }

    const output = wasm.aggregate_history(groupIds.size)
    if (!Number.isInteger(output) || output <= 0) {
      throw new Error('Missing active connection aggregation output')
    }

    // The call can grow memory. Read the result from the current buffer.
    const totals = new Float64Array(wasm.memory.buffer, output, groupIds.size * 3)
    const result: ConnectionHistoryData[] = []
    let counted = 0
    for (const [key, group] of groupIds) {
      const offset = group * 3
      const download = totals[offset]
      const upload = totals[offset + 1]
      const count = totals[offset + 2]
      if (
        !Number.isFinite(download) ||
        !Number.isFinite(upload) ||
        !Number.isInteger(count) ||
        count < 1 ||
        count > connections.length
      ) {
        return undefined
      }
      result.push({ key, download, upload, count })
      counted += count
    }
    return counted === connections.length ? result : undefined
  }
}
