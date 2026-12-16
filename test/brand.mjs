// node test/brand.mjs
// src/config/brand.ts 的单测：Node 原生剥离 TS 类型直接导入，无额外依赖，不外联。
// - BRAND 取值；UPDATE 默认 disabled、地址全部由 BRAND.repo 派生且不含上游；
// - resolveUpdateSource 表驱动；
// - LEGACY 每一项都与仓库现有源码中的真实字面量逐一对照（防止常量与实现漂移）。
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const repo = fileURLToPath(new URL('..', import.meta.url))
const src = (p) => readFileSync(join(repo, 'src', p), 'utf8')

const { BRAND, UPDATE, LEGACY, UPDATE_ENV_KEY, resolveUpdateSource, releasesApiOf } = await import(
  pathToFileURL(join(repo, 'src/config/brand.ts')).href
)

let passed = 0
let failed = 0
const check = (name, fn) => {
  try {
    fn()
    passed++
  } catch (e) {
    failed++
    console.log(`FAIL ${name}\n  ${e.message.split('\n').join('\n  ')}`)
  }
}

// deepEqual 严格比较键集合：BRAND 只能有这四个键，不得出现译名或别名字段
check('BRAND 取值（键集合严格一致）', () =>
  assert.deepEqual(
    { ...BRAND },
    {
      name: 'NodeKeep',
      tagline: 'Multi-Core Proxy Dashboard',
      homepage: 'https://nodekeep.net',
      repo: 'suming1992/nodekeep',
    },
  ),
)

check('UPDATE 在 Node 下（无 import.meta.env）默认 disabled', () =>
  assert.equal(UPDATE.source, 'disabled'),
)
check('UPDATE 地址由 BRAND.repo 派生', () => {
  assert.equal(UPDATE.releasesApi, `https://api.github.com/repos/${BRAND.repo}/releases/latest`)
  assert.equal(UPDATE.releasesPage, `https://github.com/${BRAND.repo}/releases`)
  assert.equal(UPDATE.distAsset, 'dist.zip')
  assert.equal(releasesApiOf('a/b'), 'https://api.github.com/repos/a/b/releases/latest')
})
check('UPDATE 不含上游 zephyruso', () => assert.doesNotMatch(JSON.stringify(UPDATE), /zephyruso/i))
check('BRAND 只含 ASCII 产品名，所有语言原样使用', () => {
  assert.equal(BRAND.name, 'NodeKeep')
  assert.deepEqual(Object.keys(BRAND).sort(), ['homepage', 'name', 'repo', 'tagline'])
  assert.match(JSON.stringify(BRAND), /^[\x20-\x7e]*$/)
})
check('brand.ts 源码无浏览器/Vue/store 依赖', () => {
  const text = src('config/brand.ts').replace(/\/\/.*$/gm, '')
  assert.doesNotMatch(text, /^\s*import\s/m)
  assert.doesNotMatch(text, /\b(window|document|localStorage|indexedDB|globalThis)\s*[.?[]/)
})

for (const [env, expected] of [
  [undefined, 'disabled'],
  [null, 'disabled'],
  ['nodekeep', 'disabled'],
  [{}, 'disabled'],
  [{ [UPDATE_ENV_KEY]: '' }, 'disabled'],
  [{ [UPDATE_ENV_KEY]: 'NodeKeep' }, 'disabled'],
  [{ [UPDATE_ENV_KEY]: ' nodekeep' }, 'disabled'],
  [{ [UPDATE_ENV_KEY]: 'true' }, 'disabled'],
  [{ [UPDATE_ENV_KEY]: 'zashboard' }, 'disabled'],
  [{ [UPDATE_ENV_KEY]: true }, 'disabled'],
  [{ VITE_NODEKEEP_UPDATE: 'nodekeep' }, 'nodekeep'],
  [{ VITE_NODEKEEP_UPDATE: 'nodekeep', MODE: 'production' }, 'nodekeep'],
]) {
  check(`resolveUpdateSource(${JSON.stringify(env)}) === ${expected}`, () =>
    assert.equal(resolveUpdateSource(env), expected),
  )
}

// ---------- LEGACY 与源码对照 ----------
const has = (file, literal) =>
  check(`LEGACY 字面量 ${JSON.stringify(literal)} 存在于 src/${file}`, () =>
    assert.ok(src(file).includes(literal), `${file} 中找不到 ${literal}`),
  )
has('api/clash.ts', `\`${LEGACY.coreStoragePath}\``)
has('helper/auto-import-settings.ts', `'${LEGACY.defaultSettingsUrl}'`)
has('helper/utils.ts', `a.download = '${LEGACY.exportFileName}'`)
has('helper/utils.ts', `key.startsWith('${LEGACY.settingsKeyPrefix}')`)
has('helper/auto-import-settings.ts', `key.startsWith('${LEGACY.settingsKeyPrefix}')`)
has('helper/panel-update-cache.ts', `const DATABASE_NAME = '${LEGACY.panelUpdateDatabase}'`)
has('helper/panel-update-cache.ts', `const ENTRY_STORE = '${LEGACY.panelUpdateStore}'`)
has('helper/panel-update-cache.ts', `const META_STORE = '${LEGACY.panelUpdateMetaStore}'`)
has('helper/panel-update-cache.ts', `getItem('${LEGACY.legacyFetchCachePrefix}' + url)`)
has('helper/geoip-chunk-store.ts', `'${LEGACY.indexedDBNames[1]}'`)
has('components/overview/earth/geoip.worker.ts', `'${LEGACY.indexedDBNames[2]}'`)
check('LEGACY.settingsFile 与 defaultSettingsUrl 一致', () =>
  assert.equal(LEGACY.defaultSettingsUrl, `./${LEGACY.settingsFile}`),
)
check('LEGACY.indexedDBNames 含面板缓存库', () =>
  assert.ok(LEGACY.indexedDBNames.includes(LEGACY.panelUpdateDatabase)),
)
for (const prefix of LEGACY.storageKeyPrefixes) {
  check(`LEGACY 存储前缀 ${prefix} 在源码中有实际使用`, () =>
    assert.ok(
      [src('store/settings.ts'), src('store/setup.ts'), src('helper/auto-import-settings.ts')].some(
        (t) => t.includes(`'${prefix}`),
      ),
    ),
  )
}

console.log(`${passed}/${passed + failed} passed`)
process.exit(failed ? 1 : 0)
