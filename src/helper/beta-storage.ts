const prefix = 'nodekeep-beta/'
const resetKey = `${prefix}reset`

export const inheritsStableSettings = () => localStorage.getItem(resetKey) === null

export const betaStorage = {
  getItem(key: string) {
    const value = localStorage.getItem(prefix + key)
    if (value !== null || key.startsWith('setup/') || !inheritsStableSettings()) return value
    return localStorage.getItem(key)
  },
  setItem(key: string, value: string) {
    localStorage.setItem(prefix + key, value)
  },
  removeItem(key: string) {
    localStorage.removeItem(prefix + key)
  },
}

export const betaStorageKeys = () => [
  ...new Set(
    Object.keys(localStorage).flatMap((key) => {
      if (key.startsWith(prefix)) return [key.slice(prefix.length)]
      return inheritsStableSettings() ? [key] : []
    }),
  ),
]

export const resetBetaSettings = (isSettingKey: (key: string) => boolean) => {
  localStorage.setItem(resetKey, '1')
  for (const key of Object.keys(localStorage)) {
    if (!key.startsWith(prefix)) continue
    const logicalKey = key.slice(prefix.length)
    if (isSettingKey(logicalKey) || logicalKey.startsWith('setup/')) {
      localStorage.removeItem(key)
    }
  }
}
