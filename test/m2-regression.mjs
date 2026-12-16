/*
 * M2 本地模拟回归：sing-box 原生 gRPC-Web / grpc-websockets 与两条 Clash 路径。
 *
 * 入口：
 *   node test/m2-regression.mjs            # 直接由 Vite 加载真实源码（默认）
 *   node test/m2-regression.mjs --dist     # 01 构建 dist 后对构建产物运行
 *   node test/m2-regression.mjs --dist --mobile # 390 × 844，使用节点页快捷切换
 *   node test/m2-regression.mjs --mock-only # 只自检本地模拟服务协议（无需浏览器）
 *
 * 全程只使用本地合成数据、一次性 headless 浏览器与 127.0.0.1 模拟服务；
 * 页面脚本层与 Chrome DNS 层双重拦截外部网络，不接触真实内核、订阅、日志、凭据或更新源。 *
 * 面板更新查询：默认按禁查（VITE_NODEKEEP_UPDATE 未设为 nodekeep）断言严格零查询；
 * 对启用构建（--dist 指向 VITE_NODEKEEP_UPDATE=nodekeep 的产物）运行时，须以同样的环境变量启动本脚本。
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
import {
  SERVICE_PATH,
  createSingboxMockServer,
  decodeGroups,
  decodeGrpcWebBody,
  decodeOutboundList,
  decodeVersion,
  encodeEmpty,
  encodeGrpcEnvelope,
  encodeSelectOutboundRequest,
} from './lib/singbox-mock.mjs'
import { serveDirectory } from './lib/static-server.mjs'

const UPDATE_ENABLED = process.env.VITE_NODEKEEP_UPDATE === 'nodekeep'

const { values } = parseArgs({
  options: {
    dist: { type: 'boolean', default: false },
    mobile: { type: 'boolean', default: false },
    headful: { type: 'boolean', default: false },
    'mock-only': { type: 'boolean', default: false },
  },
})

const REPO_ROOT = fileURLToPath(new URL('..', import.meta.url))
const DIST_DIR = join(REPO_ROOT, 'dist')
const packageJson = JSON.parse(await readFile(join(REPO_ROOT, 'package.json'), 'utf8'))
const APP_VERSION = packageJson.version
const MOCK_ONLY = values['mock-only']
const SOURCE_MODE = !values.dist

const results = []
const check = (name, ok, detail = '') => {
  results.push({ name, ok })
  console.log(`  ${ok ? '✓' : '✗'} ${name}${detail ? `  ${detail}` : ''}`)
}
const section = (title) => console.log(`\n${title}`)

const now = new Date().toISOString()

// ---------- 本地 Clash 模拟服务（两条 Clash 路径） ----------
const createClashFixture = (groupName = 'ClashGroup', initial = 'Node-A') => ({
  proxies: {
    GLOBAL: {
      name: 'GLOBAL',
      type: 'Selector',
      now: groupName,
      all: [groupName, 'Node-A', 'Node-B', 'DIRECT'],
      history: [],
      alive: true,
    },
    [groupName]: {
      name: groupName,
      type: 'Selector',
      now: initial,
      all: ['Node-A', 'Node-B', 'DIRECT'],
      history: [{ time: now, delay: 80 }],
      alive: true,
      udp: true,
      hidden: false,
    },
    'Node-A': {
      name: 'Node-A',
      type: 'Vmess',
      history: [{ time: now, delay: 50 }],
      alive: true,
      udp: true,
    },
    'Node-B': {
      name: 'Node-B',
      type: 'Vmess',
      history: [{ time: now, delay: 120 }],
      alive: true,
      udp: true,
    },
    DIRECT: { name: 'DIRECT', type: 'Direct', history: [], alive: true, udp: true },
  },
})

const clashConfig = {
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
    req.on('data', (chunk) => {
      body += chunk
    })
    req.on('end', () => {
      try {
        resolve(body ? JSON.parse(body) : {})
      } catch {
        resolve({})
      }
    })
  })

const createClashMock = async ({
  version = { version: 'v1.19.0', meta: true },
  groupName = 'ClashGroup',
  initial = 'Node-A',
} = {}) => {
  const fixture = createClashFixture(groupName, initial)
  const state = { requests: [], writes: [], proxies: fixture.proxies, sockets: new Set() }
  const CORS = {
    'access-control-allow-origin': '*',
    'access-control-allow-headers': '*',
    'access-control-allow-methods': '*',
  }

  const json = (res, body, status = 200) => {
    res.writeHead(status, { 'content-type': 'application/json', ...CORS })
    res.end(JSON.stringify(body))
  }

  const server = createServer(async (req, res) => {
    const url = new URL(req.url, 'http://localhost')

    if (req.method === 'OPTIONS') {
      res.writeHead(204, CORS)
      res.end()
      return
    }

    const record = {
      method: req.method,
      path: url.pathname,
      search: url.search,
      authorization: req.headers.authorization || '',
      body: null,
    }

    state.requests.push(record)

    if (url.pathname === '/version') return json(res, version)
    if (url.pathname === '/configs') return json(res, clashConfig)
    if (url.pathname === '/proxies') return json(res, { proxies: state.proxies })
    if (url.pathname === '/providers/proxies') return json(res, { providers: {} })
    if (url.pathname === '/providers/rules') return json(res, { providers: {} })
    if (url.pathname === '/rules') return json(res, { rules: [] })
    if (url.pathname === '/storage/zashboard') return json(res, {})
    if (url.pathname.startsWith(`${SERVICE_PATH}/`)) {
      return json(res, {}, 404)
    }

    if (url.pathname.startsWith('/proxies/') && req.method === 'PUT') {
      const group = decodeURIComponent(url.pathname.slice('/proxies/'.length))
      const payload = await readBody(req)

      record.body = payload
      state.writes.push(record)

      if (state.proxies[group] && typeof payload.name === 'string') {
        state.proxies[group].now = payload.name
      }
      return json(res, {})
    }

    if (req.method !== 'GET' && req.method !== 'HEAD') {
      const payload = await readBody(req)

      record.body = payload
      state.writes.push(record)
    }
    return json(res, {})
  })

  server.on('upgrade', (req, socket) => {
    state.sockets.add(socket)
    socket.on('close', () => state.sockets.delete(socket))
    socket.on('error', () => state.sockets.delete(socket))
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
    groupName,
    close: () =>
      new Promise((resolve) => {
        for (const socket of state.sockets) socket.destroy()
        state.sockets.clear()
        server.closeAllConnections?.()
        server.close(resolve)
      }),
  }
}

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
      return Promise.reject(new TypeError('M2 test blocked default 127.0.0.1:9090 probe'))
    }
    if (!isLocal(url)) {
      const method = init?.method || (typeof input === 'object' ? input?.method : '') || 'GET'
      window.__m2External.push({ kind: 'fetch', url: url.href, method })
      const fake = fakeResponse(url)
      if (fake) return Promise.resolve(fake)
      return Promise.reject(new TypeError('M2 test blocked external fetch: ' + url.href))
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

const openAppPage = async ({ browser, appUrl, seedEntries, hash = '' }) => {
  const page = await browser.newPage(
    values.mobile ? { width: 390, height: 844, mobile: true } : { width: 1440, height: 980 },
  )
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

const startSourceApp = async () => {
  const port = await findFreePort()
  const cacheDir = await mkdtemp(join(tmpdir(), 'zashboard-m2-vite-'))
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
      __COMMIT_ID__: JSON.stringify('m2-test'),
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
  const userDataDir = await mkdtemp(join(tmpdir(), 'zashboard-m2-browser-'))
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

const clickGroupNode = async (page, groupName, nodeName) => {
  const selector = `[data-group-name=${JSON.stringify(groupName)}]`
  const result = await page.evaluate(`(() => {
    const root = document.querySelector(${JSON.stringify(selector)})
    if (!root) return 'missing-group'
    const cards = [...root.querySelectorAll('.proxies-scrollable-parent [data-index] > div')]
    const target = cards.find((el) => (el.innerText || '').split('\\n')[0].trim() === ${JSON.stringify(nodeName)})
    if (!target) return 'missing-node:' + cards.map((el) => (el.innerText || '').split('\\n')[0].trim()).join(',')
    target.click()
    return 'clicked'
  })()`)

  return result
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

// ---------- 场景 1：模拟服务协议自检（Node） ----------
const runMockProtocolSelfCheck = async () => {
  section('本地模拟服务协议自检（gRPC-Web + grpc-websockets）')
  const mock = await createSingboxMockServer({ authToken: 'mock-secret' })
  try {
    const versionResponse = await rawGrpcWebRequest(mock.url, 'GetVersion', encodeEmpty(), {
      authorization: 'Bearer mock-secret',
    })
    const version = decodeVersion(versionResponse.decoded.messages[0] ?? Buffer.alloc(0))

    check(
      'gRPC-Web GetVersion 返回 Version 与成功 trailer',
      version.version === '1.12.0' &&
        version.apiVersion === 1 &&
        versionResponse.decoded.trailer['grpc-status'] === '0',
      `version=${version.version} apiVersion=${version.apiVersion} trailer=${versionResponse.decoded.trailer['grpc-status']}`,
    )

    const unauthorized = await rawGrpcWebRequest(mock.url, 'GetVersion', encodeEmpty(), {
      authorization: 'Bearer wrong-secret',
    })
    check(
      'gRPC-Web 错误凭据返回 Unauthenticated(16)',
      unauthorized.headers.get('grpc-status') === '16' &&
        unauthorized.decoded.messages.length === 0,
      `grpc-status=${unauthorized.headers.get('grpc-status')}`,
    )

    mock.state.control.delayMs = 400
    const controller = new AbortController()
    const abortedAt = setTimeout(() => controller.abort(), 80)
    let timedOut = false

    try {
      await rawGrpcWebRequest(mock.url, 'GetVersion', encodeEmpty(), {
        authorization: 'Bearer mock-secret',
        signal: controller.signal,
      })
    } catch {
      timedOut = true
    } finally {
      clearTimeout(abortedAt)
      mock.state.control.delayMs = 0
    }

    const abortedRecorded =
      (await waitFor(() => mock.state.getVersionRequests.some((item) => item.aborted === true), {
        timeout: 2000,
        interval: 50,
      })) !== null
    check('gRPC-Web GetVersion 慢响应可被取消且服务端记录中止', timedOut && abortedRecorded)

    const groupsWs = await openRawGrpcWebSocket({
      wsUrl: mock.wsUrl,
      method: 'SubscribeGroups',
      authorization: 'Bearer mock-secret',
    })
    const outboundsWs = await openRawGrpcWebSocket({
      wsUrl: mock.wsUrl,
      method: 'SubscribeOutbounds',
      authorization: 'Bearer mock-secret',
    })

    await Promise.all([groupsWs.opened, outboundsWs.opened])
    const firstGroupsRaw = await groupsWs.waitForMessage(1)
    const firstOutboundsRaw = await outboundsWs.waitForMessage(1)
    const groups = firstGroupsRaw ? decodeGroups(firstGroupsRaw) : []
    const outbounds = firstOutboundsRaw ? decodeOutboundList(firstOutboundsRaw) : []

    check(
      'grpc-websockets SubscribeGroups 返回分组快照',
      groups.length === 2 &&
        groups[0].tag === 'Proxy' &&
        groups[0].selectable === true &&
        groups[0].selected === 'Node-A' &&
        groups[1].tag === 'Auto' &&
        groups[1].selectable === false,
      `groups=${groups.map((g) => `${g.tag}:${g.selected}`).join(',')}`,
    )
    check(
      'grpc-websockets SubscribeOutbounds 返回出站快照',
      outbounds.length === 3 &&
        outbounds[0].tag === 'Node-A' &&
        outbounds[0].urlTestDelay === 55 &&
        outbounds[1].tag === 'Node-B' &&
        outbounds[1].urlTestDelay === 142,
      `outbounds=${outbounds.map((o) => `${o.tag}:${o.urlTestDelay}`).join(',')}`,
    )

    const selectResponse = await rawGrpcWebRequest(
      mock.url,
      'SelectOutbound',
      encodeSelectOutboundRequest({ groupTag: 'Proxy', outboundTag: 'Node-B' }),
      { authorization: 'Bearer mock-secret' },
    )
    await waitForMessageWithTimeout(groupsWs, 2, 2000)
    const secondGroupsRaw = groupsWs.messages[1]
    const secondGroups = secondGroupsRaw ? decodeGroups(secondGroupsRaw) : []
    const confirmedGroup = secondGroups.find((g) => g.tag === 'Proxy')

    check(
      'SelectOutbound 成功后通过订阅推送确认 selected=Node-B',
      selectResponse.headers.get('grpc-status') === null &&
        selectResponse.decoded.trailer['grpc-status'] === '0' &&
        confirmedGroup?.selected === 'Node-B' &&
        mock.state.groups.find((g) => g.tag === 'Proxy')?.selected === 'Node-B',
      `selected=${confirmedGroup?.selected}`,
    )

    groupsWs.close()
    outboundsWs.close()

    const badWs = await openRawGrpcWebSocket({
      wsUrl: mock.wsUrl,
      method: 'SubscribeGroups',
      authorization: 'Bearer wrong-secret',
    })
    await badWs.opened
    const authTrailer = await waitFor(
      () => badWs.trailerFrames.find((text) => text.includes('grpc-status: 16')),
      { timeout: 3000, interval: 50 },
    )
    check('grpc-websockets 错误凭据返回 grpc-status 16 并拒绝订阅', authTrailer !== null)
    badWs.close()
    await sleep(100)
  } finally {
    await mock.close()
  }
}

const waitForMessageWithTimeout = async (wsClient, count, timeoutMs) => {
  const message = await wsClient.waitForMessage(count, timeoutMs)
  return message
}

// ---------- 场景 2：GetVersion 认证/超时与错误认证不入库 ----------
const runProbeScenarios = async ({ appUrl, browser }) => {
  section('GetVersion：认证错误、超时与错误认证不入库')
  const mock = await createSingboxMockServer({ authToken: 'good-secret' })
  let page
  let setupPage

  try {
    if (SOURCE_MODE) {
      page = await openAppPage({
        browser,
        appUrl,
        hash: '#/setup',
        seedEntries: {
          'config/auto-ip-check': 'false',
          'config/check-upgrade-core': 'false',
        },
      })

      const probe = async (password, timeout) =>
        await page.evaluateJson(`import('/src/assembly/probe.ts').then(async ({ probeBackend }) => {
          const result = await probeBackend(
            {
              uuid: '',
              type: 'singbox',
              protocol: 'http',
              host: '127.0.0.1',
              port: ${JSON.stringify(String(mock.port))},
              secondaryPath: '',
              password: ${JSON.stringify(password)},
            },
            ${timeout},
          )
          return JSON.stringify(result)
        })`)

      const unauthorized = await probe('wrong-secret', 2000)
      const unauthorizedRecorded = mock.state.getVersionRequests.some(
        (item) => item.authorization === 'Bearer wrong-secret',
      )

      check(
        '原生探活：错误认证分类为 unauthorized',
        unauthorized.ok === false && unauthorized.kind === 'unauthorized' && unauthorizedRecorded,
        `ok=${unauthorized.ok} kind=${unauthorized.kind}`,
      )

      const ok = await probe('good-secret', 2000)
      check(
        '原生探活：正确凭据 GetVersion 成功',
        ok.ok === true &&
          mock.state.getVersionRequests.some((item) => item.authorization === 'Bearer good-secret'),
        `ok=${ok.ok} latency=${ok.latency}`,
      )

      mock.state.control.delayMs = 800
      const startedAt = Date.now()
      const timeout = await probe('good-secret', 220)
      const elapsed = Date.now() - startedAt
      mock.state.control.delayMs = 0
      const aborted = await waitFor(
        () => mock.state.getVersionRequests.some((item) => item.aborted === true),
        { timeout: 2000, interval: 50 },
      )

      check(
        '原生探活：GetVersion 超时分类为 timeout 且及时中止',
        timeout.ok === false && timeout.kind === 'timeout' && elapsed < 1200 && aborted !== null,
        `ok=${timeout.ok} kind=${timeout.kind} elapsed=${elapsed}ms`,
      )
    } else {
      // dist 黑盒：走设置页 URL 自动登录，验证错误凭据不入库；超时走同一入口等待探测超时。
      setupPage = await openAppPage({
        browser,
        appUrl,
        hash: `#/setup?hostname=127.0.0.1&port=${mock.port}&type=singbox-grpc&secret=wrong-secret`,
        seedEntries: {
          'config/auto-ip-check': 'false',
          'config/check-upgrade-core': 'false',
        },
      })
      await waitFor(
        () =>
          mock.state.getVersionRequests.some(
            (item) => item.authorization === 'Bearer wrong-secret',
          ),
        { timeout: 10000, interval: 100 },
      )
      await sleep(1200)
      const stored = await setupPage.evaluate(`localStorage.getItem('setup/api-list')`)
      const active = await setupPage.evaluate(`localStorage.getItem('setup/active-uuid')`)
      const route = await setupPage.evaluate(`location.hash.split('?')[0]`)

      check(
        'dist 原生设置页：错误认证不入库并停留设置页',
        (stored === null || JSON.parse(stored).length === 0) &&
          (active === null || active === '') &&
          route.includes('setup'),
        `entries=${stored === null ? 0 : JSON.parse(stored).length} activeSet=${Boolean(active)} route=${route}`,
      )
      assert.equal((await checkPage(setupPage)).length, 0)
      await setupPage.close()
      setupPage = null

      mock.state.getVersionRequests = []
      mock.state.control.delayMs = 12000
      setupPage = await openAppPage({
        browser,
        appUrl,
        hash: `#/setup?hostname=127.0.0.1&port=${mock.port}&type=singbox-grpc&secret=good-secret`,
        seedEntries: {
          'config/auto-ip-check': 'false',
          'config/check-upgrade-core': 'false',
        },
      })
      await waitFor(
        () =>
          mock.state.getVersionRequests.some((item) => item.authorization === 'Bearer good-secret'),
        { timeout: 10000, interval: 100 },
      )
      const aborted = await waitFor(
        () => mock.state.getVersionRequests.some((item) => item.aborted === true),
        { timeout: 15000, interval: 200 },
      )
      mock.state.control.delayMs = 0
      await sleep(500)
      const storedAfterTimeout = await setupPage.evaluate(`localStorage.getItem('setup/api-list')`)
      const routeAfterTimeout = await setupPage.evaluate(`location.hash.split('?')[0]`)

      check(
        'dist 原生设置页：GetVersion 超时不入库并停留设置页',
        aborted !== null &&
          (storedAfterTimeout === null || JSON.parse(storedAfterTimeout).length === 0) &&
          routeAfterTimeout.includes('setup'),
        `aborted=${aborted !== null} entries=${storedAfterTimeout === null ? 0 : JSON.parse(storedAfterTimeout).length}`,
      )
    }

    // 错误认证不入库：无论是源码还是 dist 都走真实设置页 URL 登录路径
    if (SOURCE_MODE) {
      if (!setupPage) {
        setupPage = await openAppPage({
          browser,
          appUrl,
          hash: `#/setup?hostname=127.0.0.1&port=${mock.port}&type=singbox-grpc&secret=wrong-secret`,
          seedEntries: {
            'config/auto-ip-check': 'false',
            'config/check-upgrade-core': 'false',
          },
        })
      }
      await waitFor(
        () =>
          mock.state.getVersionRequests.some(
            (item) => item.authorization === 'Bearer wrong-secret',
          ),
        { timeout: 10000, interval: 100 },
      )
      await sleep(1000)
      const stored = await setupPage.evaluate(`localStorage.getItem('setup/api-list')`)
      const active = await setupPage.evaluate(`localStorage.getItem('setup/active-uuid')`)
      const route = await setupPage.evaluate(`location.hash.split('?')[0]`)

      check(
        '错误认证（原生 URL 登录）不写入后端列表且停留设置页',
        (stored === null || JSON.parse(stored).length === 0) &&
          (active === null || active === '') &&
          route.includes('setup'),
        `entries=${stored === null ? 0 : JSON.parse(stored).length} activeSet=${Boolean(active)} route=${route}`,
      )
    }

    const external = [...(page ? await checkPage(page) : []), ...(await checkPage(setupPage))]
    check('GetVersion 场景无外部网络请求', external.length === 0, describeExternal(external))
  } finally {
    if (page) await page.close()
    if (setupPage) await setupPage.close()
    await mock.close()
  }
}

// ---------- 场景 3：原生订阅与 SelectOutbound 全链路 ----------
const runNativeSessionScenario = async ({ appUrl, browser }) => {
  section('原生订阅、SelectOutbound 回读、只读组与失败/未确认')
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
            uuid: 'native-1',
            type: 'singbox',
            protocol: 'http',
            host: '127.0.0.1',
            port: String(mock.port),
            secondaryPath: '',
            password: 'native-secret',
            label: 'Native 1',
          },
        ]),
        'setup/active-uuid': 'native-1',
        'config/auto-ip-check': 'false',
        'config/check-upgrade-core': 'false',
        'config/auto-upgrade-core': 'false',
      },
    })

    const proxyGroupReady = await waitGroupVisible(page, 'Proxy')
    if (proxyGroupReady === null) {
      const diagnostic = await page.evaluateJson(`JSON.stringify({
        hash: location.hash,
        text: document.body.innerText.slice(0, 240),
        errors: window.__m2Errors ?? [],
      })`)
      const safeRequests = mock.state.requests.map((item) => ({
        method: item.method,
        path: item.path,
        grpcMethod: item.grpcMethod,
        status: item.status,
        authError: item.authError === true,
      }))
      console.log(
        `  ! 原生代理页诊断: ${JSON.stringify(diagnostic)} requests=${JSON.stringify(safeRequests)} ws=${JSON.stringify(
          mock.state.wsConnections.map((item) => ({
            method: item.method,
            protocol: item.protocol,
            status: item.status,
            authError: item.authError === true,
          })),
        )} subs=${JSON.stringify({
          groups: mock.activeSubscriptions('SubscribeGroups'),
          outbounds: mock.activeSubscriptions('SubscribeOutbounds'),
        })}`,
      )
    }
    assert.notEqual(proxyGroupReady, null, '原生代理组未渲染')
    assert.notEqual(await waitGroupVisible(page, 'Auto'), null, '只读组未渲染')

    const groupsSubscribed = await waitForActiveSubscriptions(mock, 'SubscribeGroups', 1)
    const outboundsSubscribed = await waitForActiveSubscriptions(mock, 'SubscribeOutbounds', 1)
    const authed = mock.state.wsConnections.filter((item) =>
      item.method === 'SubscribeGroups' || item.method === 'SubscribeOutbounds'
        ? item.authorization === 'Bearer native-secret' && item.protocol === 'grpc-websockets'
        : false,
    )

    check(
      'SubscribeGroups + SubscribeOutbounds 各建立一条带 Bearer 的 grpc-websockets 订阅',
      groupsSubscribed !== null &&
        outboundsSubscribed !== null &&
        authed.length === 2 &&
        mock.subscriptionTotal('SubscribeGroups') === 1 &&
        mock.subscriptionTotal('SubscribeOutbounds') === 1,
      `groups=${mock.activeSubscriptions('SubscribeGroups')} outbounds=${mock.activeSubscriptions('SubscribeOutbounds')} authed=${authed.length}`,
    )

    assert.equal(await expandGroup(page, 'Proxy'), true, 'Proxy 组无法展开')
    assert.notEqual(
      await waitFor(async () => (await activeNodeInGroup(page, 'Proxy')) === 'Node-A', {
        timeout: 8000,
        interval: 120,
      }),
      null,
      '初始选中节点不是 Node-A',
    )

    const initialSent = await waitFor(
      () =>
        mock.state.initialSends.SubscribeGroups >= 1 &&
        mock.state.initialSends.SubscribeOutbounds >= 1,
      { timeout: 5000, interval: 100 },
    )
    check(
      'SubscribeGroups 与 SubscribeOutbounds 初始快照均已发送',
      initialSent !== null,
      `groupsSent=${mock.state.initialSends.SubscribeGroups} outboundsSent=${mock.state.initialSends.SubscribeOutbounds}`,
    )

    if (SOURCE_MODE) {
      const proxyState = await page.evaluateJson(
        `import('/src/assembly/proxies/state.ts').then((m) => JSON.stringify({
          keys: Object.keys(m.proxyMap.value),
          delay: m.proxyMap.value['Node-A']?.history?.[0]?.delay ?? 0,
        }))`,
      )
      check(
        'SubscribeOutbounds 的出站数据写入代理状态（Node-A 延迟 55，含 DIRECT）',
        proxyState.delay === 55 && proxyState.keys.includes('DIRECT'),
        `delay=${proxyState.delay} hasDirect=${proxyState.keys.includes('DIRECT')}`,
      )
    }

    // SelectOutbound 成功 + 订阅回读确认
    const clickSuccess = await clickGroupNode(page, 'Proxy', 'Node-B')
    const selectSuccessRequested = await waitFor(
      () =>
        mock.state.selectRequests.some(
          (item) =>
            item.groupTag === 'Proxy' &&
            item.outboundTag === 'Node-B' &&
            item.result === 'confirmed',
        ),
      { timeout: 5000, interval: 100 },
    )
    const uiConfirmed = await waitFor(
      async () => (await activeNodeInGroup(page, 'Proxy')) === 'Node-B',
      { timeout: 8000, interval: 120 },
    )
    const mockConfirmed =
      mock.state.groups.find((item) => item.tag === 'Proxy')?.selected === 'Node-B'
    check(
      'SelectOutbound 成功：RPC 确认、订阅推送回读且 UI 显示 Node-B',
      clickSuccess === 'clicked' &&
        selectSuccessRequested !== null &&
        uiConfirmed !== null &&
        mockConfirmed &&
        mock.state.pushCounts.SubscribeGroups >= 1,
      `click=${clickSuccess} pushes=${mock.state.pushCounts.SubscribeGroups}`,
    )

    // 只读组：点击不应发 SelectOutbound，状态保持原值
    assert.equal(await expandGroup(page, 'Auto'), true, 'Auto 组无法展开')
    assert.notEqual(
      await waitFor(async () => (await activeNodeInGroup(page, 'Auto')) === 'Node-A', {
        timeout: 8000,
        interval: 120,
      }),
      null,
      '只读组初始选中节点不是 Node-A',
    )
    const clickReadonly = await clickGroupNode(page, 'Auto', 'Node-B')
    await sleep(500)
    const readonlyRequests = mock.state.selectRequests.filter((item) => item.groupTag === 'Auto')
    const readonlyStillA = (await activeNodeInGroup(page, 'Auto')) === 'Node-A'
    const readonlyMockSelected =
      mock.state.groups.find((item) => item.tag === 'Auto')?.selected === 'Node-A'

    check(
      '只读组不可选择：点击不发送 SelectOutbound 且状态不变',
      clickReadonly === 'clicked' &&
        readonlyRequests.length === 0 &&
        readonlyStillA &&
        readonlyMockSelected,
      `click=${clickReadonly} requests=${readonlyRequests.length}`,
    )

    if (SOURCE_MODE) {
      const driverReject =
        await page.evaluate(`import('/src/assembly/driver/index.ts').then(async ({ driver }) => {
        try {
          await driver().proxies.select('Auto', 'Node-B')
          return 'resolved'
        } catch (error) {
          return 'rejected:' + (error instanceof Error ? error.message : String(error))
        }
      })`)
      const readonlyAfterDriver = mock.state.selectRequests.filter(
        (item) => item.groupTag === 'Auto',
      )
      check(
        '只读组直调 driver.select 被拒绝且不发 RPC',
        driverReject.startsWith('rejected:') && readonlyAfterDriver.length === 0,
        `result=${driverReject}`,
      )
    }

    // 失败：不保留假状态
    mock.state.control.selectMode = 'failure'
    assert.equal(await expandGroup(page, 'Proxy'), true)
    const clickFailure = await clickGroupNode(page, 'Proxy', 'Node-A')
    const failureRequested = await waitFor(
      () =>
        mock.state.selectRequests.some(
          (item) =>
            item.groupTag === 'Proxy' && item.outboundTag === 'Node-A' && item.result === 'failure',
        ),
      { timeout: 5000, interval: 100 },
    )
    await sleep(500)
    const uiAfterFailure = await activeNodeInGroup(page, 'Proxy')
    const mockAfterFailure = mock.state.groups.find((item) => item.tag === 'Proxy')?.selected
    const pendingAfterFailure = await page.evaluate(
      `document.querySelectorAll('[data-group-name="Proxy"] [aria-busy="true"]').length`,
    )

    check(
      'SelectOutbound 失败：UI 与后端状态保持 Node-B，不保留假状态或悬挂态',
      clickFailure === 'clicked' &&
        failureRequested !== null &&
        uiAfterFailure === 'Node-B' &&
        mockAfterFailure === 'Node-B' &&
        pendingAfterFailure === 0,
      `ui=${uiAfterFailure} mock=${mockAfterFailure} pending=${pendingAfterFailure}`,
    )

    // 未确认：RPC 成功但订阅不推送确认，超时后也不能保留假状态
    mock.state.control.selectMode = 'unconfirmed'
    let confirmTimeout = 5500

    if (SOURCE_MODE) {
      const timeout = await page.evaluate(
        `import('/src/assembly/driver/singbox.ts').then((m) => m.SELECT_CONFIRM_TIMEOUT)`,
      )

      if (typeof timeout === 'number') confirmTimeout = timeout + 400
    }

    const clickUnconfirmed = await clickGroupNode(page, 'Proxy', 'Node-A')
    const unconfirmedRequested = await waitFor(
      () =>
        mock.state.selectRequests.some(
          (item) =>
            item.groupTag === 'Proxy' &&
            item.outboundTag === 'Node-A' &&
            item.result === 'unconfirmed',
        ),
      { timeout: 5000, interval: 100 },
    )
    await sleep(confirmTimeout)

    const uiAfterUnconfirmed = await activeNodeInGroup(page, 'Proxy')
    const mockAfterUnconfirmed = mock.state.groups.find((item) => item.tag === 'Proxy')?.selected
    const pendingAfterUnconfirmed = await page.evaluate(
      `document.querySelectorAll('[data-group-name="Proxy"] [aria-busy="true"]').length`,
    )

    check(
      'SelectOutbound 未确认：等待确认超时后仍保持 Node-B，不保留假状态或悬挂态',
      clickUnconfirmed === 'clicked' &&
        unconfirmedRequested !== null &&
        uiAfterUnconfirmed === 'Node-B' &&
        mockAfterUnconfirmed === 'Node-B' &&
        pendingAfterUnconfirmed === 0,
      `ui=${uiAfterUnconfirmed} mock=${mockAfterUnconfirmed} pending=${pendingAfterUnconfirmed} wait=${confirmTimeout}ms`,
    )

    mock.state.control.selectMode = 'confirm'

    const retry = await clickGroupNode(page, 'Proxy', 'Node-A')
    const recovered = await waitFor(
      async () => (await activeNodeInGroup(page, 'Proxy')) === 'Node-A',
      { timeout: 5000 },
    )
    check(
      '未确认超时后可再次选择且服务端确认',
      retry === 'clicked' &&
        recovered !== null &&
        mock.state.groups.find((item) => item.tag === 'Proxy')?.selected === 'Node-A',
    )
    await page.evaluate("location.hash = '#/settings?section=backendSettings'")
    const versionShown = await waitFor(
      () =>
        page.evaluate(`(() => {
      const section = document.querySelector('[data-setting-key="backendSettings.backendSwitch"]')
      return section?.innerText.includes('API v1') && section.innerText.includes('1.12.0')
    })()`),
      { timeout: 4500 },
    )
    check('原生后端展示实际版本与 API v1', versionShown !== null)
    await page.evaluate("location.hash = '#/rules'")
    const redirected = await waitFor(() => page.evaluate("location.hash.startsWith('#/proxies')"), {
      timeout: 5000,
    })
    check('原生后端直达规则页回到节点页', redirected !== null)
    const external = await checkPage(page)
    check('原生代理场景无外部网络请求', external.length === 0, describeExternal(external))
  } finally {
    if (page) await page.close()
    await mock.close()
  }
}

// ---------- 场景 4：切换原生后端无残留/重复订阅 ----------
const runNativeSwitchScenario = async ({ appUrl, browser }) => {
  section('原生后端 A → B → A：无残留、无重复订阅')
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
            uuid: 'a',
            type: 'singbox',
            protocol: 'http',
            host: '127.0.0.1',
            port: String(mockA.port),
            secondaryPath: '',
            password: 'secret-a',
            label: 'Backend A',
          },
          {
            uuid: 'b',
            type: 'singbox',
            protocol: 'http',
            host: '127.0.0.1',
            port: String(mockB.port),
            secondaryPath: '',
            password: 'secret-b',
            label: 'Backend B',
          },
        ]),
        'setup/active-uuid': 'a',
        'config/auto-ip-check': 'false',
        'config/check-upgrade-core': 'false',
        'config/auto-upgrade-core': 'false',
      },
    })

    assert.notEqual(await waitGroupVisible(page, 'AGroup'), null, '后端 A 的组未渲染')
    assert.notEqual(await waitForActiveSubscriptions(mockA, 'SubscribeGroups', 1), null)
    assert.notEqual(await waitForActiveSubscriptions(mockA, 'SubscribeOutbounds', 1), null)
    check(
      '后端 A 初始订阅各 1 条',
      mockA.activeSubscriptions('SubscribeGroups') === 1 &&
        mockA.activeSubscriptions('SubscribeOutbounds') === 1 &&
        mockA.subscriptionTotal('SubscribeGroups') === 1 &&
        mockA.subscriptionTotal('SubscribeOutbounds') === 1,
    )

    await switchBackendViaUi(page, 'Backend A', 'Backend B')
    assert.notEqual(await waitGroupVisible(page, 'BGroup'), null, '后端 B 的组未渲染')
    assert.notEqual(await waitForActiveSubscriptions(mockB, 'SubscribeGroups', 1), null)
    assert.notEqual(await waitForActiveSubscriptions(mockB, 'SubscribeOutbounds', 1), null)
    const aClosedGroups = await waitForActiveSubscriptions(mockA, 'SubscribeGroups', 0)
    const aClosedOutbounds = await waitForActiveSubscriptions(mockA, 'SubscribeOutbounds', 0)
    await sleep(800)

    const groupsAfterAB = await getGroupNames(page)
    check(
      '切换到 B：A 订阅全部关闭且无残留 UI，B 各 1 条订阅且旧会话不再订阅',
      aClosedGroups !== null &&
        aClosedOutbounds !== null &&
        mockA.activeSubscriptions('SubscribeGroups') === 0 &&
        mockA.activeSubscriptions('SubscribeOutbounds') === 0 &&
        mockA.subscriptionTotal('SubscribeGroups') === 1 &&
        mockA.subscriptionTotal('SubscribeOutbounds') === 1 &&
        mockB.activeSubscriptions('SubscribeGroups') === 1 &&
        mockB.activeSubscriptions('SubscribeOutbounds') === 1 &&
        groupsAfterAB.includes('BGroup') &&
        !groupsAfterAB.includes('AGroup'),
      `A=(${mockA.activeSubscriptions('SubscribeGroups')},${mockA.activeSubscriptions('SubscribeOutbounds')}) B=(${mockB.activeSubscriptions('SubscribeGroups')},${mockB.activeSubscriptions('SubscribeOutbounds')}) groups=${groupsAfterAB.join(',')}`,
    )

    // 在 B 上切换节点，只写 B
    assert.equal(await expandGroup(page, 'BGroup'), true, 'BGroup 无法展开')
    const clickB = await clickGroupNode(page, 'BGroup', 'Node-B')
    const bSelected = await waitFor(
      () =>
        mockB.state.selectRequests.some(
          (item) =>
            item.groupTag === 'BGroup' &&
            item.outboundTag === 'Node-B' &&
            item.result === 'confirmed',
        ),
      { timeout: 5000, interval: 100 },
    )
    check(
      '切换到 B 后 SelectOutbound 仅发往 B',
      clickB === 'clicked' && bSelected !== null && mockA.state.selectRequests.length === 0,
      `BSelects=${mockB.state.selectRequests.length} ASelects=${mockA.state.selectRequests.length}`,
    )

    // A → B → A
    await switchBackendViaUi(page, 'Backend B', 'Backend A')
    assert.notEqual(await waitGroupVisible(page, 'AGroup'), null, '切回后端 A 后组未渲染')
    assert.notEqual(await waitForActiveSubscriptions(mockA, 'SubscribeGroups', 1), null)
    assert.notEqual(await waitForActiveSubscriptions(mockA, 'SubscribeOutbounds', 1), null)
    const bClosedGroups = await waitForActiveSubscriptions(mockB, 'SubscribeGroups', 0)
    const bClosedOutbounds = await waitForActiveSubscriptions(mockB, 'SubscribeOutbounds', 0)
    await sleep(800)

    const groupsAfterABA = await getGroupNames(page)
    check(
      'A → B → A 切回：旧订阅关闭、A 仅保留新会话订阅、无重复/残留',
      bClosedGroups !== null &&
        bClosedOutbounds !== null &&
        mockB.activeSubscriptions('SubscribeGroups') === 0 &&
        mockB.activeSubscriptions('SubscribeOutbounds') === 0 &&
        mockB.subscriptionTotal('SubscribeGroups') === 1 &&
        mockB.subscriptionTotal('SubscribeOutbounds') === 1 &&
        mockA.activeSubscriptions('SubscribeGroups') === 1 &&
        mockA.activeSubscriptions('SubscribeOutbounds') === 1 &&
        mockA.subscriptionTotal('SubscribeGroups') === 2 &&
        mockA.subscriptionTotal('SubscribeOutbounds') === 2 &&
        groupsAfterABA.includes('AGroup') &&
        !groupsAfterABA.includes('BGroup'),
      `A active=(${mockA.activeSubscriptions('SubscribeGroups')},${mockA.activeSubscriptions('SubscribeOutbounds')}) total=(${mockA.subscriptionTotal('SubscribeGroups')},${mockA.subscriptionTotal('SubscribeOutbounds')}) groups=${groupsAfterABA.join(',')}`,
    )

    const external = await checkPage(page)
    check('原生切换场景无外部网络请求', external.length === 0, describeExternal(external))
  } finally {
    if (page) await page.close()
    await Promise.all([mockA.close(), mockB.close()])
  }
}

// ---------- 场景 5：两条 Clash 路径 PUT 与 GET 回读 ----------
const runClashPathScenarios = async ({ appUrl, browser }) => {
  section('两条 Clash 路径：PUT 切换与 GET 回读')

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
    const mock = await createClashMock({
      version: variant.version,
      groupName: variant.groupName,
      initial: 'Node-A',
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
              uuid: `clash-${variant.groupName}`,
              type: 'clash',
              protocol: 'http',
              host: '127.0.0.1',
              port: String(mock.port),
              secondaryPath: '',
              password: '',
              label: variant.name,
            },
          ]),
          'setup/active-uuid': `clash-${variant.groupName}`,
          'config/auto-ip-check': 'false',
          'config/check-upgrade-core': 'false',
          'config/auto-upgrade-core': 'false',
        },
      })

      assert.notEqual(
        await waitGroupVisible(page, variant.groupName),
        null,
        `${variant.name} 组未渲染`,
      )
      assert.equal(await expandGroup(page, variant.groupName), true, `${variant.name} 组无法展开`)
      await waitFor(async () => (await activeNodeInGroup(page, variant.groupName)) === 'Node-A', {
        timeout: 8000,
        interval: 120,
      })

      const click = await clickGroupNode(page, variant.groupName, 'Node-B')
      const putRecorded = await waitFor(
        () =>
          mock.state.writes.some(
            (item) =>
              item.method === 'PUT' &&
              item.path === `/proxies/${variant.groupName}` &&
              item.body?.name === 'Node-B',
          ),
        { timeout: 5000, interval: 100 },
      )
      const uiUpdated = await waitFor(
        async () => (await activeNodeInGroup(page, variant.groupName)) === 'Node-B',
        { timeout: 8000, interval: 120 },
      )

      const putIndex = mock.state.requests.findIndex(
        (item) => item.method === 'PUT' && item.path === `/proxies/${variant.groupName}`,
      )
      const getAfterPut = mock.state.requests
        .slice(putIndex + 1)
        .some((item) => item.method === 'GET' && item.path === '/proxies')

      check(
        `${variant.name}：PUT /proxies/{group} body.name 正确并 GET 回读 Node-B`,
        click === 'clicked' &&
          putRecorded !== null &&
          uiUpdated !== null &&
          getAfterPut &&
          mock.state.proxies[variant.groupName]?.now === 'Node-B',
        `click=${click} getAfterPut=${getAfterPut} mockNow=${mock.state.proxies[variant.groupName]?.now}`,
      )

      // 服务端状态改回 Node-A，刷新页面应通过 GET /proxies 回读为 Node-A
      mock.state.proxies[variant.groupName].now = 'Node-A'
      const requestsBeforeReload = mock.state.requests.length
      const beforeReload = await checkPage(page)
      check(
        UPDATE_ENABLED
          ? `${variant.name}：刷新前仅 Mihomo 可命中本地模拟的面板更新查询`
          : `${variant.name}：禁查时刷新前面板更新查询严格为零`,
        (UPDATE_ENABLED ? beforeReload.length <= 1 : beforeReload.length === 0) &&
          beforeReload.every(
            (item) =>
              variant.version.meta === true &&
              item.kind === 'fetch' &&
              item.method === 'GET' &&
              item.url === 'https://api.github.com/repos/suming1992/nodekeep/releases/latest',
          ),
        describeExternal(beforeReload),
      )
      await page.reload()
      const reloadReady = await waitFor(
        async () =>
          await page.evaluate(
            `location.origin === ${JSON.stringify(appUrl)} && !!document.querySelector('#app')?.children.length`,
          ),
        { timeout: 30000, interval: 100 },
      )
      assert.notEqual(reloadReady, null, `${variant.name} 刷新后应用未加载`)
      assert.notEqual(await waitGroupVisible(page, variant.groupName), null)
      assert.equal(await expandGroup(page, variant.groupName), true)
      const readbackA = await waitFor(
        async () => (await activeNodeInGroup(page, variant.groupName)) === 'Node-A',
        { timeout: 10000, interval: 120 },
      )
      const getAfterReload = mock.state.requests
        .slice(requestsBeforeReload)
        .some((item) => item.method === 'GET' && item.path === '/proxies')

      check(
        `${variant.name}：服务端变更后刷新页面通过 GET 回读新状态`,
        readbackA !== null && getAfterReload,
        `getCount=${mock.state.requests.filter((item) => item.method === 'GET' && item.path === '/proxies').length}`,
      )

      const external = await checkPage(page)
      check(`${variant.name}：无外部网络请求`, external.length === 0, describeExternal(external))
    } finally {
      if (page) await page.close()
      await mock.close()
    }
  }
}

// ---------- 主流程 ----------
if (MOCK_ONLY) {
  console.log('M2 回归来源: 模拟服务自检（--mock-only，不启动浏览器）')
  await runMockProtocolSelfCheck()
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
    console.log(`M2 回归来源: ${SOURCE_MODE ? '真实源码 (Vite dev)' : 'dist 构建产物'}`)
    await runMockProtocolSelfCheck()
    await runProbeScenarios({ appUrl: app.url, browser })
    await runNativeSessionScenario({ appUrl: app.url, browser })
    await runNativeSwitchScenario({ appUrl: app.url, browser })
    await runClashPathScenarios({ appUrl: app.url, browser })
  } finally {
    browser.close()
    await chrome.close()
    await app.close()
  }
}

const failed = results.filter((item) => !item.ok)
console.log(`\n${results.length - failed.length}/${results.length} 项通过`)

if (failed.length) {
  process.exitCode = 1
}
