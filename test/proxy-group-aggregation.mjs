import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { cpus } from 'node:os'
import {
  aggregateInTypeScript,
  createWasmAggregator,
  wasmLimits,
  withTypeScriptFallback,
} from '../src/helper/proxy-group-aggregation.ts'

const bytes = await readFile(new URL('../src/helper/proxy-group-aggregation.wasm', import.meta.url))
const { module, instance } = await WebAssembly.instantiate(bytes)
assert(module instanceof WebAssembly.Module)
let calls = 0
const wasm = createWasmAggregator({
  exports: {
    ...instance.exports,
    aggregate(groups) {
      calls++
      return instance.exports.aggregate(groups)
    },
  },
})
const chainsOf = (connection) => connection.chains
const fixture = [
  { downloadSpeed: 12.5, chains: ['Proxy', 'Node', 'Proxy'] },
  { downloadSpeed: 0, chains: ['skipped'] },
  { downloadSpeed: 3.5, chains: ['Node', '', 'Node'] },
  { downloadSpeed: 42, chains: [] },
]
const expected = [
  ['Proxy', 12.5],
  ['Node', 16],
  ['', 3.5],
]
assert.deepEqual([...wasm(fixture, chainsOf)], expected)
assert.equal(calls, 1)
assert.deepEqual([...wasm([], chainsOf)], [])
assert.deepEqual([...wasm([{ downloadSpeed: 0, chains: ['Proxy'] }], chainsOf)], [])
assert.deepEqual([...wasm([{ downloadSpeed: 10, chains: ['other'] }], chainsOf)], [['other', 10]])
assert.deepEqual([...wasm(fixture, chainsOf)], expected)

let allocations = 0
const guarded = createWasmAggregator({
  exports: {
    ...instance.exports,
    prepare_inputs(...args) {
      allocations++
      return instance.exports.prepare_inputs(...args)
    },
  },
})
const sample = (length) => ({ downloadSpeed: 1, chains: Array(length).fill('Duplicate') })
const maxWords = Array.from({ length: wasmLimits.words / 64 }, () => sample(63))
for (const [input, allocate] of [
  [[sample(wasmLimits.chain)], true],
  [[sample(wasmLimits.chain + 1)], false],
  [Array(wasmLimits.rows).fill(sample(1)), true],
  [Array(wasmLimits.rows + 1).fill(sample(1)), false],
  [maxWords, true],
  [[...maxWords, sample(1)], false],
  [[...fixture, { ...sample(1), downloadSpeed: NaN }], false],
  [[...fixture, { ...sample(1), downloadSpeed: Infinity }], false],
  [[...fixture, { ...sample(1), downloadSpeed: -Infinity }], false],
  [[...fixture, { ...sample(1), downloadSpeed: -1 }], false],
  [[...fixture, { ...sample(1), downloadSpeed: '15' }], false],
  [[...fixture, { ...sample(1), chains: [null] }], false],
]) {
  const before = allocations
  assert.deepEqual([...guarded(input, chainsOf)], [...aggregateInTypeScript(input, chainsOf)])
  assert.equal(allocations - before, Number(allocate))
}
assert.throws(() => instance.exports.memory.grow(wasmLimits.memory / 65_536), RangeError)

for (const load of [
  () => WebAssembly.instantiate(new Uint8Array(0)),
  async () => () => {
    throw new Error('Simulated runtime trap')
  },
]) {
  const fallback = withTypeScriptFallback(load)
  assert.deepEqual([...fallback.aggregate(fixture, chainsOf)], expected)
  await fallback.ready
  assert.deepEqual([...fallback.aggregate(fixture, chainsOf)], expected)
}
console.log(
  'Rust WASM execution, duplicate chains, empty/zero snapshots, isolation, and fallback passed',
)

if (process.argv.includes('--bench')) {
  assert.equal(typeof global.gc, 'function', 'Use node --expose-gc for the benchmark')
  const results = []
  for (const count of [100, 1000, 5000, 10000]) {
    const connections = Array.from({ length: count }, (_, i) => {
      const group = `group-${i % 37}`
      return {
        downloadSpeed: i % 17 === 0 ? 0 : ((i * 107) % 32768) / 8,
        chains: [group, `node-${i % 257}`, i % 5 === 0 ? group : `route-${i % 13}`],
      }
    })
    assert.deepEqual(
      [...wasm(connections, chainsOf)],
      [...aggregateInTypeScript(connections, chainsOf)],
    )
    const variants = { ts: aggregateInTypeScript, wasm }
    const samples = []
    const iterations = Math.max(150, Math.ceil(1500000 / count))
    for (const aggregate of Object.values(variants)) {
      for (let i = 0; i < iterations; i++) aggregate(connections, chainsOf)
    }
    for (let round = 0; round < 12; round++) {
      for (const variant of round % 2 ? ['wasm', 'ts'] : ['ts', 'wasm']) {
        global.gc()
        const before = process.memoryUsage()
        const cpu = process.cpuUsage()
        const start = performance.now()
        let checksum = 0
        for (let i = 0; i < iterations; i++) {
          checksum += variants[variant](connections, chainsOf).get('group-1')
        }
        const wallMs = performance.now() - start
        const cpuUs = process.cpuUsage(cpu)
        const after = process.memoryUsage()
        samples.push({
          round,
          variant,
          iterations,
          checksum,
          wallMs,
          cpuUs,
          before,
          after,
          wasmLinearMemoryBytes: instance.exports.memory.buffer.byteLength,
        })
      }
    }
    results.push({ count, equal: true, samples })
  }
  console.log(
    JSON.stringify(
      {
        node: process.version,
        cpu: cpus()[0].model,
        platform: process.platform,
        wasmBytes: bytes.length,
        results,
      },
      null,
      2,
    ),
  )
}
