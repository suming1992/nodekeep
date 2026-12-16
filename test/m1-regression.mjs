/*
 * M1 本地模拟回归：
 *   1. 旧后端混合列表迁移：保留 type=singbox / dae / clash、补全无 type、
 *      拆分附属 singboxChannel，刷新幂等，不把原生记录当 Clash 探测；
 *   2. 版本识别与自动升级隔离：sing-box / Honk / meta:true 的 Mihomo / 未知版本，
 *      自动升级开关打开时 sing-box 与未知版本不升级、不触发专属写操作；
 *   3. providers 404 不阻断节点与规则加载；
 *   4. 错误认证不入库（兼容正确认证可入库）。
 *
 * 默认直接由 Vite 加载真实源码（不需要先构建 dist）：
 *   node test/m1-regression.mjs
 * 也可在 01 统一构建后对构建产物运行黑盒版本：
 *   node test/m1-regression.mjs --dist
 *
 * 全程只用真实源码/本地构建产物 + 本地模拟服务 + 一次性 headless Chrome；
 * 外部网络请求在页面脚本层与 Chrome DNS 层同时被拦截，不接触用户浏览器配置、
 * 真实后端、真实订阅/日志或任何真实更新源。
 */
import vue from '@vitejs/plugin-vue'
import vueJsx from '@vitejs/plugin-vue-jsx'
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { existsSync } from 'node:fs'
import { mkdtemp, readFile, rm } from 'node:fs/promises'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'
import { createServer as createViteServer } from 'vite'
import { connectBrowser, sleep, waitFor } from './lib/cdp.mjs'
import { findFreePort } from './lib/ports.mjs'
import { createSingboxMockServer } from './lib/singbox-mock.mjs'
import { serveDirectory } from './lib/static-server.mjs'

const { values } = parseArgs({
  options: {
    dist: { type: 'boolean', default: false },
    headful: { type: 'boolean', default: false },
  },
})

const REPO_ROOT = fileURLToPath(new URL('..', import.meta.url))
const DIST_DIR = join(REPO_ROOT, 'dist')
const packageJson = JSON.parse(await readFile(join(REPO_ROOT, 'package.json'), 'utf8'))
const APP_VERSION = packageJson.version
const SOURCE_MODE = !values.dist
// 设置分类 key 实际值为 backendSettings（见 src/constant/index.ts SETTINGS_MENU_KEY.backend）。
const DIST_SETTINGS_HASH = '#/settings?section=backendSettings'
const DIST_BACKEND_SWITCH_KEY = 'backendSettings.backendSwitch'
const DIST_UPGRADE_KEY = 'backendSettings.upgradeCore'

const CORS = {
  'access-control-allow-origin': '*',
  'access-control-allow-headers': 'Authorization, Content-Type',
  'access-control-allow-methods': '*',
}

const results = []
const check = (name, ok, detail = '') => {
  results.push({ name, ok })
  console.log(`  ${ok ? '✓' : '✗'} ${name}${detail ? `  ${detail}` : ''}`)
}
const section = (title) => console.log(`\n${title}`)

const now = new Date().toISOString()

const fixtureProxies = {
  'Group-000': {
    name: 'Group-000',
    type: 'Selector',
    now: 'Node-000',
    all: ['Node-000', 'Node-001', 'DIRECT'],
    history: [{ time: now, delay: 80 }],
    alive: true,
    udp: true,
    hidden: false,
  },
  'Node-000': {
    name: 'Node-000',
    type: 'Vmess',
    history: [{ time: now, delay: 50 }],
    alive: true,
    udp: true,
    'provider-name': 'provider-0',
  },
  'Node-001': {
    name: 'Node-001',
    type: 'Vmess',
    history: [{ time: now, delay: 120 }],
    alive: true,
    udp: true,
    'provider-name': 'provider-0',
  },
  DIRECT: { name: 'DIRECT', type: 'Direct', history: [], alive: true, udp: true },
  GLOBAL: {
    name: 'GLOBAL',
    type: 'Selector',
    now: 'Group-000',
    all: ['Group-000', 'Node-000', 'Node-001', 'DIRECT'],
    history: [],
    alive: true,
  },
}

const fixtureRules = [
  {
    type: 'DOMAIN-SUFFIX',
    payload: 'example.com',
    proxy: 'DIRECT',
    size: -1,
    uuid: '',
    index: 0,
  },
  {
    type: 'DOMAIN',
    payload: 'api.test',
    proxy: 'Group-000',
    size: -1,
    uuid: '',
    index: 1,
  },
]

const fixtureConfig = {
  port: 7890,
  'socks-port': 7891,
  'mixed-port': 7890,
  mode: 'rule',
  'log-level': 'info',
  'allow-lan': false,
  tun: { enable: false, stack: 'gVisor' },
  'mode-list': ['rule', 'global', 'direct'],
}

const readBody = (req) =>
  new Promise((resolve) => {
    let body = ''
    req.on('data', (chunk) => (body += chunk))
    req.on('end', () => {
      try {
        resolve(body ? JSON.parse(body) : {})
      } catch {
        resolve({})
      }
    })
  })

// ---------- 本地 Clash 模拟服务 ----------
const createClashMock = async ({
  version = { version: 'v1.17.0', meta: true },
  authToken = null,
  providers404 = false,
} = {}) => {
  const state = { requests: [], writes: [], providerStatuses: { proxies: null, rules: null } }
  const sockets = new Set()

  const json = (res, body, status = 200) => {
    res.writeHead(status, { 'content-type': 'application/json', ...CORS })
    res.end(JSON.stringify(body))
  }

  const server = createServer(async (req, res) => {
    const { pathname, search } = new URL(req.url, 'http://localhost')
    const method = req.method

    if (method === 'OPTIONS') {
      res.writeHead(204, CORS)
      res.end()
      return
    }

    state.requests.push({
      method,
      path: pathname,
      search,
      authorization: req.headers.authorization || '',
    })

    if (method !== 'GET' && method !== 'HEAD') {
      state.writes.push({ method, path: pathname + search })
    }

    if (authToken !== null && req.headers.authorization !== `Bearer ${authToken}`) {
      await readBody(req)
      return json(res, {}, 401)
    }

    if (pathname === '/version') return json(res, version)

    if (pathname === '/proxies') return json(res, { proxies: fixtureProxies })

    if (pathname === '/providers/proxies') {
      state.providerStatuses.proxies = providers404 ? 404 : 200
      if (providers404) return json(res, { message: 'not found' }, 404)
      return json(res, { providers: {} })
    }

    if (pathname === '/rules') return json(res, { rules: fixtureRules })

    if (pathname === '/providers/rules') {
      state.providerStatuses.rules = providers404 ? 404 : 200
      if (providers404) return json(res, { message: 'not found' }, 404)
      return json(res, { providers: {} })
    }

    if (pathname === '/configs') {
      if (method === 'PATCH') await readBody(req)
      return json(res, fixtureConfig)
    }

    if (pathname === '/storage/zashboard') return json(res, {})

    await readBody(req)
    return json(res, {})
  })

  server.on('upgrade', (req, socket) => {
    sockets.add(socket)
    socket.on('close', () => sockets.delete(socket))
    socket.on('error', () => sockets.delete(socket))
    // 只用于本地模拟服务握手，不涉及任何真实服务
    const accept = createHash('sha1')
      .update(req.headers['sec-websocket-key'] + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11')
      .digest('base64')
    socket.write(
      'HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n' +
        `Sec-WebSocket-Accept: ${accept}\r\n\r\n`,
    )
  })

  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve))
  const port = server.address().port

  return {
    port,
    url: `http://127.0.0.1:${port}`,
    state,
    close: () =>
      new Promise((resolve) => {
        for (const socket of sockets) socket.destroy()
        sockets.clear()
        server.closeAllConnections?.()
        server.close(resolve)
      }),
  }
}

// ---------- 隔离浏览器与页面脚本 ----------
const EXTERNAL_UPDATE_URLS = {
  'https://api.github.com/repos/suming1992/nodekeep/releases/latest': () => ({
    tag_name: `v${APP_VERSION}`,
  }),
  'https://api.github.com/repos/MetaCubeX/mihomo/releases/latest': () => ({
    assets: [{ name: 'mihomo-linux-amd64-v9.9.9' }],
  }),
  'https://api.github.com/repos/MetaCubeX/mihomo/releases/tags/Prerelease-Alpha': () => ({
    assets: [{ name: 'mihomo-linux-amd64-v9.9.9' }],
  }),
  'https://api.github.com/repos/vernesong/mihomo/releases/tags/Prerelease-Alpha': () => ({
    assets: [{ name: 'mihomo-linux-amd64-v9.9.9' }],
  }),
}

const networkGuardSource = () => `(() => {
  const LOCAL_HOSTS = new Set(['127.0.0.1', 'localhost', '::1', '[::1]'])
  const FAKE_JSON = ${JSON.stringify(
    Object.fromEntries(Object.entries(EXTERNAL_UPDATE_URLS).map(([url, make]) => [url, make()])),
  )}
  window.__m1External = []

  const parseUrl = (raw) => {
    try {
      return new URL(String(raw), location.href)
    } catch {
      return null
    }
  }

  const isLocal = (url) => !!url && LOCAL_HOSTS.has(url.hostname)
  const fakeResponse = (url) => {
    const key = url.origin + url.pathname
    if (!(key in FAKE_JSON)) return null
    return new Response(JSON.stringify(FAKE_JSON[key]), {
      status: 200,
      headers: { 'content-type': 'application/json' },
    })
  }

  const originalFetch = window.fetch.bind(window)
  window.fetch = (input, init) => {
    const raw = typeof input === 'string' ? input : input?.url
    const url = parseUrl(raw)
    if (url && !isLocal(url)) {
      const method = init?.method || (typeof input === 'object' ? input?.method : '') || 'GET'
      window.__m1External.push({ kind: 'fetch', url: url.href, method })
      const fake = fakeResponse(url)
      if (fake) return Promise.resolve(fake)
      return Promise.reject(new TypeError('M1 test blocked external fetch: ' + url.href))
    }
    return originalFetch(input, init)
  }

  const originalOpen = XMLHttpRequest.prototype.open
  const originalSend = XMLHttpRequest.prototype.send
  XMLHttpRequest.prototype.open = function (method, url, ...rest) {
    const parsed = parseUrl(url)
    this.__m1Method = method
    this.__m1Url = parsed ? parsed.href : String(url)
    this.__m1Blocked = !!parsed && !isLocal(parsed)
    if (this.__m1Blocked) {
      window.__m1External.push({ kind: 'xhr', url: this.__m1Url, method: method || 'GET' })
    }
    return originalOpen.call(this, method, url, ...rest)
  }
  XMLHttpRequest.prototype.send = function (...args) {
    if (this.__m1Blocked) {
      setTimeout(() => {
        try {
          this.dispatchEvent(new ProgressEvent('error'))
          this.dispatchEvent(new ProgressEvent('loadend'))
        } catch {}
      }, 0)
      return
    }
    return originalSend.apply(this, args)
  }
})()`

const seedSource = (appOrigin, seedEntries) => `(() => {
  if (location.origin !== ${JSON.stringify(appOrigin)}) return
  try {
    localStorage.clear()
    ${Object.entries(seedEntries)
      .map(
        ([key, value]) => `localStorage.setItem(${JSON.stringify(key)}, ${JSON.stringify(value)})`,
      )
      .join('\n    ')}
  } catch {}
})()`

const openAppPage = async ({ browser, appUrl, seedEntries, hash = '' }) => {
  const page = await browser.newPage({ width: 1440, height: 900 })
  await page.call('Page.addScriptToEvaluateOnNewDocument', { source: networkGuardSource() })
  const seedScript = await page.call('Page.addScriptToEvaluateOnNewDocument', {
    source: seedSource(appUrl, seedEntries),
  })

  await page.goto(`${appUrl}/${hash}`)

  const landed = await waitFor(
    async () => {
      try {
        return await page.evaluate(
          `location.origin === ${JSON.stringify(appUrl)} && !!document.querySelector('#app')?.children.length`,
        )
      } catch {
        return false
      }
    },
    { timeout: 30000, interval: 100 },
  )

  if (landed === null) {
    const body = await page
      .evaluate('document.body?.innerText?.slice(0, 300) ?? ""')
      .catch(() => '')
    await page.close()
    throw new Error(`应用未能加载 (${appUrl})：${body}`)
  }

  await page.call('Page.removeScriptToEvaluateOnNewDocument', {
    identifier: seedScript.identifier,
  })

  return page
}

const waitForCoreConnected = async (page, expectedCore, versionString) => {
  if (SOURCE_MODE) {
    return await waitFor(
      async () => {
        try {
          return await page.evaluate(`Promise.all([
            import('/src/assembly/version.ts'),
            import('/src/assembly/backend.ts'),
          ]).then(([version, backend]) =>
            version.backendProbe?.value?.status === 'connected' &&
            backend.core.value === ${JSON.stringify(expectedCore)}
          )`)
        } catch {
          return false
        }
      },
      { timeout: 20000, interval: 100 },
    )
  }

  // dist 黑盒：侧栏默认折叠时不会渲染版本号，直接进入设置页的后端分类，
  // 等待 backendSwitch 项里渲染出实际版本（未知内核即使品牌链接/图标为空也会有版本文本）。
  await page.evaluate(`location.hash = ${JSON.stringify(DIST_SETTINGS_HASH)}`)
  return await waitFor(
    async () => {
      try {
        return await page.evaluate(
          `(() => {
            const item = document.querySelector('[data-setting-key="${DIST_BACKEND_SWITCH_KEY}"]')
            if (!item) return false
            return [...item.querySelectorAll('span')].some(
              (span) => (span.innerText || '').trim() === ${JSON.stringify(versionString)},
            )
          })()`,
        )
      } catch {
        return false
      }
    },
    { timeout: 20000, interval: 100 },
  )
}

const readSourceCoreState = async (page) => {
  const raw = await page.evaluate(`Promise.all([
    import('/src/assembly/version.ts'),
    import('/src/assembly/backend.ts'),
  ]).then(([version, backend]) => JSON.stringify({
    core: backend.core.value,
    version: version.version.value,
    probeStatus: version.backendProbe?.value?.status ?? '',
    canCoreUpdateCheck: backend.can('coreUpdateCheck'),
    canCoreUpgrade: backend.can('coreUpgrade'),
    canConfigPatch: backend.can('configPatch'),
    brandUrl: version.coreBrand.value?.url ?? '',
    external: window.__m1External ?? [],
  }))`)
  return JSON.parse(raw)
}

const readDistCoreBrand = async (page, versionString) => {
  await page.evaluate(`location.hash = ${JSON.stringify(DIST_SETTINGS_HASH)}`)
  const ready = await waitFor(
    async () => {
      try {
        return await page.evaluate(
          `(() => {
            const item = document.querySelector('[data-setting-key="${DIST_BACKEND_SWITCH_KEY}"]')
            if (!item) return false
            return [...item.querySelectorAll('span')].some(
              (span) => (span.innerText || '').trim() === ${JSON.stringify(versionString)},
            )
          })()`,
        )
      } catch {
        return false
      }
    },
    { timeout: 15000, interval: 100 },
  )
  if (ready === null) throw new Error('设置页未渲染后端设置项或未显示预期版本号')
  await sleep(300)
  return await page.evaluateJson(`(() => {
    const item = document.querySelector('[data-setting-key="${DIST_BACKEND_SWITCH_KEY}"]')
    const anchor = item?.querySelector('a')
    const image = item?.querySelector('img')
    const versionText = [...(item?.querySelectorAll('span') ?? [])]
      .map((span) => (span.innerText || '').trim())
      .find((text) => text === ${JSON.stringify(versionString)}) ?? ''
    return JSON.stringify({
      brandUrl: anchor?.getAttribute('href') ?? '',
      logoSrc: image?.getAttribute('src') ?? '',
      versionText,
      hasUpgrade: !!document.querySelector('[data-setting-key="${DIST_UPGRADE_KEY}"]'),
    })
  })()`)
}

// 控制台只打印可读摘要，不输出凭据、完整后端列表或可能被内联成 base64 的图标地址。
const describeBrandUrl = (url) => {
  if (!url) return 'empty'
  if (/^data:/i.test(url)) return 'inline-data-uri'
  if (/github\.com\/sagernet\/sing-box/i.test(url)) return 'sagernet/sing-box'
  if (/github\.com\/glassyiris\/honk/i.test(url)) return 'glassyiris/honk'
  if (/github\.com\/metacubex\/mihomo/i.test(url)) return 'metacubex/mihomo'
  try {
    const parsed = new URL(url)
    return `${parsed.host}${parsed.pathname}`
  } catch {
    return 'unrecognized'
  }
}

const describeLogoSource = (src) => {
  if (!src) return 'empty'
  if (/^data:/i.test(src)) return 'inline-data-uri'
  const lower = src.toLowerCase()
  if (lower.includes('sing-box') || lower.includes('singbox')) return 'sing-box'
  if (lower.includes('honk')) return 'honk'
  if (lower.includes('metacubex')) return 'metacubex'
  return 'other'
}

const describeExternalRequests = (external) => {
  const summary = external.map((item) => {
    if (typeof item.url !== 'string') return `${item.kind}:unknown`
    if (/^data:/i.test(item.url)) return `${item.kind}:inline-data-uri`
    try {
      const parsed = new URL(item.url)
      return `${item.kind}:${parsed.host}${parsed.pathname}`
    } catch {
      return `${item.kind}:unrecognized`
    }
  })
  return [...new Set(summary)].join(', ') || 'none'
}

const readExternal = (page) => page.evaluateJson(`JSON.stringify(window.__m1External ?? [])`)

const readBackendsRaw = (page) => page.evaluate(`localStorage.getItem('setup/api-list')`)

const readActiveUuid = (page) => page.evaluate(`localStorage.getItem('setup/active-uuid')`)

const startSourceApp = async () => {
  const port = await findFreePort()
  const cacheDir = await mkdtemp(join(tmpdir(), 'zashboard-m1-vite-'))
  const server = await createViteServer({
    configFile: false,
    root: REPO_ROOT,
    cacheDir,
    logLevel: 'error',
    clearScreen: false,
    plugins: [vue(), vueJsx()],
    resolve: {
      alias: {
        '@': fileURLToPath(new URL('../src', import.meta.url)),
      },
    },
    define: {
      __APP_VERSION__: JSON.stringify(APP_VERSION),
      __COMMIT_ID__: JSON.stringify('m1-test'),
      __FONT__: JSON.stringify('none'),
    },
    server: {
      host: '127.0.0.1',
      port,
      strictPort: true,
      hmr: false,
      watch: null,
    },
    optimizeDeps: {
      entries: ['index.html'],
    },
  })

  await server.listen()

  return {
    url: `http://127.0.0.1:${port}`,
    close: async () => {
      await server.close()
      await rm(cacheDir, { recursive: true, force: true }).catch(() => {})
    },
  }
}

const startTargetApp = async () => {
  if (!SOURCE_MODE) {
    const served = await serveDirectory(DIST_DIR)
    return { url: served.url, close: () => served.close() }
  }
  return await startSourceApp()
}

// 与 test/lib/chrome.mjs 相同的隔离思路（临时 profile、一次性进程），额外兼容本机只有 Edge 的情况。
const resolveBrowserBinary = () => {
  const explicit = process.env.CHROME_BIN
  if (explicit) {
    if (!explicit.includes('/') && !explicit.includes('\\')) return explicit
    if (existsSync(explicit)) return explicit
    throw new Error(`CHROME_BIN 指向的文件不存在: ${explicit}`)
  }

  const candidates = [
    'C:/Program Files/Google/Chrome/Application/chrome.exe',
    'C:/Program Files (x86)/Google/Chrome/Application/chrome.exe',
    'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
    'C:/Program Files/Microsoft/Edge/Application/msedge.exe',
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    '/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge',
    '/usr/bin/google-chrome-stable',
    '/usr/bin/google-chrome',
    '/usr/bin/chromium',
    '/usr/bin/chromium-browser',
    '/usr/bin/microsoft-edge',
  ]

  for (const candidate of candidates) {
    if (existsSync(candidate)) return candidate
  }

  for (const command of [
    'google-chrome-stable',
    'google-chrome',
    'chromium',
    'chromium-browser',
    'msedge',
  ]) {
    try {
      const out = execFileSync(process.platform === 'win32' ? 'where' : 'which', [command], {
        encoding: 'utf8',
        stdio: ['ignore', 'pipe', 'ignore'],
      })
      const found = out
        .split(/\r?\n/)
        .map((line) => line.trim())
        .find(Boolean)
      if (found) return found
    } catch {}
  }

  throw new Error(`未找到可用 Chromium 浏览器（Chrome/Edge/Chromium），可用 CHROME_BIN 指定`)
}

const launchIsolatedBrowser = async ({ port, headless = true, args = [] }) => {
  const binary = resolveBrowserBinary()
  const userDataDir = await mkdtemp(join(tmpdir(), 'zashboard-m1-browser-'))
  const child = spawn(
    binary,
    [
      headless ? '--headless=new' : '',
      `--remote-debugging-port=${port}`,
      `--user-data-dir=${userDataDir}`,
      '--no-first-run',
      '--no-default-browser-check',
      '--disable-gpu',
      '--disable-extensions',
      '--disable-background-timer-throttling',
      '--disable-renderer-backgrounding',
      ...args,
      'about:blank',
    ].filter(Boolean),
    { stdio: 'ignore' },
  )

  for (let i = 0; i < 150; i++) {
    if (child.exitCode !== null) {
      await rm(userDataDir, { recursive: true, force: true }).catch(() => {})
      throw new Error(`浏览器启动失败（${binary}，exit=${child.exitCode}）`)
    }
    try {
      await fetch(`http://127.0.0.1:${port}/json/version`)
      return {
        async close() {
          if (child.exitCode === null) {
            const exited = new Promise((resolve) => child.once('exit', resolve))
            child.kill()
            await Promise.race([exited, sleep(3000)])
          }
          await rm(userDataDir, { recursive: true, force: true }).catch(() => {})
        },
      }
    } catch {
      await sleep(100)
    }
  }

  child.kill()
  await rm(userDataDir, { recursive: true, force: true }).catch(() => {})
  throw new Error(`浏览器已启动但调试端口 ${port} 无响应（${binary}）`)
}

// ---------- 场景 ----------
const nativeBackendEntry = (trapPort) => ({
  uuid: 'old-singbox',
  type: 'singbox',
  protocol: 'http',
  host: '127.0.0.1',
  port: String(trapPort),
  secondaryPath: '',
  password: 'native-secret',
  label: 'Old Native',
})

const legacyWithoutTypeEntry = {
  uuid: 'legacy-no-type',
  protocol: 'http',
  host: '127.0.0.1',
  port: '19093',
  secondaryPath: '',
  password: '',
  label: 'No Type',
}

const legacyChannelEntry = (channelPort) => ({
  uuid: 'legacy-channel',
  protocol: 'https',
  host: '127.0.0.1',
  port: '19094',
  secondaryPath: '',
  password: '',
  label: 'Legacy',
  singboxChannel: {
    protocol: 'http',
    host: '127.0.0.1',
    port: String(channelPort),
    secret: 'chan-secret',
  },
})

const typedChannelEntry = (channelPort) => ({
  uuid: 'typed-legacy-channel',
  type: 'clash',
  protocol: 'http',
  host: '127.0.0.1',
  port: '19096',
  secondaryPath: '',
  password: '',
  label: 'Typed Legacy',
  singboxChannel: {
    protocol: 'http',
    host: '127.0.0.1',
    port: String(channelPort),
    secret: 'typed-secret',
  },
})

const runMigrationScenario = async ({ appUrl, browser }) => {
  section('旧后端混合列表迁移与刷新幂等')
  const clashMock = await createClashMock({ version: { version: 'sing-box 1.12.0' } })
  const nativeTrap = await createSingboxMockServer({
    version: { version: '1.12.0', apiVersion: 1 },
    authToken: 'native-secret',
  })
  const channelTrap = await createSingboxMockServer({
    version: { version: '1.12.0', apiVersion: 1 },
  })
  const clashVersionProbeCount = (mock) =>
    mock.state.requests.filter((item) => item.method === 'GET' && item.path === '/version').length

  try {
    const mixed = [
      nativeBackendEntry(nativeTrap.port),
      {
        uuid: 'dae-1',
        type: 'dae',
        protocol: 'http',
        host: '127.0.0.1',
        port: '19092',
        secondaryPath: '',
        password: '',
        label: 'Dae',
      },
      {
        uuid: 'clash-1',
        type: 'clash',
        protocol: 'http',
        host: '127.0.0.1',
        port: String(clashMock.port),
        secondaryPath: '',
        password: '',
        label: 'Clash',
      },
      legacyWithoutTypeEntry,
      legacyChannelEntry(channelTrap.port),
      typedChannelEntry(channelTrap.port),
    ]

    let page = await openAppPage({
      browser,
      appUrl,
      hash: '#/proxies',
      seedEntries: {
        'setup/api-list': JSON.stringify(mixed),
        'setup/active-uuid': 'clash-1',
        'config/check-upgrade-core': 'false',
        'config/auto-upgrade-core': 'false',
      },
    })

    try {
      const migrated = await waitFor(
        async () => {
          const raw = await readBackendsRaw(page)
          if (!raw) return false
          const list = JSON.parse(raw)
          return (
            list.length === 8 &&
            list.filter((item) => item.type === 'singbox' && item.uuid !== 'old-singbox').length ===
              2
          )
        },
        { timeout: 15000, interval: 100 },
      )

      check('混合列表启动完成迁移', migrated !== null)

      const rawAfterFirst = await readBackendsRaw(page)
      const afterFirst = JSON.parse(rawAfterFirst)
      const byUuid = Object.fromEntries(afterFirst.map((item) => [item.uuid, item]))

      check(
        '旧 type=singbox 记录被保留且字段不变',
        JSON.stringify(byUuid['old-singbox']) ===
          JSON.stringify(nativeBackendEntry(nativeTrap.port)),
        `type=${byUuid['old-singbox']?.type} port=${byUuid['old-singbox']?.port} label=${byUuid['old-singbox']?.label}`,
      )
      check(
        'dae 与 clash 记录保持原类型',
        byUuid['dae-1']?.type === 'dae' && byUuid['clash-1']?.type === 'clash',
        `dae=${byUuid['dae-1']?.type} clash=${byUuid['clash-1']?.type}`,
      )
      check(
        '无 type 记录补全为 clash 且字段保留',
        byUuid['legacy-no-type']?.type === 'clash' &&
          byUuid['legacy-no-type']?.host === '127.0.0.1' &&
          byUuid['legacy-no-type']?.port === '19093' &&
          byUuid['legacy-no-type']?.label === 'No Type',
        `type=${byUuid['legacy-no-type']?.type} port=${byUuid['legacy-no-type']?.port} label=${byUuid['legacy-no-type']?.label}`,
      )
      check(
        '附属 singboxChannel（无 type 与 clash 基记录）均被拆分为独立 singbox 后端',
        byUuid['legacy-channel']?.type === 'clash' &&
          !('singboxChannel' in byUuid['legacy-channel']) &&
          byUuid['legacy-channel']?.port === '19094' &&
          byUuid['typed-legacy-channel']?.type === 'clash' &&
          !('singboxChannel' in byUuid['typed-legacy-channel']) &&
          byUuid['typed-legacy-channel']?.port === '19096' &&
          afterFirst.some(
            (item) =>
              item.type === 'singbox' &&
              item.uuid !== 'old-singbox' &&
              item.host === '127.0.0.1' &&
              item.port === String(channelTrap.port) &&
              item.protocol === 'http' &&
              item.password === 'chan-secret' &&
              item.label === 'Legacy (sing-box)',
          ) &&
          afterFirst.some(
            (item) =>
              item.type === 'singbox' &&
              item.host === '127.0.0.1' &&
              item.port === String(channelTrap.port) &&
              item.password === 'typed-secret' &&
              item.label === 'Typed Legacy (sing-box)',
          ),
        `entries=${afterFirst.length} splitSingbox=${afterFirst.filter((item) => item.type === 'singbox' && item.uuid !== 'old-singbox').length}`,
      )
      check(
        '迁移后 Clash 节点卡片正常加载',
        (await waitFor(
          async () =>
            await page.evaluate(`document.querySelectorAll('[data-group-name]').length > 0`),
          { timeout: 15000, interval: 150 },
        )) !== null,
      )
      check(
        '首次加载未把旧原生记录当 Clash 探测',
        clashVersionProbeCount(nativeTrap) === 0 && clashVersionProbeCount(channelTrap) === 0,
        `clashProbes=${clashVersionProbeCount(nativeTrap)}/${clashVersionProbeCount(channelTrap)} nativeGetVersion=${nativeTrap.state.getVersionRequests.length}`,
      )

      // 刷新后迁移不应重复执行：原始存储字符串、记录数、拆分 UUID 均保持稳定
      await page.reload()
      const reloadReady = await waitFor(
        async () =>
          await page.evaluate(
            `location.origin === ${JSON.stringify(appUrl)} && !!document.querySelector('#app')?.children.length`,
          ),
        { timeout: 30000, interval: 100 },
      )
      assert.notEqual(reloadReady, null, '刷新后应用未重新加载')
      await sleep(600)

      const rawAfterReload = await readBackendsRaw(page)
      const afterReload = JSON.parse(rawAfterReload)

      check(
        '刷新后存储列表完全幂等（无重复拆分/无 UUID 变化）',
        rawAfterReload === rawAfterFirst && afterReload.length === 8,
        `${afterFirst.length} → ${afterReload.length}`,
      )
      check(
        '刷新后活跃后端仍保持',
        (await readActiveUuid(page)) === 'clash-1',
        String(await readActiveUuid(page)),
      )
      check(
        '刷新后仍未探测原生记录',
        clashVersionProbeCount(nativeTrap) === 0 && clashVersionProbeCount(channelTrap) === 0,
        `clashProbes=${clashVersionProbeCount(nativeTrap)}/${clashVersionProbeCount(channelTrap)} nativeGetVersion=${nativeTrap.state.getVersionRequests.length}`,
      )

      // 旧 type=singbox 作为活跃后端时也不能被 Clash 探测
      await page.close()
      page = null
      const nativeActivePage = await openAppPage({
        browser,
        appUrl,
        hash: '#/proxies',
        seedEntries: {
          'setup/api-list': JSON.stringify([
            nativeBackendEntry(nativeTrap.port),
            {
              uuid: 'dae-1',
              type: 'dae',
              protocol: 'http',
              host: '127.0.0.1',
              port: '19092',
              secondaryPath: '',
              password: '',
              label: 'Dae',
            },
            {
              uuid: 'clash-1',
              type: 'clash',
              protocol: 'http',
              host: '127.0.0.1',
              port: String(clashMock.port),
              secondaryPath: '',
              password: '',
              label: 'Clash',
            },
          ]),
          'setup/active-uuid': 'old-singbox',
          'config/check-upgrade-core': 'false',
        },
      })

      try {
        const nativeProbed = await waitFor(() => nativeTrap.state.getVersionRequests.length > 0, {
          timeout: 5000,
          interval: 100,
        })
        await sleep(800)
        check(
          '活跃原生记录只走原生 gRPC-Web 探测，不触发 Clash /version 探测',
          nativeProbed !== null && clashVersionProbeCount(nativeTrap) === 0,
          `nativeGetVersion=${nativeTrap.state.getVersionRequests.length} clashProbes=${clashVersionProbeCount(nativeTrap)}`,
        )
        const stored = JSON.parse(await readBackendsRaw(nativeActivePage))
        check(
          '活跃原生记录仍保存在后端列表中',
          stored.some((item) => item.uuid === 'old-singbox' && item.type === 'singbox'),
        )
      } finally {
        await nativeActivePage.close()
      }
    } finally {
      if (page) await page.close()
    }
  } finally {
    await Promise.all([clashMock.close(), nativeTrap.close(), channelTrap.close()])
  }
}

const pathOf = (item) => item.path.split('?')[0]

const runVersionScenarios = async ({ appUrl, browser }) => {
  section('版本识别与自动升级隔离')

  const cases = [
    {
      name: 'sing-box',
      response: { version: 'sing-box 1.12.0' },
      expectedCore: 'singbox',
      expectedUpgrade: false,
      brandPattern: /sing-?box/i,
    },
    {
      name: 'Honk',
      response: { version: 'honk 1.2.3' },
      expectedCore: 'honk',
      expectedUpgrade: false,
      brandPattern: /honk/i,
    },
    {
      name: 'meta:true 的 Mihomo',
      response: { version: 'v1.17.0', meta: true },
      expectedCore: 'mihomo',
      expectedUpgrade: true,
      brandPattern: /metacubex|mihomo/i,
    },
    {
      name: '未知版本字符串',
      response: { version: 'mystery-core 0.1.0' },
      expectedCore: 'unknown',
      expectedUpgrade: false,
      brandPattern: null,
    },
    {
      name: '无 meta 标记的纯版本号',
      response: { version: 'v1.17.0' },
      expectedCore: 'unknown',
      expectedUpgrade: false,
      brandPattern: null,
    },
  ]

  for (const testCase of cases) {
    const mock = await createClashMock({ version: testCase.response })
    let page
    try {
      page = await openAppPage({
        browser,
        appUrl,
        hash: '#/proxies',
        seedEntries: {
          'setup/api-list': JSON.stringify([
            {
              uuid: 'm1-backend',
              type: 'clash',
              protocol: 'http',
              host: '127.0.0.1',
              port: String(mock.port),
              secondaryPath: '',
              password: '',
              label: 'M1',
            },
          ]),
          'setup/active-uuid': 'm1-backend',
          'config/check-upgrade-core': 'true',
          'config/auto-upgrade-core': 'true',
          // 旧的面板自动升级偏好打开：面板 /upgrade/ui 仍必须零写入
          'config/auto-upgrade': 'true',
          'config/display-all-features': 'false',
          'config/auto-ip-check': 'false',
        },
      })

      const connected = await waitForCoreConnected(
        page,
        testCase.expectedCore,
        testCase.response.version,
      )
      assert.notEqual(connected, null, `${testCase.name}: 后端探测未完成`)
      await sleep(800) // 等待自动升级异步链路与网络拦截记录稳定
      if (testCase.expectedUpgrade) {
        await waitFor(() => mock.state.writes.some((item) => pathOf(item) === '/upgrade'), {
          timeout: 5000,
          interval: 100,
        })
      }

      const writes = mock.state.writes
      // 精确区分：内核升级 POST /upgrade（可带 query）与面板升级 /upgrade/ui
      const upgradeWrites = writes.filter((item) => pathOf(item) === '/upgrade')
      const uiWrites = writes.filter((item) => pathOf(item) === '/upgrade/ui')
      check(
        `${testCase.name}：面板 /upgrade/ui 零写入（旧自动升级偏好开启）`,
        uiWrites.length === 0,
        uiWrites.map((item) => `${item.method} ${item.path}`).join(', '),
      )
      const external = await readExternal(page)
      const coreUpdateFetches = external.filter(
        (item) =>
          item.kind === 'fetch' &&
          /api\.github\.com\/repos\/(MetaCubeX|vernesong)\/mihomo/i.test(item.url),
      )

      if (SOURCE_MODE) {
        const coreState = await readSourceCoreState(page)
        check(
          `${testCase.name}：真实源码 core 识别为 ${testCase.expectedCore}`,
          coreState.core === testCase.expectedCore,
          JSON.stringify({
            core: coreState.core,
            version: coreState.version,
            canCoreUpdateCheck: coreState.canCoreUpdateCheck,
            canCoreUpgrade: coreState.canCoreUpgrade,
            canConfigPatch: coreState.canConfigPatch,
          }),
        )
        if (testCase.expectedCore === 'mihomo') {
          check(
            `${testCase.name}：Mihomo 仍具备更新检查与升级能力`,
            coreState.canCoreUpdateCheck === true && coreState.canCoreUpgrade === true,
          )
        } else {
          check(
            `${testCase.name}：不开放 Mihomo 专属能力`,
            coreState.canCoreUpdateCheck === false && coreState.canConfigPatch === false,
          )
        }
      } else {
        const brand = await readDistCoreBrand(page, testCase.response.version)
        const brandUrl = brand.brandUrl.toLowerCase()
        const logoSrc = brand.logoSrc.toLowerCase()
        check(
          `${testCase.name}：构建产物后端设置显示实际版本`,
          brand.versionText === testCase.response.version,
          `version=${brand.versionText || 'missing'}`,
        )
        if (testCase.brandPattern) {
          const matched =
            testCase.brandPattern.test(brandUrl) || testCase.brandPattern.test(logoSrc)
          check(
            `${testCase.name}：构建产物展示对应内核品牌`,
            matched,
            `href=${describeBrandUrl(brand.brandUrl)} logo=${describeLogoSource(brand.logoSrc)}`,
          )
        } else {
          check(
            `${testCase.name}：未知内核不展示内核品牌链接与图标（但版本号正常显示）`,
            brand.brandUrl === '' && brand.logoSrc === '',
            `href=${describeBrandUrl(brand.brandUrl)} logo=${describeLogoSource(brand.logoSrc)} version=${brand.versionText || 'missing'}`,
          )
        }
        check(
          `${testCase.name}：${testCase.expectedCore === 'mihomo' ? '展示' : '不展示'}升级入口`,
          brand.hasUpgrade === (testCase.expectedCore === 'mihomo'),
          `hasUpgrade=${brand.hasUpgrade}`,
        )
      }

      if (testCase.expectedUpgrade) {
        check(
          `${testCase.name}：内核自动升级开关打开时只触发一次 POST /upgrade（非 /upgrade/ui）`,
          upgradeWrites.length === 1 &&
            upgradeWrites[0].method === 'POST' &&
            writes.filter((item) => pathOf(item).startsWith('/upgrade')).length === 1,
          upgradeWrites.map((item) => `${item.method} ${item.path}`).join(', '),
        )
        check(
          `${testCase.name}：Mihomo 更新检查只访问被拦截的模拟更新源`,
          coreUpdateFetches.length > 0,
          `coreUpdateFetches=${coreUpdateFetches.length} external=${external.length} (${describeExternalRequests(external)})`,
        )
      } else {
        check(
          `${testCase.name}：自动升级开关打开时不升级、不触发专属写操作`,
          writes.length === 0,
          `writeCount=${writes.length}`,
        )
        check(
          `${testCase.name}：不请求核心更新源`,
          coreUpdateFetches.length === 0 && external.length === 0,
          `coreUpdateFetches=${coreUpdateFetches.length} external=${external.length} (${describeExternalRequests(external)})`,
        )
      }
    } finally {
      if (page) await page.close()
      await mock.close()
    }
  }
}

const runProviders404Scenario = async ({ appUrl, browser }) => {
  section('providers 404 不阻断节点与规则')
  const mock = await createClashMock({
    version: { version: 'v1.17.0', meta: true },
    providers404: true,
  })
  let page
  try {
    page = await openAppPage({
      browser,
      appUrl,
      hash: '#/proxies',
      seedEntries: {
        'setup/api-list': JSON.stringify([
          {
            uuid: 'm1-providers',
            type: 'clash',
            protocol: 'http',
            host: '127.0.0.1',
            port: String(mock.port),
            secondaryPath: '',
            password: '',
            label: 'M1 Providers',
          },
        ]),
        'setup/active-uuid': 'm1-providers',
        'config/check-upgrade-core': 'false',
        'config/auto-upgrade-core': 'false',
      },
    })

    const cardsReady = await waitFor(
      async () =>
        await page.evaluate(
          `document.querySelectorAll('[data-group-name]').length > 0 &&
           document.body.innerText.includes('Group-000')`,
        ),
      { timeout: 20000, interval: 150 },
    )
    check('providers 404 时代理组卡片仍正常渲染', cardsReady !== null)

    const proxiesRequests = mock.state.requests.filter((item) => item.path === '/proxies')
    const rulesRequests = mock.state.requests.filter((item) => item.path === '/rules')
    check(
      'providers 404 时 /proxies 与 /rules 主数据均成功请求',
      proxiesRequests.length > 0 &&
        rulesRequests.length > 0 &&
        mock.state.providerStatuses.rules === 404,
      `proxies=${proxiesRequests.length} rules=${rulesRequests.length} providers=${JSON.stringify(mock.state.providerStatuses)}`,
    )

    await page.evaluate(`location.hash = '#/rules'`)
    const rulesReady = await waitFor(
      async () =>
        await page.evaluate(
          `document.body.innerText.includes('DOMAIN-SUFFIX') &&
           document.body.innerText.includes('example.com')`,
        ),
      { timeout: 20000, interval: 150 },
    )
    check('providers 404 时规则页面仍正常显示规则', rulesReady !== null)
  } finally {
    if (page) await page.close()
    await mock.close()
  }
}

// Only the source build exposes the driver and store needed for a same-stack switch.
const runSwitchScenario = async ({ appUrl, browser }) => {
  section('跨后端请求隔离')
  const a = await createClashMock({ version: { version: 'sing-box 1.12.0' } })
  const b = await createClashMock()
  let page
  try {
    const entries = [a, b].map(({ port }, index) => ({
      uuid: index ? 'b' : 'a',
      type: 'clash',
      host: '127.0.0.1',
      protocol: 'http',
      port: String(port),
      secondaryPath: '',
      password: '',
    }))
    page = await openAppPage({
      browser,
      appUrl,
      hash: '#/proxies',
      seedEntries: {
        'setup/api-list': JSON.stringify(entries),
        'setup/active-uuid': 'a',
        'config/auto-ip-check': 'false',
        'config/check-upgrade-core': 'false',
      },
    })
    assert.notEqual(await waitForCoreConnected(page, 'singbox', 'sing-box 1.12.0'), null)
    for (const back of [true, false]) {
      const stale = await page.evaluate(`(async () => {
        const { setActiveBackend } = await import('/src/store/setup.ts')
        const { driver } = await import('/src/assembly/driver/index.ts')
        const { isStaleBackendError } = await import('/src/api/backend-binding.ts')
        const result = driver().proxies.select('Group-000', 'Node-001').then(() => false, isStaleBackendError)
        setActiveBackend('b')
        if (${back}) setActiveBackend('a')
        return result
      })()`)
      check(back ? 'A → B → A 丢弃旧回包' : 'A → B 丢弃旧回包', stale)
    }
    const puts = a.state.writes.filter(
      (item) => item.path === '/proxies/Group-000' && item.method === 'PUT',
    )
    check('两次切换请求都只写入发起操作的后端', puts.length === 2 && b.state.writes.length === 0)
  } finally {
    if (page) await page.close()
    await Promise.all([a.close(), b.close()])
  }
}

const runAuthScenario = async ({ appUrl, browser }) => {
  section('错误认证不入库（正确认证可入库）')
  const SECRET = 'm1-good-secret'
  const mock = await createClashMock({
    version: { version: 'v1.17.0', meta: true },
    authToken: SECRET,
  })

  let wrongPage
  let rightPage
  try {
    // 错误 secret：启动时通过 URL 参数尝试登录，应停留设置页且不写入后端列表
    wrongPage = await openAppPage({
      browser,
      appUrl,
      hash: `#/setup?hostname=127.0.0.1&port=${mock.port}&secret=wrong-secret`,
      seedEntries: {
        'config/check-upgrade-core': 'false',
        'config/auto-ip-check': 'false',
      },
    })

    await waitFor(async () => mock.state.requests.some((item) => item.path === '/version'), {
      timeout: 15000,
      interval: 100,
    })
    await sleep(1200)

    const wrongStored = await readBackendsRaw(wrongPage)
    const wrongActive = await readActiveUuid(wrongPage)
    const wrongHash = await wrongPage.evaluate(`location.hash`)
    const wrongRoute = await wrongPage.evaluate(`location.hash.split('?')[0]`)
    const wrongRequests = mock.state.requests.filter((item) => item.path === '/version')
    const wrongProxiesRequests = mock.state.requests.filter((item) => item.path === '/proxies')
    const wrongCredentialMatches = wrongRequests.every(
      (item) => item.authorization === 'Bearer wrong-secret',
    )
    const wrongStoredCount = wrongStored === null ? 0 : JSON.parse(wrongStored).length

    check(
      '错误认证请求携带了错误凭据且收到 401',
      wrongRequests.length > 0 && wrongCredentialMatches,
      `versionRequests=${wrongRequests.length} expectedCredentialOnly=${wrongCredentialMatches}`,
    )
    check(
      '错误认证不写入 setup/api-list 与 active-uuid',
      wrongStoredCount === 0 && (wrongActive === null || wrongActive === ''),
      `listEntries=${wrongStoredCount} activeSet=${Boolean(wrongActive)}`,
    )
    check(
      '错误认证停留在设置页且未请求面板数据',
      wrongHash.includes('setup') && wrongProxiesRequests.length === 0,
      `route=${wrongRoute} proxiesRequests=${wrongProxiesRequests.length}`,
    )

    await wrongPage.close()
    wrongPage = null
    mock.state.requests = []
    mock.state.writes = []

    // 正确 secret：同样流程应入库并进入面板
    rightPage = await openAppPage({
      browser,
      appUrl,
      hash: `#/setup?hostname=127.0.0.1&port=${mock.port}&secret=${SECRET}`,
      seedEntries: {
        'config/check-upgrade-core': 'false',
        'config/auto-ip-check': 'false',
      },
    })

    const loggedIn = await waitFor(
      async () => await rightPage.evaluate(`location.hash.includes('proxies')`),
      { timeout: 20000, interval: 100 },
    )
    assert.notEqual(loggedIn, null, '正确认证后未能进入面板')

    const rightList = JSON.parse((await readBackendsRaw(rightPage)) || '[]')
    const rightActive = await readActiveUuid(rightPage)
    const authorizedProxies = mock.state.requests.filter((item) => item.path === '/proxies')
    const rightActiveMatches =
      rightList.length === 1 &&
      rightList[0].type === 'clash' &&
      rightList[0].password === SECRET &&
      rightList[0].port === String(mock.port) &&
      rightActive === rightList[0].uuid
    const authorizedBearerMatches =
      authorizedProxies.length > 0 &&
      authorizedProxies.every((item) => item.authorization === `Bearer ${SECRET}`)

    check(
      '正确认证后写入一条 clash 后端并设为活跃',
      rightActiveMatches,
      `entries=${rightList.length} type=${rightList[0]?.type} port=${rightList[0]?.port} activeMatches=${rightActiveMatches}`,
    )
    check(
      '面板数据请求携带正确 Bearer 凭据',
      authorizedBearerMatches,
      `proxiesRequests=${authorizedProxies.length} expectedBearerOnly=${authorizedBearerMatches}`,
    )
  } finally {
    if (wrongPage) await wrongPage.close()
    if (rightPage) await rightPage.close()
    await mock.close()
  }
}

// ---------- 主流程 ----------
const app = await startTargetApp()
const debuggingPort = await findFreePort()
const chrome = await launchIsolatedBrowser({
  port: debuggingPort,
  headless: !values.headful,
  args: [
    // 双重保险：页面脚本已拦截外网请求，这里再阻止任何外网 DNS 解析
    '--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1',
    '--disable-background-networking',
    '--disable-component-update',
    '--disable-sync',
    '--no-proxy-server',
  ],
})
const browser = await connectBrowser(debuggingPort)

try {
  console.log(`M1 回归来源: ${SOURCE_MODE ? '真实源码 (Vite dev)' : 'dist 构建产物'}`)
  await runMigrationScenario({ appUrl: app.url, browser })
  await runVersionScenarios({ appUrl: app.url, browser })
  await runProviders404Scenario({ appUrl: app.url, browser })
  if (SOURCE_MODE) await runSwitchScenario({ appUrl: app.url, browser })
  await runAuthScenario({ appUrl: app.url, browser })
} finally {
  browser.close()
  await chrome.close()
  await app.close()
}

const failed = results.filter((item) => !item.ok)
console.log(`\n${results.length - failed.length}/${results.length} 项通过`)

if (failed.length) {
  process.exitCode = 1
}
