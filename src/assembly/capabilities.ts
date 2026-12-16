import { fetchDaeCapabilitiesAPI } from '@/api/dae'
import { activeBackend } from '@/store/setup'
import type { DaeCapabilities } from '@/types'
import { ref } from 'vue'
import { captureSession } from './session-guard'

export const daeCapabilities = ref<DaeCapabilities | null>(null)

export const resetCapabilities = () => {
  daeCapabilities.value = null
}

export const fetchCapabilities = async () => {
  if (activeBackend.value?.type !== 'dae') {
    resetCapabilities()
    return
  }

  const current = captureSession()
  const capabilities = await fetchDaeCapabilitiesAPI().catch(() => null)
  if (current()) daeCapabilities.value = capabilities
}
