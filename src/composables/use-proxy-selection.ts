import { handlerProxySelect, proxyMap } from '@/assembly/proxies'
import { isBackendSwitching } from '@/composables/use-backend-session'
import { activeUuid } from '@/store/setup'
import { ref, watch } from 'vue'

export const pendingProxySelection = ref<Record<string, string>>({})

watch(activeUuid, () => {
  pendingProxySelection.value = {}
})

export const getPendingProxyNode = (groupName?: string) => {
  if (!groupName) return ''
  return pendingProxySelection.value[groupName] ?? ''
}

export const isProxyGroupSelecting = (groupName?: string) => {
  return Boolean(getPendingProxyNode(groupName))
}

export const isProxyNodeSelecting = (groupName?: string, nodeName?: string) => {
  if (!groupName || !nodeName) return false
  return pendingProxySelection.value[groupName] === nodeName
}

export const selectProxyNode = async (groupName: string, nodeName: string) => {
  if (!groupName || !nodeName) return
  if (isBackendSwitching.value) return

  const proxyGroup = proxyMap.value[groupName]
  if (!proxyGroup || proxyGroup.selectable === false) return
  if (pendingProxySelection.value[groupName]) return

  const currentUuid = activeUuid.value

  pendingProxySelection.value = {
    ...pendingProxySelection.value,
    [groupName]: nodeName,
  }

  try {
    await handlerProxySelect(groupName, nodeName)
  } finally {
    if (activeUuid.value === currentUuid && pendingProxySelection.value[groupName] === nodeName) {
      const next = { ...pendingProxySelection.value }
      delete next[groupName]
      pendingProxySelection.value = next
    }
  }
}
