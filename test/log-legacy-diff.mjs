// node test/log-legacy-diff.mjs
// #61 旧差异负测：最小反例「默认 info 下依次收到 info A、debug B、info C」。
//   期望（beta.8 产品行为）：显示与导出精确为「2 C」「1 A」。
//   beta.11 旧核心（提交 bba84f9 的 experiments/gpui-log-prototype/core = nk-log-core）：
//   全级别先编号入库、显示时再筛选 → 显示「3 C」「1 A」，导出含「2 B」。
//
// 复现方法（三路，互相印证）：
//   1. 真实 Rust：用 `git show bba84f9:…` 把 nk-log-core 的 Cargo.toml、src/lib.rs、Cargo.lock 原样取到
//      系统临时目录（只读参考，不 checkout、不合入），附加一个集成测试，以 cargo --offline 编译运行。
//      入库/编号/导出走真实 LogBuffer；显示筛选按 ui/src/logs.rs 第 161-167 行的 matches()
//      （默认 LevelFilter::InfoAndAbove ⇒ row.level <= 4）逐字转写——UI crate 依赖 gpui，不在此编译。
//      本机无 cargo、离线依赖缺失或提交不存在时，此路记为 skipped，不冒充通过。
//   2. 行为模型（JS）：按 lib.rs LogBuffer::ingest/tick/export 语义写成的模型，仅作对照，
//      其结论以第 1 路真实结果为准（两者不一致即失败）。
//   3. beta.8 基线与被测路径：通过同源回放夹具运行 179e2c9 原文件与当前工作区。
// 构建产物放 /tmp/nk61-cargo-target（仓库外）。
import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { mock } from 'node:test'

const LEGACY_COMMIT = 'bba84f97d6afb7fa97e63eacfab98c74b39e8440'
const CORE = 'experiments/gpui-log-prototype'
const TIME = '10:00:00'
const INPUT = [
  [4, 'A'], // info
  [5, 'B'], // debug
  [4, 'C'], // info
]
const EXPECTED_BETA8 = {
  visible: ['2 C', '1 A'],
  exportTsv: `2    \t${TIME}\tinfo   \tC\n1    \t${TIME}\tinfo   \tA`,
}
const EXPECTED_LEGACY = {
  visible: ['3 C', '1 A'],
  exportTsv: `3    \t${TIME}\tinfo   \tC\n2    \t${TIME}\tdebug  \tB\n1    \t${TIME}\tinfo   \tA`,
}

const results = { passed: 0, failed: 0, skipped: 0 }
const test = async (name, fn) => {
  try {
    const detail = await fn()
    if (detail === 'SKIP' || detail?.startsWith?.('SKIP')) {
      results.skipped++
      console.log(`skipped - ${name}  ${detail.slice(5)}`)
      return
    }
    results.passed++
    console.log(`ok - ${name}${detail ? `  ${detail}` : ''}`)
  } catch (error) {
    results.failed++
    console.log(
      `not ok - ${name}\n  ${String(error?.stack ?? error)
        .split('\n')
        .slice(0, 5)
        .join('\n  ')}`,
    )
  }
}

// ---- 1. 真实 nk-log-core（bba84f9）----
const RUST_TEST = `
use nk_log_core::{LogBatch, LogBuffer, LogMessage, LEVELS};
use std::time::Duration;

// ui/src/logs.rs#L161-167 matches() 的默认分支 LevelFilter::InfoAndAbove，空搜索
fn visible_default(row_level: usize) -> bool { row_level <= 4 }

#[test]
fn nk61_minimal_counterexample() {
    let mut logs = LogBuffer::new(1000); // ui/src/logs.rs#L479 固定上限
    let batch = LogBatch {
        messages: vec![${INPUT.map(([l, m]) => `LogMessage { level: ${l}, message: "${m}".into() }`).join(', ')}],
        reset: false,
    };
    logs.ingest(batch, Duration::from_millis(0), "${TIME}");
    logs.tick(Duration::from_millis(600));
    let visible: Vec<String> = logs.rows.iter()
        .filter(|row| visible_default(row.level))
        .map(|row| format!("{} {}", row.seq, row.text)).collect();
    let export = logs.export();
    println!("NK61-VISIBLE={}", visible.join("|"));
    println!("NK61-EXPORT={}", export.replace('\\t', "\\\\t").replace('\\n', "\\\\n"));
    println!("NK61-LEVELS={}", LEVELS.join(","));
}
`

const runLegacyRust = () => {
  const cargo = spawnSync('cargo', ['--version'], { encoding: 'utf8' })
  if (cargo.status !== 0) return { skip: '本机无 cargo' }
  let show
  try {
    show = (path) =>
      execFileSync('git', ['show', `${LEGACY_COMMIT}:${path}`], {
        encoding: 'utf8',
        stdio: ['ignore', 'pipe', 'ignore'],
      })
    show(`${CORE}/core/Cargo.toml`)
  } catch {
    return { skip: `提交 ${LEGACY_COMMIT.slice(0, 7)} 不在本仓库对象库中` }
  }
  const dir = mkdtempSync(join(tmpdir(), 'nk61-legacy-core-'))
  try {
    mkdirSync(join(dir, 'src'))
    mkdirSync(join(dir, 'tests'))
    writeFileSync(join(dir, 'Cargo.toml'), show(`${CORE}/core/Cargo.toml`) + '\n[workspace]\n')
    writeFileSync(join(dir, 'Cargo.lock'), show(`${CORE}/Cargo.lock`))
    writeFileSync(join(dir, 'src/lib.rs'), show(`${CORE}/core/src/lib.rs`))
    writeFileSync(join(dir, 'tests/nk61.rs'), RUST_TEST)
    const run = spawnSync(
      'cargo',
      ['test', '--offline', '--quiet', '--test', 'nk61', '--', '--nocapture'],
      {
        cwd: dir,
        encoding: 'utf8',
        env: { ...process.env, CARGO_TARGET_DIR: '/tmp/nk61-cargo-target' },
        timeout: 600_000,
      },
    )
    const out = `${run.stdout}\n${run.stderr}`
    if (run.status !== 0) {
      if (/offline|failed to download|no matching package|could not find/i.test(out)) {
        return { skip: `离线依赖不可用：${out.trim().split('\n').slice(-2).join(' ')}` }
      }
      throw new Error(`cargo test 失败：\n${out.slice(-2000)}`)
    }
    const pick = (key) => new RegExp(`${key}=(.*)`).exec(out)?.[1] ?? ''
    return {
      visible: pick('NK61-VISIBLE').split('|').filter(Boolean),
      exportTsv: pick('NK61-EXPORT').replaceAll('\\t', '\t').replaceAll('\\n', '\n'),
      levels: pick('NK61-LEVELS'),
    }
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

// ---- 2. 行为模型（按 lib.rs 语义；仅对照）----
const LEVELS = ['panic', 'fatal', 'error', 'warning', 'info', 'debug', 'trace']
const legacyModel = (input) => {
  let nextSeq = 1
  const rows = []
  for (const [level, text] of input) rows.unshift({ seq: nextSeq++, level, text }) // 全级别编号入库
  return {
    visible: rows.filter((r) => r.level <= 4).map((r) => `${r.seq} ${r.text}`), // 显示时再筛选
    exportTsv: rows
      .map((r) => `${String(r.seq).padEnd(5)}\t${TIME}\t${LEVELS[r.level].padEnd(7)}\t${r.text}`)
      .join('\n'), // 导出整个缓冲
  }
}

let rust
await test(`beta.11 旧核心（真实 Rust nk-log-core @${LEGACY_COMMIT.slice(0, 7)}）负测：显示「3 C」「1 A」、导出含「2 B」`, async () => {
  rust = runLegacyRust()
  if (rust.skip) return `SKIP ${rust.skip}`
  assert.equal(rust.levels, LEVELS.join(','))
  assert.deepEqual(rust.visible, EXPECTED_LEGACY.visible)
  assert.equal(rust.exportTsv, EXPECTED_LEGACY.exportTsv)
  assert.ok(rust.exportTsv.includes(`2    \t${TIME}\tdebug  \tB`))
  assert.notDeepEqual(rust.visible, EXPECTED_BETA8.visible)
  return `实测 visible=${JSON.stringify(rust.visible)} 导出 ${rust.exportTsv.split('\n').length} 行（含 debug B）`
})

await test('beta.11 行为模型与真实 Rust 结果一致（模型仅作对照，不替代实跑）', async () => {
  const model = legacyModel(INPUT)
  assert.deepEqual(model, EXPECTED_LEGACY)
  if (!rust || rust.skip) return `SKIP 真实 Rust 未运行，模型结论不作为复现证据`
  assert.deepEqual(model, { visible: rust.visible, exportTsv: rust.exportTsv })
})

// ---- 3. beta.8 基线与被测路径 ----
mock.timers.enable({ apis: ['setTimeout', 'Date'], now: 1_000_000 })
const h = await import('./lib/log-replay-harness.mjs')
// 被测路径挂载真实日志 WASM（等价进入日志页），接纳与编号由统一 Rust 核心完成
assert.equal(await h.mountLogPage(), true, '真实日志 WASM 未就绪')
const runProduct = async (i) => {
  await h.resetBoth()
  globalThis.__nkClock = () => TIME
  mock.timers.tick(10_000)
  i.logs.initLogs()
  i.h.hub.emit(INPUT)
  mock.timers.tick(600)
  await h.nextTick()
  const snap = h.observe(i)
  i.logs.stopLogs()
  return snap
}

let beta8
await test('beta.8 基线（179e2c9 原文件）：显示与导出精确为「2 C」「1 A」', async () => {
  beta8 = await runProduct(h.base)
  assert.deepEqual(beta8.visible, EXPECTED_BETA8.visible)
  assert.equal(beta8.exportTsv, EXPECTED_BETA8.exportTsv)
})

await test('被测路径（当前工作区）：与 beta.8 逐字节一致，且不等于 beta.11 旧结果', async () => {
  const before = h.renderer.getLogWasmDiagnostics()
  const cand = await runProduct(h.cand)
  const after = h.renderer.getLogWasmDiagnostics()
  assert.equal(h.cand.logs.getLogSessionDiagnostics().core, 'rust-wasm', '未走统一 Rust 核心')
  assert.equal(after.core.batches - before.core.batches, 1)
  assert.equal(after.core.admitted - before.core.admitted, 2) // A、C 入队，debug B 被 Rust 门槛拒绝
  assert.deepEqual(cand.visible, EXPECTED_BETA8.visible)
  assert.equal(Buffer.compare(Buffer.from(cand.exportTsv), Buffer.from(beta8.exportTsv)), 0)
  assert.notEqual(cand.exportTsv, EXPECTED_LEGACY.exportTsv)
})

await test('被测路径 + 全级别订阅（trace）：编号含 B 属正常（订阅门槛不同），与 beta.8 一致', async () => {
  const snaps = []
  for (const i of [h.base, h.cand]) {
    await h.resetBoth({ level: 'trace' })
    mock.timers.tick(10_000)
    i.logs.initLogs()
    i.h.hub.emit(INPUT)
    mock.timers.tick(600)
    snaps.push(h.observe(i, { type: 'info' }))
    i.logs.stopLogs()
  }
  assert.deepEqual(snaps[1], snaps[0])
  assert.deepEqual(snaps[0].visible, ['3 C', '1 A']) // 页面级别筛选 info：只影响可见集
  assert.ok(snaps[0].exportTsv.includes('debug  \tB')) // 全级别订阅时导出含 B，与页面筛选无关
})

h.unmountLogPage()
mock.timers.reset()
console.log(
  `\n# log-legacy-diff: ${results.passed} passed, ${results.failed} failed, ${results.skipped} skipped`,
)
if (results.failed) process.exitCode = 1
