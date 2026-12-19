// node test/cache-order.mjs [--panel-source <file>] [--cache-source <cache.ts>] [--v2-source <cache.ts>]
// 面板更新缓存（IndexedDB）跨页顺序的纯函数级断言。Node 22.18+ 原生剥离 TS 类型，无额外依赖，不外联。
// - 内存 IndexedDB 桩：多个“页面”共用同一个库，readwrite 事务按 FIFO 串行；请求在微任务里回调，
//   回调结束且没有新请求时自动提交；可注入写失败、暂停回调、open 失败/blocked/挂起、versionchange。
// - fetch 桩：可手动完成，按调用栈中的模块实例（?tab=N）记录是哪一页发起的。
// - 每个“页面”是一份独立导入的模块实例。
// --panel-source 指向其它版本（基线/首版/二版的 cache.ts）时，面板函数按
//   fetchPanelUpdateWithCache → fetchWithOrderedLocalCache → fetchWithLocalCache 依次回退，用来对照。
// --v2-source 提供二版 cache.ts 时，额外运行“领票后、进入 fetch 前暂停 A”的二版反例对照。
// --v3-source 提供三版 panel-update-cache.ts（纯 URL 键）时，额外运行与三版页面共存的实跑对照。
// 桩内键按 IndexedDB 语义区分类型：字符串键 'url' 与数组键 [url, version] 是不同的键。
import assert from 'node:assert/strict'
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { parseArgs } from 'node:util'

const { values: args } = parseArgs({
  options: {
    'panel-source': { type: 'string' },
    'cache-source': { type: 'string' },
    'v2-source': { type: 'string' },
    'v3-source': { type: 'string' },
  },
})
const repo = fileURLToPath(new URL('..', import.meta.url))
const panelSource = resolve(args['panel-source'] ?? join(repo, 'src/helper/panel-update-cache.ts'))
const cacheSource = resolve(args['cache-source'] ?? join(repo, 'src/helper/cache.ts'))
const v2Source = args['v2-source'] && resolve(args['v2-source'])
const v3Source = args['v3-source'] && resolve(args['v3-source'])
// 固定测试夹具：与 commit a35833e 的 src/helper/cache.ts 原始文件逐字一致（来源与哈希见 test/fixtures/cache-a35833e.meta.json）。
// 读取仓库内固定夹具，不依赖 git 历史对象或 TEMP 私有对照文件。
const baselineText = readFileSync(join(repo, 'test/fixtures/cache-a35833e.ts'), 'utf8')
const baselineSource = join(mkdtempSync(join(tmpdir(), 'cache-order-')), 'cache.ts')
writeFileSync(baselineSource, baselineText)

const URL_ = 'https://updates.invalid/latest'
const LEGACY_KEY = 'cache/' + URL_
const BETA_KEY = 'nodekeep-beta/' + LEGACY_KEY
const VERSION = '3.30.0'
const HOUR = 3_600_000
const CURRENT = { tag_name: 'v3.30.0' }
const NEWER_A = { tag_name: 'v999.0.0-a' }
const NEWER_B = { tag_name: 'v999.0.0-b' }

// ---------- 页面识别 ----------
const pageNames = new Map()
const whoami = () => {
  const m = new Error().stack.match(/\?tab=(\d+)/)
  return m ? (pageNames.get(Number(m[1])) ?? `tab${m[1]}`) : 'test'
}

// ---------- localStorage 桩 ----------
class Storage {
  map = new Map()
  writes = []
  getItem(k) {
    return this.map.has(k) ? this.map.get(k) : null
  }
  setItem(k, v) {
    this.writes.push({ op: 'set', k, by: whoami() })
    this.map.set(k, String(v))
  }
  removeItem(k) {
    this.writes.push({ op: 'remove', k, by: whoami() })
    this.map.delete(k)
  }
}

// ---------- 内存 IndexedDB 桩 ----------
// IndexedDB 键：字符串与数组属不同类型，编码后互不相等
const keyOf = (key) => JSON.stringify(key)
const domError = (name) => new DOMException(name, name)
class FakeRequest {
  result = undefined
  error = null
  onsuccess = null
  onerror = null
  onblocked = null
  onupgradeneeded = null
}

class FakeTx {
  constructor(lib, conn, names, mode) {
    Object.assign(this, { lib, conn, names, mode })
    this.queue = []
    this.state = 'pending'
    this.oncomplete = this.onerror = this.onabort = null
    this.by = whoami()
    lib.enqueue(this)
  }
  objectStore(name) {
    if (!this.names.includes(name)) throw domError('NotFoundError')
    return {
      get: (key) => this.add('get', name, key),
      put: (value, key) => this.add('put', name, key, value),
      delete: (key) => this.add('delete', name, key),
    }
  }
  add(type, store, key, value) {
    if (this.state === 'finished') throw domError('TransactionInactiveError')
    const req = new FakeRequest()
    this.queue.push({ req, type, store, key, value, by: whoami() })
    if (this.state === 'active') this.schedule()
    return req
  }
  begin() {
    this.state = 'active'
    this.snapshot = new Map(
      [...this.lib.data].map(([name, map]) => [name, new Map(structuredClone([...map]))]),
    )
    this.schedule()
  }
  schedule() {
    if (this.scheduled) return
    this.scheduled = true
    queueMicrotask(() => this.step())
  }
  async step() {
    this.scheduled = false
    if (this.state !== 'active') return
    const next = this.queue.shift()
    if (!next) {
      const commitFault = this.lib.takeTxFault('commitFail', this)
      return this.finish(commitFault ? 'abort' : 'complete')
    }
    const { req, type, store, key, value, by } = next
    const map = this.lib.data.get(store)
    const fault = this.lib.faults.find((f) => f.match({ type, store, key, value, by }))
    if (fault?.once) this.lib.faults.splice(this.lib.faults.indexOf(fault), 1)
    if (fault?.hold) await fault.hold
    if (fault?.fail) {
      req.error = domError(fault.fail)
      const ev = { target: req, defaultPrevented: false, preventDefault: () => {} }
      ev.preventDefault = () => (ev.defaultPrevented = true)
      req.onerror?.(ev)
      if (ev.defaultPrevented) return this.schedule()
      this.onerror?.(ev)
      return this.finish('abort')
    }
    const k = keyOf(key)
    if (type === 'get') req.result = map.has(k) ? structuredClone(map.get(k)) : undefined
    else if (type === 'put') {
      map.set(k, structuredClone(value))
      this.lib.log.push({ store, key: structuredClone(key), value: structuredClone(value), by })
    } else {
      map.delete(k)
      this.lib.deletes.push({ store, key: structuredClone(key), by })
    }
    this.lib.reads.push({ type, store, key: structuredClone(key), by })
    req.onsuccess?.({ target: req })
    this.schedule()
  }
  abort() {
    if (this.state !== 'finished') this.finish('abort')
  }
  finish(kind) {
    if (this.state === 'finished') return
    this.state = 'finished'
    if (kind === 'abort') this.lib.data = this.snapshot
    const delay = kind === 'complete' && this.lib.takeTxFault('holdComplete', this)
    if (delay) {
      // 已提交：其它页面的事务可以开始，但本页的 oncomplete 推迟送达
      this.lib.next(this)
      delay.hold.then(() => this.oncomplete?.({ target: this }))
      return
    }
    setTimeout(() => {
      if (kind === 'complete') this.oncomplete?.({ target: this })
      else this.onabort?.({ target: this })
      this.lib.next(this)
    }, 0)
  }
}

class FakeIDB {
  data = null
  version = 0
  conns = new Set()
  txQueue = []
  running = null
  faults = []
  openFaults = []
  log = []
  deletes = []
  reads = []
  txFaults = []
  takeTxFault(kind, tx) {
    const f = this.txFaults.find(
      (x) =>
        x.kind === kind &&
        x.match(
          tx,
          this.log.filter((l) => l.by === tx.by),
        ),
    )
    if (f) this.txFaults.splice(this.txFaults.indexOf(f), 1)
    return f
  }
  enqueue(tx) {
    this.txQueue.push(tx)
    setTimeout(() => this.pump(), 0)
  }
  pump() {
    if (this.running || !this.txQueue.length) return
    this.running = this.txQueue.shift()
    this.running.begin()
  }
  next(tx) {
    if (this.running === tx) this.running = null
    this.pump()
  }
  open(name, version) {
    assert.ok(['zashboard-cache', 'nodekeep-beta/zashboard-cache'].includes(name))
    const req = new FakeRequest()
    const by = whoami()
    setTimeout(() => {
      const fault = this.openFaults.find((f) => f.match(by))
      if (fault) this.openFaults.splice(this.openFaults.indexOf(fault), 1)
      if (fault?.kind === 'error') {
        req.error = domError('UnknownError')
        return req.onerror?.({ target: req })
      }
      if (fault?.kind === 'blocked') return req.onblocked?.({ target: req })
      if (fault?.kind === 'hang') return
      const conn = this.connect()
      req.result = conn
      if (version > this.version) {
        this.version = version
        this.data ??= new Map()
        req.onupgradeneeded?.({ target: req })
      }
      req.onsuccess?.({ target: req })
    }, 0)
    return req
  }
  connect() {
    const conn = {
      closed: false,
      onversionchange: null,
      onclose: null,
      objectStoreNames: { contains: (n) => this.data?.has(n) ?? false },
      createObjectStore: (n) => this.data.set(n, new Map()),
      transaction: (names, mode) => {
        if (conn.closed) throw domError('InvalidStateError')
        return new FakeTx(this, conn, [names].flat(), mode)
      },
      close: () => {
        conn.closed = true
        this.conns.delete(conn)
      },
    }
    this.conns.add(conn)
    return conn
  }
  fireVersionChange() {
    for (const c of [...this.conns]) c.onversionchange?.({})
  }
  store(name) {
    return this.data?.get(name)
  }
}

// ---------- navigator.locks 桩（仅二版代码会用到） ----------
let lockMode = 'mock' // mock | none | broken | mixed（只有 A 页看得到锁）
let holdNextLockResult // 二版反例对照：锁回调结束后先释放锁，但推迟把结果交还给 A
const queues = new Map()
const locks = {
  request(name, options, callback) {
    const prev = queues.get(name) ?? Promise.resolve()
    const hold = holdNextLockResult
    holdNextLockResult = undefined
    const run = prev.then(async () => {
      await new Promise((r) => setTimeout(r, 0))
      return callback({ name, mode: options.mode })
    })
    queues.set(
      name,
      run.catch(() => {}),
    )
    return hold ? run.then(async (v) => (await hold, v)) : run
  },
}
const brokenLocks = { request: () => Promise.reject(domError('SecurityError')) }
Object.defineProperty(globalThis, 'navigator', {
  configurable: true,
  get: () => {
    if (lockMode === 'mock') return { locks }
    if (lockMode === 'broken') return { locks: brokenLocks }
    if (lockMode === 'mixed') return whoami() === 'A' ? { locks } : {}
    return {}
  },
})

// ---------- fetch / 时间 ----------
let now = 1_000_000
let randoms = []
const realRandom = Math.random
Date.now = () => now
Math.random = () => (randoms.length ? randoms.shift() : realRandom())

let fetches = []
globalThis.fetch = (url) => {
  let resolve, reject
  const promise = new Promise((res, rej) => ((resolve = res), (reject = rej)))
  fetches.push({ url, by: whoami(), resolve, reject })
  return promise
}
const ok = (data) => ({ ok: true, status: 200, statusText: 'OK', json: async () => data })
const bad = (status) => ({ ok: false, status, statusText: 'ERR', json: async () => ({}) })
const badJson = () => ({
  ok: true,
  status: 200,
  statusText: 'OK',
  json: async () => JSON.parse('{'),
})
const tick = async (n = 5) => {
  for (let i = 0; i < n; i++) await new Promise((r) => setTimeout(r, 0))
}
const until = async (cond, label) => {
  for (let i = 0; i < 400 && !cond(); i++) await tick(1)
  assert.ok(cond(), label)
}
const fetchOf = (page) => {
  const f = fetches.find((x) => x.by === page)
  assert.ok(f, `${page} 应已发起 fetch`)
  return f
}
const untilFetchOf = (page) => until(() => fetches.some((f) => f.by === page), `${page} 发起 fetch`)

// ---------- 页面 ----------
let tabId = 0
let idb
const openPage = async (name, path = panelSource) => {
  const id = ++tabId
  pageNames.set(id, name)
  const mod = await import(`${pathToFileURL(path).href}?tab=${id}`)
  return mod.fetchPanelUpdateWithCache ?? mod.fetchWithOrderedLocalCache ?? mod.fetchWithLocalCache
}
const openCorePage = async (name, path) => {
  const id = ++tabId
  pageNames.set(id, name)
  return (await import(`${pathToFileURL(path).href}?tab=${id}`)).fetchWithLocalCache
}
// 刷新：新页面读取一次，返回结果和新增查询次数
const refresh = async (version = VERSION, path = panelSource) => {
  const before = fetches.length
  const page = await openPage(`R${tabId}`, path)
  const p = page(URL_, version)
  await tick(20)
  if (fetches.length > before) {
    fetches.at(-1).resolve(ok({ tag_name: 'refetched' }))
  }
  return { data: await p, queries: fetches.length - before }
}
const tickets = () =>
  Object.fromEntries(
    (idb.log ?? [])
      .filter((l) => l.store === 'panel-update-meta')
      .map((l) => [l.by, l.value.counter]),
  )

const stray = []
process.on('unhandledRejection', (e) => stray.push(String(e?.message ?? e)))
const warns = []
console.warn = (...a) => warns.push(a.map(String).join(' '))

const reset = () => {
  globalThis.localStorage = new Storage()
  idb = new FakeIDB()
  globalThis.indexedDB = idb
  fetches = []
  randoms = []
  now = 1_000_000
  lockMode = 'mock'
  holdNextLockResult = undefined
  stray.length = 0
  warns.length = 0
}
const panelWritesToLocalStorage = () =>
  globalThis.localStorage.writes.filter((w) => w.by !== 'test' && w.by !== 'OLD')

const cases = []
const test = (name, fn) => cases.push({ name, fn })

// ---------- 1. 两页读空后强制交错 ----------
const raceAB = async ({ completeFirst, a, b, mode = 'mock' }) => {
  lockMode = mode
  const A = await openPage('A')
  const B = await openPage('B')
  const pA = A(URL_, VERSION)
  const pB = B(URL_, VERSION) // 同一轮事件循环发起：两页都在 fetch 之前读到空
  await untilFetchOf('A')
  await untilFetchOf('B')
  const results = {}
  const order = completeFirst === 'A' ? ['A', 'B'] : ['B', 'A']
  for (const page of order) {
    fetchOf(page).resolve(ok(page === 'A' ? a : b))
    results[page] = await (page === 'A' ? pA : pB)
  }
  return results
}
for (const mode of ['mock', 'none', 'broken', 'mixed']) {
  const modeLabel = {
    mock: '有 Web Locks',
    none: '无 Web Locks',
    broken: '拒锁',
    mixed: '仅 A 页有锁（部分降级）',
  }[mode]
  for (const [vLabel, a, b] of [
    ['先发较新/后发当前', NEWER_A, CURRENT],
    ['先发当前/后发较新', CURRENT, NEWER_B],
  ]) {
    for (const completeFirst of ['A', 'B']) {
      test(`1 ${modeLabel}｜${vLabel}｜${completeFirst} 先完成：B 胜，刷新零查询`, async () => {
        const r = await raceAB({ completeFirst, a, b, mode })
        assert.deepEqual(r.B, b)
        assert.deepEqual(r.A, completeFirst === 'B' ? b : a)
        const t = tickets()
        if (Object.keys(t).length) assert.ok(t.B > t.A, `票号 B>A：${JSON.stringify(t)}`)
        const after = await refresh()
        assert.deepEqual(after.data, b)
        assert.equal(after.queries, 0)
      })
    }
  }
}

// ---------- 2. 实际请求入口顺序 ----------
test('2 领票后、进入 fetch 前暂停 A：B 不可能先进入 fetch，fetch 顺序与票号一致', async () => {
  let release
  idb.faults.push({
    once: true,
    hold: new Promise((r) => (release = r)),
    match: ({ type, store, by }) => type === 'put' && store === 'panel-update-meta' && by === 'A',
  })
  const A = await openPage('A')
  const B = await openPage('B')
  const pA = A(URL_, VERSION)
  await tick(10)
  const pB = B(URL_, VERSION)
  await tick(30)
  assert.equal(fetches.length, 0, 'A 暂停期间 B 不能领票或进入 fetch')
  release()
  await untilFetchOf('B')
  assert.deepEqual(
    fetches.map((f) => f.by),
    ['A', 'B'],
  )
  const t = tickets()
  assert.ok(t.A < t.B, JSON.stringify(t))
  fetchOf('B').resolve(ok(CURRENT))
  fetchOf('A').resolve(ok(NEWER_A))
  await Promise.all([pA, pB])
  assert.deepEqual((await refresh()).data, CURRENT)
})

test('2b A 的领票事务已提交但 oncomplete 推迟送达：B 先领到后一张票，fetch 顺序仍与票号一致', async () => {
  let release
  idb.txFaults.push({
    kind: 'holdComplete',
    hold: new Promise((r) => (release = r)),
    match: (tx, writes) => tx.by === 'A' && writes.some((w) => w.store === 'panel-update-meta'),
  })
  const A = await openPage('A')
  const B = await openPage('B')
  const pA = A(URL_, VERSION)
  await until(() => tickets().A === 1, 'A 领票 1')
  const pB = B(URL_, VERSION)
  await until(() => tickets().B === 2, 'B 领票 2')
  await tick(10)
  release()
  await untilFetchOf('A')
  await untilFetchOf('B')
  assert.deepEqual(
    fetches.map((f) => f.by),
    ['A', 'B'],
    'fetch 入口顺序 = 票号顺序',
  )
  fetchOf('B').resolve(ok(CURRENT))
  fetchOf('A').resolve(ok(NEWER_A))
  await Promise.all([pA, pB])
  assert.deepEqual((await refresh()).data, CURRENT)
})

if (v2Source) {
  test('2c 二版反例对照：同一插入点让 fetch 顺序与票号顺序反转（记录性断言）', async () => {
    let release
    holdNextLockResult = new Promise((r) => (release = r))
    const A = await openPage('A', v2Source)
    const B = await openPage('B', v2Source)
    const pA = A(URL_, VERSION)
    await until(() => globalThis.localStorage.getItem('cache-seq/' + URL_) === '1', 'A 领票 1')
    const pB = B(URL_, VERSION)
    await untilFetchOf('B')
    release()
    await untilFetchOf('A')
    const seqWrites = globalThis.localStorage.writes
      .filter((w) => w.k.startsWith('cache-seq/'))
      .map((w) => w.by)
    assert.deepEqual(seqWrites, ['A', 'B'], '票号顺序 A=1、B=2')
    assert.deepEqual(
      fetches.map((f) => f.by),
      ['B', 'A'],
      '二版：B 先进入 fetch',
    )
    fetchOf('B').resolve(ok(CURRENT))
    fetchOf('A').resolve(ok(NEWER_A))
    await Promise.all([pA, pB])
  })
}

// ---------- 3. 同毫秒 ----------
test('3 同毫秒：固定时间与随机数，A 页内序号与随机值更大，结果只由票号决定', async () => {
  lockMode = 'none'
  const A = await openPage('A')
  const B = await openPage('B')
  const warm = A(URL_, VERSION).catch(() => {})
  await untilFetchOf('A')
  fetchOf('A').reject(new Error('warmup'))
  await warm
  fetches = []
  randoms = [0.99, 0.01]
  const pA = A(URL_, VERSION)
  await untilFetchOf('A')
  const pB = B(URL_, VERSION)
  await untilFetchOf('B')
  fetchOf('B').resolve(ok(CURRENT))
  assert.deepEqual(await pB, CURRENT)
  fetchOf('A').resolve(ok(NEWER_A))
  assert.deepEqual(await pA, CURRENT)
  const after = await refresh()
  assert.deepEqual(after.data, CURRENT)
  assert.equal(after.queries, 0)
})

// ---------- 4. 后发失败、先发成功 ----------
for (const [label, fail] of [
  ['fetch 拒绝', (f) => f.reject(new TypeError('network'))],
  ['非 2xx', (f) => f.resolve(bad(503))],
  ['坏 JSON', (f) => f.resolve(badJson())],
]) {
  for (const failFirst of [true, false]) {
    test(`4 后发失败（${label}，${failFirst ? 'B 先失败' : 'A 先成功'}）：A 保留，B 抛错不写不删`, async () => {
      const A = await openPage('A')
      const B = await openPage('B')
      const pA = A(URL_, VERSION)
      await untilFetchOf('A')
      const pB = B(URL_, VERSION)
      await untilFetchOf('B')
      if (failFirst) {
        fail(fetchOf('B'))
        await assert.rejects(pB)
        fetchOf('A').resolve(ok(NEWER_A))
        assert.deepEqual(await pA, NEWER_A)
      } else {
        fetchOf('A').resolve(ok(NEWER_A))
        assert.deepEqual(await pA, NEWER_A)
        fail(fetchOf('B'))
        await assert.rejects(pB)
      }
      const after = await refresh()
      assert.deepEqual(after.data, NEWER_A)
      assert.equal(after.queries, 0)
    })
  }
}

// ---------- 5. 计数写失败后恢复 ----------
for (const completeFirst of ['A', 'B']) {
  test(`5 A 首个计数写失败，B 正常领票（${completeFirst} 先完成）：无同票覆盖，B 胜，A 只返回不写，之后正常写入`, async () => {
    idb.faults.push({
      once: true,
      fail: 'QuotaExceededError',
      match: ({ type, store, by }) => type === 'put' && store === 'panel-update-meta' && by === 'A',
    })
    const A = await openPage('A')
    const B = await openPage('B')
    const pA = A(URL_, VERSION)
    await untilFetchOf('A')
    const pB = B(URL_, VERSION)
    await untilFetchOf('B')
    const order = completeFirst === 'A' ? ['A', 'B'] : ['B', 'A']
    const res = {}
    for (const page of order) {
      fetchOf(page).resolve(ok(page === 'A' ? NEWER_A : CURRENT))
      res[page] = await (page === 'A' ? pA : pB)
    }
    assert.deepEqual(res.A, NEWER_A, 'A 返回自己的结果')
    assert.deepEqual(res.B, CURRENT)
    const entryWrites = idb.log.filter((l) => l.store === 'panel-update')
    assert.deepEqual(
      entryWrites.map((l) => l.by),
      ['B'],
      'A 不写共享结果',
    )
    const after = await refresh()
    assert.deepEqual(after.data, CURRENT)
    assert.equal(after.queries, 0)
    // 之后再发起一次正常请求（缓存过期后），能正常领票并写入
    now += HOUR
    const C = await openPage('C')
    const pC = C(URL_, VERSION)
    await untilFetchOf('C')
    fetchOf('C').resolve(ok(NEWER_B))
    assert.deepEqual(await pC, NEWER_B)
    const again = await refresh()
    assert.deepEqual(again.data, NEWER_B)
    assert.equal(again.queries, 0)
  })
}

for (const completeFirst of ['A', 'B']) {
  test(`5b A 计数写成功但领票事务提交失败（票号回滚，B 拿到同号票，${completeFirst} 先完成）：A 不写，B 胜`, async () => {
    idb.txFaults.push({
      kind: 'commitFail',
      match: (tx, writes) => tx.by === 'A' && writes.some((w) => w.store === 'panel-update-meta'),
    })
    const A = await openPage('A')
    const B = await openPage('B')
    const pA = A(URL_, VERSION)
    await untilFetchOf('A')
    const pB = B(URL_, VERSION)
    await untilFetchOf('B')
    const res = {}
    for (const page of completeFirst === 'A' ? ['A', 'B'] : ['B', 'A']) {
      fetchOf(page).resolve(ok(page === 'A' ? NEWER_A : CURRENT))
      res[page] = await (page === 'A' ? pA : pB)
    }
    assert.deepEqual(res.A, NEWER_A)
    assert.deepEqual(res.B, CURRENT)
    assert.deepEqual(
      idb.log.filter((l) => l.store === 'panel-update').map((l) => l.by),
      ['B'],
    )
    const after = await refresh()
    assert.deepEqual(after.data, CURRENT)
    assert.equal(after.queries, 0)
  })
}

// ---------- 6. 事务 2 写失败 ----------
test('6a 事务 2 put 出错且已有本版本有效条目：不抛错，返回本次数据；刷新命中该条目、零查询', async () => {
  const A = await openPage('A')
  const B = await openPage('B')
  const pA = A(URL_, VERSION)
  await untilFetchOf('A')
  const pB = B(URL_, VERSION)
  await untilFetchOf('B')
  fetchOf('A').resolve(ok(NEWER_A))
  assert.deepEqual(await pA, NEWER_A)
  idb.faults.push({
    once: true,
    fail: 'QuotaExceededError',
    match: ({ type, store, by }) => type === 'put' && store === 'panel-update' && by === 'B',
  })
  fetchOf('B').resolve(ok(CURRENT))
  assert.deepEqual(await pB, CURRENT)
  const after = await refresh()
  assert.deepEqual(after.data, NEWER_A)
  assert.equal(after.queries, 0)
})

test('6b 事务 2 put 出错且本版本无条目：不抛错，未持久化，刷新重新请求', async () => {
  const A = await openPage('A')
  idb.faults.push({
    once: true,
    fail: 'QuotaExceededError',
    match: ({ type, store, by }) => type === 'put' && store === 'panel-update' && by === 'A',
  })
  const p = A(URL_, VERSION)
  await untilFetchOf('A')
  fetchOf('A').resolve(ok(NEWER_A))
  assert.deepEqual(await p, NEWER_A)
  assert.equal(idb.store('panel-update').size, 0)
  const after = await refresh()
  assert.equal(after.queries, 1)
  assert.deepEqual(after.data, { tag_name: 'refetched' })
})

test('6c 事务 2 put 成功后事务中止：回滚不持久化，返回本次数据，刷新重新请求', async () => {
  idb.txFaults.push({
    kind: 'commitFail',
    match: (tx, writes) => tx.by === 'A' && writes.some((w) => w.store === 'panel-update'),
  })
  const A = await openPage('A')
  const p = A(URL_, VERSION)
  await untilFetchOf('A')
  fetchOf('A').resolve(ok(NEWER_A))
  assert.deepEqual(await p, NEWER_A)
  assert.equal(
    idb.log.filter((l) => l.store === 'panel-update' && l.by === 'A').length,
    1,
    'put 本身已成功执行',
  )
  assert.equal(idb.store('panel-update').size, 0, '事务中止后已回滚')
  const after = await refresh()
  assert.equal(after.queries, 1)
  assert.deepEqual(after.data, { tag_name: 'refetched' })
})

test('6d 事务 2 put 成功后中止，且已有本版本有效条目：刷新命中原条目、零查询', async () => {
  const A = await openPage('A')
  const B = await openPage('B')
  const pA = A(URL_, VERSION)
  await untilFetchOf('A')
  const pB = B(URL_, VERSION)
  await untilFetchOf('B')
  fetchOf('A').resolve(ok(NEWER_A))
  assert.deepEqual(await pA, NEWER_A)
  idb.txFaults.push({
    kind: 'commitFail',
    match: (tx, writes) => tx.by === 'B' && writes.some((w) => w.store === 'panel-update'),
  })
  fetchOf('B').resolve(ok(CURRENT))
  assert.deepEqual(await pB, CURRENT)
  const after = await refresh()
  assert.deepEqual(after.data, NEWER_A)
  assert.equal(after.queries, 0)
})

// ---------- 11. 跨应用版本隔离（[url, version] 键） ----------
const VA = '3.30.0'
const VB = '3.31.0'
const entryOf = (version) => idb.store('panel-update')?.get(keyOf([URL_, version]))
const seedEntry = (key, value) => {
  idb.data ??= new Map([
    ['panel-update', new Map()],
    ['panel-update-meta', new Map()],
  ])
  idb.version ||= 1
  idb.data.get('panel-update').set(keyOf(key), structuredClone(value))
}
const seedMeta = (meta) => {
  seedEntry([URL_, '__seed__'], { timestamp: 0, version: '__seed__', data: null, seq: 0 })
  idb.data.get('panel-update').delete(keyOf([URL_, '__seed__']))
  idb.data.get('panel-update-meta').set(keyOf(URL_), meta)
}
for (const completeFirst of ['A', 'B']) {
  test(`11a 跨版本：A 用 vA 先发、B 用 vB 后发，${completeFirst} 先提交：两版本条目都保留，互不删除、互不覆盖`, async () => {
    const A = await openPage('A')
    const B = await openPage('B')
    const pA = A(URL_, VA)
    await untilFetchOf('A')
    const pB = B(URL_, VB)
    await untilFetchOf('B')
    const res = {}
    for (const page of completeFirst === 'A' ? ['A', 'B'] : ['B', 'A']) {
      fetchOf(page).resolve(ok(page === 'A' ? NEWER_A : CURRENT))
      res[page] = await (page === 'A' ? pA : pB)
    }
    assert.deepEqual(res.A, NEWER_A, 'A 返回自己版本的结果')
    assert.deepEqual(res.B, CURRENT)
    assert.deepEqual(entryOf(VA)?.data, NEWER_A)
    assert.equal(entryOf(VA)?.seq, 1)
    assert.deepEqual(entryOf(VB)?.data, CURRENT)
    assert.equal(entryOf(VB)?.seq, 2)
    assert.deepEqual(idb.deletes, [], '没有删除任何条目')
    // 两页各自重读（同一模块实例）与新页刷新，都命中自己版本，零查询
    const before = fetches.length
    assert.deepEqual(await A(URL_, VA), NEWER_A)
    assert.deepEqual(await B(URL_, VB), CURRENT)
    assert.equal(fetches.length, before)
    const ra = await refresh(VA)
    const rb = await refresh(VB)
    assert.deepEqual([ra.data, ra.queries], [NEWER_A, 0])
    assert.deepEqual([rb.data, rb.queries], [CURRENT, 0])
  })
}

for (const completeFirst of ['A', 'B']) {
  test(`11e 跨版本行为对照（只看返回值与刷新，${completeFirst} 先提交）：两版本刷新都命中自己的结果、零查询`, async () => {
    const A = await openPage('A')
    const B = await openPage('B')
    const pA = A(URL_, VA)
    await untilFetchOf('A')
    const pB = B(URL_, VB)
    await untilFetchOf('B')
    for (const page of completeFirst === 'A' ? ['A', 'B'] : ['B', 'A']) {
      fetchOf(page).resolve(ok(page === 'A' ? NEWER_A : CURRENT))
      await (page === 'A' ? pA : pB)
    }
    const rb = await refresh(VB)
    assert.deepEqual([rb.data, rb.queries], [CURRENT, 0], 'B 的已提交结果未被 A 迟到覆盖')
    const ra = await refresh(VA)
    assert.deepEqual([ra.data, ra.queries], [NEWER_A, 0], 'A 的结果未被 B 删除')
  })
}

for (const otherExpired of [false, true]) {
  test(`11b 过期边界：其他版本条目${otherExpired ? '已过期' : '仍有效'}时本版本读写不受影响；本版本过期后只删自己的键`, async () => {
    const other = {
      timestamp: otherExpired ? now - HOUR - 1 : now - 10,
      version: VB,
      data: NEWER_B,
      seq: 7,
    }
    seedEntry([URL_, VB], other)
    seedMeta({ counter: 7, migrated: true })
    const A = await openPage('A')
    const p = A(URL_, VA)
    await untilFetchOf('A')
    fetchOf('A').resolve(ok(CURRENT))
    assert.deepEqual(await p, CURRENT)
    assert.equal(entryOf(VA).seq, 8, '共用计数：票号接在其他版本之后')
    assert.deepEqual(entryOf(VB), other, '其他版本条目原样保留')
    const hit = await refresh(VA)
    assert.deepEqual([hit.data, hit.queries], [CURRENT, 0])
    now += HOUR
    const expired = await refresh(VA)
    assert.equal(expired.queries, 1)
    assert.ok(idb.deletes.length >= 1)
    for (const d of idb.deletes) assert.deepEqual(d.key, [URL_, VA], '只删除本版本的键')
    assert.deepEqual(entryOf(VB), other, '其他版本条目仍未被删除')
    assert.ok(
      idb.reads.every((r) => r.store !== 'panel-update' || r.key[1] === VA),
      '本版本页面从不读写其他版本的键',
    )
  })
}

test('11c 三版纯 URL 键条目存在：完全忽略（不读、不写、不删），票号接续共用计数', async () => {
  const legacyV3 = { timestamp: now - 10, version: VERSION, data: NEWER_A, seq: 5 }
  seedEntry(URL_, legacyV3)
  seedMeta({ counter: 5, migrated: true })
  const A = await openPage('A')
  const p = A(URL_, VERSION)
  await untilFetchOf('A')
  fetchOf('A').resolve(ok(CURRENT))
  assert.deepEqual(await p, CURRENT, '不命中三版的纯 URL 键条目')
  assert.deepEqual(idb.store('panel-update').get(keyOf(URL_)), legacyV3, '三版条目原样保留')
  assert.ok(
    idb.reads.every((r) => r.store !== 'panel-update' || Array.isArray(r.key)),
    '从不访问字符串键',
  )
  assert.equal(entryOf(VERSION).seq, 6)
  assert.deepEqual(await refresh().then((r) => [r.data, r.queries]), [CURRENT, 0])
})

if (v3Source) {
  for (const [first, completeFirst] of [
    ['v3', 'A'],
    ['v3', 'B'],
    ['v31', 'A'],
    ['v31', 'B'],
  ]) {
    test(`11d 与三版页面实跑共存（${first === 'v3' ? 'A=三版先发、B=本版后发' : 'A=本版先发、B=三版后发'}，${completeFirst} 先完成）：共用计数顺序正确、互不影响`, async () => {
      const pathA = first === 'v3' ? v3Source : panelSource
      const pathB = first === 'v3' ? panelSource : v3Source
      const A = await openPage('A', pathA)
      const B = await openPage('B', pathB)
      const pA = A(URL_, VERSION)
      await untilFetchOf('A')
      const pB = B(URL_, VERSION)
      await untilFetchOf('B')
      const t = tickets()
      assert.ok(t.A < t.B, `共用计数：A 票号小于 B ${JSON.stringify(t)}`)
      assert.deepEqual(
        fetches.map((f) => f.by),
        ['A', 'B'],
      )
      for (const page of completeFirst === 'A' ? ['A', 'B'] : ['B', 'A']) {
        fetchOf(page).resolve(ok(page === 'A' ? NEWER_A : CURRENT))
        await (page === 'A' ? pA : pB)
      }
      const v31Data = first === 'v3' ? CURRENT : NEWER_A
      const v3Data = first === 'v3' ? NEWER_A : CURRENT
      assert.deepEqual(entryOf(VERSION)?.data, v31Data, '本版条目只含本版页面的结果')
      assert.deepEqual(
        idb.store('panel-update').get(keyOf(URL_))?.data,
        v3Data,
        '三版条目只含三版页面的结果',
      )
      const r31 = await refresh(VERSION, panelSource)
      assert.deepEqual([r31.data, r31.queries], [v31Data, 0])
      const r3 = await refresh(VERSION, v3Source)
      assert.deepEqual([r3.data, r3.queries], [v3Data, 0])
    })
  }
}

// ---------- 7. 旧缓存迁移 ----------
const legacy = (o) => JSON.stringify(o)
test('7a 有效旧条目导入并命中（零查询），迁移后修改 localStorage 不影响新版', async () => {
  globalThis.localStorage.map.set(
    LEGACY_KEY,
    legacy({ timestamp: now - 1000, version: VERSION, data: NEWER_A }),
  )
  const first = await refresh()
  assert.deepEqual(first.data, NEWER_A)
  assert.equal(first.queries, 0)
  assert.deepEqual(
    idb.log.filter((l) => l.store === 'panel-update').map((l) => [l.value.seq, l.value.timestamp]),
    [[0, 1_000_000 - 1000]],
    '以 seq 0、原 timestamp 导入',
  )
  // 旧页面继续写 localStorage（较新时间、不同结果），新版完全不受影响
  globalThis.localStorage.map.set(
    LEGACY_KEY,
    legacy({ timestamp: now, version: VERSION, data: { tag_name: 'legacy-later' } }),
  )
  const second = await refresh()
  assert.deepEqual(second.data, NEWER_A)
  // 导入条目保留原 timestamp：过期后重新查询，且不会再读 localStorage
  now += HOUR
  const third = await refresh()
  assert.equal(third.queries, 1)
  assert.deepEqual(third.data, { tag_name: 'refetched' })
  assert.deepEqual(panelWritesToLocalStorage(), [], '新代码对 localStorage 零写入')
})

for (const [label, raw] of [
  ['过期', legacy({ timestamp: 1_000_000 - HOUR - 1, version: VERSION, data: NEWER_A })],
  ['版本不符', legacy({ timestamp: 1_000_000, version: '3.29.0', data: NEWER_A })],
  ['坏 JSON', '{broken'],
  ['结构错误（timestamp 非数字）', legacy({ timestamp: 'x', version: VERSION, data: NEWER_A })],
  ['结构错误（缺 data）', legacy({ timestamp: 1_000_000, version: VERSION })],
  ['结构错误（null）', 'null'],
]) {
  test(`7b 旧条目${label}：不导入，重新查询，localStorage 不被改动`, async () => {
    globalThis.localStorage.map.set(LEGACY_KEY, raw)
    const r = await refresh()
    assert.equal(r.queries, 1)
    assert.deepEqual(r.data, { tag_name: 'refetched' })
    assert.equal(globalThis.localStorage.getItem(LEGACY_KEY), raw)
    assert.deepEqual(panelWritesToLocalStorage(), [])
    assert.deepEqual(
      idb.log.filter((l) => l.store === 'panel-update' && l.value.seq === 0),
      [],
      '旧条目未被导入',
    )
  })
}

test('7c 新旧页面并存：旧版页面迟到写 localStorage，新版两页结果不受影响', async () => {
  const OLD = await openCorePage('OLD', baselineSource)
  const A = await openPage('A')
  const B = await openPage('B')
  const pOld = OLD(URL_, VERSION)
  const pA = A(URL_, VERSION)
  await untilFetchOf('A')
  const pB = B(URL_, VERSION)
  await untilFetchOf('B')
  await untilFetchOf('OLD')
  fetchOf('B').resolve(ok(CURRENT))
  fetchOf('A').resolve(ok(NEWER_A))
  await Promise.all([pA, pB])
  fetchOf('OLD').resolve(ok({ tag_name: 'old-page' }))
  await pOld
  assert.equal(JSON.parse(globalThis.localStorage.getItem(LEGACY_KEY)).data.tag_name, 'old-page')
  const after = await refresh()
  assert.deepEqual(after.data, CURRENT)
  assert.equal(after.queries, 0)
  assert.deepEqual(panelWritesToLocalStorage(), [])
})

// ---------- 8. 不可用与降级 ----------
const assertNoShared = () => {
  const store = idb.store?.('panel-update')
  assert.ok(!store || store.size === 0, '不应写共享结果')
}
test('8a indexedDB 不存在：直接 fetch，不读写共享结果，不写 localStorage，不抛未处理异常', async () => {
  delete globalThis.indexedDB
  globalThis.localStorage.map.set(
    LEGACY_KEY,
    legacy({ timestamp: now, version: VERSION, data: NEWER_A }),
  )
  const A = await openPage('A')
  const p = A(URL_, VERSION)
  await untilFetchOf('A')
  fetchOf('A').resolve(ok(CURRENT))
  assert.deepEqual(await p, CURRENT)
  assert.deepEqual(panelWritesToLocalStorage(), [])
  assert.deepEqual(stray, [])
})

for (const kind of ['error', 'blocked', 'hang']) {
  test(`8b open ${kind === 'hang' ? '超时（3 秒）' : kind === 'error' ? '出错' : 'blocked'}：直接 fetch 不写共享，下次调用重试打开成功`, async () => {
    idb.openFaults.push({ kind, match: (by) => by === 'A' })
    const A = await openPage('A')
    const p = A(URL_, VERSION)
    // 挂起的 open 需等待模块内 3 秒超时
    if (kind === 'hang') {
      await new Promise((r) => setTimeout(r, 2500))
      assert.equal(fetches.length, 0, '超时前不发请求')
      await new Promise((r) => setTimeout(r, 800))
    }
    await until(() => fetches.length === 1, 'A 直接 fetch')
    fetchOf('A').resolve(ok(NEWER_A))
    assert.deepEqual(await p, NEWER_A)
    assertNoShared()
    fetches = []
    const p2 = A(URL_, VERSION)
    await untilFetchOf('A')
    fetchOf('A').resolve(ok(CURRENT))
    assert.deepEqual(await p2, CURRENT)
    const after = await refresh()
    assert.deepEqual(after.data, CURRENT)
    assert.equal(after.queries, 0)
    assert.deepEqual(stray, [])
    assert.deepEqual(panelWritesToLocalStorage(), [])
  })
}

for (const completeFirst of ['A', 'B']) {
  test(`8c 单页失败（A open 出错，B 正常，${completeFirst} 先完成）：A 不污染共享，B 正确`, async () => {
    idb.openFaults.push({ kind: 'error', match: (by) => by === 'A' })
    const A = await openPage('A')
    const B = await openPage('B')
    const pA = A(URL_, VERSION)
    await untilFetchOf('A')
    const pB = B(URL_, VERSION)
    await untilFetchOf('B')
    for (const page of completeFirst === 'A' ? ['A', 'B'] : ['B', 'A']) {
      fetchOf(page).resolve(ok(page === 'A' ? NEWER_A : CURRENT))
      await (page === 'A' ? pA : pB)
    }
    assert.deepEqual(await pA, NEWER_A)
    assert.deepEqual(await pB, CURRENT)
    const after = await refresh()
    assert.deepEqual(after.data, CURRENT)
    assert.equal(after.queries, 0)
    assert.deepEqual(stray, [])
  })
}

test('8d 连接被意外关闭（transaction 抛错）：本页直接 fetch，不抛错', async () => {
  const A = await openPage('A')
  const warm = A(URL_, VERSION)
  await untilFetchOf('A')
  fetchOf('A').resolve(ok(CURRENT))
  await warm
  for (const c of idb.conns) c.closed = true
  now += HOUR
  fetches = []
  const p = A(URL_, VERSION)
  await untilFetchOf('A')
  fetchOf('A').resolve(ok(NEWER_A))
  assert.deepEqual(await p, NEWER_A)
  assert.deepEqual(stray, [])
})

test('8e onversionchange：关闭连接，下次调用重新打开并正常命中', async () => {
  const A = await openPage('A')
  const p = A(URL_, VERSION)
  await untilFetchOf('A')
  fetchOf('A').resolve(ok(CURRENT))
  await p
  idb.fireVersionChange()
  assert.equal(idb.conns.size, 0, '收到 versionchange 后连接已关闭')
  const before = fetches.length
  assert.deepEqual(await A(URL_, VERSION), CURRENT)
  assert.equal(fetches.length, before)
})

// ---------- 9. 内核路径 ----------
const coreScenario = async (path, key) => {
  reset()
  const A = await openCorePage('A', path)
  const B = await openCorePage('B', path)
  const pA = A(URL_, '1.19.0')
  await tick()
  now += 3
  const pB = B(URL_, '1.19.0')
  await tick()
  fetchOf('B').resolve(ok({ assets: [{ name: 'mihomo-1.19.1' }] }))
  const rb = await pB
  const afterB = globalThis.localStorage.getItem(key)
  now += 3
  fetchOf('A').resolve(ok({ assets: [{ name: 'mihomo-1.19.0' }] }))
  const ra = await pA
  now += 3
  const hit = await A(URL_, '1.19.0')
  return {
    ra,
    rb,
    afterB,
    final: globalThis.localStorage.getItem(key),
    hit,
    keys: [...globalThis.localStorage.map.keys()],
    queries: fetches.length,
  }
}
test('9a 内核路径：同一组乱序输入下返回值与最终缓存与基线逐项相同', async () => {
  const base = await coreScenario(baselineSource, LEGACY_KEY)
  const mine = await coreScenario(cacheSource, BETA_KEY)
  assert.deepEqual(mine, { ...base, keys: [BETA_KEY] })
  assert.equal(base.ra.assets[0].name, 'mihomo-1.19.0')
})
test('9b 内核更新缓存忽略正式版命中，刷新过期 Beta 缓存保留正式值', async () => {
  const stable = legacy({ timestamp: now, version: VERSION, data: NEWER_B })
  globalThis.localStorage.map.set(LEGACY_KEY, stable)
  globalThis.localStorage.map.set(
    BETA_KEY,
    legacy({ timestamp: now - HOUR, version: VERSION, data: NEWER_A }),
  )
  const core = await openCorePage('A', cacheSource)
  const result = core(URL_, VERSION)
  await untilFetchOf('A')
  fetchOf('A').resolve(ok(CURRENT))
  assert.deepEqual(await result, CURRENT)
  assert.equal(globalThis.localStorage.getItem(LEGACY_KEY), stable)
  assert.deepEqual(
    globalThis.localStorage.writes.map(({ op, k }) => [op, k]),
    [
      ['remove', BETA_KEY],
      ['set', BETA_KEY],
    ],
  )
})

// ---------- 10. 命中与 TTL ----------
test('10 命中零查询；TTL 过期后重新查询并写入', async () => {
  const A = await openPage('A')
  const p = A(URL_, VERSION)
  await untilFetchOf('A')
  fetchOf('A').resolve(ok(CURRENT))
  assert.deepEqual(await p, CURRENT)
  now += HOUR - 1
  const hit = await refresh()
  assert.deepEqual(hit.data, CURRENT)
  assert.equal(hit.queries, 0)
  now += 1
  const expired = await refresh()
  assert.equal(expired.queries, 1)
  assert.deepEqual(expired.data, { tag_name: 'refetched' })
  const after = await refresh()
  assert.equal(after.queries, 0)
  assert.deepEqual(after.data, { tag_name: 'refetched' })
  const other = await refresh('3.31.0')
  assert.equal(other.queries, 1, '版本不符视为未命中')
})

// ---------- 运行 ----------
console.log(`panel: ${panelSource}\ncache: ${cacheSource}`)
let failed = 0
for (const { name, fn } of cases) {
  reset()
  try {
    await fn()
    await tick()
    assert.deepEqual(stray, [], '无未处理的拒绝')
    console.log(`ok   - ${name}`)
  } catch (e) {
    failed++
    console.log(`FAIL - ${name}\n  ${String(e?.message ?? e).split('\n')[0]}`)
  }
  for (const f of fetches) f.reject?.(new Error('teardown'))
  await tick(30)
}
console.log(`\n${cases.length - failed}/${cases.length} passed`)
process.exitCode = failed ? 1 : 0
