// node test/panel-update.mjs
// NK-001 面板自身更新 / 内核侧 UI 下载的反例单测。Node 原生剥离 TS 类型，无额外依赖，不外联：
// 全局 fetch 被替换为计数桩，任何未预期的地址都会记录并让用例失败。
// 覆盖：
// 1) 更新源禁用：零请求、零 IndexedDB 打开、不提示；
// 2) 启用时只查自有 Release：不可达 / 非 2xx / 非法 JSON / tag 不可解析 / 无 dist.zip / 不更新 → 不提示，绝不回退上游；
// 3) 面板 /upgrade/ui：内核 external-ui-url 无法核实 → 能力、API 函数、驱动、调用入口四层一律拒绝，零写入；
// 4) sing-box（Clash API 与原生 gRPC-Web）：能力不可用，零请求；
// 5) 兼容：真实 panel-update-cache.ts 按 [url, version] 隔离，上游旧条目与旧 localStorage 缓存不会被误判为新版本。
import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const repo = fileURLToPath(new URL('..', import.meta.url))
const src = (p) => readFileSync(join(repo, 'src', p), 'utf8').replace(/\r\n/g, '\n')
const load = (p, tag = '') => import(pathToFileURL(join(repo, 'src', p)).href + tag)
const BETA = JSON.parse(readFileSync(join(repo, 'package.json'), 'utf8')).version === '4.0.0-beta.1'

const {
  resolvePanelUpdateUrl,
  evaluatePanelRelease,
  runPanelUpdateCheck,
  resolveKernelUIUpgrade,
  rejectDashboardUpgrade,
  DashboardUpgradeBlockedError,
} = await load('helper/panel-update.ts')
const { UPDATE, BRAND } = await load('config/brand.ts')

const VERSION = '3.31.0'
const OWN = `https://api.github.com/repos/${BRAND.repo}/releases/latest`
const UPSTREAM = 'https://api.github.com/repos/Zephyruso/zashboard/releases/latest'
const ENABLED = { source: 'nodekeep', releasesApi: OWN, distAsset: 'dist.zip' }
const DISABLED = { ...ENABLED, source: 'disabled' }
const DIST = [{ name: 'dist.zip', browser_download_url: 'https://example.invalid/dist.zip' }]

let passed = 0
let failed = 0
let section = ''
const counts = {}
const record = (ok, name, e) => {
  const c = (counts[section] ??= { passed: 0, failed: 0 })
  if (ok) {
    passed++
    c.passed++
  } else {
    failed++
    c.failed++
    console.log(`FAIL [${section}] ${name}\n  ${e.message.split('\n').join('\n  ')}`)
  }
}
const check = async (name, fn) => {
  try {
    await fn()
    record(true, name)
  } catch (e) {
    record(false, name, e)
  }
}

// 缓存回退路径的 console.warn 属预期，计数后静默
let warns = 0
console.warn = () => void warns++

// ---------- 全局 fetch 计数桩 ----------
const fetchLog = []
let respond = () => Promise.reject(new TypeError('no responder'))
globalThis.fetch = (input) => {
  const url = String(input)
  fetchLog.push(url)
  return respond(url)
}
const ok = (data) =>
  Promise.resolve({ ok: true, status: 200, statusText: 'OK', json: async () => data })
const status = (code) =>
  Promise.resolve({ ok: false, status: code, statusText: 'ERR', json: async () => ({}) })
const badJson = () =>
  Promise.resolve({
    ok: true,
    status: 200,
    statusText: 'OK',
    json: async () => JSON.parse('<html>'),
  })
const resetFetch = (fn) => {
  fetchLog.length = 0
  respond = fn
}
const assertNoUpstream = () =>
  assert.ok(
    fetchLog.every((u) => !/zephyruso/i.test(u)),
    `出现上游请求：${fetchLog.join(', ')}`,
  )

// ---------- 最小 IndexedDB 桩（串行事务；键按 JSON 编码区分字符串与数组） ----------
class MiniIDB {
  stores = new Map()
  opens = 0
  queue = Promise.resolve()
  open() {
    this.opens++
    const req = {}
    setTimeout(() => {
      const fresh = this.stores.size === 0
      const db = {
        objectStoreNames: { contains: (n) => this.stores.has(n) },
        createObjectStore: (n) => this.stores.set(n, new Map()),
        transaction: (names) => this.tx([names].flat()),
        close() {},
      }
      req.result = db
      if (fresh) req.onupgradeneeded?.()
      req.onsuccess?.()
    }, 0)
    return req
  }
  tx(names) {
    const tx = { oncomplete: null, onabort: null, onerror: null }
    const ops = []
    let started = false
    const run = async () => {
      while (ops.length) {
        const { req, type, map, key, value } = ops.shift()
        const k = JSON.stringify(key)
        await Promise.resolve()
        if (type === 'get') req.result = map.has(k) ? structuredClone(map.get(k)) : undefined
        else if (type === 'put') map.set(k, structuredClone(value))
        else map.delete(k)
        req.onsuccess?.()
        await Promise.resolve()
      }
      setTimeout(() => tx.oncomplete?.(), 0)
    }
    tx.objectStore = (name) => {
      assert.ok(names.includes(name))
      const map = this.stores.get(name)
      const add = (type, key, value) => {
        const req = {}
        ops.push({ req, type, map, key, value })
        if (!started) {
          started = true
          this.queue = this.queue.then(run)
        }
        return req
      }
      return {
        get: (key) => add('get', key),
        put: (value, key) => add('put', key, value),
        delete: (key) => add('delete', key),
      }
    }
    return tx
  }
  seed(store, key, value) {
    if (!this.stores.has(store)) this.stores.set(store, new Map())
    this.stores.get(store).set(JSON.stringify(key), value)
  }
}
class MemStorage {
  map = new Map()
  getItem(k) {
    return this.map.has(k) ? this.map.get(k) : null
  }
  setItem(k, v) {
    this.map.set(k, String(v))
  }
  removeItem(k) {
    this.map.delete(k)
  }
}

// ---------- 1) 配置与默认值 ----------
section = '配置'
await check('默认构建 UPDATE.source 为 disabled，resolvePanelUpdateUrl 返回 undefined', () => {
  assert.equal(UPDATE.source, 'disabled')
  assert.equal(resolvePanelUpdateUrl(), undefined)
  assert.equal(resolvePanelUpdateUrl(UPDATE), undefined)
})
await check('启用时查询地址等于由 BRAND.repo 派生的自有 Release', () => {
  assert.equal(resolvePanelUpdateUrl(ENABLED), OWN)
  assert.equal(resolvePanelUpdateUrl({ ...UPDATE, source: 'nodekeep' }), OWN)
})
for (const bad of ['http://api.github.com/x', 'ftp://x/y', 'not a url', '']) {
  await check(`非 https 查询地址视为禁用：${JSON.stringify(bad)}`, () =>
    assert.equal(resolvePanelUpdateUrl({ ...ENABLED, releasesApi: bad }), undefined),
  )
}

// ---------- 2) 禁用：零请求 ----------
section = '禁用·零请求'
for (const capable of [true, false]) {
  await check(`runPanelUpdateCheck(disabled, capable=${capable}) 零请求`, async () => {
    resetFetch(() => ok({ tag_name: 'v999.0.0', assets: DIST }))
    let fetches = 0
    let active = 0
    const r = await runPanelUpdateCheck({
      config: DISABLED,
      localVersion: VERSION,
      isActive: () => (active++, capable),
      fetchRelease: async () => (fetches++, { tag_name: 'v999.0.0', assets: DIST }),
    })
    assert.deepEqual(r, { reason: 'source-disabled', available: false })
    assert.equal(fetches, 0)
    assert.equal(active, 0, '禁用时不应再去判断能力')
    assert.equal(fetchLog.length, 0)
  })
}
await check(
  '禁用 + 真实 fetchPanelUpdateWithCache：零 fetch、零 IndexedDB 打开（含上游旧缓存在场）',
  async () => {
    const idb = new MiniIDB()
    idb.seed('panel-update', [UPSTREAM, VERSION], {
      timestamp: Date.now(),
      version: VERSION,
      data: { tag_name: 'v999.0.0', assets: DIST },
      seq: 1,
    })
    globalThis.indexedDB = idb
    resetFetch(() => ok({ tag_name: 'v999.0.0', assets: DIST }))
    const { fetchPanelUpdateWithCache } = await load('helper/panel-update-cache.ts', '?disabled')
    const r = await runPanelUpdateCheck({
      config: UPDATE,
      localVersion: VERSION,
      isActive: () => true,
      fetchRelease: fetchPanelUpdateWithCache,
    })
    assert.equal(r.available, false)
    assert.equal(r.reason, 'source-disabled')
    assert.equal(fetchLog.length, 0)
    assert.equal(idb.opens, 0)
    delete globalThis.indexedDB
  },
)

// ---------- 3) 启用：反例一律不提示，不回退上游 ----------
section = '启用·反例不提示'
const CASES = [
  ['不可达（网络错误）', () => Promise.reject(new TypeError('Failed to fetch')), 'request-failed'],
  [
    '不可达（超时中止）',
    () => Promise.reject(new DOMException('aborted', 'AbortError')),
    'request-failed',
  ],
  ['非 2xx：404', () => status(404), 'http-error'],
  ['非 2xx：403 限流', () => status(403), 'http-error'],
  ['非 2xx：500', () => status(500), 'http-error'],
  ['非 2xx：304', () => status(304), 'http-error'],
  ['响应非 JSON', () => badJson(), 'invalid-response'],
  ['响应为 null', () => ok(null), 'invalid-response'],
  ['响应为数组', () => ok([{ tag_name: 'v999.0.0', assets: DIST }]), 'invalid-response'],
  ['tag 缺失', () => ok({ assets: DIST }), 'invalid-tag'],
  ['tag 为 latest', () => ok({ tag_name: 'latest', assets: DIST }), 'invalid-tag'],
  ['tag 两段', () => ok({ tag_name: 'v4.0', assets: DIST }), 'invalid-tag'],
  ['tag 前导零', () => ok({ tag_name: 'v04.0.0', assets: DIST }), 'invalid-tag'],
  ['tag 非字符串', () => ok({ tag_name: 4, assets: DIST }), 'invalid-tag'],
  ['assets 缺失', () => ok({ tag_name: 'v999.0.0' }), 'missing-asset'],
  ['assets 为空', () => ok({ tag_name: 'v999.0.0', assets: [] }), 'missing-asset'],
  [
    'assets 非数组',
    () => ok({ tag_name: 'v999.0.0', assets: { name: 'dist.zip' } }),
    'missing-asset',
  ],
  [
    '只有 dist.zip.sha256',
    () => ok({ tag_name: 'v999.0.0', assets: [{ name: 'dist.zip.sha256' }] }),
    'missing-asset',
  ],
  [
    '大小写不同 DIST.ZIP',
    () => ok({ tag_name: 'v999.0.0', assets: [{ name: 'DIST.ZIP' }] }),
    'missing-asset',
  ],
  [
    'assets 含 null',
    () => ok({ tag_name: 'v999.0.0', assets: [null, 'dist.zip'] }),
    'missing-asset',
  ],
  ['同版本', () => ok({ tag_name: `v${VERSION}`, assets: DIST }), 'not-newer'],
  ['较旧', () => ok({ tag_name: 'v3.30.0', assets: DIST }), 'not-newer'],
  ['远端预发布', () => ok({ tag_name: 'v3.32.0-beta.1', assets: DIST }), 'not-newer'],
]
for (const [name, responder, reason] of CASES) {
  await check(`${name} → ${reason}，不提示，只请求自有地址一次`, async () => {
    resetFetch(responder)
    globalThis.indexedDB = undefined // 无缓存：直连路径
    const { fetchPanelUpdateWithCache } = await load(
      'helper/panel-update-cache.ts',
      `?case=${encodeURIComponent(name)}`,
    )
    const r = await runPanelUpdateCheck({
      config: ENABLED,
      localVersion: VERSION,
      isActive: () => true,
      fetchRelease: fetchPanelUpdateWithCache,
    })
    assert.equal(r.reason, reason)
    assert.equal(r.available, false)
    assert.deepEqual(fetchLog, [OWN])
    assertNoUpstream()
  })
}
await check('正例：较新 tag 且含 dist.zip → available', async () => {
  resetFetch(() => ok({ tag_name: 'v3.32.0', assets: DIST }))
  const { fetchPanelUpdateWithCache } = await load('helper/panel-update-cache.ts', '?positive')
  const r = await runPanelUpdateCheck({
    config: ENABLED,
    localVersion: VERSION,
    isActive: () => true,
    fetchRelease: fetchPanelUpdateWithCache,
  })
  assert.deepEqual(r, { reason: 'available', available: true, url: OWN })
  assert.deepEqual(fetchLog, [OWN])
})
await check('evaluatePanelRelease 本地版本不可解析 → not-newer', () =>
  assert.equal(
    evaluatePanelRelease({ tag_name: 'v9.0.0', assets: DIST }, 'dev', 'dist.zip'),
    'not-newer',
  ),
)
await check('查询后能力被撤销 → 不提示', async () => {
  let n = 0
  const r = await runPanelUpdateCheck({
    config: ENABLED,
    localVersion: VERSION,
    isActive: () => n++ === 0,
    fetchRelease: async () => ({ tag_name: 'v999.0.0', assets: DIST }),
  })
  assert.equal(r.available, false)
  assert.equal(r.reason, 'capability-unavailable')
})

// ---------- 4) Mihomo 与 sing-box ----------
section = '面板 /upgrade/ui 阻断'
await check('Mihomo / Honk 显示全部：blocked + kernel-target-unverified', () =>
  assert.deepEqual(resolveKernelUIUpgrade(true), {
    mode: 'blocked',
    reason: 'kernel-target-unverified',
  }),
)
await check('sing-box / dae / 未知：unsupported + core-unsupported', () =>
  assert.deepEqual(resolveKernelUIUpgrade(false), {
    mode: 'unsupported',
    reason: 'core-unsupported',
  }),
)
await check('rejectDashboardUpgrade：立即拒绝、零 fetch、错误类型与理由码明确', async () => {
  resetFetch(() => ok({}))
  await assert.rejects(rejectDashboardUpgrade(), (e) => {
    assert.ok(e instanceof DashboardUpgradeBlockedError)
    assert.equal(e.reason, 'kernel-target-unverified')
    assert.match(e.message, /external-ui-url/)
    return true
  })
  assert.equal(fetchLog.length, 0)
})

// 源码级：src 里不得再有任何 /upgrade/ui 请求字面量（注释除外），也不得有调用驱动 upgradeUI 的入口
const walk = (dir) =>
  readdirSync(join(repo, dir), { withFileTypes: true }).flatMap((d) =>
    d.isDirectory() ? walk(join(dir, d.name)) : [join(dir, d.name)],
  )
const srcFiles = walk('src').filter((f) => /\.(ts|vue)$/.test(f))
const stripComments = (t) => t.replace(/\/\*[\s\S]*?\*\//g, '').replace(/(^|[^:])\/\/.*$/gm, '$1')
await check('源码：src 中无 /upgrade/ui 请求字面量', () => {
  const hits = srcFiles.filter((f) =>
    /['"`]\/upgrade\/ui/.test(stripComments(readFileSync(join(repo, f), 'utf8'))),
  )
  assert.deepEqual(hits, [])
})
await check('源码：upgradeUIAPI 不调用 axios，直接 rejectDashboardUpgrade', () => {
  const api = src('api/clash.ts')
  assert.match(
    api,
    /export const upgradeUIAPI = \(\): Promise<never> => rejectDashboardUpgrade\(\)/,
  )
})
await check('源码：Clash 驱动 upgradeUI 只转到恒拒绝的 upgradeUIAPI', () =>
  assert.match(src('assembly/driver/clash.ts'), /upgradeUI: \(\) => upgradeUIAPI\(\),/),
)
await check('源码：version.ts upgradeUI 恒拒绝，且 src 中无 system.upgradeUI() 调用', () => {
  assert.match(
    src('assembly/version.ts'),
    /export const upgradeUI = \(\): Promise<never> => rejectDashboardUpgrade\(\)/,
  )
  const hits = srcFiles.filter((f) =>
    /system\.upgradeUI\(/.test(stripComments(readFileSync(join(repo, f), 'utf8'))),
  )
  assert.deepEqual(hits, [])
})
await check('源码：checkUIUpdate 不调用 upgradeUI、不读旧 autoUpgradeDashboard 偏好', () => {
  const v = src('assembly/version.ts')
  const body = v.slice(v.indexOf('export const checkUIUpdate'))
  assert.doesNotMatch(body, /upgradeUI\s*\(/)
  assert.doesNotMatch(body, /autoUpgradeDashboard\.value/)
  assert.doesNotMatch(v, /import \{[^}]*autoUpgradeDashboard[^}]*\} from '@\/store\/settings'/)
})
await check(
  BETA
    ? 'Beta 源码：能力表禁用面板升级与查询'
    : '源码：Clash API 能力 dashboardUpgrade 恒 false；版本查询改用 dashboardUpdateCheck',
  () => {
    const b = src('assembly/backend.ts')
    if (BETA) {
      assert.doesNotMatch(b, /dashboardUpgrade:\s*true|dashboardUpdateCheck\s*:/)
      assert.match(b, /return singboxCaps\[cap\] === true/)
      return
    }
    assert.match(b, /\n\s+dashboardUpgrade: false,\n/)
    assert.match(b, /dashboardUpdateCheck: mihomoOrForkCore,/)
    assert.equal(b.match(/dashboardUpgrade:/g)?.length, 1)
  },
)
await check(
  '源码：无后台定时检查（checkUIUpdate 只在 HomePage 启动时调用一次，无 setInterval）',
  () => {
    const callers = srcFiles.filter((f) =>
      /checkUIUpdate\(/.test(readFileSync(join(repo, f), 'utf8')),
    )
    assert.deepEqual(callers.map((f) => f.replace(/\\/g, '/')).sort(), ['src/views/HomePage.vue'])
    const home = src('views/HomePage.vue')
    assert.equal(home.match(/checkUIUpdate\(/g)?.length, 1)
    assert.doesNotMatch(home, /setInterval\([^)]*checkUIUpdate/)
  },
)

section = 'sing-box 能力不可用·零请求'
await check('sing-box（能力不可用）+ 启用源：零请求、不提示', async () => {
  let fetches = 0
  const r = await runPanelUpdateCheck({
    config: ENABLED,
    localVersion: VERSION,
    isActive: () => false,
    fetchRelease: async () => (fetches++, { tag_name: 'v999.0.0', assets: DIST }),
  })
  assert.deepEqual(r, { reason: 'capability-unavailable', available: false })
  assert.equal(fetches, 0)
})
await check('源码：原生 sing-box 与 dae 能力表无 dashboardUpgrade / dashboardUpdateCheck', () => {
  const b = src('assembly/backend.ts')
  const caps = b.slice(b.indexOf('const daeCaps'), b.indexOf('const soft'))
  assert.doesNotMatch(caps, /dashboardUp/)
})
await check(
  BETA
    ? 'Beta 源码：无 Clash 驱动或查询分支'
    : '源码：Clash API 下面板版本查询仅 Mihomo / fork 覆盖，不含 sing-box',
  () => {
    const b = src('assembly/backend.ts')
    if (BETA) {
      assert.doesNotMatch(b, /clashCaps|mihomoOrForkCore/)
      assert.doesNotMatch(src('assembly/driver/index.ts'), /clashDriver|daeDriver/)
      return
    }
    assert.match(b, /const mihomoOrForkCore = mihomo \|\| isForkCoreOverride\.value/)
    assert.match(b, /dashboardUpdateCheck: mihomoOrForkCore,/)
    assert.match(b, /const isNonMihomoCore = computed\(\n\s+\(\) => core\.value === Core\.Honk/)
  },
)
await check('源码：sing-box / dae 驱动的 upgradeUI 为 unsupported', () => {
  assert.match(src('assembly/driver/singbox.ts'), /upgradeUI: \(\) => unsupported\(/)
  assert.match(src('assembly/driver/dae.ts'), /upgradeUI: \(\) => unsupported\(/)
})

// ---------- 5) 兼容：缓存按 url 隔离 ----------
section = '缓存隔离'
await check(
  '换源：上游旧 IndexedDB 条目与旧 localStorage 缓存（v999）不被读取，只查自有地址',
  async () => {
    const idb = new MiniIDB()
    const newer = { tag_name: 'v999.0.0', assets: DIST }
    const fresh = (data, version = VERSION) => ({ timestamp: Date.now(), version, data, seq: 5 })
    idb.seed('panel-update', [UPSTREAM, VERSION], fresh(newer))
    idb.seed('panel-update', UPSTREAM, fresh(newer)) // 三版纯 URL 键遗留
    idb.seed('panel-update', [OWN, '0.0.1'], fresh(newer, '0.0.1')) // 自有地址的其它版本条目
    idb.seed('panel-update-meta', UPSTREAM, { counter: 5, migrated: true })
    globalThis.indexedDB = idb
    globalThis.localStorage = new MemStorage()
    globalThis.localStorage.setItem(
      'cache/' + UPSTREAM,
      JSON.stringify({ timestamp: Date.now(), version: VERSION, data: newer }),
    )
    resetFetch(() => ok({ tag_name: `v${VERSION}`, assets: DIST }))
    const { fetchPanelUpdateWithCache } = await load('helper/panel-update-cache.ts', '?isolation')
    const r = await runPanelUpdateCheck({
      config: ENABLED,
      localVersion: VERSION,
      isActive: () => true,
      fetchRelease: fetchPanelUpdateWithCache,
    })
    assert.equal(r.reason, 'not-newer')
    assert.equal(r.available, false)
    assert.deepEqual(fetchLog, [OWN])
    assert.equal(idb.opens, 1)
    // 上游条目原样保留（不删除、不迁移改名）
    const entries = idb.stores.get('panel-update')
    assert.deepEqual(entries.get(JSON.stringify([UPSTREAM, VERSION])).data, newer)
    assert.ok(entries.has(JSON.stringify(UPSTREAM)))
    assert.equal(entries.get(JSON.stringify([OWN, VERSION])).data.tag_name, `v${VERSION}`)
    assert.ok(globalThis.localStorage.getItem('cache/' + UPSTREAM))

    // 第二次检查命中自有地址缓存：不再请求
    resetFetch(() => ok({ tag_name: 'v999.0.0', assets: DIST }))
    const again = await runPanelUpdateCheck({
      config: ENABLED,
      localVersion: VERSION,
      isActive: () => true,
      fetchRelease: fetchPanelUpdateWithCache,
    })
    assert.equal(again.available, false)
    assert.equal(fetchLog.length, 0)
    delete globalThis.indexedDB
    delete globalThis.localStorage
  },
)
await check('自有地址缓存中的非法条目（无 dist.zip）不会被判为新版本', async () => {
  const idb = new MiniIDB()
  idb.seed('panel-update', [OWN, VERSION], {
    timestamp: Date.now(),
    version: VERSION,
    data: { tag_name: 'v999.0.0', assets: [] },
    seq: 1,
  })
  idb.seed('panel-update-meta', OWN, { counter: 1, migrated: true })
  globalThis.indexedDB = idb
  resetFetch(() => ok({ tag_name: 'v999.0.0', assets: DIST }))
  const { fetchPanelUpdateWithCache } = await load('helper/panel-update-cache.ts', '?cached-bad')
  const r = await runPanelUpdateCheck({
    config: ENABLED,
    localVersion: VERSION,
    isActive: () => true,
    fetchRelease: fetchPanelUpdateWithCache,
  })
  assert.equal(r.reason, 'missing-asset')
  assert.equal(fetchLog.length, 0)
  delete globalThis.indexedDB
})

// ---------- 6) 兼容：旧键与路径保持不变 ----------
section = '旧标识保持'
await check('panel-update-cache 库名 / store 名 / 旧 localStorage 键前缀不变', () => {
  const c = src('helper/panel-update-cache.ts')
  assert.match(c, /const DATABASE_NAME = 'nodekeep-beta\/zashboard-cache'/)
  assert.match(c, /const ENTRY_STORE = 'panel-update'/)
  assert.match(
    c,
    /const entryKey = \(url: string, version: string\): IDBValidKey => \[url, version\]/,
  )
})
await check('/storage/zashboard 与 zashboard-settings(.json) 与 config/ 前缀导入导出不变', () => {
  const api = src('api/clash.ts')
  assert.equal(api.match(/`\/storage\/zashboard`/g)?.length, 3)
  assert.match(src('helper/auto-import-settings.ts'), /'\.\/zashboard-settings\.json'/)
  const u = src('helper/utils.ts')
  assert.match(u, /a\.download = 'zashboard-settings'/)
  assert.equal(u.match(/key\.startsWith\('config\/'\)/g)?.length, 3)
})

console.log(`\n== 按类分项计数 ==`)
for (const [name, c] of Object.entries(counts)) {
  console.log(
    `  ${name}: ${c.passed}/${c.passed + c.failed}${c.failed ? `（失败 ${c.failed}）` : ''}`,
  )
}
console.log(`  （已静默预期的缓存回退告警 ${warns} 条）`)
console.log(`${passed}/${passed + failed} passed`)
process.exit(failed ? 1 : 0)
