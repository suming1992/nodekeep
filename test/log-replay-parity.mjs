// node test/log-replay-parity.mjs
// #61 同源回放：同一份日志输入同时喂给 beta.8 基线（git show 179e2c9 的原文件）与当前被测路径，
// 在每个检查点逐项比对：保留行（含字段顺序）、页面可见集、统计/下拉选项、全量 TSV 导出（逐字节）、
// 暂停状态、活跃订阅数。
// 被测路径加载真实 log-card-renderer.ts 与真实 log-card-render.wasm（架构师 8b92950e 统一 Rust 日志核心），
// 接纳、编号、待刷新、保留截取与发布时机都由真实 Rust 核心决定；另对真实 WASM 注入 trap
// （setLogWasmForcedFailure('core')：Rust 已处理命令、TS 尚未提交时）、加载失败与离页释放，
// 证明 TS 镜像接管不丢历史、不重号、不漏当批。没有「待定/跳过」项。
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mock } from 'node:test'

// lodash throttle 在加载时捕获 setTimeout，必须先启用模拟计时器再加载夹具
mock.timers.enable({ apis: ['setTimeout', 'Date'], now: 1_000_000 })
const h = await import('./lib/log-replay-harness.mjs')
const { base, cand, both, observe, resetBoth, nextTick, BASELINE_COMMIT, repo } = h
const { renderer, mountLogPage, unmountLogPage, wasmLoad } = h
const ARCHITECT_COMMIT = '92a1770cf386d1db84276a5cd00c99207c9c18e9'
const wasmDiag = () => renderer.getLogWasmDiagnostics()
const coreDiag = () => cand.logs.getLogSessionDiagnostics()

const results = { passed: 0, failed: 0, skipped: 0 }
const failures = []
const ok = (name, detail = '') => {
  results.passed++
  console.log(`ok - ${name}${detail ? `  ${detail}` : ''}`)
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
    case 'stop':
      i.logs.stopLogs()
      break
    case 'clock':
      break
    default:
      throw new Error(`unknown step ${op}`)
  }
}

// armAt：在第 armAt 个步骤（下标）执行期间让真实 WASM 在下一条核心命令上 trap；
// remount：trap 后模拟重新进入日志页，加载新 WASM 实例（首次使用时从 TS 镜像恢复）
const replay = async (steps, { onCheck, armAt = -1, remount = false, trap } = {}) => {
  const checks = []
  for (const [index, step] of steps.entries()) {
    const [op, a] = step
    const armed = index === armAt
    const before = armed ? wasmDiag() : null
    if (armed) renderer.setLogWasmForcedFailure('core')
    try {
      if (op === 'tick') {
        tick(a)
        continue
      }
      if (op === 'clock') {
        globalThis.__nkClock = () => a
        continue
      }
      if (op === 'view-unmount') {
        unmountLogPage() // 被测：离页释放 WASM；基线无对应状态
        continue
      }
      if (op === 'view-mount') {
        assert.equal(await mountLogPage(), true, '回页后 WASM 未就绪')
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
    } finally {
      if (armed) {
        renderer.setLogWasmForcedFailure(null)
        const after = wasmDiag()
        if (trap) trap.fired = after.releases > before.releases
        if (trap?.fired && remount) {
          unmountLogPage()
          assert.equal(await mountLogPage(), true, '重新挂载后 WASM 未就绪')
        }
      }
    }
  }
  return checks
}

const start = async (opts = {}) => {
  await resetBoth(opts)
  // 默认处于日志页（真实 WASM 已加载）；page: false 模拟从未进入日志页
  if (opts.page === false) unmountLogPage()
  else assert.equal(await mountLogPage(), true, '真实日志 WASM 未就绪')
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
  // 8 切页：视图卸载（被测释放 WASM，TS 镜像接管）不影响会话，离页持续接收；回页新实例从镜像恢复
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
    ['view-mount'],
    ['emit', [[L.info, 'back-on-page']]],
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

await test('高亮、搜索工具、卡片/表格组件与 log-buffer 相对 beta.8 未改动；渲染器与 WASM 与架构师 8b92950e 一致', async () => {
  const files = [
    'src/helper/search.ts',
    'src/components/common/HighlightText.vue',
    'src/components/logs/LogsCard.vue',
    'src/components/logs/LogsTable.vue',
    'src/components/common/VirtualScroller.vue',
    'src/assembly/log-buffer.ts',
  ]
  const git = (...args) => execFileSync('git', args, { cwd: repo, encoding: 'utf8' }).trim()
  const diff = git('diff', '--name-only', BASELINE_COMMIT, '--', ...files)
  assert.equal(diff, '', diff)
  const architect = [
    'rust',
    'src/components/logs/log-card-render.wasm',
    'src/components/logs/log-card-renderer.ts',
    'public/THIRD_PARTY_NOTICES.md',
    'test/log-wasm-ops.mjs',
  ]
  const drift = git('diff', '--name-only', ARCHITECT_COMMIT, '--', ...architect)
  assert.equal(drift, '', drift)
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
    assert.ok(!/createLogCore/.test(text), `${file} 不应自建日志核心`)
  }
})

// ---- 真实 WASM trap：每个场景逐步注入（每个会触达核心的步骤各跑一遍），交替「继续 TS」与「回页换新实例」----
const isSeqDescending = (checks) => {
  for (const c of checks) {
    const seqs = c.rows.map((r) => r.seq)
    assert.ok(
      seqs.every((s, k) => k === 0 || seqs[k - 1] > s),
      `seq ${seqs}`,
    )
  }
}

const trapScenarios = [
  'minimal',
  'retention',
  'levelSwitch',
  'refresh',
  'pauseClear',
  'reconnect',
  'viewLifecycle',
  'backendSwitch',
  'ipLabels',
]
for (const name of trapScenarios) {
  await test(`真实 WASM trap 逐步注入 @${name} → TS 镜像接管，不丢历史、不重号、与 beta.8 一致`, async () => {
    const steps = scenarios[name]
    let fired = 0
    let resumed = 0
    for (let k = 0; k < steps.length; k++) {
      if (steps[k][0] === 'check' || steps[k][0].startsWith('view-')) continue
      const remount = k % 2 === 0
      const trap = { fired: false }
      await start()
      const before = wasmDiag()
      const checks = await replay(steps, { armAt: k, remount, trap })
      if (!trap.fired) continue
      fired++
      isSeqDescending(checks)
      const after = wasmDiag()
      assert.ok(after.calls.core > before.calls.core)
      assert.ok(coreDiag().traps >= 1, 'trap 未被统计')
      if (remount && wasmDiag().memoryBytes > 0 && coreDiag().core === 'rust-wasm') resumed++
    }
    assert.ok(fired > 0, '没有任何步骤触发 trap')
    return `${fired} 个注入点触发 trap 且与 beta.8 逐点一致（其中 ${resumed} 个回页后新实例从镜像恢复并继续走 Rust）`
  })
}

await test('真实 WASM trap 逐步注入 @搜索视图与大批量导出', async () => {
  const many = Array.from({ length: 120 }, (_, k) => [k % 7, `cat${k % 5} 内容 ${k}\t\n😀`])
  const steps = [
    ['emit', many],
    ['tick', 100],
    ['emit', mixed('z')],
    ['tick', 600],
    ...views.map((view) => ['check', view]),
  ]
  let fired = 0
  for (const k of [0, 2, 3]) {
    const trap = { fired: false }
    await start()
    isSeqDescending(await replay(steps, { armAt: k, trap }))
    if (trap.fired) fired++
  }
  assert.equal(fired, 3)
})

await test('trap 后到重新进入日志页前由 TS 镜像接管；回页加载新实例后从镜像恢复一次并继续走 Rust', async () => {
  await start()
  const trap = { fired: false }
  await replay(
    [
      ['emit', [[L.info, 'before-trap']]],
      ['tick', 600],
      ['emit', [[L.info, 'trap-batch']]],
      ['check'],
    ],
    { armAt: 2, trap },
  )
  assert.ok(trap.fired)
  assert.equal(coreDiag().core, 'ts')
  assert.equal(wasmDiag().memoryBytes, 0, 'trap 后实例应已释放')
  await replay([['emit', [[L.warn, 'ts-only']]], ['tick', 600], ['check']])
  assert.equal(coreDiag().core, 'ts')
  const instances = wasmDiag().instances
  await replay([
    ['view-unmount'],
    ['view-mount'],
    ['emit', [[L.info, 'rust-again']]],
    ['tick', 600],
    ['check'],
  ])
  assert.equal(wasmDiag().instances, instances + 1)
  assert.equal(coreDiag().core, 'rust-wasm')
  assert.deepEqual(
    cand.logs.logs.value.map((r) => `${r.seq} ${r.payload}`),
    ['4 rust-again', '3 ts-only', '2 trap-batch', '1 before-trap'],
  )
})

await test('灵敏度负对照：语义有偏差的结果必须被回放判为不一致', async () => {
  const deviants = {
    'debug 记为 info': (rows) => rows.map((r) => (r.type === 'debug' ? { ...r, type: 'info' } : r)),
    时间戳被改写: (rows) => rows.map((r) => ({ ...r, time: '99:99:99' })),
    重号: (rows) => rows.map((r, k) => (k === 1 ? { ...r, seq: rows[0].seq } : r)),
    漏行: (rows) => rows.slice(1),
  }
  const caught = []
  for (const [name, patch] of Object.entries(deviants)) {
    await start({ level: 'debug' })
    await replay([
      ['emit', mixed('d')],
      ['tick', 600],
    ])
    cand.logs.logs.value = patch(cand.logs.logs.value)
    try {
      await replay([['check']])
    } catch (error) {
      if (error?.code === 'ERR_ASSERTION') caught.push(name)
      else throw error
    }
  }
  assert.deepEqual(caught, Object.keys(deviants))
  return `已捕获：${caught.join('、')}`
})

await test('WASM 未就绪：从未进入日志页 / 加载失败 / 离页释放 → TS 镜像运行，结果与 beta.8 一致', async () => {
  const modes = {
    从未进入日志页: async () => start({ page: false }),
    加载失败: async () => {
      unmountLogPage()
      wasmLoad.failLoad = true
      try {
        assert.equal(await mountLogPage(), false)
      } finally {
        wasmLoad.failLoad = false
      }
      await resetBoth()
      globalThis.__nkClock = () => '10:00:00'
      tick(10_000)
      await both((i) => i.logs.initLogs())
    },
    离页释放: async () => {
      await start()
      unmountLogPage()
    },
  }
  for (const [name, setup] of Object.entries(modes)) {
    await setup()
    const before = wasmDiag()
    assert.equal(before.memoryBytes, 0, name)
    await replay(scenarios.minimal)
    await replay(scenarios.pauseClear)
    assert.equal(coreDiag().core, 'ts', name)
    assert.equal(wasmDiag().calls.core, before.calls.core, `${name}：不应尝试 WASM`)
    unmountLogPage()
  }
})

await test('TS 镜像 → 新 WASM 实例：离页期间的历史与序号在回页首条命令时整批恢复进 Rust 并续号', async () => {
  await start({ page: false })
  await replay([
    [
      'emit',
      [
        [L.info, 'x'],
        [L.debug, 'filtered'],
        [L.info, 'y'],
      ],
    ],
    ['tick', 600],
    ['emit', [[L.warn, 'pending-z']]],
  ])
  assert.equal(coreDiag().core, 'ts')
  const before = wasmDiag()
  await replay([['view-mount'], ['emit', [[L.info, 'w']]], ['tick', 600], ['check']])
  const after = wasmDiag()
  assert.equal(coreDiag().core, 'rust-wasm')
  assert.equal(after.core.batches, before.core.batches + 1)
  assert.equal(after.core.admitted, before.core.admitted + 1)
  assert.deepEqual(
    cand.logs.logs.value.map((r) => `${r.seq} ${r.payload}`),
    ['4 w', '3 pending-z', '2 y', '1 x'],
  )
})

// ---- 真实 Rust 统一核心断言（原「待整合」4 项）----
await test('真实 Rust 核心 × 全场景同源回放：诊断 calls.core / core.batches / core.admitted 均增长，会话核心为 rust-wasm、无 trap 无回退', async () => {
  const lines = []
  const all = { ...scenarios, levels: null }
  for (const [name, steps] of Object.entries(all)) {
    const levels = steps
      ? ['info']
      : ['trace', 'debug', 'warning', 'error', 'fatal', 'panic', 'silent']
    for (const level of levels) {
      await start({ level })
      const before = wasmDiag()
      const diagBefore = coreDiag()
      const run = steps ?? [
        ['emit', mixed('a')],
        ['tick', 600],
        ['emit', mixed('b')],
        ['tick', 600],
        ['check'],
      ]
      // viewLifecycle 会主动离页（期间按契约由 TS 镜像运行），其余场景全程在页
      await replay(run)
      const after = wasmDiag()
      const diag = coreDiag()
      assert.equal(
        after.releases - before.releases,
        name === 'viewLifecycle' ? 1 : 0,
        `${name} 发生释放`,
      )
      assert.equal(diag.traps, diagBefore.traps, `${name} 发生 trap`)
      assert.ok(after.calls.core > before.calls.core, `${name} calls.core`)
      assert.ok(after.core.batches > before.core.batches, `${name} core.batches`)
      if (level !== 'silent')
        assert.ok(after.core.admitted > before.core.admitted, `${name} core.admitted`)
      assert.equal(diag.core, 'rust-wasm', `${name} 会话核心`)
      if (name !== 'viewLifecycle') {
        assert.equal(diag.dispatches.ts, diagBefore.dispatches.ts, `${name} 不应有 TS 镜像执行`)
      }
      lines.push(
        `${name}${steps ? '' : `:${level}`} core+${after.calls.core - before.calls.core}/batches+${after.core.batches - before.core.batches}/admitted+${after.core.admitted - before.core.admitted}`,
      )
    }
  }
  return lines.join('; ')
})

await test('真实 WASM trap 无损降级：当批（Rust 已处理、TS 未提交）完整、历史与最大序号不变、不重号', async () => {
  await start()
  const trapsBefore = coreDiag().traps
  const trap = { fired: false }
  const batch = Array.from({ length: 4 }, (_, k) => [L.info, `trap-batch-${k}`])
  const checks = await replay(
    [
      ['emit', Array.from({ length: 5 }, (_, k) => [L.info, `h${k}`])],
      ['tick', 600],
      [
        'emit',
        [
          [L.info, 'p0'],
          [L.debug, 'rejected'],
          [L.info, 'p1'],
          [L.info, 'p2'],
        ],
      ],
      ['emit', batch],
      ['check'],
      ['tick', 600],
      ['check'],
    ],
    { armAt: 3, trap },
  )
  assert.ok(trap.fired, 'trap 未触发')
  const rows = checks.at(-1).rows
  const seqs = rows.map((r) => r.seq)
  assert.equal(rows.length, 12)
  assert.equal(Math.max(...seqs), 12)
  assert.equal(new Set(seqs).size, 12)
  assert.deepEqual(
    rows.slice(0, 4).map((r) => `${r.seq} ${r.payload}`),
    ['12 trap-batch-3', '11 trap-batch-2', '10 trap-batch-1', '9 trap-batch-0'],
  )
  assert.equal(coreDiag().core, 'ts')
  assert.equal(coreDiag().traps - trapsBefore, 1)
  return `trap 后 ${rows.length} 行，最大序号 ${Math.max(...seqs)}，当批 4 行完整`
})

await test('Rust 导出逐字节一致：真实 WASM 全量 TSV 与 formatLogsForExportTs、beta.8 导出逐字节相同', async () => {
  await start({ level: 'trace' })
  const many = Array.from({ length: 300 }, (_, k) => [
    k % 7,
    `cat${k % 5} 内容 ${k}\t制表\n换行 😀 \ud800 \uFEFF ${'长'.repeat(k % 40)}`,
  ])
  await replay([['emit', many], ['tick', 600], ['emit', mixed('z')], ['tick', 600], ['check']])
  const rows = cand.logs.logs.value
  const before = wasmDiag()
  const rust = cand.bridge.formatLogsForExport(rows)
  assert.ok(wasmDiag().calls.export > before.calls.export, '导出未走 WASM')
  const ts = cand.bridge.formatLogsForExportTs(rows)
  const beta8 = base.bridge.formatLogsForExport(base.logs.logs.value)
  assert.equal(Buffer.compare(Buffer.from(rust), Buffer.from(ts)), 0)
  assert.equal(Buffer.compare(Buffer.from(rust), Buffer.from(beta8)), 0)
  return `${rows.length} 行，${Buffer.byteLength(rust)} B`
})

await test('单订阅：每帧只派发一次核心命令（无双算），离页/回页、级别切换、切换后端后活跃订阅恒为 1', async () => {
  const fs = await import('node:fs')
  const src = (file) => fs.readFileSync(`${repo}/${file}`, 'utf8')
  // 静态：只有 logs.ts 订阅驱动并持有唯一的核心控制器；只有 bridge 构造 createLogCore
  const logsTs = src('src/assembly/logs.ts')
  assert.equal(logsTs.match(/driver\(\)\.logs\.subscribe\(/g)?.length, 1)
  assert.equal(logsTs.match(/createLogCoreStream\(/g)?.length, 1)
  const code = (file) =>
    src(file)
      .split('\n')
      .filter((line) => !line.trim().startsWith('//'))
      .join('\n')
  assert.equal(code('src/helper/log-wasm-bridge.ts').match(/createLogCore\(\)/g)?.length, 1)
  for (const file of [
    'src/assembly/logs.ts',
    'src/views/LogsPage.vue',
    'src/components/controls/LogsCtrl.tsx',
  ]) {
    assert.ok(!/createLogCore\(/.test(code(file)), `${file} 不应自建核心`)
  }

  await start()
  cand.h.hub.subscriptions = 0
  base.h.hub.subscriptions = 0
  const before = wasmDiag()
  const diagBefore = coreDiag()
  await replay([
    ['emit', [[L.info, 'one']]], // batch + 前沿 flush
    ['emit', [[L.info, 'two']]], // batch（尾沿已排）
    ['tick', 600], // flush
    ['check'],
  ])
  const after = wasmDiag()
  const diag = coreDiag()
  assert.equal(after.calls.core - before.calls.core, 4, '每条命令只尝试一次 WASM')
  assert.equal(diag.dispatches.rust - diagBefore.dispatches.rust, 4)
  assert.equal(after.core.batches - before.core.batches, 2, '每帧一次 batch')
  assert.equal(after.core.admitted - before.core.admitted, 2)
  assert.equal(cand.h.hub.streams.size, 1)

  await replay([
    ['view-unmount'],
    ['emit', [[L.info, 'off-page']]],
    ['tick', 600],
    ['check'],
    ['view-mount'],
    ['emit', [[L.info, 'back']]],
    ['tick', 600],
    ['check'],
    ['level', 'debug'],
    ['switch', 'backend-z'],
    ['emit', [[L.debug, 'new-session']]],
    ['tick', 600],
    ['check'],
  ])
  assert.equal(cand.h.hub.streams.size, 1)
  assert.equal(cand.h.hub.subscriptions, base.h.hub.subscriptions)
  assert.equal(coreDiag().core, 'rust-wasm')
  return `被测累计订阅 ${cand.h.hub.subscriptions} 次 = 基线 ${base.h.hub.subscriptions} 次，活跃 1`
})

await resetBoth()
unmountLogPage()
mock.timers.reset()
console.log(
  `\n# log-replay-parity: ${results.passed} passed, ${results.failed} failed, ${results.skipped} skipped`,
)
if (results.failed) {
  console.log(`# failed: ${failures.join(' | ')}`)
  process.exitCode = 1
}
