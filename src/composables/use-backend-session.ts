import { backendProbe } from '@/assembly/version'
import type { ReachabilityStatus } from '@/composables/use-backend-reachability'
import { activeBackend, activeUuid } from '@/store/setup'
import { computed, ref, watch } from 'vue'

export const backendSessionSeq = ref(0)

watch(
  activeBackend,
  () => {
    backendSessionSeq.value++
  },
  { flush: 'sync' },
)

export const captureUiSession = () => {
  const seq = backendSessionSeq.value
  return () => backendSessionSeq.value === seq
}

export const isBackendSwitching = computed(() => {
  const uuid = activeUuid.value
  if (!uuid) return false

  const probe = backendProbe.value
  return !probe || probe.uuid !== uuid || probe.status === 'probing'
})

export const activeBackendStatus = computed<ReachabilityStatus>(() => {
  const uuid = activeUuid.value
  if (!uuid) return 'idle'

  const probe = backendProbe.value
  if (!probe || probe.uuid !== uuid) return 'checking'
  if (probe.status === 'connected') return 'online'
  if (probe.status === 'failed') return 'offline'
  return 'checking'
})
