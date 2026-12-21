// 日志同源回放夹具（#61）：同一份输入同时喂给 beta.8 基线与被测路径，逐项取快照比对。
//
// 基线：用 `git show 179e2c9:<path>` 取出 beta.8 已发布的 src/assembly/logs.ts、
//   src/assembly/driver/singbox-logs.ts、src/helper/log-wasm-bridge.ts 原文件，写入系统临时目录后加载。
// 被测：当前工作区的同名文件。src/assembly/log-buffer.ts 与 src/helper/search.ts 两端共用（本单不改它们）。
// 两端各自一套桩：设置/后端/会话/gRPC 流桩按实例隔离；vue、lodash 用仓库已安装版本；
// dayjs 用共享时钟。log-card-renderer：基线用桩（返回 undefined，即 beta.8 原 TS 逻辑）；
// 被测加载真实 src/components/logs/log-card-renderer.ts 与真实 log-card-render.wasm（架构师 8b92950e），
// 用最小 Vue 宿主挂载 provideLogCardRenderer 模拟日志页挂载/离页，统一 Rust 核心、筛选、统计、导出都走真实 WASM。
// 不联网、不连路由器，不启动任何进程（git show 除外）。
import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { readFile } from 'node:fs/promises'
import { registerHooks, stripTypeScriptTypes } from 'node:module'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

export const repo = fileURLToPath(new URL('../..', import.meta.url))
export const BASELINE_COMMIT = '179e2c9ce34185d0c0a513f50399ce412d009cf2'
const repoUrl = pathToFileURL(join(repo, 'package.json')).href

const BASELINE_FILES = [
  'src/assembly/logs.ts',
  'src/assembly/driver/singbox-logs.ts',
  'src/helper/log-wasm-bridge.ts',
]

const baselineDir = mkdtempSync(join(tmpdir(), 'nk61-beta8-'))
for (const file of BASELINE_FILES) {
  const source = execFileSync('git', ['show', `${BASELINE_COMMIT}:${file}`], {
    cwd: repo,
    encoding: 'utf8',
  })
  mkdirSync(dirname(join(baselineDir, file)), { recursive: true })
  writeFileSync(join(baselineDir, file), source)
}
process.on('exit', () => rmSync(baselineDir, { recursive: true, force: true }))

const roots = { base: baselineDir, cand: repo }
const fileOf = (inst, file) => {
  const own = BASELINE_FILES.includes(file) ? roots[inst] : repo
  return `${pathToFileURL(join(own, file)).href}?nk=${inst}`
}

const RENDERER = 'src/components/logs/log-card-renderer.ts'
const wasmAsset = pathToFileURL(join(repo, 'src/components/logs/log-card-render.wasm')).href

const stubs = {
  './log-card-render.wasm?url&no-inline': () => `export default ${JSON.stringify(wasmAsset)}`,
  '@/constant': () => `export const LOG_LEVEL = { Trace: 'trace', Debug: 'debug', Info: 'info',
    Warning: 'warning', Error: 'error', Fatal: 'fatal', Panic: 'panic', Silent: 'silent' }`,
  '@/composables/use-storage': () => `import { ref } from 'vue'
    export const useStorage = (_key, value) => ref(value)`,
  '@/store/settings': (inst) => `const h = globalThis.__nkReplay.${inst}
    export const logRetentionLimit = h.logRetentionLimit
    export const sourceIPLabelList = h.sourceIPLabelList`,
  '@/store/setup': (inst) =>
    `export const activeBackend = globalThis.__nkReplay.${inst}.activeBackend`,
  './backend': (inst) => `const h = globalThis.__nkReplay.${inst}
    export const can = (feature) => h.can(feature)
    export const core = h.core
    export const Core = { Unknown: 'unknown', SingBox: 'singbox' }`,
  './driver': (inst) => `import { subscribeSingboxLogs } from ${JSON.stringify(
    fileOf(inst, 'src/assembly/driver/singbox-logs.ts'),
  )}
    export const driver = () => ({ logs: { subscribe: subscribeSingboxLogs } })`,
  '@/api/backend-binding': (inst) => `const h = globalThis.__nkReplay.${inst}
    export const isSessionActive = (session) => h.hub.isSessionActive(session)`,
  '@/api/singbox/server-stream': (inst) => `const h = globalThis.__nkReplay.${inst}
    export const subscribeServerStream = (...args) => h.hub.subscribe(...args)`,
  './singbox-session': (inst) => `const h = globalThis.__nkReplay.${inst}
    export const captureSingboxSession = () => h.hub.capture()
    export const trackResource = (session, close) => h.hub.track(session, close)`,
  '@/gen/daemon/started_service_pb': () => `export const LogLevel = { PANIC: 0, FATAL: 1, ERROR: 2,
    WARN: 3, INFO: 4, DEBUG: 5, TRACE: 6 }
    export const StartedService = { method: { subscribeLog: 'subscribeLog' } }`,
  '@/components/logs/log-card-renderer': () => `const call = (name, args) => {
      const fn = globalThis.__logWasm?.[name]
      return fn ? fn(...args) : undefined
    }
    export const filterLogIndicesWithWasm = (...a) => call('filter', a)
    export const summarizeLogTypesWithWasm = (...a) => call('summary', a)
    export const formatLogsForExportWithWasm = (...a) => call('format', a)`,
  lodash: () => `import lodash from ${JSON.stringify(import.meta.resolve('lodash', repoUrl))}
    export const throttle = lodash.throttle`,
  dayjs: () => `export default () => ({ format: () => globalThis.__nkClock() })`,
}

const realFiles = {
  '@/helper/log-wasm-bridge': 'src/helper/log-wasm-bridge.ts',
  '@/helper/search': 'src/helper/search.ts',
  './log-buffer': 'src/assembly/log-buffer.ts',
}

const instOf = (url) => {
  if (!url) return null
  if (url.startsWith('data:')) return /^data:text\/javascript;nk=(\w+),/.exec(url)?.[1] ?? null
  return new URL(url).searchParams.get('nk')
}

registerHooks({
  resolve(specifier, context, next) {
    const inst = instOf(context.parentURL)
    if (!inst) return next(specifier, context)
    if (specifier === '@/components/logs/log-card-renderer' && inst === 'cand') {
      return { url: fileOf(inst, RENDERER), shortCircuit: true }
    }
    if (stubs[specifier]) {
      return {
        url: `data:text/javascript;nk=${inst},${encodeURIComponent(stubs[specifier](inst))}`,
        shortCircuit: true,
      }
    }
    if (specifier.startsWith('file:')) return next(specifier, context)
    if (realFiles[specifier]) return { url: fileOf(inst, realFiles[specifier]), shortCircuit: true }
    if (!specifier.startsWith('.') && !specifier.startsWith('@/') && !specifier.includes(':')) {
      return next(specifier, { ...context, parentURL: repoUrl })
    }
    throw new Error(`replay harness: unmapped import ${specifier} from ${context.parentURL}`)
  },
  load(url, context, next) {
    if (url.startsWith('file:') && new URL(url).pathname.endsWith('.ts')) {
      const source = readFileSync(fileURLToPath(url.split('?')[0]), 'utf8')
      return {
        format: 'module',
        source: stripTypeScriptTypes(source, { mode: 'transform' }),
        shortCircuit: true,
      }
    }
    return next(url, context)
  },
})

// vue 与被加载模块共用同一实例（从仓库根解析）
const vue = await import(import.meta.resolve('vue', repoUrl))
const { ref, nextTick } = vue

// 真实 WASM 资源：被测渲染器 fetch 资源 URL 时返回仓库内 log-card-render.wasm；failLoad 模拟加载失败
const wasmBytes = await readFile(new URL(wasmAsset))
const realPerformanceNow = performance.now.bind(performance)
const MOUNT_TIMEOUT_MS = 5000
export const wasmLoad = { failLoad: false, fetches: 0 }
let failedLoads = 0
const fetchOriginal = globalThis.fetch
globalThis.fetch = async (url, init) => {
  if (String(url) !== wasmAsset) return fetchOriginal(url, init)
  wasmLoad.fetches++
  if (wasmLoad.failLoad) {
    failedLoads++
    throw new Error('simulated log WASM load failure')
  }
  init?.signal?.throwIfAborted()
  return new Response(wasmBytes)
}

globalThis.__nkClock = () => '00:00:00'
globalThis.__nkReplay = {}

/** 模拟 gRPC 日志流：按实例计数活跃订阅，会话失效后旧流消息被驱动丢弃 */
const createHub = () => {
  const streams = new Set()
  let session = { id: 1 }
  return {
    streams,
    subscriptions: 0,
    capture: () => ({ backend: { id: session.id }, session }),
    isSessionActive: (s) => s === session,
    track: () => () => {},
    subscribe(_backend, _method, _req, onMessage) {
      const stream = { onMessage, first: true, connections: 1 }
      streams.add(stream)
      this.subscriptions++
      return { close: () => streams.delete(stream) }
    },
    switchSession() {
      session = { id: session.id + 1 }
    },
    /** 向全部活跃流推送一帧；reconnect=true 表示断线重连后的首包 */
    emit(messages, { reset = false, reconnect = false } = {}, only) {
      for (const stream of only ?? [...streams]) {
        const info = { first: stream.first || reconnect, reconnected: reconnect }
        stream.first = false
        stream.onMessage(
          { messages: messages.map(([level, message]) => ({ level, message })), reset },
          info,
        )
      }
    },
  }
}

const createInstance = async (inst) => {
  const features = new Set(['logStream', 'traceLogLevel', 'silentLogLevel'])
  const h = {
    logRetentionLimit: ref(1000),
    sourceIPLabelList: ref([]),
    activeBackend: ref({ uuid: 'backend-a' }),
    core: ref('singbox'),
    can: (feature) => features.has(feature),
    hub: createHub(),
  }
  globalThis.__nkReplay[inst] = h
  const logs = await import(fileOf(inst, 'src/assembly/logs.ts'))
  const bridge = await import(fileOf(inst, 'src/helper/log-wasm-bridge.ts'))
  const search = await import(fileOf(inst, 'src/helper/search.ts'))
  return { inst, h, logs, bridge, search }
}

export const base = await createInstance('base')
export const cand = await createInstance('cand')
export { nextTick, ref, vue }

// ---- 被测渲染器：最小 Vue 宿主，等价 LogsPage 的 provideLogCardRenderer(() => true) ----
export const renderer = await import(fileOf('cand', RENDERER))
const node = (tag) => ({ tag, text: '', children: [], props: {} })
const host = vue.createRenderer({
  createElement: node,
  createText: (text) => Object.assign(node('#text'), { text }),
  createComment: () => node('#comment'),
  setText: (n, text) => (n.text = text),
  setElementText: (n, text) => (n.text = text),
  parentNode: (n) => n.parent ?? null,
  nextSibling: (n) => n.parent?.children[n.parent.children.indexOf(n) + 1] ?? null,
  patchProp: (n, key, _old, value) => (n.props[key] = value),
  insert(n, parent, anchor) {
    n.parent = parent
    const index = anchor ? parent.children.indexOf(anchor) : parent.children.length
    parent.children.splice(index, 0, n)
  },
  remove(n) {
    const siblings = n.parent.children
    siblings.splice(siblings.indexOf(n), 1)
  },
})
let page = null
const settleIo = () => new Promise((resolve) => setImmediate(resolve))

/** 模拟进入日志页：挂载 provideLogCardRenderer，等待真实 WASM 实例就绪（加载失败时等待其结束） */
export const mountLogPage = async () => {
  if (page && renderer.getLogWasmDiagnostics().memoryBytes > 0) return true
  // 实例已因 trap 释放：重新进入页面才会加载新实例
  if (page) unmountLogPage()
  const app = host.createApp({
    setup() {
      renderer.provideLogCardRenderer(() => true)
      return () => null
    },
  })
  const failures = failedLoads
  app.mount(node('root'))
  page = app
  const deadline = realPerformanceNow() + MOUNT_TIMEOUT_MS
  while (realPerformanceNow() < deadline) {
    await settleIo()
    if (renderer.getLogWasmDiagnostics().memoryBytes > 0) return true
    if (failedLoads > failures) {
      await settleIo()
      return renderer.getLogWasmDiagnostics().memoryBytes > 0
    }
  }
  return renderer.getLogWasmDiagnostics().memoryBytes > 0
}

/** 模拟离开日志页：卸载后渲染器释放 WASM 实例（契约：沿用页面挂载与释放生命周期） */
export const unmountLogPage = () => {
  page?.unmount()
  page = null
}

export const LEVEL_ORDER = [
  'trace',
  'debug',
  'info',
  'warning',
  'error',
  'fatal',
  'panic',
  'silent',
]

/** beta.8 LogsPage.vue 的 renderLogs（179e2c9:src/views/LogsPage.vue 第 56-70 行逐字移植），用 beta.8 的 bridge */
export const beta8Visible = (bridge, search, rows, view) => {
  const typed = bridge.filterLogsByType(rows, view.type ?? '')
  const searchRegex = view.search ? search.toSearchRegex(view.search) : null
  const hideRegex = view.hideEnabled && view.hide ? search.toSearchRegex(view.hide) : null
  if (!searchRegex && !hideRegex) return typed
  return typed.filter((log) => {
    const fields = [log.payload, log.time, log.type]
    if (searchRegex && !searchRegex.testAny(fields)) return false
    return !hideRegex?.testAny(fields)
  })
}

/** 一端当前可观察的全部业务结果 */
export const observe = (i, view = {}) => {
  const rows = i.logs.logs.value
  const visible =
    i.inst === 'base'
      ? beta8Visible(i.bridge, i.search, rows, view)
      : i.bridge.selectVisibleLogs(
          rows,
          view.type ?? '',
          view.search ?? '',
          view.hideEnabled ? (view.hide ?? '') : '',
        )
  return {
    rows: rows.map((r) => ({ ...r })),
    // 字段集合必须一致；字段枚举顺序不比对：契约核心产出 {type,time,payload,seq}，beta.8 为
    // {type,payload,time,seq}，日志页、导出、统计均按字段名读取，顺序对产品不可观察
    keys: rows.map((r) => Object.keys(r).sort().join(',')),
    visible: visible.map((r) => `${r.seq} ${r.payload}`),
    exportTsv: i.bridge.formatLogsForExport(rows),
    options: i.bridge.summarizeLogFilterOptions(rows, LEVEL_ORDER),
    summary: i.bridge.summarizeLogTypes(rows, LEVEL_ORDER),
    paused: i.logs.isPaused.value,
    streams: i.h.hub.streams.size,
    subscriptions: i.h.hub.subscriptions,
  }
}

/** 两端执行同一动作 */
export const both = async (fn) => {
  await fn(base)
  await fn(cand)
}

/** 两端复位到干净状态：停止会话、取消暂停、恢复默认设置 */
export const resetBoth = async ({ level = 'info', limit = 1000, labels = [] } = {}) => {
  await both(async (i) => {
    i.logs.stopLogs()
    i.logs.isPaused.value = false
    i.logs.logLevel.value = level
    i.h.logRetentionLimit.value = limit
    i.h.sourceIPLabelList.value = labels
    i.h.hub.subscriptions = 0
  })
  await nextTick()
}
