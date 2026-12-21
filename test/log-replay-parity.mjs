// node test/log-replay-parity.mjs
// #61 同源回放：同一份日志输入同时喂给 beta.8 基线（git show 179e2c9 的原文件）与当前被测路径，
// 在每个检查点逐项比对：保留行（含字段顺序）、页面可见集、统计/下拉选项、全量 TSV 导出（逐字节）、
// 暂停状态、活跃订阅数。
// 被测路径加载真实 log-card-renderer.ts 与真实 log-card-render.wasm（架构师 350f8a61：统一 Rust 日志核心 +
// 已发布历史直读摘要凭证），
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
// 架构师文件守卫基准（#72 beta.14）：350f8a61 = beta.12 b5523900 + 已发布历史直读摘要
const ARCHITECT_COMMIT = '350f8a6147f073f13c8774a4aedd0b26923ded63'
const ARCHITECT_FILES = [
  'rust',
  'src/components/logs/log-card-render.wasm',
  'src/components/logs/log-card-renderer.ts',
  'test/log-wasm-ops.mjs',
]
// 声明文件守卫基准（#76 beta.14）：仅同步 log-card-render.wasm 字节数与 SHA-256 的独立提交
const NOTICES_COMMIT = '419c3696a4106fc8eb20949ec6948019ee0746d6'
const NOTICES_FILES = ['public/THIRD_PARTY_NOTICES.md']
const ARCHITECT_WASM = {
  path: 'src/components/logs/log-card-render.wasm',
  bytes: 46_031,
  sha256: '6ca760b50e33f9150cd795e821de64cca9674d073ec1216f667c4712f79a4ca6',
  mode: '100644',
}
const BETA12_COMMIT = 'b55239009bfada15fdb74f63eb04a1379707d1fe'
const BETA12_WASM_SHA256 = 'f4c43df19bc8f51ba5fab9836f984dd649ba50aa8628c6e79724700eb95f1540'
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

await test('高亮、搜索工具、卡片/表格组件与 log-buffer 相对 beta.8 未改动；渲染器与 WASM 与架构师 350f8a61 零漂移（字节数/SHA-256/模式）', async () => {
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
  // 工作区（含未提交改动、模式变化）对照架构师提交零漂移，且架构师目录下无未跟踪的新文件
  const drift = git('diff', '--name-only', ARCHITECT_COMMIT, '--', ...ARCHITECT_FILES)
  assert.equal(drift, '', `架构师文件漂移：${drift}`)
  const untracked = git('ls-files', '--others', '--exclude-standard', '--', ...ARCHITECT_FILES)
  assert.equal(untracked, '', `架构师目录出现未跟踪文件：${untracked}`)
  for (const file of ARCHITECT_FILES.filter((f) => f !== 'rust')) {
    assert.ok(git('ls-files', '--', file) === file, `${file} 必须仍被跟踪`)
  }
  const noticesDrift = git('diff', '--name-only', NOTICES_COMMIT, '--', ...NOTICES_FILES)
  assert.equal(noticesDrift, '', `声明文件漂移：${noticesDrift}`)
  const noticesUntracked = git('ls-files', '--others', '--exclude-standard', '--', ...NOTICES_FILES)
  assert.equal(noticesUntracked, '', `声明文件出现未跟踪文件：${noticesUntracked}`)
  for (const file of NOTICES_FILES) {
    assert.ok(git('ls-files', '--', file) === file, `${file} 必须仍被跟踪`)
  }
  const fs = await import('node:fs')
  const { createHash } = await import('node:crypto')
  const bytes = fs.readFileSync(`${repo}/${ARCHITECT_WASM.path}`)
  const sha256 = createHash('sha256').update(bytes).digest('hex')
  assert.equal(bytes.length, ARCHITECT_WASM.bytes, 'log-card-render.wasm 字节数')
  assert.equal(sha256, ARCHITECT_WASM.sha256, 'log-card-render.wasm SHA-256')
  const [mode, blob] = git('ls-files', '-s', '--', ARCHITECT_WASM.path).split(/\s+/)
  assert.equal(mode, ARCHITECT_WASM.mode, 'log-card-render.wasm Git 模式')
  assert.equal(blob, git('rev-parse', `${ARCHITECT_COMMIT}:${ARCHITECT_WASM.path}`), 'WASM blob')
  assert.equal((fs.statSync(`${repo}/${ARCHITECT_WASM.path}`).mode & 0o111) === 0, true, '不可执行')
  return `零漂移 @${ARCHITECT_COMMIT.slice(0, 8)}（声明 @${NOTICES_COMMIT.slice(0, 8)}）；WASM ${bytes.length} B ${mode} sha256 ${sha256.slice(0, 12)}…`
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

// ---- #72 beta.14：已发布快照凭证直读摘要（契约「已发布历史的类型与级别摘要」）----
const { LEVEL_ORDER } = h
const sDiag = () => {
  const d = wasmDiag()
  return {
    direct: d.summarizeDirectHits,
    packed: d.summarizePackedCalls,
    bytes: d.summarizePackedBytes,
    mismatch: d.summarizeMismatches,
    calls: d.calls.summarize,
  }
}
const sDelta = (a, b = sDiag()) => Object.fromEntries(Object.keys(a).map((k) => [k, b[k] - a[k]]))
// 逐项等价：类型顺序 + 级别键迭代顺序与计数
const canon = (s) => s && JSON.stringify({ types: s.types, counts: Object.entries(s.counts) })
const tsCanon = (rows) => canon(cand.bridge.summarizeLogTypesTs(rows, LEVEL_ORDER))
const rowsOf = () => cand.logs.logs.value
const snapshotOf = (rows) => renderer.getLogSummarySnapshot(rows)
const original = (rows) => renderer.summarizeLogTypesWithWasm(rows) // 不传凭证：beta.12 原调用形态

// beta.12 真实对照：b5523900 的 log-card-renderer.ts + log-card-render.wasm（45,118 B）独立实例
const beta12 = await (async () => {
  const fs = await import('node:fs')
  const os = await import('node:os')
  const path = await import('node:path')
  const { pathToFileURL } = await import('node:url')
  const { createHash } = await import('node:crypto')
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'nk72-beta12-'))
  process.on('exit', () => fs.rmSync(dir, { recursive: true, force: true }))
  const show = (file) =>
    execFileSync('git', ['show', `${BETA12_COMMIT}:${file}`], { cwd: repo, maxBuffer: 1 << 26 })
  const file = path.join(dir, 'log-card-renderer.ts')
  fs.writeFileSync(file, show('src/components/logs/log-card-renderer.ts'))
  const bytes = show('src/components/logs/log-card-render.wasm')
  assert.equal(createHash('sha256').update(bytes).digest('hex'), BETA12_WASM_SHA256)
  const asset = pathToFileURL(path.join(repo, 'src/components/logs/log-card-render.wasm')).href
  const mod = await import(`${pathToFileURL(file).href}?nk=b12`)
  const harnessFetch = globalThis.fetch
  globalThis.fetch = async (url, init) =>
    String(url) === asset ? new Response(bytes) : harnessFetch(url, init)
  const scope = h.vue.effectScope()
  const warn = console.warn
  console.warn = () => {} // provide() 在组件外调用的开发期告警
  try {
    scope.run(() => mod.provideLogCardRenderer(() => true))
  } finally {
    console.warn = warn
  }
  const deadline = performance.now() + 5000
  while (mod.getLogWasmDiagnostics().memoryBytes === 0 && performance.now() < deadline) {
    await new Promise((resolve) => setImmediate(resolve))
  }
  globalThis.fetch = harnessFetch
  assert.ok(mod.getLogWasmDiagnostics().memoryBytes > 0, 'beta.12 WASM 未就绪')
  return {
    summarize: (rows) => {
      const before = mod.getLogWasmDiagnostics().calls.summarize
      const result = mod.summarizeLogTypesWithWasm(rows)
      assert.equal(mod.getLogWasmDiagnostics().calls.summarize, before + 1, 'beta.12 摘要未走 WASM')
      return result
    },
    stop: () => scope.stop(),
  }
})()

/** 同一行数组上：直读结果 = beta.12 WASM = TS = 不传凭证的原打包路径 */
const assertEquivalent = (rows, summary, label) => {
  const expected = tsCanon(rows)
  assert.equal(canon(summary), expected, `${label} 直读 vs TS`)
  assert.equal(canon(beta12.summarize(rows)), expected, `${label} vs beta.12`)
}

await test('直读 × 全场景同源回放：在页检查点摘要全部直读（direct 每点 +2 递增，打包 0 次 0 字节），与 beta.8、beta.12、TS、原打包路径逐项等价；同输入原路径打包次数与字节对照', async () => {
  const lines = []
  const total = { direct: 0, directPacked: 0, directBytes: 0, origPacked: 0, origBytes: 0 }
  const all = { ...scenarios, search: [...searchData, ...views.map((view) => ['check', view])] }
  for (const [name, steps] of Object.entries(all)) {
    await start()
    let prev = sDiag()
    let lastDirect = prev.direct
    const sum = { checks: 0, ts: 0, direct: 0, packed: 0, bytes: 0, origPacked: 0, origBytes: 0 }
    await replay(steps, {
      onCheck: (left, right) => {
        const d = sDelta(prev)
        const rows = rowsOf()
        sum.checks++
        if (wasmDiag().memoryBytes > 0) {
          assert.deepEqual(d, { direct: 2, packed: 0, bytes: 0, mismatch: 0, calls: 2 }, name)
          assert.ok(prev.direct + d.direct > lastDirect, `${name} direct 递增`)
          lastDirect = prev.direct + d.direct
          // 同一输入、同样两次调用（下拉选项 + 统计）改走原打包路径做对照
          const o = sDiag()
          assert.equal(canon(original(rows)), canon(right.summary), `${name} 原路径`)
          assert.equal(canon(original(rows)), canon(right.summary), `${name} 原路径`)
          const od = sDelta(o)
          assert.equal(od.packed, 2)
          assert.equal(od.direct, 0)
          sum.origPacked += od.packed
          sum.origBytes += od.bytes
        } else {
          assert.deepEqual(d, { direct: 0, packed: 0, bytes: 0, mismatch: 0, calls: 0 }, name)
          sum.ts++ // 离页：渲染器未就绪，bridge 回退 TS
        }
        sum.direct += d.direct
        sum.packed += d.packed
        sum.bytes += d.bytes
        assert.equal(canon(right.summary), canon(left.summary), `${name} vs beta.8`)
        assertEquivalent(rows, right.summary, name)
        prev = sDiag()
      },
    })
    for (const key of ['direct', 'origPacked', 'origBytes']) total[key] += sum[key]
    total.directPacked += sum.packed
    total.directBytes += sum.bytes
    lines.push(
      `${name}: ${sum.checks} 点 直读 ${sum.direct} 次/打包 ${sum.packed} 次 ${sum.bytes} B｜原路径打包 ${sum.origPacked} 次 ${sum.origBytes} B${sum.ts ? `｜离页 TS ${sum.ts} 点` : ''}`,
    )
  }
  assert.equal(total.directPacked, 0)
  assert.equal(total.directBytes, 0)
  console.log(`  # ${lines.join('\n  # ')}`)
  return `合计 直读 ${total.direct} 次、打包 ${total.directPacked} 次 ${total.directBytes} B；原路径打包 ${total.origPacked} 次 ${total.origBytes} B`
})

await test('直读 vs 原路径：同一份 180 行发布历史（7 级、Unicode、数字/原型键分类）打包次数与字节对照，结果与 beta.12 逐项等价', async () => {
  await start({ level: 'trace' })
  const words = ['dns:', 'router:', '__proto__', 'constructor', 'toString', '12', '2', '中文', '😀']
  const many = Array.from({ length: 180 }, (_, k) => [
    k % 7,
    `${words[k % words.length]} 内容 ${k}\t${'长'.repeat(k % 30)} \ud800`,
  ])
  await replay([['emit', many], ['tick', 600], ['check']])
  const rows = rowsOf()
  assert.equal(rows.length, 180)
  const a = sDiag()
  const direct = cand.bridge.summarizeLogTypes(rows, LEVEL_ORDER)
  const d = sDelta(a)
  const b = sDiag()
  const packed = original(rows)
  const p = sDelta(b)
  assert.deepEqual(d, { direct: 1, packed: 0, bytes: 0, mismatch: 0, calls: 1 })
  assert.equal(p.packed, 1)
  assert.equal(p.direct, 0)
  assert.ok(p.bytes > 10_000, `原路径字节 ${p.bytes}`)
  assert.equal(canon(packed), canon(direct))
  assertEquivalent(rows, direct, '180 行')
  assert.equal(
    canon(direct),
    canon(base.bridge.summarizeLogTypes(base.logs.logs.value, LEVEL_ORDER)),
  )
  return `直读 ${d.direct} 次 打包 ${d.packed} 次 ${d.bytes} B；原路径 打包 ${p.packed} 次 ${p.bytes} B`
})

await test('类型与级别、计数排序：数字/原型键、未知分类、空 payload 的迭代顺序与计数与 beta.12、TS 逐项一致（直读）', async () => {
  await start({ level: 'trace' })
  await replay([
    [
      'emit',
      [
        [L.error, '12 numeric first'],
        [L.trace, 'constructor x'],
        [L.info, '__proto__ y'],
        [L.warn, ''],
        [L.debug, 'toString z'],
        [L.panic, 'b-cat'],
        [L.fatal, 'a-cat tail'],
        [L.info, '2 two'],
        [L.info, ' leading'],
      ],
    ],
    ['tick', 600],
    ['check'],
  ])
  const rows = rowsOf()
  const a = sDiag()
  const options = cand.bridge.summarizeLogFilterOptions(rows, LEVEL_ORDER)
  const summary = cand.bridge.summarizeLogTypes(rows, LEVEL_ORDER)
  assert.equal(sDelta(a).direct, 2)
  assert.equal(sDelta(a).packed, 0)
  assertEquivalent(rows, summary, '排序')
  assert.deepEqual(
    options,
    base.bridge.summarizeLogFilterOptions(base.logs.logs.value, LEVEL_ORDER),
  )
  return `levels=${options.levels.join(',')} types=${summary.types.join(',')}`
})

await test('暂停/恢复：pending 与暂停期间占号的行不混入摘要；暂停保留同一凭证，恢复发布后换新凭证', async () => {
  await start()
  await replay([
    [
      'emit',
      [
        [L.info, 'pub-a one'],
        [L.warn, 'pub-b two'],
      ],
    ],
    ['tick', 100], // 前沿已发布；下一帧在节流窗口内只入 pending
    ['emit', [[L.error, 'pending-c three']]],
    ['check'],
  ])
  const published = rowsOf()
  const token = snapshotOf(published)
  assert.ok(token, '已发布数组应有凭证')
  const has = (summary, type) => summary.types.includes(type)
  let a = sDiag()
  let summary = cand.bridge.summarizeLogTypes(published, LEVEL_ORDER)
  assert.equal(sDelta(a).direct, 1)
  assert.ok(!has(summary, 'pending-c'), 'pending 混入摘要')
  assert.equal(summary.counts.error, undefined)
  assertEquivalent(published, summary, 'pending')
  await replay([['pause'], ['emit', [[L.fatal, 'paused-d four']]], ['tick', 600], ['check']])
  assert.equal(rowsOf(), published, '暂停期间发布数组不变')
  assert.equal(snapshotOf(published), token, '暂停保留凭证')
  a = sDiag()
  summary = cand.bridge.summarizeLogTypes(published, LEVEL_ORDER)
  assert.deepEqual(sDelta(a), { direct: 1, packed: 0, bytes: 0, mismatch: 0, calls: 1 })
  assert.ok(!has(summary, 'pending-c') && !has(summary, 'paused-d'))
  await replay([['pause'], ['check']]) // 恢复：发布暂停前的 pending-c，暂停期间的 paused-d 只占号
  const resumed = rowsOf()
  assert.notEqual(resumed, published)
  const fresh = snapshotOf(resumed)
  assert.ok(fresh && fresh !== token, '恢复发布应签发新凭证')
  assert.equal(snapshotOf(published), undefined, '旧数组不再可取证')
  a = sDiag()
  summary = cand.bridge.summarizeLogTypes(resumed, LEVEL_ORDER)
  assert.deepEqual(sDelta(a), { direct: 1, packed: 0, bytes: 0, mismatch: 0, calls: 1 })
  assert.ok(has(summary, 'pending-c') && !has(summary, 'paused-d'))
  assertEquivalent(resumed, summary, '恢复')
  // 旧凭证 + 旧数组 → 失配，准确退回原路径
  a = sDiag()
  const stale = renderer.summarizeLogTypesWithWasm(published, token)
  assert.deepEqual(sDelta(a), {
    direct: 0,
    packed: 1,
    bytes: sDelta(a).bytes,
    mismatch: 1,
    calls: 1,
  })
  assertEquivalent(published, stale, '旧凭证')
  return `暂停前 ${published.length} 行 → 恢复后 ${resumed.length} 行，旧凭证失配退回打包 ${sDelta(a).bytes} B`
})

await test('清空与跨限淘汰：清空后保留核心发布的冻结空数组（可直读）；淘汰行不计入摘要', async () => {
  await start()
  await replay([['limit', 5], ['emit', mixed('x')], ['emit', mixed('y')], ['tick', 600], ['check']])
  const kept = rowsOf()
  assert.equal(kept.length, 5)
  let a = sDiag()
  const summary = cand.bridge.summarizeLogTypes(kept, LEVEL_ORDER)
  assert.deepEqual(sDelta(a), { direct: 1, packed: 0, bytes: 0, mismatch: 0, calls: 1 })
  assert.equal(
    Object.values(summary.counts).reduce((x, y) => x + y, 0),
    5,
    '淘汰行混入摘要',
  )
  assertEquivalent(kept, summary, '淘汰')
  await replay([['clear'], ['check']])
  const cleared = rowsOf()
  assert.equal(cleared.length, 0)
  assert.ok(Object.isFrozen(cleared) && snapshotOf(cleared), '清空后应为核心发布的数组')
  a = sDiag()
  assertEquivalent(cleared, cand.bridge.summarizeLogTypes(cleared, LEVEL_ORDER), '清空')
  assert.deepEqual(sDelta(a), { direct: 1, packed: 0, bytes: 0, mismatch: 0, calls: 1 })
  assert.equal(snapshotOf(kept), undefined)
  await replay([['limit', 1000]])
  return `保留 ${kept.length} 行直读；清空后空数组直读`
})

await test('重连、切级别与切后端：换代/重置后旧凭证失配退回原路径，不串数据；新发布直读', async () => {
  await start()
  const probe = async (step, label) => {
    await replay([['emit', [[L.info, `${label}-old 1`]]], ['tick', 600], ['check']])
    const oldRows = rowsOf()
    const token = snapshotOf(oldRows)
    assert.ok(token)
    await replay([...step, ['emit', [[L.warn, `${label}-new 2`]]], ['tick', 600], ['check']])
    const rows = rowsOf()
    assert.notEqual(rows, oldRows)
    assert.equal(snapshotOf(oldRows), undefined, `${label} 旧数组仍可取证`)
    let a = sDiag()
    const viaOld = renderer.summarizeLogTypesWithWasm(rows, token)
    const d = sDelta(a)
    assert.deepEqual({ ...d, bytes: 0 }, { direct: 0, packed: 1, bytes: 0, mismatch: 1, calls: 1 })
    assertEquivalent(rows, viaOld, `${label} 旧凭证 + 新数组`)
    a = sDiag()
    const current = cand.bridge.summarizeLogTypes(rows, LEVEL_ORDER)
    assert.deepEqual(sDelta(a), { direct: 1, packed: 0, bytes: 0, mismatch: 0, calls: 1 })
    assertEquivalent(rows, current, label)
    assert.ok(!current.types.includes(`${label}-old`), `${label} 旧代数据串入`)
    return `${label}: 失配打包 ${d.bytes} B`
  }
  const out = [
    await probe([['emit', [], { reset: true }]], 'reset'),
    await probe([['emit', [[L.info, 'first-after']], { reconnect: true }]], 'reconnect'),
    await probe([['level', 'debug']], 'level'),
    await probe([['switch', 'backend-q']], 'backend'),
  ]
  return out.join('；')
})

await test('切页释放与回页恢复：离页 TS、回页新实例首次发布前走打包、发布后直读；跨实例旧凭证失配', async () => {
  await start()
  await replay([['emit', mixed('on')], ['tick', 600], ['check']])
  const onPage = rowsOf()
  const token = snapshotOf(onPage)
  assert.ok(token)
  await replay([['view-unmount'], ['emit', [[L.info, 'off 1']]], ['tick', 600], ['check']])
  assert.equal(snapshotOf(rowsOf()), undefined, '离页无凭证')
  let a = sDiag()
  assertEquivalent(rowsOf(), cand.bridge.summarizeLogTypes(rowsOf(), LEVEL_ORDER), '离页')
  assert.deepEqual(sDelta(a), { direct: 0, packed: 0, bytes: 0, mismatch: 0, calls: 0 })
  await replay([['view-mount']])
  const before = rowsOf()
  assert.equal(snapshotOf(before), undefined, '新实例在首次有效发布前不签发凭证')
  a = sDiag()
  assertEquivalent(before, cand.bridge.summarizeLogTypes(before, LEVEL_ORDER), '回页未发布')
  const packed = sDelta(a)
  assert.equal(packed.packed, 1)
  assert.equal(packed.direct, 0)
  a = sDiag()
  assertEquivalent(onPage, renderer.summarizeLogTypesWithWasm(onPage, token), '跨实例旧凭证')
  assert.equal(sDelta(a).mismatch, 1)
  assert.equal(sDelta(a).packed, 1)
  await replay([['emit', [[L.info, 'back 1']]], ['tick', 600], ['check']])
  a = sDiag()
  assertEquivalent(rowsOf(), cand.bridge.summarizeLogTypes(rowsOf(), LEVEL_ORDER), '回页发布后')
  assert.deepEqual(sDelta(a), { direct: 1, packed: 0, bytes: 0, mismatch: 0, calls: 1 })
  return `回页首次发布前打包 ${packed.bytes} B，发布后直读`
})

await test('伪造凭证、拷贝与筛选结果：失配准确退回原路径（打包计数增加、摘要仍正确）', async () => {
  await start()
  await replay([...searchData, ['check']])
  const rows = rowsOf()
  const token = snapshotOf(rows)
  const cases = [
    ['伪造 Symbol', rows, Symbol('forged'), 1],
    ['拷贝数组 + 真凭证', [...rows], token, 1],
    ['筛选结果 + 真凭证', cand.bridge.selectVisibleLogs(rows, 'dns:', '', ''), token, 1],
    ['拷贝数组（bridge 取证）', [...rows], undefined, 0],
  ]
  const out = []
  for (const [label, input, tok, mismatch] of cases) {
    const a = sDiag()
    const summary =
      tok === undefined
        ? cand.bridge.summarizeLogTypes(input, LEVEL_ORDER)
        : renderer.summarizeLogTypesWithWasm(input, tok)
    const d = sDelta(a)
    assert.equal(d.direct, 0, label)
    assert.equal(d.packed, 1, label)
    assert.equal(d.mismatch, mismatch, label)
    assert.ok(d.bytes > 0, label)
    assertEquivalent(input, summary, label)
    out.push(`${label} 打包 +${d.packed} ${d.bytes} B`)
  }
  const a = sDiag()
  cand.bridge.summarizeLogTypes(rows, LEVEL_ORDER)
  assert.deepEqual(sDelta(a), { direct: 1, packed: 0, bytes: 0, mismatch: 0, calls: 1 })
  return out.join('；')
})

await test('故障回退：强制 summarize trap 与 core trap → 释放实例、TS 承接摘要，不丢历史；回页发布后恢复直读', async () => {
  await start()
  await replay([['emit', mixed('h')], ['tick', 600], ['check']])
  const rows = rowsOf()
  const releases = wasmDiag().releases
  renderer.setLogWasmForcedFailure('summarize')
  let summary
  try {
    summary = cand.bridge.summarizeLogTypes(rows, LEVEL_ORDER)
  } finally {
    renderer.setLogWasmForcedFailure(null)
  }
  assert.equal(wasmDiag().releases, releases + 1, 'summarize trap 未释放实例')
  assertEquivalent(rows, summary, 'summarize trap → TS')
  await replay([['emit', [[L.info, 'after-summarize-trap 1']]], ['tick', 600], ['check']])
  assert.equal(rowsOf().length, rows.length + 1, '历史丢失')
  assert.equal(coreDiag().core, 'ts')
  // 回页：新实例恢复镜像，首次发布后直读
  await replay([['view-mount'], ['emit', [[L.warn, 'remount 1']]], ['tick', 600], ['check']])
  let a = sDiag()
  assertEquivalent(rowsOf(), cand.bridge.summarizeLogTypes(rowsOf(), LEVEL_ORDER), '回页直读')
  assert.equal(sDelta(a).direct, 1)
  // core trap：Rust 已处理、TS 未提交时释放实例，TS 镜像重跑；摘要随之走 TS
  const trap = { fired: false }
  const beforeTrap = rowsOf().length
  await replay([['emit', [[L.error, 'core-trap 1']]], ['tick', 600], ['check']], {
    armAt: 0,
    trap,
  })
  assert.ok(trap.fired, 'core trap 未触发')
  const after = rowsOf()
  assert.equal(after.length, beforeTrap + 1)
  assert.equal(snapshotOf(after), undefined, '释放后无凭证')
  a = sDiag()
  assertEquivalent(after, cand.bridge.summarizeLogTypes(after, LEVEL_ORDER), 'core trap → TS')
  assert.equal(sDelta(a).calls, 0)
  await replay([['view-mount'], ['emit', [[L.info, 'recovered 1']]], ['tick', 600], ['check']])
  a = sDiag()
  assertEquivalent(rowsOf(), cand.bridge.summarizeLogTypes(rowsOf(), LEVEL_ORDER), '恢复直读')
  assert.equal(sDelta(a).direct, 1)
  return `summarize trap 与 core trap 后 TS 承接，历史 ${rowsOf().length} 行完整，回页恢复直读`
})

beta12.stop()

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
