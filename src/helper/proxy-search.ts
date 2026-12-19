import { proxyMap } from '@/assembly/proxies'
import { PROXY_SEARCH_MODE } from '@/constant'
import { toSearchRegex } from '@/helper/search'
import { proxiesFilter } from '@/store/proxies'
import { proxySearchMode } from '@/store/settings'
import { computed } from 'vue'

export const proxySearchKeyword = computed(() => proxiesFilter.value.trim())

export const isProxyNodeSearchMode = computed(
  () => proxySearchMode.value === PROXY_SEARCH_MODE.GLOBAL,
)

export const toggleProxySearchMode = () => {
  const mode = proxySearchMode
  mode.value =
    mode.value === PROXY_SEARCH_MODE.GLOBAL ? PROXY_SEARCH_MODE.GROUP : PROXY_SEARCH_MODE.GLOBAL
}

export const matchProxySearchKeyword = (name: string, keyword = proxySearchKeyword.value) => {
  const normalizedKeyword = keyword.trim()

  if (!normalizedKeyword) {
    return true
  }

  return toSearchRegex(normalizedKeyword)?.test(name) ?? true
}

export const proxyGroupContainsMatchingNode = (groupName: string) => {
  return proxyMap.value[groupName]?.all?.some((name) => matchProxySearchKeyword(name)) ?? false
}
