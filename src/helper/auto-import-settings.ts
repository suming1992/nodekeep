import { useStorage } from '@/composables/use-storage'
import { betaStorage } from '@/helper/beta-storage'
import { showConfirmDialog } from '@/helper/confirm-dialog'
import { showNotification } from '@/helper/notification'
import { i18n } from '@/i18n'
const IMPORT_SETTINGS_URL_KEY = 'config/import-settings-url'

export const DEFAULT_SETTINGS_URL = './zashboard-settings.json'
export const importSettingsUrl = useStorage(IMPORT_SETTINGS_URL_KEY, DEFAULT_SETTINGS_URL)
export const autoImportSettings = useStorage('config/auto-import-settings', false)

export const skipImportSettingsConfirm = useStorage('cache/skip-import-settings-confirm', false)

const autoImportSettingsHash = useStorage('cache/auto-import-settings-hash', '')
const calculateSettingsHash = async (settings: Record<string, unknown>) => {
  const sortedKeys = Object.keys(settings).sort()
  const hashString = sortedKeys.map((key) => `${key}:${settings[key]}`).join('|')

  let hash = 0
  for (let i = 0; i < hashString.length; i++) {
    const char = hashString.charCodeAt(i)
    hash = (hash << 5) - hash + char
    hash = hash & hash
  }
  return Math.abs(hash).toString(16).padStart(8, '0')
}

const confirmSettingsOverride = async (overriddenKeys: string[]) => {
  if (!overriddenKeys.length) return false
  if (skipImportSettingsConfirm.value) {
    return true
  }

  const { confirmed, checked } = await showConfirmDialog({
    title: i18n.global.t('importSettings'),
    message: i18n.global.t('importSettingsConfirm', {
      keys: overriddenKeys.join('\n'),
    }),
    checkboxText: i18n.global.t('dontAskAgainAlwaysApply'),
  })

  if (confirmed && checked) {
    skipImportSettingsConfirm.value = true
  }

  return confirmed
}

const getImportOverriddenKeys = (settings: Record<string, unknown>) => {
  return Object.keys(settings).filter((key) => {
    if (key === IMPORT_SETTINGS_URL_KEY && !settings[key]) {
      return false
    }
    return betaStorage.getItem(key) !== (settings[key] as string)
  })
}

export const importSettingsFromUrl = async ({
  force = false,
  confirm = true,
}: {
  force?: boolean
  confirm?: boolean
} = {}) => {
  const res = await fetch(importSettingsUrl.value)
  const errorHandler = () => {
    showNotification({
      content: 'importFailed',
      params: { url: res.url },
      type: 'alert-error',
    })
  }
  if (!res.ok) {
    errorHandler()
    return false
  }
  let settings: Record<string, unknown> = {}
  try {
    settings = await res.json()
  } catch {
    errorHandler()
    return false
  }

  if (!settings) {
    errorHandler()
    return false
  }

  const newHash = await calculateSettingsHash(settings)

  if (newHash === autoImportSettingsHash.value && !force) {
    return false
  }

  if (confirm && !(await confirmSettingsOverride(getImportOverriddenKeys(settings)))) {
    autoImportSettingsHash.value = newHash
    return false
  }

  showNotification({
    content: 'importing',
  })
  autoImportSettingsHash.value = newHash

  for (const key in settings) {
    if (!key.startsWith('config/')) continue
    if (key === IMPORT_SETTINGS_URL_KEY && !settings[key]) {
      continue
    }
    betaStorage.setItem(key, settings[key] as string)
  }
  location.reload()
  return true
}
