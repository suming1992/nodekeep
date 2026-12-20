import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { createWasmCardSorter, loadWasmCardSorter } from '../src/helper/connection-card-sort.ts'

const bytes = await readFile(new URL('../src/helper/connection-card-sort.wasm', import.meta.url))
const { module, instance } = await WebAssembly.instantiate(bytes)
assert(instance instanceof WebAssembly.Instance)
assert.deepEqual(WebAssembly.Module.imports(module), [])
const { sort_positions, memory } = instance.exports
const withSort = (sort) =>
  createWasmCardSorter({
    exports: { ...instance.exports, sort_positions: sort },
  })
let calls = 0
const wasm = withSort((direction) => {
  calls++
  return sort_positions(direction)
})
const fixture = [
  { id: 'é2', values: [4, 0, 50, 100, 1700000000000] },
  { id: 'z1', values: [0, 6, 70, 20, 1700000001000] },
  { id: 'a-9', values: [4, 3, 70, 90, 1700000000000] },
  { id: 'e\u03012', values: [4, -0, 50, 100, 1700000000000] },
  { id: 'B3', values: [2, 6, 0, 100, 0] },
]
const baseline = (rows, key, descending) =>
  rows.slice().sort((left, right) => {
    const [a, b] = descending ? [right, left] : [left, right]
    const difference = key(a) - key(b)
    return difference === 0 ? a.id.localeCompare(b.id) : difference
  })
const assertOrder = (result, expected) => {
  assert.equal(result.length, expected.length)
  expected.forEach((row, index) => assert.equal(result[index], row))
}

for (const descending of [false, true]) {
  for (let column = 0; column < 5; column++) {
    const key = (row) => row.values[column]
    assertOrder(wasm(fixture, key, descending), baseline(fixture, key, descending))
  }
  assertOrder(
    wasm(fixture, () => 0, descending),
    baseline(fixture, () => 0, descending),
  )
  assert.deepEqual(
    wasm([], () => 0, descending),
    [],
  )
}
assert.equal(calls, 12)

const key = (row) => row.values[0]
const corrupt = (index) =>
  withSort((direction) => {
    const offset = sort_positions(direction)
    const positions = new Uint32Array(memory.buffer, offset, fixture.length)
    positions[0] = index(positions)
    return offset
  })
for (const load of [
  () => WebAssembly.instantiate(new Uint8Array()),
  async () =>
    withSort(() => {
      throw new WebAssembly.RuntimeError('Simulated trap')
    }),
  async () => corrupt((positions) => positions[1]),
  async () => corrupt(() => fixture.length),
]) {
  const sorter = loadWasmCardSorter(load)
  const render = () => sorter.sort(fixture, key, true) ?? baseline(fixture, key, true)
  assert.equal(sorter.sort(fixture, key, true), undefined)
  assertOrder(render(), baseline(fixture, key, true))
  await sorter.ready
  assertOrder(render(), baseline(fixture, key, true))
  assert.equal(sorter.sort(fixture, key, true), undefined)
}
for (const invalid of [NaN, Infinity, '3']) {
  assert.equal(
    wasm(fixture, () => invalid, false),
    undefined,
  )
}
console.log(
  'Connection card Rust WASM: five keys, both directions, stable locale ties, original rows and full fallback passed',
)
