// 日志同源回放夹具（#61）：同一份输入同时喂给 beta.8 基线与被测路径，逐项取快照比对。
//
// 基线：用 `git show 179e2c9:<path>` 取出 beta.8 已发布的 src/assembly/logs.ts、
//   src/assembly/driver/singbox-logs.ts、src/helper/log-wasm-bridge.ts 原文件，写入系统临时目录后加载。
// 被测：当前工作区的同名文件。src/assembly/log-buffer.ts 与 src/helper/search.ts 两端共用（本单不改它们）。
// 两端各自一套桩：设置/后端/会话/gRPC 流桩按实例隔离；vue、lodash 用仓库已安装版本；
// dayjs 用共享时钟；log-card-renderer 用桩（返回 undefined，走原 TS 回退，与真实 WASM 的对照见 m3-regression）。
// 不联网、不连路由器，不启动任何进程（git show 除外）。
import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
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

const stubs = {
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
    keys: rows.map((r) => Object.keys(r).join(',')),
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
