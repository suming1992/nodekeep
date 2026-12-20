// 仅保留简体中文与英文。旧设置值或浏览器语言为任意中文（含繁体 zh-TW / zh-HK / zh-Hant 等）时回退简体中文，
// 其余（含俄语 ru / ru-RU 等已移除语言与未知值）回退英文。保持无依赖，便于 Node 单测直接导入。
export const LANGUAGE_EN_US = 'en-US'
export const LANGUAGE_ZH_CN = 'zh-CN'

export type SupportedLanguage = typeof LANGUAGE_EN_US | typeof LANGUAGE_ZH_CN

export const resolveLanguage = (value: unknown): SupportedLanguage => {
  if (typeof value !== 'string') return LANGUAGE_EN_US

  const tag = value.trim().replace(/_/g, '-').toLowerCase()

  return tag === 'zh' || tag.startsWith('zh-') ? LANGUAGE_ZH_CN : LANGUAGE_EN_US
}
