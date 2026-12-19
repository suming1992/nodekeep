import { betaStorage } from './beta-storage.ts'

const CACHE_DURATION = 1000 * 60 * 60

interface CacheEntry<T> {
  timestamp: number
  version: string
  data: T
}

export const fetchWithLocalCache = async <T>(url: string, version: string): Promise<T> => {
  const cacheKey = 'cache/' + url
  const cacheRaw = betaStorage.getItem(cacheKey)

  if (cacheRaw) {
    try {
      const cache: CacheEntry<T> = JSON.parse(cacheRaw)
      const now = Date.now()

      if (now - cache.timestamp < CACHE_DURATION && cache.version === version) {
        return cache.data
      } else {
        betaStorage.removeItem(cacheKey)
      }
    } catch (e) {
      console.warn('Failed to parse cache for', url, e)
    }
  }

  const response = await fetch(url)
  if (!response.ok) {
    throw new Error(`Fetch failed: ${response.status} ${response.statusText}`)
  }

  const data: T = await response.json()

  betaStorage.setItem(
    cacheKey,
    JSON.stringify({ timestamp: Date.now(), version, data } satisfies CacheEntry<T>),
  )

  return data
}
