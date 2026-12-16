// node test/version-compare.mjs [--source <version-compare.ts>] [--version-source <version.ts>]
// 面板后台更新的版本比较：纯函数表驱动断言 + checkUIUpdate 集成桩。Node 22.18+ 原生剥离 TS 类型，无额外依赖，不外联。
// - 纯函数：直接导入 src/helper/version-compare.ts。
// - 新旧对照：同一张 isConfirmedNewerRelease 表再用旧判断 Boolean(tag && tag !== `v${version}`) 跑一遍，
//   记录旧判断的失败项；旧判断必须至少失败一项，证明用例能区分新旧行为。
// - 集成桩：从 version.ts 源码中原样截取 checkUIUpdate 函数体，剥离类型后注入桩（UPDATE 由桩指定为启用的自有源）
//   （captureSession / coreReady / can / fetchPanelUpdateWithCache / autoUpgradeDashboard / upgradeUI），
//   断言 isUIUpdateAvailable 的取值与 upgradeUI 的调用次数。--version-source 可指向旧版 version.ts 做对照。
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { stripTypeScriptTypes } from 'node:module'
import { join, resolve } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { parseArgs } from 'node:util'

const { values: args } = parseArgs({
  options: {
    source: { type: 'string' },
    'version-source': { type: 'string' },
  },
})
const repo = fileURLToPath(new URL('..', import.meta.url))
const source = resolve(args.source ?? join(repo, 'src/helper/version-compare.ts'))
const versionSource = resolve(args['version-source'] ?? join(repo, 'src/assembly/version.ts'))

// stripTypeScriptTypes 为实验特性，屏蔽其告警以保持日志干净
const emitWarning = process.emitWarning
process.emitWarning = (w, ...rest) =>
  String(w).includes('stripTypeScriptTypes') ? undefined : emitWarning.call(process, w, ...rest)

const { parseVersion, compareVersions, isConfirmedNewerRelease } = await import(
  pathToFileURL(source).href
)
const {
  resolvePanelUpdateUrl,
  runPanelUpdateCheck,
  shouldAutoUpgradeKernelUI,
  resolveKernelUIUpgrade,
} = await import(pathToFileURL(join(repo, 'src/helper/panel-update.ts')).href)
const legacy = (tag, version) => Boolean(tag && tag !== `v${version}`)

let passed = 0
let failed = 0
// 按类分项计数：section 为当前分类，counts[section] = { passed, failed }
let section = ''
const counts = {}
const record = (ok, name, e) => {
  const c = (counts[section] ??= { passed: 0, failed: 0 })
  if (ok) {
    passed++
    c.passed++
  } else {
    failed++
    c.failed++
    console.log(`FAIL [${section}] ${name}\n  ${e.message.split('\n').join('\n  ')}`)
  }
}
const check = (name, fn) => {
  try {
    fn()
    record(true, name)
  } catch (e) {
    record(false, name, e)
  }
}

// ---------- 真值表：isConfirmedNewerRelease(remote, local) ----------
const LOCAL = '3.30.0'
const UNSAFE = '9007199254740992' // 2^53，超出安全整数
const TABLE = [
  // [分类, remote, local, 期望]
  ['较新', 'v3.31.0', LOCAL, true],
  ['较新', '3.31.0', LOCAL, true],
  ['较新', 'V3.31.0', LOCAL, true],
  ['较新', 'v4.0.0', LOCAL, true],
  ['较新', 'v3.30.1', LOCAL, true],
  ['较旧', 'v3.29.9', LOCAL, false],
  ['较旧', 'v3.30.0-rc.1', LOCAL, false],
  ['等价', 'v3.30.0', LOCAL, false],
  ['等价', '3.30.0', LOCAL, false],
  ['等价', 'v3.30.0+build.5', LOCAL, false],
  ['远端预发布', 'v3.31.0-beta.1', LOCAL, false],
  ['本地预发布', 'v3.31.0', '3.31.0-rc.1', true],
  ['本地预发布', 'v3.31.0-rc.2', '3.31.0-rc.1', false],
  ['数值比较', 'v3.100.0', '3.30.0', true],
  ['数值比较', 'v10.0.0', '9.9.9', true],
  ['数值比较', 'v9.9.9', '10.0.0', false],
  ['畸形/缺失', '', LOCAL, false],
  ['畸形/缺失', undefined, LOCAL, false],
  ['畸形/缺失', null, LOCAL, false],
  ['畸形/缺失', 3.31, LOCAL, false],
  ['畸形/缺失', 'latest', LOCAL, false],
  ['畸形/缺失', 'v3.30', LOCAL, false],
  ['畸形/缺失', 'v3.30.0.1', LOCAL, false],
  ['畸形/缺失', 'v03.30.0', LOCAL, false],
  ['畸形/缺失', `v${UNSAFE}.0.0`, LOCAL, false],
  ['畸形/缺失', `v3.${UNSAFE}.0`, LOCAL, false],
  ['畸形/缺失', `v3.30.${UNSAFE}`, LOCAL, false],
  ['畸形/缺失', 'v3.31.0-', LOCAL, false],
  ['畸形/缺失', 'v3.31.0+', LOCAL, false],
  ['首尾空白', ' v3.31.0 ', LOCAL, true],
  ['本地无法解析', 'v3.31.0', '', false],
  ['本地无法解析', 'v3.31.0', undefined, false],
  ['本地无法解析', 'v3.31.0', null, false],
  ['本地无法解析', 'v3.31.0', 'dev', false],
  ['本地无法解析', 'v3.31.0', '3.30', false],
  ['本地无法解析', 'v99.0.0', 'v03.30.0', false],
  // 预发布纯数字标识前导零（返修 ZB-M3-FIX-03b）
  ['前导零', 'v3.31.0', '3.31.0-rc.01', false],
  ['前导零', 'v3.31.0-rc.01', LOCAL, false],
  ['前导零对照', 'v3.31.0', '3.31.0-rc.0', true],
  ['前导零对照', 'v3.30.0+build.01', LOCAL, false],
  ['前导零对照', 'v3.30.1+001', LOCAL, true],
]

const show = (v) => (typeof v === 'string' ? JSON.stringify(v) : String(v))
const legacyFailures = []
const truthRows = []

for (const [kind, remote, local, expected] of TABLE) {
  const actual = isConfirmedNewerRelease(remote, local)
  const old = legacy(remote, local)

  section = kind.startsWith('前导零') ? '前导零·真值表' : '真值表'
  truthRows.push({ kind, remote: show(remote), local: show(local), expected, actual, old })
  check(`[${kind}] isConfirmedNewerRelease(${show(remote)}, ${show(local)})`, () =>
    assert.equal(actual, expected),
  )
  if (old !== expected)
    legacyFailures.push(
      `[${kind}] ${show(remote)} vs ${show(local)}: 旧判断=${old}，期望=${expected}`,
    )
}

// ---------- parseVersion ----------
section = 'parseVersion'
check('parseVersion 去前缀与空白、拆预发布、忽略构建元数据', () => {
  assert.deepEqual(parseVersion(' V1.2.3-rc.1+build.7 '), {
    major: 1,
    minor: 2,
    patch: 3,
    prerelease: ['rc', '1'],
  })
  assert.deepEqual(parseVersion('0.0.0'), { major: 0, minor: 0, patch: 0, prerelease: [] })
  assert.deepEqual(parseVersion(`${Number.MAX_SAFE_INTEGER}.0.0`)?.major, Number.MAX_SAFE_INTEGER)
})
for (const bad of [
  '',
  undefined,
  null,
  42,
  {},
  'latest',
  'v3.30',
  'v3.30.0.1',
  'v03.30.0',
  'v3.030.0',
  'v3.30.00',
  `${UNSAFE}.0.0`,
  'v3.31.0-',
  'v3.31.0+',
  'v3.31.0-rc..1',
  'v3.31.0-rc_1',
  'vv3.31.0',
  'v 3.31.0',
  '-3.31.0',
]) {
  check(`parseVersion(${show(bad)}) === undefined`, () =>
    assert.equal(parseVersion(bad), undefined),
  )
}

// 预发布纯数字标识不得有前导零（本地、远端同样适用）；构建元数据不受限制
section = '前导零·解析拒绝'
for (const bad of [
  '3.31.0-01',
  '3.31.0-rc.01',
  'v3.31.0-rc.01',
  '3.31.0-1.02',
  '3.31.0-rc.00',
  ' V3.31.0-rc.01+build.1 ',
]) {
  check(`parseVersion(${show(bad)}) === undefined`, () =>
    assert.equal(parseVersion(bad), undefined),
  )
}
section = '前导零·解析接受'
for (const [good, prerelease] of [
  ['3.31.0-rc.0', ['rc', '0']],
  ['3.31.0-rc.1', ['rc', '1']],
  ['3.31.0-0', ['0']],
  ['3.31.0-rc.01a', ['rc', '01a']],
  ['3.31.0-0a.1', ['0a', '1']],
  ['3.30.0+build.01', []],
  ['3.30.0+001', []],
  ['3.31.0-rc.1+001', ['rc', '1']],
]) {
  check(`parseVersion(${show(good)}) 合法`, () =>
    assert.deepEqual(parseVersion(good)?.prerelease, prerelease),
  )
}
section = '前导零·compareVersions'
for (const [a, b, expected] of [
  ['3.31.0-rc.01', '3.31.0', undefined],
  ['3.31.0', '3.31.0-rc.01', undefined],
  ['3.31.0-01', '3.31.0-01', undefined],
  ['3.31.0-rc.01', '3.31.0-rc.1', undefined],
  ['3.31.0-1.02', '3.30.0', undefined],
  ['3.31.0-rc.0', '3.31.0-rc.1', -1],
  ['3.31.0-rc.01a', '3.31.0-rc.1', 1],
  ['3.30.0+build.01', '3.30.0', 0],
]) {
  check(`compareVersions(${show(a)}, ${show(b)}) === ${expected}`, () =>
    assert.equal(compareVersions(a, b), expected),
  )
}

// ---------- compareVersions ----------
section = 'compareVersions·预发布排序'
const ORDER = [
  '1.0.0-alpha',
  '1.0.0-alpha.1',
  '1.0.0-alpha.beta',
  '1.0.0-beta',
  '1.0.0-beta.2',
  '1.0.0-beta.11',
  '1.0.0-rc.1',
  '1.0.0',
]
for (let i = 0; i < ORDER.length; i++) {
  for (let j = 0; j < ORDER.length; j++) {
    const expected = i === j ? 0 : i < j ? -1 : 1
    check(`compareVersions(${ORDER[i]}, ${ORDER[j]}) === ${expected}`, () =>
      assert.equal(compareVersions(ORDER[i], ORDER[j]), expected),
    )
  }
}
section = 'compareVersions·其它'
for (const [a, b, expected] of [
  ['v3.100.0', '3.30.0', 1],
  ['v10.0.0', '9.9.9', 1],
  ['1.2.3', '1.2.4', -1],
  ['1.3.0', '1.2.99', 1],
  ['v1.0.0+a', '1.0.0+b', 0],
  ['V1.0.0', 'v1.0.0', 0],
  ['1.0.0-2', '1.0.0-10', -1],
  ['1.0.0-99999999999999999999', '1.0.0-100000000000000000000', -1],
  ['1.0.0-1', '1.0.0-a', -1],
  ['1.0.0-Z', '1.0.0-a', -1],
  ['1.0.0-a-b', '1.0.0-a', 1],
  ['1.0.0-rc.1', '1.0.0-rc.1+x', 0],
  ['latest', '1.0.0', undefined],
  ['1.0.0', undefined, undefined],
]) {
  check(`compareVersions(${show(a)}, ${show(b)}) === ${expected}`, () =>
    assert.equal(compareVersions(a, b), expected),
  )
}

// ---------- checkUIUpdate 集成桩 ----------
const extractCheckUIUpdate = (file) => {
  const text = readFileSync(file, 'utf8').replace(/\r\n/g, '\n')
  const start = text.indexOf('export const checkUIUpdate = async () => {')
  assert.ok(start >= 0, `${file} 中找不到 checkUIUpdate`)
  const end = text.indexOf('\n}\n', start)
  assert.ok(end > start, 'checkUIUpdate 函数体未闭合')
  return stripTypeScriptTypes(text.slice(start, end + 2).replace(/^export /, ''))
}
const checkUIUpdateCode = extractCheckUIUpdate(versionSource)

// 源码级约束：判断经 runPanelUpdateCheck（内部只用 isConfirmedNewerRelease），查询地址只来自 UPDATE，
// 会话与能力在查询前后复核，自动升级只经 shouldAutoUpgradeKernelUI 判定
section = '源码断言'
check('源码：checkUIUpdate 走 UPDATE / runPanelUpdateCheck，且不含上游地址与字符串不等判断', () => {
  assert.match(checkUIUpdateCode, /if \(!resolvePanelUpdateUrl\(UPDATE\)\)/)
  assert.match(checkUIUpdateCode, /config: UPDATE/)
  assert.match(checkUIUpdateCode, /isActive: \(\) => current\(\) && can\('dashboardUpgrade'\)/)
  assert.match(
    checkUIUpdateCode,
    /shouldAutoUpgradeKernelUI\(result, autoUpgradeDashboard\.value, kernelUIUpgrade\.value\)/,
  )
  assert.doesNotMatch(checkUIUpdateCode, /tag_name !==/)
  assert.doesNotMatch(checkUIUpdateCode, /zephyruso|api\.github\.com/i)
})

const NK_CONFIG = {
  source: 'nodekeep',
  releasesApi: 'https://api.github.com/repos/suming1992/nodekeep/releases/latest',
  distAsset: 'dist.zip',
}
const DIST = [{ name: 'dist.zip' }, { name: 'dist.zip.sha256' }]

// kernelMode：'auto' 为假设内核下载目标可确认（用于保留版本比较语义与新旧对照）；
// 'manual' 为当前 Mihomo 的真实状态（resolveKernelUIUpgrade(true)），任何情况下都不得自动升级。
const makeHarness = ({
  tag,
  auto,
  session,
  capability,
  local = LOCAL,
  kernelMode = 'auto',
  config = NK_CONFIG,
}) => {
  // session: 'valid' | 'stale-before-fetch' | 'stale-after-fetch'
  // capability: 'yes' | 'no' | 'revoked-after-fetch'
  let fetched = false
  const calls = { fetch: 0, upgrade: 0, coreReady: 0 }
  const state = {
    isUIUpdateAvailable: { value: false },
    panelUpdateReason: { value: undefined },
    zashboardVersion: { value: local },
    autoUpgradeDashboard: { value: auto },
    kernelUIUpgrade: {
      value:
        kernelMode === 'auto'
          ? { mode: 'auto', reason: 'kernel-target-unverified' }
          : resolveKernelUIUpgrade(capability !== 'no'),
    },
  }
  const deps = {
    UPDATE: config,
    resolvePanelUpdateUrl,
    runPanelUpdateCheck,
    shouldAutoUpgradeKernelUI,
    captureSession: () => () =>
      session === 'valid' || (session === 'stale-after-fetch' && !fetched),
    coreReady: async () => {
      calls.coreReady++
    },
    can: (cap) => {
      assert.equal(cap, 'dashboardUpgrade')
      return capability === 'yes' || (capability === 'revoked-after-fetch' && !fetched)
    },
    fetchPanelUpdateWithCache: async (url, version) => {
      assert.equal(url, NK_CONFIG.releasesApi)
      assert.equal(version, local)
      calls.fetch++
      fetched = true
      return tag === undefined ? { assets: DIST } : { tag_name: tag, assets: DIST }
    },
    upgradeUI: async () => {
      calls.upgrade++
    },
    ...state,
  }
  const names = Object.keys(deps)
  const checkUIUpdate = new Function(...names, `${checkUIUpdateCode}\nreturn checkUIUpdate`)(
    ...names.map((n) => deps[n]),
  )
  return { checkUIUpdate, calls, state }
}

const TAGS = [
  ['v3.31.0', true],
  ['v3.30.1', true],
  ['v3.30.0', false],
  ['v3.30.0+build.5', false],
  ['v3.29.9', false],
  ['v3.30.0-rc.1', false],
  ['v3.31.0-beta.1', false],
  ['latest', false],
  ['', false],
  [undefined, false],
]
const integrationLegacyFailures = []
let integrationCases = 0
section = '集成桩矩阵'
for (const [tag, newer] of TAGS) {
  for (const auto of [true, false]) {
    for (const session of ['valid', 'stale-before-fetch', 'stale-after-fetch']) {
      for (const capability of ['yes', 'no', 'revoked-after-fetch']) {
        integrationCases++
        const name = `checkUIUpdate tag=${show(tag)} auto=${auto} session=${session} cap=${capability}`
        const proceeds = session === 'valid' && capability === 'yes'
        const expectFetch = session !== 'stale-before-fetch' && capability !== 'no'
        const expectAvailable = proceeds && newer
        const expectUpgrade = expectAvailable && auto ? 1 : 0
        await (async () => {
          const { checkUIUpdate, calls, state } = makeHarness({ tag, auto, session, capability })
          try {
            await checkUIUpdate()
            await new Promise((r) => setImmediate(r))
            assert.equal(calls.fetch, expectFetch ? 1 : 0, 'fetch 次数')
            assert.equal(state.isUIUpdateAvailable.value, expectAvailable, 'isUIUpdateAvailable')
            assert.equal(calls.upgrade, expectUpgrade, 'upgradeUI 次数')
            record(true, name)
          } catch (e) {
            record(false, name, e)
          }
          // 同一场景下旧判断的结果
          const oldAvailable = proceeds && legacy(tag, LOCAL)
          const oldUpgrade = oldAvailable && auto ? 1 : 0
          if (oldAvailable !== expectAvailable || oldUpgrade !== expectUpgrade) {
            integrationLegacyFailures.push(
              `${name}: 旧判断 available=${oldAvailable} upgrade=${oldUpgrade}，期望 available=${expectAvailable} upgrade=${expectUpgrade}`,
            )
          }
        })()
      }
    }
  }
}

// 前导零：本地版本非法时无提示、不升级；合法对照（本地 rc.1 / rc.0）保持正向
section = '前导零·集成桩'
for (const [local, tag, auto, expectAvailable, expectUpgrade] of [
  ['3.31.0-rc.01', 'v3.31.0', true, false, 0],
  ['3.31.0-rc.01', 'v3.31.0', false, false, 0],
  ['3.30.0', 'v3.31.0-rc.01', true, false, 0],
  ['3.31.0-rc.1', 'v3.31.0', true, true, 1],
  ['3.31.0-rc.1', 'v3.31.0', false, true, 0],
  ['3.31.0-rc.0', 'v3.31.0', true, true, 1],
]) {
  const name = `checkUIUpdate local=${local} tag=${tag} auto=${auto}`
  const { checkUIUpdate, calls, state } = makeHarness({
    tag,
    auto,
    session: 'valid',
    capability: 'yes',
    local,
  })
  try {
    await checkUIUpdate()
    await new Promise((r) => setImmediate(r))
    assert.equal(calls.fetch, 1, 'fetch 次数')
    assert.equal(state.isUIUpdateAvailable.value, expectAvailable, 'isUIUpdateAvailable')
    assert.equal(calls.upgrade, expectUpgrade, 'upgradeUI 次数')
    record(true, name)
  } catch (e) {
    record(false, name, e)
  }
}

// 当前 Mihomo 真实状态：内核下载目标不可确认 → 即使有新版本且开启自动升级也绝不调用 upgradeUI
section = 'Mihomo·目标不可确认不自动升级'
for (const [tag, newer] of TAGS) {
  for (const auto of [true, false]) {
    const name = `checkUIUpdate(manual) tag=${show(tag)} auto=${auto}`
    const { checkUIUpdate, calls, state } = makeHarness({
      tag,
      auto,
      session: 'valid',
      capability: 'yes',
      kernelMode: 'manual',
    })
    try {
      await checkUIUpdate()
      await new Promise((r) => setImmediate(r))
      assert.equal(calls.fetch, 1, 'fetch 次数')
      assert.equal(state.isUIUpdateAvailable.value, newer, 'isUIUpdateAvailable')
      assert.equal(calls.upgrade, 0, 'upgradeUI 次数')
      record(true, name)
    } catch (e) {
      record(false, name, e)
    }
  }
}

// 更新源未启用（默认构建）：零 coreReady、零查询、零升级、不提示
section = '更新源禁用·零请求'
for (const config of [
  { ...NK_CONFIG, source: 'disabled' },
  { ...NK_CONFIG, source: undefined },
  { ...NK_CONFIG, releasesApi: 'http://api.github.com/repos/suming1992/nodekeep/releases/latest' },
  { ...NK_CONFIG, releasesApi: 'not a url' },
]) {
  for (const auto of [true, false]) {
    const name = `checkUIUpdate source=${show(config.source)} api=${config.releasesApi} auto=${auto}`
    const { checkUIUpdate, calls, state } = makeHarness({
      tag: 'v999.0.0',
      auto,
      session: 'valid',
      capability: 'yes',
      config,
    })
    try {
      await checkUIUpdate()
      await new Promise((r) => setImmediate(r))
      assert.equal(calls.coreReady, 0, 'coreReady 次数')
      assert.equal(calls.fetch, 0, 'fetch 次数')
      assert.equal(calls.upgrade, 0, 'upgradeUI 次数')
      assert.equal(state.isUIUpdateAvailable.value, false)
      assert.equal(state.panelUpdateReason.value, 'source-disabled')
      record(true, name)
    } catch (e) {
      record(false, name, e)
    }
  }
}

// ---------- 新旧对照 ----------
section = '新旧对照'
console.log('\n== 真值表（local 默认 3.30.0） ==')
console.log('分类 | remote | local | 期望 | 新判断 | 旧判断')
for (const r of truthRows) {
  console.log(
    `${r.kind} | ${r.remote} | ${r.local} | ${r.expected} | ${r.actual} | ${r.old}${r.old !== r.expected ? '  ←旧判断错误' : ''}`,
  )
}
console.log(
  `\n== 旧判断（!== \`v\${version}\`）跑同一张表：${legacyFailures.length}/${TABLE.length} 项不符 ==`,
)
for (const f of legacyFailures) console.log(`  ${f}`)
console.log(
  `\n== 旧判断代入 checkUIUpdate 集成桩：${integrationLegacyFailures.length}/${integrationCases} 个场景不符 ==`,
)
for (const f of integrationLegacyFailures) console.log(`  ${f}`)
check('新旧对照：旧判断在真值表上至少失败一项', () => assert.ok(legacyFailures.length > 0))
check('新旧对照：旧判断在集成桩上至少有一次多余的 upgradeUI', () =>
  assert.ok(
    integrationLegacyFailures.some((f) => /upgrade=1，期望 available=false upgrade=0/.test(f)),
  ),
)

console.log(`\n== 按类分项计数 ==`)
let sum = 0
for (const [name, c] of Object.entries(counts)) {
  sum += c.passed + c.failed
  console.log(
    `  ${name}: ${c.passed}/${c.passed + c.failed}${c.failed ? `（失败 ${c.failed}）` : ''}`,
  )
}
assert.equal(sum, passed + failed, '分项之和必须等于总数')
console.log(`  合计: ${sum}`)

console.log(`\nsource: ${source}\nversion-source: ${versionSource}`)
console.log(`${passed}/${passed + failed} passed`)
process.exit(failed ? 1 : 0)
