/*
 * M3 本地模拟回归：Mihomo / sing-box Clash API / 原生 gRPC-Web 三路测速、流量、
 * 连接管理（关闭单连接）、日志、rules 可见性、断线重连去重与切换隔离。
 *
 * 入口：
 *   node test/m3-regression.mjs            # 直接由 Vite 加载真实源码（默认，1440 宽）
 *   node test/m3-regression.mjs --mobile   # 390 × 844 移动视口
 *   node test/m3-regression.mjs --dist     # 01 构建 dist 后对构建产物运行
 *   node test/m3-regression.mjs --mock-only # 只自检本地模拟服务协议（无需浏览器）
 *   node test/m3-regression.mjs --native-failures # 单独运行未确认测速及致命流回归
 *   node test/m3-regression.mjs --stream-speeds # 单独运行流速率生命周期回归
 *   node test/m3-regression.mjs --singbox-only # Beta 原生 gRPC-Web、分组速率与 WASM 执行
 *   NODEKEEP_STABLE_TEST_DIST=<v3.32.5 dist> node test/m3-regression.mjs --beta-storage-only
 *   node test/m3-regression.mjs --singbox-only --stream-speeds --wasm-load-failure # Beta 降级
 *
 * 全程只使用本地合成数据、一次性 headless 浏览器与 127.0.0.1 模拟服务；
 * 页面脚本层与 Chrome DNS 层双重拦截外部网络及 127.0.0.1:9090 默认端口，
 * 不接触真实内核、订阅、日志、凭据或更新源。 *
 * 面板更新查询：默认按禁查（VITE_NODEKEEP_UPDATE 未设为 nodekeep）断言严格零查询；
 * 对启用构建（--dist 指向 VITE_NODEKEEP_UPDATE=nodekeep 的产物）运行时，须以同样的环境变量启动本脚本。
 */
import vue from '@vitejs/plugin-vue'
import vueJsx from '@vitejs/plugin-vue-jsx'
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { existsSync } from 'node:fs'
import { cp, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'
import { createServer as createViteServer } from 'vite'
import { connectBrowser, sleep, waitFor } from './lib/cdp.mjs'
import { createClashConnections, createClashM3Mock } from './lib/clash-m3-mock.mjs'
import { findFreePort } from './lib/ports.mjs'
import {
  SERVICE_PATH,
  createSingboxMockServer,
  decodeCloseConnectionRequest,
  decodeConnectionEvents,
  decodeGroups,
  decodeGrpcWebBody,
  decodeLog,
  decodeStatus,
  decodeURLTestRequest,
  encodeCloseConnectionRequest,
  encodeEmpty,
  encodeGrpcEnvelope,
  encodeTrailerFrame,
  encodeURLTestRequest,
} from './lib/singbox-mock.mjs'
import { serveDirectory } from './lib/static-server.mjs'
import { createMockDaeServer } from './mock-dae-server.mjs'

const UPDATE_ENABLED = process.env.VITE_NODEKEEP_UPDATE === 'nodekeep'

const { values } = parseArgs({
  options: {
    dist: { type: 'boolean', default: false },
    mobile: { type: 'boolean', default: false },
    headful: { type: 'boolean', default: false },
    'mock-only': { type: 'boolean', default: false },
    'native-failures': { type: 'boolean', default: false },
    'stream-speeds': { type: 'boolean', default: false },
    'singbox-only': { type: 'boolean', default: false },
    'beta-storage-only': { type: 'boolean', default: false },
    'wasm-load-failure': { type: 'boolean', default: false },
    'static-subpath': { type: 'boolean', default: false },
  },
})

const REPO_ROOT = fileURLToPath(new URL('..', import.meta.url))
const DIST_DIR =
  (values['singbox-only'] || values['beta-storage-only']) && process.env.NODEKEEP_BETA_TEST_DIST
    ? process.env.NODEKEEP_BETA_TEST_DIST
    : join(REPO_ROOT, 'dist')
const packageJson = JSON.parse(await readFile(join(REPO_ROOT, 'package.json'), 'utf8'))
const APP_VERSION = packageJson.version
const MOCK_ONLY = values['mock-only']
const SOURCE_MODE = !values.dist
const STABLE_DIST = values['beta-storage-only'] ? process.env.NODEKEEP_STABLE_TEST_DIST : undefined
const BETA_STORAGE_IMPORT = {
  'config/connection-display-style': 'card',
  'config/proxy-folders': JSON.stringify({ folders: [], activeId: '__all__', seeded: true }),
  'setup/api-list': '[]',
}

const results = []
const check = (name, ok, detail = '') => {
  results.push({ name, ok })
  console.log(`  ${ok ? '✓' : '✗'} ${name}${detail ? `  ${detail}` : ''}`)
}
const section = (title) => console.log(`\n${title}`)

// ---------- 隔离浏览器与页面脚本（保持外部网络拦截） ----------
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

const fakeExternalJson = Object.fromEntries(
  Object.entries(EXTERNAL_UPDATE_URLS).map(([url, make]) => [url, make()]),
)

const networkGuardSource = () => `(() => {
  const LOCAL_HOSTS = new Set(['127.0.0.1', 'localhost', '::1', '[::1]'])
  const FAKE_JSON = ${JSON.stringify(fakeExternalJson)}
  window.__m2External = []
  window.__m2BlockedDefaultPort = 0
  window.__m2Errors = []
  addEventListener('error', (event) => {
    window.__m2Errors.push(String(event.message || 'error').slice(0, 240))
  })
  addEventListener('unhandledrejection', (event) => {
    const reason = event.reason
    window.__m2Errors.push(String(reason instanceof Error ? reason.message : reason).slice(0, 240))
  })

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
    if (!url) return originalFetch(input, init)
    if (url.hostname === '127.0.0.1' && url.port === '9090') {
      window.__m2BlockedDefaultPort += 1
      return Promise.reject(new TypeError('M3 test blocked default 127.0.0.1:9090 probe'))
    }
    if (!isLocal(url)) {
      const method = init?.method || (typeof input === 'object' ? input?.method : '') || 'GET'
      window.__m2External.push({ kind: 'fetch', url: url.href, method })
      const fake = fakeResponse(url)
      if (fake) return Promise.resolve(fake)
      return Promise.reject(new TypeError('M3 test blocked external fetch: ' + url.href))
    }
    return originalFetch(input, init)
  }

  const originalOpen = XMLHttpRequest.prototype.open
  const originalSend = XMLHttpRequest.prototype.send
  XMLHttpRequest.prototype.open = function (method, url, ...rest) {
    const parsed = parseUrl(url)
    this.__m2Method = method
    this.__m2Url = parsed ? parsed.href : String(url)
    this.__m2Blocked =
      !!parsed &&
      (!isLocal(parsed) || (parsed.hostname === '127.0.0.1' && parsed.port === '9090'))
    if (parsed && parsed.hostname === '127.0.0.1' && parsed.port === '9090') {
      window.__m2BlockedDefaultPort += 1
    }
    if (this.__m2Blocked && parsed && !isLocal(parsed)) {
      window.__m2External.push({ kind: 'xhr', url: this.__m2Url, method: method || 'GET' })
    }
    return originalOpen.call(this, method, url, ...rest)
  }
  XMLHttpRequest.prototype.send = function (...args) {
    if (this.__m2Blocked) {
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

const OVERVIEW_CARD_ORDER_SEED = JSON.stringify(
  [
    'ChartsCard',
    'NetworkCard',
    'EarthGlobeCard',
    'TopologyCharts',
    'ProviderTrafficOverview',
    'ConnectionHistory',
    'RuleHitCountCard',
    'HonkStatsCard',
  ].map((card) => ({ card, visible: card === 'ChartsCard' })),
)

const openAppPage = async ({ browser, appUrl, seedEntries, hash = '', idleClock = false }) => {
  const appOrigin = new URL(appUrl).origin
  const page = await browser.newPage(
    values.mobile ? { width: 390, height: 844, mobile: true } : { width: 1440, height: 980 },
  )
  await page.call('Page.addScriptToEvaluateOnNewDocument', { source: networkGuardSource() })
  if (values['singbox-only']) {
    await page.call('Page.addScriptToEvaluateOnNewDocument', {
      source: `window.aggregationCalls = 0;
        const instantiate = WebAssembly.instantiate.bind(WebAssembly);
        WebAssembly.instantiate = async (...args) => {
          if (${values['wasm-load-failure']}) throw new Error('Test WASM failure');
          const result = await instantiate(...args);
          const exports = result.instance?.exports;
          if (!exports?.prepare_inputs) return result;
          return { ...result, instance: { exports: { ...exports, aggregate(...input) {
            window.aggregationCalls++;
            return exports.aggregate(...input);
          } } } };
        };`,
    })
  }
  if (idleClock) {
    await page.call('Page.addScriptToEvaluateOnNewDocument', {
      source: 'window.idleClock = 0; performance.now = () => window.idleClock;',
    })
  }
  const allSeedEntries = {
    // 概览测试只验证流量/内存数据链路；隐藏与此无关的地球卡片，避免其后台
    // 原生 IP/地图数据库外呼（仍由网络拦截器兜底）。
    'config/overview-card-order': OVERVIEW_CARD_ORDER_SEED,
    ...seedEntries,
  }
  const seedScript = await page.call('Page.addScriptToEvaluateOnNewDocument', {
    source: seedSource(appOrigin, allSeedEntries),
  })

  await page.goto(`${appUrl}/${hash}`)

  const landed = await waitFor(
    async () => {
      try {
        return await page.evaluate(
          `location.origin === ${JSON.stringify(appOrigin)} && !!document.querySelector('#app')?.children.length`,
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
    throw new Error(`应用未能加载 (${appUrl})：${body.replace(/\s+/g, ' ').slice(0, 160)}`)
  }

  await page.call('Page.removeScriptToEvaluateOnNewDocument', {
    identifier: seedScript.identifier,
  })

  return page
}

const checkPage = async (page) => {
  const { width, content, errors, external } = await page.evaluateJson(`JSON.stringify({
    width: innerWidth, content: document.documentElement.scrollWidth,
    errors: window.__m2Errors, external: window.__m2External,
  })`)
  check(
    `${width}px 页面宽度正确且无横向溢出`,
    width === (values.mobile ? 390 : 1440) && content <= width,
    `content=${content}`,
  )
  check(
    '页面无未捕获异常和 ResizeObserver 循环',
    errors.length === 0,
    `errors=${errors.length} resize=${errors.filter((e) => e.includes('ResizeObserver')).length}`,
  )
  return external
}

const describeExternal = (external) => {
  const summary = external.map((item) => {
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

// 禁查时严格零查询；启用时最多一次、且只能是自有源
const isAllowedFakeUpdateRequest = (external) =>
  (UPDATE_ENABLED ? external.length <= 1 : external.length === 0) &&
  external.every(
    (item) =>
      item.kind === 'fetch' &&
      item.method === 'GET' &&
      item.url === 'https://api.github.com/repos/suming1992/nodekeep/releases/latest',
  )

const startSourceApp = async () => {
  const port = await findFreePort()
  const cacheDir = await mkdtemp(join(tmpdir(), 'zashboard-m3-vite-'))
  const stable = STABLE_DIST ? await serveDirectory(resolve(STABLE_DIST)) : undefined
  const server = await createViteServer({
    configFile: false,
    root: REPO_ROOT,
    cacheDir,
    logLevel: 'error',
    clearScreen: false,
    plugins: [
      vue(),
      vueJsx(),
      {
        name: 'm3-storage-fixtures',
        configureServer({ middlewares }) {
          middlewares.use('/__m3_storage_seed.html', (_req, res) => {
            res.setHeader('Content-Type', 'text/html; charset=utf-8')
            res.end('<!doctype html><title>M3 storage fixture</title>')
          })
          middlewares.use('/__m3_storage_import.json', (_req, res) => {
            res.setHeader('Content-Type', 'application/json')
            res.end(JSON.stringify(BETA_STORAGE_IMPORT))
          })
        },
      },
    ],
    resolve: {
      alias: {
        '@': fileURLToPath(new URL('../src', import.meta.url)),
      },
    },
    define: {
      __APP_VERSION__: JSON.stringify(APP_VERSION),
      __COMMIT_ID__: JSON.stringify('m3-test'),
      __FONT__: JSON.stringify('none'),
    },
    server: {
      host: '127.0.0.1',
      port,
      strictPort: true,
      hmr: false,
      watch: null,
      proxy: stable
        ? {
            '/__m3_stable/': {
              target: stable.url,
              rewrite: (path) => path.replace('/__m3_stable', ''),
            },
          }
        : undefined,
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
      await stable?.close()
      await rm(cacheDir, { recursive: true, force: true }).catch(() => {})
    },
  }
}

const startTargetApp = async () => {
  if (!SOURCE_MODE) {
    if (values['beta-storage-only']) {
      const root = await mkdtemp(join(tmpdir(), 'nodekeep-m3-storage-'))
      await cp(DIST_DIR, join(root, 'beta'), { recursive: true })
      await cp(STABLE_DIST, join(root, '__m3_stable'), { recursive: true })
      await writeFile(
        join(root, '__m3_storage_seed.html'),
        '<!doctype html><title>M3 storage fixture</title>',
      )
      await writeFile(join(root, '__m3_storage_import.json'), JSON.stringify(BETA_STORAGE_IMPORT))
      await writeFile(join(root, 'beta', 'foreign-sw.js'), 'self.skipWaiting()')
      const served = await serveDirectory(root)
      return {
        url: `${served.url}/beta`,
        close: async () => {
          await served.close()
          await rm(root, { recursive: true, force: true })
        },
      }
    }
    if (values['static-subpath']) {
      const root = await mkdtemp(join(tmpdir(), 'nodekeep-m3-static-'))
      await cp(DIST_DIR, join(root, 'beta'), { recursive: true })
      const served = await serveDirectory(root)
      return {
        url: `${served.url}/beta`,
        close: async () => {
          await served.close()
          await rm(root, { recursive: true, force: true })
        },
      }
    }
    const served = await serveDirectory(DIST_DIR)
    return { url: served.url, close: () => served.close() }
  }
  return await startSourceApp()
}

const resolveBrowserBinary = () => {
  const explicit = process.env.CHROME_BIN
  if (explicit) {
    if (!explicit.includes('/') && !explicit.includes('\\')) return explicit
    if (existsSync(explicit)) return explicit
    throw new Error('CHROME_BIN 指向的文件不存在')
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

  throw new Error('未找到可用 Chromium 浏览器（Chrome/Edge/Chromium），可用 CHROME_BIN 指定')
}

const launchIsolatedBrowser = async ({ port, headless = true, args = [] }) => {
  const binary = resolveBrowserBinary()
  const userDataDir = await mkdtemp(join(tmpdir(), 'zashboard-m3-browser-'))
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

// ---------- Node 侧协议自检工具 ----------
const rawGrpcWebRequest = async (
  baseUrl,
  method,
  payload,
  { authorization = '', signal, extraHeaders = {} } = {},
) => {
  const headers = {
    'content-type': 'application/grpc-web+proto',
    'x-grpc-web': '1',
    ...extraHeaders,
  }

  if (authorization) headers.authorization = authorization

  const response = await fetch(`${baseUrl}${SERVICE_PATH}/${method}`, {
    method: 'POST',
    headers,
    body: encodeGrpcEnvelope(payload),
    signal,
  })
  const body = Buffer.from(await response.arrayBuffer())

  return {
    status: response.status,
    headers: response.headers,
    body,
    decoded: decodeGrpcWebBody(body),
  }
}

const wsClientEnvelope = (payload = Buffer.alloc(0)) => {
  const frame = new Uint8Array(6 + payload.length)
  frame[0] = 0
  frame[1] = 0
  frame[2] = (payload.length >>> 24) & 0xff
  frame[3] = (payload.length >>> 16) & 0xff
  frame[4] = (payload.length >>> 8) & 0xff
  frame[5] = payload.length & 0xff
  frame.set(payload, 6)
  return frame
}

const openRawGrpcWebSocket = async ({ wsUrl, method, authorization = '', timeout = 5000 }) => {
  const socket = new WebSocket(`${wsUrl}${SERVICE_PATH}/${method}`, ['grpc-websockets'])
  socket.binaryType = 'arraybuffer'
  const messages = []
  const trailerFrames = []
  let buffer = Buffer.alloc(0)
  const waiters = []

  const notify = () => {
    while (waiters.length && (messages.length || trailerFrames.length)) {
      const waiter = waiters.shift()
      waiter()
    }
  }

  const processChunk = (chunk) => {
    buffer = Buffer.concat([buffer, chunk])

    while (buffer.length >= 5) {
      const flag = buffer[0]
      const length = buffer.readUInt32BE(1)

      if (buffer.length < 5 + length) break
      const payload = buffer.subarray(5, 5 + length)

      buffer = buffer.subarray(5 + length)
      if ((flag & 0x80) !== 0) trailerFrames.push(payload.toString('utf8'))
      else messages.push(payload)
    }
    notify()
  }

  const opened = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error('websocket open timeout')), timeout)

    socket.onopen = () => {
      clearTimeout(timer)
      const headers =
        'content-type: application/grpc-web+proto\r\nx-grpc-web: 1\r\n' +
        (authorization ? `authorization: ${authorization}\r\n` : '')

      socket.send(headers)
      socket.send(wsClientEnvelope(encodeEmpty()))
      socket.send(new Uint8Array([1]))
      resolve()
    }
    socket.onerror = () => {
      clearTimeout(timer)
      reject(new Error('websocket connection failed'))
    }
  })

  socket.onmessage = (event) => {
    const data = event.data
    if (data instanceof ArrayBuffer) processChunk(Buffer.from(data))
    else if (ArrayBuffer.isView(data))
      processChunk(Buffer.from(data.buffer, data.byteOffset, data.byteLength))
    else if (typeof data === 'string') processChunk(Buffer.from(data, 'utf8'))
  }

  const waitForMessage = async (count = 1, waitMs = timeout) => {
    const started = Date.now()

    while (messages.length < count) {
      if (Date.now() - started > waitMs) return null
      await new Promise((resolve) => {
        const timer = setTimeout(resolve, Math.max(10, waitMs - (Date.now() - started)))
        waiters.push(() => {
          clearTimeout(timer)
          resolve()
        })
      })
    }
    return messages[count - 1]
  }

  return {
    socket,
    messages,
    trailerFrames,
    opened,
    waitForMessage,
    close: () => {
      try {
        socket.close()
      } catch {}
    },
  }
}

// ---------- 浏览器场景辅助 ----------
const getGroupNames = (page) =>
  page.evaluateJson(
    `JSON.stringify([...document.querySelectorAll('[data-group-name]')].map((el) => el.dataset.groupName))`,
  )

const expandGroup = async (page, groupName) => {
  const selector = `[data-group-name=${JSON.stringify(groupName)}]`
  if (values.mobile) {
    const closed = await page.evaluate(`(() => {
      const panel = document.querySelector('.panel-reveal-panel')
      if (!panel || panel.closest(${JSON.stringify(selector)})) return false
      panel.click()
      return true
    })()`)
    if (closed) {
      assert.notEqual(
        await waitFor(() => page.evaluate("!document.querySelector('.panel-reveal-panel')")),
        null,
      )
    }
  }
  const clicked = await page.evaluate(`(() => {
    const root = document.querySelector(${JSON.stringify(selector)})
    if (!root) return 'missing'
    const card = root.querySelector('.collapse-motion')
    if (!card && ${values.mobile}) {
      if (!root.querySelector('.panel-reveal-panel')) root.click()
      return 'panel'
    }
    if (card?.classList.contains('collapse-motion-open')) return 'already'
    root.querySelector('.collapse-motion-header')?.click()
    return 'clicked'
  })()`)

  if (clicked === 'missing') return false

  return (
    (await waitFor(
      async () =>
        await page.evaluate(`(() => {
          const root = document.querySelector(${JSON.stringify(selector)})
          if (!root) return false
          const card = root.querySelector('.collapse-motion')
          if (!card?.classList.contains('collapse-motion-open') && !root.querySelector('.panel-reveal-panel:not(.panel-reveal-moving)')) return false
          return !!root.querySelector('.proxies-scrollable-parent [data-index] > div')
        })()`),
      { timeout: 8000, interval: 120 },
    )) !== null
  )
}

const activeNodeInGroup = (page, groupName) =>
  page.evaluate(`(() => {
    const root = document.querySelector('[data-group-name=${JSON.stringify(groupName)}]')
    const card = root?.querySelector('.proxy-active-card')
    return card ? (card.innerText || '').split('\\n')[0].trim() : ''
  })()`)

const waitGroupVisible = (page, groupName) =>
  waitFor(async () => (await getGroupNames(page)).includes(groupName), {
    timeout: 20000,
    interval: 150,
  })

const switchBackendViaUi = async (page, fromLabel, toLabel) => {
  if (values.mobile) {
    const opened = await page.evaluate(`(() => {
      const trigger = [...document.querySelectorAll('button[aria-label]')].find(el =>
        el.getBoundingClientRect().width > 0 && el.innerText.includes(${JSON.stringify(fromLabel)}))
      if (!trigger) return false
      trigger.click()
      return true
    })()`)
    assert.equal(opened, true, '无法打开手机节点页快捷切换面板')
  } else {
    await page.evaluate(`location.hash = '#/settings?section=backendSettings'`)
    const ready = await waitFor(
      async () =>
        await page.evaluate(
          `!!document.querySelector('[data-setting-key="backendSettings.backendSwitch"]')`,
        ),
      { timeout: 15000, interval: 100 },
    )
    assert.notEqual(ready, null, '设置页未渲染后端切换项')

    const opened = await page.evaluate(`(() => {
    const item = document.querySelector('[data-setting-key="backendSettings.backendSwitch"]')
    const trigger = item?.querySelector('button')
    if (!trigger) return false
    trigger.click()
    return true
  })()`)
    assert.equal(opened, true, '无法打开后端切换面板')
  }

  const targetReady = await waitFor(
    async () =>
      await page.evaluate(`(() => {
        const buttons = [...document.querySelectorAll('#app-content button')]
        return buttons.some((button) =>
          (button.innerText || button.textContent || '').includes(${JSON.stringify(toLabel)}),
        )
      })()`),
    { timeout: 5000, interval: 100 },
  )
  if (targetReady === null) {
    const candidates = await page.evaluateJson(`JSON.stringify(
      [...document.querySelectorAll('#app-content button')]
        .map((button) => (button.innerText || button.textContent || '').trim())
        .filter(Boolean)
        .slice(0, 8)
    )`)
    throw new Error(
      `后端切换面板未出现目标 ${toLabel}（当前 ${fromLabel}，按钮=${JSON.stringify(candidates)}）`,
    )
  }

  const clicked = await page.evaluate(`(() => {
    const buttons = [...document.querySelectorAll('#app-content button')]
    const target = buttons.find((button) =>
      (button.innerText || button.textContent || '').includes(${JSON.stringify(toLabel)}),
    )
    if (!target) return false
    target.click()
    return true
  })()`)
  assert.equal(clicked, true, '无法点击目标后端')

  await page.evaluate(`location.hash = '#/proxies'`)
  await sleep(200)
}

const waitForActiveSubscriptions = (mock, method, expected, timeout = 10000) =>
  waitFor(() => mock.activeSubscriptions(method) === expected, { timeout, interval: 100 })

const waitForMessageWithTimeout = (wsClient, count, timeoutMs) =>
  wsClient.waitForMessage(count, timeoutMs)

const waitForValue = async (probe, options) => {
  let result = null
  const elapsed = await waitFor(async () => {
    result = await probe()
    return Boolean(result)
  }, options)
  return elapsed === null ? null : result
}

const openJsonWebSocket = (url, timeout = 5000) => {
  const socket = new WebSocket(url)
  const messages = []
  const waiters = []
  const notify = () => {
    while (waiters.length && messages.length) waiters.shift()()
  }

  socket.onmessage = (event) => {
    try {
      messages.push(JSON.parse(String(event.data)))
    } catch {
      messages.push(event.data)
    }
    notify()
  }

  const opened = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error('json websocket open timeout')), timeout)

    socket.onopen = () => {
      clearTimeout(timer)
      resolve()
    }
    socket.onerror = () => {
      clearTimeout(timer)
      reject(new Error('json websocket connect failed'))
    }
  })

  const waitMessage = async (count = 1, waitMs = timeout) => {
    const started = Date.now()

    while (messages.length < count) {
      const remaining = waitMs - (Date.now() - started)
      if (remaining <= 0) return null
      await new Promise((resolve) => {
        const timer = setTimeout(resolve, remaining)
        waiters.push(() => {
          clearTimeout(timer)
          resolve()
        })
      })
    }
    return messages[count - 1]
  }

  return {
    socket,
    messages,
    opened,
    waitMessage,
    close: () => {
      try {
        socket.close()
      } catch {}
    },
  }
}

const navigate = async (page, hash, waitMs = 250) => {
  await page.evaluate(`location.hash = ${JSON.stringify(hash)}`)
  await sleep(waitMs)
}

const bodyIncludes = (page, text) =>
  page.evaluate(`(document.body?.innerText || '').includes(${JSON.stringify(text)})`)

const waitForBodyIncludes = (page, text, timeout = 10000) =>
  waitFor(() => bodyIncludes(page, text), { timeout, interval: 150 })

const waitForBodyExcludes = (page, text, timeout = 10000) =>
  waitFor(async () => !(await bodyIncludes(page, text)), { timeout, interval: 150 })

// ---------- 场景 0：本地模拟协议自检（Node，含 --mock-only） ----------
const runM3MockProtocolSelfCheck = async () => {
  section('本地模拟协议自检：M3 URLTest / Status / Connections / Log / Clash API')
  const mock = await createSingboxMockServer({ authToken: 'mock-secret' })
  const clashMock = await createClashM3Mock({ version: { version: 'v1.19.0', meta: true } })

  try {
    const oldTime = mock.state.outbounds.find((item) => item.tag === 'Node-B').urlTestTime
    const groupsWs = await openRawGrpcWebSocket({
      wsUrl: mock.wsUrl,
      method: 'SubscribeGroups',
      authorization: 'Bearer mock-secret',
    })
    await groupsWs.opened
    await groupsWs.waitForMessage(1)

    const urlTestResponse = await rawGrpcWebRequest(
      mock.url,
      'URLTest',
      encodeURLTestRequest({ outboundTag: 'Node-B' }),
      { authorization: 'Bearer mock-secret' },
    )
    const urlTestRequest = mock.state.urlTestRequests.at(-1)
    const updatedOutbound = mock.state.outbounds.find((item) => item.tag === 'Node-B')
    const updatedGroupItem = mock.state.groups
      .find((group) => group.tag === 'Proxy')
      .items.find((item) => item.tag === 'Node-B')
    await waitForMessageWithTimeout(groupsWs, 2, 2000)
    const pushedGroups = decodeGroups(groupsWs.messages[1] ?? Buffer.alloc(0))
    const pushedItem = pushedGroups
      .find((group) => group.tag === 'Proxy')
      ?.items.find((item) => item.tag === 'Node-B')

    check(
      'URLTest 收到正确 outboundTag 并用新时间戳/延迟推送 Groups',
      decodeURLTestRequest(encodeURLTestRequest({ outboundTag: 'Node-B' })).outboundTag ===
        'Node-B' &&
        urlTestRequest?.outboundTag === 'Node-B' &&
        urlTestResponse.decoded.trailer['grpc-status'] === '0' &&
        updatedOutbound.urlTestDelay === 321 &&
        updatedOutbound.urlTestTime > oldTime &&
        updatedGroupItem.urlTestTime === updatedOutbound.urlTestTime &&
        pushedItem?.urlTestDelay === 321 &&
        pushedItem?.urlTestTime === updatedOutbound.urlTestTime,
      `tag=${urlTestRequest?.outboundTag} old=${oldTime} new=${updatedOutbound.urlTestTime} delay=${updatedOutbound.urlTestDelay}`,
    )
    groupsWs.close()

    const unknownTagResponse = await rawGrpcWebRequest(
      mock.url,
      'URLTest',
      encodeURLTestRequest({ outboundTag: 'MissingTag' }),
      { authorization: 'Bearer mock-secret' },
    )
    check(
      'URLTest 未知 tag 返回错误而不是伪造结果',
      unknownTagResponse.headers.get('grpc-status') === '5' &&
        mock.state.urlTestRequests.at(-1)?.result === 'not_found',
      `grpc-status=${unknownTagResponse.headers.get('grpc-status')}`,
    )

    const statusWs = await openRawGrpcWebSocket({
      wsUrl: mock.wsUrl,
      method: 'SubscribeStatus',
      authorization: 'Bearer mock-secret',
    })
    await statusWs.opened
    const statusFirstRaw = await statusWs.waitForMessage(1)
    const statusFirst = statusFirstRaw ? decodeStatus(statusFirstRaw) : null
    mock.pushStatus({
      uplink: 2222,
      downlink: 3333,
      uplinkTotal: 14000,
      downlinkTotal: 28000,
      memory: 200000000,
      goroutines: 14,
    })
    await statusWs.waitForMessage(2)
    const statusSecond = decodeStatus(statusWs.messages[1] ?? Buffer.alloc(0))
    check(
      'SubscribeStatus 初始与增量更新帧可解码',
      statusFirst?.trafficAvailable === true &&
        statusFirst.downlink === 3400 &&
        statusSecond.uplink === 2222 &&
        statusSecond.downlink === 3333 &&
        statusSecond.uplinkTotal === 14000 &&
        statusSecond.downlinkTotal === 28000 &&
        statusSecond.memory === 200000000 &&
        statusSecond.goroutines === 14,
      `first=${statusFirst?.downlink}/${statusFirst?.uplink} second=${statusSecond.downlink}/${statusSecond.uplink}`,
    )
    statusWs.close()

    const connectionsWs = await openRawGrpcWebSocket({
      wsUrl: mock.wsUrl,
      method: 'SubscribeConnections',
      authorization: 'Bearer mock-secret',
    })
    await connectionsWs.opened
    await connectionsWs.waitForMessage(1)
    const initialConnections = decodeConnectionEvents(connectionsWs.messages[0] ?? Buffer.alloc(0))
    mock.pushConnectionDelta('conn-1', { uplinkDelta: 500, downlinkDelta: 700 })
    await connectionsWs.waitForMessage(2)
    const deltaMessage = decodeConnectionEvents(connectionsWs.messages[1] ?? Buffer.alloc(0))
    const deltaEvent = deltaMessage.events[0]
    const conn1 = mock.state.connections.find((item) => item.id === 'conn-1')

    mock.resetConnections()
    await connectionsWs.waitForMessage(3)
    const resetMessage = decodeConnectionEvents(connectionsWs.messages[2] ?? Buffer.alloc(0))
    const conn3 = {
      ...createClashConnections()[0],
      id: 'conn-3',
      domain: 'new.example',
      destination: '10.9.9.9:443',
      rule: 'domain:new.example',
      chainList: ['Proxy', 'Node-B'],
      outbound: 'Node-B',
    }

    mock.pushConnectionNew(conn3)
    await connectionsWs.waitForMessage(4)
    const afterResetMessage = decodeConnectionEvents(connectionsWs.messages[3] ?? Buffer.alloc(0))

    const closeResponse = await rawGrpcWebRequest(
      mock.url,
      'CloseConnection',
      encodeCloseConnectionRequest({ id: 'conn-3' }),
      { authorization: 'Bearer mock-secret' },
    )
    await connectionsWs.waitForMessage(5)
    const closedMessage = decodeConnectionEvents(connectionsWs.messages[4] ?? Buffer.alloc(0))
    const closedEvent = closedMessage.events[0]

    check(
      'SubscribeConnections 初始快照、增量 delta、reset 与 CloseConnection 推送',
      initialConnections.events.length === 2 &&
        initialConnections.events[0].type === 0 &&
        initialConnections.events[0].connection.rule === 'domain_suffix:example.com' &&
        deltaEvent?.type === 1 &&
        deltaEvent.id === 'conn-1' &&
        deltaEvent.uplinkDelta === 500 &&
        deltaEvent.downlinkDelta === 700 &&
        conn1?.uplinkTotal === 10500 &&
        conn1?.downlinkTotal === 20700 &&
        resetMessage.reset === true &&
        resetMessage.events.length === 0 &&
        afterResetMessage.events.length === 1 &&
        afterResetMessage.events[0].id === 'conn-3' &&
        decodeCloseConnectionRequest(encodeCloseConnectionRequest({ id: 'conn-3' })).id ===
          'conn-3' &&
        closeResponse.decoded.trailer['grpc-status'] === '0' &&
        mock.state.closeRequests.at(-1)?.id === 'conn-3' &&
        closedEvent?.type === 2 &&
        closedEvent.id === 'conn-3' &&
        closedEvent.connection?.closedAt > 0 &&
        mock.state.connections.length === 0,
      `initial=${initialConnections.events.length} initialRule=${initialConnections.events[0]?.connection?.rule} delta=${deltaEvent?.type}:${deltaEvent?.id}:${deltaEvent?.uplinkDelta}/${deltaEvent?.downlinkDelta} conn1=${conn1?.uplinkTotal}/${conn1?.downlinkTotal} reset=${resetMessage.reset}/${resetMessage.events.length} after=${afterResetMessage.events.length}/${afterResetMessage.events[0]?.id} closeStatus=${closeResponse.decoded.trailer['grpc-status']} closeReq=${mock.state.closeRequests.at(-1)?.id}:${mock.state.closeRequests.at(-1)?.result} closed=${closedEvent?.type}:${closedEvent?.id}:${closedEvent?.connection?.closedAt} active=${mock.state.connections.length}`,
    )
    connectionsWs.close()

    const logsWs = await openRawGrpcWebSocket({
      wsUrl: mock.wsUrl,
      method: 'SubscribeLog',
      authorization: 'Bearer mock-secret',
    })
    await logsWs.opened
    await waitFor(() => mock.activeSubscriptions('SubscribeLog') === 1, {
      timeout: 2000,
      interval: 50,
    })
    mock.pushLogs({
      messages: [
        { level: 4, message: 'M3-INFO-1' },
        { level: 2, message: 'M3-ERROR-1' },
      ],
    })
    const logBatch = decodeLog((await logsWs.waitForMessage(1)) ?? Buffer.alloc(0))
    mock.pushLogs({
      messages: [{ level: 4, message: 'M3-RESET-INFO' }],
      reset: true,
    })
    const logReset = decodeLog((await logsWs.waitForMessage(2)) ?? Buffer.alloc(0))
    check(
      'SubscribeLog 批量消息与 reset 标记可解码',
      logBatch.messages.length === 2 &&
        logBatch.messages[0].level === 4 &&
        logBatch.messages[0].message === 'M3-INFO-1' &&
        logBatch.messages[1].level === 2 &&
        logReset.reset === true &&
        logReset.messages[0].message === 'M3-RESET-INFO',
      `batch=${logBatch.messages.length} reset=${logReset.reset}`,
    )
    logsWs.close()

    // Clash API 模拟自检
    const versionRes = await fetch(`${clashMock.url}/version`)
    const versionJson = await versionRes.json()
    const rulesRes = await fetch(`${clashMock.url}/rules`)
    const rulesJson = await rulesRes.json()
    const delayRes = await fetch(
      `${clashMock.url}/proxies/Node-A/delay?url=${encodeURIComponent('https://example.test')}&timeout=1500`,
    )
    const delayJson = await delayRes.json()
    const clashWs = openJsonWebSocket(`${clashMock.wsUrl}/connections?token=mock-secret`)
    await clashWs.opened
    const initialSnapshot = await clashWs.waitMessage(1)
    const deleteResponse = await fetch(`${clashMock.url}/connections/clash-conn-1`, {
      method: 'DELETE',
    })
    const afterCloseSnapshot = await clashWs.waitMessage(2)
    clashWs.close()
    check(
      'Clash M3 模拟：version/rules/delay/WS connections/DELETE 单连接',
      versionJson.version === 'v1.19.0' &&
        versionJson.meta === true &&
        Array.isArray(rulesJson.rules) &&
        rulesJson.rules.length === 2 &&
        delayJson.delay === 123 &&
        clashMock.state.delayRequests[0]?.query?.url === 'https://example.test' &&
        clashMock.state.delayRequests[0]?.query?.timeout === '1500' &&
        initialSnapshot.connections.length === 2 &&
        deleteResponse.ok &&
        afterCloseSnapshot.connections.length === 1 &&
        clashMock.state.closeRequests[0]?.id === 'clash-conn-1',
      `rules=${rulesJson.rules?.length} initial=${initialSnapshot.connections?.length} after=${afterCloseSnapshot.connections?.length}`,
    )
  } finally {
    await Promise.all([mock.close(), clashMock.close()])
  }
}

const clickConnectionClose = async (page, hostToken) => {
  return await page.evaluate(`(() => {
    const tables = [...document.querySelectorAll('tr')].filter((row) =>
      (row.innerText || '').includes(${JSON.stringify(hostToken)}),
    )
    if (tables.length) {
      const button = tables[0].querySelector('button')
      if (!button) return 'missing-button'
      button.click()
      return 'clicked-table'
    }
    const cards = [...document.querySelectorAll('button')].filter((button) => {
      let node = button.parentElement
      for (let depth = 0; depth < 6 && node; depth += 1, node = node.parentElement) {
        const text = node.innerText || ''
        if (text.includes(${JSON.stringify(hostToken)})) {
          if (text.length < 700) return true
          break
        }
        if (node === document.body) break
      }
      return false
    })
    if (!cards.length) return 'missing-card-button'
    cards[0].click()
    return 'clicked-card'
  })()`)
}

// These two cards are present on mobile too, even when the sidebar is hidden.
const waitForSpeeds = async (page, upload, download) =>
  (await waitFor(
    () =>
      page.evaluate(`(() => {
    const cards = [...document.querySelectorAll('.charts-card-grid > div')].slice(0, 2)
    return ${JSON.stringify([upload, download])}.every((expected, index) => {
      const card = cards[index]
      if (!card?.getBoundingClientRect().width) return false
      const value = card.querySelector('.tabular-nums')
      const unavailable = card.dataset.trafficUnavailable === 'true'
      return expected === null ? unavailable && !value :
        !unavailable && value?.getBoundingClientRect().width > 0 && value.innerText.trim() === expected
    })
  })()`),
    { timeout: 5000 },
  )) !== null

const errorCount = (page) =>
  page.evaluate(`document.querySelectorAll('[data-toast-type="error"]').length`)

const checkCloseFailure = async (page, mock, host, id) => {
  const before = await errorCount(page)
  mock.state.control.closeConnectionMode = 'failure'
  try {
    await clickConnectionClose(page, host)
    const failed = await waitFor(
      async () =>
        mock.state.closeRequests.some((item) => item.id === id && item.result === 'failure') &&
        (await errorCount(page)) > before,
      { timeout: 4000 },
    )
    check(
      `${host} 关闭失败时提示错误并保留连接`,
      failed !== null &&
        mock.state.connections.some((item) => item.id === id) &&
        (await bodyIncludes(page, host)),
    )
  } finally {
    mock.state.control.closeConnectionMode = 'confirm'
  }
}

const readNativeProxies = (page, tag) =>
  page.evaluateJson(`import('/src/assembly/proxies/state.ts').then((m) => {
    const node = m.proxyMap.value[${JSON.stringify(tag)}]
    const last = node?.history?.[node.history.length - 1]
    return JSON.stringify({ delay: last?.delay ?? 0, time: last?.time ?? '', keys: Object.keys(m.proxyMap.value) })
  })`)

const readNativeOverview = (page) =>
  page.evaluateJson(`Promise.all([
    import('/src/assembly/overview.ts'),
    import('/src/assembly/connections.ts'),
  ]).then(([overview, connections]) => JSON.stringify({
    downloadSpeed: overview.downloadSpeed.value,
    uploadSpeed: overview.uploadSpeed.value,
    downloadTotal: connections.downloadTotal.value,
    uploadTotal: connections.uploadTotal.value,
    memory: overview.memory.value,
    trafficAvailable: overview.trafficAvailable.value,
    active: connections.activeConnections.value.map((item) => ({
      id: item.id,
      uplinkTotal: Number(item.uplinkTotal ?? 0),
      downlinkTotal: Number(item.downlinkTotal ?? 0),
      downloadSpeed: Number(item.downloadSpeed ?? 0),
      uploadSpeed: Number(item.uploadSpeed ?? 0),
    })),
    closed: connections.closedConnections.value.map((item) => item.id),
  }))`)

const toggleConnectionsPause = async (page) => {
  assert.equal(
    await page.evaluate(`(() => {
      const pause = document.querySelector('button.btn-sm path[d^="M15.75 5.25v13.5"], button.btn-sm path[d^="M5.25 5.653"]')?.closest('button')
      if (!pause) return false
      pause.click()
      return true
    })()`),
    true,
    '未找到连接暂停按钮',
  )
}

const connectionRows = (page, host) =>
  page.evaluateJson(`JSON.stringify([...document.querySelectorAll('tbody tr')]
    .filter(row => row.innerText.includes(${JSON.stringify(host)}))
    .map(row => row.innerText))`)

const waitConnectionSpeed = async (page, host, speed, timeout = 4000) =>
  (await waitFor(
    () =>
      page.evaluate(`(() => {
      const row = [...document.querySelectorAll('tbody tr')]
        .find(row => row.innerText.includes(${JSON.stringify(host)}))
      return [...(row?.cells ?? [])].find(cell => cell.textContent.trim().endsWith('/s'))
        ?.textContent.trim() === ${JSON.stringify(speed)}
    })()`),
    { timeout },
  )) !== null

const selectConnectionTab = (page, tab) =>
  page.evaluate(`document.querySelector('[data-value="${tab}"]').click()`)

const streamBackend = (uuid, mock, type) => ({
  uuid,
  type,
  protocol: 'http',
  host: '127.0.0.1',
  port: String(mock.port),
  secondaryPath: '',
  password: type === 'clash' ? 'clash-secret' : 'test-secret',
  label: uuid,
})

const openStreamSpeedPage = ({ appUrl, browser }, backends) =>
  openAppPage({
    appUrl,
    browser,
    hash: '#/connections',
    seedEntries: {
      'setup/api-list': JSON.stringify(backends),
      'setup/active-uuid': backends[0].uuid,
      'config/auto-ip-check': 'false',
      'config/check-upgrade-core': 'false',
      'config/connection-display-style': 'table',
      'config/two-columns': 'false',
    },
  })

const finishMockStream = (mock, method, code) => {
  const sub = [...mock.state.subscriptions.values()].find(
    (item) => item.method === method && item.open,
  )
  assert.equal(sub?.transport, 'websocket')
  sub.sendFrame(encodeTrailerFrame(code, ''))
}

const checkLegacyBackendsInBeta = async ({ appUrl, browser }) => {
  const legacy = await createSingboxMockServer({ authToken: 'test-secret' })
  let page
  try {
    const endpoint = streamBackend('Legacy Clash', legacy, 'clash')
    const scenarios = [
      [
        'Clash/Mihomo/DAE',
        [
          endpoint,
          { ...endpoint, uuid: 'Mihomo', type: 'mihomo' },
          { ...endpoint, uuid: 'DAE', type: 'dae' },
        ],
      ],
      [
        '无 type',
        [
          {
            ...endpoint,
            type: undefined,
            singboxChannel: { host: endpoint.host, port: endpoint.port },
          },
        ],
      ],
      ['127.0.0.1:9090', [{ ...endpoint, port: '9090' }]],
    ]
    for (const [label, records] of scenarios) {
      const raw = JSON.stringify(records, null, 2)
      page = await openAppPage({
        appUrl,
        browser,
        hash: '#/proxies',
        seedEntries: {
          'setup/api-list': raw,
          'setup/active-uuid': endpoint.uuid,
        },
      })
      const setup = await waitFor(() => page.evaluate('location.hash.startsWith("#/setup")'), {
        timeout: 5000,
      })
      await sleep(650)
      const stored = await page.evaluateJson(`JSON.stringify({
      backends: localStorage.getItem('setup/api-list'),
      active: localStorage.getItem('setup/active-uuid'),
      defaultAttempts: window.__m2BlockedDefaultPort,
      stayedOnSetup: location.hash.startsWith('#/setup'),
      requests: performance.getEntriesByType('resource')
        .filter((entry) => new URL(entry.name).port === '${legacy.port}').length,
    })`)
      assert.equal(stored.backends, raw)
      assert.equal(stored.active, endpoint.uuid)
      check(
        `Beta 旧配置 ${label} 零探测零登录`,
        !!setup && stored.stayedOnSetup && stored.requests === 0 && stored.defaultAttempts === 0,
      )
      await page.close()
      page = undefined
    }
    page = await openAppPage({
      appUrl,
      browser,
      hash: `#/setup?type=singbox-grpc&hostname=127.0.0.1&port=${legacy.port}&secret=test-secret`,
      seedEntries: {
        'setup/api-list': JSON.stringify([endpoint]),
        'setup/active-uuid': endpoint.uuid,
      },
    })
    check('旧配置存在时仍可用显式原生地址登录', await waitForNativeSubscriptions(legacy))
  } finally {
    await page?.close()
    await legacy.close()
  }
}

const checkBetaStorageLifecycle = async ({ appUrl, browser }, edited) => {
  const mock = await createSingboxMockServer({ authToken: 'test-secret' })
  const second = await createSingboxMockServer({ authToken: 'test-secret' })
  const origin = new URL(appUrl).origin
  const native = streamBackend('Native', mock, 'singbox')
  const oldPorts = ['9090', '9091', '9092']
  const stablePath = '/__m3_stable/'
  const fixture = {
    'setup/api-list': JSON.stringify([
      ...['clash', 'mihomo', 'dae'].map((type, i) =>
        streamBackend(type, { port: oldPorts[i] }, type),
      ),
      native,
    ]),
    'setup/active-uuid': native.uuid,
    'config/language': 'en-US',
    'config/overview-card-order': OVERVIEW_CARD_ORDER_SEED,
    'config/connection-display-style': 'table',
    'config/custom-background-image': 'local-image-stable',
    'config/proxy-folder-mode-setting': 'on',
    'config/proxy-folders': JSON.stringify({
      folders: [
        { id: 'stable-folder', name: 'Stable folder', order: 0, rules: [], manualIncludes: [] },
      ],
      activeId: '__all__',
      seeded: true,
    }),
    'cache/m3-stable': '保留\r\nStable cache',
    'cache/reverse-dns-hostnames': '{"stable":{"name":"stable.invalid","ts":0}}',
    'm3-unprefixed': 'Opaque value  ',
  }

  let page
  const ev = (script) => page.evaluate(script)
  const json = (script) => page.evaluateJson('JSON.stringify(' + script + ')')
  const invoke = (fn, ...args) => ev('(' + fn.toString() + ')(...' + JSON.stringify(args) + ')')
  const until = async (predicate, message) => {
    const result = await waitFor(
      async () => {
        try {
          return await predicate()
        } catch {
          return false
        }
      },
      { timeout: 10000, interval: 100 },
    )
    assert.notEqual(result, null, message)
  }
  const click = (pattern, selector = 'button') =>
    until(
      () =>
        invoke(
          (re, sel) => {
            const button = [...document.querySelectorAll(sel)].find(
              (el) =>
                el.getClientRects().length &&
                !el.disabled &&
                new RegExp(re, 'im').test(
                  [el.textContent.trim(), el.title, el.getAttribute('aria-label')].join('\n'),
                ),
            )
            button?.click()
            return !!button
          },
          pattern,
          selector,
        ),
      'click ' + pattern,
    )
  const fill = (selector, value) =>
    until(
      () =>
        invoke(
          (sel, text) => {
            const input = document.querySelector(sel)
            if (!input) return false
            input.value = text
            input.dispatchEvent(new Event('input', { bubbles: true }))
            return true
          },
          selector,
          value,
        ),
      'fill ' + selector,
    )
  const mounted = (time = 0) =>
    until(
      () =>
        ev(
          'performance.timeOrigin > ' +
            time +
            " && !!document.querySelector('#app')?.children.length",
        ),
      'app mounted',
    )
  const go = async (hash) => {
    await invoke((hash) => {
      location.hash = hash
    }, hash)
    await until(
      () => invoke((prefix) => location.hash.startsWith(prefix), hash.split('?')[0]),
      hash,
    )
  }
  const stableStorage = () =>
    json(
      "Object.keys(localStorage).sort().filter(k => !k.startsWith('nodekeep-beta/')).map(k => [k, localStorage.getItem(k)])",
    )
  const beta = (key) => invoke((key) => localStorage.getItem('nodekeep-beta/' + key), key)
  const list = async () => JSON.parse(await beta('setup/api-list'))
  const folders = async () =>
    JSON.parse(await beta('config/proxy-folders'))?.folders.map((f) => f.name)
  const dbNames = [
    'base64',
    'connection-history',
    'zashboard-cache',
    'zashboard-geoip',
    'zashboard-earth-geoip',
  ]
  const resources = (seed = false) =>
    invoke(
      async (names, establish, stablePath) => {
        const idb = await Promise.all(
          names.map(
            (name) =>
              new Promise((resolve, reject) => {
                const open = indexedDB.open(name, 1)
                open.onupgradeneeded = () => {
                  if (establish) open.result.createObjectStore(name, { keyPath: 'key' })
                  else open.transaction.abort()
                }
                open.onerror = () => reject(open.error)
                open.onsuccess = () => {
                  const db = open.result
                  const tx = db.transaction(name, establish ? 'readwrite' : 'readonly')
                  const store = tx.objectStore(name)
                  if (establish) {
                    store.put({ key: 'sentinel', value: 'stable ' + name })
                    if (name === 'base64') {
                      store.put({
                        key: 'background-image',
                        value:
                          'data:image/svg+xml,%3Csvg%20xmlns=%22http://www.w3.org/2000/svg%22%20width=%221%22%20height=%221%22/%3E',
                      })
                    }
                    if (name === 'connection-history') {
                      store.put({
                        key: 'Native-sourceIP',
                        value: '[{"key":"stable","download":42,"upload":2,"count":1}]',
                      })
                    }
                  }
                  const read = store.getAll()
                  tx.oncomplete = () => {
                    db.close()
                    resolve([name, db.version, read.result])
                  }
                  tx.onerror = () => reject(tx.error)
                }
              }),
          ),
        )
        const cache = await caches.open('m3-stable-sentinel')
        if (establish) await cache.put('/marker', new Response('stable cache bytes'))
        const marker = await (await cache.match('/marker')).text()
        const sw = (await navigator.serviceWorker.getRegistration(stablePath))?.active?.scriptURL
        const precacheNames = (await caches.keys())
          .filter((name) => name.endsWith(stablePath))
          .sort()
        const precaches = await Promise.all(
          precacheNames.map(async (name) => [
            name,
            (await (await caches.open(name)).keys()).map((request) => request.url).sort(),
          ]),
        )
        return JSON.stringify({ idb, marker, sw, precaches })
      },
      dbNames,
      seed,
      stablePath,
    )
  const dashboard = () => click('^Dashboard settings$')
  const dialog = '.modal-open[role=dialog] '
  const stableSW = () =>
    invoke(
      (path) =>
        navigator.serviceWorker.getRegistration(path).then((r) => r?.active?.state === 'activated'),
      stablePath,
    )

  try {
    page = await browser.newPage()
    await page.call('Page.addScriptToEvaluateOnNewDocument', { source: networkGuardSource() })
    await page.call('Page.addScriptToEvaluateOnNewDocument', {
      source:
        '(' +
        ((ports) => {
          const matchMedia = window.matchMedia.bind(window)
          window.matchMedia = (query) =>
            query === '(display-mode: standalone)' ? { matches: true } : matchMedia(query)
          const track = (input) => {
            const url = new URL(input?.url ?? input, location.href)
            if (url.hostname !== '127.0.0.1' || !ports.includes(url.port)) return false
            sessionStorage.setItem('m3-old-probe', url.href)
            return true
          }
          const fetch = window.fetch
          window.fetch = (input, init) =>
            track(input) ? Promise.reject(new Error('blocked old port')) : fetch(input, init)
          const open = XMLHttpRequest.prototype.open
          XMLHttpRequest.prototype.open = function (method, url, ...args) {
            if (track(url)) throw new Error('blocked old port')
            return open.call(this, method, url, ...args)
          }
          window.confirm = (message) => {
            sessionStorage.setItem('m3-confirm', message)
            return true
          }
          const unregister = ServiceWorkerRegistration.prototype.unregister
          ServiceWorkerRegistration.prototype.unregister = function () {
            sessionStorage.setItem('m3-unregistered', this.active?.scriptURL ?? this.scope)
            return unregister.call(this)
          }
        }).toString() +
        ')(' +
        JSON.stringify(oldPorts) +
        ')',
    })
    await page.goto(origin + '/__m3_storage_seed.html')
    await until(() => ev("document.title === 'M3 storage fixture'"), 'seed page')
    await invoke((entries) => {
      localStorage.clear()
      sessionStorage.clear()
      for (const [key, value] of Object.entries(entries)) localStorage.setItem(key, value)
    }, fixture)

    if (STABLE_DIST) {
      await ev("navigator.serviceWorker.register('/__m3_stable/sw.js').then(() => true)")
      await until(stableSW, 'stable SW active')
    }
    const stable = await stableStorage()
    const stableResources = await resources(true)
    console.log(
      '正式版挂载 Beta 前基线 ' +
        JSON.stringify({ edited, stable, stableResources: JSON.parse(stableResources) }),
    )
    const assertStable = async () => {
      assert.deepEqual(await stableStorage(), stable, '正式版 localStorage 字节')
      assert.equal(await resources(), stableResources, '正式版 IDB、缓存、SW')
      assert.equal(await ev("sessionStorage.getItem('m3-old-probe')"), null, '旧地址探测')
    }

    await page.goto(appUrl + '/#/proxies')
    await mounted()
    assert.equal(await ev('location.hash'), '#/proxies')
    assert.equal(await waitForNativeSubscriptions(mock), true)
    await until(
      () => ev("document.querySelector('#app-content')?.classList.contains('custom-background')"),
      '继承背景实际显示',
    )
    await assertStable()
    assert.equal(await beta('setup/api-list'), null)
    assert.equal(await beta('setup/active-uuid'), null)
    if (SOURCE_MODE) {
      const idbResult = await ev(`(async () => {
        const store = await import('/src/helper/indexeddb.ts');
        const image = await store.getBase64FromIndexedDB();
        const type = store.ConnectionHistoryType.SourceIP;
        const before = await store.getConnectionHistoryFromIndexedDB('Native', type);
        await store.saveConnectionHistoryToIndexedDB('Native', type, [{key:'beta',download:4,upload:1,count:1}]);
        const history = await store.getConnectionHistoryFromIndexedDB('Native', type);
        await store.clearConnectionHistoryFromIndexedDB();
        const cleared = await store.getConnectionHistoryFromIndexedDB('Native', type);
        return JSON.stringify({ image, before, history, cleared });
      })()`)
      const { image, before, history, cleared } = JSON.parse(idbResult)
      assert.match(image, /^data:image\/svg\+xml,/)
      assert.deepEqual(before, [])
      assert.deepEqual(history, [{ key: 'beta', download: 4, upload: 1, count: 1 }])
      assert.deepEqual(cleared, [])
      await assertStable()
      check('继承正式版背景图片，Beta 历史实际写入和清空保持正式数据', true)
      if (edited) {
        const backgroundResult = await ev(`(async () => {
          const idb = await import('/src/helper/indexeddb.ts');
          const { customBackgroundURL } = await import('/src/store/settings.ts');
          customBackgroundURL.value = 'local-image-beta';
          await Promise.resolve();
          await idb.saveBase64ToIndexedDB('beta image bytes');
          const saved = await idb.getBase64FromIndexedDB();
          await idb.deleteBase64FromIndexedDB();
          return JSON.stringify([saved, await idb.getBase64FromIndexedDB()]);
        })()`)
        assert.deepEqual(JSON.parse(backgroundResult), ['beta image bytes', null])
        await assertStable()
        check('Beta 背景图片真实写入和清空保持正式数据', true)
      }
    }

    if (edited) {
      await click('^Manage folders$')
      const newFolder = 'input[placeholder="New folder name"]'
      await fill(newFolder, 'Beta folder')
      await invoke(
        (sel) =>
          document
            .querySelector(sel)
            .dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })),
        newFolder,
      )
      await until(async () => (await folders())?.includes('Beta folder'), 'folder created')
      await until(
        () =>
          ev(
            "(() => { const row = [...document.querySelectorAll('.folder-drag-handle')].map(e => e.parentElement).find(e => e.textContent.includes('Beta folder')); row?.querySelector('button').click(); return !!row })()",
          ),
        'folder editor',
      )
      await fill('input[placeholder="Folder name"]', 'Beta renamed folder')
      await until(async () => (await folders())?.includes('Beta renamed folder'), 'folder renamed')
      await click('^Delete$', '.text-error[title="Delete"]')
      await until(async () => (await folders())?.join(',') === 'Stable folder', 'folder deleted')
      await assertStable()
      check('代理页管理器真实新增、改名、删除文件夹', true)

      await go('#/setup')
      await click('^Manage backends$')
      await click('^Add backend$', dialog + 'button')
      await fill(dialog + 'input[placeholder="9090"]', String(second.port))
      await fill(dialog + 'input[type="password"]', 'test-secret')
      await click('^Save$', dialog + 'button')
      await until(async () => (await list())?.length === 2, 'backend saved')
      const added = (await list()).find((item) => item.uuid !== native.uuid)
      assert.equal(await beta('setup/active-uuid'), added.uuid)
      const row = (text, label) =>
        until(
          () =>
            invoke(
              (name, aria) => {
                const row = [...document.querySelectorAll('.modal-open[role=dialog] .drag-handle')]
                  .map((e) => e.parentElement)
                  .find((e) => e.textContent.includes(name))
                const button = row?.querySelector('button[aria-label="' + aria + '"]')
                button?.click()
                return !!button
              },
              text,
              label,
            ),
          label + ' backend',
        )
      await go('#/setup')
      await click('^Manage backends$')
      await row(String(second.port), 'Edit backend')
      await until(
        () =>
          ev(
            "(() => {const inputs = document.querySelectorAll('.modal-open[role=dialog] input[type=text]'); if (inputs.length !== 4) return false; inputs[3].value = 'Beta edited'; inputs[3].dispatchEvent(new Event('input', {bubbles:true})); return true})()",
          ),
        'backend label',
      )
      await click('^Save$', dialog + 'button')
      await until(
        async () =>
          (await list())?.some((item) => item.uuid === added.uuid && item.label === 'Beta edited'),
        'backend edited',
      )
      await row('Native', 'Delete')
      await until(async () => (await list())?.length === 1, 'backend deleted')
      assert.equal((await list())[0].uuid, added.uuid)
      await click('^close$', dialog + 'button[aria-label="close"]')
      await assertStable()
      check('后端管理器真实增删改，活动 UUID 正确', true)

      await dashboard()
      await fill(dialog + '.join label.join-item input', origin + '/__m3_storage_import.json')
      const time = await ev('performance.timeOrigin')
      await until(
        () =>
          ev(
            "(() => {const b = document.querySelector('.modal-open[role=dialog] .join button.join-item'); b?.click(); return !!b})()",
          ),
        'import URL',
      )
      await click('^Confirm$', dialog + 'button')
      await mounted(time)
      assert.equal(await beta('config/connection-display-style'), 'card')
      assert.equal(await beta('setup/active-uuid'), added.uuid)
      await assertStable()
      check('面板设置 URL 导入并重载，仅写 Beta 配置', true)
    }

    await go('#/setup')
    const expectedList = edited ? await list() : [native]
    const expectedUuid = edited ? await beta('setup/active-uuid') : native.uuid
    const beforeReset = await ev('performance.timeOrigin')
    await dashboard()
    await click('^Reset settings$', dialog + 'button')
    await mounted(beforeReset)
    assert.match(await ev("sessionStorage.getItem('m3-confirm')"), /restore|reset/i)
    assert.equal(await beta('reset'), '1')
    assert.equal(await beta('config/connection-display-style'), null)
    assert.deepEqual(await list(), expectedList)
    assert.equal(await beta('setup/active-uuid'), expectedUuid)
    await go('#/proxies')
    const beforeReload = await ev('performance.timeOrigin')
    await page.reload()
    await mounted(beforeReload)
    assert.equal(await ev('location.hash'), '#/proxies')
    assert.deepEqual(await list(), expectedList)
    assert.equal(await beta('setup/active-uuid'), expectedUuid)
    await assertStable()
    check(
      (edited ? '主动保存' : '纯继承') + '：真实重置及重载保留后端与活动 UUID，无旧地址探测',
      true,
    )

    if (!SOURCE_MODE) {
      await until(
        () =>
          ev(
            "navigator.serviceWorker.getRegistration(location.href).then(r => r?.active?.scriptURL.endsWith('/beta/nodekeep-beta-sw.js'))",
          ),
        'beta SW active',
      )
      assert.ok(
        (await invoke(() => caches.keys())).some((name) =>
          name.startsWith('nodekeep-beta-precache'),
        ),
      )
      await go('#/settings?section=generalSettings')
      const time = await ev('performance.timeOrigin')
      await click('^(Refresh|刷新)$')
      await mounted(time)
      assert.equal(
        await ev("sessionStorage.getItem('m3-unregistered')"),
        appUrl + '/nodekeep-beta-sw.js',
      )
      await assertStable()
      check('刷新注销 Beta SW，正式版 SW、缓存及 IDB 保留', true)
      if (!edited) {
        await ev("navigator.serviceWorker.register('./foreign-sw.js').then(() => true)")
        const isForeignActive = () =>
          ev(
            "navigator.serviceWorker.getRegistration(location.href).then(r => r?.active?.scriptURL.endsWith('/beta/foreign-sw.js'))",
          )
        await until(isForeignActive, 'foreign SW in the exact beta scope')
        await ev("sessionStorage.removeItem('m3-unregistered')")
        const foreignRefresh = await ev('performance.timeOrigin')
        await click('^(Refresh|刷新)$')
        await mounted(foreignRefresh)
        await until(isForeignActive, 'foreign SW survives refresh and beta bootstrap')
        assert.equal(await ev("sessionStorage.getItem('m3-unregistered')"), null)
        await assertStable()
        check('同一 Beta scope 内无法确认归属的 SW 保留', true)
        // Remove only the synthetic worker so the second test can register the real Beta SW.
        await ev('navigator.serviceWorker.getRegistration(location.href).then(r => r.unregister())')
      }
    }
    if (STABLE_DIST) {
      await page.goto(origin + stablePath + '#/settings?section=generalSettings')
      await mounted()
      assert.notEqual(await waitForBodyIncludes(page, '3.32.5', 5000), null)
      const migrationKey = 'cache/custom-background-image-load-status'
      await until(
        () => invoke((key) => localStorage.getItem(key), migrationKey),
        '正式版背景加载缓存',
      )
      const after = await stableStorage()
      console.log('正式版自身挂载后的存储 ' + JSON.stringify({ edited, after }))
      const migration = after.find(([key]) => key === migrationKey)
      assert.match(
        JSON.parse(migration?.[1] ?? '{}')['local-image-stable']?.date ?? '',
        /^\d{4}-\d{2}-\d{2}$/,
      )
      assert.deepEqual(
        after.filter(([key]) => key !== migrationKey),
        stable,
      )
      console.log('正式版首次使用背景写入自身缓存 ' + JSON.stringify(migration))
      assert.equal(await beta('setup/active-uuid'), expectedUuid)
      assert.equal(await resources(), stableResources)
      check('同源回退至 v3.32.5，仅正式版自行写入背景图片加载缓存', true)
    }
  } finally {
    await page?.close()
    await second.close()
    await mock.close()
  }
}

const runNativeStreamSpeeds = async (target) => {
  section('原生连接与概览速率的流生命周期')
  for (const code of [7, 12, 16]) {
    const mock = await createSingboxMockServer({ authToken: 'test-secret' })
    if (values['singbox-only']) mock.state.connections[0].chainList = ['Proxy', 'Node-A', 'Proxy']
    let replacement
    let page
    try {
      const backends = [streamBackend('Stream A', mock, 'singbox')]
      if (code === 7) {
        replacement = await createSingboxMockServer({ authToken: 'test-secret' })
        replacement.state.connections[0].domain = 'native-stream-b.example'
        backends.push(streamBackend('Stream B', replacement, 'singbox'))
      }
      page = await openStreamSpeedPage(target, backends)
      assert.equal(await waitForNativeSubscriptions(mock), true)
      assert.notEqual(await waitForBodyIncludes(page, 'example.com'), null)
      mock.pushConnectionDelta('conn-1', { downlinkDelta: 51200, uplinkDelta: 12800 })
      mock.pushStatus({ downlink: 61200, uplink: 16000, trafficAvailable: true })
      assert.equal(await waitConnectionSpeed(page, 'example.com', '51.2 kB/s'), true)
      await sleep(400)
      check(
        `状态 ${code} 对照：健康静默保留连接和分组速率`,
        mock.activeSubscriptions('SubscribeConnections') === 1 &&
          (await waitConnectionSpeed(page, 'example.com', '51.2 kB/s')) &&
          (await checkProxyGroupSpeed(page, 'Proxy', '51.2 kB/s')),
      )
      if (values['singbox-only']) {
        const calls = await page.evaluate('window.aggregationCalls')
        check(
          values['wasm-load-failure']
            ? 'WASM 加载失败时使用 TypeScript'
            : '浏览器实际调用 Rust WASM 聚合',
          values['wasm-load-failure'] ? calls === 0 : calls > 0,
        )
      }

      if (code === 7) {
        await toggleConnectionsPause(page)
        finishMockStream(mock, 'SubscribeConnections', 0)
        assert.notEqual(
          await waitForActiveSubscriptions(mock, 'SubscribeConnections', 0, 750),
          null,
        )
        const frozen = await waitConnectionSpeed(page, 'example.com', '51.2 kB/s', 300)
        await toggleConnectionsPause(page)
        const cleared = await waitConnectionSpeed(page, 'example.com', '0 B/s', 650)
        check('正常结束后暂停仍冻结，恢复显示零速率并保留连接行', frozen && cleared)
        await navigate(page, '#/overview')
        check('连接流关闭时概览继续使用健康状态流', await waitForSpeeds(page, '16', '61.2'))
        assert.notEqual(
          await waitForActiveSubscriptions(mock, 'SubscribeConnections', 1, 6000),
          null,
        )
        await navigate(page, '#/connections')
        check('原生重连首包保留正常零速率', await waitConnectionSpeed(page, 'example.com', '0 B/s'))
        mock.pushConnectionDelta('conn-1', { downlinkDelta: 51200 })
        assert.equal(await waitConnectionSpeed(page, 'example.com', '51.2 kB/s'), true)
      }

      const connectionAttempts = mock.subscriptionTotal('SubscribeConnections')
      const statusAttempts = mock.subscriptionTotal('SubscribeStatus')
      finishMockStream(mock, 'SubscribeStatus', code)
      await navigate(page, '#/overview')
      check(`致命状态 ${code} 归零概览上下行`, await waitForSpeeds(page, '0', '0'))
      await navigate(page, '#/connections')
      check(
        `致命状态 ${code} 的状态流关闭不覆盖健康连接速率`,
        await waitConnectionSpeed(page, 'example.com', '51.2 kB/s'),
      )
      finishMockStream(mock, 'SubscribeConnections', code)
      check(
        `致命状态 ${code} 归零连接和分组速率并保留连接行`,
        (await waitConnectionSpeed(page, 'example.com', '0 B/s')) &&
          (await checkProxyGroupSpeed(page, 'Proxy', '0 B/s')),
      )
      await sleep(1100)
      check(
        `致命状态 ${code} 后两路流停止重连`,
        mock.activeSubscriptions('SubscribeConnections') === 0 &&
          mock.activeSubscriptions('SubscribeStatus') === 0 &&
          mock.subscriptionTotal('SubscribeConnections') === connectionAttempts &&
          mock.subscriptionTotal('SubscribeStatus') === statusAttempts,
      )
      if (replacement) {
        await navigate(page, '#/proxies')
        await switchBackendViaUi(page, 'Stream A', 'Stream B')
        assert.equal(await waitForNativeSubscriptions(replacement), true)
        await navigate(page, '#/connections')
        const host = 'native-stream-b.example'
        assert.notEqual(await waitForBodyIncludes(page, host), null)
        replacement.pushConnectionDelta('conn-1', { downlinkDelta: 40000 })
        check('原生切换后新连接速率独立更新', await waitConnectionSpeed(page, host, '40 kB/s'))
        await navigate(page, '#/overview')
        replacement.pushStatus({ downlink: 61200, uplink: 16000, trafficAvailable: true })
        assert.equal(await waitForSpeeds(page, '16', '61.2'), true)
        await replacement.close()
        replacement = undefined
        await sleep(2500)
        const overviewZero = await waitForSpeeds(page, '0', '0')
        await navigate(page, '#/connections')
        check(
          '原生宕机持续重连期间连接、分组与概览均归零',
          overviewZero &&
            (await waitConnectionSpeed(page, host, '0 B/s')) &&
            (await checkProxyGroupSpeed(page, 'Proxy', '0 B/s')),
        )
      }
    } finally {
      await page?.close()
      await mock.close()
      await replacement?.close()
    }
  }
}

const runClashStreamSpeeds = async (target) => {
  section('Clash 断流、重连首包、切换隔离及宕机')
  const a = await createClashM3Mock()
  const b = await createClashM3Mock()
  let page
  let bClosed = false
  try {
    b.state.connections[0].metadata.host = 'stream-b.example'
    b.state.connections[0].rulePayload = 'stream-b.example'
    page = await openStreamSpeedPage(target, [
      streamBackend('Stream A', a, 'clash'),
      streamBackend('Stream B', b, 'clash'),
    ])
    assert.notEqual(await waitForBodyIncludes(page, 'clash2.example'), null)
    const [first, second] = a.state.connections
    const gone = {
      ...second,
      id: 'clash-conn-gone',
      metadata: { ...second.metadata, host: 'gone-stream.example' },
      rulePayload: 'gone-stream.example',
    }
    const update = (download, others = []) =>
      a.pushConnectionsSnapshot({ connections: [{ ...first, download }, ...others] })
    const speed = (value, timeout) => waitConnectionSpeed(page, 'clash.example', value, timeout)
    const historyCounts = () =>
      page.evaluateJson(`import('/src/store/conn-history.ts').then((history) => {
        document.dispatchEvent(new Event('visibilitychange'))
        const rows = history.aggregatedDataMap.value.destination
        return JSON.stringify(['clash2.example', 'gone-stream.example', 'clash.example']
          .map(host => rows.find(row => row.key === host)?.count ?? 0))
      })`)
    update(first.download + 51200, [gone])
    assert.equal(await speed('51.2 kB/s'), true)
    await sleep(400)
    check(
      'Clash 健康静默保留连接和分组速率',
      (await speed('51.2 kB/s')) && (await checkProxyGroupSpeed(page, 'ClashGroup', '51.2 kB/s')),
    )

    if (SOURCE_MODE) {
      assert.notEqual(
        await waitFor(async () => (await historyCounts())[0] === 1, { timeout: 4000 }),
        null,
      )
    }
    a.state.connections = [{ ...a.state.connections[0], download: first.download + 201200 }]
    assert.equal(a.dropWs('connections'), 1)
    check('Clash 连接流退避期保留连接行并归零', await speed('0 B/s', 750))
    assert.notEqual(await waitFor(() => a.activeWsConnections('connections') === 1), null)
    check(
      'Clash 重连首包忽略断线累计并归零分组',
      (await speed('0 B/s')) && (await checkProxyGroupSpeed(page, 'ClashGroup', '0 B/s')),
    )
    await selectConnectionTab(page, 'allConnections')
    const historyVisible = await waitForBodyIncludes(page, 'gone-stream.example', 4000)
    const previousRows = await connectionRows(page, 'clash2.example')
    const goneRows = await connectionRows(page, 'gone-stream.example')
    check(
      'Clash 重连首包未新增或重复关闭历史',
      historyVisible !== null && previousRows.length === 1 && goneRows.length === 1,
      `prior=${previousRows.length} gone=${goneRows.length}`,
    )
    if (SOURCE_MODE) {
      check(
        'Clash 聚合历史仅记真实消失连接一次',
        (await waitFor(async () => (await historyCounts()).join(',') === '1,1,0', {
          timeout: 4000,
        })) !== null,
      )
    }
    await selectConnectionTab(page, 'activeConnections')
    update(first.download + 201200 + 8888)
    check('Clash 后续快照从首包基准正常差分', await speed('8.89 kB/s'))

    await navigate(page, '#/overview')
    a.pushTraffic({ down: 61200, up: 16000 })
    assert.equal(await waitForSpeeds(page, '16', '61.2'), true)
    assert.equal(a.dropWs('traffic'), 1)
    check('Clash 流量流独立归零概览上下行', await waitForSpeeds(page, '0', '0'))
    assert.notEqual(await waitFor(() => a.activeWsConnections('traffic') === 1), null)
    a.pushTraffic({ down: 32000, up: 8000 })
    check('Clash 流量流重连后恢复概览上下行', await waitForSpeeds(page, '8', '32'))
    await navigate(page, '#/connections')
    check('Clash 流量流关闭和恢复不覆盖健康连接速率', await speed('8.89 kB/s'))
    await navigate(page, '#/proxies')
    assert.equal(a.dropWs('connections'), 1)
    await switchBackendViaUi(page, 'Stream A', 'Stream B')
    await navigate(page, '#/connections')
    assert.notEqual(await waitForBodyIncludes(page, 'stream-b.example'), null)
    const oldConnectionAttempts = () =>
      a.state.wsConnections.filter((socket) => socket.type === 'connections').length
    const before = oldConnectionAttempts()
    const [next] = b.state.connections
    b.pushConnectionsSnapshot({ connections: [{ ...next, download: next.download + 40000 }] })
    assert.equal(await waitConnectionSpeed(page, 'stream-b.example', '40 kB/s'), true)
    await sleep(1100)
    check(
      'Clash 后端切换取消旧流重试且不覆盖新速率',
      a.activeWsConnections('connections') === 0 &&
        oldConnectionAttempts() === before &&
        (await waitConnectionSpeed(page, 'stream-b.example', '40 kB/s')) &&
        !(await bodyIncludes(page, 'clash.example')),
      `old=${a.activeWsConnections('connections')} attempts=${before}->${oldConnectionAttempts()}`,
    )
    await navigate(page, '#/overview')
    b.pushTraffic({ down: 61200, up: 16000 })
    assert.equal(await waitForSpeeds(page, '16', '61.2'), true)
    await b.close()
    bClosed = true
    await sleep(2500)
    const overviewZero = await waitForSpeeds(page, '0', '0')
    await navigate(page, '#/connections')
    check(
      'Clash 宕机持续重连期间连接、分组与概览均归零',
      overviewZero &&
        (await waitConnectionSpeed(page, 'stream-b.example', '0 B/s')) &&
        (await checkProxyGroupSpeed(page, 'ClashGroup', '0 B/s')),
    )
  } finally {
    await page?.close()
    await a.close()
    if (!bClosed) await b.close()
  }
}

const checkNativeClosedLimit = async (page, mock) => {
  const fixture = Array.from({ length: 502 }, (_, index) => {
    const id = `cap-${String(index + 1).padStart(4, '0')}`
    return { ...mock.state.connections[0], id, domain: `${id}.test` }
  })
  const active = fixture.slice(0, 501)
  const closedAt = Math.floor(Date.now() / 1000)
  const closeEvent = (connection) => ({
    type: 2,
    id: connection.id,
    connection: { ...connection, closedAt },
    closedAt,
  })
  const count = () =>
    page.evaluate(`document.querySelector('button[role="tab"][aria-selected="true"] .nav-item-count')
      ?.textContent.trim()`)
  const historyIds = () =>
    page.evaluateJson(`import('/src/assembly/connections.ts').then((m) => JSON.stringify({
      history: m.closedConnections.value.map((item) => item.id),
      batch: m.closedBatch.value.map((item) => item.id),
    }))`)

  await navigate(page, '#/connections')
  await selectConnectionTab(page, 'activeConnections')
  mock.pushConnectionEvents(
    active.map((connection) => ({ type: 0, connection })),
    { reset: true },
  )
  assert.notEqual(await waitFor(async () => (await count()) === '501'), null)
  await toggleConnectionsPause(page)
  const reversed = active.toReversed().map(closeEvent)
  mock.pushConnectionEvents(reversed)
  if (SOURCE_MODE) {
    assert.notEqual(await waitFor(async () => (await historyIds()).batch.length === 501), null)
  } else {
    await sleep(350)
  }
  const frozen = (await count()) === '501'
  const pushes = mock.state.pushCounts.SubscribeConnections
  await toggleConnectionsPause(page)
  const idleResume = await waitFor(async () => (await count()) === '0')
  const stillIdle = mock.state.pushCounts.SubscribeConnections === pushes
  await selectConnectionTab(page, 'allConnections')
  const cap = await waitFor(async () => (await count()) === '500')
  await page.evaluate(`(() => {
    const input = document.querySelector('input[placeholder$="| Regex"]')
    input.value = 'cap-(0001|0500|0501|0502)'
    input.dispatchEvent(new Event('input', { bubbles: true }))
  })()`)
  await waitFor(async () => (await count()) === '2 / 500')
  const firstRows = (await connectionRows(page, 'cap-')).join('\n')
  const first = SOURCE_MODE ? await historyIds() : null
  const expected = reversed.slice(1).map(({ id }) => id)
  check(
    '原生暂停期间 501 条逆序关闭：静默恢复保留最新 500，淘汰最早关闭的 501',
    frozen &&
      idleResume !== null &&
      stillIdle &&
      cap !== null &&
      firstRows.includes('cap-0001.test') &&
      firstRows.includes('cap-0500.test') &&
      !firstRows.includes('cap-0501.test') &&
      (!first ||
        (first.history.join() === expected.join() &&
          first.batch.join() === reversed.map(({ id }) => id).join())),
    `visible=${firstRows.match(/cap-\d{4}\.test/g)?.join(',')} history=${first?.history[0]}/${first?.history.at(-1)}`,
  )

  const next = fixture[501]
  mock.pushConnectionEvents([
    { type: 0, connection: next },
    closeEvent(next),
    reversed[0],
    reversed.at(-1),
  ])
  const nextVisible = await waitForBodyIncludes(page, next.domain, 4000)
  const nextRows = (await connectionRows(page, 'cap-')).join('\n')
  const after = SOURCE_MODE ? await historyIds() : null
  check(
    '恢复后跨批追加并重发关闭：保留新关闭与 1，淘汰 500，历史保持 500 条',
    nextVisible !== null &&
      nextRows.includes('cap-0001.test') &&
      !nextRows.includes('cap-0500.test') &&
      !nextRows.includes('cap-0501.test') &&
      (await count()) === '2 / 500' &&
      (!after ||
        (after.history.join() === [...expected.slice(1), next.id].join() &&
          after.batch.join() === next.id)),
  )
  if (SOURCE_MODE) {
    const aggregate = await waitForValue(
      async () => {
        const entries = await page.evaluateJson(`import('/src/store/conn-history.ts').then((m) =>
        JSON.stringify(m.aggregatedDataMap.value.destination.filter((item) => item.key.startsWith('cap-'))))`)
        return entries.length === fixture.length ? entries : null
      },
      { timeout: 8000, interval: 200 },
    )
    const counts = new Map(aggregate?.map(({ key, count }) => [key, count]))
    check(
      '聚合接收 502 条关闭（包括历史已淘汰项），每个连接恰好一次',
      fixture.every(({ domain }) => counts.get(domain) === 1),
      `destinations=${counts.size}`,
    )
  }
}

const checkProxyGroupSpeed = async (page, group, speed) => {
  await navigate(page, '#/proxies')
  const found = await waitFor(
    () =>
      page.evaluate(`document.querySelector(${JSON.stringify(`[data-group-name="${group}"]`)})
        ?.innerText.split('\\n').includes(${JSON.stringify(speed)})`),
    { timeout: 4000 },
  )
  await navigate(page, '#/connections')
  return found !== null
}

const readNativeLogs = (page) =>
  page.evaluateJson(`import('/src/assembly/logs.ts').then((m) =>
    JSON.stringify(m.logs.value.map((item) => ({ type: item.type, payload: item.payload, seq: item.seq }))),
  )`)

const readNativeRules = (page) =>
  page.evaluateJson(`Promise.all([
    import('/src/assembly/rules.ts'),
    import('/src/assembly/backend.ts'),
  ]).then(([rules, backend]) => JSON.stringify({
    count: rules.rules.value.length,
    canRulesPage: backend.can('rulesPage'),
    clashRulesAvailable: backend.clashRulesAvailable?.value,
  }))`)

const readNativeBackendProbe = (page) =>
  page.evaluateJson(`import('/src/assembly/backend.ts').then((m) => JSON.stringify({
    core: m.core.value,
    rulesPage: m.can('rulesPage'),
    latencyTest: m.can('latencyTest'),
    trafficStream: m.can('trafficStream'),
    connectionStream: m.can('connectionStream'),
    logStream: m.can('logStream'),
  }))`)

const waitForNativeSubscriptions = async (mock, timeout = 15000) => {
  const methods = [
    'SubscribeGroups',
    'SubscribeOutbounds',
    'SubscribeStatus',
    'SubscribeConnections',
    'SubscribeLog',
  ]
  const results = await Promise.all(
    methods.map((method) => waitForActiveSubscriptions(mock, method, 1, timeout)),
  )
  return methods.every((_, index) => results[index] !== null)
}

const runNativeM3Scenario = async ({ appUrl, browser }) => {
  section('原生 gRPC-Web：URLTest、流量、连接/关闭/增量/reset、日志、规则可见性')
  const mock = await createSingboxMockServer({ authToken: 'native-secret' })
  let page

  try {
    page = await openAppPage({
      browser,
      appUrl,
      hash: '#/proxies',
      seedEntries: {
        'setup/api-list': JSON.stringify([
          {
            uuid: 'native-m3',
            type: 'singbox',
            protocol: 'http',
            host: '127.0.0.1',
            port: String(mock.port),
            secondaryPath: '',
            password: 'native-secret',
            label: 'Native M3',
          },
        ]),
        'setup/active-uuid': 'native-m3',
        'config/two-columns': 'false',
        'config/auto-ip-check': 'false',
        'config/check-upgrade-core': 'false',
        'config/auto-upgrade-core': 'false',
        'config/connection-display-style': 'table',
        'config/log-level': 'info',
      },
    })

    assert.notEqual(await waitGroupVisible(page, 'Proxy'), null, '原生代理组未渲染')
    assert.notEqual(await waitForBodyIncludes(page, 'Proxy'), null)
    const subscribed = await waitForNativeSubscriptions(mock)
    const capabilities = SOURCE_MODE ? await readNativeBackendProbe(page) : null

    check(
      '原生会话建立 Groups/Outbounds/Status/Connections/Log 五条订阅',
      subscribed &&
        mock.state.initialSends.SubscribeStatus >= 1 &&
        mock.state.initialSends.SubscribeConnections >= 1 &&
        (!SOURCE_MODE ||
          (capabilities?.latencyTest === true &&
            capabilities?.trafficStream === true &&
            capabilities?.connectionStream === true &&
            capabilities?.logStream === true)),
      `statusInitial=${mock.state.initialSends.SubscribeStatus} connectionsInitial=${mock.state.initialSends.SubscribeConnections}`,
    )

    // --- 原生 URLTest ---
    assert.equal(await expandGroup(page, 'Proxy'), true, 'Proxy 组无法展开')
    await waitFor(async () => (await activeNodeInGroup(page, 'Proxy')) === 'Node-A', {
      timeout: 8000,
      interval: 120,
    })
    const nodeBTimeBefore = mock.state.outbounds.find((item) => item.tag === 'Node-B').urlTestTime
    const testNodeB = () =>
      page.evaluate(`(() => {
      const root = document.querySelector('[data-group-name="Proxy"]')
      const card = [...root.querySelectorAll('.proxies-scrollable-parent [data-index] > div')].find(
        (el) => (el.innerText || '').split('\\n')[0].trim() === 'Node-B',
      )
      const tag = card?.querySelector('.latency-tag')
      if (!tag) return 'missing-latency-tag'
      tag.click()
      return 'clicked-latency-tag'
    })()`)
    const errorsBefore = await errorCount(page)
    mock.state.control.urlTestMode = 'failure'
    await testNodeB()
    const failedTest = await waitFor(
      async () =>
        mock.state.urlTestRequests.some(
          (item) => item.outboundTag === 'Node-B' && item.result === 'failure',
        ) && (await errorCount(page)) > errorsBefore,
      { timeout: 4000 },
    )
    check(
      '原生 URLTest 失败时提示错误，原有测速时间不变',
      failedTest !== null &&
        mock.state.outbounds.find((item) => item.tag === 'Node-B').urlTestTime === nodeBTimeBefore,
    )
    mock.state.control.urlTestMode = 'confirm'
    const clickLatency = await testNodeB()
    const urlTestRequested = await waitFor(
      () =>
        mock.state.urlTestRequests.some(
          (item) => item.outboundTag === 'Node-B' && item.result === 'confirmed',
        ),
      { timeout: 8000, interval: 100 },
    )
    const urlTestRecord = mock.state.urlTestRequests.find(
      (item) => item.outboundTag === 'Node-B' && item.result === 'confirmed',
    )
    const nodeB = mock.state.outbounds.find((item) => item.tag === 'Node-B')

    if (SOURCE_MODE) {
      const state = await waitForValue(
        async () => {
          const current = await readNativeProxies(page, 'Node-B')
          return current.delay === 321 && current.time ? current : null
        },
        { timeout: 8000, interval: 150 },
      )
      const expectedTime = new Date(Number(nodeB.urlTestTime) * 1000).toISOString()
      check(
        '原生 URLTest 使用正确 outboundTag，新时间戳与延迟写入代理状态',
        clickLatency === 'clicked-latency-tag' &&
          urlTestRequested !== null &&
          urlTestRecord?.outboundTag === 'Node-B' &&
          nodeB.urlTestDelay === 321 &&
          nodeB.urlTestTime > nodeBTimeBefore &&
          state?.delay === 321 &&
          state?.time === expectedTime &&
          mock.state.urlTestRequests.filter((item) => item.outboundTag === 'Node-B').length >= 1,
        `click=${clickLatency} tag=${urlTestRecord?.outboundTag} newTime=${nodeB.urlTestTime} delay=${nodeB.urlTestDelay} state=${JSON.stringify(state)} expected=${new Date(Number(nodeB.urlTestTime) * 1000).toISOString()}`,
      )
    } else {
      const latencyText = await waitForValue(
        async () => {
          const text = await page.evaluate(`(() => {
            const root = document.querySelector('[data-group-name="Proxy"]')
            const card = [...root.querySelectorAll('.proxies-scrollable-parent [data-index] > div')].find(
              (el) => (el.innerText || '').split('\\n')[0].trim() === 'Node-B',
            )
            return card?.querySelector('.latency-tag')?.innerText?.trim() ?? ''
          })()`)
          return text.includes('321') ? text : null
        },
        { timeout: 8000, interval: 150 },
      )
      check(
        '原生 URLTest 使用正确 outboundTag 并更新节点延迟（新时间戳）',
        clickLatency === 'clicked-latency-tag' &&
          urlTestRequested !== null &&
          urlTestRecord?.outboundTag === 'Node-B' &&
          nodeB.urlTestDelay === 321 &&
          nodeB.urlTestTime > nodeBTimeBefore &&
          String(latencyText ?? '').includes('321'),
        `tag=${urlTestRecord?.outboundTag} newTime=${nodeB.urlTestTime} delay=${nodeB.urlTestDelay} text=${latencyText}`,
      )
    }

    // --- 原生 SubscribeStatus 流量/内存 ---
    await navigate(page, '#/overview', 400)
    if (SOURCE_MODE) {
      const initial = await waitForValue(
        async () => {
          const current = await readNativeOverview(page)
          return current.downloadSpeed === 3400 && current.uploadSpeed === 1200 ? current : null
        },
        { timeout: 8000, interval: 150 },
      )
      mock.pushStatus({
        uplink: 2200,
        downlink: 4400,
        uplinkTotal: 15000,
        downlinkTotal: 31000,
        memory: 201326592,
        goroutines: 16,
        trafficAvailable: true,
      })
      const updated = await waitForValue(
        async () => {
          const current = await readNativeOverview(page)
          return current.downloadSpeed === 4400 &&
            current.uploadSpeed === 2200 &&
            current.downloadTotal === 31000 &&
            current.uploadTotal === 15000 &&
            current.memory === 201326592
            ? current
            : null
        },
        { timeout: 8000, interval: 150 },
      )
      check(
        'SubscribeStatus 初始值与增量更新正确写入流量/内存（非累加错值）',
        initial?.downloadTotal === 27000 &&
          initial?.uploadTotal === 13000 &&
          initial?.memory === 134217728 &&
          initial?.trafficAvailable === true &&
          updated !== null &&
          updated.downloadSpeed === 4400 &&
          updated.uploadSpeed === 2200 &&
          updated.downloadTotal === 31000 &&
          updated.uploadTotal === 15000 &&
          updated.memory === 201326592,
        `initial=${initial?.downloadSpeed}/${initial?.uploadSpeed} updated=${updated?.downloadSpeed}/${updated?.uploadSpeed}`,
      )
    } else {
      mock.pushStatus({
        uplink: 2200,
        downlink: 4400,
        uplinkTotal: 15000,
        downlinkTotal: 31000,
        memory: 201326592,
        goroutines: 16,
        trafficAvailable: true,
      })
    }
    check('原生概览显示本次推送的上行和下行速率', await waitForSpeeds(page, '2.2', '4.4'))
    mock.pushStatus({ trafficAvailable: false })
    check('流量不可用时两张卡均显示不可用并隐藏旧数值', await waitForSpeeds(page, null, null))
    mock.pushStatus({ trafficAvailable: true, uplink: 97, downlink: 998 })
    check(
      '恢复后显示新速率且只建立一条状态流',
      (await waitForSpeeds(page, '97', '998')) &&
        mock.subscriptionTotal('SubscribeStatus') === 1 &&
        mock.activeSubscriptions('SubscribeStatus') === 1,
    )

    // --- 原生连接：规则可见、增量、关闭单连接、reset ---
    await navigate(page, '#/connections', 400)
    const ruleVisible = await waitForBodyIncludes(page, 'domain_suffix:example.com', 10000)
    check(
      '原生连接命中规则在连接列表中可见',
      ruleVisible !== null &&
        (await bodyIncludes(page, 'example.com')) &&
        (await bodyIncludes(page, 'api.test')),
      'rule=domain_suffix:example.com hosts=example.com,api.test',
    )

    mock.pushConnectionDelta('conn-1', { uplinkDelta: 500, downlinkDelta: 700 })
    if (SOURCE_MODE) {
      const deltaState = await waitForValue(
        async () => {
          const current = await readNativeOverview(page)
          const conn1 = current.active.find((item) => item.id === 'conn-1')
          return conn1?.uplinkTotal === 10500 && conn1?.downlinkTotal === 20700 ? current : null
        },
        { timeout: 8000, interval: 150 },
      )
      const conn1 = deltaState?.active.find((item) => item.id === 'conn-1')
      check(
        'SubscribeConnections UPDATE 无快照增量累加总量与速率',
        conn1?.uplinkTotal === 10500 &&
          conn1?.downlinkTotal === 20700 &&
          conn1?.uploadSpeed === 500 &&
          conn1?.downloadSpeed === 700,
        `totals=${conn1?.uplinkTotal}/${conn1?.downlinkTotal} speed=${conn1?.uploadSpeed}/${conn1?.downloadSpeed}`,
      )

      // NEW/CLOSED can arrive between the one-second native traffic samples.
      const groupSpeed = () =>
        page.evaluateJson(`import('/src/helper/proxy-group-traffic.ts').then((m) =>
          JSON.stringify(m.getDownloadSpeedByProxyGroup('Proxy')))`)
      const transient = { ...mock.state.connections[1], id: 'short-lived' }
      mock.pushConnectionNew(transient)
      const appeared = await waitFor(
        async () => (await readNativeOverview(page)).active.some((c) => c.id === transient.id),
        { timeout: 4000 },
      )
      const afterNew = await groupSpeed()
      mock.pushConnectionClosed(transient.id)
      const closed = await waitFor(
        async () => (await readNativeOverview(page)).closed.includes(transient.id),
        { timeout: 4000 },
      )
      const afterClose = await groupSpeed()
      check(
        '原生分组下载速度不被其他连接的建立或关闭清零',
        appeared !== null && closed !== null && afterNew === 700 && afterClose === 700,
        `new=${afterNew} closed=${afterClose}`,
      )
      mock.pushConnectionDelta('conn-1', { downlinkDelta: 0, uplinkDelta: 0 })
      const idle = await waitFor(async () => (await groupSpeed()) === 0, { timeout: 4000 })
      check('原生分组在真实零流量采样后归零', idle !== null)
    } else {
      await sleep(400)
      check(
        'SubscribeConnections 增量事件应用后连接列表仍正常（dist 黑盒）',
        await bodyIncludes(page, 'example.com'),
      )
    }

    mock.pushConnectionDelta('conn-1', { downlinkDelta: 102400 })
    const initialSpeed = await waitConnectionSpeed(page, 'example.com', '102 kB/s')
    await toggleConnectionsPause(page)
    mock.pushConnectionDelta('conn-1', { downlinkDelta: 0, uplinkDelta: 0 })
    await sleep(350)
    const frozenSpeed = await waitConnectionSpeed(page, 'example.com', '102 kB/s')
    const frozenGroup = await checkProxyGroupSpeed(page, 'Proxy', '102 kB/s')
    const zeroSamplePushes = mock.state.pushCounts.SubscribeConnections
    await toggleConnectionsPause(page)
    const resumedSpeed = await waitConnectionSpeed(page, 'example.com', '0 B/s')
    const resumedGroup = await checkProxyGroupSpeed(page, 'Proxy', '0 B/s')
    check(
      '原生零速 UPDATE：暂停时列表及分组保持 102400 B/s，静默恢复后同时归零',
      initialSpeed &&
        frozenSpeed &&
        frozenGroup &&
        resumedSpeed &&
        resumedGroup &&
        mock.state.pushCounts.SubscribeConnections === zeroSamplePushes,
      `active=${initialSpeed}/${frozenSpeed}/${resumedSpeed} group=${frozenGroup}/${resumedGroup}`,
    )

    const pausedClose = {
      ...mock.state.connections[1],
      id: 'paused-close',
      domain: 'paused-close.test',
      downlink: 2048,
    }
    mock.pushConnectionNew(pausedClose)
    const closeVisible = await waitForBodyIncludes(page, 'paused-close.test', 4000)
    await toggleConnectionsPause(page)
    mock.pushConnectionClosed(pausedClose.id)
    await sleep(350)
    const frozenClose = await bodyIncludes(page, 'paused-close.test')
    const closeGroupFrozen = await checkProxyGroupSpeed(page, 'Proxy', '2.05 kB/s')
    const closePushes = mock.state.pushCounts.SubscribeConnections
    await toggleConnectionsPause(page)
    const resumedClose = await waitForBodyExcludes(page, 'paused-close.test', 4000)
    const closeGroupCleared = await checkProxyGroupSpeed(page, 'Proxy', '0 B/s')
    await selectConnectionTab(page, 'allConnections')
    const historyVisible = await waitForBodyIncludes(page, 'paused-close.test', 4000)
    const historyBefore = await connectionRows(page, 'paused-close.test')
    const noNewPush = mock.state.pushCounts.SubscribeConnections === closePushes
    const batchBefore = SOURCE_MODE ? await readNativeOverview(page) : null
    mock.pushConnectionDelta('conn-1', { downlinkDelta: 301 })
    const nextSpeed = await waitConnectionSpeed(page, 'example.com', '301 B/s')
    const historyAfter = await connectionRows(page, 'paused-close.test')
    check(
      '原生再次暂停后关闭：恢复即移出活跃、清空分组速度，后续事件仍只有一条关闭历史',
      closeVisible !== null &&
        frozenClose &&
        closeGroupFrozen &&
        resumedClose !== null &&
        closeGroupCleared &&
        historyVisible !== null &&
        historyBefore.length === 1 &&
        nextSpeed &&
        historyAfter.length === 1 &&
        noNewPush &&
        (!SOURCE_MODE || batchBefore.closed.filter((id) => id === pausedClose.id).length === 1),
    )
    await selectConnectionTab(page, 'activeConnections')

    await checkCloseFailure(page, mock, 'example.com', 'conn-1')
    const closeClick = await clickConnectionClose(page, 'example.com')
    const closeRequested = await waitFor(
      () =>
        mock.state.closeRequests.some((item) => item.id === 'conn-1' && item.result === 'closed'),
      { timeout: 5000, interval: 100 },
    )
    const removedFromUi = await waitFor(
      async () => (await bodyIncludes(page, 'example.com')) === false,
      {
        timeout: 8000,
        interval: 150,
      },
    )
    const stillOther = await bodyIncludes(page, 'api.test')
    if (SOURCE_MODE) {
      const connState = await readNativeOverview(page)
      check(
        '原生关闭单连接调用 CloseConnection(id)，仅移除目标并保留另一连接',
        closeClick !== 'missing-button' &&
          closeClick !== 'missing-card-button' &&
          closeRequested !== null &&
          mock.state.closeRequests.at(-1)?.id === 'conn-1' &&
          removedFromUi !== null &&
          stillOther &&
          connState.active.length === 1 &&
          connState.active[0]?.id === 'conn-2' &&
          connState.closed.includes('conn-1'),
        `click=${closeClick} active=${connState.active.map((item) => item.id).join(',')} closed=${connState.closed.join(',')}`,
      )
    } else {
      check(
        '原生关闭单连接调用 CloseConnection(id)，仅移除目标并保留另一连接（dist 黑盒）',
        closeClick !== 'missing-button' &&
          closeClick !== 'missing-card-button' &&
          closeRequested !== null &&
          removedFromUi !== null &&
          stillOther,
        `click=${closeClick}`,
      )
    }

    // reset 清空活跃连接，再推新连接只显示新连接
    await toggleConnectionsPause(page)
    mock.resetConnections()
    mock.pushConnectionEvents([{ type: 1, id: 'conn-2', downlinkDelta: 999999 }], {
      updateState: false,
    })
    await sleep(350)
    const resetFrozen = await bodyIncludes(page, 'api.test')
    await toggleConnectionsPause(page)
    await waitFor(async () => (await bodyIncludes(page, 'api.test')) === false, {
      timeout: 8000,
      interval: 150,
    })
    const afterResetState = SOURCE_MODE ? await readNativeOverview(page) : null
    const conn3 = {
      ...createClashConnections()[0],
      id: 'conn-3',
      domain: 'after-reset.example',
      destination: '10.9.9.9:443',
      downlinkTotal: 9007199254740993n,
      rule: 'domain:after-reset.example',
      chainList: ['Proxy', 'Node-B'],
      outbound: 'Node-B',
      createdAt: Math.floor(Date.now() / 1000) - 5,
      closedAt: 0,
    }

    mock.pushConnectionNew(conn3)
    const afterResetRendered = await waitForBodyIncludes(page, 'after-reset.example', 8000)
    const afterResetRule = await bodyIncludes(page, 'domain:after-reset.example')
    const oldHostsGone =
      (await bodyIncludes(page, 'example.com')) === false &&
      (await bodyIncludes(page, 'api.test')) === false
    check(
      'SubscribeConnections reset 清除旧活跃连接，仅展示 reset 后新连接',
      resetFrozen &&
        afterResetRendered !== null &&
        afterResetRule &&
        oldHostsGone &&
        (!SOURCE_MODE ||
          (afterResetState?.active.length === 0 &&
            !afterResetState?.closed.includes('conn-2') &&
            (await readNativeOverview(page)).active.map((item) => item.id).join(',') === 'conn-3')),
      `sourceActiveAfterReset=${afterResetState?.active.length ?? 'n/a'}`,
    )

    await page.evaluate(`[...document.querySelectorAll('tbody tr')]
      .find(row => row.innerText.includes('after-reset.example'))?.click()`)
    const rawTab = await waitFor(
      () => page.evaluate(`!!document.querySelector('[data-value="raw"]')`),
      { timeout: 4000 },
    )
    assert.notEqual(rawTab, null, '原始连接详情页签未出现')
    await page.evaluate(`document.querySelector('[data-value="raw"]').click()`)
    check(
      '原始连接详情完整保留超过安全整数上限的计数和连接 ID',
      (await waitForBodyIncludes(page, '9007199254740993', 5000)) !== null &&
        (await bodyIncludes(page, 'conn-3')),
    )
    await page.evaluate(`document.querySelector('[data-value="raw"]').closest('[role="dialog"]')
      .querySelector('button[aria-label="close"]').click()`)

    // --- 原生无全量规则：连接规则可见但 /rules 页面不可用 ---
    await navigate(page, '#/rules', 300)
    const redirected = await waitFor(
      async () => (await page.evaluate('location.hash')).startsWith('#/proxies'),
      { timeout: 6000, interval: 120 },
    )
    const rulesState = SOURCE_MODE ? await readNativeRules(page) : null
    check(
      '原生不提供全量规则页：/rules 重定向且无规则列表',
      redirected !== null &&
        (!SOURCE_MODE || (rulesState?.count === 0 && rulesState?.canRulesPage === false)),
      SOURCE_MODE
        ? `count=${rulesState?.count} canRulesPage=${rulesState?.canRulesPage}`
        : `hash=${await page.evaluate('location.hash')}`,
    )

    // --- 原生日志：增量 + reset ---
    await navigate(page, '#/logs', 400)
    mock.pushLogs({
      messages: [
        { level: 5, message: 'M3-NATIVE-DEBUG' },
        { level: 4, message: 'M3-NATIVE-INFO-1' },
        { level: 3, message: 'M3-NATIVE-WARN-1' },
      ],
    })
    const log1Rendered = await waitForBodyIncludes(page, 'M3-NATIVE-INFO-1', 8000)
    const log2Rendered = await bodyIncludes(page, 'M3-NATIVE-WARN-1')
    mock.pushLogs({ messages: [{ level: 2, message: 'M3-NATIVE-ERROR-2' }] })
    await waitForBodyIncludes(page, 'M3-NATIVE-ERROR-2', 8000)

    if (SOURCE_MODE) {
      const logsAfterAppend = await waitForValue(
        async () => {
          const current = await readNativeLogs(page)
          return current.length === 3 ? current : null
        },
        { timeout: 8000, interval: 150 },
      )
      check(
        '原生日志批量增量追加并按级别映射',
        log1Rendered !== null &&
          log2Rendered &&
          logsAfterAppend?.some((item) => item.payload === 'M3-NATIVE-INFO-1') &&
          logsAfterAppend?.some((item) => item.payload === 'M3-NATIVE-WARN-1') &&
          logsAfterAppend?.some((item) => item.payload === 'M3-NATIVE-ERROR-2') &&
          logsAfterAppend?.find((item) => item.payload === 'M3-NATIVE-WARN-1')?.type ===
            'warning' &&
          logsAfterAppend?.find((item) => item.payload === 'M3-NATIVE-ERROR-2')?.type === 'error',
        `count=${logsAfterAppend?.length} types=${logsAfterAppend?.map((item) => item.type).join(',')}`,
      )
    } else {
      check(
        '原生日志批量增量显示（dist 黑盒）',
        log1Rendered !== null &&
          log2Rendered &&
          (await waitForBodyIncludes(page, 'M3-NATIVE-ERROR-2', 8000)) !== null,
      )
    }

    const filterLogs = (query) =>
      page.evaluate(`(() => {
      const input = [...document.querySelectorAll('input[placeholder*="Regex"]')]
        .find(el => el.offsetWidth > 0)
      if (!input) return false
      input.value = ${JSON.stringify(query)}
      input.dispatchEvent(new Event('input', { bubbles: true }))
      return true
    })()`)
    check('info 等级排除 debug 日志', !(await bodyIncludes(page, 'M3-NATIVE-DEBUG')))
    check(
      '日志筛选仅显示匹配的消息',
      (await filterLogs('M3-NATIVE-ERROR')) &&
        (await waitForBodyExcludes(page, 'M3-NATIVE-INFO-1', 4000)) !== null &&
        !(await bodyIncludes(page, 'M3-NATIVE-WARN-1')) &&
        (await bodyIncludes(page, 'M3-NATIVE-ERROR-2')),
    )
    check(
      '清除日志筛选后恢复原有消息',
      (await filterLogs('')) &&
        (await waitForBodyIncludes(page, 'M3-NATIVE-INFO-1', 4000)) !== null &&
        (await bodyIncludes(page, 'M3-NATIVE-WARN-1')),
    )
    mock.pushLogs({
      messages: [{ level: 4, message: 'M3-NATIVE-AFTER-RESET' }],
      reset: true,
    })
    const resetLogShown = await waitForBodyIncludes(page, 'M3-NATIVE-AFTER-RESET', 8000)
    const oldLogGone = await waitFor(
      async () =>
        !(await bodyIncludes(page, 'M3-NATIVE-INFO-1')) &&
        !(await bodyIncludes(page, 'M3-NATIVE-ERROR-2')),
      { timeout: 6000, interval: 150 },
    )
    if (SOURCE_MODE) {
      const logsAfterReset = await waitForValue(
        async () => {
          const current = await readNativeLogs(page)
          return current.length === 1 && current[0]?.payload === 'M3-NATIVE-AFTER-RESET'
            ? current
            : null
        },
        { timeout: 6000, interval: 150 },
      )
      check(
        '原生日志 reset 清除旧日志并只保留 reset 后消息',
        resetLogShown !== null &&
          oldLogGone !== null &&
          logsAfterReset?.length === 1 &&
          logsAfterReset[0]?.payload === 'M3-NATIVE-AFTER-RESET',
        `count=${logsAfterReset?.length}`,
      )
    } else {
      check(
        '原生日志 reset 清除旧日志并只保留 reset 后消息（dist 黑盒）',
        resetLogShown !== null && oldLogGone !== null,
      )
    }

    await checkNativeClosedLimit(page, mock)
    const external = await checkPage(page)
    check('原生 M3 场景无外部网络请求', external.length === 0, describeExternal(external))
  } finally {
    if (page) await page.close()
    await mock.close()
  }
}

const runNativeReconnectScenario = async ({ appUrl, browser }) => {
  section('原生断线重连：五路流自动重连去重与日志 reset')
  const mock = await createSingboxMockServer({ authToken: 'reconnect-secret' })
  let page

  try {
    page = await openAppPage({
      browser,
      appUrl,
      hash: '#/connections',
      seedEntries: {
        'setup/api-list': JSON.stringify([
          {
            uuid: 'native-reconnect',
            type: 'singbox',
            protocol: 'http',
            host: '127.0.0.1',
            port: String(mock.port),
            secondaryPath: '',
            password: 'reconnect-secret',
            label: 'Native Reconnect',
          },
        ]),
        'setup/active-uuid': 'native-reconnect',
        'config/auto-ip-check': 'false',
        'config/check-upgrade-core': 'false',
        'config/auto-upgrade-core': 'false',
        'config/connection-display-style': 'table',
        'config/log-level': 'info',
      },
    })

    assert.equal(await waitForNativeSubscriptions(mock), true, '原生五路订阅未建立')
    await waitForBodyIncludes(page, 'example.com', 10000)

    const methods = [
      'SubscribeGroups',
      'SubscribeOutbounds',
      'SubscribeStatus',
      'SubscribeConnections',
      'SubscribeLog',
    ]
    const totalsBefore = Object.fromEntries(
      methods.map((method) => [method, mock.subscriptionTotal(method)]),
    )

    await navigate(page, '#/logs', 400)
    mock.pushLogs({ messages: [{ level: 4, message: 'M3-BEFORE-RECONNECT' }] })
    assert.notEqual(
      await waitFor(
        async () =>
          (await bodyIncludes(page, 'M3-BEFORE-RECONNECT')) &&
          mock.state.pushCounts.SubscribeLog >= 1,
        { timeout: 8000, interval: 150 },
      ),
      null,
      '重连前日志未显示',
    )

    const dropped = mock.dropSubscriptions()
    const allClosed = await Promise.all(
      methods.map((method) => waitForActiveSubscriptions(mock, method, 0, 3000)),
    )
    const allReconnected = await Promise.all(
      methods.map((method) => waitForActiveSubscriptions(mock, method, 1, 8000)),
    )
    await sleep(900)

    const totalsAfter = Object.fromEntries(
      methods.map((method) => [method, mock.subscriptionTotal(method)]),
    )
    const stillOne = methods.every((method) => mock.activeSubscriptions(method) === 1)
    const eachReopenedOnce = methods.every(
      (method) => totalsAfter[method] === totalsBefore[method] + 1,
    )
    check(
      '五路订阅断线后各自动重连一次，无重复连接',
      dropped === 5 &&
        allClosed.every((item) => item !== null) &&
        allReconnected.every((item) => item !== null) &&
        stillOne &&
        eachReopenedOnce,
      `dropped=${dropped} totals=${JSON.stringify(totalsAfter)}`,
    )

    // 重连后初始快照不产生重复组/重复连接
    await navigate(page, '#/connections', 400)
    await waitFor(
      async () =>
        (await bodyIncludes(page, 'api.test')) && (await bodyIncludes(page, 'example.com')),
      {
        timeout: 8000,
        interval: 150,
      },
    )
    const rowCounts = await page.evaluateJson(`JSON.stringify({
      conn1: [...document.querySelectorAll('tr')].filter((row) => (row.innerText || '').includes('example.com')).length,
      conn2: [...document.querySelectorAll('tr')].filter((row) => (row.innerText || '').includes('api.test')).length,
    })`)
    await navigate(page, '#/proxies', 400)
    assert.notEqual(await waitGroupVisible(page, 'Proxy'), null, '重连后代理组未渲染')
    rowCounts.groups = (await getGroupNames(page)).filter((name) => name === 'Proxy').length
    let sourceAfterReconnect = null
    if (SOURCE_MODE) {
      sourceAfterReconnect = await readNativeOverview(page)
      const keys = (await readNativeProxies(page, 'Node-A')).keys
      rowCounts.keys = keys.length
      rowCounts.uniqueKeys = new Set(keys).size
    }
    check(
      '重连初始快照替换而非追加：代理组与连接无重复',
      rowCounts.conn1 === 1 &&
        rowCounts.conn2 === 1 &&
        rowCounts.groups === 1 &&
        (!SOURCE_MODE ||
          (sourceAfterReconnect?.active.length === 2 &&
            rowCounts.keys === rowCounts.uniqueKeys &&
            sourceAfterReconnect.active
              .map((item) => item.id)
              .sort()
              .join(',') === 'conn-1,conn-2')),
      `conn1=${rowCounts.conn1} conn2=${rowCounts.conn2} groups=${rowCounts.groups}`,
    )

    // 重连后状态流仍工作
    mock.pushStatus({
      uplink: 777,
      downlink: 888,
      uplinkTotal: 20000,
      downlinkTotal: 40000,
      trafficAvailable: true,
    })
    if (SOURCE_MODE) {
      const statusUpdated = await waitForValue(
        async () => {
          const current = await readNativeOverview(page)
          return current.downloadSpeed === 888 && current.uploadSpeed === 777 ? current : null
        },
        { timeout: 6000, interval: 150 },
      )
      check(
        '重连后 SubscribeStatus 继续更新',
        statusUpdated?.downloadSpeed === 888 &&
          statusUpdated?.uploadSpeed === 777 &&
          statusUpdated?.downloadTotal === 40000 &&
          statusUpdated?.uploadTotal === 20000,
        `speed=${statusUpdated?.downloadSpeed}/${statusUpdated?.uploadSpeed}`,
      )
    } else {
      await sleep(500)
      check(
        '重连后 SubscribeStatus 继续工作（dist 黑盒）',
        mock.state.pushCounts.SubscribeStatus >= 1,
      )
    }

    // 重连后首条日志触发 reset：旧日志清空，仅保留重连后的新日志
    await navigate(page, '#/logs', 400)
    mock.pushLogs({ messages: [{ level: 4, message: 'M3-AFTER-RECONNECT' }] })
    const afterLogShown = await waitForBodyIncludes(page, 'M3-AFTER-RECONNECT', 8000)
    const beforeLogGone = await waitForBodyExcludes(page, 'M3-BEFORE-RECONNECT', 6000)
    if (SOURCE_MODE) {
      const logsAfterReconnect = await waitForValue(
        async () => {
          const current = await readNativeLogs(page)
          return current.length === 1 && current[0]?.payload === 'M3-AFTER-RECONNECT'
            ? current
            : null
        },
        { timeout: 6000, interval: 150 },
      )
      check(
        '重连后首条日志执行 reset，旧日志不重复残留',
        afterLogShown !== null &&
          beforeLogGone !== null &&
          logsAfterReconnect?.length === 1 &&
          logsAfterReconnect[0]?.payload === 'M3-AFTER-RECONNECT',
        `count=${logsAfterReconnect?.length}`,
      )
    } else {
      check(
        '重连后首条日志执行 reset，旧日志不重复残留（dist 黑盒）',
        afterLogShown !== null && beforeLogGone !== null,
      )
    }

    const external = await checkPage(page)
    check('断线重连场景无外部网络请求', external.length === 0, describeExternal(external))
  } finally {
    if (page) await page.close()
    await mock.close()
  }
}

const makeNativeConnections = (prefix, domain, rule) => {
  const nowSec = Math.floor(Date.now() / 1000)
  const connection = {
    id: `${prefix}-conn-1`,
    inbound: 'mixed-in',
    inboundType: 'mixed',
    ipVersion: 4,
    network: 'tcp',
    source: '192.168.1.10:51000',
    destination: '93.184.216.34:443',
    domain,
    protocol: 'tls',
    user: '',
    fromOutbound: 'Proxy',
    createdAt: nowSec - 20,
    closedAt: 0,
    uplink: 0,
    downlink: 0,
    uplinkTotal: 1000,
    downlinkTotal: 2000,
    rule,
    outbound: 'Node-A',
    outboundType: 'shadowsocks',
    chainList: ['Proxy', 'Node-A'],
    processInfo: {
      processId: 100,
      userId: 0,
      userName: '',
      processPath: '/usr/bin/curl',
      packageNames: [],
    },
  }

  return [connection]
}

const runNativeSwitchIsolationScenario = async ({ appUrl, browser }) => {
  section('原生 M3 切换隔离：A → B → A 五路流/连接/日志/状态互不串扰')
  const mockA = await createSingboxMockServer({
    authToken: 'secret-a',
    groups: [
      {
        tag: 'AGroup',
        type: 'selector',
        selectable: true,
        selected: 'Node-A',
        isExpand: true,
        items: [
          { tag: 'Node-A', type: 'shadowsocks', urlTestTime: 0, urlTestDelay: 0 },
          { tag: 'Node-B', type: 'vmess', urlTestTime: 0, urlTestDelay: 0 },
        ],
      },
    ],
    outbounds: [
      { tag: 'Node-A', type: 'shadowsocks', urlTestTime: 1760000000, urlTestDelay: 55 },
      { tag: 'Node-B', type: 'vmess', urlTestTime: 1760000000, urlTestDelay: 142 },
    ],
    status: {
      uplink: 1200,
      downlink: 3400,
      uplinkTotal: 13000,
      downlinkTotal: 27000,
      trafficAvailable: true,
    },
    connections: makeNativeConnections('a', 'a.example', 'domain:a.example'),
  })
  const mockB = await createSingboxMockServer({
    authToken: 'secret-b',
    groups: [
      {
        tag: 'BGroup',
        type: 'selector',
        selectable: true,
        selected: 'Node-A',
        isExpand: true,
        items: [
          { tag: 'Node-A', type: 'shadowsocks', urlTestTime: 0, urlTestDelay: 0 },
          { tag: 'Node-B', type: 'vmess', urlTestTime: 0, urlTestDelay: 0 },
        ],
      },
    ],
    outbounds: [
      { tag: 'Node-A', type: 'shadowsocks', urlTestTime: 1760000000, urlTestDelay: 55 },
      { tag: 'Node-B', type: 'vmess', urlTestTime: 1760000000, urlTestDelay: 142 },
    ],
    status: {
      uplink: 1111,
      downlink: 7777,
      uplinkTotal: 21000,
      downlinkTotal: 42000,
      trafficAvailable: true,
    },
    connections: makeNativeConnections('a', 'b.example', 'domain:b.example').map((item) => ({
      ...item,
      chainList: ['BGroup', 'Node-A'],
      downlink: 512,
    })),
  })
  let page
  const methods = [
    'SubscribeGroups',
    'SubscribeOutbounds',
    'SubscribeStatus',
    'SubscribeConnections',
    'SubscribeLog',
  ]

  try {
    page = await openAppPage({
      browser,
      appUrl,
      hash: '#/connections',
      seedEntries: {
        'setup/api-list': JSON.stringify([
          {
            uuid: 'm3-a',
            type: 'singbox',
            protocol: 'http',
            host: '127.0.0.1',
            port: String(mockA.port),
            secondaryPath: '',
            password: 'secret-a',
            label: 'M3 Backend A',
          },
          {
            uuid: 'm3-b',
            type: 'singbox',
            protocol: 'http',
            host: '127.0.0.1',
            port: String(mockB.port),
            secondaryPath: '',
            password: 'secret-b',
            label: 'M3 Backend B',
          },
        ]),
        'setup/active-uuid': 'm3-a',
        'config/two-columns': 'false',
        'config/auto-ip-check': 'false',
        'config/check-upgrade-core': 'false',
        'config/auto-upgrade-core': 'false',
        'config/connection-display-style': 'table',
        'config/log-level': 'info',
      },
    })

    assert.equal(await waitForNativeSubscriptions(mockA), true, '后端 A 五路订阅未建立')
    const aVisible = await waitForBodyIncludes(page, 'a.example', 10000)
    assert.notEqual(aVisible, null, '后端 A 的连接未显示')
    mockA.pushLogs({ messages: [{ level: 4, message: 'M3-LOG-A-ONLY' }] })
    await navigate(page, '#/logs', 400)
    assert.notEqual(await waitForBodyIncludes(page, 'M3-LOG-A-ONLY', 8000), null, 'A 日志未显示')

    await navigate(page, '#/connections')
    const oldConnection = {
      ...mockA.state.connections[0],
      id: 'a-paused-close',
      domain: 'a-paused-close.test',
    }
    mockA.pushConnectionNew(oldConnection)
    assert.notEqual(await waitForBodyIncludes(page, oldConnection.domain, 4000), null)
    await toggleConnectionsPause(page)
    mockA.pushConnectionClosed(oldConnection.id)
    mockA.pushConnectionDelta('a-conn-1', { downlinkDelta: 9123 })
    await navigate(page, '#/proxies', 400)
    assert.notEqual(await waitGroupVisible(page, 'AGroup'), null, '切换前未显示 AGroup')
    await switchBackendViaUi(page, 'M3 Backend A', 'M3 Backend B')
    assert.equal(await waitForNativeSubscriptions(mockB), true, '后端 B 五路订阅未建立')
    const aClosed = await Promise.all(
      methods.map((method) => waitForActiveSubscriptions(mockA, method, 0, 8000)),
    )
    await sleep(800)
    const stillB = methods.every((method) => mockB.activeSubscriptions(method) === 1)
    const aTotalOne = methods.every((method) => mockA.subscriptionTotal(method) === 1)
    const bTotalOne = methods.every((method) => mockB.subscriptionTotal(method) === 1)
    check(
      '切换到 B：A 五路订阅全部关闭，B 五路各 1 条且不重复',
      aClosed.every((item) => item !== null) && stillB && aTotalOne && bTotalOne,
      `A active=${methods.map((method) => mockA.activeSubscriptions(method)).join(',')} B total=${methods.map((method) => mockB.subscriptionTotal(method)).join(',')}`,
    )

    await navigate(page, '#/connections', 400)
    const bConnVisible = await waitForBodyIncludes(page, 'b.example', 8000)
    const aConnGone = await waitForBodyExcludes(page, 'a.example', 6000)
    mockA.pushConnectionDelta('a-conn-1', { downlinkDelta: 56789 })
    const bSpeed = await waitConnectionSpeed(page, 'b.example', '512 B/s')
    const bGroupSpeed = await checkProxyGroupSpeed(page, 'BGroup', '512 B/s')
    await selectConnectionTab(page, 'allConnections')
    const oldHistoryGone = (await connectionRows(page, oldConnection.domain)).length === 0
    await selectConnectionTab(page, 'activeConnections')
    const switchedState = SOURCE_MODE ? await readNativeOverview(page) : null
    check(
      '暂停中切换后端：相同连接 ID 使用 B 的速度，旧事件及历史不串入 B',
      bSpeed &&
        bGroupSpeed &&
        oldHistoryGone &&
        (!SOURCE_MODE ||
          (switchedState.active.length === 1 &&
            switchedState.active[0].id === 'a-conn-1' &&
            switchedState.active[0].downloadSpeed === 512 &&
            switchedState.closed.length === 0)),
    )
    await navigate(page, '#/logs', 300)
    const aLogGone = await waitForBodyExcludes(page, 'M3-LOG-A-ONLY', 6000)
    mockB.pushLogs({ messages: [{ level: 4, message: 'M3-LOG-B-ONLY' }] })
    const bLogShown = await waitForBodyIncludes(page, 'M3-LOG-B-ONLY', 8000)
    check(
      '切换后连接与日志不残留 A，只显示 B 数据',
      bConnVisible !== null &&
        aConnGone !== null &&
        aLogGone !== null &&
        bLogShown !== null &&
        (await bodyIncludes(page, 'a.example')) === false &&
        (await bodyIncludes(page, 'M3-LOG-A-ONLY')) === false,
    )

    // B 上关闭单连接只写 B
    await navigate(page, '#/connections', 400)
    await waitForBodyIncludes(page, 'b.example', 8000)
    const closeB = await clickConnectionClose(page, 'b.example')
    const closeBRequested = await waitFor(
      () => mockB.state.closeRequests.some((item) => item.id === 'a-conn-1'),
      { timeout: 5000, interval: 100 },
    )
    check(
      '切换后关闭连接只写入当前后端 B，不触达 A',
      closeB !== 'missing-button' &&
        closeB !== 'missing-card-button' &&
        closeBRequested !== null &&
        mockA.state.closeRequests.length === 0,
      `BClose=${mockB.state.closeRequests.length} AClose=${mockA.state.closeRequests.length}`,
    )

    // B 的状态数据
    await navigate(page, '#/overview', 400)
    const bStatusPushesBefore = mockB.state.pushCounts.SubscribeStatus
    if (SOURCE_MODE) {
      const bStatus = await waitForValue(
        async () => {
          const current = await readNativeOverview(page)
          return current.downloadSpeed === 7777 && current.uploadSpeed === 1111 ? current : null
        },
        { timeout: 8000, interval: 150 },
      )
      check(
        '切换到 B 后仅显示 B 的 Status 流量/内存数据',
        bStatus?.downloadSpeed === 7777 &&
          bStatus?.uploadSpeed === 1111 &&
          bStatus?.downloadTotal === 42000 &&
          bStatus?.uploadTotal === 21000,
        `speed=${bStatus?.downloadSpeed}/${bStatus?.uploadSpeed}`,
      )
    }
    mockB.pushStatus({
      uplink: 222,
      downlink: 333,
      uplinkTotal: 22000,
      downlinkTotal: 43000,
      trafficAvailable: true,
    })
    if (SOURCE_MODE) {
      const bStatusPushed = await waitForValue(
        async () => {
          const current = await readNativeOverview(page)
          return current.downloadSpeed === 333 &&
            current.uploadSpeed === 222 &&
            current.downloadTotal === 43000 &&
            current.uploadTotal === 22000
            ? current
            : null
        },
        { timeout: 8000, interval: 150 },
      )
      check('切换到 B 后读取到本次推送的流量与总量', bStatusPushed !== null)
    }
    check(
      '切换到 B 后仅推送一次增量，概览显示上行 222 和下行 333 B/s',
      (await waitForSpeeds(page, '222', '333')) &&
        mockB.state.pushCounts.SubscribeStatus === bStatusPushesBefore + 1,
    )
    if (!values.mobile) {
      const sidebarUpdated = await waitFor(
        () =>
          page.evaluate(
            `document.querySelector('[data-stat-key="download"]')?.innerText.includes('43 kB')`,
          ),
        { timeout: 4000 },
      )
      check('桌面侧栏显示切换后的下载总量 43 kB', sidebarUpdated !== null)
    }

    // 切回 A
    await navigate(page, '#/proxies', 400)
    assert.notEqual(await waitGroupVisible(page, 'BGroup'), null, '切回前未显示 BGroup')
    await switchBackendViaUi(page, 'M3 Backend B', 'M3 Backend A')
    assert.equal(await waitForNativeSubscriptions(mockA), true, '切回后端 A 五路订阅未建立')
    const bClosed = await Promise.all(
      methods.map((method) => waitForActiveSubscriptions(mockB, method, 0, 8000)),
    )
    await sleep(800)
    const aOnceAgain = await waitFor(async () => {
      return methods.every((method) => mockA.activeSubscriptions(method) === 1)
    })
    const aTotalsTwo = methods.every((method) => mockA.subscriptionTotal(method) === 2)
    const bTotalsOne = methods.every((method) => mockB.subscriptionTotal(method) === 1)
    check(
      'A → B → A：B 五路订阅关闭，A 重新建立各 1 条且累计为 2（无重复）',
      bClosed.every((item) => item !== null) &&
        aOnceAgain !== null &&
        aTotalsTwo &&
        bTotalsOne &&
        methods.every((method) => mockA.activeSubscriptions(method) === 1),
      `A totals=${methods.map((method) => mockA.subscriptionTotal(method)).join(',')}`,
    )

    await navigate(page, '#/connections', 400)
    const aConnBack = await waitForBodyIncludes(page, 'a.example', 8000)
    const bConnGone = await waitForBodyExcludes(page, 'b.example', 6000)
    await navigate(page, '#/logs', 300)
    mockA.pushLogs({ messages: [{ level: 4, message: 'M3-LOG-A-AGAIN' }] })
    const aLogAgain = await waitForBodyIncludes(page, 'M3-LOG-A-AGAIN', 8000)
    const oldLogsGone = await waitFor(
      async () =>
        !(await bodyIncludes(page, 'M3-LOG-B-ONLY')) &&
        !(await bodyIncludes(page, 'M3-LOG-A-ONLY')),
      { timeout: 6000, interval: 150 },
    )
    check(
      '切回 A 后连接与日志恢复 A 数据，不残留 B 或旧 A 会话',
      aConnBack !== null && bConnGone !== null && aLogAgain !== null && oldLogsGone !== null,
    )

    const external = await checkPage(page)
    check('切换隔离场景无外部网络请求', external.length === 0, describeExternal(external))
  } finally {
    if (page) await page.close()
    await Promise.all([mockA.close(), mockB.close()])
  }
}

const readClashBackendState = (page) =>
  page.evaluateJson(`Promise.all([
    import('/src/assembly/backend.ts'),
    import('/src/assembly/rules.ts'),
  ]).then(([backend, rules]) => JSON.stringify({
    core: backend.core.value,
    rulesPage: backend.can('rulesPage'),
    ruleToggle: backend.can('ruleToggle'),
    ruleProviders: backend.can('ruleProviders'),
    clashRulesAvailable: backend.clashRulesAvailable?.value,
    rulesCount: rules.rules.value.length,
  }))`)

const readRulesUiStats = (page) =>
  page.evaluateJson(`JSON.stringify({
    toggles: document.querySelectorAll('input.toggle').length,
    updateIcons: [...document.querySelectorAll('svg')].filter(
      (el) => el.classList.contains('h-3.5') && el.classList.contains('opacity-60'),
    ).length,
    navRules: !!document.querySelector('[data-nav-key="rules"]'),
    hash: location.hash,
  })`)

const navHas = (page, key) =>
  page.evaluate(`!!document.querySelector('[data-nav-key=${JSON.stringify(key)}]')`)

const runClashM3Scenario = async ({ appUrl, browser }) => {
  section('两条 Clash 路径：Mihomo 与 sing-box Clash API 的测速/流量/连接/日志')
  const variants = [
    {
      name: 'Mihomo Clash API',
      version: { version: 'v1.19.0', meta: true },
      groupName: 'MihomoGroup',
    },
    {
      name: 'sing-box Clash API',
      version: { version: 'sing-box 1.12.0' },
      groupName: 'SingboxClashGroup',
    },
  ]

  for (const variant of variants) {
    const mock = await createClashM3Mock({
      version: variant.version,
      groupName: variant.groupName,
      rulesStatus: 200,
      delayValue: 123,
    })
    mock.state.connections[0].metadata.smartBlock = 'normal'
    for (const connection of mock.state.connections) {
      connection.chains[0] = variant.groupName
    }
    let page

    try {
      page = await openAppPage({
        browser,
        appUrl,
        hash: '#/proxies',
        seedEntries: {
          'setup/api-list': JSON.stringify([
            {
              uuid: `clash-m3-${variant.groupName}`,
              type: 'clash',
              protocol: 'http',
              host: '127.0.0.1',
              port: String(mock.port),
              secondaryPath: '',
              password: 'clash-secret',
              label: variant.name,
            },
          ]),
          'setup/active-uuid': `clash-m3-${variant.groupName}`,
          'config/two-columns': 'false',
          'config/auto-ip-check': 'false',
          'config/check-upgrade-core': 'false',
          'config/auto-upgrade-core': 'false',
          'config/connection-display-style': 'table',
          'config/log-level': 'info',
        },
      })

      assert.notEqual(await waitGroupVisible(page, variant.groupName), null)
      await waitFor(
        () =>
          mock.activeWsConnections('connections') === 1 &&
          mock.activeWsConnections('traffic') === 1 &&
          mock.activeWsConnections('memory') === 1 &&
          mock.activeWsConnections('logs') === 1,
        { timeout: 10000, interval: 150 },
      )

      // --- 测速 ---
      assert.equal(await expandGroup(page, variant.groupName), true)
      await waitFor(async () => (await activeNodeInGroup(page, variant.groupName)) === 'Node-A', {
        timeout: 8000,
        interval: 120,
      })
      const clickLatency = await page.evaluate(`(() => {
        const root = document.querySelector('[data-group-name=${JSON.stringify(variant.groupName)}]')
        const card = [...root.querySelectorAll('.proxies-scrollable-parent [data-index] > div')].find(
          (el) => (el.innerText || '').split('\\n')[0].trim() === 'Node-B',
        )
        const tag = card?.querySelector('.latency-tag')
        if (!tag) return 'missing-latency-tag'
        tag.click()
        return 'clicked-latency-tag'
      })()`)
      const delayRequested = await waitFor(
        () =>
          mock.state.delayRequests.some(
            (item) => item.kind === 'proxy' && item.name === 'Node-B' && item.status === 200,
          ),
        { timeout: 6000, interval: 100 },
      )
      const delayRequest = mock.state.delayRequests.find(
        (item) => item.kind === 'proxy' && item.name === 'Node-B',
      )
      const nodeB = mock.state.proxies['Node-B']
      if (SOURCE_MODE) {
        const proxyState = await waitForValue(
          async () => {
            const current = await page.evaluateJson(
              `import('/src/assembly/proxies/state.ts').then((m) => JSON.stringify({
                delay: m.proxyMap.value['Node-B']?.history?.at(-1)?.delay ?? 0,
                delayA: m.proxyMap.value['Node-A']?.history?.at(-1)?.delay ?? 0,
              }))`,
            )
            return current.delay === 123 ? current : null
          },
          { timeout: 8000, interval: 150 },
        )
        check(
          `${variant.name}：节点测速请求正确并回读新延迟`,
          clickLatency === 'clicked-latency-tag' &&
            delayRequested !== null &&
            delayRequest?.query?.url &&
            delayRequest?.query?.timeout &&
            nodeB?.history?.at(-1)?.delay === 123 &&
            proxyState?.delay === 123 &&
            proxyState?.delayA === 50,
          `delay=${proxyState?.delay} timeout=${delayRequest?.query?.timeout}`,
        )
      } else {
        const latencyText = await waitForValue(
          async () => {
            const text = await page.evaluate(`(() => {
              const root = document.querySelector('[data-group-name=${JSON.stringify(variant.groupName)}]')
              const card = [...root.querySelectorAll('.proxies-scrollable-parent [data-index] > div')].find(
                (el) => (el.innerText || '').split('\\n')[0].trim() === 'Node-B',
              )
              return card?.querySelector('.latency-tag')?.innerText?.trim() ?? ''
            })()`)
            return text.includes('123') ? text : null
          },
          { timeout: 8000, interval: 150 },
        )
        check(
          `${variant.name}：节点测速请求正确并更新 UI 延迟（dist 黑盒）`,
          clickLatency === 'clicked-latency-tag' &&
            delayRequested !== null &&
            delayRequest?.query?.url &&
            delayRequest?.query?.timeout &&
            String(latencyText ?? '').includes('123'),
          `latency=${latencyText}`,
        )
      }

      // --- 流量/内存 ---
      await navigate(page, '#/overview', 400)
      mock.pushTraffic({ up: 1111, down: 2222, upTotal: 3333, downTotal: 4444 })
      mock.pushMemory({ inuse: 555000 })
      if (SOURCE_MODE) {
        const overview = await waitForValue(
          async () => {
            const current = await readNativeOverview(page)
            return current.downloadSpeed === 2222 &&
              current.uploadSpeed === 1111 &&
              current.downloadTotal === 4444 &&
              current.uploadTotal === 3333 &&
              current.memory === 555000
              ? current
              : null
          },
          { timeout: 8000, interval: 150 },
        )
        check(
          `${variant.name}：/traffic 与 /memory 推送写入流量/内存`,
          mock.state.pushCounts.traffic >= 1 &&
            mock.state.pushCounts.memory >= 1 &&
            mock.activeWsConnections('traffic') === 1 &&
            mock.activeWsConnections('memory') === 1 &&
            overview?.downloadSpeed === 2222 &&
            overview?.uploadSpeed === 1111 &&
            overview?.downloadTotal === 4444 &&
            overview?.uploadTotal === 3333 &&
            overview?.memory === 555000,
          `speed=${overview?.downloadSpeed}/${overview?.uploadSpeed} memory=${overview?.memory}`,
        )
      } else {
        await sleep(500)
        check(
          `${variant.name}：/traffic 与 /memory WS 已连接并推送（dist 黑盒）`,
          mock.state.pushCounts.traffic >= 1 &&
            mock.state.pushCounts.memory >= 1 &&
            mock.activeWsConnections('traffic') === 1 &&
            mock.activeWsConnections('memory') === 1,
        )
      }

      check(
        `${variant.name}：概览显示本次推送的上下行速度`,
        await waitForSpeeds(page, '1.11', '2.22'),
      )
      // --- 连接：规则可见、关闭单连接 ---
      await navigate(page, '#/connections', 400)
      const ruleVisible = await waitForBodyIncludes(page, 'DomainSuffix: clash.example', 10000)
      const otherVisible = await bodyIncludes(page, 'clash2.example')
      check(
        `${variant.name}：连接列表显示连接命中规则`,
        ruleVisible !== null && otherVisible,
        'rule=DomainSuffix: clash.example',
      )
      const actionCount = await page.evaluate(`[...document.querySelectorAll('tbody tr')]
        .find(row => row.innerText.includes('clash.example'))?.querySelectorAll('button.btn-circle').length`)
      check(
        `${variant.name}：仅 Mihomo 对支持的连接显示额外的阻断操作`,
        actionCount === (variant.version.meta ? 2 : 1),
        `actions=${actionCount}`,
      )
      if (variant.version.meta) {
        const [first, second] = mock.state.connections
        mock.pushConnectionsSnapshot({
          connections: [{ ...first, download: first.download + 4096 }, second],
        })
        const before = await waitConnectionSpeed(page, 'clash.example', '4.1 kB/s')
        await toggleConnectionsPause(page)
        mock.pushConnectionsSnapshot({
          connections: [{ ...first, download: first.download + 5120 }],
        })
        await sleep(350)
        const frozen = await bodyIncludes(page, 'clash2.example')
        const frozenSpeed = await waitConnectionSpeed(page, 'clash.example', '4.1 kB/s')
        const frozenGroup = await checkProxyGroupSpeed(page, variant.groupName, '4.1 kB/s')
        const pushes = mock.state.pushCounts.connections
        await toggleConnectionsPause(page)
        const resumed = await waitConnectionSpeed(page, 'clash.example', '1.02 kB/s')
        const removed = await waitForBodyExcludes(page, 'clash2.example', 4000)
        const resumedGroup = await checkProxyGroupSpeed(page, variant.groupName, '1.02 kB/s')
        await selectConnectionTab(page, 'allConnections')
        const history = await waitForBodyIncludes(page, 'clash2.example', 4000)
        check(
          'Mihomo 暂停时保留原快照，静默恢复时采用相邻快照差值并补上消失连接的历史',
          before &&
            frozen &&
            frozenSpeed &&
            frozenGroup &&
            resumed &&
            resumedGroup &&
            removed !== null &&
            history !== null &&
            (await connectionRows(page, 'clash2.example')).length === 1 &&
            mock.state.pushCounts.connections === pushes,
        )
        await selectConnectionTab(page, 'activeConnections')
        mock.pushConnectionsSnapshot({ connections: [mock.state.connections[0], second] })
        await waitForBodyIncludes(page, 'clash2.example', 4000)
      }
      await checkCloseFailure(page, mock, 'clash.example', 'clash-conn-1')
      const closeClick = await clickConnectionClose(page, 'clash.example')
      const closeRequested = await waitFor(
        () =>
          mock.state.closeRequests.some(
            (item) => item.id === 'clash-conn-1' && item.result === 'closed',
          ),
        { timeout: 6000, interval: 100 },
      )
      const targetGone = await waitForBodyExcludes(page, 'clash.example', 8000)
      const otherStill = await waitForBodyIncludes(page, 'clash2.example', 8000)
      const deleteRecord = mock.state.requests.find(
        (item) =>
          item.method === 'DELETE' &&
          item.path === '/connections/clash-conn-1' &&
          item.status === 200,
      )
      if (SOURCE_MODE) {
        const connState = await readNativeOverview(page)
        check(
          `${variant.name}：关闭单连接发出 DELETE /connections/{id}，仅移除目标`,
          closeClick !== 'missing-button' &&
            closeClick !== 'missing-card-button' &&
            closeRequested !== null &&
            deleteRecord !== undefined &&
            mock.state.connections.length === 1 &&
            mock.state.connections[0]?.id === 'clash-conn-2' &&
            targetGone !== null &&
            otherStill !== null &&
            connState.active.length === 1 &&
            connState.active[0]?.id === 'clash-conn-2' &&
            connState.closed.includes('clash-conn-1'),
          `click=${closeClick} active=${connState.active.map((item) => item.id).join(',')}`,
        )
      } else {
        check(
          `${variant.name}：关闭单连接发出 DELETE /connections/{id}，仅移除目标（dist 黑盒）`,
          closeClick !== 'missing-button' &&
            closeClick !== 'missing-card-button' &&
            closeRequested !== null &&
            deleteRecord !== undefined &&
            mock.state.connections.length === 1 &&
            targetGone !== null &&
            otherStill !== null,
          `click=${closeClick}`,
        )
      }

      // --- 日志 ---
      await navigate(page, '#/logs', 400)
      const logWs = mock.state.wsConnections.find((item) => item.type === 'logs' && item.open)
      mock.pushLog({ type: 'info', payload: 'M3-CLASH-LOG-1' })
      const logShown = await waitForBodyIncludes(page, 'M3-CLASH-LOG-1', 8000)
      mock.pushLog({ type: 'error', payload: 'M3-CLASH-LOG-2' })
      const log2Shown = await waitForBodyIncludes(page, 'M3-CLASH-LOG-2', 8000)
      if (SOURCE_MODE) {
        const logs = await waitForValue(
          async () => {
            const current = await readNativeLogs(page)
            return current.length === 2 ? current : null
          },
          { timeout: 8000, interval: 150 },
        )
        check(
          `${variant.name}：/logs WS 携带级别参数，日志增量显示`,
          logWs?.query?.level === 'info' &&
            mock.activeWsConnections('logs') === 1 &&
            logShown !== null &&
            log2Shown !== null &&
            logs?.some((item) => item.payload === 'M3-CLASH-LOG-1') &&
            logs?.some((item) => item.payload === 'M3-CLASH-LOG-2'),
          `level=${logWs?.query?.level} count=${logs?.length}`,
        )
      } else {
        check(
          `${variant.name}：/logs WS 携带级别参数，日志增量显示（dist 黑盒）`,
          logWs?.query?.level === 'info' &&
            mock.activeWsConnections('logs') === 1 &&
            logShown !== null &&
            log2Shown !== null,
          `level=${logWs?.query?.level}`,
        )
      }

      const connectionsBefore = mock.state.wsConnections.length
      assert.equal(mock.dropWs('logs'), 1)
      const reopened = await waitFor(() => mock.activeWsConnections('logs') === 1, {
        timeout: 6000,
      })
      assert.notEqual(reopened, null, 'Clash 日志流未重连')
      mock.pushLog({ type: 'error', payload: 'M3-CLASH-LOG-2' })
      mock.pushLog({ type: 'info', payload: 'M3-CLASH-LOG-3' })
      const newLog = await waitForBodyIncludes(page, 'M3-CLASH-LOG-3', 5000)
      const copies = await page.evaluate(
        `document.body.innerText.split('M3-CLASH-LOG-2').length - 1`,
      )
      check(
        `${variant.name}：日志断线仅重连一次，末帧回放不重复且后续可见`,
        newLog !== null &&
          copies === 1 &&
          mock.state.wsConnections.length === connectionsBefore + 1 &&
          mock.activeWsConnections('logs') === 1,
      )
      const external = await checkPage(page)
      check(
        `${variant.name}：外部请求受拦截${variant.version.meta === true ? '（仅模拟更新源）' : ''}`,
        variant.version.meta === true
          ? isAllowedFakeUpdateRequest(external)
          : external.length === 0,
        describeExternal(external),
      )
    } finally {
      if (page) await page.close()
      await mock.close()
    }
  }
}

const createRulesFixture = (groupName) => [
  {
    type: 'DOMAIN-SUFFIX',
    payload: 'clash.example',
    proxy: groupName,
    size: -1,
    uuid: 'rule-1',
    extra: { hitCount: 3, missCount: 1 },
  },
  {
    type: 'RuleSet',
    payload: 'proxy-rules',
    proxy: groupName,
    size: 10,
    uuid: 'rule-2',
    extra: { hitCount: 1, missCount: 2 },
  },
]

const createRuleProvidersFixture = () => ({
  'proxy-rules': {
    name: 'proxy-rules',
    behavior: 'domain',
    ruleCount: 10,
    vehicleType: 'HTTP',
    updatedAt: new Date().toISOString(),
  },
})

const runRulesVisibilityScenario = async ({ appUrl, browser }) => {
  section('rules 可见性：Mihomo 保留；sing-box Clash API 200 只读、404/405/501 隐藏')

  // Mihomo：保留规则页与可编辑操作
  {
    const groupName = 'MihomoRulesGroup'
    const mock = await createClashM3Mock({
      version: { version: 'v1.19.0', meta: true },
      groupName,
      rulesStatus: 200,
      rules: createRulesFixture(groupName),
      ruleProviders: createRuleProvidersFixture(),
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
              uuid: 'mihomo-rules',
              type: 'clash',
              protocol: 'http',
              host: '127.0.0.1',
              port: String(mock.port),
              secondaryPath: '',
              password: '',
              label: 'Mihomo Rules',
            },
          ]),
          'setup/active-uuid': 'mihomo-rules',
          'config/auto-ip-check': 'false',
          'config/check-upgrade-core': 'false',
          'config/auto-upgrade-core': 'false',
        },
      })

      assert.notEqual(await waitGroupVisible(page, groupName), null)
      await waitFor(
        () =>
          mock.state.requests.some(
            (item) => item.method === 'GET' && item.path === '/rules' && item.status === 200,
          ),
        { timeout: 8000, interval: 100 },
      )
      if (!values.mobile) {
        assert.notEqual(
          await waitFor(() => navHas(page, 'rules'), { timeout: 5000, interval: 100 }),
          null,
        )
      }
      await navigate(page, '#/rules', 400)
      const ruleText = await waitForBodyIncludes(page, 'clash.example', 10000)
      const ruleSetText = await bodyIncludes(page, 'proxy-rules')
      const stats = await waitForValue(
        async () => {
          const current = await readRulesUiStats(page)
          return current.toggles > 0 ? current : null
        },
        { timeout: 8000, interval: 150 },
      )
      const backendState = SOURCE_MODE ? await readClashBackendState(page) : null
      check(
        'Mihomo：规则页可见且保留可编辑开关/规则提供者更新',
        ruleText !== null &&
          ruleSetText &&
          stats?.hash.startsWith('#/rules') &&
          stats?.toggles >= 2 &&
          stats?.updateIcons >= 1 &&
          (!SOURCE_MODE ||
            (backendState?.rulesPage === true &&
              backendState?.ruleToggle === true &&
              backendState?.ruleProviders === true &&
              backendState?.rulesCount === 2)),
        `toggles=${stats?.toggles} updateIcons=${stats?.updateIcons}`,
      )

      await page.evaluate(`document.querySelector('input.toggle')?.click()`)
      const toggleWritten = await waitFor(
        () =>
          mock.state.writes.some((item) => item.method === 'PUT' && item.path === '/rules/rule-1'),
        { timeout: 6000, interval: 100 },
      )
      check(
        'Mihomo：规则开关仍可写回后端（PUT /rules/{uuid}）',
        toggleWritten !== null &&
          mock.state.writes.some((item) => item.method === 'PUT' && item.path === '/rules/rule-1'),
        `writes=${mock.state.writes.length}`,
      )
      const external = await checkPage(page)
      check(
        'Mihomo rules 场景外部请求受拦截（仅模拟更新源）',
        isAllowedFakeUpdateRequest(external),
        describeExternal(external),
      )
    } finally {
      if (page) await page.close()
      await mock.close()
    }
  }

  // sing-box Clash API：/rules 200 可看只读
  {
    const groupName = 'SboxRulesGroup'
    const mock = await createClashM3Mock({
      version: { version: 'sing-box 1.12.0' },
      groupName,
      rulesStatus: 200,
      rules: createRulesFixture(groupName),
      ruleProviders: createRuleProvidersFixture(),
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
              uuid: 'sbox-rules-200',
              type: 'clash',
              protocol: 'http',
              host: '127.0.0.1',
              port: String(mock.port),
              secondaryPath: '',
              password: '',
              label: 'Sbox Rules 200',
            },
          ]),
          'setup/active-uuid': 'sbox-rules-200',
          'config/auto-ip-check': 'false',
          'config/check-upgrade-core': 'false',
          'config/auto-upgrade-core': 'false',
        },
      })

      assert.notEqual(await waitGroupVisible(page, groupName), null)
      await waitFor(
        () =>
          mock.state.requests.some(
            (item) => item.method === 'GET' && item.path === '/rules' && item.status === 200,
          ),
        { timeout: 8000, interval: 100 },
      )
      const navReady =
        values.mobile ||
        (await waitFor(() => navHas(page, 'rules'), { timeout: 8000, interval: 100 })) !== null
      let backendState = null
      if (SOURCE_MODE) {
        backendState = await waitForValue(
          async () => {
            const current = await readClashBackendState(page)
            return current.clashRulesAvailable && current.rulesPage && current.rulesCount === 2
              ? current
              : null
          },
          { timeout: 6000, interval: 100 },
        )
      }
      await navigate(page, '#/rules', 400)
      const ruleText = await waitForBodyIncludes(page, 'clash.example', 10000)
      const ruleSetText = await bodyIncludes(page, 'proxy-rules')
      const stats = await readRulesUiStats(page)
      check(
        'sing-box Clash API：/rules 成功可进入规则页，内容可见且只读（无开关/更新入口）',
        navReady &&
          ruleText !== null &&
          ruleSetText &&
          stats?.hash.startsWith('#/rules') &&
          stats?.toggles === 0 &&
          stats?.updateIcons === 0 &&
          mock.state.writes.length === 0 &&
          (!SOURCE_MODE ||
            (backendState?.clashRulesAvailable === true &&
              backendState?.rulesPage === true &&
              backendState?.ruleToggle === false &&
              backendState?.ruleProviders === false &&
              backendState?.rulesCount === 2)),
        SOURCE_MODE
          ? `toggles=${stats?.toggles} updateIcons=${stats?.updateIcons} canToggle=${backendState?.ruleToggle} available=${backendState?.clashRulesAvailable}`
          : `toggles=${stats?.toggles} updateIcons=${stats?.updateIcons} hash=${stats?.hash}`,
      )
      const external = await checkPage(page)
      check(
        'sing-box Clash API /rules 200 场景无外部网络请求',
        external.length === 0,
        describeExternal(external),
      )
    } finally {
      if (page) await page.close()
      await mock.close()
    }
  }

  // sing-box Clash API：/rules 404 / 405 / 501 隐藏
  for (const status of [404, 405, 501]) {
    const groupName = `SboxRules${status}Group`
    const mock = await createClashM3Mock({
      version: { version: 'sing-box 1.12.0' },
      groupName,
      rulesStatus: status,
      rules: createRulesFixture(groupName),
      ruleProviders: createRuleProvidersFixture(),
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
              uuid: `sbox-rules-${status}`,
              type: 'clash',
              protocol: 'http',
              host: '127.0.0.1',
              port: String(mock.port),
              secondaryPath: '',
              password: '',
              label: `Sbox Rules ${status}`,
            },
          ]),
          'setup/active-uuid': `sbox-rules-${status}`,
          'config/auto-ip-check': 'false',
          'config/check-upgrade-core': 'false',
          'config/auto-upgrade-core': 'false',
        },
      })

      assert.notEqual(await waitGroupVisible(page, groupName), null)
      const probed = await waitFor(
        () =>
          mock.state.requests.some(
            (item) => item.method === 'GET' && item.path === '/rules' && item.status === status,
          ),
        { timeout: 8000, interval: 100 },
      )
      const navHidden = await waitFor(async () => (await navHas(page, 'rules')) === false, {
        timeout: 8000,
        interval: 120,
      })
      let backendState = null
      if (SOURCE_MODE) {
        backendState = await waitForValue(
          async () => {
            const current = await readClashBackendState(page)
            return current.clashRulesAvailable === false && current.rulesPage === false
              ? current
              : null
          },
          { timeout: 6000, interval: 100 },
        )
      }
      await navigate(page, '#/rules', 250)
      const redirected = await waitFor(
        async () => (await page.evaluate('location.hash')).startsWith('#/proxies'),
        { timeout: 6000, interval: 120 },
      )
      const rulesVisible = await bodyIncludes(page, 'clash.example')
      check(
        `sing-box Clash API：/rules ${status} 隐藏规则页并重定向到代理页`,
        probed !== null &&
          navHidden !== null &&
          redirected !== null &&
          rulesVisible === false &&
          (!SOURCE_MODE ||
            (backendState?.clashRulesAvailable === false &&
              backendState?.rulesPage === false &&
              backendState?.rulesCount === 0)),
        SOURCE_MODE
          ? `available=${backendState?.clashRulesAvailable} rules=${backendState?.rulesCount} hash=${await page.evaluate('location.hash')}`
          : `hash=${await page.evaluate('location.hash')}`,
      )
      const external = await checkPage(page)
      check(
        `sing-box Clash API：/rules ${status} 场景无外部网络请求`,
        external.length === 0,
        describeExternal(external),
      )
    } finally {
      if (page) await page.close()
      await mock.close()
    }
  }
}

// 仅使用公开 UI 发起测速。持续记录提示和显示过的数值，避免只在超时后采样漏掉短暂误报。
const runUnconfirmedUrlTest = async (page, mock) => {
  assert.notEqual(await waitGroupVisible(page, 'Proxy'), null)
  assert.equal(await expandGroup(page, 'Proxy'), true)
  const node = mock.state.outbounds.find((item) => item.tag === 'Node-B')
  const { urlTestTime: before, urlTestDelay: oldDelay } = node
  const { urlTestRequests: requests } = mock.state
  const latency = `[...document.querySelectorAll('[data-group-name="Proxy"] .proxies-scrollable-parent [data-index] > div')]
    .find(el => el.innerText.split('\\n')[0].trim() === 'Node-B')?.querySelector('.latency-tag')`
  const read = () => page.evaluate('window.__m3Test.read()')
  assert.notEqual(
    await waitFor(() => page.evaluate(`(${latency})?.innerText.trim() === '${oldDelay}'`)),
    null,
  )
  await page.evaluate(`(() => {
    const tag = () => ${latency}
    const seen = new Set()
    const errors = new Map()
    const successes = new Set()
    const start = performance.now()
    const record = () => {
      const value = tag()?.innerText.trim()
      if (value) seen.add(value)
      for (const toast of document.querySelectorAll('[data-toast-type="success"]')) successes.add(toast)
      for (const toast of document.querySelectorAll('[data-toast-type="error"]')) {
        if (!errors.has(toast)) errors.set(toast, { text: toast.innerText, ms: Math.round(performance.now() - start) })
      }
    }
    const observer = new MutationObserver(record)
    observer.observe(document.body, { childList: true, subtree: true, characterData: true })
    window.__m3Test = {
      read: () => ({
        loading: !!tag()?.querySelector('.loading'), value: tag()?.innerText.trim(),
        seen: [...seen], errors: [...errors.values()], successes: successes.size,
      }),
      stop: () => observer.disconnect(),
    }
    tag().click()
  })()`)
  const pending = await waitFor(async () => requests.length === 1 && (await read()).loading, {
    timeout: 3000,
  })
  check(
    'URLTest 仅发出一次，unary 已应答，Node-B 仍在等待',
    pending !== null &&
      requests[0]?.outboundTag === 'Node-B' &&
      requests[0]?.result === 'unconfirmed',
    `count=${requests.length} result=${requests[0]?.result}`,
  )
  // 有新帧但没有更新的时间戳，不应被视为确认。
  mock.pushGroups()
  mock.pushOutbounds()
  const timedOut = await waitFor(
    async () => {
      const ui = await read()
      return ui.errors.length > 0 && !ui.loading && ui.value === String(oldDelay)
    },
    { timeout: 11500 },
  )
  const ui = await read()
  const [error] = ui.errors
  const history = SOURCE_MODE ? await readNativeProxies(page, 'Node-B') : null
  const iso = (seconds) => new Date(Number(seconds) * 1000).toISOString()
  check(
    '旧快照不能确认测速，约 8 秒后提示 Node-B 测速超时并解除加载',
    timedOut !== null &&
      ui.errors.length === 1 &&
      /Node-B\s*测速超时/.test(error.text) &&
      error.ms >= 7900 &&
      error.ms < 11000,
    JSON.stringify(ui),
  )
  check(
    '无成功提示、无假延迟、无自动补发，保留原历史',
    requests.length === 1 &&
      ui.successes === 0 &&
      ui.value === String(oldDelay) &&
      ui.seen.every((value) => value === String(oldDelay)) &&
      node.urlTestTime === before &&
      node.urlTestDelay === oldDelay &&
      (!SOURCE_MODE || (history.time === iso(before) && history.delay === oldDelay)),
    `count=${requests.length} time=${before} delay=${oldDelay}`,
  )
  mock.state.control.urlTestMode = 'confirm'
  await page.evaluate(`(${latency}).click()`)
  const retried = await waitFor(
    async () => {
      const next = await read()
      return !next.loading && next.value === '321'
    },
    { timeout: 5000 },
  )
  const after = await read()
  await page.evaluate('window.__m3Test.stop()')
  const latest = SOURCE_MODE ? await readNativeProxies(page, 'Node-B') : null
  check(
    '手动重试仅新增一次请求，新时间戳确认后 Node-B 显示 321',
    retried !== null &&
      requests.length === 2 &&
      requests[1]?.outboundTag === 'Node-B' &&
      requests[1].result === 'confirmed' &&
      node.urlTestTime > before &&
      node.urlTestDelay === 321 &&
      after.errors.length === 1 &&
      (!SOURCE_MODE || (latest.time === iso(node.urlTestTime) && latest.delay === 321)),
    `count=${requests.length} time=${node.urlTestTime} UI=${after.value}`,
  )
}

const runFatalLogStream = async (page, mock, code) => {
  const method = 'SubscribeLog'
  const counts = () => ({
    sockets: mock.state.wsConnections.filter((ws) => ws.method === method).length,
    requests: mock.subscriptionTotal(method),
    active: mock.activeSubscriptions(method),
  })
  const push = (message) => mock.pushLogs({ messages: [{ level: 4, message }] })
  const first = `before-disconnect-${code}`
  const resumed = `after-recovery-${code}`
  const rejected = `after-fatal-${code}`
  push(first)
  assert.notEqual(await waitForBodyIncludes(page, first), null)
  assert.deepEqual(counts(), { sockets: 1, requests: 1, active: 1 })
  assert.equal(mock.dropSubscriptions(method), 1)
  assert.notEqual(await waitForActiveSubscriptions(mock, method, 1, 6000), null)
  push(resumed)
  const visible = await waitForBodyIncludes(page, resumed)
  const recovered = counts()
  check(
    `状态 ${code} 对照：瞬断后只重连一次，日志页显示恢复后的新消息`,
    visible !== null &&
      !(await bodyIncludes(page, first)) &&
      recovered.sockets === 2 &&
      recovered.requests === 2 &&
      recovered.active === 1,
    JSON.stringify(recovered),
  )

  // 只发 gRPC-Web trailer，不由服务端断开。必须由浏览器收到状态后主动关闭。
  const sub = [...mock.state.subscriptions.values()].find(
    (item) => item.method === method && item.open,
  )
  assert.equal(sub?.transport, 'websocket')
  sub.sendFrame(encodeTrailerFrame(code, 'terminal stream error'))
  const closed = await waitForActiveSubscriptions(mock, method, 0, 3000)
  check(`grpc-status ${code} 后浏览器关闭日志流`, closed !== null, `closeMs=${closed}`)
  // 覆盖 1 秒首轮退避和 15 秒最大退避。再推一条日志，检查页面仍在且没有接收它。
  await sleep(16000)
  push(rejected)
  await sleep(500)
  const final = counts()
  const kept = await bodyIncludes(page, resumed)
  const leaked = await bodyIncludes(page, rejected)
  check(
    `grpc-status ${code} 后 16 秒内无新握手或订阅，保留最后可见日志`,
    final.sockets === 2 &&
      final.requests === 2 &&
      final.active === 0 &&
      kept &&
      !leaked &&
      mock.activeSubscriptions('SubscribeStatus') === 1,
    `${JSON.stringify(final)} kept=${kept} leaked=${leaked}`,
  )
}

const runNativeFailures = async ({ appUrl, browser }) => {
  section('原生 gRPC-Web：未确认测速、瞬断恢复与致命流状态')
  for (const code of [null, 7, 12, 16]) {
    const mock = await createSingboxMockServer({ urlTestMode: 'unconfirmed' })
    let page
    try {
      page = await openAppPage({
        appUrl,
        browser,
        hash: code === null ? '#/proxies' : '#/logs',
        seedEntries: {
          'setup/api-list': JSON.stringify([
            {
              uuid: 'native-errors',
              type: 'singbox',
              protocol: 'http',
              host: '127.0.0.1',
              port: String(mock.port),
              secondaryPath: '',
              password: '',
              label: 'Native Errors',
            },
          ]),
          'setup/active-uuid': 'native-errors',
          'config/language': 'zh-CN',
          'config/speedtest-timeout': '5000',
          'config/auto-ip-check': 'false',
          'config/check-upgrade-core': 'false',
          'config/auto-upgrade-core': 'false',
          'config/log-level': 'info',
        },
      })
      assert.equal(await waitForNativeSubscriptions(mock), true)
      if (code === null) await runUnconfirmedUrlTest(page, mock)
      else await runFatalLogStream(page, mock, code)
      const external = await checkPage(page)
      check('原生异常场景无外部请求', external.length === 0, describeExternal(external))
    } finally {
      if (page) await page.close()
      await mock.close()
    }
  }
}

const runUdpIdleScenario = async ({ appUrl, browser }) => {
  section('UDP 空闲自动断开：累计快照、原生增量、重连及同名连接')
  const ids = ['idle', 'up-only', 'down-only', 'tcp']
  const clashBase = createClashConnections()[0]
  const nativeBase = makeNativeConnections('idle', 'idle.example', 'Match')[0]
  const clash = await createClashM3Mock({
    connections: ids.map((id) => ({
      ...clashBase,
      id,
      start: '2020-01-01T00:00:00Z',
      metadata: {
        ...clashBase.metadata,
        network: id === 'tcp' ? 'tcp' : 'udp',
        host: `${id}.example`,
      },
    })),
  })
  const native = await createSingboxMockServer({
    connections: [
      { id: 'idle', destination: '192.0.2.10:8443', domain: '', protocol: 'quic' },
      { id: 'up-only', destination: '192.0.2.53:53', domain: 'dns.example', protocol: 'dns' },
      { id: 'down-only', destination: '192.0.2.44:443', domain: '', protocol: '' },
      { id: 'tcp', domain: 'tcp.example' },
    ].map(({ id, ...metadata }) => ({
      ...nativeBase,
      ...metadata,
      id,
      createdAt: 1577836800,
      network: id === 'tcp' ? 'tcp' : 'udp',
    })),
  })
  let page
  let tickNumber = 0
  const tick = async (backend, traffic = {}, elapsed = 1000) => {
    const marker = `idle-tick-${++tickNumber}.example`
    await page.evaluate(`window.idleClock += ${elapsed}`)
    if (backend === clash) {
      clash.pushConnectionsSnapshot({
        connections: clash.state.connections.map((row) => ({
          ...row,
          upload: row.upload + (traffic[row.id]?.up ?? 0),
          download: row.download + (traffic[row.id]?.down ?? 0),
          metadata: row.id === 'tcp' ? { ...row.metadata, host: marker } : row.metadata,
        })),
      })
    } else {
      native.pushConnectionEvents(
        native.state.connections.map((row) =>
          row.id === 'tcp'
            ? { type: 1, id: row.id, connection: { ...row, domain: marker } }
            : {
                type: 1,
                id: row.id,
                uplinkDelta: traffic[row.id]?.up ?? 0,
                downlinkDelta: traffic[row.id]?.down ?? 0,
              },
        ),
      )
    }
    assert.ok(await waitForBodyIncludes(page, marker, 5000), marker)
  }
  const requested = (backend) => backend.state.closeRequests.map(({ id }) => id)
  const assertOnly = (backend, expected) =>
    assert.deepEqual(requested(backend).sort(), expected.sort())
  const waitClosed = async (backend, id) => {
    assert.notEqual(await waitFor(() => requested(backend).includes(id), { timeout: 5000 }), null)
  }
  const traffic = { 'up-only': { up: 42 }, 'down-only': { down: 73 } }

  try {
    page = await openAppPage({
      browser,
      appUrl,
      hash: '#/connections',
      idleClock: true,
      seedEntries: {
        'setup/api-list': JSON.stringify(
          [
            { type: 'clash', uuid: 'idle-clash', port: String(clash.port), label: 'Idle Clash' },
            {
              type: 'singbox',
              uuid: 'idle-native',
              port: String(native.port),
              label: 'Idle Native',
            },
          ].map((backend) => ({
            ...backend,
            protocol: 'http',
            host: '127.0.0.1',
            secondaryPath: '',
            password: '',
          })),
        ),
        'setup/active-uuid': 'idle-clash',
        'config/auto-ip-check': 'false',
        'config/check-upgrade-core': 'false',
        'config/auto-upgrade-core': 'false',
        'config/auto-disconnect-idle-udp-time': '0.05',
        'config/connection-display-style': 'table',
      },
    })
    const checkNetworkLabel = async (name, host, label) => {
      const cells =
        await page.evaluateJson(`JSON.stringify([...document.querySelectorAll('tbody tr')]
        .filter(row => row.innerText.includes(${JSON.stringify(host)}))
        .flatMap(row => [...row.cells].map(cell => cell.innerText.trim())))`)
      check(name, cells.includes(label), cells.join(' '))
    }
    assert.ok(await waitForBodyIncludes(page, 'idle.example', 5000))
    await checkNetworkLabel('Mihomo UDP/443 保持 Clash QUIC 展示', 'idle.example', 'HTTP | quic')
    for (let i = 0; i < 4; i++) await tick(clash)
    assertOnly(clash, [])
    check('开关默认关闭，历史连接达到测试阈值后仍保留', true)

    await page.evaluate(`(() => {
      const key = 'config/auto-disconnect-idle-udp'
      localStorage.setItem(key, 'true')
      dispatchEvent(new StorageEvent('storage', { key, newValue: 'true', storageArea: localStorage }))
    })()`)

    const exercise = async (backend, name) => {
      await tick(backend, { ...traffic, idle: { up: 1 } })
      await tick(backend, traffic)
      await tick(backend, { ...traffic, idle: { down: 1 } })
      await tick(backend, traffic)
      await tick(backend, traffic)
      assertOnly(backend, [])
      await tick(backend, traffic)
      await waitClosed(backend, 'idle')
      assertOnly(backend, ['idle'])
      check(`${name}：单向上传及单向下载均持续保活；临界前恢复后重新计时，仅空闲 UDP 被关闭`, true)
    }

    await exercise(clash, 'Clash')
    await tick(clash)
    await tick(clash)
    assert.equal(clash.dropWs('connections'), 1)
    await page.evaluate('window.idleClock += 3000')
    assert.notEqual(
      await waitFor(
        () =>
          clash.state.wsConnections.filter(({ type }) => type === 'connections').length === 2 &&
          clash.activeWsConnections('connections') === 1,
        { timeout: 5000 },
      ),
      null,
    )
    await tick(clash)
    assertOnly(clash, ['idle'])
    check('Clash 断流和初始快照回放不会沿用之前的空闲时间', true)
    await tick(clash)
    await tick(clash, { 'up-only': { up: -50 }, 'down-only': { down: -50 } })
    assertOnly(clash, ['idle'])
    await tick(clash, {}, 6000)
    assertOnly(clash, ['idle'])
    check('Clash 累计量下降以及长时间缺样时重新观察', true)

    if (values.mobile) {
      await page.evaluate("location.hash = '#/proxies'")
      assert.ok(await waitForBodyIncludes(page, 'Idle Clash', 5000))
    }
    await switchBackendViaUi(page, 'Idle Clash', 'Idle Native')
    await page.evaluate("location.hash = '#/connections'")
    assert.notEqual(await waitForActiveSubscriptions(native, 'SubscribeConnections', 1), null)
    assert.ok(await waitForBodyIncludes(page, '192.0.2.10', 5000))
    await checkNetworkLabel('原生 DNS UDP/53 带域名仍显示 UDP', 'dns.example', 'mixed | udp')
    await checkNetworkLabel('原生 UDP/443 缺少协议标记时仍显示 UDP', '192.0.2.44', 'mixed | udp')
    await checkNetworkLabel('原生 QUIC 由明确协议标记显示', '192.0.2.10', 'mixed | quic')
    await checkNetworkLabel('原生 TCP/443 仍显示 TCP', 'tcp.example', 'mixed | tcp')
    await tick(native)
    assertOnly(native, [])
    check('切换后端时，两边同名连接及历史累计量不会继承空闲观察', true)

    await exercise(native, '原生')
    check('带 QUIC 标记的原生连接仍按原始 UDP 执行空闲关闭', requested(native).includes('idle'))
    await tick(native)
    await tick(native)
    const opens = native.subscriptionTotal('SubscribeConnections')
    assert.equal(native.dropSubscriptions('SubscribeConnections'), 1)
    await page.evaluate('window.idleClock += 3000')
    assert.notEqual(
      await waitFor(
        () =>
          native.subscriptionTotal('SubscribeConnections') > opens &&
          native.activeSubscriptions('SubscribeConnections') === 1,
        { timeout: 5000 },
      ),
      null,
    )
    await tick(native)
    assertOnly(native, ['idle'])
    check('原生断流和重连全量回放不会沿用之前的空闲时间', true)
    await tick(native)
    native.pushConnectionEvents(
      native.state.connections.map((connection) => ({ type: 0, id: connection.id, connection })),
      { reset: true },
    )
    await tick(native)
    assertOnly(native, ['idle'])
    await tick(native, {}, 6000)
    assertOnly(native, ['idle'])
    check('原生 reset 以及长时间缺样时重新观察', true)
    const external = await checkPage(page)
    check(
      'UDP 空闲场景外部请求受拦截（仅允许模拟更新源）',
      isAllowedFakeUpdateRequest(external),
      describeExternal(external),
    )
  } finally {
    if (page) await page.close()
    await Promise.all([clash.close(), native.close()])
  }
}

const runDaeUdpIdleScenario = async ({ appUrl, browser }) => {
  section('DAE UDP 空闲自动断开：轮询、计数完整性与关闭能力')

  for (const canCloseConnections of [true, false]) {
    let counter = 9007199254740992n
    let sequence = 0
    let errors = 0
    let unavailable = false
    let incomplete = false
    let instance = 'dae-idle-1'
    let observedAt = Date.now()
    const mock = await createMockDaeServer({
      port: 0,
      connections: 2,
      canCloseConnections,
      connectionSnapshot: (snapshot) => {
        if (unavailable) {
          errors++
          return null
        }
        const [tcp, udp] = snapshot.tcp
        return {
          ...snapshot,
          instance_id: instance,
          observed_at: new Date(observedAt).toISOString(),
          truncated: incomplete,
          tcp: [{ ...tcp, domain: `dae-idle-tick-${sequence}.example` }],
          udp: [
            {
              ...udp,
              id: 'dae-udp-idle',
              started_at: '2020-01-01T00:00:00.000Z',
              upload_bytes: String(counter),
              download_bytes: '200',
            },
          ],
          total_tcp: 1,
          total_udp: 1,
        }
      },
    })
    let page

    try {
      page = await openAppPage({
        browser,
        appUrl,
        hash: '#/connections',
        idleClock: true,
        seedEntries: {
          'setup/api-list': JSON.stringify([
            {
              uuid: 'dae-idle',
              type: 'dae',
              protocol: 'http',
              host: mock.host,
              port: String(mock.port),
              secondaryPath: '',
              password: '',
              label: 'DAE Idle Test',
            },
          ]),
          'setup/active-uuid': 'dae-idle',
          'config/auto-ip-check': 'false',
          'config/check-upgrade-core': 'false',
          'config/auto-upgrade-core': 'false',
          'config/auto-disconnect-idle-udp': 'true',
          'config/auto-disconnect-idle-udp-time': '0.05',
        },
      })
      const marker = () => `dae-idle-tick-${sequence}.example`
      assert.ok(await waitForBodyIncludes(page, marker(), 10000))
      const tick = async ({ increment = 0n, elapsed = 1000, fresh = true } = {}) => {
        await page.evaluate(`window.idleClock += ${elapsed}`)
        counter += increment
        sequence++
        if (fresh) observedAt += 1000
        assert.ok(await waitForBodyIncludes(page, marker(), 5000), marker())
      }
      const closeRequests = mock.connectionCloseRequests

      if (canCloseConnections) {
        for (let i = 0; i < 4; i++) await tick({ increment: 1n })
        assert.deepEqual(closeRequests, [])
        check('DAE：旧 UDP 连接在超出 Number 安全整数后的真实单字节增量下持续保活', true)

        await tick()
        await tick()
        unavailable = true
        await page.evaluate('window.idleClock += 2000')
        assert.notEqual(await waitFor(() => errors >= 2, { timeout: 5000 }), null)
        assert.deepEqual(closeRequests, [])
        unavailable = false
        await tick({ elapsed: 0 })
        assert.deepEqual(closeRequests, [])
        check('DAE：轮询断流及恢复后首个快照均不会触发关闭', true)

        await tick()
        await tick()
        await tick({ fresh: false })
        assert.deepEqual(closeRequests, [])
        await tick()
        await tick()
        await tick()
        incomplete = true
        await tick()
        assert.deepEqual(closeRequests, [])
        incomplete = false
        await tick()
        await tick()
        await tick()
        instance = 'dae-idle-2'
        await tick()
        assert.deepEqual(closeRequests, [])
        await tick()
        await tick()
        await tick({ increment: -1n })
        assert.deepEqual(closeRequests, [])
        check('DAE：重复时间戳、截断快照、实例变化及计数回退均中断空闲观察', true)

        await tick()
        await tick()
        assert.deepEqual(closeRequests, [])
        await tick()
        assert.notEqual(await waitFor(() => closeRequests.length > 0, { timeout: 5000 }), null)
        await tick()
        assert.deepEqual(closeRequests, ['dae-udp-idle'])
        check('DAE：连续空闲到期只发送一条 UDP DELETE，TCP 不关闭', true)
      } else {
        for (let i = 0; i < 4; i++) await tick()
        assert.deepEqual(closeRequests, [])
        check('DAE：can_close 为 false 时不发送自动关闭请求', true)
      }

      const external = await checkPage(page)
      check('DAE UDP 空闲场景无外部请求', external.length === 0, describeExternal(external))
    } finally {
      if (page) await page.close()
      await new Promise((resolve) => {
        mock.server.close(resolve)
        mock.server.closeAllConnections()
      })
    }
  }
}

// ---------- 主流程 ----------
if (
  values['beta-storage-only'] &&
  (MOCK_ONLY || !STABLE_DIST || !existsSync(join(STABLE_DIST, 'index.html')))
) {
  throw new Error('--beta-storage-only 需要 NODEKEEP_STABLE_TEST_DIST 指向 v3.32.5 dist')
}
if (MOCK_ONLY && (values['native-failures'] || values['stream-speeds'])) {
  throw new Error('--native-failures 和 --stream-speeds 需要浏览器')
}
if (MOCK_ONLY) {
  console.log('M3 回归来源: 模拟服务自检（--mock-only，不启动浏览器）')
  await runM3MockProtocolSelfCheck()
} else {
  const app = await startTargetApp()
  const debuggingPort = await findFreePort()
  const chrome = await launchIsolatedBrowser({
    port: debuggingPort,
    headless: !values.headful,
    args: [
      '--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1',
      '--disable-background-networking',
      '--disable-component-update',
      '--disable-sync',
      '--no-proxy-server',
    ],
  })
  const browser = await connectBrowser(debuggingPort)

  try {
    console.log(
      `M3 回归来源: ${SOURCE_MODE ? '真实源码 (Vite dev)' : 'dist 构建产物'}，视口: ${values.mobile ? '390×844' : '1440×980'}`,
    )
    if (values['beta-storage-only']) {
      for (const edited of [false, true]) {
        await checkBetaStorageLifecycle({ appUrl: app.url, browser }, edited)
      }
    } else if (values['singbox-only']) {
      const target = { appUrl: app.url, browser }
      await checkLegacyBackendsInBeta(target)
      if (SOURCE_MODE) await checkBetaStorageLifecycle(target, true)
      await runNativeStreamSpeeds(target)
      if (!values['stream-speeds']) {
        await runNativeM3Scenario(target)
        await runNativeReconnectScenario(target)
        await runNativeSwitchIsolationScenario(target)
      }
    } else if (values['native-failures']) {
      await runNativeFailures({ appUrl: app.url, browser })
    } else if (values['stream-speeds']) {
      await runNativeStreamSpeeds({ appUrl: app.url, browser })
      await runClashStreamSpeeds({ appUrl: app.url, browser })
    } else {
      await runM3MockProtocolSelfCheck()
      await runNativeStreamSpeeds({ appUrl: app.url, browser })
      await runClashStreamSpeeds({ appUrl: app.url, browser })
      await runDaeUdpIdleScenario({ appUrl: app.url, browser })
      await runUdpIdleScenario({ appUrl: app.url, browser })
      await runNativeM3Scenario({ appUrl: app.url, browser })
      await runNativeReconnectScenario({ appUrl: app.url, browser })
      await runNativeSwitchIsolationScenario({ appUrl: app.url, browser })
      await runClashM3Scenario({ appUrl: app.url, browser })
      await runRulesVisibilityScenario({ appUrl: app.url, browser })
    }
  } finally {
    browser.close()
    await chrome.close()
    await app.close()
  }
}

const failed = results.filter((item) => !item.ok)
console.log(`\n${results.length - failed.length}/${results.length} 条断言通过`)

if (failed.length) {
  process.exitCode = 1
}
