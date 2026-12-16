// NodeKeep 品牌与面板更新源的唯一出处。
// 纯 TS：不依赖浏览器、Vue 或 store，可在 Node（原生剥离类型）中直接 import。
// - BRAND：品牌名与自有仓库。唯一产品名为 BRAND.name，所有语言原样使用，不设译名或别名。
// - UPDATE：面板自身更新源。默认 'disabled'；仅当构建变量 VITE_NODEKEEP_UPDATE === 'nodekeep' 时启用，
//   且所有地址都由 BRAND.repo 派生，绝不回退上游 zephyruso/zashboard。
// - LEGACY：必须保持兼容、不得改名或迁移的旧标识（取值以仓库现有代码为准，test/brand.mjs 会逐项对照源码）。

export const BRAND = {
  name: 'NodeKeep',
  tagline: 'Multi-Core Proxy Dashboard',
  homepage: 'https://nodekeep.net',
  repo: 'suming1992/nodekeep',
} as const

export type UpdateSource = 'nodekeep' | 'disabled'

export const UPDATE_ENV_KEY = 'VITE_NODEKEEP_UPDATE'

// 只有严格等于 'nodekeep' 才启用；缺失、空串、大小写不同、非字符串一律 'disabled'。
export const resolveUpdateSource = (env: unknown): UpdateSource => {
  if (!env || typeof env !== 'object') return 'disabled'
  const value = (env as Record<string, unknown>)[UPDATE_ENV_KEY]
  return value === 'nodekeep' ? 'nodekeep' : 'disabled'
}

// Vite 构建时 import.meta.env 为对象；Node 下为 undefined，可选访问不报错。
const readBuildEnv = (): unknown => {
  try {
    return import.meta.env
  } catch {
    return undefined
  }
}

export const releasesApiOf = (repo: string) =>
  `https://api.github.com/repos/${repo}/releases/latest`
export const releasesPageOf = (repo: string) => `https://github.com/${repo}/releases`

export const UPDATE = {
  source: resolveUpdateSource(readBuildEnv()),
  releasesApi: releasesApiOf(BRAND.repo),
  releasesPage: releasesPageOf(BRAND.repo),
  distAsset: 'dist.zip',
} as const

export const LEGACY = {
  // localStorage 键前缀：config/ 为面板设置（导出/导入/同步的唯一范围），setup/ 为后端列表与会话，cache/ 为本地缓存
  storageKeyPrefixes: ['config/', 'setup/', 'cache/'],
  // 导入导出与内核同步只认 config/ 前缀
  settingsKeyPrefix: 'config/',
  // Mihomo/Clash 内核侧设置同步存储路径
  coreStoragePath: '/storage/zashboard',
  // ui 目录下的默认设置文件，及其相对 URL
  settingsFile: 'zashboard-settings.json',
  defaultSettingsUrl: './zashboard-settings.json',
  // 导出：文件名（无扩展名）、格式为 config/* 键到字符串值的扁平 JSON 对象
  exportFileName: 'zashboard-settings',
  exportFormat: 'flat-json:config/*',
  // 面板更新检查缓存（IndexedDB）与旧 localStorage 缓存前缀
  panelUpdateDatabase: 'zashboard-cache',
  panelUpdateStore: 'panel-update',
  panelUpdateMetaStore: 'panel-update-meta',
  legacyFetchCachePrefix: 'cache/',
  // 其它 IndexedDB 库名
  indexedDBNames: ['zashboard-cache', 'zashboard-geoip', 'zashboard-earth-geoip'],
} as const
