// node test/language-fallback.mjs
// beta.6：仅保留简体中文与英文。断言旧设置值/浏览器语言回退映射、双语键集一致且无空值，
// 以及繁体/俄语资源和 Mihomo/Clash、DAE 无用残留不再被引用。Node 22.18+ 原生剥离 TS 类型，不外联。
import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const repo = fileURLToPath(new URL('..', import.meta.url))
const load = (path) => import(pathToFileURL(join(repo, path)).href)
const read = (path) => readFileSync(join(repo, path), 'utf8')

let passed = 0
const test = (name, fn) => {
  fn()
  passed++
  console.log(`ok - ${name}`)
}

const { resolveLanguage } = await load('src/helper/language.ts')

test('语言回退映射', () => {
  const table = {
    'zh-CN': 'zh-CN',
    'en-US': 'en-US',
    'zh-TW': 'zh-CN',
    'zh-HK': 'zh-CN',
    'zh-MO': 'zh-CN',
    'zh-Hant': 'zh-CN',
    'zh-Hant-TW': 'zh-CN',
    zh_TW: 'zh-CN',
    'zh-tw': 'zh-CN',
    'zh-Hans': 'zh-CN',
    zh: 'zh-CN',
    'ru-RU': 'en-US',
    ru: 'en-US',
    'ru-UA': 'en-US',
    en: 'en-US',
    'en-GB': 'en-US',
    'fr-FR': 'en-US',
    '': 'en-US',
    zhuang: 'en-US',
  }
  for (const [input, expected] of Object.entries(table)) {
    assert.equal(resolveLanguage(input), expected, input)
  }
  for (const input of [null, undefined, 1, {}]) assert.equal(resolveLanguage(input), 'en-US')
})

const keys = (value, prefix = '') =>
  Object.entries(value).flatMap(([key, child]) =>
    child && typeof child === 'object'
      ? keys(child, `${prefix}${key}.`)
      : [[`${prefix}${key}`, child]],
  )

const en = keys((await load('src/i18n/en.ts')).default)
const zh = keys((await load('src/i18n/zh.ts')).default)
test('简体中文与英文键集一致且无空值', () => {
  assert.deepEqual(zh.map(([key]) => key).sort(), en.map(([key]) => key).sort())
  for (const [key, value] of [...en, ...zh]) {
    assert.ok(typeof value === 'string' && value.trim() !== '', key)
  }
})

test('语言枚举、资源与选项仅保留两种语言', () => {
  assert.equal(existsSync(join(repo, 'src/i18n/zh-tw.ts')), false)
  assert.equal(existsSync(join(repo, 'src/i18n/ru.ts')), false)
  const enumBody = read('src/constant/index.ts').match(/export enum LANG \{([^}]*)\}/)[1]
  assert.deepEqual(
    [...enumBody.matchAll(/'([^']+)'/g)].map((m) => m[1]),
    ['en-US', 'zh-CN'],
  )
  const sources = [
    'src/i18n/index.ts',
    'src/helper/dayjs.ts',
    'src/components/settings/general/LanguageSelect.vue',
    'src/components/overview/earth/geoip.worker.ts',
    'src/api/connection-geoip-database.ts',
  ]
  for (const path of sources) {
    const text = read(path)
    assert.doesNotMatch(
      text,
      /ZH_TW|RU_RU|zh-tw|zhTW|locale\/ru|startsWith\('ru'\)|繁體|Русский/,
      path,
    )
  }
  assert.match(read('src/store/settings.ts'), /read: \(value\) => resolveLanguage\(value\)/)
})

test('Clash/DAE 无用残留不再被引用', () => {
  for (const path of ['src/i18n/en.ts', 'src/i18n/zh.ts']) {
    const text = read(path)
    assert.doesNotMatch(text, /external-controller-cors/, path)
    assert.match(text, /access_control_allow_origin/, path)
  }
  assert.doesNotMatch(read('src/store/setup.ts'), /singboxChannel/)
  assert.equal(existsSync(join(repo, 'docs/sing-box-deprecation.md')), false)
  assert.equal(existsSync(join(repo, 'docs/image.png')), false)
})

console.log(`\n${passed}/${passed} passed`)
