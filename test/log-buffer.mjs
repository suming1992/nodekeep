// node test/log-buffer.mjs
// 日志待显示缓冲（src/assembly/log-buffer.ts）的状态机断言：清空、暂停、恢复补一次、暂停期间不补录、暂停中作废。
// Node 22.18+ 原生剥离 TS 类型；使用仓库已安装的 lodash throttle 与 node:test 的模拟计时器，不外联。
import lodash from 'lodash'
import assert from 'node:assert/strict'
import { join } from 'node:path'
import { mock } from 'node:test'
import { fileURLToPath, pathToFileURL } from 'node:url'

const repo = fileURLToPath(new URL('..', import.meta.url))
const { createLogBuffer } = await import(
  pathToFileURL(join(repo, 'src/assembly/log-buffer.ts')).href
)

mock.timers.enable({ apis: ['setTimeout', 'Date'], now: 1_000_000 })

const WAIT = 500

// 模拟 logs.ts 的会话：暂停期间新到的日志不收录（只占 seq）
const session = () => {
  const state = { paused: false, logs: [] }
  const buffer = createLogBuffer({
    wait: WAIT,
    throttle: lodash.throttle,
    isPaused: () => state.paused,
    read: () => state.logs,
    write: (next) => (state.logs = next),
    limit: () => 1000,
  })
  return {
    state,
    receive(...items) {
      for (const item of items) if (!state.paused) buffer.add(item)
      buffer.schedule()
    },
    clear() {
      buffer.drop()
      state.logs = []
    },
    reset() {
      buffer.drop()
      state.logs = []
    },
    toggle() {
      state.paused = !state.paused
      if (!state.paused) buffer.resume()
    },
    get shown() {
      return [...state.logs]
    },
  }
}

const tick = (ms) => mock.timers.tick(ms)
let passed = 0
const test = (name, fn) => {
  fn()
  passed++
  console.log(`ok - ${name}`)
}

// 前置：A 立即显示（leading），B 已收到但仍在待显示批次
const primed = (first, second) => {
  const s = session()
  tick(WAIT * 4)
  s.receive(first)
  assert.deepEqual(s.shown, [first])
  s.receive(second)
  assert.deepEqual(s.shown, [first], 'second must still be pending')
  return s
}

test('基线：未操作时待显示批次按节流刷出', () => {
  const s = primed('A', 'B')
  tick(WAIT)
  assert.deepEqual(s.shown, ['B', 'A'])
})

test('规则1 清空：立即丢弃待显示批次，之后只显示新日志', () => {
  const s = primed('A', 'B')
  s.clear()
  assert.deepEqual(s.shown, [])
  tick(WAIT * 2)
  assert.deepEqual(s.shown, [])
  s.receive('J')
  tick(WAIT)
  assert.deepEqual(s.shown, ['J'])
})

test('规则2+3+4 暂停冻结、暂停期间不补录、恢复只补一次', () => {
  const s = primed('C', 'D')
  s.toggle()
  tick(WAIT * 2)
  assert.deepEqual(s.shown, ['C'], 'paused view must freeze')
  s.receive('H')
  tick(WAIT * 2)
  assert.deepEqual(s.shown, ['C'], 'logs received while paused are not shown')
  s.toggle()
  assert.deepEqual(s.shown, ['D', 'C'], 'resume shows pre-pause pending once')
  tick(WAIT * 2)
  assert.deepEqual(s.shown, ['D', 'C'], 'no duplicate after resume')
  s.receive('I')
  tick(WAIT)
  assert.deepEqual(s.shown, ['I', 'D', 'C'])
})

test('规则5 暂停中清空：旧批次作废，恢复后不补出', () => {
  const s = primed('C', 'D')
  s.toggle()
  s.clear()
  tick(WAIT * 2)
  s.toggle()
  tick(WAIT * 2)
  assert.deepEqual(s.shown, [])
})

test('规则5 暂停中服务端重置：旧批次作废，恢复后不补出', () => {
  const s = primed('E', 'F')
  s.toggle()
  s.reset()
  s.toggle()
  tick(WAIT * 2)
  assert.deepEqual(s.shown, [])
})

test('连续切换暂停不重复、不丢失暂停前批次', () => {
  const s = primed('C', 'D')
  s.toggle()
  s.toggle()
  s.toggle()
  s.toggle()
  tick(WAIT * 2)
  assert.deepEqual(s.shown, ['D', 'C'])
})

test('服务端重置（未暂停）：只显示重置后的日志', () => {
  const s = primed('E', 'F')
  s.reset()
  s.receive('G')
  tick(WAIT * 2)
  assert.deepEqual(s.shown, ['G'])
})

test('保留上限仍生效', () => {
  const state = { logs: [] }
  const buffer = createLogBuffer({
    wait: WAIT,
    throttle: lodash.throttle,
    isPaused: () => false,
    read: () => state.logs,
    write: (next) => (state.logs = next),
    limit: () => 2,
  })
  tick(WAIT * 4)
  for (const item of ['1', '2', '3']) buffer.add(item)
  buffer.schedule()
  assert.deepEqual(state.logs, ['3', '2'])
})

mock.timers.reset()
console.log(`log-buffer: ${passed} passed`)
