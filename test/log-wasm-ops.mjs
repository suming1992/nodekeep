import lodash from 'lodash'
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { registerHooks } from 'node:module'
import { setImmediate, setTimeout } from 'node:timers/promises'
import { computed, createRenderer, h, nextTick } from 'vue'

const root = new URL('../src/', import.meta.url)
const asset = new URL('components/logs/log-card-render.wasm', root)
const bytes = await readFile(asset)
const hooks = registerHooks({
  resolve(specifier, context, nextResolve) {
    if (specifier === '@/helper/search') {
      return nextResolve(new URL('helper/search.ts', root).href, context)
    }
    if (specifier === './log-card-render.wasm?url&no-inline') {
      return nextResolve(
        `data:text/javascript,export default ${JSON.stringify(asset.href)}`,
        context,
      )
    }
    return nextResolve(specifier, context)
  },
})
const {
  LogCardRenderer,
  LOG_CORE_REFRESH_MS,
  createLogCore,
  provideLogCardRenderer,
  filterLogIndicesWithWasm: filter,
  summarizeLogTypesWithWasm: summarize,
  formatLogsForExportWithWasm: format,
  getLogWasmDiagnostics: diagnostics,
  setLogWasmForcedFailure: forceFailure,
} = await import(new URL('components/logs/log-card-renderer.ts', root))
hooks.deregister()

const levels = ['trace', 'debug', 'info', 'warning', 'error', 'fatal', 'panic', 'silent']
const rank = (level) => (levels.includes(level) ? levels.indexOf(level) : levels.length)
const originalFilter = (logs, selected) =>
  logs.flatMap((log, index) =>
    !selected || log.payload.includes(selected) || log.type === selected ? [index] : [],
  )
const originalSummary = (logs) => {
  const types = new Set()
  const counts = new Map()
  for (const { type, payload } of logs) {
    const space = payload.indexOf(' ')
    const category = space === -1 ? payload : payload.slice(0, space)
    if (category) types.add(category)
    if (type) counts.set(type, (counts.get(type) ?? 0) + 1)
  }
  return {
    types: [...types].sort(),
    counts: [...counts].sort(([a], [b]) => rank(a) - rank(b)),
  }
}
const originalExport = (logs) =>
  logs
    .map(({ seq, time, type, payload }) =>
      [seq.toString().padEnd(5, ' '), time, type.padEnd(7, ' '), payload].join('\t'),
    )
    .join('\n')

const logs = [
  { seq: 1, time: '12:00:00', type: 'panic', payload: '<img> 😀\uFEFF\u0000' },
  { seq: 9, time: '12:00:01', type: 'info', payload: '中文\t分隔 \ud800' },
  { seq: 42, time: 'info only in time', type: 'fatal', payload: ' 前置空格' },
  { seq: 100_001, time: '中\uFEFF', type: 'silent', payload: '😀 emits' },
  { seq: 100_002, time: '', type: 'info', payload: '<img> again with info' },
  { seq: 100_003, time: '', type: '', payload: '' },
  { seq: 100_004, time: '', type: 'custom', payload: '\ue000 more' },
  { seq: 100_005, time: '', type: '__proto__', payload: '__proto__\nrecord next' },
  { seq: 100_006, time: '', type: '12', payload: 'numeric level' },
  { seq: 100_007, time: '', type: '2', payload: 'numeric level' },
  { seq: Number.MAX_SAFE_INTEGER, time: '\udc00', type: 'constructor', payload: 'constructor' },
  ...levels.map((type, index) => ({ seq: index + 101, time: '', type, payload: 'prefix detail' })),
]
const large = [
  ...logs,
  ...Array.from({ length: 160 }, (_, index) => ({
    seq: index,
    time: '\uFEFF',
    type: '🐋',
    payload: '哨\t𐐷\r\n'.repeat(index * 2),
  })),
]

const element = (tag, text = '') => ({ tag, text, children: [], props: {} })
const host = createRenderer({
  createElement: element,
  createText: (text) => element('#text', text),
  createComment: (text) => element('#comment', text),
  setText: (node, text) => (node.text = text),
  setElementText: (node, text) => (node.text = text),
  parentNode: (node) => node.parent,
  nextSibling: (node) => node.parent?.children[node.parent.children.indexOf(node) + 1] ?? null,
  patchProp: (node, key, _old, value) => (node.props[key] = value),
  insert(node, parent, anchor) {
    node.parent = parent
    const index = anchor ? parent.children.indexOf(anchor) : parent.children.length
    parent.children.splice(index, 0, node)
  },
  remove(node) {
    const siblings = node.parent.children
    siblings.splice(siblings.indexOf(node), 1)
  },
})
const flatten = (node) => node.text + node.children.map(flatten).join('')
const card = { ...logs[0], type: 'error' }

let releaseFetch
let lastSignal
let failLoad = false
const fetchAsset = globalThis.fetch
globalThis.fetch = async (url, { signal }) => {
  assert.equal(url, asset.href)
  lastSignal = signal
  await new Promise((resolve) => (releaseFetch = resolve))
  if (failLoad) throw new Error('Test fetch failure')
  signal.throwIfAborted()
  return new Response(bytes)
}

const mount = () => {
  const container = element('root')
  const render = host.createApp({
    setup() {
      provideLogCardRenderer(() => true)
      return () =>
        h(LogCardRenderer, { log: card, filter: 'img|\ud83d' }, () => h('p', 'Vue fallback'))
    },
  })
  render.mount(container)
  return { container, unmount: () => render.unmount(), signal: lastSignal }
}
const settle = async () => {
  releaseFetch()
  // The fetch and WASM instantiation settle asynchronously even for local bytes.
  for (let retries = 0; retries < 100 && !diagnostics().memoryBytes; retries++) {
    await setImmediate()
  }
  await nextTick()
}
const assertUnavailable = () => {
  assert.equal(filter(logs, 'info'), null)
  assert.equal(summarize(logs), null)
  assert.equal(format(logs), null)
  assert.equal(diagnostics().memoryBytes, 0)
}

const timed = (type, payload, wireLevel) => ({ type, payload, wireLevel, time: '12:00:00' })
const mixedBatch = [timed('info', 'A'), timed('debug', 'B'), timed('info', 'C')]
const keys = (result) => result.rows.map(({ seq, payload }) => [seq, payload])

try {
  assertUnavailable()
  const core = createLogCore()
  const dispatch = (command) => core.dispatch({ generation: 1, ...command })
  dispatch({ kind: 'start' })
  const view = mount()
  assert.equal(flatten(view.container), 'Vue fallback')
  const indices = computed(() => filter(logs, 'info'))
  assert.equal(indices.value, null)
  await settle()
  assert.deepEqual(indices.value, originalFilter(logs, 'info'))
  const [rendered] = view.container.children
  assert.equal(rendered.tag, 'div')
  const [header, payload] = rendered.children
  assert.equal(header.children[0].props.style.minWidth, '1.86em')
  assert.equal(flatten(header), `01error${card.time}`)
  assert.match(header.children[1].props.class, /text-error/)
  assert.equal(flatten(payload), card.payload)
  assert.deepEqual(payload.children.filter((node) => node.tag === 'mark').map(flatten), [
    'img',
    '\ud83d',
  ])
  assert.ok(payload.children.every(({ tag }) => tag === '#text' || tag === 'mark'))

  for (const data of [[], logs, large]) {
    for (const selected of [
      '',
      'info',
      'Info',
      'silent',
      '😀',
      '\ud800',
      '\ude00',
      '\t',
      'missing',
    ]) {
      assert.deepEqual(filter(data, selected), originalFilter(data, selected))
    }
    const summary = summarize(data)
    const expected = originalSummary(data)
    assert.deepEqual(summary.types, expected.types)
    assert.deepEqual(Object.entries(summary.counts), expected.counts)
    const exported = format(data)
    assert.equal(exported, originalExport(data))
    assert.deepEqual(Buffer.from(exported), Buffer.from(originalExport(data)))
  }
  const active = diagnostics()
  assert.equal(active.instances, 1)
  assert.equal(active.releases, 0)
  assert.equal(active.calls.render, 1)
  assert.equal(active.calls.filter, 28)
  assert.equal(active.calls.summarize, 3)
  assert.ok(active.calls.export > 3, 'large export uses bounded batches')
  assert.ok(active.memoryBytes > 0 && active.memoryBytes <= 16 * 1024 * 1024)

  assert.equal(LOG_CORE_REFRESH_MS, 500)
  let published
  const refresh = lodash.throttle(() => {
    published = dispatch({ kind: 'flush' })
  }, LOG_CORE_REFRESH_MS)
  try {
    const first = dispatch({ kind: 'batch', rows: mixedBatch })
    assert.deepEqual(keys(first), [])
    assert.equal(first.schedule, true)
    refresh()
    assert.deepEqual(keys(published), [
      [2, 'C'],
      [1, 'A'],
    ])
    assert.deepEqual(
      Buffer.from(format(published.rows)),
      Buffer.from('2    \t12:00:00\tinfo   \tC\n1    \t12:00:00\tinfo   \tA'),
    )
    assert.deepEqual(summarize(published.rows).types, ['A', 'C'])
    assert.deepEqual(filter(published.rows, 'C'), [0])
    assert.equal(dispatch({ kind: 'batch', rows: [timed('info', 'later')] }).schedule, true)
    refresh()
    assert.deepEqual(keys(published), [
      [2, 'C'],
      [1, 'A'],
    ])
    await setTimeout(LOG_CORE_REFRESH_MS + 15)
    assert.deepEqual(keys(published), [
      [3, 'later'],
      [2, 'C'],
      [1, 'A'],
    ])
    assert.deepEqual(diagnostics().core, { batches: 2, admitted: 3 })
    assert.equal(diagnostics().calls.core, 4)
    assert.equal(diagnostics().instances, 1)
  } finally {
    refresh.cancel()
  }

  view.unmount()
  assert.equal(view.signal.aborted, true)
  assertUnavailable()
  assert.equal(diagnostics().releases, 1)

  for (const [name, call] of [
    ['filter', () => filter(logs, 'info')],
    ['summarize', () => summarize(logs)],
    ['export', () => format(logs)],
  ]) {
    const scope = mount()
    await settle()
    forceFailure(name)
    assert.equal(call(), null)
    assertUnavailable()
    await nextTick()
    assert.equal(flatten(scope.container), 'Vue fallback')
    forceFailure(null)
    scope.unmount()
  }
  forceFailure('render')
  const brokenCard = mount()
  await settle()
  assert.equal(flatten(brokenCard.container), 'Vue fallback')
  assertUnavailable()
  assert.equal(diagnostics().releases, diagnostics().instances)
  forceFailure(null)
  brokenCard.unmount()

  const departedBeforeLoad = mount()
  departedBeforeLoad.unmount()
  assert.equal(departedBeforeLoad.signal.aborted, true)
  await settle()
  assertUnavailable()

  // Stay in TS during initial load, resume from the committed snapshot in Rust,
  // then trap after Rust has applied the batch and before the TS mirror commits.
  const recovery = createLogCore()
  const step = (command) => recovery.dispatch({ generation: 1, ...command })
  step({ kind: 'start', level: 'info' })
  step({ kind: 'batch', rows: mixedBatch })
  assert.deepEqual(keys(step({ kind: 'flush' })), [
    [2, 'C'],
    [1, 'A'],
  ])
  step({ kind: 'batch', rows: [timed('info', 'pending before WASM')] })
  const faultView = mount()
  await settle()
  step({ kind: 'pause', paused: true })
  assert.equal(step({ kind: 'flush' }).changed, false)
  step({ kind: 'batch', rows: [timed('panic', 'paused'), timed('trace', 'rejected')] })
  const beforeTrap = diagnostics()
  forceFailure('core')
  const resume = step({ kind: 'pause', paused: false, maxRows: 2 })
  forceFailure(null)
  assert.equal(resume.cancel, true)
  assert.deepEqual(keys(resume), [
    [3, 'pending before WASM'],
    [2, 'C'],
  ])
  assertUnavailable()
  assert.equal(diagnostics().calls.core, beforeTrap.calls.core + 1)
  assert.deepEqual(diagnostics().core, beforeTrap.core)
  faultView.unmount()

  const reloadedView = mount()
  await settle()
  step({ kind: 'batch', rows: [timed('info', 'pending before trap')] })
  const beforeBatchTrap = diagnostics()
  forceFailure('core')
  assert.equal(step({ kind: 'batch', rows: [timed('info', 'faulting batch')] }).schedule, true)
  forceFailure(null)
  assertUnavailable()
  assert.deepEqual(diagnostics().core, beforeBatchTrap.core)
  assert.deepEqual(keys(step({ kind: 'flush' })), [
    [6, 'faulting batch'],
    [5, 'pending before trap'],
    [3, 'pending before WASM'],
    [2, 'C'],
  ])
  reloadedView.unmount()

  failLoad = true
  const brokenLoad = mount()
  await settle()
  assert.equal(flatten(brokenLoad.container), 'Vue fallback')
  assertUnavailable()
  step({ kind: 'batch', rows: [timed('info', 'discard on reconnect')] })
  const reconnect = step({
    kind: 'batch',
    reset: true,
    rows: [timed('info', 'first packet')],
  })
  assert.equal(reconnect.cancel, true)
  assert.deepEqual(keys(reconnect), [])
  assert.deepEqual(keys(step({ kind: 'flush' })), [[8, 'first packet']])
  step({ kind: 'start', generation: 2, level: 'warning' })
  assert.equal(step({ kind: 'batch', reset: true, rows: mixedBatch }).changed, false)
  step({
    kind: 'batch',
    generation: 2,
    rows: [timed('info', 'numeric passes', -1), timed('warning', 'numeric rejects', 100)],
  })
  assert.deepEqual(keys(step({ kind: 'flush', generation: 2 })), [[1, 'numeric passes']])
  brokenLoad.unmount()
  console.log(
    'ok - card, filter, summary and export match their Vue/JS equivalents and share one WASM instance',
  )
  console.log('ok - Unicode, exact export bytes, batching, loading, recovery and forced traps')
} finally {
  forceFailure(null)
  globalThis.fetch = fetchAsset
}
