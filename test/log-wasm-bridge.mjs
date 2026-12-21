// node test/log-wasm-bridge.mjs
// 日志 WASM 适配层（src/helper/log-wasm-bridge.ts）的回退断言：
// 正式导出返回 null、抛异常、返回非法结果时，筛选、分类统计与导出结果与 beta.7 原 TS 逻辑逐项一致；
// 返回合法结果时按 WASM 结果转调。log-card-renderer.ts 用桩模块替换，不加载真实 WASM、不外联。
import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import { join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const repo = fileURLToPath(new URL('..', import.meta.url))
const stub = `
const call = (name, args) => {
  const fn = globalThis.__logWasm?.[name]
  return fn ? fn(...args) : undefined
}
export const filterLogIndicesWithWasm = (...args) => call('filter', args)
export const summarizeLogTypesWithWasm = (...args) => call('summary', args)
export const formatLogsForExportWithWasm = (...args) => call('format', args)
`
registerHooks({
  resolve(specifier, context, next) {
    if (specifier === '@/components/logs/log-card-renderer') {
      return { url: `data:text/javascript,${encodeURIComponent(stub)}`, shortCircuit: true }
    }
    if (specifier === '@/helper/search') {
      return { url: pathToFileURL(join(repo, 'src/helper/search.ts')).href, shortCircuit: true }
    }
    return next(specifier, context)
  },
})

const bridge = await import(pathToFileURL(join(repo, 'src/helper/log-wasm-bridge.ts')).href)

const LEVEL_ORDER = ['trace', 'debug', 'info', 'warning', 'error', 'fatal', 'panic', 'silent']
const logs = [
  { seq: 1, time: '10:00:01', type: 'info', payload: 'inbound/tun[tun-in]: 连接 1.1.1.1:53' },
  { seq: 2, time: '10:00:02', type: 'warning', payload: 'dns: lookup failed 😀' },
  { seq: 3, time: '10:00:03', type: 'error', payload: 'router: no route' },
  { seq: 12345, time: '10:00:04', type: 'debug', payload: 'dns: cache hit info' },
  { seq: 7, time: '10:00:05', type: 'info', payload: 'single-word' },
  { seq: 8, time: '10:00:06', type: 'custom', payload: ' leading space\tand tab' },
  { seq: 9, time: '10:00:07', type: 'info', payload: '' },
  { seq: 10, time: '10:00:08', type: '12', payload: 'numeric level' },
  { seq: 11, time: '10:00:09', type: '2', payload: 'numeric level' },
  { seq: 12, time: '10:00:10', type: '__proto__', payload: '__proto__ level' },
]

// ---- beta.7 原实现（逐字照抄，作为对照基准）----
const originalFilter = (list, selectedType) =>
  selectedType
    ? list.filter((log) => log.payload.includes(selectedType) || log.type === selectedType)
    : list
const originalOptions = (list) => {
  const types = []
  const levels = []
  for (const log of list) {
    const index = log.payload.indexOf(' ')
    const type = index === -1 ? log.payload : log.payload.slice(0, index)
    if (type && !types.includes(type)) types.push(type)
    if (log.type && !levels.includes(log.type)) levels.push(log.type)
  }
  return {
    levels: levels.sort((a, b) => {
      const aIdx = LEVEL_ORDER.indexOf(a)
      const bIdx = LEVEL_ORDER.indexOf(b)
      return (aIdx === -1 ? 99 : aIdx) - (bIdx === -1 ? 99 : bIdx)
    }),
    types: types.sort(),
  }
}
const originalExport = (list) =>
  list
    .map((log) =>
      [log.seq.toString().padEnd(5, ' '), log.time, log.type.padEnd(7, ' '), log.payload].join(
        '\t',
      ),
    )
    .join('\n')

let passed = 0
const test = (name, fn) => {
  fn()
  passed++
  console.log(`ok - ${name}`)
}

const selectedTypes = ['', 'info', 'dns:', 'warning', 'custom', 'nothing', ' ']
const assertMatchesOriginal = () => {
  for (const type of selectedTypes) {
    assert.deepEqual(bridge.filterLogsByType(logs, type), originalFilter(logs, type), type)
  }
  assert.deepEqual(bridge.summarizeLogFilterOptions(logs, LEVEL_ORDER), originalOptions(logs))
  assert.equal(bridge.formatLogsForExport(logs), originalExport(logs))
  assert.equal(bridge.formatLogsForExport([]), originalExport([]))
}

const failureModes = {
  'WASM 导出返回 null': { filter: () => null, summary: () => null, format: () => null },
  'WASM 导出返回 undefined': {},
  'WASM 导出抛异常': {
    filter: () => {
      throw new Error('trap')
    },
    summary: () => {
      throw new Error('trap')
    },
    format: () => {
      throw new Error('trap')
    },
  },
  'WASM 返回非法结果': {
    filter: () => [2, 1],
    summary: () => ({ types: ['dns:'], counts: [] }),
    format: () => 42,
  },
  'WASM 索引越界': {
    filter: (list) => [0, list.length],
    summary: () => ({ types: [''], counts: { info: 1 } }),
    format: () => null,
  },
  'WASM 返回类型化数组与负数计数': {
    filter: () => Uint32Array.of(0),
    summary: () => ({ types: ['dns:'], counts: { info: -1 } }),
    format: () => undefined,
  },
  'WASM 计数为 NaN/Infinity/字符串': {
    filter: () => [0.5],
    summary: () => ({ types: ['dns:'], counts: { info: Number.NaN, error: Infinity } }),
    format: () => ['x'],
  },
  'WASM counts 非普通对象': {
    filter: () => [-1],
    summary: () => ({ types: ['dns:'], counts: new Map([['info', 1]]) }),
    format: () => null,
  },
  'WASM counts 值为字符串、types 含非字符串': {
    filter: () => null,
    summary: () => ({ types: ['dns:', 1], counts: { info: '1' } }),
    format: () => null,
  },
}

for (const [name, handlers] of Object.entries(failureModes)) {
  test(`${name}时回退原 TS，结果一致`, () => {
    globalThis.__logWasm = handlers
    // 契约函数只负责安全转调：缺失、undefined、异常都归一为 null；非法结果由调用入口校验后回退
    if (/null|undefined|抛异常/.test(name)) {
      assert.equal(bridge.filterLogIndicesWithWasm(logs, 'info'), null)
      assert.equal(bridge.summarizeLogTypesWithWasm(logs), null)
      assert.equal(bridge.formatLogsForExportWithWasm(logs), null)
    }
    assertMatchesOriginal()
  })
}

test('无筛选时不调用 WASM 且复用原数组', () => {
  let called = 0
  globalThis.__logWasm = { filter: () => (called++, null) }
  assert.equal(bridge.filterLogsByType(logs, ''), logs)
  assert.equal(called, 0)
})

test('WASM 返回合法结果时直接采用', () => {
  globalThis.__logWasm = {
    filter: (_list, type) => (type === 'info' ? [0, 4, 6] : null),
    summary: () => ({ types: ['zeta', 'alpha'], counts: { error: 1, custom: 3, info: 2 } }),
    format: () => 'from-wasm',
  }
  assert.deepEqual(bridge.filterLogsByType(logs, 'info'), [logs[0], logs[4], logs[6]])
  assert.deepEqual(bridge.summarizeLogFilterOptions(logs, LEVEL_ORDER), {
    types: ['alpha', 'zeta'],
    levels: ['info', 'error', 'custom'],
  })
  assert.deepEqual(bridge.summarizeLogTypes(logs, LEVEL_ORDER).counts, {
    error: 1,
    custom: 3,
    info: 2,
  })
  assert.equal(bridge.formatLogsForExport(logs), 'from-wasm')
})

test('WASM counts 无原型对象（含 __proto__ 级别）合法，按迭代顺序使用', () => {
  const counts = Object.create(null)
  counts.info = 1
  counts.__proto__ = 2
  globalThis.__logWasm = { summary: () => ({ types: ['a'], counts }) }
  assert.deepEqual(bridge.summarizeLogFilterOptions(logs, LEVEL_ORDER).levels, [
    'info',
    '__proto__',
  ])
  assert.equal(bridge.summarizeLogTypes(logs, LEVEL_ORDER).counts, counts)
})

test('TS 分类统计：类型字典序去重，counts 为按级别顺序的级别计数', () => {
  const summary = bridge.summarizeLogTypesTs(logs, LEVEL_ORDER)
  assert.deepEqual(summary.types, [
    '__proto__',
    'dns:',
    'inbound/tun[tun-in]:',
    'numeric',
    'router:',
    'single-word',
  ])
  assert.equal(Object.getPrototypeOf(summary.counts), null)
  assert.deepEqual(
    { ...summary.counts },
    {
      debug: 1,
      info: 3,
      warning: 1,
      error: 1,
      custom: 1,
      12: 1,
      2: 1,
      ['__proto__']: 1,
    },
  )
  assert.deepEqual(
    Object.keys(summary.counts).filter((key) => LEVEL_ORDER.includes(key)),
    ['debug', 'info', 'warning', 'error'],
  )
})

test('TS 回退的级别选项保留未知级别首次出现顺序（含数字级别）', () => {
  globalThis.__logWasm = {}
  assert.deepEqual(bridge.summarizeLogFilterOptions(logs, LEVEL_ORDER).levels, [
    'debug',
    'info',
    'warning',
    'error',
    'custom',
    '12',
    '2',
    '__proto__',
  ])
})

test('TS 导出格式：制表符、填充、换行、Unicode 与原实现逐字节一致', () => {
  const text = bridge.formatLogsForExportTs(logs)
  assert.equal(text, originalExport(logs))
  assert.equal(text.split('\n')[3], '12345\t10:00:04\tdebug  \tdns: cache hit info')
  assert.equal(text.split('\n')[0].slice(0, 6), '1    \t')
  assert.ok(text.includes('😀'))
  assert.equal(Buffer.from(text, 'utf8').equals(Buffer.from(originalExport(logs), 'utf8')), true)
})

// ---- beta.12 接入层：页面可见集与日志会话（单订阅源 + TS 降级）----
const { toSearchRegex } = await import(pathToFileURL(join(repo, 'src/helper/search.ts')).href)
// 179e2c9:src/views/LogsPage.vue 的 renderLogs 原实现
const originalVisible = (list, type, search, hideEnabled, hide) => {
  const typed = originalFilter(list, type)
  const searchRegex = search ? toSearchRegex(search) : null
  const hideRegex = hideEnabled && hide ? toSearchRegex(hide) : null
  if (!searchRegex && !hideRegex) return typed
  return typed.filter((log) => {
    const fields = [log.payload, log.time, log.type]
    if (searchRegex && !searchRegex.testAny(fields)) return false
    return !hideRegex?.testAny(fields)
  })
}

test('selectVisibleLogs 与 beta.8 LogsPage renderLogs 逐项一致（搜索/隐藏/类型/非法正则）', () => {
  globalThis.__logWasm = {}
  const cases = [
    ['', '', false, ''],
    ['', 'dns', false, ''],
    ['', 'DNS lookup', false, ''],
    ['', '(', false, ''],
    ['', '', true, 'router'],
    ['', '', false, 'router'],
    ['info', '10:00', true, 'single'],
    ['dns:', '', true, '('],
  ]
  for (const [type, search, hideEnabled, hide] of cases) {
    const actual = bridge.selectVisibleLogs(logs, type, search, hideEnabled ? hide : '')
    assert.deepEqual(
      actual,
      originalVisible(logs, type, search, hideEnabled, hide),
      JSON.stringify({ type, search, hide }),
    )
  }
  assert.equal(bridge.selectVisibleLogs(logs, '', '', ''), logs)
})

test('resolveSliceEnd 与 Array.prototype.slice(0, limit) 等价', () => {
  for (const total of [0, 1, 5, 10]) {
    for (const limit of [
      0,
      1,
      3,
      5,
      10,
      1000,
      -1,
      -3,
      -20,
      2.7,
      -2.7,
      NaN,
      '4',
      '',
      Infinity,
      -Infinity,
    ]) {
      const arr = Array.from({ length: total }, (_, k) => k)
      assert.equal(
        bridge.resolveSliceEnd(total, limit),
        arr.slice(0, limit).length,
        `${total} ${limit}`,
      )
    }
  }
})

const fakeThrottle = () => {
  const t = Object.assign(() => (t.calls++, t.fn()), { calls: 0, cancel: () => {} })
  return (fn) => ((t.fn = fn), t)
}

test('createLogSession：默认 TS 核心，暂停只占号、清空序号延续', () => {
  let rows = []
  let paused = false
  const s = bridge.createLogSession({
    wait: 500,
    throttle: fakeThrottle(),
    isPaused: () => paused,
    limit: () => 1000,
    write: (next) => (rows = next),
  })
  const label = (p) => p
  const now = () => 't'
  s.receive([{ type: 'info', payload: 'a' }], false, label, now)
  paused = true
  s.receive([{ type: 'info', payload: 'b' }], false, label, now)
  paused = false
  s.resume()
  s.receive([{ type: 'info', payload: 'c' }], false, label, now)
  assert.deepEqual(
    rows.map((r) => `${r.seq}${r.payload}`),
    ['3c', '1a'],
  )
  s.clear()
  s.receive([{ type: 'info', payload: 'd' }], false, label, now)
  assert.deepEqual(
    rows.map((r) => `${r.seq}${r.payload}`),
    ['4d'],
  )
  assert.equal(s.diagnostics().core, 'ts')
  s.stop()
})

test('createLogSession：首选核心 trap 后降级 TS，历史与序号完整', () => {
  let rows = []
  let n = 0
  const inner = bridge.createTsLogCore()
  const core = {
    ...inner,
    kind: 'rust-sim',
    ingest: (b) => {
      if (++n === 3) throw new WebAssembly.RuntimeError('unreachable')
      return inner.ingest(b)
    },
  }
  const s = bridge.createLogSession({
    wait: 500,
    throttle: fakeThrottle(),
    isPaused: () => false,
    limit: () => 1000,
    write: (next) => (rows = next),
    core,
  })
  for (const p of ['a', 'b', 'c', 'd'])
    s.receive(
      [{ type: 'info', payload: p }],
      false,
      (x) => x,
      () => 't',
    )
  assert.deepEqual(
    rows.map((r) => `${r.seq}${r.payload}`),
    ['4d', '3c', '2b', '1a'],
  )
  assert.equal(s.diagnostics().core, 'ts')
  assert.equal(s.diagnostics().fallbacks, 1)
  bridge.setLogCoreProvider(null)
})

delete globalThis.__logWasm
console.log(`\n${passed} passed`)
