type SortRows = <Row extends { id: string }>(
  rows: readonly Row[],
  getKey: (row: Row) => string | number,
  descending: boolean,
) => Row[] | undefined

type WasmExports = WebAssembly.Exports & {
  memory: WebAssembly.Memory
  prepare_values: (rows: number) => number
  sort_positions: (descending: number) => number
}

export const createWasmCardSorter = (instance: WebAssembly.Instance): SortRows => {
  const wasm = instance.exports as WasmExports
  if (
    !(wasm.memory instanceof WebAssembly.Memory) ||
    typeof wasm.prepare_values !== 'function' ||
    typeof wasm.sort_positions !== 'function'
  ) {
    throw new Error('Invalid connection card sort exports')
  }

  return (rows, getKey, descending) => {
    if (rows.length < 2) return rows.slice()

    // WASM receives the position implicitly as the value's array offset.
    const input = wasm.prepare_values(rows.length)
    if (!input) throw new Error('Missing connection card sort input')
    const keys = new Float64Array(wasm.memory.buffer, input, rows.length)

    for (let position = 0; position < rows.length; position++) {
      const value = getKey(rows[position])
      // The TS subtraction comparator treats NaN as an equal comparison without an ID tie-break.
      if (typeof value !== 'number' || !Number.isFinite(value)) return undefined
      keys[position] = value
    }

    const output = wasm.sort_positions(Number(descending))
    if (!output) throw new Error('Missing connection card sort output')
    const positions = new Uint32Array(wasm.memory.buffer, output, rows.length)
    const sortedKeys = new Float64Array(wasm.memory.buffer, input, rows.length)
    const seen = new Uint8Array(rows.length)
    const result: (typeof rows)[number][] = []
    for (let index = 0; index < positions.length; index++) {
      const position = positions[index]
      if (position >= rows.length || seen[position]) {
        throw new Error('Invalid connection card sort position')
      }
      seen[position] = 1
      result.push(rows[position])
    }

    // Only equal-key runs need JS collation. Reversing the comparison keeps
    // the original order when localeCompare reports equivalent IDs.
    const compareIds = (left: (typeof rows)[number], right: (typeof rows)[number]) =>
      descending ? right.id.localeCompare(left.id) : left.id.localeCompare(right.id)
    for (let start = 0; start < positions.length;) {
      const key = sortedKeys[positions[start]]
      let end = start + 1
      while (end < positions.length && sortedKeys[positions[end]] === key) end++
      if (start === 0 && end === result.length) return result.sort(compareIds)
      if (end - start === 2) {
        const left = result[start]
        const right = result[start + 1]
        if (compareIds(left, right) > 0) {
          result[start] = right
          result[start + 1] = left
        }
      } else if (end - start > 2) {
        const ties = result.slice(start, end).sort(compareIds)
        for (let offset = 0; offset < ties.length; offset++) result[start + offset] = ties[offset]
      }
      start = end
    }
    return result
  }
}

export const loadWasmCardSorter = (load: () => Promise<SortRows>) => {
  let wasm: SortRows | undefined
  const ready = load().then(
    (sort) => {
      wasm = sort
    },
    () => undefined,
  )
  const sort: SortRows = (...args) => {
    try {
      return wasm?.(...args)
    } catch {
      wasm = undefined
      return undefined
    }
  }
  return { ready, sort }
}
