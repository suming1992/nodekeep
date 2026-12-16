import {
  captureBackendSession,
  createStaleBackendError,
  isSessionActive,
  sessionBackend,
  type BackendSession,
} from '@/api/backend-binding'
import { activeBackend } from '@/store/setup'
import type { Backend } from '@/types'
import { watch } from 'vue'

export const RPC_TIMEOUT = 10000
export const STATUS_INTERVAL = 1_000_000_000n

export class SingboxUnsupportedError extends Error {
  constructor(feature: string) {
    super(`sing-box API: ${feature} is not supported`)
    this.name = 'SingboxUnsupportedError'
  }
}

export const unsupported = (feature: string) => Promise.reject(new SingboxUnsupportedError(feature))

export type SingboxSession = {
  session: BackendSession
  backend: Backend
}

export const captureSingboxSession = (): SingboxSession | null => {
  const session = captureBackendSession()
  const backend = sessionBackend(session)

  if (!session || !backend || backend.type !== 'singbox') return null

  return { session, backend }
}

export const requireSingboxSession = (): SingboxSession => {
  const current = captureSingboxSession()

  if (!current) throw new Error('sing-box backend unavailable')

  return current
}

export const assertSessionLive = (session: BackendSession) => {
  if (!isSessionActive(session)) throw createStaleBackendError()
}

type Resource = {
  session: BackendSession
  close: () => void
}

const resources = new Set<Resource>()

export const trackResource = (session: BackendSession, close: () => void) => {
  const resource: Resource = { session, close }

  resources.add(resource)

  return () => {
    resources.delete(resource)
  }
}

const closeResources = (predicate: (resource: Resource) => boolean) => {
  for (const resource of [...resources]) {
    if (!predicate(resource)) continue
    resources.delete(resource)
    resource.close()
  }
}

export const closeAllSingboxResources = () => closeResources(() => true)

watch(activeBackend, () => closeResources((resource) => !isSessionActive(resource.session)), {
  flush: 'sync',
})
