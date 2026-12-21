// node test/log-replay-parity.mjs
// #61 同源回放：同一份日志输入同时喂给 beta.8 基线（git show 179e2c9 的原文件）与当前被测路径，
// 在每个检查点逐项比对：保留行（含字段顺序）、页面可见集、统计/下拉选项、全量 TSV 导出（逐字节）、
// 暂停状态、活跃订阅数。另对被测路径注入「模拟 Rust 核心」故障，证明降级不丢历史、不重号。
// 真实 Rust 统一核心未合入前，相关项输出「待整合」并计入 pending，不计为通过。
//
// 接入真实核心：NK_LOG_CORE_MODULE=<模块路径> node test/log-replay-parity.mjs
//   模块需导出 createLogCore(snapshot?) => LogCore（契约见 src/helper/log-wasm-bridge.ts 末尾）。
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mock } from 'node:test'
import { pathToFileURL } from 'node:url'

// lodash throttle 在加载时捕获 setTimeout，必须先启用模拟计时器再加载夹具
mock.timers.enable({ apis: ['setTimeout', 'Date'], now: 1_000_000 })
const h = await import('./lib/log-replay-harness.mjs')
const { base, cand, both, observe, resetBoth, nextTick, BASELINE_COMMIT, repo } = h

const results = { passed: 0, failed: 0, pending: 0 }
const failures = []
const ok = (name, detail = '') => {
  results.passed++
  console.log(`ok - ${name}${detail ? `  ${detail}` : ''}`)
}
const pending = (name, why) => {
  results.pending++
  console.log(`pending(待整合) - ${name}  ${why}`)
}
const test = async (name, fn) => {
  try {
    const detail = await fn()
    ok(name, detail)
  } catch (error) {
    results.failed++
    failures.push(name)
    console.log(
      `not ok - ${name}\n  ${String(error?.stack ?? error)
        .split('\n')
        .slice(0, 6)
        .join('\n  ')}`,
    )
  }
}

const L = { panic: 0, fatal: 1, error: 2, warn: 3, info: 4, debug: 5, trace: 6 }
const tick = (ms) => mock.timers.tick(ms)

// ---- 回放 DSL：每一步同时作用于两端；check 时逐项比对 ----
const runStep = async (i, step) => {
  const [op, a, b] = step
  switch (op) {
    case 'emit':
      i.h.hub.emit(a, b)
      break
    case 'tick':
      break // 两端共用模拟时钟，由 replay 统一推进
    case 'pause':
      i.logs.togglePaused()
      break
    case 'clear':
      i.logs.clearLogs()
      break
    case 'level': // 等价 LogsCtrl handleLogLevelChange
      i.logs.logLevel.value = a
      i.logs.initLogs()
      break
    case 'limit':
      i.h.logRetentionLimit.value = a
      break
    case 'labels':
      i.h.sourceIPLabelList.value = a
      break
    case 'switch': // 等价 session.ts startBackendSession：旧会话失效 → stopLogs → initLogs
      i.oldStreams = [...i.h.hub.streams]
      i.h.hub.switchSession()
      i.h.activeBackend.value = { uuid: a ?? 'backend-b' }
      i.logs.stopLogs()
      i.logs.initLogs()
      break
    case 'stale': // 已关闭的旧流仍有在途消息到达
      i.h.hub.emit(a, {}, i.oldStreams ?? [])
      break
    case 'view-unmount': // 页面卸载：会话不应有任何变化（视图不持有订阅）
      break
    case 'stop':
      i.logs.stopLogs()
      break
    case 'clock':
      break
    default:
      throw new Error(`unknown step ${op}`)
  }
}

const replay = async (steps, { onCheck } = {}) => {
  const checks = []
  for (const step of steps) {
    const [op, a] = step
    if (op === 'tick') {
      tick(a)
      continue
    }
    if (op === 'clock') {
      globalThis.__nkClock = () => a
      continue
    }
    if (op === 'check') {
      await nextTick()
      const view = a ?? {}
      const left = observe(base, view)
      const right = observe(cand, view)
      assert.deepEqual(right, left, `check #${checks.length + 1} ${JSON.stringify(view)}`)
      assert.equal(
        Buffer.compare(Buffer.from(right.exportTsv), Buffer.from(left.exportTsv)),
        0,
        'TSV bytes',
      )
      onCheck?.(left, right, checks.length)
      checks.push(left)
      continue
    }
    await both((i) => runStep(i, step))
    if (op === 'labels') await nextTick()
  }
  return checks
}

const start = async (opts) => {
  await resetBoth(opts)
  globalThis.__nkClock = () => '10:00:00'
  tick(10_000) // 让 lodash throttle 回到前沿状态
  await both((i) => i.logs.initLogs())
}

// ---- 场景库（故障注入时复用同一批场景） ----
const mixed = (tag) => Object.entries(L).map(([name, level]) => [level, `${name} ${tag} msg`])

const scenarios = {
  // 1 最小反例
  minimal: [
    [
      'emit',
      [
        [L.info, 'A'],
        [L.debug, 'B'],
        [L.info, 'C'],
      ],
    ],
    ['tick', 600],
    ['check'],
  ],
  // 2 混合 7 级 × 各订阅级别 + silent（在 runLevels 中展开）
  // 3 保留上限与跨限淘汰
  retention: [
    ['limit', 5],
    ...Array.from({ length: 4 }, (_, k) => [
      [
        'emit',
        [
          [L.info, `r${k}-1`],
          [L.warn, `r${k}-2`],
          [L.error, `r${k}-3`],
        ],
      ],
      ['tick', 600],
      ['check'],
    ]).flat(),
    ['limit', 3], // 调小：已显示行到下一次 flush 才截断
    ['check'],
    ['emit', [[L.info, 'after-lower']]],
    ['tick', 600],
    ['check'],
    ['limit', 8],
    [
      'emit',
      [
        [L.info, 'g1'],
        [L.info, 'g2'],
        [L.info, 'g3'],
        [L.info, 'g4'],
        [L.info, 'g5'],
        [L.info, 'g6'],
      ],
    ],
    ['tick', 600],
    ['check'],
    ['limit', 0],
    ['emit', [[L.info, 'zero']]],
    ['tick', 600],
    ['check'],
    ['limit', -2],
    [
      'emit',
      [
        [L.info, 'n1'],
        [L.info, 'n2'],
        [L.info, 'n3'],
        [L.info, 'n4'],
      ],
    ],
    ['tick', 600],
    ['check'],
    ['limit', 2.7],
    [
      'emit',
      [
        [L.info, 'f1'],
        [L.info, 'f2'],
        [L.info, 'f3'],
      ],
    ],
    ['tick', 600],
    ['check'],
    ['limit', 1000],
  ],
  // 4 订阅级别切换：重新订阅、序号从 1、单一活跃订阅
  levelSwitch: [
    ['emit', mixed('before')],
    ['tick', 600],
    ['check'],
    ['level', 'debug'],
    ['check'],
    ['emit', mixed('debug')],
    ['tick', 600],
    ['check'],
    ['level', 'error'],
    ['emit', mixed('error')],
    ['tick', 600],
    ['check'],
    ['level', 'info'],
    ['emit', mixed('info')],
    ['tick', 600],
    ['check'],
  ],
  // 5 500ms 刷新节流（前沿立即 + 尾沿 500ms）
  refresh: [
    ['emit', [[L.info, 't0']]],
    ['check'],
    ['tick', 100],
    ['emit', [[L.info, 't100']]],
    ['check'],
    ['tick', 200],
    ['emit', [[L.info, 't300']]],
    ['check'],
    ['tick', 199],
    ['check'],
    ['tick', 1],
    ['check'],
    ['tick', 250],
    ['emit', [[L.warn, 't750']]],
    ['check'],
    ['tick', 600],
    ['check'],
  ],
  // 6 暂停/恢复/清空
  pauseClear: [
    ['emit', [[L.info, 'p1']]],
    ['tick', 100],
    ['emit', [[L.info, 'p2-pending']]],
    ['pause'],
    ['check'],
    [
      'emit',
      [
        [L.info, 'during-pause-1'],
        [L.error, 'during-pause-2'],
      ],
    ],
    ['tick', 600],
    ['check'],
    ['pause'], // 恢复：补显示暂停前的 p2，暂停期间的只占号
    ['check'],
    ['emit', [[L.info, 'after-resume']]],
    ['tick', 600],
    ['check'],
    ['emit', [[L.info, 'x-pending']]],
    ['tick', 100],
    ['emit', [[L.info, 'y-pending']]],
    ['clear'],
    ['check'],
    ['tick', 600],
    ['check'],
    ['emit', [[L.info, 'after-clear']]],
    ['tick', 600],
    ['check'],
    ['pause'],
    ['clear'],
    ['emit', [[L.info, 'paused-after-clear']]],
    ['pause'],
    ['tick', 600],
    ['check'],
  ],
  // 7 重连首包重置（info.first && reconnected）与服务端 reset 帧
  reconnect: [
    [
      'emit',
      [
        [L.info, 'c1'],
        [L.info, 'c2'],
      ],
    ],
    ['tick', 600],
    ['check'],
    ['emit', [[L.info, 'pending-before-reconnect']]],
    ['emit', [[L.info, 'after-reconnect']], { reconnect: true }],
    ['check'],
    ['tick', 600],
    ['check'],
    ['emit', [], { reset: true }],
    ['check'],
    [
      'emit',
      [
        [L.debug, 'filtered'],
        [L.info, 'after-reset'],
      ],
      { reset: true },
    ],
    ['tick', 600],
    ['check'],
  ],
  // 8 切页：视图卸载不影响会话，离页持续接收，单一订阅
  viewLifecycle: [
    ['emit', [[L.info, 'on-page']]],
    ['tick', 600],
    ['check'],
    ['view-unmount'],
    ['emit', [[L.info, 'off-page-1']]],
    ['tick', 600],
    ['emit', [[L.warn, 'off-page-2']]],
    ['tick', 600],
    ['check'],
  ],
  // 9 切换后端：会话隔离，旧流在途消息丢弃，序号重置
  backendSwitch: [
    ['emit', [[L.info, 'backend-a-1']]],
    ['tick', 600],
    ['check'],
    ['switch', 'backend-b'],
    ['stale', [[L.info, 'stale-from-a']]],
    ['check'],
    ['emit', [[L.info, 'backend-b-1']]],
    ['tick', 600],
    ['stale', [[L.info, 'stale-from-a-2']]],
    ['tick', 600],
    ['check'],
  ],
  // 10 IP 标签（v4 / v6 / 作用域 / 中途修改）
  ipLabels: [
    [
      'labels',
      [
        { key: '192.168.1.2', label: 'phone', id: '1' },
        { key: 'fd00::2', label: 'laptop', id: '2' },
        { key: '10.0.0.9', label: 'other-scope', scope: ['backend-x'], id: '3' },
        { key: '/^10\\./', label: 'regex-key-skipped', id: '4' },
      ],
    ],
    [
      'emit',
      [
        [L.info, 'inbound/tun[tun-in]: inbound connection from 192.168.1.2:51234'],
        [L.info, 'inbound connection from [fd00::2]:443'],
        [L.info, 'from 10.0.0.9:80 and 192.168.1.20:1'],
      ],
    ],
    ['tick', 600],
    ['check'],
    ['labels', [{ key: '10.0.0.9', label: 'now-global', id: '3' }]],
    ['emit', [[L.info, 'again 10.0.0.9:80 192.168.1.2:5']]],
    ['tick', 600],
    ['check'],
  ],
}

// 11 搜索/隐藏/类型筛选视图（同一缓冲，多种页面条件）
const searchData = [
  [
    'emit',
    [
      [L.info, 'dns: lookup example.com 1.1.1.1'],
      [L.warn, 'router: match rule geosite 😀'],
      [L.error, 'outbound/direct: dial failed'],
      [L.info, 'inbound/tun[tun-in]: 中文 payload\twith tab'],
      [L.info, 'single'],
      [L.info, ''],
    ],
  ],
  ['tick', 600],
]
const views = [
  {},
  { search: 'dns' },
  { search: 'DNS 1\\.1' },
  { search: '(' },
  { search: '10:00' },
  { search: 'warn' },
  { hide: 'router', hideEnabled: true },
  { hide: 'router', hideEnabled: false },
  { hide: '', hideEnabled: true },
  { search: 'o', hide: 'direct', hideEnabled: true },
  { type: 'info' },
  { type: 'dns:' },
  { type: 'error', search: 'dial' },
  { type: 'nope' },
]

// ---------------------------------------------------------------------------
console.log(`# 基线 ${BASELINE_COMMIT.slice(0, 7)}（git show 原文件） vs 当前工作区`)

await test('最小反例：默认 info 下 info A、debug B、info C → 显示与导出精确为「2 C」「1 A」', async () => {
  await start()
  const [snap] = await replay(scenarios.minimal)
  assert.deepEqual(snap.visible, ['2 C', '1 A'])
  assert.equal(snap.exportTsv, '2    \t10:00:00\tinfo   \tC\n1    \t10:00:00\tinfo   \tA')
  assert.ok(!snap.exportTsv.includes('B'))
  return 'beta.8 与被测一致'
})

await test('混合 7 级 × 订阅级别 trace/debug/info/warning/error/fatal/panic/silent', async () => {
  const counts = []
  for (const level of ['trace', 'debug', 'info', 'warning', 'error', 'fatal', 'panic', 'silent']) {
    await start({ level })
    const snaps = await replay([
      ['emit', mixed('a')],
      ['tick', 600],
      ['emit', mixed('b')],
      ['tick', 600],
      ['check'],
      ['check', { type: 'info' }],
    ])
    counts.push(`${level}=${snaps[0].rows.length}`)
  }
  assert.equal(
    counts.join(' '),
    'trace=14 debug=12 info=10 warning=8 error=6 fatal=4 panic=2 silent=0',
  )
  return counts.join(' ')
})

await test('silent：不入库；reset 帧仍清空', async () => {
  await start({ level: 'silent' })
  await replay([['emit', mixed('s')], ['emit', [], { reset: true }], ['tick', 600], ['check']])
})

for (const [name, label] of [
  ['retention', '可调保留上限（logMaxRows）与跨限淘汰（含调小/0/负数/小数）'],
  ['levelSwitch', '订阅级别切换：重订阅、序号重置、单一活跃订阅'],
  ['refresh', '500ms 刷新节流（前沿立即、尾沿 500ms）'],
  ['pauseClear', '暂停/恢复/清空（暂停只占号、恢复补一次、清空作废 pending）'],
  ['reconnect', '重连首包重置与 reset 帧（序号延续）'],
  ['viewLifecycle', '切页：视图卸载不影响会话，离页持续接收'],
  ['backendSwitch', '切换后端会话隔离（旧流在途消息丢弃）'],
  ['ipLabels', 'IP 标签（v4/v6/作用域/正则键跳过/中途修改）'],
]) {
  await test(label, async () => {
    await start()
    const checks = await replay(scenarios[name])
    const last = checks.at(-1)
    assert.ok(last.streams <= 1, `活跃订阅 ${last.streams}`)
    return `${checks.length} 个检查点，末次 ${last.rows.length} 行，活跃订阅 ${last.streams}`
  })
}

await test('单一订阅：init 重入 / 级别切换 / 切换后端 / stop 后活跃订阅 ≤ 1', async () => {
  await start()
  await both((i) => i.logs.initLogs())
  await both((i) => i.logs.initLogs())
  await replay([['level', 'debug'], ['switch', 'backend-c'], ['check']])
  assert.equal(cand.h.hub.streams.size, 1)
  await both((i) => i.logs.stopLogs())
  assert.equal(cand.h.hub.streams.size, 0)
  assert.equal(base.h.hub.streams.size, 0)
  return `被测累计订阅 ${cand.h.hub.subscriptions} 次 = 基线 ${base.h.hub.subscriptions} 次`
})

await test(`正则搜索/隐藏/类型筛选 × ${views.length} 种页面条件（不影响缓冲与导出）`, async () => {
  await start()
  const steps = [...searchData, ...views.map((view) => ['check', view])]
  const checks = await replay(steps)
  // 全量导出独立于页面条件
  assert.ok(checks.every((c) => c.exportTsv === checks[0].exportTsv))
  assert.ok(checks.every((c) => c.rows.length === checks[0].rows.length))
})

await test('统计与下拉选项、全量 TSV 导出逐字节（Unicode/制表符/换行/长序号）', async () => {
  await start()
  const many = Array.from({ length: 120 }, (_, k) => [k % 7, `cat${k % 5} 内容 ${k}\t\n😀`])
  const checks = await replay([
    ['emit', many],
    ['tick', 600],
    ['emit', mixed('z')],
    ['tick', 600],
    ['check'],
  ])
  assert.ok(checks[0].exportTsv.length > 1000)
  return `${checks[0].rows.length} 行，${Buffer.byteLength(checks[0].exportTsv)} B`
})

await test('高亮、搜索工具、卡片/表格组件与 log-buffer 相对 beta.8 未改动', async () => {
  const files = [
    'src/helper/search.ts',
    'src/components/common/HighlightText.vue',
    'src/components/logs/LogsCard.vue',
    'src/components/logs/LogsTable.vue',
    'src/components/common/VirtualScroller.vue',
    'src/assembly/log-buffer.ts',
    'src/components/logs/log-card-renderer.ts',
  ]
  const diff = execFileSync('git', ['diff', '--name-only', BASELINE_COMMIT, '--', ...files], {
    cwd: repo,
    encoding: 'utf8',
  }).trim()
  assert.equal(diff, '', diff)
})

await test('视图不持有订阅：LogsPage/LogsCard/LogsCtrl 不在挂载/卸载钩子中启停日志会话', async () => {
  const fs = await import('node:fs')
  for (const file of [
    'src/views/LogsPage.vue',
    'src/components/logs/LogsCard.vue',
    'src/components/controls/LogsCtrl.tsx',
  ]) {
    const text = fs.readFileSync(`${repo}/${file}`, 'utf8')
    assert.ok(!/on(Before)?(Mounted|Unmount(ed)?)\([^)]*\b(init|stop)Logs/s.test(text), file)
    assert.ok(!/\bstopLogs\b/.test(text), `${file} 不应调用 stopLogs`)
    assert.ok(!/\bsubscribe\(/.test(text), `${file} 不应直接订阅`)
  }
})

// ---- 故障降级：被测路径注册「模拟 Rust 核心」（包装 TS 核心并在第 N 次调用时 trap）----
const { createTsLogCore, setLogCoreProvider } = cand.bridge
// 调用计数跨会话共享（切换后端/级别会新建核心）；fired 记录故障是否真的触发
const faultyCore = ({ method, at, mode }, state = { fired: false }) => {
  const calls = {}
  const provider = () => {
    const inner = createTsLogCore()
    const hit = (name) => {
      calls[name] = (calls[name] ?? 0) + 1
      if ((method === '*' || method === name) && calls[name] === at) {
        state.fired = true
        if (mode === 'invalid') return true
        throw new WebAssembly.RuntimeError('unreachable (simulated trap)')
      }
      return false
    }
    return {
      kind: 'rust-sim',
      ingest: (batch) => (hit('ingest') ? -1 : inner.ingest(batch)),
      skip: (n) => (hit('skip') ? -1 : inner.skip(n)),
      flush: (end) => (hit('flush') ? [].concat(inner.flush(end)).slice(1) : inner.flush(end)),
      clear: () => (hit('clear') ? undefined : inner.clear()),
      dropPending: () => inner.dropPending(),
      exportState: () => inner.exportState(),
      dispose: () => {
        if (state.fired) throw new WebAssembly.RuntimeError('dispose after trap')
      },
    }
  }
  provider.state = state
  return provider
}

const faultCases = [
  { method: 'ingest', at: 3, mode: 'trap', scenario: 'pauseClear' },
  { method: 'ingest', at: 2, mode: 'invalid', scenario: 'retention' },
  { method: 'flush', at: 2, mode: 'trap', scenario: 'refresh' },
  { method: 'flush', at: 3, mode: 'invalid', scenario: 'retention' },
  { method: 'skip', at: 1, mode: 'trap', scenario: 'pauseClear' },
  { method: 'clear', at: 1, mode: 'trap', scenario: 'reconnect' },
  { method: 'ingest', at: 2, mode: 'trap', scenario: 'ipLabels' },
  { method: 'flush', at: 2, mode: 'trap', scenario: 'backendSwitch' },
  { method: 'ingest', at: 2, mode: 'trap', scenario: 'backendSwitch' },
  { method: 'flush', at: 2, mode: 'trap', scenario: 'levelSwitch' },
]

for (const fc of faultCases) {
  await test(`故障降级：模拟核心 ${fc.method} 第 ${fc.at} 次 ${fc.mode} @${fc.scenario} → 不丢历史、不重号、与 beta.8 一致`, async () => {
    const provider = faultyCore(fc)
    setLogCoreProvider(provider)
    try {
      await start()
      assert.equal(cand.logs.getLogSessionDiagnostics().core, 'rust-sim', '起始核心')
      const checks = await replay(scenarios[fc.scenario])
      const diag = cand.logs.getLogSessionDiagnostics()
      assert.ok(provider.state.fired, '注入的故障未触发')
      // 序号严格递减且无重复
      for (const c of checks) {
        const seqs = c.rows.map((r) => r.seq)
        assert.ok(
          seqs.every((s, k) => k === 0 || seqs[k - 1] > s),
          `seq ${seqs}`,
        )
      }
      return `已触发；结束时核心=${diag.core}（本会话降级 ${diag.fallbacks} 次${diag.lastFault ? `，${diag.lastFault}` : '，故障发生在已结束的前一会话'}）`
    } finally {
      setLogCoreProvider(null)
    }
  })
}

await test('故障降级：trap 后同一页面生命周期内新会话直接使用 TS（不再尝试已故障的提供者）', async () => {
  setLogCoreProvider(faultyCore({ method: 'ingest', at: 1, mode: 'trap' }))
  try {
    await start()
    await replay([['emit', [[L.info, 'trap-now']]], ['tick', 600], ['check']])
    assert.equal(cand.logs.getLogSessionDiagnostics().core, 'ts')
    await replay([['level', 'debug'], ['emit', mixed('next')], ['tick', 600], ['check']])
    assert.equal(cand.logs.getLogSessionDiagnostics().core, 'ts')
    assert.equal(cand.logs.getLogSessionDiagnostics().fallbacks, 0)
  } finally {
    setLogCoreProvider(null)
  }
})

await test('灵敏度负对照：返回值合法但语义有偏差的核心必须被回放判为不一致', async () => {
  // 偏差 1：flush 时把 debug 记成 info（序号、长度都合法，会话侧校验发现不了）
  const deviants = {
    'debug 记为 info': (inner) => ({
      flush: (e) => inner.flush(e).map((r) => (r.type === 'debug' ? { ...r, type: 'info' } : r)),
    }),
    时间戳被改写: (inner) => ({
      flush: (e) => inner.flush(e).map((r) => ({ ...r, time: '99:99:99' })),
    }),
  }
  const caught = []
  for (const [name, patch] of Object.entries(deviants)) {
    setLogCoreProvider(() => {
      const inner = createTsLogCore()
      return { ...inner, kind: 'rust-deviant', ...patch(inner) }
    })
    try {
      await start({ level: 'debug' })
      await replay([['emit', mixed('d')], ['tick', 600], ['check']])
    } catch (error) {
      if (error?.code === 'ERR_ASSERTION') caught.push(name)
      else throw error
    } finally {
      setLogCoreProvider(null)
    }
  }
  assert.deepEqual(caught, Object.keys(deviants))
  return `已捕获：${caught.join('、')}`
})

await test('核心未就绪：提供者抛错 / 返回 null / 未注册 → 运行时回退 beta.8 原逻辑', async () => {
  for (const provider of [
    () => {
      throw new Error('wasm not ready')
    },
    () => null,
    null,
  ]) {
    setLogCoreProvider(provider)
    await start()
    assert.equal(cand.logs.getLogSessionDiagnostics().core, 'ts')
    await replay(scenarios.minimal)
  }
  setLogCoreProvider(null)
})

await test('核心状态导出/导入：TS 核心 exportState → createTsLogCore(snapshot) 续号一致', async () => {
  const a = createTsLogCore()
  a.ingest([
    { type: 'info', payload: 'x', time: 't' },
    { type: 'info', payload: 'y', time: 't' },
  ])
  a.flush(10)
  a.ingest([{ type: 'warning', payload: 'z', time: 't' }])
  const b = createTsLogCore(a.exportState())
  assert.equal(b.ingest([{ type: 'info', payload: 'w', time: 't' }]), 5)
  assert.deepEqual(
    b.flush(10).map((r) => r.seq),
    [4, 3, 2, 1],
  )
})

// ---- 待整合：架构师 Rust 统一核心 ----
const coreModule = process.env.NK_LOG_CORE_MODULE
if (!coreModule) {
  for (const name of [
    'Rust 统一核心 × 全部场景同源回放（NK_LOG_CORE_MODULE 未提供）',
    'Rust 核心真实 WASM trap（非模拟）后降级不丢历史不重号',
    'Rust 核心全量 TSV 导出与 formatLogsForExportTs 逐字节一致',
    'Rust 核心在浏览器内单订阅、离页保持（m3-regression 需加对应断言）',
  ]) {
    pending(name, '依赖架构师 rust/ 统一核心合入后接入 setLogCoreProvider')
  }
} else {
  const mod = await import(pathToFileURL(coreModule).href)
  assert.equal(typeof mod.createLogCore, 'function', 'NK_LOG_CORE_MODULE 需导出 createLogCore')
  for (const [name, steps] of Object.entries(scenarios)) {
    await test(`Rust 统一核心同源回放：${name}`, async () => {
      setLogCoreProvider(mod.createLogCore)
      try {
        await start()
        assert.notEqual(cand.logs.getLogSessionDiagnostics().core, 'ts', '未使用 Rust 核心')
        await replay(steps)
        assert.equal(cand.logs.getLogSessionDiagnostics().fallbacks, 0, '期间发生降级')
      } finally {
        setLogCoreProvider(null)
      }
    })
  }
}

await resetBoth()
mock.timers.reset()
console.log(
  `\n# log-replay-parity: ${results.passed} passed, ${results.failed} failed, ${results.pending} pending(待整合)`,
)
if (results.failed) {
  console.log(`# failed: ${failures.join(' | ')}`)
  process.exitCode = 1
}
