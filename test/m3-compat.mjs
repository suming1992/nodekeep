// node test/m3-compat.mjs [--mobile] [--dist <build-directory>] [--update disabled|nodekeep]
// --update 须与被测构建的 VITE_NODEKEEP_UPDATE 一致（默认 disabled：面板零更新查询）；
// 源码模式下会据此设置 VITE_NODEKEEP_UPDATE 再起 dev server。
// Add --real <sing-box-1.12.14-binary> to run only the isolated null and single-rule cases.
import assert from 'node:assert/strict'
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { parseArgs } from 'node:util'
import { createServer } from 'vite'
import pkg from '../package.json' with { type: 'json' }
import { BRAND } from '../src/config/brand.ts'
import { connectBrowser, sleep, waitFor } from './lib/cdp.mjs'
import { launchChrome } from './lib/chrome.mjs'
import { createClashM3Mock, createClashRules } from './lib/clash-m3-mock.mjs'
import { findFreePort } from './lib/ports.mjs'
import { withSingboxClash } from './lib/singbox-clash.mjs'
import { serveDirectory } from './lib/static-server.mjs'

const {
  values: { dist, mobile, real, update },
} = parseArgs({
  options: {
    dist: { type: 'string' },
    mobile: { type: 'boolean', default: false },
    real: { type: 'string' },
    update: { type: 'string', default: 'disabled' },
  },
})
assert.ok(['disabled', 'nodekeep'].includes(update), '--update 只能是 disabled 或 nodekeep')
const updateEnabled = update === 'nodekeep'
const updateUrl = `https://api.github.com/repos/${BRAND.repo}/releases/latest`
const viewport = mobile ? { mobile, width: 390, height: 844 } : { width: 1440, height: 980 }
const singbox = { version: 'sing-box 1.12.14' }
const oneRule = [{ ...createClashRules()[0], payload: 'val.invalid' }]
const updateModes = [
  'reject',
  '503',
  'bad-json',
  'current',
  'new',
  'auto',
  'cached',
  'stale',
  'manual',
  'no-asset',
  'invalid-tag',
]
const cases = [
  { name: 'null', rules: null },
  { name: 'empty', rules: [] },
  { name: 'single', rules: oneRule },
  ...[404, 405, 501].map((status) => ({ name: 'missing-' + status, status, hidden: true })),
  { name: 'missing-field', invalid: true },
  { name: 'wrong-type', rules: {}, invalid: true },
  { name: 'server-error', status: 500, invalid: true },
  { name: 'mihomo-null', rules: null, version: { version: 'v1.19.18', meta: true }, invalid: true },
  { name: 'unknown-null', rules: null, version: { version: 'v1.0' }, invalid: true },
  ...updateModes.map((mode) => ({
    name: mode,
    mode,
    rules: oneRule,
    version: { version: 'v1.19.18', meta: true },
  })),
]

// Installed before the app runs. Only the ephemeral test servers may receive requests.
function install({ port, password = '', mode, appVersion, updateUrl }) {
  localStorage.clear()
  // 面板更新缓存（IndexedDB）同源跨页面持久：先删库再让应用打开（IDB 按请求顺序排队），
  // 否则前一个 Mihomo 用例的查询结果会在 1 小时内被后续用例命中，updates 计数恒为 0（基线 dae5056 同样受影响）
  indexedDB.deleteDatabase('zashboard-cache')
  const backend = {
    uuid: 'test',
    type: 'clash',
    protocol: 'http',
    host: '127.0.0.1',
    port: String(port),
    password,
    secondaryPath: '',
    label: 'Test',
    disableUpgradeCore: true,
  }
  const dist = [{ name: 'dist.zip' }, { name: 'dist.zip.sha256' }]
  const newer = { tag_name: 'v999.0.0', assets: dist }
  const backends = [backend]
  if (mode === 'stale') backends.push({ ...backend, uuid: 'next', label: 'Next' })
  const seed = {
    'setup/api-list': JSON.stringify(backends),
    'setup/active-uuid': 'test',
    'config/language': 'en-US',
    'config/auto-upgrade': String(!!mode && !['manual', 'new', 'cached'].includes(mode)),
    'config/auto-ip-check': 'false',
    'config/check-upgrade-core': 'false',
    'config/overview-card-order': JSON.stringify([{ card: 'ChartsCard', visible: true }]),
  }
  if (mode === 'cached')
    seed['cache/' + updateUrl] = JSON.stringify({
      timestamp: Date.now(),
      version: appVersion,
      data: newer,
    })
  for (const [key, value] of Object.entries(seed)) localStorage.setItem(key, value)
  const audit = (window.audit = {
    errors: [],
    unhandled: [],
    toasts: [],
    updates: 0,
    blocked: [],
    writes: [],
    rules: 0,
    providers: 0,
  })
  addEventListener('error', (event) => audit.errors.push(event.message))
  addEventListener('unhandledrejection', (event) => audit.unhandled.push(String(event.reason)))
  new MutationObserver(() => {
    for (const el of document.querySelectorAll('[data-toast-type="error"]')) {
      if (el.innerText && !audit.toasts.includes(el.innerText)) audit.toasts.push(el.innerText)
    }
  }).observe(document, { subtree: true, childList: true, characterData: true })
  const api = 'http://127.0.0.1:' + port
  function allow(method, url) {
    const u = new URL(url, location.href)
    if (method === 'GET' && [location.origin, api].includes(u.origin)) return u
    if (method === 'WS' && [location.origin, api].includes(u.origin.replace('ws:', 'http:')))
      return u
    if (method !== 'GET') audit.writes.push(method + ' ' + u.pathname)
    if (mode && method === 'POST' && u.origin === api && u.pathname === '/upgrade/ui') return u
    audit.blocked.push(method + ' ' + u.origin + u.pathname)
    throw Error('unexpected request')
  }
  const original = window.fetch.bind(window)
  window.fetch = async (input, init) => {
    const url = input?.url || input
    if (url === updateUrl) {
      audit.updates++
      if (mode === 'reject') throw Error('offline fixture')
      if (mode === '503') return Response.json(newer, { status: 503 })
      if (mode === 'bad-json') return new Response('{')
      if (mode === 'no-asset') return Response.json({ ...newer, assets: [] })
      if (mode === 'invalid-tag') return Response.json({ tag_name: 'latest', assets: dist })
      if (mode === 'stale')
        await new Promise((resolve) => {
          window.releaseUpdate = resolve
        })
      return Response.json(
        mode && mode !== 'current' ? newer : { tag_name: 'v' + appVersion, assets: dist },
      )
    }
    allow(init?.method || input?.method || 'GET', url)
    return original(input, init)
  }
  const open = XMLHttpRequest.prototype.open
  XMLHttpRequest.prototype.open = function (method, url, ...rest) {
    const u = allow(method, url)
    if (u.origin === api && u.pathname === '/rules')
      this.addEventListener('loadend', () => audit.rules++)
    if (u.origin === api && u.pathname === '/providers/rules')
      this.addEventListener('loadend', () => audit.providers++)
    return open.call(this, method, url, ...rest)
  }
  window.WebSocket = class extends WebSocket {
    constructor(url, ...rest) {
      allow('WS', url)
      super(url, ...rest)
    }
  }
}

async function until(page, expression) {
  assert.notEqual(
    await waitFor(() => page.evaluate(expression).catch(() => false), { timeout: 12000 }),
    null,
    expression,
  )
}

async function checkUpdate(page, mode) {
  await page.evaluate("location.hash='#/settings?section=generalSettings'")
  const upgrade = `document.querySelector('[id$=".upgradeDashboard"] button')`
  // 品牌链接必须精确指向 NodeKeep 目标仓库（同步原 M3 设置链接断言，不削弱覆盖，不接受上游链接）
  const repoLink = `a[href="https://github.com/${BRAND.repo}"]`
  await until(page, `!!${upgrade} && !!document.querySelector('.indicator ${repoLink}')`)
  const indicator = await page.evaluate(
    `!!document.querySelector('.indicator:has(${repoLink}) .indicator-item')`,
  )
  assert.equal(
    await page.evaluate(
      `document.querySelectorAll('.indicator a[href*="Zephyruso/zashboard"]').length`,
    ),
    0,
  )
  const available = updateEnabled && ['new', 'auto', 'cached', 'manual'].includes(mode)
  assert.equal(indicator, available)
  if (!dist)
    assert.equal(
      await page.evaluate(
        `import('/src/assembly/version.ts').then(v=>v.isUIUpdateAvailable.value)`,
      ),
      available,
    )
  if (mode === 'manual') {
    await page.evaluate(upgrade + '.click()')
    await until(page, "window.audit.toasts.some(t=>t.includes('UI upgrade failed'))")
  }
  const audit = await page.evaluate('window.audit')
  console.log(JSON.stringify({ mode, indicator, ...audit }))
  assert.deepEqual(audit.errors, [])
  assert.deepEqual(audit.unhandled, [])
  assert.deepEqual(audit.blocked, [])
  // 只有用户手动点击才会 POST /upgrade/ui；自动升级永不触发（内核下载目标不可确认）
  assert.deepEqual(audit.writes, mode === 'manual' ? ['POST /upgrade/ui'] : [])
}

async function check(browser, url, scenario, endpoint) {
  const { name, version, hidden, invalid, status, rules, mode } = scenario
  const page = await browser.newPage(viewport)
  try {
    await page.call('Page.addScriptToEvaluateOnNewDocument', {
      source:
        '(' +
        install.toString() +
        ')(' +
        JSON.stringify({ ...endpoint, mode, appVersion: pkg.version, updateUrl }) +
        ')',
    })
    await page.goto(url + '/#/proxies')
    const proxy = `location.hash==='#/proxies' && document.querySelector('[data-group-name="ClashGroup"]') && document.body.innerText.includes('Node-A')`
    await until(page, proxy + ' && window.audit.rules>0 && window.audit.providers>0')
    if (mode === 'stale' && updateEnabled) {
      await until(page, '!!window.releaseUpdate')
      await page.evaluate("document.dispatchEvent(new KeyboardEvent('keydown',{key:'n'}))")
      await until(
        page,
        proxy + " && localStorage.getItem('setup/active-uuid')==='next' && window.audit.rules>=2",
      )
      await page.evaluate('window.releaseUpdate()')
    }
    if (invalid) await until(page, 'window.audit.toasts.length>0')
    // Wait for the first /rules and /providers/rules results to reach the nav.
    await page.evaluate(
      'new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>done())))',
    )
    const nav = await page.evaluate(
      mobile
        ? `[...document.querySelectorAll('.tab-bar-label')].some(el=>el.innerText.trim()==='Rules')`
        : `!!document.querySelector('[data-nav-key="rules"]')`,
    )
    const initialReads = await page.evaluate('window.audit.rules')
    await page.evaluate("location.hash='#/rules'")
    if (nav)
      await until(
        page,
        `location.hash==='#/rules' && window.audit.rules>${initialReads} && !document.querySelector('[data-group-name="ClashGroup"]')`,
      )
    else await until(page, proxy)
    await sleep(100)
    const result = await page.evaluate(`({
      route:location.hash, ...window.audit,
      search:!!document.querySelector('input[placeholder*="Regex"]'),
      cards:document.querySelectorAll('.base-container .collapse-title').length,
      payload:document.body.innerText.includes('val.invalid'),
      toggles:document.querySelectorAll('input.toggle').length,
      updateIcons:[...document.querySelectorAll('svg')].filter(el=>el.classList.contains('h-3.5')&&el.classList.contains('opacity-60')).length
    })`)
    console.log(JSON.stringify({ name, proxyReady: true, nav, ...result }))
    assert.deepEqual(result.errors, [])
    assert.deepEqual(result.unhandled, [])
    assert.deepEqual(result.writes, [])
    assert.deepEqual(result.blocked, [])
    if (invalid)
      assert.match(
        result.toasts.join(' '),
        status === 500 ? /rules unavailable: 500/ : /Invalid Clash API rules response/,
      )
    else assert.deepEqual(result.toasts, [])
    if (version) {
      assert.ok(nav && result.route === '#/rules' && result.search)
      if (mode) {
        assert.equal(result.updates, updateEnabled && mode !== 'cached' ? 1 : 0)
        assert.ok(result.payload && result.cards === 1)
        await checkUpdate(page, mode)
      }
    } else {
      const available = !hidden && !invalid
      assert.equal(nav, available)
      assert.equal(result.route, available ? '#/rules' : '#/proxies')
      if (!available) await until(page, proxy)
      else {
        assert.ok(result.search && result.rules >= 2)
        assert.equal(result.cards, rules?.length ?? 0)
        assert.equal(result.payload, !!rules?.length)
        assert.equal(result.toggles + result.updateIcons, 0)
      }
      if (!dist) {
        const state = await page.evaluate(`(async()=>{
          const b=await import('/src/assembly/backend.ts')
          const r=await import('/src/assembly/rules.ts')
          return [b.can('rulesPage'),b.can('ruleToggle'),b.can('ruleProviders'),b.clashRulesAvailable.value??null,r.ruleProviderList.value.map(p=>p.name)]
        })()`)
        assert.deepEqual(state, [
          available,
          false,
          false,
          invalid ? null : available,
          available && !real ? ['test-provider'] : [],
        ])
      }
    }
  } finally {
    await page.close()
  }
}

async function run(browser, url, scenario) {
  const { version = singbox, status = 200, rules } = scenario
  const execute = (endpoint) => check(browser, url, scenario, endpoint)
  if (real) return withSingboxClash(real, !!rules?.length, execute)
  const mock = await createClashM3Mock({
    version,
    rulesStatus: status,
    upgradeUIStatus: scenario.mode === 'manual' ? 503 : 200,
    ruleProviders: { test: { name: 'test-provider' } },
  })
  try {
    // undefined omits the JSON field, unlike explicit null.
    mock.state.rules = rules
    await execute({ port: mock.port })
    const writes = []
    if (scenario.mode === 'manual') writes.push(['/upgrade/ui', 503])
    assert.deepEqual(
      mock.state.writes.map((r) => [r.path, r.status]),
      writes,
    )
  } finally {
    await mock.close()
  }
}

const cacheDir = await mkdtemp(join(tmpdir(), 'm3-compat-'))
let app, chrome, browser
try {
  if (dist) app = await serveDirectory(resolve(dist))
  else {
    process.env.VITE_NODEKEEP_UPDATE = updateEnabled ? 'nodekeep' : ''
    const server = await createServer({
      cacheDir,
      logLevel: 'error',
      server: {
        host: '127.0.0.1',
        port: await findFreePort(),
        strictPort: true,
        hmr: false,
        watch: null,
      },
    })
    await server.listen()
    app = { url: server.resolvedUrls.local[0].replace(/\/$/, ''), close: () => server.close() }
  }
  const port = await findFreePort()
  chrome = await launchChrome({
    port,
    args: [
      '--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1',
      '--no-proxy-server',
      '--disable-background-networking',
      '--disable-component-update',
      '--disable-sync',
    ],
  })
  browser = await connectBrowser(port)
  console.log(dist || 'source', viewport, real ? 'sing-box' : 'local mock', 'update=' + update)
  for (const scenario of cases) {
    if (real && !['null', 'single'].includes(scenario.name)) continue
    try {
      await run(browser, app.url, scenario)
    } catch (error) {
      console.error(scenario.name, error)
      process.exitCode = 1
    }
  }
} finally {
  browser?.close()
  await chrome?.close()
  await app?.close()
  await rm(cacheDir, { recursive: true, force: true, maxRetries: 3 })
}
